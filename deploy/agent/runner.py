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
import logging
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
# How long a migration may wait before that fails the run, in seconds.
WAIT_LIMIT = float(os.environ.get("LAB_MIGRATION_WAIT_LIMIT", "86400"))
TIME_FORMAT = "%Y-%m-%dT%H:%M:%SZ"

log = logging.getLogger("runner")


def git(*args: str) -> str:
    """Run git in the checkout and return its output."""
    return subprocess.run(
        ["git", "-C", CHECKOUT, *args], check=True, capture_output=True, text=True
    ).stdout.strip()


def read(path: Path) -> str:
    """Return a file's text without surrounding space, or "" if there is none."""
    try:
        return path.read_text().strip()
    except FileNotFoundError:
        return ""


def write(path: Path, text: str) -> None:
    """Replace a file by rename, readable by all."""
    path.parent.mkdir(parents=True, exist_ok=True)
    new = path.with_name(path.name + ".new")
    new.write_text(text)
    new.chmod(0o644)
    new.replace(path)


def host() -> str:
    """Return this box's name."""
    return read(HOST_FILE)


def starting_point() -> str:
    """Find the commit this box has migrated to, fetching it if the checkout lacks it."""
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


def pending() -> list[Path]:
    """List the scripts added since the recorded commit, in the order to run them."""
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


def run_script(path: Path) -> int:
    """Run one migration and return its exit status."""
    env = os.environ | {"LAB_HOST": host()}
    # Its own process group, so that a time limit stops everything it started.
    process = subprocess.Popen(["bash", path], cwd=CHECKOUT, env=env, start_new_session=True)
    try:
        return process.wait(timeout=TIMEOUT)
    except subprocess.TimeoutExpired:
        log.exception("%s ran for more than %gs.", path.name, TIMEOUT)
        os.killpg(process.pid, signal.SIGKILL)
        process.wait()
        return 1


def waiting_since(name: str) -> datetime:
    """Return when this migration was first found waiting, recording it if now."""
    recorded = read(STATE / "waiting").split()
    if recorded[:1] == [name]:
        return datetime.strptime(recorded[1], TIME_FORMAT).replace(tzinfo=UTC)
    now = datetime.now(UTC)
    write(STATE / "waiting", f"{name} {now.strftime(TIME_FORMAT)}\n")
    return now


def migrate() -> int:
    """Run what is pending, stopping at the first script that does not succeed.

    The record moves to HEAD only once all of them have, so every script must be
    safe to run again. A script may wait, but not for longer than WAIT_LIMIT
    without failing the run.
    """
    scripts = pending()
    left = {}
    failed = False
    for index, path in enumerate(scripts):
        name = path.stem
        if not NAME.fullmatch(path.name):
            log.error("Bad migration file name: %s", path)
            status = 1
        else:
            log.info("Migrating: %s", path)
            status = run_script(path)
        if status == 0:
            continue
        left[name] = "waiting" if status == WAITING else "failed"
        left.update({later.stem: "queued" for later in scripts[index + 1 :]})
        log.warning("Migration %s %s; will retry at the next run.", name, left[name])
        if status == WAITING:
            waited = (datetime.now(UTC) - waiting_since(name)).total_seconds()
            failed = waited > WAIT_LIMIT
            level = logging.ERROR if failed else logging.INFO
            log.log(level, "Migration %s has waited for %.1f hours.", name, waited / 3600)
        else:
            failed = True
        break
    if "waiting" not in left.values():
        (STATE / "waiting").unlink(missing_ok=True)
    write(STATE / "pending.json", json.dumps(left))
    if not left:
        write(STATE / "migrated", git("rev-parse", "HEAD") + "\n")
    return 1 if failed else 0


def output(*command: str) -> str | None:
    """Return a command's output, or None if it fails: the status must still be written."""
    try:
        return subprocess.run(
            command, check=True, capture_output=True, text=True, timeout=30
        ).stdout.strip()
    except (OSError, subprocess.SubprocessError):
        return None


def part_state(part: str) -> str:
    """Return "ok" if the poller recorded the tree that is checked out."""
    path = f"deploy/hosts/{host()}" if part == "apps" else f"deploy/{part}"
    tree = output("git", "-C", str(CHECKOUT), "rev-parse", "--verify", f"HEAD:{path}")
    record = read(STATE / part).split()
    return "ok" if tree is not None and record[:1] == [tree] else "failed"


def unhealthy() -> list[str] | None:
    """List unhealthy or restarting containers, or None if docker cannot say."""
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


def images() -> dict[str, str] | None:
    """Map each app built here to the commit its running image was built from."""
    found = output(
        "docker",
        "ps",
        "--filter",
        "label=com.docker.compose.project=lab-apps",
        "--format",
        '{{.Label "com.docker.compose.service"}} {{.Label "org.opencontainers.image.revision"}}',
    )
    if found is None:
        return None
    lines = (line.partition(" ") for line in found.splitlines())
    return {service: commit for service, _, commit in lines if SHA.fullmatch(commit)}


def status(exit_status: int) -> int:
    """Write the public status file.

    Anyone can read it, so it holds only these fields: no log lines or errors.
    """
    try:
        left = json.loads(read(STATE / "pending.json") or "{}")
    except ValueError:
        left = None
    report = {
        "time": datetime.now(UTC).strftime(TIME_FORMAT),
        "commit": output("git", "-C", str(CHECKOUT), "rev-parse", "HEAD"),
        "result": "ok" if exit_status == 0 else "failed",
        "parts": {part: part_state(part) for part in PARTS},
        "key": os.environ.get("LAB_STATUS_KEY") or "unknown",
        "images": images(),
        "unhealthy": unhealthy(),
        "migrated": read(STATE / "migrated") or None,
        "pending": left,
        "waiting_since": next(iter(read(STATE / "waiting").split()[1:]), None),
        "compose": output("docker", "compose", "version", "--short"),
        "reboot_required": REBOOT_REQUIRED.exists(),
    }
    write(STATE / "public" / "status.json", json.dumps(report, indent=2) + "\n")
    return 0


def main(argv: list[str]) -> int:
    """Run the command given on the command line and return the exit status."""
    logging.basicConfig(format="%(levelname)s: %(message)s", level=logging.INFO)
    match argv:
        case ["migrate"]:
            return migrate()
        case ["status", exit_status]:
            return status(int(exit_status))
        case _:
            log.error("usage: runner.py migrate | status <exit status>")
            return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
