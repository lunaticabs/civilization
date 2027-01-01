"""Resolve Nightly, pass a single candidate between jobs, and guard SDK commits."""
import argparse
import hashlib
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tomllib

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "scripts"))
from toolchain import download_index, local_sdk, manifest, matches, target

FILES = ("horizon-mod.toml", "Cargo.lock")
BUNDLE = Path("target/sdk-update")


def check(mod, sdk, *, tag=None, verify=False):
    pins, rust = target(sdk)
    if tag and tag != "v" + mod["version"]:
        raise ValueError("Release tag must match the mod version in horizon-mod.toml")
    current = matches(mod, sdk)
    if not current and (tag or verify):
        raise ValueError("Horizon, Minecraft or Mixins pin differs from the SDK. "
                         f"Run cargo horizon-mod update --horizon {pins['horizon']} and commit the pins.")
    return pins, rust, current


def output(**values):
    with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as file:
        for name, value in values.items():
            print(f"{name}={value}", file=file)


def select():
    tag = os.environ["GITHUB_REF_NAME"] if os.getenv("GITHUB_REF_TYPE") == "tag" else None
    pins, rust, current = check(manifest(), download_index("nightly"), tag=tag)
    summary = f"Minecraft `{pins['game']}` · Horizon `{pins['horizon']}` · Mixins `{pins['mixins']}` · Rust `{rust}`"
    print(summary)
    event = os.environ["GITHUB_EVENT_NAME"]
    # Manual runs exercise the candidate path even if the repository is current.
    candidate = not current or event == "workflow_dispatch"
    output(revision=pins["horizon"], rust=rust, current=str(current).lower(),
           candidate=str(candidate).lower())
    with open(os.environ["GITHUB_STEP_SUMMARY"], "a", encoding="utf-8") as report:
        print(summary, file=report)
        if current and event == "schedule":
            print("\nAlready current. No rebuild or commit needed.", file=report)
        elif candidate:
            print("\nTesting the Nightly candidate. Only scheduled runs may update master.", file=report)


def digest(folder=Path(".")):
    # Git for Windows may check out text files with CRLF.
    h = hashlib.sha256()
    for name in FILES:
        path = folder / name
        if not path.is_file() or path.is_symlink():
            raise ValueError(f"Expected a regular file: {path}")
        h.update(hashlib.sha256(path.read_bytes().replace(b"\r\n", b"\n")).digest())
    return h.hexdigest()


def validate_update(before, after, sdk):
    """Only [native] game/horizon/mixins may change in the manifest."""
    pins, _ = target(sdk)
    expected = {**before, "native": {**before["native"], **pins}}
    if after != expected or not matches(after, sdk):
        raise ValueError("Unexpected change to horizon-mod.toml")


def verify():
    sdk = local_sdk(os.environ["SDK_REV"])
    if not sdk or not (target(sdk)[1] == os.environ["RUSTUP_TOOLCHAIN"] == os.environ["SDK_RUST"]):
        raise ValueError("Installed SDK differs from the selected Nightly")
    original = subprocess.check_output(["git", "show", "HEAD:horizon-mod.toml"])
    validate_update(tomllib.loads(original.decode()), manifest(), sdk)
    if digest() != os.environ["EXPECTED_DIGEST"]:
        raise ValueError("The manifest or Cargo.lock changed during CI")


def restore():
    if digest(BUNDLE) != os.environ["EXPECTED_DIGEST"]:
        raise ValueError("The downloaded candidate differs from the prepared files")
    for name in FILES:
        shutil.copyfile(BUNDLE / name, name)


def promote():
    if (os.environ["GITHUB_EVENT_NAME"], os.environ["GITHUB_REF"]) != ("schedule", "refs/heads/master"):
        raise ValueError("Only a scheduled master run may commit")
    base = os.environ["GITHUB_SHA"]

    def git(*args):
        return subprocess.check_output(["git", *args], text=True).strip()

    if git("rev-parse", "HEAD") != base or git("status", "--porcelain", "--untracked-files=no"):
        raise ValueError("Expected a clean checkout of the tested commit")
    sdk = download_index("nightly")
    pins, rust = target(sdk)
    if (pins["horizon"], rust) != (os.environ["SDK_REV"], os.environ["SDK_RUST"]):
        sys.exit("Nightly changed during CI. Leaving master unchanged.")
    before = manifest()
    restore()
    validate_update(before, manifest(), sdk)
    if matches(before, sdk):
        raise ValueError("Refusing to commit without an SDK update")
    git("add", "--", *FILES)
    if git("ls-remote", "--exit-code", "origin", "refs/heads/master").split()[0] != base:
        sys.exit("master changed during CI. Leaving it unchanged.")
    title = f"Update Horizon SDK to {pins['horizon'][:7]} (Minecraft {pins['game']})"
    proof = f"{os.environ['GITHUB_SERVER_URL']}/{os.environ['GITHUB_REPOSITORY']}/actions/runs/{os.environ['GITHUB_RUN_ID']}"
    git("-c", "user.name=github-actions[bot]", "-c",
        "user.email=41898282+github-actions[bot]@users.noreply.github.com",
        "commit", "-m", title, "-m", f"Tested on Linux, macOS and Windows. {proof}", "--", *FILES)
    # A concurrent push between ls-remote and push is rejected as non-fast-forward.
    git("push", "origin", "HEAD:refs/heads/master")
    print(title, git("rev-parse", "HEAD"))


if __name__ == "__main__":
    commands = {"select": select, "snapshot": lambda: output(digest=digest()),
                "restore": restore, "verify": verify, "promote": promote}
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("command", choices=commands)
    try:
        commands[parser.parse_args().command]()
    except (OSError, KeyError, ValueError, subprocess.CalledProcessError) as error:
        sys.exit(f"Nightly: {error}")
