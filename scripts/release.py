"""Stage a single Horizon mod for review. Only the isolated launcher sees the test index."""
import argparse
from datetime import date
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
from string import Template
import subprocess
import tempfile
from zipfile import ZipFile

from native_stage import runtime_file


OWNER = "lunaticabs"
MOD = Path("target/horizon-mod/civilization.hmod")
SHOTS = {
    "cooking/after.png": "烤签、石板和灰烬上同时烹饪",
    "journal/known-hammer.png": "用石英岩卵石打制石器",
    "fire-bow.png": "用火弓钻木取火",
    "journal/tree-after.png": "手记中的个人科技树",
}


def tool(*args):
    return ["cargo", "horizon-mod", *args]


def verify_package(report):
    """Catch stale, unexpected or missing files, including untracked source and textures."""
    if report["id"] != "civilization" or report["kind"] != "native-mod" or report["requires"]:
        raise SystemExit("Expected standalone native Civilization")
    if not re.fullmatch(r"[0-9A-Za-z][0-9A-Za-z._-]*", report["version"]):
        raise SystemExit("Invalid version")
    sdk = json.loads(Path(".horizon/sdk/sdk.json").read_bytes())
    build = sdk["build"]
    api, revision, mixins = report["api"].split("/")
    if (api != "native-1" or mixins != sdk["mixins"]["rev"]
            or (revision, report["game"]) != (build["commit"], build["game"])):
        raise SystemExit("Package and SDK revisions differ")
    paths = {"horizon-mod.toml", "icon.png", "Cargo.toml", "Cargo.lock", "LICENSE", "README.md"}
    for folder in ("assets", "src", "data"):
        paths.update(p.as_posix() for p in Path(folder).rglob("*") if p.is_file() and p.name != ".DS_Store")
    with ZipFile(MOD) as package:
        names = package.namelist()
        if len(set(names)) != len(names) or set(names) != paths | {"uses.json"}:
            raise SystemExit(f"Unexpected package contents: {set(names) ^ (paths | {'uses.json'})}")
        if json.loads(package.read("uses.json"))["made_for"] != revision:
            raise SystemExit("uses.json was built against a different SDK")
        for path in sorted(paths):
            if package.read(path) != runtime_file(path):
                raise SystemExit(f"Source changed during build: {path}")
    return build, mixins, sdk["toolchain"]["rust"]


def test_install(tmp, index, package):
    # Only redirect the file URL. Test the actual page, manifest, size and digest.
    project, = index["projects"]
    version, = project["versions"]
    path = package.resolve().as_posix()
    version["file"]["url"] = "file://" + (path if path.startswith("/") else "/" + path)
    local = tmp / "local.json"
    local.write_text(json.dumps(index), encoding="utf-8")
    game = tmp / "game"
    env = dict(os.environ, HORIZON_MOD_INDEX=str(local), HORIZON_HOME=str(game),
               HORIZON_LAUNCHER_HOME=str(tmp / "launcher"))

    def launch(*args):
        return json.loads(subprocess.check_output(["horizon-launcher", *args, "--json"], env=env))

    profile = launch("instance", "create", "Friend")
    home = Path(profile["home"]).resolve()
    if home != game / "instances" / "friend":
        raise SystemExit("Launcher did not use the isolated test profile")
    target = ["--instance", profile["id"]]
    result, = launch("mods", "search", *target, "--source", "horizon", "--kind", "mod", "Civilization")
    if result["id"] != "civilization" or result["author"] != OWNER or result["support"] != "Works":
        raise SystemExit(f"Unexpected search result: {result}")
    launch("mods", "install", *target, "--source", "horizon", "civilization")
    mod, = launch("mods", "list", *target)
    native = "horizon-native-mods/civilization.hmod"
    if (mod["file"] != native or mod["project"] != "civilization" or mod["source"] != "horizon"
            or mod["number"] != version["version"] or (home / native).read_bytes() != package.read_bytes()):
        raise SystemExit("Installed file or version differs from the release")
    print(f"临时实例试装通过，搜索到 {result['title']} · {result['author']}，已安装 {mod['number']}。")


def check_package():
    report = json.loads(subprocess.check_output(tool("check", MOD, "--json")))["report"]
    return report, verify_package(report)


def prepare(tmp):
    report, (build, mixins, rust) = check_package()
    revision = build["commit"]
    version = report["version"]
    filename = f"civilization-{version}.hmod"
    digest = report["sha256"]
    out = tmp / "candidate"
    registry = out / "registry"
    (registry / "mods").mkdir(parents=True)
    (registry / "icons").mkdir()
    shots = registry / "screenshots" / "civilization"
    shots.mkdir(parents=True)
    package = out / filename
    shutil.copyfile(MOD, package)
    if hashlib.sha256(package.read_bytes()).hexdigest() != digest:
        raise SystemExit("The checked package changed")
    (out / "SHA256SUMS").write_text(f"{digest}  {filename}\n", encoding="utf-8")
    shutil.copyfile("icon.png", registry / "icons" / "civilization.png")
    images = []
    for path in SHOTS:
        dest = shots / Path(path).name
        shutil.copyfile(Path("docs/images") / path, dest)
        images.append(dest.relative_to(registry).as_posix())

    values = dict(owner=OWNER, version=version, game=build["game"], filename=filename, digest=digest,
                  date=date.today().isoformat(), build=revision[:7], screenshots=json.dumps(images),
                  nightly=f"nightly-{build['date']}-{revision[:7]}")

    def render(template, destination):
        text = Template(Path("release", template + ".in").read_text(encoding="utf-8"))
        destination.write_text(text.substitute(values), encoding="utf-8")

    render("registry.toml", registry / "mods" / "civilization.toml")
    base = tmp / "base"
    (base / "mods").mkdir(parents=True)
    files = tmp / "files"
    files.mkdir()
    shutil.copyfile(package, files / digest)
    index_path = tmp / "index.json"
    subprocess.run(tool("registry", "review", base, registry, "--author", OWNER), check=True)
    subprocess.run(tool("registry", "check", base, registry, "--files", files), check=True)
    subprocess.run(tool("registry", "build", registry, "--files", files, "--out", index_path), check=True)
    index = json.loads(index_path.read_bytes())
    test_install(tmp, index, package)

    host = subprocess.check_output(["rustc", "-vV"], text=True).split("host: ")[1].splitlines()[0]
    native = Path("target/dev/package/target/horizon-mod/native") / revision[:12]
    libs = [p for p in native.glob("*mod_civilization.*") if p.suffix in {".dylib", ".dll", ".so"}]
    if len(libs) != 1 or not libs[0].stat().st_size:
        raise SystemExit("No unique local native library found after build")
    lib = libs[0]
    values["proof"] = "\n".join([
        f"- Minecraft `{build['game']}` · Horizon `{revision}`",
        f"- Horizon Mixins `{mixins}`",
        f"- SDK Rust toolchain `{rust}` · build host `{host}`",
        f"- Native build output `{lib.name}`, {lib.stat().st_size} bytes (local only)",
        f"- Native library SHA-256 `{hashlib.sha256(lib.read_bytes()).hexdigest()}`",
        f"- Package SHA-256 `{digest}`",
        "- Local package check, single-project registry review, index generation and isolated installation passed.",
    ])
    render("submission.md", out / "submission.md")
    render("notes.md", out / "release.md")
    page = index["projects"][0]
    preview = [
        '<img src="registry/icons/civilization.png" width="104" align="right" alt="火塘">',
        f"# {page['name']} · {version} Alpha",
        f"**{OWNER}** · Minecraft {build['game']} · {page['license']}",
        page["summary"],
        "本地预览 · [发行说明](release.md) · [审核申请草稿](submission.md) · [注册表条目](registry/mods/civilization.toml)",
        page["description"].strip(),
        "## 游戏截图",
    ]
    preview.extend(f"![{label}](registry/{path})" for label, path in zip(SHOTS.values(), images))
    (out / "preview.md").write_text("\n\n".join(preview) + "\n", encoding="utf-8")
    destination = tmp.parent / version
    shutil.copytree(out, destination, dirs_exist_ok=True)
    print(f"本地单模组候选版 {destination / filename}\nSHA-256 {digest}\n未上传，未发布。")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check-package", action="store_true",
                        help="verify the built .hmod and its sources without running the launcher")
    if parser.parse_args().check_package:
        checked, _ = check_package()
        print(f"Verified {MOD} ({checked['api']}, Minecraft {checked['game']})")
        raise SystemExit(0)
    root = Path("target/publish").resolve()
    root.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=root) as work:
        prepare(Path(work))
