"""Crocodile approaches on seed 237. Leave the river and its banks intact."""
import json
import math


# Water column (x,z) and the player's feet (x,y,z) on the opposite end
# of each approach. The natural water surface is just below y=63.
ROUTES = [
    ("rubble", (-2, -11), (-2, 64, -1)),
    ("grass", (-26, -34), (-26, 65, -24)),
    ("bend", (13, -43), (23, 64, -43)),
    ("sandstone", (13, -25), (13, 65, -15)),
    ("diagonal", (17, -24), (28, 66, -20)),
    ("gravel", (7, -50), (16, 66, -50)),
    ("corner", (-15, -9), (-5, 64, 0)),
    ("notch", (-12, -7), (-12, 66, 3)),
    ("backing", (13, -43), (21, 64, -43)),
]


def exercise(ctl, wait_for, output):
    def command(line):
        ctl("command", line)

    def crocs():
        return [e for e in ctl("entities")["entities"] if e["type"] == "civilization:crocodile"]

    ctl("wait-ready", 90)
    command("gamerule minecraft:send_command_feedback false")
    command("gamerule minecraft:spawn_mobs false")
    command("gamerule minecraft:natural_health_regeneration false")
    command("time set noon")
    command("weather clear")
    command("difficulty normal")

    missed = []
    for name, (x, z), (px, py, pz) in ROUTES:
        command("gamemode spectator")
        command(f"tp @s {px + 0.5} {py} {pz + 0.5}")
        ctl("wait", 20)
        wait_for("river water", lambda: ctl("block", x, 62, z)["block"] == "minecraft:water")
        ctl("look-at", x + 0.5, 62.6, z + 0.5)
        command("gamemode survival")
        command("effect give @s minecraft:instant_health 1 4")
        ctl("wait", 12)
        player = ctl("state")["player"]
        assert player["on_ground"] and player["health"] == 20, player

        old = {e["id"] for e in crocs()}
        tag = f"river_{name}"
        command(f'summon civilization:crocodile {x + 0.5} 62.25 {z + 0.5} {{Tags:["{tag}"]}}')
        command(f"damage @e[tag={tag},limit=1] 1 minecraft:player_attack by @s")
        start = ctl("state")["ticks"]
        animal = wait_for(name, lambda: next(
            (e for e in crocs() if e["id"] not in old and e["health"] == 27), None), 4)
        samples = []
        try:
            if name == "backing":
                ctl("wait", 8)
                ctl("key", "s", "down")
                try:
                    ctl("key", "space", "down")
                    ctl("wait", 16)
                finally:
                    ctl("key", "space", "up")
                    ctl("key", "s", "up")
                assert ctl("state")["player"]["position"][0] > px + 2
            while True:
                state = ctl("state")
                elapsed = state["ticks"] - start
                mob = next(e for e in crocs() if e["id"] == animal["id"])
                at = mob["pos"]
                hp = state["player"]["health"]
                samples.append(dict(tick=elapsed, pos=at, health=mob["health"],
                                    player=state["player"]["position"], player_hp=hp))
                if hp < 20 or elapsed >= 115:
                    break
                ctl("wait", 4)
            # A jump at the edge alone is not a successful pursuit.
            travel = math.hypot(at[0] - x - 0.5, at[2] - z - 0.5)
            if hp == 13 and at[1] >= 63 and travel > 5:
                print(f"River: {name} landed a bite after {elapsed} ticks", flush=True)
            else:
                missed.append(name)
                print(f"River: {name} failed, final sample {samples[-1]}", flush=True)
        finally:
            (output / f"river-{name}.json").write_text(json.dumps(samples, indent=2))
            command("gamemode spectator")
            command(f"tp @e[tag={tag}] 0 -95 0")
            command(f"kill @e[tag={tag}]")
    assert not missed, f"Failed routes {missed}, see {output}/river-*.json"
