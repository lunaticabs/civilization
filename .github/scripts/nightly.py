"""Choose one published Horizon SDK, then check what the mod tool actually fetched."""
import argparse
import json
import os
from pathlib import Path
import re
import tomllib


def target(sdk):
    if sdk["schema"] != 1:
        raise ValueError("Unsupported Horizon SDK schema")
    pins = {"horizon": sdk["build"]["commit"], "game": sdk["build"]["game"],
            "mixins": sdk["mixins"]["rev"]}
    rust = sdk["toolchain"]["rust"]
    # These values enter Actions outputs, git checkout, and rustup.
    for value, pattern in ((pins["horizon"], r"[a-f0-9]{40}"),
                           (pins["mixins"], r"[a-f0-9]{40}"),
                           (pins["game"], r"[0-9][0-9A-Za-z.-]*"),
                           (rust, r"[0-9]+\.[0-9]+\.[0-9]+")):
        if not isinstance(value, str) or not re.fullmatch(pattern, value):
            raise ValueError("Invalid Nightly SDK metadata")
    return pins, rust


def check(manifest, sdk, *, tag=None, verify=False):
    pins, rust = target(sdk)
    if manifest["api"] != sdk["content_api"]:
        raise ValueError("Review the mod manifest for Horizon's new content API")
    if tag and tag != "v" + manifest["version"]:
        raise ValueError("Release tag must match the mod version in horizon-mod.toml")
    current = all(manifest["native"][key] == value for key, value in pins.items())
    if not current and (tag or verify):
        raise ValueError("Horizon, Minecraft or Mixins pin differs from the SDK. "
                         f"Run cargo horizon-mod update --horizon {pins['horizon']} and commit the pins.")
    return pins, rust, current


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("index", type=Path, nargs="?", default=Path(".horizon/sdk/sdk.json"))
    parser.add_argument("--verify", action="store_true")
    args = parser.parse_args()
    manifest = tomllib.loads(Path("horizon-mod.toml").read_text(encoding="utf-8"))
    tag = os.environ["GITHUB_REF_NAME"] if os.getenv("GITHUB_REF_TYPE") == "tag" else None
    pins, rust, current = check(manifest, json.loads(args.index.read_bytes()),
                                tag=tag, verify=args.verify)
    revision = pins["horizon"]
    summary = f"Minecraft `{pins['game']}` · Horizon `{revision}` · Mixins `{pins['mixins']}` · Rust `{rust}`"
    print(summary)
    if args.verify:
        if (revision, rust) != (os.environ["SDK_REV"], os.environ["RUSTUP_TOOLCHAIN"]):
            raise ValueError("Fetched SDK differs from the Nightly selected for this run")
        return
    if not current:
        print(f"::warning file=horizon-mod.toml::Testing Nightly in a disposable checkout. "
              f"Before tagging, run cargo horizon-mod update --horizon {revision}")
    with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as output:
        print(f"revision={revision}\nrust={rust}\ncurrent={str(current).lower()}", file=output)
    with open(os.environ["GITHUB_STEP_SUMMARY"], "a", encoding="utf-8") as report:
        print(summary, file=report)
        if not current:
            print("\nTesting an SDK update. No release artifact will be uploaded.", file=report)


if __name__ == "__main__":
    main()
