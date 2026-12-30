"""One real mountainside, then controlled weather and rest in the same disposable world."""


def exercise(ctl, wait_for, output):
    def command(line):
        ctl("command", line)

    def shot(name):
        ctl("wait", 4)
        ctl("screenshot", output / f"camp-{name}.png")

    def state():
        return ctl("state")

    def bar():
        return ctl("messages")["actionbar"] or ""

    def hearth(pos, stage):
        extra = ",banked:1" if stage == "banked" else ""
        heat = 1750 if stage == "coals" else 660
        command(f'setblock {pos} civilization:hearth[stage={stage}]'
                f'{{fuel:16000,heat:{heat},dimension:"minecraft:overworld"{extra}}}')

    def bears():
        return [e for e in ctl("entities")["entities"] if e["type"] == "civilization:brown_bear"]

    def lie_down():
        ctl("wait", 6)
        ctl("interact", 0, 110, 2)
        wait_for("lying on the hide mat", lambda: state()["sleeping"], 3)

    def startled():
        wait_for("woken before deep sleep", lambda: not state()["sleeping"], 5)
        ctl("wait", 14)
        assert state()["time"]["time_of_day"] > 12000, state()["time"]
        assert "六格" in bar(), bar()
        command("tp @s 0.5 110 0.5 0 15")

    ctl("wait-ready", 90)
    command("gamerule minecraft:send_command_feedback false")
    command("time set noon")
    command("weather clear")
    # Seed 237 has a north-facing recess above the meadow. No structure
    # placement, bear summon or terrain edits before inspecting the site.
    command("gamemode spectator")
    command("tp @s 151.5 117 109.5")
    ctl("wait", 65)
    ctl("look-at", 151.5, 117.4, 119.5)
    shot("overhang")
    bear = wait_for("den resident", lambda: next((e for e in bears() if e["distance"] < 16), None), 5)
    assert bear["health"] == 64 and bear["pos"][2] >= 120, bear
    column = [ctl("block", 151, y, 121)["block"] for y in range(115, 121)]
    assert column[0] != "minecraft:air" and column[1:3] == ["minecraft:air"] * 2, column
    assert any(block != "minecraft:air" for block in column[3:]), column
    hearth("151 116 118", "roaring")
    command("tp @s 151.5 116 113.5")
    command("gamemode survival")
    try:
        wait_for("bear escapes through the entrance", lambda: any(
            e["id"] == bear["id"] and e["pos"][2] < 111 for e in bears()), 8)
    except TimeoutError:
        shot("stuck")
        print("Bear and player", bears(), state()["player"], flush=True)
        for z in range(117, 123):
            print(z, [ctl("block", x, 118, z)["block"] for x in range(150, 153)], flush=True)
        raise
    shot("driven")
    command("setblock 151 116 121 civilization:hide_mat")
    command("tp @s 150.5 116 117.5")
    command("time set night")
    command("weather rain")
    wait_for("rain over the den", lambda: state()["weather"]["raining"])
    ctl("wait", 40)
    ctl("look-at", 151.5, 116.4, 119.5)
    # A recent gain normally draws both the level and the partially filled
    # XP bar. The thermometer replaces only their display.
    command("experience set @s 12 levels")
    command("experience set @s 7 points")
    wait_for("experience retained", lambda: state()["player"]["xp"]["level"] == 12, 3)
    assert 0 < state()["player"]["xp"]["progress"] < 1, state()["player"]["xp"]
    shot("settled")
    ctl("interact", 151, 116, 121)
    wait_for("sleep in the former den", lambda: state()["sleeping"], 3)
    wait_for("morning in the rock shelter", lambda: state()["time"]["time_of_day"] < 1000)
    print("Camp: the resident retreats through the entrance and its dry den lets us sleep", flush=True)

    command("gamemode spectator")
    command("weather clear")
    command("tp @s 0.5 115 0.5")
    ctl("wait", 40)
    command("fill -9 110 -8 9 128 10 air")
    command("fill -9 109 -8 9 109 10 grass_block")
    command("fillbiome -9 94 -8 9 122 10 minecraft:plains")
    command("tp @s 0.5 110 0.5 0 15")
    ctl("wait", 12)
    command("effect give @s minecraft:slow_falling 3 0 true")
    command("gamemode survival")
    command("time set noon")
    ctl("wait", 15)
    shot("mild")
    command("time set night")
    command("weather rain")
    wait_for("rain", lambda: state()["weather"]["raining"])
    ctl("wait", 310)
    shot("cold")
    # The client derives the field of view from the actual speed attribute.
    assert 0.95 < state()["player"]["fov_modifier"] < 0.97, state()["player"]
    command("item replace entity @s armor.chest with civilization:bark_poncho")
    wait_for("poncho lifts movement penalty", lambda: state()["player"]["fov_modifier"] == 1, 3)
    shot("cloak")
    print("Camp: sustained exposure slows movement and a poncho restores speed", flush=True)

    command("item replace entity @s armor.chest with air")
    command("setblock 0 110 2 civilization:hide_mat")
    ctl("wait", 8)
    ctl("interact", 0, 110, 2)
    wait_for("exposed mat refused", lambda: "淋雨" in bar(), 3)
    assert not state()["sleeping"]
    command("fill -2 113 1 2 113 5 stone")
    hearth("0 110 4", "banked")
    lie_down()
    startled()
    hearth("0 110 4", "roaring")
    command("setblock 0 110 3 stone")
    lie_down()
    startled()
    command("setblock 0 110 3 air")
    lie_down()
    ctl("wait", 48)
    command("setblock 0 110 4 air")
    startled()
    hearth("0 110 4", "coals")
    ctl("wait", 25)
    shot("hearth")
    lie_down()
    wait_for("morning", lambda: state()["time"]["time_of_day"] < 1000)
    print("Camp: wet mat, banked, hidden or lost fire, and sleep beside coals passed", flush=True)

    command("setblock 0 110 4 air")
    command("weather clear")
    command("time set noon")
    command("fillbiome -9 94 -8 9 122 10 minecraft:desert")
    command("tp @s 0.5 110 0.5 180 5")
    ctl("wait", 350)
    shot("hot")

    command("fill -5 159 -5 5 159 5 stone")
    command("fillbiome -5 152 -5 5 164 5 minecraft:plains")
    command("tp @s 0.5 160 0.5 0 15")
    wait_for("altitude chill", lambda: state()["player"]["fov_modifier"] < 0.97, 35)
    shot("high")
    command("item replace entity @s armor.chest with civilization:fur_coat")
    wait_for("fur coat lifts movement penalty", lambda: state()["player"]["fov_modifier"] == 1, 3)
    shot("coat")
    print("Camp: a fur coat restores normal speed at altitude", flush=True)

    # Compare like with like at sea level. The same player, sky, equipment
    # and time of day leave only the biome as a source of thermal change.
    command("gamemode spectator")
    command("item replace entity @s armor.chest with air")
    command("fill 24 69 -8 42 155 10 air")
    command("fill 24 68 -8 42 68 10 grass_block")
    command("tp @s 32.5 69 0.5 0 15")
    ctl("wait", 20)
    command("gamemode survival")
    for biome, ticks in [("plains", 60), ("forest", 60), ("taiga", 175),
                         ("snowy_plains", 155), ("jungle", 250), ("desert", 345)]:
        command("time set noon")
        command(f"fillbiome 20 60 -12 44 80 12 minecraft:{biome}")
        ctl("wait", ticks)
        shot(biome)
        speed = state()["player"]["fov_modifier"]
        assert (speed < 0.97) == (biome == "snowy_plains"), (biome, speed)
    print("Camp: six noon climates at the same elevation, including snow chill, passed", flush=True)
