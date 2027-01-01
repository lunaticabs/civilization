"""Two independent Horizon clients competing in one disposable loopback world."""
from concurrent.futures import ThreadPoolExecutor
from contextlib import contextmanager
import json
from pathlib import Path
import re
import sys
import tempfile
from threading import Barrier

from engine import client, controlled, options, wait_for


OUTPUT = Path("target/multiplayer").resolve()
FLAGS = "--offscreen --width 1152 --height 768 --render-distance 4"
NAMES = ("CivHost", "CivGuest")


def expect(condition, details):
    if not condition:
        raise AssertionError(details)


@contextmanager
def pair(binary, native, resources):
    with tempfile.TemporaryDirectory(dir=OUTPUT) as folder:
        host, guest = (Path(folder) / name for name in NAMES)
        for game in (host, guest):
            game.mkdir()
            options(game)
        flags = f"{FLAGS} --name {NAMES[0]}"
        with client(binary, host, "Duo", "test-world", flags, OUTPUT / "host.log") as a:
            a("wait-ready", 90)
            for cmd in ("defaultgamemode survival", "gamemode survival",
                        "gamerule minecraft:spawn_mobs false", "weather clear", "time set noon"):
                a("command", cmd)

            # engine.controlled sets HORIZON_TEST_LOOPBACK=1. The guest has
            # no command permission. The host owns the native build's run lock.
            port = a("lan", "open", 0)["port"]

            def join(sock):
                return [native, "--game-dir", guest, "--home", guest, "--resources", resources,
                        "--server", f"127.0.0.1:{port}", "--name", NAMES[1], *FLAGS.split(),
                        "--control", "--control-socket", sock]

            try:
                expect(not a("lan", "status")["guest_commands"], "expected an unprivileged guest")
                with controlled(binary, join, OUTPUT / "guest.log") as b:
                    b("wait-ready", 90)
                    wait_for("both players joined", lambda: {
                        p["name"] for p in a("lan", "status")["guests"] if p["placed"] and p["loaded"]
                    } == set(NAMES))
                    for ctl in (a, b):
                        wait_for("survival client", lambda: ctl("state")["gamemode"] == "survival")
                    yield a, b
            finally:
                a("lan", "close")


def race(players, *action):
    """Submit two normal UI inputs while the integrated server holds player packets."""
    host, _ = players
    start = Barrier(2, timeout=5)

    def send(ctl):
        start.wait()
        reply = ctl(*action)
        expect(reply.get("ok"), (action, reply))

    host("server-hold", "on")
    try:
        tick = host("simulation")["game_time"]
        with ThreadPoolExecutor(max_workers=2) as pool:
            list(pool.map(send, players))
        expect(host("simulation")["game_time"] == tick, "server advanced during the two inputs")
    finally:
        host("server-hold", "off")
    wait_for("server resumed", lambda: host("simulation")["game_time"] > tick)
    return tick


def stage(players, x, tool=None):
    host, _ = players
    host("command", "clear @a")
    if tool:
        host("command", f"item replace entity @a weapon.mainhand with {tool}")
    for name, offset in zip(NAMES, (-1, 1)):
        host("command", f"tp {name} {x + offset + 0.5} 69 0.5 0 0")
    for ctl, offset in zip(players, (-1, 1)):
        def ready():
            s = ctl("state")
            return (s["player"]["block_pos"] == [x + offset, 69, 0] and
                    (s["held"] or {}).get("item") == tool and s["screen"] == "playing")
        wait_for("players positioned with correct tool", ready)


def shown(ctl, slot):
    screen = ctl("screen")
    if screen["screen"] != "container" or screen.get("carried"):
        return None
    for s in screen["slots"]:
        if s["slot"] == slot:
            return (s["item"], s["count"]) if s.get("item") else (None, 0)
    return None


def inventories(players, item):
    values = []
    for ctl in players:
        inv = ctl("inventory")
        expect(not inv["carried"], f"unexpected cursor stack: {inv['carried']}")
        values.append(inv["counts"].get(item, 0))
    return values


def confirm(players, item, expected):
    counts = inventories(players, item)
    expect(sorted(counts) == expected, (item, expected, counts))
    host, _ = players
    drops = [e["item"] for e in host("entities", 8, "minecraft:item")["entities"]]
    expect(not any(s["item"] == item for s in drops), f"extra {item} on the ground: {drops}")
    # With a limit of zero /clear counts the server inventory without removing items.
    for name, count in zip(NAMES, counts):
        reply = host("command", f"clear {name} {item} 0")["chat"]
        if count:
            expect(any(f"Found {count} matching item(s)" in line for line in reply), (name, reply))
        else:
            expect(any("no items" in line.lower() for line in reply), (name, reply))
    return dict(zip(NAMES, counts))


def carcass(players):
    host, _ = players
    meat = "minecraft:beef"
    stage(players, 0, "civilization:flint_knife")
    host("command", 'summon civilization:deer 0.5 69 2.5 {NoAI:1b,Tags:["civ_loot"]}')
    host("command", "damage @e[tag=civ_loot,limit=1] 100 minecraft:generic")

    def open_body(ctl):
        def body():
            return next((e for e in ctl("entities", 6)["entities"]
                         if e["type"] == "civilization:carcass_deer"), None)

        target = wait_for("deer carcass", body)
        x, y, z = target["pos"]
        ctl("look-at", x, y + 0.3, z)
        wait_for("aimed at deer", lambda: (ctl("looking-at").get("entity") or {}).get("id") == target["id"])
        ctl("mouse", "right", "click")
        return target["id"]

    ids = {open_body(ctl) for ctl in players}
    expect(len(ids) == 1, f"clients targeted different carcasses: {ids}")
    wait_for("three cuts visible to both", lambda: all(shown(c, 300) == (meat, 3) for c in players))
    # Two right clicks can both succeed. Only one of the next two claims can.
    first = race(players, "click-slot", 300, "right")
    wait_for("both menus refreshed to one cut", lambda: all(shown(c, 300) == (meat, 1) for c in players))
    confirm(players, meat, [1, 1])
    last = race(players, "click-slot", 300)
    wait_for("last cut removed from both menus", lambda: all(shown(c, 300) == (None, 0) for c in players))
    for ctl in players:
        ctl("close")
        wait_for("closed carcass", lambda: ctl("screen")["screen"] == "playing")
        open_body(ctl)
        wait_for("empty meat slot after reopen", lambda: shown(ctl, 300) == (None, 0))
        expect(shown(ctl, 301) == ("civilization:bone", 1), "other loot changed")
        ctl("close")
    knives = [ctl("state")["held"] for ctl in players]
    expect(all(s and s["item"] == "civilization:flint_knife" for s in knives), knives)
    wear = [s.get("damage", 0) for s in knives]
    expect(sorted(wear) == [0, 1], f"expected one first cut across two players: {wear}")
    return {"ticks": [first, last], "beef": confirm(players, meat, [1, 2]), "knife_damage": wear}


def basket(players):
    host, guest = players
    nuts = "civilization:hazelnut"
    stage(players, 8)
    host("command", "setblock 8 69 2 civilization:gathering_basket")
    host("command", f"item replace entity {NAMES[1]} hotbar.0 with {nuts} 3")
    wait_for("guest has nuts", lambda: inventories(players, nuts) == [0, 3])
    for ctl in players:
        wait_for("basket available", lambda: ctl("block", 8, 69, 2)["block"] == "civilization:gathering_basket")
        ctl("interact", 8, 69, 2)
        wait_for("basket open", lambda: shown(ctl, 307) == (None, 0))
    guest("click-slot", 0)
    guest("click-slot", 307)
    wait_for("deposit visible to both", lambda: all(shown(c, 307) == (nuts, 3) for c in players))
    tick = race(players, "click-slot", 307, "shift")
    wait_for("both views agree the slot is empty", lambda: all(shown(c, 307) == (None, 0) for c in players))
    saved = host("command", "data get block 8 69 2 Items")["chat"]
    expect(any(line.endswith(": []") for line in saved), saved)
    host("command", "setblock 8 69 2 air")
    wait_for("both menus invalidated", lambda: all(c("screen")["screen"] == "playing" for c in players))
    return {"ticks": [tick], "hazelnuts": confirm(players, nuts, [0, 3])}


def knapping(players):
    host, guest = players
    stage(players, 16, "civilization:quartzite_pebble")
    host("command", "setblock 16 69 2 civilization:knapping_core")
    for ctl in players:
        wait_for("stone core available", lambda: ctl("block", 16, 69, 2)["block"] == "civilization:knapping_core")
        ctl("look-at", 16.5, 69.1, 2.5)
        wait_for("aim at stone", lambda: (ctl("looking-at").get("block") or {}).get("pos") == [16, 69, 2])

    def owner():
        nbt = host("command", "data get block 16 69 2")["chat"]
        match = re.search(r'active_player: "(\d*)"', " ".join(nbt))
        expect(match, nbt)
        return match[1]

    def screens():
        return [c("screen")["screen"] for c in players]

    tick = race(players, "mouse", "right", "click")
    wait_for("exactly one knapping screen", lambda: sorted(screens()) == ["mod", "playing"], 4)
    winner = screens().index("mod")
    wait_for("other player received the busy hint",
             lambda: players[1 - winner]("messages")["actionbar"] == "Another player is knapping this core", 3)
    initial = owner()
    expect(initial, "screen opened without a server session")
    players[winner]("key", "escape", "tap")
    wait_for("owner released stone", lambda: not owner() and screens() == ["playing"] * 2, 4)
    players[1 - winner]("interact", 16, 69, 2)
    wait_for("the other player acquired the stone", lambda: screens()[1 - winner] == "mod", 4)
    second = owner()
    expect(second and second != initial, "ownership did not change")
    if winner == 1:
        host("key", "escape", "tap")
        wait_for("host released stone", lambda: not owner(), 4)
        guest("interact", 16, 69, 2)
        wait_for("guest regained stone", lambda: owner() == initial, 4)
    leaving = host("simulation")["game_time"]
    guest("disconnect")

    def released():
        online = [p["name"] for p in host("lan", "status")["guests"]]
        return online == [NAMES[0]] and not owner()

    wait_for("guest left and released the stone", released, 4)
    elapsed = host("simulation")["game_time"] - leaving
    expect(elapsed < 160, f"release took {elapsed} ticks, reached the idle timeout")
    host("interact", 16, 69, 2)
    wait_for("stone usable after disconnect", lambda: host("screen")["screen"] == "mod", 4)
    expect(owner() == (initial if winner == 0 else second), "wrong owner on recovery")
    host("key", "escape", "tap")
    return {"ticks": [tick], "first_owner": NAMES[winner],
            "disconnect_ticks": elapsed, "recovered": True}


def main():
    binary, native, resources = (Path(arg).resolve() for arg in sys.argv[1:])
    OUTPUT.mkdir(parents=True, exist_ok=True)
    cases = (carcass, basket, knapping)
    results = {case.__name__: "not run" for case in cases}
    report = OUTPUT / "results.json"
    try:
        with pair(binary, native, resources) as players:
            for case in cases:
                name = case.__name__
                results[name] = "started"
                results[name] = case(players)
                print(f"PASS {name}: {results[name]}", flush=True)
    except Exception as error:
        results["error"] = f"{type(error).__name__}: {error}"
        raise
    finally:
        report.write_text(json.dumps(results, indent=2) + "\n")


if __name__ == "__main__":
    main()
