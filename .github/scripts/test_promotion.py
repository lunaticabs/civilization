"""Exercise the actual commit and push against a disposable local bare remote."""
import os
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

import nightly


def git(*args):
    return subprocess.check_output(["git", *args], text=True).strip()


class PromotionTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.addCleanup(os.chdir, Path.cwd())
        os.chdir(tmp.name)
        git("init", "--quiet", "-b", "master")
        git("config", "user.name", "Test")
        git("config", "user.email", "test@example.invalid")
        git("config", "commit.gpgSign", "false")
        text = ('id = "civilization"\napi = "0.2"\n[native]\ngame = "26.4.1"\n'
                f'horizon = "{"a" * 40}"\nmixins = "{"b" * 40}"\n')
        Path("horizon-mod.toml").write_text(text)
        Path("Cargo.lock").write_text("version = 3\n")
        git("add", *nightly.FILES)
        git("commit", "-qm", "base")
        self.base = git("rev-parse", "HEAD")
        git("clone", "--quiet", "--bare", ".", "remote.git")
        git("remote", "add", "origin", str(Path("remote.git").resolve()))

        self.sdk = {"schema": 1, "content_api": "0.2", "build": {"commit": "c" * 40, "game": "27.1"},
                    "mixins": {"rev": "d" * 40}, "toolchain": {"rust": "1.99.1"}}
        nightly.BUNDLE.mkdir(parents=True)
        self.candidate = nightly.BUNDLE / "horizon-mod.toml"
        self.candidate.write_text(text.replace("26.4.1", "27.1").replace("a" * 40, "c" * 40)
                                  .replace("b" * 40, "d" * 40))
        (nightly.BUNDLE / "Cargo.lock").write_text("version = 4\n")
        env = patch.dict(os.environ, GITHUB_SHA=self.base, GITHUB_REF="refs/heads/master",
                         GITHUB_EVENT_NAME="schedule", SDK_REV="c" * 40, SDK_RUST="1.99.1",
                         EXPECTED_DIGEST=nightly.digest(nightly.BUNDLE), GITHUB_RUN_ID="1",
                         GITHUB_REPOSITORY="owner/repo", GITHUB_SERVER_URL="https://example.invalid")
        env.start()
        self.addCleanup(env.stop)
        index = patch.object(nightly, "download_index", return_value=self.sdk)
        index.start()
        self.addCleanup(index.stop)

    def remote(self):
        return git("ls-remote", "origin", "refs/heads/master").split()[0]

    def test_only_the_tested_manifest_and_lock_are_pushed(self):
        (nightly.BUNDLE / "extra").write_text("not a build input")
        nightly.promote()
        self.assertEqual(self.remote(), git("rev-parse", "HEAD"))
        self.assertEqual(git("rev-parse", "HEAD^"), self.base)
        self.assertEqual(set(git("diff", "--name-only", self.base, "HEAD").splitlines()),
                         set(nightly.FILES))
        self.assertEqual(nightly.digest(), os.environ["EXPECTED_DIGEST"])

    def test_never_push_an_untested_base(self):
        git("commit", "--allow-empty", "-qm", "other change")
        git("push", "--quiet", "origin", "master")
        other = self.remote()
        git("checkout", "--quiet", "--detach", self.base)
        with self.assertRaisesRegex(SystemExit, "master changed"):
            nightly.promote()
        self.assertEqual(self.remote(), other)

    def test_no_commit_for_wrong_trigger_or_newer_nightly(self):
        for event in ("pull_request", "workflow_dispatch", "push"):
            with patch.dict(os.environ, GITHUB_EVENT_NAME=event), self.assertRaises(ValueError):
                nightly.promote()
        with patch.dict(os.environ, GITHUB_REF="refs/heads/dev"), self.assertRaises(ValueError):
            nightly.promote()
        self.sdk["build"]["commit"] = "e" * 40
        with self.assertRaisesRegex(SystemExit, "Nightly changed"):
            nightly.promote()
        self.assertEqual(self.remote(), self.base)

    def test_reject_lock_tampering_and_unrelated_manifest_edits(self):
        (nightly.BUNDLE / "Cargo.lock").write_text("version = 3\n")
        with self.assertRaisesRegex(ValueError, "candidate differs"):
            nightly.promote()
        self.candidate.write_text(self.candidate.read_text().replace("civilization", "unexpected"))
        os.environ["EXPECTED_DIGEST"] = nightly.digest(nightly.BUNDLE)
        with self.assertRaisesRegex(ValueError, "Unexpected change"):
            nightly.promote()
        self.assertEqual(self.remote(), self.base)
