import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import nightly
import toolchain


class ToolchainTests(unittest.TestCase):
    def setUp(self):
        self.sdk = {"schema": 1, "content_api": "0.2",
                    "build": {"commit": "a" * 40, "game": "26.4.1"},
                    "mixins": {"rev": "b" * 40}, "toolchain": {"rust": "1.99.1"}}
        self.pins, _ = toolchain.target(self.sdk)
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.addCleanup(os.chdir, Path.cwd())
        os.chdir(tmp.name)
        env = patch.dict(os.environ, RUSTUP_TOOLCHAIN="stable")
        env.start()
        self.addCleanup(env.stop)
        mod = patch.object(toolchain, "manifest", return_value={"api": "0.2", "native": self.pins})
        mod.start()
        self.addCleanup(mod.stop)

    def test_warm_sync_needs_no_install_or_network(self):
        folder = toolchain.TOOLS / self.pins["horizon"] / "bin"
        folder.mkdir(parents=True)
        (folder / toolchain.EXE).touch()
        with (patch.object(toolchain, "local_sdk", return_value=self.sdk),
              patch.object(toolchain, "rust_ready", return_value=True),
              patch.object(toolchain, "download_index") as fetch,
              patch.object(toolchain.subprocess, "run") as run):
            toolchain.sync()
            fetch.assert_not_called()
            run.assert_not_called()
        self.assertEqual(os.environ["RUSTUP_TOOLCHAIN"], "1.99.1")
        self.assertEqual(os.environ["PATH"].split(os.pathsep)[0], str(folder.resolve()))

    def test_cold_sync_follows_the_repository_not_latest(self):
        sha = self.pins["horizon"]
        with (patch.object(toolchain, "local_sdk", side_effect=[None, self.sdk]),
              patch.object(toolchain, "rust_ready", return_value=False),
              patch.object(toolchain, "download_index", return_value=self.sdk) as fetch,
              patch.object(toolchain, "install_cli") as install,
              patch.object(toolchain.subprocess, "run") as run):
            toolchain.sync()
            fetch.assert_called_once_with("sdk-" + sha)
            install.assert_called_once_with(sha, (toolchain.TOOLS / sha).resolve())
            self.assertEqual(run.call_args_list[0].args[0][:4], ["rustup", "toolchain", "install", "1.99.1"])
            self.assertEqual(run.call_args.args[0], ["cargo", "horizon-mod", "check"])

    def test_reject_wrong_build_before_install(self):
        self.sdk["build"]["commit"] = "c" * 40
        with (patch.object(toolchain, "local_sdk", return_value=None),
              patch.object(toolchain, "download_index", return_value=self.sdk),
              patch.object(toolchain, "install_cli") as install, self.assertRaises(ValueError)):
            toolchain.sync()
        install.assert_not_called()

    def test_release_date_is_the_launchers_not_the_commit_date(self):
        tag = "nightly-2027-01-02-aaaaaaa"
        releases = [{"tag": tag, "available_here": True},
                    {"tag": "nightly-2027-01-03-ccccccc", "available_here": True}]
        self.assertEqual(toolchain.release_tag(releases, "a" * 40), tag)
        with self.assertRaises(ValueError):
            toolchain.release_tag(releases * 2, "a" * 40)

    def test_unchanged_daily_run_does_not_prepare_a_candidate(self):
        with (patch.object(nightly, "download_index", return_value=self.sdk),
              patch.object(nightly, "manifest", return_value=toolchain.manifest()),
              patch.dict(os.environ, GITHUB_EVENT_NAME="schedule", GITHUB_REF_TYPE="branch",
                         GITHUB_OUTPUT="out", GITHUB_STEP_SUMMARY="summary")):
            nightly.select()
        self.assertIn("candidate=false", Path("out").read_text())
        self.assertIn("current=true", Path("out").read_text())
