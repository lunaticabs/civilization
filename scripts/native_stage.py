"""Prepare the runtime manifest used by both native builds and distributed mods."""
from pathlib import Path
import re
import subprocess
import sys
import tempfile


def runtime_manifest():
    # Launcher 0.2.112 also validates SDK features in [dev-dependencies].
    # Keep the development manifest intact, including for cargo test and mutants.
    cargo = Path("Cargo.toml").read_text()
    cargo = re.sub(r"(?ms)^\[dev-dependencies\][ \t]*\n.*?(?=^\[|\Z)", "", cargo)
    return (cargo.rstrip() + "\n").encode()


def runtime_file(name):
    if name == "Cargo.toml":
        return runtime_manifest()
    if name != "Cargo.lock":
        return Path(name).read_bytes()

    # Let Cargo remove development-only dependency edges from a copy of
    # the pinned lockfile. A fresh resolution could select newer versions.
    with tempfile.TemporaryDirectory() as folder:
        root = Path(folder)
        (root / ".horizon").mkdir()
        for path in ("src", ".horizon/sdk"):
            (root / path).symlink_to(Path(path).resolve(), target_is_directory=True)
        (root / "Cargo.toml").write_bytes(runtime_manifest())
        (root / name).write_bytes(Path(name).read_bytes())
        subprocess.run(["cargo", "metadata", "--offline", "--format-version", "1"],
                       cwd=root, stdout=subprocess.DEVNULL, check=True)
        return (root / name).read_bytes()


def stage(folder):
    folder.mkdir(parents=True, exist_ok=True)
    subprocess.run(["rsync", "-a", "--delete", "horizon-mod.toml",
                    "LICENSE", "README.md", "icon.png", "assets", "data", "src", folder], check=True)
    for name in ("Cargo.toml", "Cargo.lock"):
        (folder / name).write_bytes(runtime_file(name))


if __name__ == "__main__":
    stage(Path(sys.argv[1]))
