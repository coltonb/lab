# /// script
# requires-python = ">=3.14"
# dependencies = []
# ///
"""Tests for pin-image.sh, on throwaway git repos.

Run them with: uv run --script <this file>
"""

import os
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path
from typing import override

SCRIPT = Path(__file__).resolve().parents[1] / "scripts" / "pin-image.sh"
IMAGE = "ghcr.io/someone/app"
OTHER = "ghcr.io/someone/app-two"
COMPOSE = "deploy/hosts/lab/compose.yaml"
OLD = "sha256:" + "a" * 64
NEW = "sha256:" + "b" * 64

# A git hook sets these to point at this repo, where the tests' commits must not go.
for name in [name for name in os.environ if name.startswith("GIT_")]:
    del os.environ[name]


def git(repo: Path, *args: str) -> str:
    """Run git in a repo and return its output."""
    identity = ["-c", "user.name=test", "-c", "user.email=test@example.com"]
    return subprocess.run(
        ["git", "-C", repo, *identity, *args], check=True, capture_output=True, text=True
    ).stdout.strip()


class PinImage(unittest.TestCase):
    """A main with two pinned images, and the clone that the workflow pushes from."""

    @override
    def setUp(self) -> None:
        """Make main and clone it."""
        self.tmp = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.tmp)
        self.origin = self.tmp / "origin.git"
        self.author = self.tmp / "author"
        self.clone = self.tmp / "clone"
        subprocess.run(
            ["git", "init", "--quiet", "--bare", "--initial-branch=main", self.origin], check=True
        )
        subprocess.run(
            ["git", "clone", "--quiet", self.origin, self.author], check=True, capture_output=True
        )
        self.first = self.commit("source", "1")
        self.write(
            COMPOSE,
            f"services:\n  app:\n    image: {IMAGE}:{self.first}@{OLD}\n"
            f"  two:\n    image: {OTHER}:{self.first}@{OLD}\n",
        )
        self.push("pin")
        self.second = self.commit("source", "2")
        subprocess.run(["git", "clone", "--quiet", self.origin, self.clone], check=True)

    def write(self, path: str, text: str) -> None:
        """Write a file in the author's clone."""
        file = self.author / path
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_text(text)

    def push(self, message: str) -> str:
        """Commit everything to main and return the sha."""
        git(self.author, "add", "--all")
        git(self.author, "commit", "--quiet", f"--message={message}")
        git(self.author, "push", "--quiet", "origin", "HEAD:main")
        return git(self.author, "rev-parse", "HEAD")

    def commit(self, path: str, text: str) -> str:
        """Write one file to main."""
        self.write(path, text)
        return self.push(path)

    def pin(
        self, commit: str, digest: str = NEW, image: str = IMAGE, expect: int = 0
    ) -> subprocess.CompletedProcess[str]:
        """Run the script in the clone."""
        done = subprocess.run(
            ["bash", SCRIPT, image, commit, digest],
            cwd=self.clone,
            env=os.environ | {"PIN_RETRY_SECONDS": "0"},
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertEqual(done.returncode, expect, done.stdout + done.stderr)
        return done

    def compose(self) -> str:
        """Read the compose file on main."""
        return git(self.origin, "show", f"main:{COMPOSE}")

    def head(self) -> str:
        """Return main's commit."""
        return git(self.origin, "rev-parse", "main")

    def test_pins_a_later_build_and_only_that_image(self) -> None:
        """The other image keeps its pin."""
        self.pin(self.second)
        self.assertIn(f"image: {IMAGE}:{self.second}@{NEW}\n", self.compose())
        self.assertIn(f"image: {OTHER}:{self.first}@{OLD}", self.compose())
        self.assertEqual(
            git(self.origin, "log", "-1", "--format=%s", "main"),
            f"fix(deploy): pin app built from {self.second[:7]}",
        )

    def test_never_goes_back(self) -> None:
        """A build that finishes after a newer one changes nothing."""
        third = self.commit("source", "3")
        self.pin(third)
        head = self.head()
        self.pin(self.second, OLD)
        self.assertEqual(self.head(), head)

    def test_same_commit_changes_nothing(self) -> None:
        """A second run for a commit that is pinned leaves the digest."""
        self.pin(self.second)
        head = self.head()
        self.pin(self.second, OLD)
        self.assertEqual(self.head(), head)

    def test_retries_when_main_moves(self) -> None:
        """A push that loses a race starts again from the new main."""
        # Refuse the first push, after putting another commit on main.
        racer = self.commit("other", "x")
        git(self.origin, "update-ref", "refs/heads/main", f"{racer}~1")
        hook = self.origin / "hooks" / "pre-receive"
        hook.write_text(
            "#!/bin/sh\n"
            "[ -e raced ] && exit 0\n"
            "touch raced\n"
            f"env -u GIT_QUARANTINE_PATH git update-ref refs/heads/main {racer}\n"
            "exit 1\n"
        )
        hook.chmod(0o755)
        self.pin(self.second)
        self.assertEqual(git(self.origin, "rev-parse", "main~1"), racer)
        self.assertIn(f"{IMAGE}:{self.second}@{NEW}", self.compose())

    def test_fails_when_it_cannot_push(self) -> None:
        """A refused push fails the run."""
        hook = self.origin / "hooks" / "pre-receive"
        hook.write_text("#!/bin/sh\nexit 1\n")
        hook.chmod(0o755)
        head = self.head()
        self.pin(self.second, expect=1)
        self.assertEqual(self.head(), head)

    def test_an_image_nothing_pins_is_not_an_error(self) -> None:
        """A new app is pinned by hand the first time."""
        head = self.head()
        done = self.pin(self.second, image="ghcr.io/someone/new")
        self.assertIn("No compose file pins", done.stdout)
        self.assertEqual(self.head(), head)

    def test_refuses_what_is_not_a_digest(self) -> None:
        """Nothing else gets into a file that runs on the VMs."""
        head = self.head()
        self.pin(self.second, f"{NEW}\n    privileged: true", expect=1)
        self.assertEqual(self.head(), head)


if __name__ == "__main__":
    unittest.main()
