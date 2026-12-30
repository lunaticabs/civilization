"""Controlled encounters in a disposable flat world, with normal damage and AI."""


def exercise(ctl, wait_for):
    try:
        encounters(ctl, wait_for)
    except (TimeoutError, AssertionError):
        print("Player", ctl("state")["player"], flush=True)
        print("Wildlife", [e for e in ctl("entities")["entities"]
                           if e["type"].startswith("civilization:") and e["distance"] <= 22], flush=True)
        raise


def encounters(ctl, wait_for):
    def command(line):
        ctl("command", line)

    def animals(name):
        return [e for e in ctl("entities")["entities"] if e["type"] == f"civilization:{name}"]

    def find(name, test=lambda e: True):
        return next((e for e in animals(name) if test(e)), None)

    def summon(name, pos, extra=""):
        command(f'summon civilization:{name} {pos} ' + '{Tags:["trial"]' + extra + '}')
        return wait_for(name, lambda: find(name, lambda e: e["distance"] < 11), 4)

    def reset():
        command("kill @e[tag=trial]")
        command("tp @s 0.5 69 0.5 0 0")
        ctl("wait", 22)
        # Old bodies can physically block the next charge or attract
        # another scavenger. Leave the flat test lane clear.
        command("tp @e[type=!minecraft:player,distance=..32] 40 69 40")

    def meat():
        return next((s["count"] for s in ctl("screen").get("slots", [])
                     if s["slot"] == 300 and s.get("item") == "minecraft:beef"), 0)

    def pursue(animal):
        health = ctl("state")["player"]["health"]

        def struck():
            ctl("look-at-entity", animal["id"])
            return ctl("state")["player"]["health"] < health

        ctl("look-at-entity", animal["id"])
        ctl("key", "w", "down")
        try:
            wait_for(f"{animal['type']} turns on its pursuer", struck, 9)
        finally:
            ctl("key", "w", "up")

    ctl("wait-ready", 90)
    command("gamerule minecraft:send_command_feedback false")
    command("gamerule minecraft:spawn_mobs false")
    command("weather clear")
    command("time set noon")
    command("difficulty normal")
    command("fill -23 69 -23 23 76 23 air")
    command("fill -23 68 -23 23 68 23 grass_block")
    command("tp @s 0.5 69 0.5 0 0")
    command("gamemode survival")
    ctl("wait", 12)

    # A hyena must change the player's already open menu and the persistent
    # carcass together. One animal cannot empty a stack in adjacent AI ticks.
    command("item replace entity @s weapon.mainhand with civilization:flint_knife")
    summon("deer", "0.5 69 3", ",NoAI:1b")
    command("kill @e[tag=trial]")
    body = wait_for("deer carcass", lambda: find("carcass_deer"))
    ctl("wait", 22)
    x, y, z = body["pos"]
    ctl("look-at", x, y + 0.3, z)
    ctl("mouse", "right", "click")
    wait_for("three cuts", lambda: meat() == 3, 4)
    summon("hyena", "0.5 69 7.5")
    wait_for("scavenged cut", lambda: meat() == 2, 6)
    ctl("wait", 26)
    assert meat() == 2, ctl("screen")
    ctl("close")
    ctl("wait", 6)
    ctl("mouse", "right", "click")
    wait_for("persistent carcass contents", lambda: meat() == 2, 4)
    ctl("close")
    command("clear @s")
    print("Wildlife: one hyena removes one cut from a live and reopened carcass", flush=True)

    reset()
    command("time set night")
    command('summon civilization:dire_wolf 2.5 69 8.5 {NoAI:1b,Tags:["trial","mate"]}')
    command('summon civilization:dire_wolf 0.5 69 9.5 {Tags:["trial"]}')
    wolf = wait_for("wolf approaches with a partner",
                    lambda: find("dire_wolf", lambda e: e["distance"] < 6.5), 7)
    command("kill @e[tag=mate]")
    wait_for("same wolf breaks off after a death", lambda: find(
        "dire_wolf", lambda e: e["id"] == wolf["id"] and e["distance"] > 11), 6)
    print("Wildlife: a healthy wolf retreats when its packmate dies", flush=True)

    reset()
    summon("smilodon", "0.5 69 9.5")
    ctl("wait", 25)
    assert find("smilodon")["distance"] > 8, animals("smilodon")
    command("tp @s 0.5 69 0.5 180 0")
    wait_for("stalk from behind", lambda: find("smilodon", lambda e: e["distance"] < 7), 5)
    command("damage @e[type=civilization:smilodon,limit=1] 16 minecraft:player_attack by @s")
    wait_for("hurt cat abandons the attack", lambda: find(
        "smilodon", lambda e: e["health"] == 28 and e["distance"] > 10), 6)
    print("Wildlife: smilodon holds when watched and retreats after a heavy hit", flush=True)

    reset()
    cat = summon("smilodon", "0.5 69 4.5")
    light_hit = "damage @e[type=civilization:smilodon,tag=trial,limit=1] 1 minecraft:player_attack by @s"
    command(light_hit)
    wait_for("smilodon bites back", lambda: ctl("state")["player"]["health"] < 20, 4)
    ctl("wait", 25)
    nearby = find("smilodon", lambda e: e["id"] == cat["id"])
    assert nearby and nearby["health"] == 43 and nearby["distance"] < 6, nearby
    command(light_hit)
    wait_for("the same cat briefly breaks off after a second light hit", lambda: find(
        "smilodon", lambda e: e["id"] == cat["id"] and e["health"] == 42 and e["distance"] > 4), 4)
    pursue(cat)
    print("Wildlife: smilodon holds after a bite and can counter after two glancing hits", flush=True)

    reset()
    command("effect give @s minecraft:instant_health 1 4")
    command("time set noon")
    summon("brown_bear", "0.5 69 6.5")
    ctl("wait", 12)
    assert find("brown_bear")["distance"] > 5, animals("brown_bear")
    wait_for("bluff", lambda: find("brown_bear", lambda e: e["distance"] < 5.), 4)
    command("tp @s 0.5 69 -9.5 0 0")
    ctl("wait", 35)
    assert find("brown_bear")["pos"][2] > 3, animals("brown_bear")

    reset()
    # Start facing east, away from the player. The ox should turn west
    # to wind up and keep that bearing when the player dodges south.
    summon("aurochs", "2.5 69 0.5", ",Rotation:[-90.0f,0.0f]")
    ctl("wait", 9)
    command("tp @s 0.5 69 4.5 0 0")
    wait_for("sidestep a straight charge", lambda: find(
        "aurochs", lambda e: e["pos"][0] < 0 and abs(e["pos"][2] - 0.5) < 1), 5)
    # The control socket reports positions only. Record the server's
    # rotation check on an unused block outside the test lane.
    command("execute if entity @e[type=civilization:aurochs,tag=trial,y_rotation=85..95] "
            "run setblock -17 68 -17 gold_block")
    assert ctl("block", -17, 68, -17)["block"] == "minecraft:gold_block", animals("aurochs")
    assert ctl("state")["player"]["health"] == 20
    reset()
    command("gamerule minecraft:natural_health_regeneration false")
    boar = summon("wild_boar", "0.5 69 3.5")
    wait_for("standing in the charge takes damage", lambda: ctl("state")["player"]["health"] < 20, 4)
    wait_for("boar breaks away", lambda: find("wild_boar", lambda e: e["distance"] > 8.), 6)
    pursue(boar)
    print("Wildlife: bear warning, sidestep and a second charge when chasing a healthy boar", flush=True)

    # In daylight with empty hands and no meat there is no hunting incentive.
    # Wait out the wound, then follow without attacking a second time.
    for kind, hp in [("dire_wolf", 19), ("hyena", 17)]:
        reset()
        command("effect give @s minecraft:instant_health 1 4")
        ctl("wait", 10)
        animal = summon(kind, "0.5 69 3")
        command(f"damage @e[type=civilization:{kind},tag=trial,limit=1] 1 minecraft:player_attack by @s")
        wait_for("first bite", lambda: ctl("state")["player"]["health"] < 20, 4)
        after_bite = ctl("state")["player"]["health"]
        ctl("wait", 65)
        assert ctl("state")["player"]["health"] == after_bite
        pursue(animal)
        assert find(kind, lambda e: e["id"] == animal["id"] and e["health"] == hp), animals(kind)
        print(f"Wildlife: {kind} disengages, then bites a persistent pursuer by day", flush=True)

    reset()
    command("effect give @s minecraft:instant_health 1 4")
    command("fill -5 66 2 5 67 17 clay")
    command("fill -5 68 2 5 68 17 water")
    command("tp @s 0.5 68 2.5 0 0")
    summon("crocodile", "0.5 68.2 12.5")
    ctl("wait", 20)
    assert find("crocodile")["pos"][2] < 10.5, animals("crocodile")
    wait_for("swim in and bite", lambda: ctl("state")["player"]["health"] < 20, 4)

    reset()
    command("effect give @s minecraft:instant_health 1 4")
    command("fill -5 69 -12 5 69 1 grass_block")
    command("tp @s 0.5 70 -10.5 0 0")
    # No eligible target. Shore activity must not depend on hunting a player.
    command("gamemode creative")
    command('summon civilization:crocodile 0.5 68.2 4.5 {Tags:["trial"]}')
    wait_for("bask on a raised bank", lambda: find(
        "crocodile", lambda e: e["pos"][1] >= 70 and e["pos"][2] < 1.6), 5)
    wait_for("return to water without a target", lambda: find(
        "crocodile", lambda e: e["pos"][2] > 2 and e["pos"][1] < 69), 11)
    command("gamemode survival")
    assert ctl("state")["player"]["health"] == 20
    command("fill -5 69 -12 5 69 1 air")

    reset()
    command("fill -5 67 2 5 67 17 water")
    command("fill -5 69 -12 5 69 1 grass_block")
    command("tp @s 0.5 70 -4.5 0 0")
    command('summon civilization:crocodile 0.5 68.2 7.5 {Tags:["trial"]}')
    command("damage @e[type=civilization:crocodile,tag=trial,limit=1] 1 minecraft:player_attack by @s")
    croc = wait_for("injured crocodile crosses the bank", lambda: find(
        "crocodile", lambda e: e["health"] == 27 and e["pos"][1] >= 70 and e["pos"][2] < -1), 6)
    wait_for("bite on land", lambda: ctl("state")["player"]["health"] < 20, 4)
    command("tp @s 0.5 69 -20 0 0")
    wait_for("same crocodile returns to water", lambda: find(
        "crocodile", lambda e: e["id"] == croc["id"] and e["pos"][2] > 2 and e["pos"][1] < 69), 7)
    print("Wildlife: crocodile swims, basks, chases onto a raised bank and returns to water", flush=True)

    command("fill -5 69 -12 5 69 1 air")
    reset()
    command("gamerule minecraft:natural_health_regeneration true")
    command("fill -5 67 2 5 68 17 grass_block")
    command("time set night")
    species = ["dire_wolf", "hyena", "smilodon", "brown_bear", "crocodile", "wild_boar", "aurochs"]
    for i, kind in enumerate(species):
        summon(kind, f"{2 * i - 5.5} 69 4.5", ",Health:4.0f")
    ctl("wait", 60)
    for kind in species:
        animal = find(kind)
        assert animal and animal["health"] == 4 and animal["distance"] > 10., (kind, animal)
    print("Wildlife: all seven critically wounded species keep their distance", flush=True)

    reset()
    command("fill -3 69 6 3 72 16 stone")
    summon("dire_wolf", "0.5 69 4.5", ",Health:4.0f")
    wait_for("wounded wolf finds a side exit", lambda: find(
        "dire_wolf", lambda e: abs(e["pos"][0] - 0.5) > 3.5 and e["distance"] > 9), 7)
    print("Wildlife: wounded wolf escapes around an obstructed route", flush=True)
