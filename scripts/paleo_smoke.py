"""Reproduce the Paleolithic gameplay checks in smoke.py's disposable world."""
import math
from pathlib import Path
import re
import time


def exercise(ctl, wait_for):
    ctl("wait-ready", 90)

    def command(line):
        ctl("command", line)

    def inventory():
        inv = ctl("inventory")
        stacks = [*inv["hotbar"], *inv["main"], inv["offhand"], *inv["armor"]]
        return {s["item"]: s for s in stacks if s["item"]}

    def equip(name, hand="mainhand"):
        command(f"item replace entity @s weapon.{hand} with civilization:{name}")
        wait_for(name, lambda: inventory().get("civilization:" + name))
        if hand == "mainhand":
            wait_for(name, lambda: (ctl("state")["held"] or {}).get("item") == "civilization:" + name)

    def reset():
        command("clear @s")
        wait_for("empty inventory", lambda: not inventory())

    def has(name):
        return wait_for(name, lambda: inventory().get("civilization:" + name))

    def craft(*names):
        reset()
        # One unit per cell, including recipes with repeated ingredients.
        for i, name in enumerate(names):
            item = name if ":" in name else "civilization:" + name
            command(f"item replace entity @s hotbar.{i} with {item}")
        wait_for("ingredients", lambda: all(s.get("item") for s in ctl("inventory")["hotbar"][:len(names)]))
        ctl("open-inventory")

        def slots():
            return {s["slot"]: s for s in ctl("screen")["slots"] if s.get("item")}

        for i in range(len(names)):
            ctl("click-slot", i)
            ctl("click-slot", 100 + i)
        result = wait_for("craft result", lambda: slots().get(200))
        ctl("click-slot", 200)
        ctl("click-slot", 0)
        ctl("close")
        wait_for("claimed result", lambda: inventory().get(result["item"]))

    def block(x, y, z):
        return ctl("block", x, y, z)["block"]

    def break_block(x, y, z):
        ctl("look-at", x + 0.5, y + 0.2, z + 0.5)
        ctl("mouse", "left", "down")
        try:
            wait_for(f"break block at {x} {y} {z}", lambda: block(x, y, z) == "minecraft:air", 4)
        finally:
            ctl("mouse", "left", "up")

    def bodies(name):
        return [e for e in ctl("entities")["entities"] if e["type"] == "civilization:carcass_" + name]

    def loot():
        return {s["slot"]: s for s in ctl("screen").get("slots", [])
                if 300 <= s["slot"] < 327 and s.get("item")}

    command("gamerule minecraft:send_command_feedback false")
    command("fill -10 69 -8 10 77 17 air")
    command("fill -10 68 -8 10 68 17 grass_block")
    command("tp @s 0.5 69 0.5 0 6")
    command("gamemode survival")
    command("fill -2 67 2 2 67 7 clay")
    command("fill -2 68 2 2 68 7 water")
    command("item replace entity @s weapon.mainhand with minecraft:fishing_rod")
    wait_for("old rod", lambda: "minecraft:fishing_rod" in inventory())
    ctl("look-at", 0.5, 68.9, 4.5)
    ctl("use-item")
    ctl("wait", 6)
    assert "原版钓鱼竿已停用" in ctl("messages")["actionbar"]
    assert not any(e["type"] == "minecraft:fishing_bobber" for e in ctl("entities")["entities"])

    craft("bone", "plant_fiber", "flint_flake")
    assert has("fish_gorge") and has("flint_flake")["damage"] == 1
    craft("clam_shell", "flint_knife")
    assert has("shell_hook") and has("flint_knife")["damage"] == 1
    for hook, line in [("fish_gorge", "fiber_cord"), ("bone_hook", "sinew"), ("shell_hook", "fiber_cord")]:
        craft(hook, line, "minecraft:stick")
        assert has("primitive_fishing_rod")["durability_left"] == 32

    def cast(until):
        ctl("mouse", "right", "down")
        try:
            wait_for("start cast", lambda: (ctl("state")["using"] or {}).get("ticks", 0) >= 10)
            if until == "bite":
                ctl("screenshot", Path("target/dev/smoke/paleo-fishing.png").resolve())
                wait_for("fish bites", lambda: "鱼咬钩了" in (ctl("messages")["actionbar"] or ""), 8)
                ctl("screenshot", Path("target/dev/smoke/paleo-bite.png").resolve())
            elif until == "blocked":
                command("setblock 0 69 3 stone")
                wait_for("line broken", lambda: "空钩收回" in (ctl("messages")["actionbar"] or ""), 3)
                command("setblock 0 69 3 air")
            else:
                ctl("wait", until)
        finally:
            ctl("mouse", "right", "up")
        ctl("wait", 5)

    def catch_count():
        return sum(s["count"] for k, s in inventory().items() if k in ("minecraft:cod", "minecraft:salmon"))

    ctl("select", "civilization:primitive_fishing_rod")
    equip("roasted_grub", "offhand")
    ctl("look-at", 0.5, 68.9, 4.5)
    cast(2)
    assert "缺少钓饵" in ctl("messages")["actionbar"] and has("roasted_grub") and not catch_count()
    command("give @s civilization:wood_grub 2")
    equip("river_clam", "offhand")
    ctl("look", 180, 30)
    cast(2)
    assert has("river_clam") and has("wood_grub")["count"] == 2
    # Aim near the forward edge of a water block. Rechecking the line
    # must still hit that block, including when a cast just crosses a seam.
    ctl("look-at", 0.5, 68.9, 4.03)
    cast(2)
    assert "civilization:river_clam" not in inventory() and has("wood_grub")["count"] == 2
    assert not catch_count() and has("primitive_fishing_rod")["durability_left"] == 32
    cast("bite")
    assert has("wood_grub")["count"] == 1 and catch_count() == 1, (inventory(), ctl("messages")["actionbar"])
    assert has("primitive_fishing_rod")["damage"] == 1
    cast(145)
    assert "civilization:wood_grub" not in inventory() and catch_count() == 1
    assert has("primitive_fishing_rod")["damage"] == 1
    equip("river_clam", "offhand")
    cast("blocked")
    assert "civilization:river_clam" not in inventory() and catch_count() == 1
    print("Paleolithic: tackle, bait selection, dry, early, successful, late and blocked casts passed", flush=True)

    craft("antler", "minecraft:stick", "sinew", "flint_flake")
    ctl("select", "civilization:bone_harpoon")
    command("summon cod 0.5 68.35 4.5 {NoAI:1b,NoGravity:1b}")
    ctl("look-at", 0.5, 68.75, 4.5)
    ctl("mouse", "right", "down")
    wait_for("harpoon charge", lambda: (ctl("state")["using"] or {}).get("ticks", 0) >= 20)
    ctl("mouse", "right", "up")
    ctl("wait", 15)
    command("tp @s 0.5 68 4.5")
    wait_for("speared cod", lambda: "minecraft:cod" in inventory(), 5)
    assert has("bone_harpoon")["damage"] == 1
    ctl("select", "civilization:bone_harpoon")
    command("summon salmon 0.5 68.35 5.5 {NoAI:1b,NoGravity:1b}")
    salmon = wait_for("salmon", lambda: next((e for e in ctl("entities")["entities"]
                                              if e["type"] == "minecraft:salmon"
                                              and e["distance"] < 2), None))
    ctl("wait", 20)
    ctl("attack", salmon["id"])
    command("tp @s 0.5 68 5.5")
    wait_for("close-range salmon", lambda: "minecraft:salmon" in inventory(), 5)
    assert has("bone_harpoon")["damage"] == 2
    command("tp @s 0.5 69 0.5 0 6")
    command("fill -2 68 2 2 68 7 grass_block")
    reset()
    print("Paleolithic: barbed antler harpoon, throw, recovery and melee fishing passed", flush=True)

    # Supplying NBT exercises the same untamed wolf defaults as loading a chunk.
    equip("obsidian_spear")
    for kind, x, hp in [("brown_bear", -2, 64), ("smilodon", 4, 44)]:
        command(f"summon civilization:{kind} {x} 69 2 " + '{NoAI:1b,Tags:["combat_check"]}')
        target = wait_for(kind, lambda: next((e for e in ctl("entities")["entities"]
                                             if e["type"] == f"civilization:{kind}"
                                             and e["distance"] < 5), None))
        assert target["health"] == hp, target
        if kind == "brown_bear":
            ctl("wait", 20)
            hit = ctl("attack", target["id"])
            assert hit["hit"] and math.isclose(hit["health"], hp - 4.8, abs_tol=0.001), hit
    command("tp @e[tag=combat_check,type=civilization:brown_bear] -2 71 2")
    command("kill @e[tag=combat_check]")
    wait_for("mid-air kill lands", lambda: any(e["pos"][1] == 69 for e in bodies("brown_bear")))
    command("tp @s 0.5 69 0.5 0 6")
    print("Paleolithic: predator health and obsidian spear melee damage passed", flush=True)

    craft("flint_spearhead", "hardened_handle", "sinew", "resin_glue")
    assert has("flint_spear")["max_damage"] == 82
    ctl("select", "civilization:flint_spear")
    equip("atlatl", "offhand")
    command("summon civilization:deer 0 69 7 {NoAI:1b,Health:3.0f}")
    ctl("look", 0, 4)
    ctl("mouse", "right", "down")
    wait_for("charged throw", lambda: (ctl("state")["using"] or {}).get("ticks", 0) >= 20)
    ctl("mouse", "right", "up")
    body = wait_for("deer carcass", lambda: bodies("deer"))[0]
    command("tp @s 0.5 69 7.5")
    assert has("atlatl")["durability_left"] == 63
    assert has("flint_spear")["durability_left"] == 81
    assert "minecraft:beef" not in inventory() and "civilization:carcass" not in inventory()
    command("tp @s 0.5 69 4.8 0 28")
    ctl("wait", 12)
    x, y, z = body["pos"]
    ctl("look-at", x, y + 0.3, z)
    ctl("mouse", "right", "click")
    ctl("wait", 6)
    assert not loot()
    equip("flint_knife", "offhand")
    ctl("mouse", "right", "click")
    contents = wait_for("open with offhand knife", loot)
    assert contents[300]["item"] == "minecraft:beef" and contents[300]["count"] == 3
    assert len(contents) == 6
    ctl("click-slot", has("flint_spear")["slot"], "shift")
    ctl("wait", 5)
    assert loot() == contents
    ctl("click-slot", 300, "right")
    wait_for("take one", lambda: loot()[300]["count"] == 2)
    ctl("close")
    ctl("wait", 6)
    ctl("mouse", "right", "click")
    assert wait_for("reopen", loot)[300]["count"] == 2
    for slot in sorted(contents):
        ctl("click-slot", slot, "shift")
        ctl("wait", 3)
    wait_for("empty body gone", lambda: not bodies("deer"))
    assert inventory()["minecraft:beef"]["count"] == 3
    assert has("antler")["count"] == 2
    assert has("sinew")["count"] == 2 and has("bone") and has("raw_hide") and has("animal_fat")
    assert has("flint_knife")["damage"] == 1
    command("item replace entity @s weapon.offhand with air")
    ctl("give", "civilization:spear_bag")
    has("spear_bag")
    ctl("open-inventory")
    ctl("click-slot", has("flint_spear")["slot"])
    ctl("click-slot", 564)
    ctl("close")
    ctl("select", "civilization:spear_bag")
    ctl("use-item")
    wait_for("stored spear", lambda: "civilization:flint_spear" not in inventory())
    ctl("use-item")
    assert has("flint_spear")["durability_left"] == 81
    print("Paleolithic: composite spear, throw, recovery, butchery and storage passed", flush=True)

    craft("raw_hide", "flint_knife")
    assert has("rawhide_strip")["count"] == 4 and has("flint_knife")["damage"] == 1
    craft("tanned_hide", "bone_needle", "sinew")
    assert has("hide_pouch") and has("bone_needle")["damage"] == 1
    reset()
    command("tp @s 0.5 69 0.5 0 6")
    # Keep an unreadable old item on both sides of placement prediction.
    command('item replace entity @s weapon.mainhand with civilization:gathering_basket'
            '[minecraft:custom_data={"civilization:contents":[{id:"civilization:unknown",count:1}]}]')
    has("gathering_basket")
    ctl("interact", 0, 68, 2)
    ctl("wait", 5)
    assert block(0, 69, 2) == "minecraft:air"
    assert "civilization:unknown" in has("gathering_basket")["components"]

    # The old hand-held basket stored its stacks in custom_data.
    command('item replace entity @s weapon.mainhand with civilization:gathering_basket'
            '[minecraft:custom_data={"civilization:contents":[{id:"minecraft:flint",count:3}]}]')
    wait_for("loaded basket", lambda: "minecraft:flint" in has("gathering_basket")["components"])
    ctl("interact", 0, 68, 2)
    wait_for("basket placed", lambda: block(0, 69, 2) == "civilization:gathering_basket")
    assert "civilization:gathering_basket" not in inventory()
    equip("bundle_torch")
    ctl("interact", 0, 69, 2)
    saved = wait_for("basket with torch in hand", loot)
    assert (saved[300]["item"], saved[300]["count"]) == ("minecraft:flint", 3)
    assert [s["slot"] for s in ctl("screen")["slots"] if 300 <= s["slot"] < 560] == list(range(300, 308))
    slot = has("bundle_torch")["slot"]
    ctl("click-slot", slot, "shift")
    wait_for("basket deposit", lambda: loot().get(301, {}).get("item") == "civilization:bundle_torch")
    ctl("click-slot", 300, "right")
    ctl("click-slot", slot)
    wait_for("split stack", lambda: loot()[300]["count"] == 1)
    ctl("close")
    ctl("wait", 4)
    ctl("interact", 0, 69, 2)
    assert wait_for("reopened basket", loot)[300]["count"] == 1
    ctl("click-slot", 301, "shift")
    has("bundle_torch")
    ctl("click-slot", 300)
    ctl("click-slot", 307)
    wait_for("sparse basket", lambda: set(loot()) == {307})
    ctl("close")
    ctl("wait", 4)
    break_block(0, 69, 2)
    assert "minecraft:flint" in has("gathering_basket")["components"]
    assert inventory()["minecraft:flint"]["count"] == 2
    ctl("wait", 12)
    assert not any(e.get("item", {}).get("item") in {"minecraft:flint", "civilization:gathering_basket"}
                   for e in ctl("entities")["entities"] if e["type"] == "minecraft:item")
    ctl("select", "civilization:gathering_basket")
    ctl("wait", 4)
    ctl("interact", 0, 68, 2)
    wait_for("packed basket placed", lambda: block(0, 69, 2) == "civilization:gathering_basket")
    assert "civilization:gathering_basket" not in inventory()
    equip("gathering_basket")
    ctl("interact", 0, 69, 2)
    restored = wait_for("restored slots", loot)
    assert list(restored) == [307] and restored[307]["count"] == 1
    ctl("click-slot", has("gathering_basket")["slot"], "shift")
    ctl("wait", 3)
    assert loot() == restored and has("gathering_basket")
    ctl("click-slot", 307, "shift")
    wait_for("all flint accounted for", lambda: inventory()["minecraft:flint"]["count"] == 3)
    ctl("close")
    command("setblock 0 69 2 air")
    print("Paleolithic: eight-slot basket, migration, split, packing and nested basket refusal passed", flush=True)

    reset()
    command("tp @s 0.5 69 0.5 0 6")
    equip("snare")
    ctl("interact", 2, 68, 1)
    wait_for("set snare", lambda: block(2, 69, 1) == "civilization:snare")
    command("summon chicken 2 69 1 {NoAI:1b}")
    wait_for("triggered snare", lambda: block(2, 69, 1) == "minecraft:air")
    wait_for("snared chicken carcass", lambda: bodies("chicken"))
    print("Paleolithic: hide cutting, needle wear and trapping passed", flush=True)

    reset()
    command('setblock 0 69 3 civilization:hearth[stage=roaring]{fuel:4000,heat:460,dimension:"minecraft:overworld"}')
    for raw, product in [("bone", "bone_glue"), ("rawhide_strip", "hide_glue"),
                         ("birch_bark", "birch_tar")]:
        equip(raw)
        ctl("interact", 0, 69, 3)
        assert has(product)
    equip("punkwood")
    ctl("interact", 0, 69, 3)
    wait_for("live ember", lambda: "civilization:expires" in has("punkwood").get("components", ""))
    command("setblock 0 69 3 air")
    command('setblock 0 69 2 civilization:hearth{wood:4,dimension:"minecraft:overworld"}')
    ctl("select", "civilization:punkwood")
    ctl("interact", 0, 69, 2)
    wait_for("relit hearth", lambda: "stage=small" in ctl("block", 0, 69, 2)["state"])
    command("execute if entity @s[advancements={civilization:fire_pioneer=true}] run give @s minecraft:paper")
    wait_for("first day challenge", lambda: "minecraft:paper" in inventory(), 4)
    command("setblock 0 69 2 air")
    print("Paleolithic: three adhesives and first day challenge passed", flush=True)

    for glue in ["bone_glue", "hide_glue"]:
        craft(glue, "animal_fat")
        assert has("waterproof_glue")
    craft("flint_spearhead", "minecraft:stick", "fiber_cord", "waterproof_glue")
    assert '"civilization:adhesive":2' in has("flint_spear")["components"]
    print("Paleolithic: animal fat, sealed glue and waterproof spear passed", flush=True)

    # Craft from both kinds of stone, then exercise the same flame in
    # inventory, in the offhand and after placement.
    for stone, hammer in [("sandstone_chunk", "basalt_chunk"),
                          ("limestone_chunk", "quartzite_pebble")]:
        craft(stone, hammer, "animal_fat", "plant_fiber")
        assert has("grease_lamp") and has(hammer)
    craft("bundle_torch", "resin")
    assert '"civilization:burn_left":4800' in has("bundle_torch")["components"]
    ctl("select", "civilization:bundle_torch")
    wait_for("holding torch", lambda: (ctl("state")["held"] or {}).get("item") == "civilization:bundle_torch")
    assert block(0, 70, 0) == "minecraft:air"
    command('setblock 0 69 2 civilization:hearth[stage=roaring]{fuel:70000,heat:660,dimension:"minecraft:overworld"}')
    wait_for("hearth", lambda: block(0, 69, 2) == "civilization:hearth")
    ctl("interact", 0, 69, 2)
    ctl("wait", 6)
    assert block(0, 70, 0) == "civilization:torch_glow", (ctl("state")["held"],ctl("messages")["actionbar"],block(0,70,0))
    command("setblock 0 69 2 air")
    wait_for("torch level", lambda: ctl("light", 0, 70, 0, 0, 70, 0)["block"] == "b")
    # Sample the path while moving, including transitions between light cells.
    def lit_walk():
        row = ctl("light", 0, 70, 0, 0, 70, 16)["block"]
        assert "b" in row, row
        return row.rindex("b") >= 4

    ctl("key", "w", "down")
    try:
        wait_for("walking torch", lit_walk, 4)
    finally:
        ctl("key", "w", "up")
    wait_for("old torch cell cleared", lambda: block(0, 70, 0) == "minecraft:air")
    command("tp @s 0.5 69 0.5 0 6")
    wait_for("only one light remains",
             lambda: ctl("light", 0, 70, 0, 0, 70, 10)["block"] == "ba987654321")
    ctl("key", "f", "tap")
    ctl("wait", 5)
    assert block(0, 70, 0) == "civilization:torch_glow"
    ctl("key", "f", "tap")
    command('setblock 0 69 2 civilization:hearth{wood:3,dimension:"minecraft:overworld"}')
    wait_for("unlit", lambda: "stage=unlit" in ctl("block", 0, 69, 2)["state"])
    ctl("interact", 0, 69, 2)
    wait_for("borrow flame", lambda: "stage=small" in ctl("block", 0, 69, 2)["state"])
    command("setblock 0 69 2 air")
    ctl("interact", -1, 68, 2)
    wait_for("planted", lambda: "lit=true" in ctl("block", -1, 69, 2)["state"])
    wait_for("no held light", lambda: block(0, 70, 0) == "minecraft:air")
    equip("grease_lamp")
    ctl("interact", -1, 69, 2)
    wait_for("lamp ignited", lambda: "burn_until" in has("grease_lamp").get("components", ""))
    assert block(0, 70, 0) == "minecraft:air"
    ctl("interact", 1, 68, 2)
    wait_for("lamp placed", lambda: "lit=true" in ctl("block", 1, 69, 2)["state"])
    equip("animal_fat")
    ctl("interact", 1, 69, 2)
    wait_for("refill", lambda: "civilization:animal_fat" not in inventory())
    equip("bundle_torch")
    ctl("interact", -1, 69, 2)
    wait_for("relit torch", lambda: block(0, 70, 0) == "civilization:torch_glow")
    command("weather rain")
    wait_for("quenched torch", lambda: "lit=false" in ctl("block", -1, 69, 2)["state"])
    wait_for("quenched in hand", lambda: '"civilization:burn_until":0L' in has("bundle_torch")["components"])
    assert block(0, 70, 0) == "minecraft:air"
    wait_for("lamp alone", lambda: ctl("light", 1, 69, 2, 1, 69, 2)["block"] == "8")
    command("weather clear")
    command("setblock -1 69 2 air")
    # A recovered lamp keeps the extra oil and stays lit when placed again.
    break_block(1, 69, 2)
    command("tp @s 1.5 69 2.5")
    lamp = has("grease_lamp")
    fuel = re.search(r'"civilization:burn_left":(\d+)', lamp["components"])
    assert fuel and int(fuel[1]) > 1200 * 20, lamp
    command("tp @s 0.5 69 0.5 0 6")
    ctl("select", "civilization:grease_lamp")
    ctl("wait", 4)
    ctl("interact", 1, 68, 2)
    wait_for("recovered lamp", lambda: "lit=true" in ctl("block", 1, 69, 2)["state"])
    command("setblock 1 69 2 air")
    print("Paleolithic: torch, rain, flame transfer, lamp refuelling and recovery passed", flush=True)

    craft("plant_fiber", "plant_fiber", "plant_fiber")
    assert has("tinder_nest")
    craft("plant_fiber", "plant_fiber")
    assert has("fiber_cord")
    craft("firewood", "firewood", "fiber_cord", "tinder_nest")
    ctl("select", "civilization:shelter")
    ctl("interact", 0, 68, 2)
    wait_for("roof", lambda: block(0, 71, 2) == "civilization:shelter_roof")
    assert block(-1, 69, 2) == "civilization:shelter_post"
    craft("raw_hide", "tinder_nest", "fiber_cord")
    assert has("hide_mat")
    craft("tinder_nest", "tinder_nest", "fiber_cord")
    ctl("select", "civilization:straw_mat")
    ctl("interact", 0, 68, 2)
    wait_for("mat", lambda: block(0, 69, 2) == "civilization:straw_mat")
    command("weather rain")
    command("time set night")
    wait_for("rain", lambda: ctl("state")["weather"]["raining"])
    time.sleep(1)
    reset()
    command('setblock 0 69 3 civilization:hearth[stage=roaring]{fuel:15000,heat:660,dimension:"minecraft:overworld"}')
    ctl("interact", 0, 69, 2)
    wait_for("sleeping under cover", lambda: ctl("state")["sleeping"], 4)
    wait_for("next morning", lambda: ctl("state")["time"]["time_of_day"] < 1000)
    command("setblock 0 69 3 air")
    print("Paleolithic: shelter and fireside sleep in rain passed", flush=True)

    # A wolf flanking to the left can lose sight of the player behind a
    # shelter post. Isolate the fire test from the previous sleep test.
    command("fill -1 69 1 1 71 3 air")
    command("tp @s 3.5 69 0.5 0 5")
    command("difficulty normal")
    command("weather clear")
    command("time set night")
    command('setblock 3 69 1 civilization:hearth[stage=roaring]{fuel:15000,heat:660,dimension:"minecraft:overworld"}')
    command("summon civilization:dire_wolf 3 69 6")
    wolf = wait_for("wolf", lambda: next((e["id"] for e in ctl("entities")["entities"]
                                          if e["type"] == "civilization:dire_wolf" and e["distance"] < 10), None))

    def wolf_distance():
        return next(e["distance"] for e in ctl("entities")["entities"] if e.get("id") == wolf)

    wait_for("retreat from open fire", lambda: wolf_distance() > 12)
    command('setblock 3 69 1 civilization:hearth[stage=banked]{fuel:15000,heat:660,banked:1,dimension:"minecraft:overworld"}')
    wait_for("approach after banking", lambda: wolf_distance() < 4)
    print("Paleolithic: wolf retreats from open fire and approaches a banked hearth", flush=True)
