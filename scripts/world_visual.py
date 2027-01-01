"""Check the real survival thermometer and a hearth before and after ignition."""
from PIL import Image

from engine import wait_for


# At noon near sea level the same player settles at 0, -62 and about +84.
# Marker columns are relative to the 81-pixel gauge in GUI coordinates.
CLIMATES = {
    "plains": (40, (255, 248, 230)),
    "snowy_plains": (16, (146, 217, 255)),
    "desert": (73, (255, 166, 136)),
}


def capture(ctl, output):
    def command(line):
        ctl("command", line)

    def has_xp():
        xp = ctl("state")["player"]["xp"]
        return xp["level"] == 12 and 0 < xp["progress"] < 1

    command("gamerule minecraft:send_command_feedback false")
    command("gamerule minecraft:spawn_mobs false")
    command("weather clear")
    command("gamemode spectator")
    command("tp @s 32.5 69 0.5 0 15")
    command("item replace entity @s armor.chest with air")
    ctl("wait", 20)
    for biome, ticks in [("plains", 25), ("snowy_plains", 350), ("desert", 580)]:
        command(f"fillbiome 20 60 -12 44 80 12 minecraft:{biome}")
        command("time set noon")
        if biome == "plains":
            command("gamemode survival")
            command("experience set @s 12 levels")
            command("experience set @s 7 points")
            wait_for("nonempty XP bar and level before checking they are hidden", has_xp)
        else:
            # The desert run also needs time to recover from the snow.
            command(f"tick sprint {ticks}")

        def settled():
            state = ctl("state")
            chilled = state["player"]["fov_modifier"] < 0.97
            return (6000 + ticks <= state["time"]["time_of_day"] < 7200
                    and chilled == (biome == "snowy_plains"))

        wait_for(f"{biome} temperature and movement speed", settled, 40)
        ctl("wait", 6)
        ctl("screenshot", output / f"camp-{biome}.png")

    command("time set noon")
    ctl("look-at", 32.5, 69.5, 3.5)
    for stage, fuel in [("unlit", "wood:4"), ("roaring", "fuel:16000,heat:660")]:
        command(f'setblock 32 69 3 civilization:hearth[stage={stage}]'
                f'{{{fuel},dimension:"minecraft:overworld"}}')
        wait_for(f"hearth {stage}", lambda: f"stage={stage}" in ctl("block", 32, 69, 3)["state"])
        ctl("wait", 12)
        ctl("screenshot", output / f"hearth-{stage}.png")


def thermometer(path, target, ink):
    with Image.open(path) as image:
        # 1152 x 768 logical window, including high-density displays.
        scale = image.width // 384
        if not scale or image.size != (384 * scale, 256 * scale):
            raise AssertionError(f"{path}: unexpected viewport {image.size}")
        left, top = image.width // 2 + 10 * scale, image.height - 29 * scale
        pixels = image.load()

        def sample(x, y):
            return pixels[left + x * scale + scale // 2, top + y * scale + scale // 2][:3]

        pins = [x for x in range(81) if all(min(sample(x, y)) > 238 for y in range(5))]
        if len(pins) != 1 or abs(pins[0] - target) > 1:
            raise AssertionError(f"{path}: expected one full-height marker near {target}, got {pins}")
        blue, middle, red = [sample(x, 2) for x in (6, 34, 77)]
        if blue[2] - blue[0] < 120 or min(middle) < 170 or red[0] - red[2] < 130:
            raise AssertionError(f"{path}: missing cold-to-hot gradient {blue}, {middle}, {red}")
        # The unoccupied left end of the XP row and its centered level are
        # separate draws. Either could leak through under the thermometer.
        bar = [sample(x, y) for x in range(-100, -68) for y in range(1, 4)]
        level = [sample(x, y) for x in range(-18, -2) for y in range(-6, 3)]
        if sum(g > 140 and g > r + 35 and g > b + 60 for r, g, b in bar) > 12:
            raise AssertionError(f"{path}: XP progress still visible")
        if sum(g > 225 and g > r + 90 and b < 65 for r, g, b in level) > 3:
            raise AssertionError(f"{path}: XP level still visible")
        # Count the label's foreground pixels without pinning a specific font.
        count = sum(
            all(abs(a - b) <= 16 for a, b in zip(pixels[x, y], ink))
            for x in range(left + 83 * scale, left + 98 * scale)
            for y in range(top - scale, top + 6 * scale)
        )
        if count < 3 * scale * scale:
            raise AssertionError(f"{path}: missing temperature label in {ink}, found {count} pixels")
        return {"marker": pins[0], "label_area": round(count / scale**2, 1)}


def hearth(path):
    with Image.open(path) as image:
        # Fixed view of the same block. Fire animates, so compare areas of
        # wood and flame near the crosshair rather than matching a frame.
        x, y = image.width // 2, image.height // 2
        radius = image.height // 6
        region = image.crop((x - radius, y - radius, x + radius, y + radius))
        area = region.width * region.height
        wood = flame = missing = 0
        for n, rgb in region.getcolors(area):
            r, g, b = rgb[:3]
            # Fire is more saturated than the wood, even in darker frames.
            if r < 180 and r > g + 8 and g > b + 8 and r - b < 90:
                wood += n
            if r >= 115 and g >= 36 and r > b + 95 and g > b + 28 and r > g + 5:
                flame += n
            if r > 165 and g < 45 and b > 165:
                missing += n
        if missing > area * 0.005:
            raise AssertionError(f"{path}: possible missing texture at the hearth")
        return {"wood": round(wood / area, 4), "flame": round(flame / area, 4)}


def check(output):
    readings = {biome: thermometer(output / f"camp-{biome}.png", pin, ink)
                for biome, (pin, ink) in CLIMATES.items()}
    unlit, roaring = [hearth(output / f"hearth-{stage}.png") for stage in ("unlit", "roaring")]
    if unlit["wood"] < 0.06 or roaring["wood"] < 0.03:
        raise AssertionError(f"missing hearth frame, unlit={unlit}, roaring={roaring}")
    if unlit["flame"] > 0.02 or roaring["flame"] - unlit["flame"] < 0.04:
        raise AssertionError(f"expected flames only after ignition, unlit={unlit}, roaring={roaring}")
    return {**readings, "unlit": unlit, "roaring": roaring}
