# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Tests for runner.py and how the poller calls it.

Run them with: uv run --script <this file>

Uses real git and bash on a throwaway repo, with a stand-in for docker.
"""

import hashlib
import io
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
import unittest
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from typing import cast, override

AGENT = Path(__file__).resolve().parents[1] / "agent"
MIGRATIONS = AGENT.parent / "migrations"
ROOT = AGENT.parents[1]

# A git hook sets these to point at this repo, where the tests' commits must not go.
for name in [name for name in os.environ if name.startswith("GIT_")]:
    del os.environ[name]

STUB_DOCKER = """#!/usr/bin/env bash
echo "$*" >> "$DOCKER_LOG"
case "$*" in
  "compose version --short") echo 2.40.3 ;;
  "image prune"*) echo "Total reclaimed space: 0B" ;;
  compose*" up "*) [[ -z ${UP_FAILS-} ]] || exit 1 ;;
  *"config --services") echo nginx ;;
  ps*com.docker.compose.service*) echo "nginx "; echo "${REVISION:+adonis $REVISION}" ;;
  ps*project=lab-apps*health=unhealthy*) [[ -z ${UNHEALTHY-} ]] || echo "$UNHEALTHY" ;;
  inspect*Health*) echo "${HEALTH-unhealthy}" ;;
  inspect*) echo some-id ;;
esac
"""


class Box(unittest.TestCase):
    """The poller on a box whose checkout, state and tools are in a temp directory."""

    @override
    def setUp(self) -> None:
        """Make a repo to poll and point the poller at it."""
        self.tmp = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.tmp)
        self.origin = self.tmp / "origin"
        self.state = self.tmp / "state"
        self.log = self.tmp / "log"
        self.poller = AGENT / "lab-deploy.sh"
        (self.tmp / "bin").mkdir()
        self.executable(self.tmp / "bin" / "docker", STUB_DOCKER)
        self.executable(self.tmp / "bin" / "systemctl", "#!/bin/sh\n")
        (self.tmp / "host").write_text("lab\n")

        self.origin.mkdir()
        self.git("init", "--quiet", "--initial-branch=main")
        # As GitHub does, so that the box can fetch the commit it recorded.
        self.git("config", "uploadpack.allowReachableSHA1InWant", "true")
        self.add("deploy/agent/install.sh", "true\n")
        shutil.copy(AGENT / "runner.py", self.origin / "deploy/agent/runner.py")
        self.add("deploy/tunnel/compose.yaml", "services: {}\n")
        self.add("deploy/hosts/lab/compose.yaml", "services: {}\n")
        self.first = self.commit()

        uv = shutil.which("uv")
        if uv is None:
            self.fail("uv is not on PATH")
        self.env = os.environ | {
            "PATH": f"{self.tmp / 'bin'}:{os.environ['PATH']}",
            "LAB_REPO_URL": f"file://{self.origin}",
            "LAB_CHECKOUT": str(self.tmp / "checkout"),
            "LAB_STATE_DIR": str(self.state),
            "LAB_HOST_FILE": str(self.tmp / "host"),
            "LAB_LOCK": str(self.tmp / "lock"),
            "LAB_KEY_FILE": str(self.tmp / "key"),
            "LAB_ENV_DIR": str(self.tmp / "env"),
            "LAB_BLOCK_METADATA": "/dev/null",
            "LAB_UV": uv,
            "LAB_UV_CACHE": str(self.tmp / "uv-cache"),
            "LAB_REBOOT_REQUIRED": str(self.tmp / "reboot-required"),
            "LOG": str(self.log),
            "DOCKER_LOG": str(self.tmp / "docker.log"),
        }

    def executable(self, path: Path, text: str) -> None:
        """Write a script."""
        path.write_text(text)
        path.chmod(0o755)

    def git(self, *args: str) -> str:
        """Run git in the repo being polled."""
        identity = ["-c", "user.name=test", "-c", "user.email=test@example.com"]
        return subprocess.run(
            ["git", "-C", self.origin, *identity, *args],
            check=True,
            capture_output=True,
            text=True,
        ).stdout.strip()

    def add(self, path: str, text: str) -> None:
        """Write a file in the repo being polled."""
        file = self.origin / path
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_text(text)

    def commit(self) -> str:
        """Commit everything and return the sha."""
        self.git("add", "--all")
        self.git("commit", "--quiet", "--message=change")
        return self.git("rev-parse", "HEAD")

    def migration(self, name: str, body: str = "", box: str = "lab") -> None:
        """Add a migration that logs its name, then runs body."""
        self.add(f"deploy/migrations/{box}/{name}.sh", f'echo {name} >> "$LOG"\n{body}\n')

    def poll(self, expect: int = 0) -> dict[str, object]:
        """Run the poller and return the status it wrote."""
        done = subprocess.run(
            ["bash", self.poller],
            env=self.env,
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertEqual(done.returncode, expect, done.stdout + done.stderr)
        report = (self.state / "public/status.json").read_text()
        return cast("dict[str, object]", json.loads(report))

    def ran(self) -> list[str]:
        """List the migrations that have run, in order."""
        return self.log.read_text().split() if self.log.exists() else []

    def test_existing_box_runs_all_once_in_name_order(self) -> None:
        """A box with no record runs each script for it once."""
        self.migration("2026-01-02-second")
        self.migration("2026-01-01-first", box="all")
        self.migration("2026-01-03-other-box", box="lab-micro")
        head = self.commit()
        report = self.poll()
        self.poll()
        self.assertEqual(self.ran(), ["2026-01-01-first", "2026-01-02-second"])
        self.assertEqual(report["migrated"], head)
        self.assertEqual(report["pending"], {})

    def test_new_box_skips_what_was_there(self) -> None:
        """A recorded commit leaves out the scripts it already had."""
        self.migration("2026-01-01-old")
        installed = self.commit()
        self.state.mkdir()
        (self.state / "migrated").write_text(installed + "\n")
        self.migration("2026-01-02-new")
        self.commit()
        self.poll()
        self.assertEqual(self.ran(), ["2026-01-02-new"])

    def test_recorded_commit_is_fetched_by_a_shallow_checkout(self) -> None:
        """The recorded commit need not be in the checkout."""
        self.state.mkdir()
        (self.state / "migrated").write_text(self.first + "\n")
        self.migration("2026-01-01-one")
        self.commit()
        self.poll()
        self.assertEqual(self.ran(), ["2026-01-01-one"])

    def test_waiting_holds_back_the_rest_without_failing_the_run(self) -> None:
        """A waiting script is retried before any later one runs."""
        self.migration("2026-01-01-wait", f'[[ -e "{self.tmp}/ready" ]] || exit 75')
        self.migration("2026-01-02-after")
        head = self.commit()
        report = self.poll()
        self.assertEqual(report["result"], "ok")
        self.assertIsNone(report["migrated"])
        since = report["waiting_since"]
        self.assertIsNotNone(since)
        self.assertEqual(self.poll()["waiting_since"], since)
        self.assertEqual(
            report["pending"], {"2026-01-01-wait": "waiting", "2026-01-02-after": "queued"}
        )
        (self.tmp / "ready").touch()
        report = self.poll()
        self.assertEqual(report["migrated"], head)
        self.assertIsNone(report["waiting_since"])
        self.assertEqual(self.ran(), ["2026-01-01-wait"] * 3 + ["2026-01-02-after"])

    def test_waiting_too_long_fails_the_run(self) -> None:
        """A migration that never gets to run is not left as ok."""
        self.migration("2026-01-01-wait", "exit 75")
        self.commit()
        self.poll()
        (self.state / "waiting").write_text("2026-01-01-wait 2026-01-01T00:00:00Z\n")
        report = self.poll(expect=1)
        self.assertEqual(report["result"], "failed")
        self.assertEqual(report["pending"], {"2026-01-01-wait": "waiting"})
        self.assertEqual(report["waiting_since"], "2026-01-01T00:00:00Z")

    def test_failure_fails_the_run_and_is_retried(self) -> None:
        """A failed script runs again, and a fix to it takes effect."""
        self.migration("2026-01-01-broken", "exit 3")
        self.commit()
        report = self.poll(expect=1)
        self.assertEqual(report["result"], "failed")
        self.assertEqual(report["pending"], {"2026-01-01-broken": "failed"})
        self.migration("2026-01-01-broken")
        self.commit()
        self.assertEqual(self.poll()["pending"], {})

    def test_time_limit(self) -> None:
        """A script that hangs is killed."""
        self.env["LAB_MIGRATION_TIMEOUT"] = "1"
        self.migration("2026-01-01-slow", "sleep 60")
        self.commit()
        self.assertEqual(self.poll(expect=1)["pending"], {"2026-01-01-slow": "failed"})

    def test_bad_name_is_not_skipped(self) -> None:
        """A misnamed script fails the run."""
        self.migration("undated")
        self.commit()
        self.assertEqual(self.poll(expect=1)["pending"], {"undated": "failed"})
        self.assertEqual(self.ran(), [])

    def test_changed_poller_applies_every_part_again(self) -> None:
        """The run that installs a new poller carries on with the old code."""
        self.poll()
        records = [self.state / part for part in ("agent", "tunnel", "apps")]
        old = [record.read_text() for record in records]
        poller = self.tmp / "lab-deploy"
        poller.write_text((AGENT / "lab-deploy.sh").read_text() + "# changed\n")
        self.poller = poller
        self.poll()
        for record, before in zip(records, old, strict=True):
            self.assertNotEqual(record.read_text(), before)

    def secret(self, value: str) -> None:
        """Commit the tunnel token, encrypted to the box's key."""
        key = self.tmp / "key"
        if not key.exists():
            subprocess.run(["age-keygen", "-pq", "-o", key], check=True, capture_output=True)
            public = subprocess.run(
                ["age-keygen", "-y", key], check=True, capture_output=True, text=True
            ).stdout
            self.add("deploy/age.recipient", public)
        file = self.origin / "deploy/hosts/lab/secrets/tunnel/TUNNEL_TOKEN.age"
        file.parent.mkdir(parents=True, exist_ok=True)
        subprocess.run(
            ["age", "-e", "-R", self.origin / "deploy/age.recipient", "-o", file],
            input=value.encode(),
            check=True,
        )
        self.commit()

    def tunnel_ups(self) -> int:
        """Count how often the tunnel has been brought up."""
        lines = (self.tmp / "docker.log").read_text().splitlines()
        return sum("-p lab-tunnel" in line and " up " in line for line in lines)

    def test_tunnel_token_follows_git(self) -> None:
        """A new, changed or removed token brings the tunnel up again."""
        env = self.tmp / "env/tunnel.env"
        self.poll()
        self.assertFalse(env.exists())
        for ups, value in enumerate(("first", "second"), start=2):
            self.secret(value)
            self.assertEqual(self.poll()["parts"], {"agent": "ok", "tunnel": "ok", "apps": "ok"})
            self.assertEqual(env.read_text(), f"TUNNEL_TOKEN={value}\n")
            self.assertEqual(self.tunnel_ups(), ups)
        self.poll()
        self.assertEqual(self.tunnel_ups(), 3)
        shutil.rmtree(self.origin / "deploy/hosts/lab/secrets")
        self.commit()
        self.poll()
        self.assertFalse(env.exists())
        self.assertEqual(self.tunnel_ups(), 4)

    def test_status(self) -> None:
        """The status file reports the box, readable by all."""
        self.env["REVISION"] = "a" * 40
        report = self.poll()
        self.assertEqual(report["result"], "ok")
        self.assertEqual(report["parts"], {"agent": "ok", "tunnel": "ok", "apps": "ok"})
        self.assertEqual(report["key"], "unused")
        self.assertEqual(report["unhealthy"], [])
        self.assertEqual(report["images"], {"adonis": "a" * 40})
        self.assertEqual(report["compose"], "2.40.3")
        self.assertFalse(report["reboot_required"])
        self.assertEqual((self.state / "public/status.json").stat().st_mode & 0o777, 0o644)

    def restarts(self) -> int:
        """Count how often the bot has been restarted."""
        lines = (self.tmp / "docker.log").read_text().splitlines()
        return lines.count("restart lab-apps-adonis-1")

    def restarted(self, count: int, ago: int) -> None:
        """Record that the bot was restarted this often, last this long ago."""
        record = self.state / "restarts/some-id"
        record.parent.mkdir(parents=True, exist_ok=True)
        record.write_text(f"{count} {int(time.time()) - ago}\n")

    def test_unhealthy_is_restarted_less_and_less_often(self) -> None:
        """The wait doubles up to an hour, and the run fails all the while."""
        self.env["UNHEALTHY"] = "lab-apps-adonis-1"
        self.poll(expect=1)
        self.poll(expect=1)
        self.assertEqual(self.restarts(), 1)
        waits = (180, 360, 720, 1440, 2880, 3600, 3600)
        for count, wait in enumerate(waits, start=1):
            before = self.restarts()
            self.restarted(count, wait - 90)
            self.poll(expect=1)
            self.assertEqual(self.restarts(), before, count)
            self.restarted(count, wait)
            self.poll(expect=1)
            self.assertEqual(self.restarts(), before + 1, count)

    def test_restarts_are_forgotten_once_healthy_for_a_while(self) -> None:
        """A later failure starts from the shortest wait."""
        record = self.state / "restarts/some-id"
        for health, ago, kept in (
            ("healthy", 300, True),
            ("starting", 900, True),
            ("healthy", 900, False),
        ):
            self.env["HEALTH"] = health
            self.restarted(4, ago)
            self.poll()
            self.assertEqual(record.exists(), kept, (health, ago))

    def prunes(self) -> int:
        """Count how often unused images have been removed."""
        lines = (self.tmp / "docker.log").read_text().splitlines()
        return lines.count("image prune --all --force")

    def test_images_are_pruned_only_after_a_run_that_went_well(self) -> None:
        """A failed run keeps what it pulled, and what a roll back would start."""
        self.env["UP_FAILS"] = "1"
        self.poll(expect=1)
        del self.env["UP_FAILS"]
        self.env["UNHEALTHY"] = "lab-apps-adonis-1"
        self.poll(expect=1)
        self.assertEqual(self.prunes(), 0)
        del self.env["UNHEALTHY"]
        self.poll()
        self.assertEqual(self.prunes(), 1)

    def test_status_is_written_when_the_fetch_fails(self) -> None:
        """A run that stops early still reports."""
        self.poll()
        self.env["LAB_REPO_URL"] = f"file://{self.tmp}/gone"
        done = subprocess.run(["bash", self.poller], env=self.env, capture_output=True, check=False)
        self.assertNotEqual(done.returncode, 0)
        report = json.loads((self.state / "public/status.json").read_text())
        self.assertEqual(report["result"], "failed")


class Repo(unittest.TestCase):
    """What is committed in this repo."""

    def test_migrations_are_named_and_placed_as_the_runner_expects(self) -> None:
        """The runner would not run a script anywhere else."""
        for script in MIGRATIONS.rglob("*.sh"):
            self.assertIn(script.parent.name, ("all", "lab", "lab-micro"), script)
            self.assertRegex(script.name, r"^\d{4}-\d{2}-\d{2}-[a-z0-9-]+\.sh$")

    def test_mounted_files_are_hashed_in_a_label(self) -> None:
        """Compose only recreates a container if its service changes."""
        for compose in (MIGRATIONS.parent / "hosts").glob("*/compose.yaml"):
            text = compose.read_text()
            for source in re.findall(r"^\s*- \./([^:]+):", text, re.MULTILINE):
                digest = hashlib.sha256((compose.parent / source).read_bytes()).hexdigest()[:12]
                self.assertIn(
                    f': "{digest}"',
                    text,
                    f'set a label of the service that mounts {source} in {compose} to "{digest}"',
                )


def run_one(test: unittest.TestCase) -> tuple[bool, str]:
    """Run one test and return whether it passed, and what unittest printed."""
    out = io.StringIO()
    result = unittest.TextTestRunner(stream=out).run(test)
    return result.wasSuccessful(), out.getvalue()


def main() -> int:
    """Run every test, several at once: they spend their time in subprocesses."""
    loader = unittest.defaultTestLoader
    groups = loader.loadTestsFromModule(sys.modules[__name__])
    tests = [cast("unittest.TestCase", t) for g in groups for t in cast("unittest.TestSuite", g)]
    with ThreadPoolExecutor(os.cpu_count()) as pool:
        results = list(pool.map(run_one, tests))
    failures = [out for passed, out in results if not passed]
    sys.stderr.write("".join(failures))
    sys.stderr.write(f"Ran {len(results)} tests, {len(failures)} failed\n")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
