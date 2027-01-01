"""Controlled encounters in a disposable flat world, with normal damage and AI."""
from math import dist


TORCH = ('item replace entity @s weapon.mainhand with civilization:bundle_torch'
         '[minecraft:custom_data={"civilization:burn_until":54000L,"civilization:burn_left":4800,'
         '"civilization:coated":1b},minecraft:custom_model_data={floats:[1.0f]}]')


def exercise(ctl, wait_for):
    try:
        encounters(ctl, wait_for)
        regroup(ctl, wait_for)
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
    # Start looking away. The wolf should back east while looking west
    # and slightly up at the player. A sidestep by the player changes yaw.
    wolf = summon("dire_wolf", "3.5 69 0.5", ",NoAI:1b,Rotation:[-90.0f,0.0f]")
    ctl("wait", 12)
    paused = find("dire_wolf", lambda e: e["id"] == wolf["id"])
    assert paused and dist(paused["pos"], (3.5, 69, 0.5)) < 0.1, paused
    command("data merge entity @e[type=civilization:dire_wolf,tag=trial,limit=1] {NoAI:0b}")

    def facing(yaw, marker):
        command(f"execute if entity @e[type=civilization:dire_wolf,tag=trial,"
                f"y_rotation={yaw},x_rotation=-25..-1] run setblock {marker} 68 -17 gold_block")
        assert ctl("block", marker, 68, -17)["block"] == "minecraft:gold_block", animals("dire_wolf")

    first = wait_for("the wolf opens a small gap", lambda: find(
        "dire_wolf", lambda e: e["id"] == wolf["id"] and e["distance"] > 3.4), 4)
    facing("85..95", -16)
    ctl("wait", 8)
    second = find("dire_wolf", lambda e: e["id"] == wolf["id"])
    assert 0.5 < second["distance"] - first["distance"] < 1.8, (first, second)
    command("tp @s 0.5 69 2.5 -90 0")
    ctl("wait", 6)
    facing("50..80", -15)
    command(TORCH)
    command("tp @s 2.5 69 2.5 -90 0")
    wait_for("the torch interrupts the backstep", lambda: find(
        "dire_wolf", lambda e: e["id"] == wolf["id"] and e["distance"] > 9), 5)
    command("clear @s")
    print("Wildlife: wolf resumes after NoAI, backs away facing the player, tracks a sidestep and flees fire", flush=True)

    # Neither wing has a reason to hunt by day. A real hit makes both
    # investigate, but their independent rolls can still end either probe.
    reset()
    command('summon civilization:dire_wolf 0.5 69 10.5 {Tags:["trial","hurt"]}')
    for x in (-2.5, 3.5):
        command(f'summon civilization:dire_wolf {x} 69 10.5 {{Tags:["trial"]}}')
    ctl("wait", 9)
    light_hit = "damage @e[tag=hurt,limit=1] 1 minecraft:player_attack by @s"
    command(light_hit)
    ctl("wait", 14)
    helpers = [e for e in animals("dire_wolf") if e["distance"] < 15 and e["health"] == 20]
    assert len(helpers) == 2 and all(e["pos"][2] < 10.25 for e in helpers), helpers
    print("Wildlife: two healthy wolves investigate one daytime hit on their packmate", flush=True)

    # A second glancing hit on the first adult used to make it flee to
    # the edge of sight and take both followers with it. Keep sight open.
    head = find("dire_wolf", lambda e: e["health"] == 19 and e["distance"] < 18)
    assert head and head["id"] < min(e["id"] for e in helpers), animals("dire_wolf")
    pack_ids = {head["id"], *(e["id"] for e in helpers)}
    command(light_hit)
    ctl("wait", 80)
    group = [e for e in ctl("entities", 155)["entities"] if e.get("id") in pack_ids]
    assert sorted(e["health"] for e in group) == [18, 20, 20], group
    farthest = max(e["distance"] for e in group)
    assert farthest < 24, group
    print(f"Wildlife: two light hits on the leader, all three remain within {farthest:.1f} blocks", flush=True)
    command("effect give @s minecraft:instant_health 1 4")

    # Form the pack before pausing one wing. Keep the leader still so an
    # ordinary regroup cannot look like the other wing answering a hit.
    reset()
    command('summon civilization:dire_wolf 0.5 69 10.5 {Tags:["trial","anchor"]}')
    command("effect give @e[tag=anchor] minecraft:slowness 10 10 true")
    command('summon civilization:dire_wolf -2.5 69 10.5 {Tags:["trial","hurt"]}')
    command('summon civilization:dire_wolf 3.5 69 10.5 {Tags:["trial"]}')
    ctl("wait", 9)
    observer = find("dire_wolf", lambda e: e["distance"] < 15 and e["pos"][0] > 2)
    assert observer, animals("dire_wolf")
    command("data merge entity @e[tag=hurt,limit=1] {NoAI:1b}")
    command(light_hit)
    # Check the usual response time, then wait out the 60-tick hit report.
    for delay in (14, 50):
        ctl("wait", delay)
        assert find("dire_wolf", lambda e: e["id"] == observer["id"]
                    and dist(e["pos"], observer["pos"]) < 0.25), animals("dire_wolf")
    victim = find("dire_wolf", lambda e: e["distance"] < 15 and e["health"] == 19)
    assert victim, animals("dire_wolf")
    command("data merge entity @e[tag=hurt,limit=1] {NoAI:0b}")
    command(light_hit)
    ctl("wait", 14)
    assert find("dire_wolf", lambda e: e["id"] == victim["id"] and e["health"] == 18), animals("dire_wolf")
    assert find("dire_wolf", lambda e: e["id"] == observer["id"] and e["health"] == 20
                and e["pos"][2] < observer["pos"][2] - 0.25), animals("dire_wolf")
    print("Wildlife: a packmate answers a fresh hit only after the wounded wolf resumes AI", flush=True)

    # The right wolf is behind the wall, the left wolf has direct sight.
    # While the pack is still close together the blind wolf should start
    # moving to investigate the report without waiting for the leader to roam.
    reset()
    command("fill 1 69 6 6 72 6 stone")
    command('summon civilization:dire_wolf -2.5 69 11.5 {Tags:["trial"]}')
    command('summon civilization:dire_wolf 2.5 69 11.5 {Tags:["trial"]}')
    ctl("wait", 9)
    blind = find("dire_wolf", lambda e: e["pos"][0] > 1 and e["distance"] < 15)
    command("time set 11500")
    ctl("wait", 24)
    assert find("dire_wolf", lambda e: e["id"] == blind["id"]
                and 7 < e["pos"][2] < blind["pos"][2] - 0.8), animals("dire_wolf")
    command("fill 1 69 6 6 72 6 air")
    print("Wildlife: a wolf behind a wall investigates its companion's sighting", flush=True)

    # Only the first adult is hurt. No fire, player hit or death alarm
    # can explain the other wolves abandoning their own probes.
    reset()
    command("time set noon")
    command('summon civilization:dire_wolf 0.5 69 8 {Tags:["trial","head"]}')
    for x in (-3, 4):
        command(f'summon civilization:dire_wolf {x} 69 8 {{Tags:["trial"]}}')
    ctl("wait", 7)
    command("time set 11500")
    ctl("wait", 10)
    original = {e["id"] for e in animals("dire_wolf") if e["distance"] < 12}
    assert len(original) == 3, original
    command("damage @e[tag=head,limit=1] 8 minecraft:generic")

    def follow_leader():
        group = [e for e in animals("dire_wolf") if e["id"] in original]
        if (sorted(e["health"] for e in group) == [12, 20, 20]
                and min(e["distance"] for e in group) > 12):
            return group

    wait_for("the two unhurt wolves break off with the fleeing leader", follow_leader, 7)
    print("Wildlife: two healthy wolves follow their fleeing leader", flush=True)

    def head_distance():
        return next(e["distance"] for e in ctl("entities", 155)["entities"]
                    if e["type"] == "civilization:dire_wolf"
                    and e.get("id") in original and e["health"] == 12)

    # Block the view behind the wolves, not the route in front of them.
    # Removing the wall during the same scare should restart the flight.
    wait_for("leader keeps going past the normal retreat gap", lambda: head_distance() > 22, 6)
    command("fill -30 69 4 30 74 4 stone")
    ctl("wait", 14)
    sheltered = head_distance()
    ctl("wait", 20)
    assert abs(head_distance() - sheltered) < 1.5, (sheltered, head_distance())
    command("fill -30 69 4 30 74 4 air")
    wait_for("leader leaves ordinary sensing range", lambda: head_distance() > 45, 8)
    wait_for("leader breaks open-ground sight", lambda: head_distance() >= 128, 28)
    ctl("wait", 25)
    escaped = head_distance()
    assert 127 <= escaped < 136, escaped
    print(f"Wildlife: leader stops behind cover at {sheltered:.1f} blocks, "
          f"then runs to {escaped:.1f} in the open", flush=True)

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
        if kind == "dire_wolf":
            # Let the wolf settle before the hit so the test exercises
            # self-defence after airborne knockback.
            ctl("wait", 7)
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

    reset()
    command("fill -3 69 6 3 72 16 air")
    command("effect give @s minecraft:instant_health 1 4")
    command("time set night")
    # Break sight during the probe. The old player position is still
    # reachable straight ahead, the new one is behind a wall to the side.
    command("fill 3 69 -4 3 73 12 stone")
    wolf = summon("dire_wolf", "0.5 69 10.5")
    wait_for("the wolf starts probing", lambda: find(
        "dire_wolf", lambda e: e["id"] == wolf["id"] and e["distance"] < 8.5), 6)
    command("tp @s 10.5 69 0.5 90 0")
    wait_for("search at the last sighting", lambda: find(
        "dire_wolf", lambda e: e["id"] == wolf["id"]
        and abs(e["pos"][0] - 0.5) < 1.5 and e["pos"][2] < 4.5), 5)
    print("Wildlife: the wolf searches the last sighting after the player breaks sight", flush=True)

    reset()
    command("fill 3 69 -4 3 73 12 air")
    ctl("wait", 25)
    # Look for the pack to spread during individual probes before drawing
    # it away with fire. No member has a reserved attack slot.
    for x in (0.5, -0.5, 1.5):
        command(f'summon civilization:dire_wolf {x} 69 10.5 {{Tags:["trial"]}}')

    def formation():
        group = [e for e in animals("dire_wolf") if e["distance"] < 20]
        if len(group) == 3:
            xs = [e["pos"][0] for e in group]
            if max(xs) - min(xs) > 5 and min(e["distance"] for e in group) < 7:
                return {e["id"] for e in group}

    ids = wait_for("three wolves spreading out during their probes", formation, 8)

    def nearest_wolf():
        distances = [e["distance"] for e in animals("dire_wolf") if e["id"] in ids]
        assert len(distances) == 3, distances
        return min(distances)

    def hearth(stage):
        command(f'setblock 0 69 1 civilization:hearth[stage={stage}]'
                f'{{fuel:15000,heat:660,banked:{int(stage == "banked")},dimension:"minecraft:overworld"}}')

    hearth("roaring")
    wait_for("all three wolves retreat", lambda: nearest_wolf() > 12)
    hearth("banked")
    ctl("wait", 10)
    assert nearest_wolf() > 10, animals("dire_wolf")
    wait_for("leader keeps fleeing after banking while the player is visible",
             lambda: find("dire_wolf", lambda e: e["id"] == min(ids) and e["distance"] > 22), 6)
    print("Wildlife: wolves flank, flee the fire and keep running after banking", flush=True)


def regroup(ctl, wait_for):
    def command(line):
        ctl("command", line)

    def wolves():
        return {e["id"]: e["pos"] for e in ctl("entities")["entities"]
                if e["type"] == "civilization:dire_wolf" and e["distance"] <= 30}

    def diameter(points):
        return max(dist(a, b) for a in points.values() for b in points.values())

    ctl("wait-ready", 90)
    command("gamerule minecraft:spawn_mobs false")
    command("gamemode creative")
    command("kill @e[tag=trial]")
    command("time set night")
    command("difficulty normal")
    command("weather clear")
    command("tp @s 0.5 69 0.5 0 0")
    ctl("wait", 22)
    command("tp @e[type=!minecraft:player,distance=..32] 40 69 40")
    command("setblock 0 69 1 air")  # Remove the hearth from the preceding trial.
    command(TORCH)
    command("gamemode survival")
    health = ctl("state")["player"]["health"]
    for tag, x, z in [("leader", 0.5, 4), ("second", -2.5, -1.5), ("third", 3.5, -1.5)]:
        command(f'summon civilization:dire_wolf {x} 69 {z} {{Tags:["trial","{tag}"]}}')

    def scattered():
        points = wolves()
        if (len(points) == 3 and diameter(points) > 16
                and min(dist(p, (0.5, 69, 0.5)) for p in points.values()) > 8):
            return points

    before = wait_for("the torch scatters three active wolves", scattered, 6)
    assert ctl("state")["player"]["health"] >= health
    # There is no eligible target to approach. Follow the same animals and
    # require the wings to return to the first adult, not to the player.
    command("gamemode creative")
    command("item replace entity @s weapon.mainhand with minecraft:air")
    ctl("wait", 8)
    leader, second, third = sorted(before)
    anchor = wolves()[leader]

    def together():
        points = wolves()
        if (points.keys() == before.keys()
                and max(dist(points[leader], p) for p in points.values()) <= 5):
            return points

    after = wait_for("both followers rejoin the waiting leader", together, 10)
    assert dist(anchor, after[leader]) < 3, (anchor, after)
    print(f"Wildlife: torch dispersal and reunion without prey, diameter "
          f"{diameter(before):.1f} -> {diameter(after):.1f} blocks", flush=True)
    for _ in range(4):
        ctl("wait", 40)
        points = wolves()
        assert points.keys() == before.keys() and diameter(points) < 14, points

    # Put the leader outside alarm range. A follower must remember the
    # successor even beyond the radius used for forming new packs.
    command("tp @e[tag=leader] 22.5 69 22.5")
    command("kill @e[tag=leader]")
    command("tp @e[tag=second] -9.5 69 0.5")
    command("tp @e[tag=third] 10.5 69 0.5")

    def succession():
        points = wolves()
        if second in points and third in points and dist(points[second], points[third]) <= 5:
            return points

    pair = wait_for("the next adult leads after the original leader dies", succession, 16)
    assert dist(pair[second], (-9.5, 69, 0.5)) < 3, pair
    print("Wildlife: the surviving follower rejoins the next adult", flush=True)

    # 7/20 was the exact boundary at which a wounded follower stopped
    # forever. Keep it at the same health for the whole round trip.
    command("time set noon")
    command("tp @e[tag=second] 0.5 69 19.5")
    command("tp @e[tag=third] 0.5 69 -3.5")
    command("gamemode survival")
    command("damage @e[tag=third,limit=1] 13 minecraft:player_attack by @s")

    def wounded():
        return next(e for e in ctl("entities")["entities"] if e["id"] == third)

    wait_for("the wounded follower flees the attacker", lambda: wounded()["distance"] > 12, 6)
    command("gamemode creative")
    ctl("wait", 160)
    wait_for("the same wolf rejoins after losing its target", succession, 14)
    assert wounded()["health"] == 7

    # The player is still visible, directly between two safe locations.
    command("tp @e[tag=second] 0.5 69 19.5")
    command("tp @e[tag=third] 0.5 69 -15.5")
    command("gamemode survival")
    ctl("wait", 6)

    def detour():
        wolf = wounded()
        assert wolf["health"] == 7 and wolf["distance"] > 13, wolf
        return succession()

    wait_for("the wounded wolf goes around the player to rejoin", detour, 22)
    print("Wildlife: a 7/20 wolf flees, rejoins with no target and skirts a visible player", flush=True)
