"""Build, test and optionally install the native Horizon pack without publishing it."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile
from zipfile import ZIP_DEFLATED, ZipFile, ZipInfo

from native_stage import runtime_file


MOD = Path("target/horizon-mod/civilization.hmod")
OUTPUT = Path("target/modpack/registry")
NATIVE = "horizon-native-mods/civilization.hmod"


def check(path):
    result = subprocess.check_output(["cargo", "horizon-mod", "check", path, "--json"])
    return json.loads(result)["report"]


def archive(path, files):
    # Fixed timestamps and explicit entries keep local instance data out of every archive.
    with ZipFile(path, "w") as out:
        for name, data in files.items():
            out.writestr(ZipInfo(name), data, compress_type=ZIP_DEFLATED)


def local_project(path, report, name, license_id):
    # A disposable local registry requires metadata even for unlisted, unpublished files.
    # Horizon reads file:// paths literally, including spaces.
    local = path.resolve().as_posix()
    url = "file://" + (local if local.startswith("/") else "/" + local)
    version = {k: report[k] for k in ("version", "api", "game", "requires")}
    version["file"] = {
        "name": path.name, "url": url, "size": path.stat().st_size, "sha256": report["sha256"],
    }
    return {
        "id": report["id"], "name": name, "kind": report["kind"], "versions": [version],
        "summary": "Local installation test", "license": license_id,
        "source": "https://example.invalid/",
    }


def install(stage, hmod, mod, hpack, pack, *, isolated):
    """Only the install subprocess sees the local index. No files are published."""
    index = stage / "index.json"
    index.write_text(json.dumps({"schema": 1, "projects": [
        local_project(hmod, mod, "Civilization", "AGPL-3.0-only"),
        local_project(hpack, pack, "Civilization Pack", "LicenseRef-Local"),
    ]}), encoding="utf-8")
    game = stage / "game"
    env = dict(os.environ, HORIZON_MOD_INDEX=str(index))
    if isolated:
        env.update(HORIZON_HOME=str(game), HORIZON_LAUNCHER_HOME=str(stage / "launcher"))
    result = json.loads(subprocess.check_output([
        "horizon-launcher", "mods", "install", "--source", "horizon", pack["id"], "--json"
    ], env=env))
    home = Path(result["home"]).resolve()
    expected = [f"{mod['id']} {mod['version']}"]
    if (result["pack"] != pack["id"] or result["version"] != pack["version"]
            or result["mods"] != expected or home.parts[-3:] != ("horizon-packs", pack["id"], "home")):
        raise SystemExit("Horizon did not install the requested modpack profile")
    if isolated and home != game / "horizon-packs" / pack["id"] / "home":
        raise SystemExit("Unexpected location for the test profile")
    if (home.parent / hpack.name).read_bytes() != hpack.read_bytes():
        raise SystemExit("Horizon installed a different pack archive")
    if (home / NATIVE).read_bytes() != hmod.read_bytes():
        raise SystemExit("The installed profile did not receive the exact native mod")
    # Installation and permission to run native code are separate. Never grant that permission here.
    record = json.loads((home.parent / "pack.json").read_bytes())
    if isolated:
        options = home / "options.txt"
        if options.is_file() and any(line.startswith("lang:") for line in options.read_text().splitlines()):
            raise SystemExit("The pack should leave the language up to the player")
        if record.get("held_off") != ["Civilization"]:
            raise SystemExit("Expected the clean profile to require native mod approval")
        print(f"临时安装测试通过，已核对 {expected[0]} 和原生授权提示。")
    return home


def install_local(stage, hmod, mod, hpack, pack, nightly):
    """Install a new local pack or verify the existing one without replacing user changes."""
    instance_id = "pack:" + pack["id"]

    def profile():
        entries = json.loads(subprocess.check_output(["horizon-launcher", "instance", "list", "--json"]))
        return next((entry for entry in entries if entry["id"] == instance_id), None)

    entry = profile()
    if entry is None:
        home = install(stage, hmod, mod, hpack, pack, isolated=False)
        entry = profile()
        if not entry or Path(entry["home"]).resolve() != home:
            raise SystemExit("Horizon did not register the installed profile")
        if not entry["version"] and not entry.get("last_played_ms"):
            subprocess.check_output(["horizon-launcher", "instance", "version", instance_id, nightly, "--json"])
    else:
        home = Path(entry["home"]).resolve()
        for installed, artifact in [(home.parent / hpack.name, hpack), (home / NATIVE, hmod)]:
            if not installed.is_file() or installed.read_bytes() != artifact.read_bytes():
                raise SystemExit("已有同名整合包的文件不同，已保留原实例。")
    print(f"已核对本机实例 {entry['name']}，目录为 {home}")
    print(f"在 Horizon 左栏右键点击「{entry['name']}」→「启动选项…」，按 Esc 关闭设置，回到该实例主页。")
    print("在「世界」左边的「已安装的模组」里检查 Civilization 右侧的开关，按提示自行确认原生代码授权。")


def package(*, install_here=False):
    mod = check(MOD)
    if mod["kind"] != "native-mod" or mod["id"] != "civilization" or mod["requires"]:
        raise SystemExit("Expected the standalone Civilization native mod")
    version, game, digest = mod["version"], mod["game"], mod["sha256"]
    if not all(re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9._+-]*", s) for s in (version, game)):
        raise SystemExit("Invalid mod or Minecraft version for a release filename")

    sdk = json.loads(Path(".horizon/sdk/sdk.json").read_bytes())["build"]
    with ZipFile(MOD) as contents:
        revision = json.loads(contents.read("uses.json"))["made_for"]
        for name in ("horizon-mod.toml", "Cargo.toml", "Cargo.lock", "LICENSE"):
            if name not in contents.namelist() or contents.read(name) != runtime_file(name):
                raise SystemExit(f"Missing or outdated {name} in the mod. Run make pack.")
    if sdk["commit"] != revision or sdk["game"] != game:
        raise SystemExit("SDK, mod and game versions differ. Run make check before packing.")
    payload = MOD.read_bytes()
    if hashlib.sha256(payload).hexdigest() != digest:
        raise SystemExit("The mod changed during packaging. Run make pack again.")

    # .hpack format 1 resolves mods by digest from the registry. It cannot embed a .hmod.
    manifest = f'''format = 1
id = "civilization_pack"
name = "Civilization"
version = "{version}"
description = "Follow the Field Journal from your first stone knife to a lit hearth. 从打制第一把石刀到点燃火塘，跟着《文明手记》探索史前生存。"
game = "{game}"

[[mods]]
id = "civilization"
version = "{version}"
sha256 = "{digest}"
on = true
'''
    OUTPUT.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=OUTPUT) as folder:
        stage = Path(folder).resolve()
        hpack = stage / f"civilization_pack-{version}.hpack"
        hmod = stage / f"civilization-{version}.hmod"
        hmod.write_bytes(payload)
        archive(hpack, {"horizon-modpack.toml": manifest})
        pack = check(hpack)
        requirement = {key: mod[key] for key in ("id", "version", "sha256")}
        if (pack["kind"] != "modpack" or pack["id"] != "civilization_pack"
                or pack["game"] != game or pack["version"] != version
                or pack["requires"] != [requirement]):
            raise SystemExit("The .hpack does not reference the checked .hmod")
        install(stage, hmod, mod, hpack, pack, isolated=True)
        if install_here:
            nightly = f"nightly-{sdk['date']}-{revision[:7]}"
            install_local(stage, hmod, mod, hpack, pack, nightly)
        for source in (hmod, hpack):
            source.replace(OUTPUT / source.name)

    print(f"Horizon 整合包  {OUTPUT / hpack.name}")
    print(f"原生模组        {OUTPUT / hmod.name}")
    print("未发布。启动器通过注册表安装 .hpack，不支持直接拖入。")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--install", action="store_true", help="also install into the local Horizon launcher")
    package(install_here=parser.parse_args().install)
