# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Run this box's migrations and write its status file.

The poller runs this with uv, as root, from the checkout:

    runner.py migrate
    runner.py status <exit status of the run>

Standard library only, so that nothing is downloaded on the box.
"""

import json
import os
import re
import signal
import subprocess
import sys
from datetime import UTC, datetime
from pathlib import Path

WAITING = 75  # EX_TEMPFAIL: a precondition does not hold yet.
NAME = re.compile(r"\d{4}-\d{2}-\d{2}-[a-z0-9-]+\.sh")
SHA = re.compile(r"[0-9a-f]{40}")
PARTS = ("agent", "tunnel", "apps")

# Overridable for testing, as in lab-deploy.sh.
CHECKOUT = Path(os.environ.get("LAB_CHECKOUT", "/opt/lab/repo"))
STATE = Path(os.environ.get("LAB_STATE_DIR", "/var/lib/lab-deploy"))
HOST_FILE = Path(os.environ.get("LAB_HOST_FILE", "/etc/lab/host"))
REPO_URL = os.environ.get("LAB_REPO_URL", "https://github.com/coltonb/lab.git")
REBOOT_REQUIRED = Path(os.environ.get("LAB_REBOOT_REQUIRED", "/var/run/reboot-required"))
TIMEOUT = float(os.environ.get("LAB_MIGRATION_TIMEOUT", "300"))


def git(*args):
    return subprocess.run(
        ["git", "-C", CHECKOUT, *args], check=True, capture_output=True, text=True
    ).stdout.strip()


def read(path):
    try:
        return path.read_text().strip()
    except FileNotFoundError:
        return ""


def write(path, text):
    """Replace a file by rename, readable by all."""
    path.parent.mkdir(parents=True, exist_ok=True)
    new = path.with_name(path.name + ".new")
    new.write_text(text)
    new.chmod(0o644)
    new.replace(path)


def host():
    return read(HOST_FILE)


def starting_point():
    """The commit this box has migrated to, fetched if the checkout lacks it."""
    recorded = read(STATE / "migrated")
    if not SHA.fullmatch(recorded):
        # A box that deployed before there were migrations: run them all, by
        # comparing with the empty tree. A new box has a record from install.sh.
        return git("hash-object", "-t", "tree", os.devnull)
    try:
        git("cat-file", "-e", f"{recorded}^{{commit}}")
    except subprocess.CalledProcessError:
        git("fetch", "--quiet", "--depth=1", REPO_URL, recorded)
    return recorded


def pending():
    """Scripts added since the recorded commit, in the order to run them."""
    added = git(
        "diff",
        "--no-renames",
        "--diff-filter=A",
        "--name-only",
        starting_point(),
        "HEAD",
        "--",
        "deploy/migrations/all",
        f"deploy/migrations/{host()}",
    ).splitlines()
    scripts = [Path(path) for path in added if path.endswith(".sh")]
    return sorted(scripts, key=lambda path: (path.name, str(path)))


def run_script(path):
    """Run one migration and return its exit status."""
    env = os.environ | {"LAB_HOST": host()}
    # Its own process group, so that a time limit stops everything it started.
    process = subprocess.Popen(["bash", path], cwd=CHECKOUT, env=env, start_new_session=True)
    try:
        return process.wait(timeout=TIMEOUT)
    except subprocess.TimeoutExpired:
        print(f"ERROR: {path.name} ran for more than {TIMEOUT:g}s.", file=sys.stderr)
        os.killpg(process.pid, signal.SIGKILL)
        process.wait()
        return 1


def migrate():
    """Run what is pending, stopping at the first script that does not succeed.

    The record moves to HEAD only once all of them have, so every script must be
    safe to run again.
    """
    scripts = pending()
    left = {}
    failed = False
    for index, path in enumerate(scripts):
        name = path.stem
        if not NAME.fullmatch(path.name):
            print(f"ERROR: bad migration file name: {path}", file=sys.stderr)
            status = 1
        else:
            print(f"Migrating: {path}", flush=True)
            status = run_script(path)
        if status == 0:
            continue
        failed = status != WAITING
        left[name] = "failed" if failed else "waiting"
        left.update({later.stem: "queued" for later in scripts[index + 1 :]})
        print(f"Migration {name} {left[name]}; will retry at the next run.", flush=True)
        break
    write(STATE / "pending.json", json.dumps(left))
    if not left:
        write(STATE / "migrated", git("rev-parse", "HEAD") + "\n")
    return 1 if failed else 0


def output(*command):
    """A command's output, or None if it fails. The status must still be written."""
    try:
        return subprocess.run(
            command, check=True, capture_output=True, text=True, timeout=30
        ).stdout.strip()
    except (OSError, subprocess.SubprocessError):
        return None


def part_state(part):
    """ "ok" if the poller recorded the tree that is checked out."""
    path = f"deploy/hosts/{host()}" if part == "apps" else f"deploy/{part}"
    tree = output("git", "-C", str(CHECKOUT), "rev-parse", "--verify", f"HEAD:{path}")
    record = read(STATE / part).split()
    return "ok" if tree and record[:1] == [tree] else "failed"


def unhealthy():
    names = set()
    for project in ("lab-tunnel", "lab-apps"):
        for condition in ("health=unhealthy", "status=restarting"):
            found = output(
                "docker",
                "ps",
                "--filter",
                f"label=com.docker.compose.project={project}",
                "--filter",
                condition,
                "--format",
                "{{.Names}}",
            )
            if found is None:
                return None
            names.update(found.splitlines())
    return sorted(names)


def status(exit_status):
    """Write the public status file.

    Anyone can read it, so it holds only these fields: no log lines or errors.
    """
    try:
        left = json.loads(read(STATE / "pending.json") or "{}")
    except ValueError:
        left = None
    report = {
        "time": datetime.now(UTC).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "commit": output("git", "-C", str(CHECKOUT), "rev-parse", "HEAD"),
        "result": "ok" if exit_status == 0 else "failed",
        "parts": {part: part_state(part) for part in PARTS},
        "key": os.environ.get("LAB_STATUS_KEY") or "unknown",
        "unhealthy": unhealthy(),
        "migrated": read(STATE / "migrated") or None,
        "pending": left,
        "compose": output("docker", "compose", "version", "--short"),
        "reboot_required": REBOOT_REQUIRED.exists(),
    }
    write(STATE / "public" / "status.json", json.dumps(report, indent=2) + "\n")
    return 0


def main(argv):
    match argv:
        case ["migrate"]:
            return migrate()
        case ["status", exit_status]:
            return status(int(exit_status))
    print("usage: runner.py migrate | status <exit status>", file=sys.stderr)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
