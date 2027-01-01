"""Project-local Horizon tools for Make and GitHub Actions. Run from the repo root."""
import argparse
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile


def python312():
    """Allow a stock macOS python3 to start the same Python as the CI runners."""
    if sys.version_info[:2] == (3, 12):
        return
    python = shutil.which("python3.12")
    if not python and shutil.which("uv"):
        cmd = ["uv", "python", "find", "--no-cache", "--no-project", "3.12"]
        found = subprocess.run(cmd, capture_output=True, text=True)
        if found.returncode and sys.argv[1:2] != ["doctor"]:
            subprocess.run(["uv", "python", "install", "3.12", "--no-bin"], check=True)
            found = subprocess.run(cmd, capture_output=True, text=True)
        if found.returncode == 0:
            python = found.stdout.strip()
    if not python:
        sys.exit("Install Python 3.12 or uv to run the Civilization toolchain.")
    os.execv(python, [python, *sys.argv])


if __name__ == "__main__":
    python312()

import tomllib

SDK = Path(".horizon/sdk")
TOOLS = Path(".horizon/tools")
TARGET = "wasm32-unknown-unknown"
REPOSITORY = "https://github.com/horizon-rust/horizon"
EXE = "cargo-horizon-mod" + (".exe" if os.name == "nt" else "")


def manifest():
    return tomllib.loads(Path("horizon-mod.toml").read_text(encoding="utf-8"))


def revision(value):
    if not isinstance(value, str) or not re.fullmatch(r"[a-f0-9]{40}", value):
        raise ValueError("Expected a full Horizon revision")
    return value


def target(sdk):
    if sdk["schema"] != 1:
        raise ValueError("Unsupported Horizon SDK schema")
    pins = {"horizon": revision(sdk["build"]["commit"]), "game": sdk["build"]["game"],
            "mixins": revision(sdk["mixins"]["rev"])}
    rust = sdk["toolchain"]["rust"]
    if not re.fullmatch(r"[0-9][0-9A-Za-z.-]*", pins["game"]) or not re.fullmatch(r"\d+\.\d+\.\d+", rust):
        raise ValueError("Invalid Minecraft or Rust version in the SDK")
    return pins, rust


def matches(mod, sdk):
    if mod["api"] != sdk["content_api"]:
        raise ValueError("Review the mod manifest for Horizon's new content API")
    pins, _ = target(sdk)
    return all(mod["native"][key] == value for key, value in pins.items())


def download_index(tag):
    return json.loads(subprocess.check_output([
        "curl", "-fsSL", "--retry", "4", "--max-time", "60",
        f"{REPOSITORY}/releases/download/{tag}/sdk.json",
    ]))


def local_sdk(sha):
    try:
        index = json.loads((SDK / "sdk.json").read_bytes())
        if ((SDK / "build").read_text().strip() == sha == index["build"]["commit"]
                and (SDK / "api/crates/horizon-mod-api/Cargo.toml").is_file()
                and (SDK / "surface.json").is_file()):
            return index
    except (OSError, KeyError, ValueError):
        pass
    return None


def rust_ready(rust):
    probe = subprocess.run(["rustup", "component", "list", "--installed", "--toolchain", rust],
                           capture_output=True, text=True)
    names = probe.stdout.splitlines()
    return (probe.returncode == 0 and f"rust-std-{TARGET}" in names
            and all(any(n.startswith(c + "-") for n in names) for c in ("rustfmt", "clippy")))


def install_cli(sha, folder):
    # A shallow checkout keeps old game history out of the Cargo cache.
    folder.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="civ-tool-") as source:
        def git(*args):
            return subprocess.check_output(["git", "-C", source, *args], text=True).strip()

        git("init", "--quiet")
        git("fetch", "--no-tags", "--depth=1", REPOSITORY + ".git", sha)
        if git("rev-parse", "FETCH_HEAD") != sha:
            raise ValueError("Unexpected Horizon checkout")
        git("checkout", "--quiet", "--detach", "FETCH_HEAD")
        subprocess.run(["cargo", "install", "--locked", "--debug", "--root", str(folder),
                        "--path", str(Path(source) / "crates/cargo-horizon-mod")],
                       check=True, env=dict(os.environ, CARGO_PROFILE_DEV_DEBUG="0"))


def sync(*, upgrade=None, check=False):
    mod = manifest()
    sha = revision(upgrade or mod["native"]["horizon"])
    cached = local_sdk(sha)
    index = cached or download_index(f"sdk-{sha}")
    pins, rust = target(index)
    if pins["horizon"] != sha or (not matches(mod, index) and not upgrade):
        raise ValueError("SDK and horizon-mod.toml disagree on Horizon, Minecraft or Mixins")
    if not rust_ready(rust):
        subprocess.run(["rustup", "toolchain", "install", rust, "--profile", "minimal",
                        "--component", "clippy,rustfmt", "--target", TARGET, "--no-self-update"],
                       check=True)
    os.environ["RUSTUP_TOOLCHAIN"] = rust
    folder = (TOOLS / sha).resolve()
    if not (folder / "bin" / EXE).is_file():
        install_cli(sha, folder)
    os.environ["PATH"] = os.pathsep.join([str(folder / "bin"), str(Path(sys.executable).parent),
                                          os.environ["PATH"]])
    if upgrade and not matches(mod, index):
        subprocess.run(["cargo", "horizon-mod", "update", "--horizon", sha], check=True)
    if not cached or check or upgrade:
        # The official tool verifies the signed SDK and installs the API sources.
        subprocess.run(["cargo", "horizon-mod", "check"], check=True)
    verified = local_sdk(sha)
    if not verified or target(verified) != (pins, rust) or not matches(manifest(), verified):
        raise ValueError("Installed SDK differs from the requested build")
    return folder / "bin", rust


def release_tag(versions, sha):
    candidates = [v["tag"] for v in versions if v["available_here"] and
                  re.fullmatch(r"nightly-\d{4}-\d{2}-\d{2}-" + revision(sha)[:7], v["tag"])]
    if len(candidates) != 1:
        raise ValueError(f"No unique client for Horizon {sha} on this platform")
    return candidates[0]


def install_client(versions):
    """Fetch a missing game build without selecting it for a player's instance."""
    sha = manifest()["native"]["horizon"]
    launcher = "horizon-launcher"
    versions.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=versions.parent) as tmp:
        home = Path(tmp) / "launcher"
        isolated = dict(os.environ, HORIZON_LAUNCHER_HOME=str(home),
                        HORIZON_HOME=str(Path(tmp) / "game"))
        releases = subprocess.check_output([launcher, "versions", "--json"], env=isolated)
        name = release_tag(json.loads(releases), sha)
        destination = versions / name
        if destination.exists():
            return
        help_text = subprocess.check_output([launcher, "install", "--help"], text=True)
        if "--download-only" in help_text:
            subprocess.run([launcher, "install", name, "--download-only"], check=True)
        else:
            # Older launchers select the installation and may prune other builds.
            # Keep both changes in the temporary profile. Move only the verified build.
            subprocess.run([launcher, "install", name], env=isolated, check=True)
            source = home / "versions" / name
            if not (source / ".installed").is_file() or destination.exists():
                raise ValueError(f"Cannot install {name} into {versions}")
            source.rename(destination)
        if not (destination / ".installed").is_file():
            raise ValueError(f"Launcher did not install {name} under {versions}. Check VERSIONS.")


def doctor():
    mod = manifest()
    sha = revision(mod["native"]["horizon"])
    print(f"Horizon {sha} / Minecraft {mod['native']['game']} / Python {sys.version.split()[0]}")
    index = local_sdk(sha)
    ready = bool(index and matches(mod, index))
    print("SDK:", "ready" if ready else "missing or mismatched")
    cli = TOOLS / sha / "bin" / EXE
    print("Project CLI:", cli if cli.is_file() else "missing")
    if index:
        _, rust = target(index)
        ready = ready and bool(shutil.which("rustup")) and rust_ready(rust)
        print(f"Rust {rust} + rustfmt + clippy + {TARGET}:", "ready" if ready else "incomplete")
    if not ready or not cli.is_file():
        sys.exit("Run make sync to prepare the build tools.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("command", choices=["doctor", "sync", "ci", "run", "client"])
    parser.add_argument("--upgrade", type=revision)
    parser.add_argument("arguments", nargs="*")
    args = parser.parse_args()
    if args.command == "doctor":
        return doctor()
    if args.command == "client":
        if len(args.arguments) != 1:
            parser.error("client requires the launcher's versions directory")
        return install_client(Path(args.arguments[0]).resolve())
    if args.command == "run" and not args.arguments:
        parser.error("run requires a command")
    if args.upgrade and (args.command != "ci" or os.getenv("GITHUB_ACTIONS") != "true"):
        parser.error("--upgrade is reserved for a disposable CI checkout")
    binary, rust = sync(upgrade=args.upgrade, check=args.command == "ci")
    if args.command == "ci":
        with open(os.environ["GITHUB_PATH"], "a", encoding="utf-8") as path:
            print(binary, file=path)
        with open(os.environ["GITHUB_ENV"], "a", encoding="utf-8") as env:
            print(f"RUSTUP_TOOLCHAIN={rust}", file=env)
    elif args.command == "run":
        os.environ["CIVILIZATION_TOOLS"] = "1"
        os.execvp(args.arguments[0], args.arguments)
    else:
        print(f"Ready: Rust {rust}, {binary / EXE}")


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, KeyError, subprocess.CalledProcessError) as error:
        sys.exit(f"Toolchain: {error}")
