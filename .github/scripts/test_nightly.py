import unittest

from nightly import check


class NightlyTests(unittest.TestCase):
    def setUp(self):
        self.sdk = {"schema": 1, "content_api": "0.2",
                    "build": {"commit": "a" * 40, "game": "26.4.1"},
                    "mixins": {"rev": "b" * 40}, "toolchain": {"rust": "1.99.1"}}
        self.mod = {"api": "0.2", "version": "0.2.0",
                    "native": {"horizon": "a" * 40, "mixins": "b" * 40, "game": "26.4.1"}}

    def test_release_requires_all_three_pins(self):
        self.assertTrue(check(self.mod, self.sdk, tag="v0.2.0")[2])
        for key in ("game", "horizon", "mixins"):
            mod = {**self.mod, "native": {**self.mod["native"], key: "old"}}
            with self.subTest(key=key):
                self.assertFalse(check(mod, self.sdk)[2])
                with self.assertRaises(ValueError):
                    check(mod, self.sdk, tag="v0.2.0")
                with self.assertRaises(ValueError):
                    check(mod, self.sdk, verify=True)

    def test_new_minecraft_and_rust_follow_the_sdk(self):
        self.sdk["build"]["game"] = "27.1"
        self.sdk["toolchain"]["rust"] = "1.100.0"
        pins, rust, current = check(self.mod, self.sdk)
        self.assertEqual((pins["game"], rust, current), ("27.1", "1.100.0", False))

    def test_wrong_version_and_unknown_api_fail(self):
        with self.assertRaises(ValueError):
            check(self.mod, self.sdk, tag="v0.3.0")
        self.sdk["content_api"] = "0.3"
        with self.assertRaises(ValueError):
            check(self.mod, self.sdk)

    def test_reject_ambiguous_revision_or_extra_output(self):
        for value in ("nightly", "a" * 7, "a" * 40 + "\ncurrent=true"):
            self.sdk["build"]["commit"] = value
            with self.assertRaises(ValueError):
                check(self.mod, self.sdk)
