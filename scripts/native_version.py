"""Refuse to launch a native build if Horizon silently omitted a mod."""
import json
from pathlib import Path
import subprocess
import sys


def native_version(instance, versions, sdk):
    entries = json.loads(subprocess.check_output(["horizon-launcher", "instance", "list", "--json"]))
    version = next((i["version"] for i in entries if i["id"] == instance), None)
    if not version:
        raise SystemExit(f"Missing instance {instance}. Run make setup first.")
    folder = Path(versions) / version
    manifest = folder / "native-mods.json"
    if not manifest.is_file() or not (folder / "horizon-client").is_file():
        raise SystemExit(f"Incomplete native client in {folder}")
    build = json.loads(manifest.read_text())
    ids = {mod["id"] for mod in build["mods"]}
    if build["horizon"] != sdk or build.get("left_out") or ids != {"civilization"}:
        raise SystemExit(f"Unexpected build {version} with {sorted(ids)}. Check the SDK and {manifest}")
    return version


if __name__ == "__main__":
    print(native_version(*sys.argv[1:]))
