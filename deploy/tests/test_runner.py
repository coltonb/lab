# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Tests for runner.py and how the poller calls it: uv run --script <this file>

Uses real git and bash on a throwaway repo, with a stand-in for docker.
"""

import json
import os
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

AGENT = Path(__file__).resolve().parents[1] / "agent"
MIGRATIONS = AGENT.parent / "migrations"

# A git hook sets these to point at this repo, where the tests' commits must not go.
for name in [name for name in os.environ if name.startswith("GIT_")]:
    del os.environ[name]

STUB_DOCKER = """#!/usr/bin/env bash
case "$*" in
  "compose version --short") echo 2.40.3 ;;
  *"config --services") echo nginx ;;
  "inspect "*) exit 1 ;;
esac
"""


class Box(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.tmp)
        self.origin = self.tmp / "origin"
        self.state = self.tmp / "state"
        self.log = self.tmp / "log"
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
            "LAB_UV": shutil.which("uv"),
            "LAB_UV_CACHE": str(self.tmp / "uv-cache"),
            "LAB_REBOOT_REQUIRED": str(self.tmp / "reboot-required"),
            "LOG": str(self.log),
        }

    def executable(self, path, text):
        path.write_text(text)
        path.chmod(0o755)

    def git(self, *args):
        identity = ["-c", "user.name=test", "-c", "user.email=test@example.com"]
        return subprocess.run(
            ["git", "-C", self.origin, *identity, *args],
            check=True,
            capture_output=True,
            text=True,
        ).stdout.strip()

    def add(self, path, text):
        file = self.origin / path
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_text(text)

    def commit(self):
        self.git("add", "--all")
        self.git("commit", "--quiet", "--message=change")
        return self.git("rev-parse", "HEAD")

    def migration(self, name, body="", box="lab"):
        self.add(f"deploy/migrations/{box}/{name}.sh", f'echo {name} >> "$LOG"\n{body}\n')

    def poll(self, expect=0):
        done = subprocess.run(
            ["bash", AGENT / "lab-deploy.sh"],
            env=self.env,
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertEqual(done.returncode, expect, done.stdout + done.stderr)
        return json.loads((self.state / "public/status.json").read_text())

    def ran(self):
        return self.log.read_text().split() if self.log.exists() else []

    def test_existing_box_runs_all_once_in_name_order(self):
        self.migration("2026-01-02-second")
        self.migration("2026-01-01-first", box="all")
        self.migration("2026-01-03-other-box", box="lab-micro")
        head = self.commit()
        report = self.poll()
        self.poll()
        self.assertEqual(self.ran(), ["2026-01-01-first", "2026-01-02-second"])
        self.assertEqual(report["migrated"], head)
        self.assertEqual(report["pending"], {})

    def test_new_box_skips_what_was_there(self):
        self.migration("2026-01-01-old")
        installed = self.commit()
        self.state.mkdir()
        (self.state / "migrated").write_text(installed + "\n")
        self.migration("2026-01-02-new")
        self.commit()
        self.poll()
        self.assertEqual(self.ran(), ["2026-01-02-new"])

    def test_recorded_commit_is_fetched_by_a_shallow_checkout(self):
        self.state.mkdir()
        (self.state / "migrated").write_text(self.first + "\n")
        self.migration("2026-01-01-one")
        self.commit()
        self.poll()
        self.assertEqual(self.ran(), ["2026-01-01-one"])

    def test_waiting_holds_back_the_rest_without_failing_the_run(self):
        self.migration("2026-01-01-wait", f'[[ -e "{self.tmp}/ready" ]] || exit 75')
        self.migration("2026-01-02-after")
        head = self.commit()
        report = self.poll()
        self.assertEqual(report["result"], "ok")
        self.assertIsNone(report["migrated"])
        self.assertEqual(
            report["pending"], {"2026-01-01-wait": "waiting", "2026-01-02-after": "queued"}
        )
        (self.tmp / "ready").touch()
        self.assertEqual(self.poll()["migrated"], head)
        self.assertEqual(self.ran(), ["2026-01-01-wait"] * 2 + ["2026-01-02-after"])

    def test_failure_fails_the_run_and_is_retried(self):
        self.migration("2026-01-01-broken", "exit 3")
        self.commit()
        report = self.poll(expect=1)
        self.assertEqual(report["result"], "failed")
        self.assertEqual(report["pending"], {"2026-01-01-broken": "failed"})
        self.migration("2026-01-01-broken")
        self.commit()
        self.assertEqual(self.poll()["pending"], {})

    def test_time_limit(self):
        self.env["LAB_MIGRATION_TIMEOUT"] = "1"
        self.migration("2026-01-01-slow", "sleep 60")
        self.commit()
        self.assertEqual(self.poll(expect=1)["pending"], {"2026-01-01-slow": "failed"})

    def test_bad_name_is_not_skipped(self):
        self.migration("undated")
        self.commit()
        self.assertEqual(self.poll(expect=1)["pending"], {"undated": "failed"})
        self.assertEqual(self.ran(), [])

    def test_status(self):
        report = self.poll()
        self.assertEqual(report["result"], "ok")
        self.assertEqual(report["parts"], {"agent": "ok", "tunnel": "ok", "apps": "ok"})
        self.assertEqual(report["key"], "unused")
        self.assertEqual(report["unhealthy"], [])
        self.assertEqual(report["compose"], "2.40.3")
        self.assertFalse(report["reboot_required"])
        self.assertEqual((self.state / "public/status.json").stat().st_mode & 0o777, 0o644)

    def test_status_is_written_when_the_fetch_fails(self):
        self.poll()
        self.env["LAB_REPO_URL"] = f"file://{self.tmp}/gone"
        done = subprocess.run(
            ["bash", AGENT / "lab-deploy.sh"], env=self.env, capture_output=True, check=False
        )
        self.assertNotEqual(done.returncode, 0)
        report = json.loads((self.state / "public/status.json").read_text())
        self.assertEqual(report["result"], "failed")


class Repo(unittest.TestCase):
    def test_migrations_are_named_and_placed_as_the_runner_expects(self):
        for script in MIGRATIONS.rglob("*.sh"):
            self.assertIn(script.parent.name, ("all", "lab", "lab-micro"), script)
            self.assertRegex(script.name, r"^\d{4}-\d{2}-\d{2}-[a-z0-9-]+\.sh$")


if __name__ == "__main__":
    unittest.main()
