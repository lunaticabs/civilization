"""Exercise both real development launch targets using Horizon's control socket."""
import json
import os
from pathlib import Path
import gzip
import signal
import subprocess
import sys
import tempfile
import time

CTL = Path(sys.argv[1]).resolve()
OUTPUT = Path("target/dev/smoke").resolve()


def wait_for(description, probe, timeout=15):
    until = time.monotonic() + timeout
    while time.monotonic() < until:
        result = probe()
        if result:
            return result
        time.sleep(0.1)
    raise TimeoutError(description)


def journal_controls(ctl, profile):
    # GUI coordinates for the 1152 x 768 test window at automatic scale.
    def click(x, y, *button):
        ctl("click-at", x, y, *button)
        time.sleep(0.18)

    def tap(key):
        ctl("key", key, "tap")
        time.sleep(0.18)

    def shot(name):
        time.sleep(0.3)
        ctl("screenshot", OUTPUT / f"{profile}-{name}.png")

    before = ctl("screen")["slots"]
    click(319, 28)
    click(67, 70)
    # The control socket sends committed text, not an OS preedit sequence.
    english = profile == "run"
    ctl("type", "Flinx" if english else "燧木")
    tap("backspace")
    ctl("type", "t" if english else "石")
    shot("search")
    click(172, 120)  # Knapping under the flint description.
    tap("right")
    tap("right")
    time.sleep(1.48)
    tap("space")
    shot("knap")
    ctl("drag-at", 169, 102, 205, 97, 234, 98)
    shot("orbit")
    tap("right")
    tap("space")
    time.sleep(1.6)
    shot("flake")
    tap("r")
    tap("escape")
    click(67, 70, "right")
    ctl("type", "Hearth" if english else "huotang")
    shot("search-hearth" if english else "pinyin")
    tap("enter")
    click(172, 120)
    click(145, 174)
    time.sleep(2.2)
    shot("fluff")
    click(237, 174)
    shot("drill")
    time.sleep(4.5)
    shot("drill-smoke")
    tap("right")
    time.sleep(0.75)
    shot("ember")
    time.sleep(1.7)
    shot("hearth-lit")
    time.sleep(0.7)
    shot("hearth-smoke")
    tap("escape")
    click(249, 120)
    for row, name in enumerate(("ash", "spit", "plate")):
        click(43, 71 + row * 19)
        if row == 0:
            click(313, 117)  # Pine cone and its secondary output.
        if row == 1:
            click(335, 73)   # Pork can also move to the griddle.
        click(237, 174)
        shot(f"demo-{name}")
    tap("right")
    shot("demo-steam")
    tap("escape")
    click(323, 120)
    click(237, 174)
    shot("demo-harden")
    tap("escape")
    shot("returned")
    # Grid recipes stay on their 2x2 page. No demo tabs in the header.
    for name in ("hazelnut_kernel", "amadou", "firewood_bundle",
                 "digging_stick", "fungus_flesh", "roasting_spit"):
        click(67, 70, "right")
        ctl("type", name)
        tap("enter")
        click(94, 28)
        shot(f"grid-{name}")
        if name == "firewood_bundle":
            tap("u")
            tap("right")
            shot("grid-unpack")
        if name == "roasting_spit":
            click(154, 200, "right")
            shot("grid-alternate")
            click(359, 226)
            shot("missing")
            tap("u")
            shot("spit-use")
    if ctl("screen")["slots"] != before:
        raise AssertionError("Journal playback changed the inventory")
    print(f"{profile}: journal search and playback exercised", flush=True)


def exercise(ctl, profile):
    ctl("wait-ready", 90)
    if profile == "run":
        ctl("command", "gamemode survival")
    if ctl("state")["gamemode"] != "survival":
        raise AssertionError("Expected survival")
    ctl("open-inventory")
    ctl("key", "j", "tap")
    time.sleep(0.35)
    ctl("screenshot", OUTPUT / f"{profile}-intro.png")
    journal_controls(ctl, profile)
    ctl("key", "escape", "tap")
    if ctl("screen").get("craft_size") != 2:
        raise AssertionError("Journal did not close back to inventory")
    ctl("close")
    for item in ["civilization:flint_axe_head", "civilization:roasted_hazelnut",
                 "civilization:hazelnut_kernel", "civilization:hearth",
                 "civilization:obsidian_flake", "minecraft:stick", "minecraft:stick"]:
        ctl("give", item)
    ctl("open-inventory")

    def slots():
        return {s["slot"]: s for s in ctl("screen")["slots"] if s.get("item")}

    def slot(item):
        return next(i for i, stack in slots().items() if stack["item"] == item)

    def fill(recipe, *, swap=False):
        ctl("key", "j", "tap")
        time.sleep(0.25)
        ctl("click-at", 319, 28)
        time.sleep(0.2)
        ctl("click-at", 67, 70)
        ctl("type", recipe)
        ctl("key", "enter", "tap")
        time.sleep(0.25)
        if swap:
            ctl("click-at", 154, 200, "right")  # Choose obsidian on the spit page.
            time.sleep(0.2)
        ctl("click-at", 359, 226)
        time.sleep(0.4)

    # Only obsidian is available, but the recipe shows flint by default.
    tool = slot("civilization:obsidian_flake")
    ctl("click-slot", tool)
    carried = ctl("screen")["carried"]
    fill("roasting_spit")
    if not carried or ctl("screen").get("carried") != carried:
        raise AssertionError("Journal changed the cursor stack")
    ctl("key", "escape", "tap")
    ctl("click-slot", tool)
    ctl("click-slot", slot("minecraft:stick"))
    ctl("click-slot", 100)  # Two sticks in one cell must be split.
    before = slots()
    fill("fire_bow")  # Have both sticks, missing the cord. No partial moves.
    if slots() != before or ctl("screen").get("carried"):
        raise AssertionError("Incomplete recipe changed the grid")
    ctl("key", "escape", "tap")
    fill("Roasting Spit" if profile == "run" else "roasting_spit")
    ctl("screenshot", OUTPUT / f"{profile}-filled.png")
    result = wait_for("no crafting result", lambda: slots().get(200), 3)
    grid = slots()
    if (ctl("screen").get("carried") or 103 in grid or
            any(grid[i]["item"] != "minecraft:stick" or grid[i]["count"] != 1
                for i in (100, 101)) or grid[102]["item"] != "civilization:obsidian_flake"):
        raise AssertionError(grid)
    if (result["item"], result["count"]) != ("civilization:roasting_spit", 2):
        raise AssertionError(result)
    ctl("click-slot", 200, "shift")
    wait_for("tool wear", lambda: slots().get(102, {}).get("damage") == 1)
    if slots()[slot("civilization:roasting_spit")]["count"] != 2:
        raise AssertionError(slots())
    print(f"{profile}: automatic obsidian fallback crafted two spits, tool wear = 1", flush=True)

    ctl("close")
    ctl("command", "reload")
    ctl("open-inventory")
    # Let the first-discovery and vanilla recipe toasts clear the top of the journal.
    time.sleep(5)
    x, y, _, _ = ctl("screen")["recipe_book"]["targets"][0]
    for name, key in [("flint_axe_head", "r"), ("hearth", "u"),
                      ("roasting_spit", "r"), ("hazelnut_kernel", "r")]:
        i = slot("civilization:" + name)
        if i >= 9:
            raise AssertionError(f"{name} missing from hotbar")
        ctl("scroll-at", int(x) - 88 + 18 * i, int(y) + 89, 1)
        time.sleep(0.15)
        before = slots()
        ctl("key", key, "tap")
        time.sleep(0.35)
        ctl("screenshot", OUTPUT / f"{profile}-{name}.png")
        ctl("key", "right", "tap")
        ctl("key", "escape", "tap")
        if ctl("screen").get("craft_size") != 2 or slots() != before:
            raise AssertionError(f"{name} lookup closed or changed the inventory")
    # When both are available, honor the default and then an explicit choice.
    ctl("close")
    ctl("give", "civilization:flint_flake")
    ctl("command", "give @s minecraft:stick 2")
    ctl("open-inventory")
    for swap, blade in [(False, "flint_flake"), (True, "obsidian_flake")]:
        fill("roasting_spit", swap=swap)
        grid = slots()
        if (grid[102]["item"] != "civilization:" + blade or
                grid[200]["item"] != "civilization:roasting_spit" or
                ctl("screen").get("carried")):
            raise AssertionError(grid)
    if grid[102].get("damage") != 1:
        raise AssertionError("Moving the selected blade changed its wear")
    print(f"{profile}: default and explicit blade preference passed", flush=True)

    # Custom recipe requiring eight firewood in one cell, sourced from two stacks.
    ctl("close")
    if profile == "run":
        # Reopening in the same world must refresh localized names and pinyin.
        ctl("options-set", "lang", "zh_cn")
    ctl("give", "civilization:fiber_cord")
    ctl("command", "give @s civilization:firewood 8")
    ctl("open-inventory")
    wood = slot("civilization:firewood")
    ctl("click-slot", wood, "right")
    ctl("click-slot", next(i for i in range(9, 36) if i not in slots()))
    fill("chaihuokun" if profile == "run" else "firewood_bundle")
    result = wait_for("no bundle result", lambda: slots().get(200), 3)
    grid = slots()
    if (result["item"] != "civilization:firewood_bundle" or
            grid[100]["item"] != "civilization:fiber_cord" or
            grid[101]["item"] != "civilization:firewood" or grid[101]["count"] != 8
            or ctl("screen").get("carried")):
        raise AssertionError(grid)
    ctl("screenshot", OUTPUT / f"{profile}-bundle.png")
    ctl("close")  # Leave the result unclaimed.
    print(f"{profile}: cursor, missing cord and split firewood stacks passed", flush=True)
    print(f"{profile}: journal navigation and inventory after reload passed", flush=True)


def discoveries(ctl):
    """No debug flag. Follow a question to a real craft, then return via the tree."""
    def click(x, y):
        ctl("click-at", x, y)
        time.sleep(0.25)

    def shot(name):
        time.sleep(0.25)
        ctl("screenshot", OUTPUT / f"notes-{name}.png")

    def tap(key):
        ctl("key", key, "tap")
        time.sleep(0.25)

    ctl("wait-ready", 90)
    ctl("command", "gamemode survival")
    ctl("open-inventory")
    tap("j")
    shot("intro")
    click(255, 28)
    shot("clue")
    click(180, 221)
    shot("answer")
    click(317, 28)
    shot("first-tree")
    tap("escape")
    ctl("close")
    ctl("give", "minecraft:flint")
    ctl("give", "civilization:quartzite_pebble")
    ctl("command", "give @s civilization:plant_fiber 2")
    ctl("open-inventory")
    time.sleep(4)
    tap("j")
    shot("flint")
    click(65, 70)
    ctl("type", "huogong")
    tap("enter")
    shot("unknown")
    click(255, 28)
    shot("knap")
    click(257, 222)
    tap("right")
    tap("right")
    shot("known-hammer")
    tap("escape")
    click(62, 89)
    click(175, 221)
    shot("cord")
    click(359, 193)

    def result():
        return next((s for s in ctl("screen")["slots"] if s["slot"] == 200 and s.get("item")), None)

    assert wait_for("cord from the clue", result, 4)["item"] == "civilization:fiber_cord"
    ctl("click-slot", 200, "shift")
    time.sleep(0.45)
    ctl("close")
    shot("discovered-cord")
    ctl("give", "civilization:hearth")
    ctl("give", "civilization:flint_blade")
    ctl("give", "minecraft:stick")
    ctl("open-inventory")
    time.sleep(8)
    tap("j")
    click(317, 28)
    shot("tree")
    click(55, 223)
    shot("review")
    tap("backspace")
    shot("back")
    click(310, 73)  # Follow the hafting question, leaving other methods hidden.
    shot("haft-question")
    click(181, 222)
    click(359, 193)
    assert wait_for("haft a blade from the tree", result, 4)["item"] == "civilization:flint_knife"
    ctl("click-slot", 200, "shift")
    time.sleep(0.45)
    ctl("close")
    shot("discovered-haft")
    ctl("open-inventory")
    time.sleep(8)  # Let recipe notifications clear the journal tabs.
    tap("j")
    click(317, 28)
    click(310, 73)  # The same node now opens the learned method.
    shot("joined")
    tap("escape")
    ctl("close")
    ctl("give", "civilization:roasting_spit")
    ctl("give", "minecraft:porkchop")
    ctl("open-inventory")
    time.sleep(8)
    tap("j")
    click(204, 28)
    click(65, 70)
    ctl("type", "huotang")
    tap("enter")
    shot("hearth")
    click(172, 120)
    shot("one-food")
    tap("escape")
    tap("escape")
    ctl("close")
    print("Normal journal: clues, hidden search, quick craft, tree and return exercised", flush=True)


def check_journal(game, profile):
    # Item ranks and method evidence are separate JSON strings in the player compound.
    path, = (game / "saves/Smoke/players/data").glob("*.dat")
    raw = gzip.decompress(path.read_bytes())
    marker = b"civilization:journal"
    start = raw.index(marker) + len(marker)
    size = int.from_bytes(raw[start:start+2], "big")
    records = json.loads(raw[start+2:start+2+size])
    if profile == "notes":
        assert records.get("civilization:fiber_cord") == 2, records
        assert records.get("civilization:flint_blade") == 1, records
        assert records.get("civilization:flint_knife") == 2, records
        key = b"civilization:techniques"
        pos = raw.index(key) + len(key)
        length = int.from_bytes(raw[pos:pos+2], "big")
        techniques = json.loads(raw[pos+2:pos+2+length])
        assert set(techniques) == {"craft/civilization:fiber_cord", "craft/civilization:flint_knife"}, techniques
        assert not any(key in records for key in ("civilization:fire_bow", "civilization:flint_flake",
                                                   "civilization:griddle", "civilization:pyrite", "minecraft:cooked_porkchop")), records
        return
    if records.get("civilization:roasting_spit") != 2 or records.get("civilization:flint_axe_head") != 1:
        raise AssertionError(records)
    for unseen in ("civilization:quartzite_pebble", "civilization:fire_bow", "minecraft:flint",
                   "civilization:pine_nuts", "civilization:firewood_bundle",
                   "civilization:hardened_digging_stick", "minecraft:cooked_porkchop"):
        if unseen in records:
            raise AssertionError(f"Viewing {unseen} should not grant discovery")
    print("Saved discovery and firsthand crafting verified", flush=True)


def run(profile):
    log = OUTPUT / f"{profile}.log"
    with tempfile.TemporaryDirectory(dir=OUTPUT) as folder, tempfile.TemporaryDirectory(dir="/tmp") as sockets:
        game = Path(folder)
        language = "en_us" if profile == "run" else "zh_cn"
        (game / "options.txt").write_text(f"lang:{language}\npauseOnLostFocus:false\ntutorialStep:none\n")
        sock = Path(sockets) / "game.sock"
        flags = f"--test-terrain --width 1152 --height 768 --render-distance 4 --control --control-socket {sock}"

        def ctl(*args):
            cmd = [CTL, "--socket", sock, "--timeout", "100", *map(str, args)]
            r = subprocess.run(cmd, capture_output=True, text=True, timeout=110)
            # macOS can temporarily stop presenting a covered window. Retry
            # only the read-only capture, never the clicks that preceded it.
            if r.returncode and args[0] == "screenshot" and "(occluded)" in r.stdout + r.stderr:
                r = subprocess.run(cmd, capture_output=True, text=True, timeout=110)
            if r.returncode:
                raise RuntimeError(f"{args}: {r.stderr} {r.stdout}")
            return json.loads(r.stdout)

        with log.open("w") as stream:
            proc = subprocess.Popen(
                ["make", "run" if profile in ("notes", "paleo") else profile, f"GAME_DIR={game}", "WORLD=Smoke", f"GAME_ARGS={flags}"],
                env={**os.environ, "CIVILIZATION_JOURNAL_DEBUG": "0" if profile == "notes" else "1"},
                stdout=stream, stderr=subprocess.STDOUT, start_new_session=True)

        def started():
            if proc.poll() is not None:
                raise RuntimeError(log.read_text()[-1500:])
            return sock.exists()

        try:
            wait_for(f"client startup failed, see {log}", started, 180)
            if profile == "notes":
                discoveries(ctl)
            elif profile == "paleo":
                import paleo_smoke
                paleo_smoke.exercise(ctl, wait_for)
            else:
                exercise(ctl, profile)
        finally:
            if proc.poll() is None:
                try:
                    if sock.exists():
                        ctl("quit")
                    proc.wait(timeout=20)
                finally:
                    if proc.poll() is None:
                        os.killpg(proc.pid, signal.SIGTERM)
                        proc.wait(timeout=10)
        if proc.returncode:
            raise RuntimeError(f"client exited {proc.returncode}, see {log}")
        if "Journal scene:" in log.read_text():
            raise AssertionError(f"Horizon refused a journal scene, see {log}")
        if profile != "paleo":
            check_journal(game, profile)


if __name__ == "__main__":
    OUTPUT.mkdir(parents=True, exist_ok=True)
    for mode in sys.argv[2:] or ("notes", "paleo", "run", "survival"):
        run(mode)
    print(f"Game checks passed. Screenshots and logs: {OUTPUT}")
