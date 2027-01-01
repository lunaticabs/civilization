"""Visual checks for the in-game journal at a 384 x 256 GUI viewport."""
from PIL import Image, ImageChops, ImageStat

from engine import wait_for


def capture(ctl, output):
    def presented():
        # Wait for the newly drawn page and its click targets, not a wall-clock delay.
        frame = ctl("ui")["frame"]
        wait_for("journal redraw", lambda: ctl("ui")["frame"] >= frame + 2)

    def shot(name):
        presented()
        ctl("screenshot", output / f"journal-{name}.png")

    def catalog(language):
        ctl("open-inventory")
        wait_for("survival inventory", lambda: ctl("screen").get("craft_size") == 2)
        ctl("key", "j", "tap")
        presented()
        ctl("click-at", 319, 17)  # All items, including undiscovered materials.
        shot(language)

    def close():
        ctl("key", "escape", "tap")
        ctl("close")
        wait_for("journal closed", lambda: ctl("state")["screen"] == "playing")

    ctl("command", "gamemode survival")
    wait_for("survival", lambda: ctl("state")["gamemode"] == "survival")
    catalog("en")
    ctl("key", "right", "tap")
    shot("next")
    ctl("key", "left", "tap")
    shot("back")
    ctl("click-at", 67, 42)
    ctl("type", "Hearth")
    ctl("key", "enter", "tap")
    shot("hearth")
    close()
    ctl("options-set", "lang", "zh_cn")
    catalog("zh")
    close()


# Compare at the requested window size. This keeps 1x displays at native
# resolution and gives 2x displays an integer downsample for thin glyphs.
SCALE = 3
PAPER, GRID, WELL = "#ffedc5", "#f2dcae", "#ebd5a5"
INK, LIGHT, GREEN, RUST = "#38281d", "#fff1cd", "#26594c", "#923f24"
TITLE = (23, 11, 115, 24)
NAME = (197, 35, 327, 48)
NOTE = (168, 66, 369, 106)
DETAIL = (168, 36, 194, 62)
COUNTER = (315, 130, 345, 145)
RESULT = (240, 150, 257, 167)
GRID_X = (32, 77, 122)
GRID_Y = (56, 94, 132, 171, 209)


def region(image, box):
    return image.crop(tuple(v * SCALE for v in box))


def distance(image, color):
    r, g, b = ImageChops.difference(image, Image.new("RGB", image.size, color)).split()
    return ImageChops.lighter(r, ImageChops.lighter(g, b))


def coverage(image, color, tolerance=16):
    """Fraction within the requested tolerance on every colour channel."""
    return sum(distance(image, color).histogram()[:tolerance + 1]) / (image.width * image.height)


def same_sprite(image, box, reference, name):
    """Compare the two silhouettes at the same size, ignoring slot colour and padding."""
    def outline(area, background):
        mask = distance(region(image, area), background).point(lambda x: 255 if x > 35 else 0)
        return mask.crop(mask.getbbox()).resize((32, 32), Image.Resampling.BOX)

    diff = ImageChops.difference(outline(box, WELL), outline(reference, PAPER))
    mismatch = ImageStat.Stat(diff).mean[0] / 255
    require(mismatch < 0.19, f"{name}: sprite differs from its reference by {mismatch:.1%}")


def changed(a, b, box):
    """Fraction of visible changes in this field, ignoring low-contrast noise."""
    diff = ImageChops.difference(region(a, box), region(b, box)).convert("L")
    return sum(diff.histogram()[30:]) / (diff.width * diff.height)


def require(ok, message):
    if not ok:
        raise AssertionError(message)


def page(path, hearth=False):
    with Image.open(path) as raw:
        scale = raw.width // 384
        require(scale and raw.size == (384 * scale, 256 * scale), f"{path}: viewport {raw.size}")
        image = raw.convert("RGB").resize((384 * SCALE, 256 * SCALE), Image.Resampling.BOX)

    def painted(name, box, color, minimum):
        # Thin font strokes blend with the page more than solid panels do.
        tolerance = 32 if color in (INK, LIGHT, GREEN, RUST) else 16
        amount = coverage(region(image, box), color, tolerance)
        require(amount >= minimum, f"{path}: {name} missing or covered ({amount:.1%} visible)")

    def icon(name, box, background):
        patch = region(image, box)
        amount = 1 - coverage(patch, background)
        # Reject empty slots, solid overlays and the missing-texture checkerboard.
        require(0.055 < amount < 0.85 and coverage(patch, "#ff00ff") < 0.02,
                f"{path}: {name} icon missing or obscured ({amount:.1%} foreground)")
        return amount

    painted("header", (7, 7, 376, 29), "#443024", 0.35)
    painted("journal title", TITLE, LIGHT, 0.025)
    painted("detail panel", (164, 32, 374, 247), PAPER, 0.68)
    painted("unobstructed heading", (262, 31, 375, 64), PAPER, 0.93)
    painted("item name", NAME, INK, 0.010)
    painted("discovery status", (197, 48, 337, 59), GREEN, 0.012)
    painted("field note", NOTE, INK, 0.018)
    painted("page number", COUNTER, INK, 0.035)
    icon("selected item", DETAIL, PAPER)
    for n, x in enumerate((125, 182, 239, 296)):
        painted(f"tab {n + 1} label", (x, 10, x + 54, 25), INK if n < 3 else LIGHT, 0.018)

    if hearth:
        # Searching for Hearth leaves one record and four occupied crafting cells.
        painted("filtered list", (12, 96, 155, 244), GRID, 0.97)
        painted("selected result", (13, 57, 55, 91), GREEN, 0.55)
        icon("search result", (22, 57, 46, 75), GREEN)
        for x in (170, 194):
            for y in (168, 192):
                icon(f"firewood at {x},{y}", (x, y, x + 17, y + 17), WELL)
        icon("crafted hearth", (235, 180, 252, 197), WELL)
        same_sprite(image, (235, 180, 252, 197), DETAIL, "Hearth recipe output")
        painted("crafting instructions", (263, 164, 368, 211), INK, 0.035)
        painted("fill control", (350, 229, 367, 246), GREEN, 0.60)
        painted("fill symbol", (350, 229, 367, 246), LIGHT, 0.01)
        return image, []

    # The first five rows have three columns. The icon strip stops above
    # even a two-line caption, so a label cannot pass for a missing sprite.
    icons = []
    for row, y in enumerate(GRID_Y):
        for col, x in enumerate(GRID_X):
            cell = f"row {row + 1} column {col + 1}"
            bg, fg = (GREEN, LIGHT) if row == col == 0 else (PAPER, INK)
            painted(cell, (x - 19, y + 1, x + 19, y + 35), bg, 0.54)
            icons.append(icon(cell, (x - 12, y + 1, x + 12, y + 19), bg))
            painted(cell + " caption", (x - 20, y + 25, x + 20, y + 35), fg, 0.012)
    icon("flint", (170, 150, 187, 167), WELL)
    same_sprite(image, (170, 150, 187, 167), DETAIL, f"{path}: flint input")
    icon("hammerstone", (196, 150, 213, 167), WELL)
    icon("knapped product", RESULT, WELL)
    painted("strike count", (168, 171, 310, 184), RUST, 0.014)
    painted("knapping instructions", (168, 184, 368, 227), INK, 0.024)
    return image, icons


def check(output):
    first, icons = page(output / "journal-en.png")
    second, _ = page(output / "journal-next.png")
    back, _ = page(output / "journal-back.png")
    chinese, _ = page(output / "journal-zh.png")
    hearth, _ = page(output / "journal-hearth.png", hearth=True)
    require(changed(first, hearth, DETAIL) > 0.12, "Hearth search left the flint selected")
    require(changed(first, second, DETAIL) < 0.02, "turning a recipe changed the selected item")
    require(changed(first, second, (168, 148, 216, 170)) < 0.02, "turning changed the raw material or hammer")
    # The English catalog itself contains both expected results in the grid.
    # Right must advance from flake (row 3, column 2) to blade (row 4, column 3).
    same_sprite(first, RESULT, (65, 133, 89, 151), "first flint recipe")
    same_sprite(second, RESULT, (110, 172, 134, 190), "second flint recipe")
    product = changed(first, second, RESULT)
    require(product > 0.06 and changed(first, second, COUNTER) > 0.009,
            "Right did not change both the knapped product and recipe number")
    for box in (RESULT, COUNTER):
        require(changed(first, back, box) < 0.005, "Left did not restore the first recipe")
    for box in (DETAIL, RESULT):
        require(changed(first, chinese, box) < 0.02, "language switch changed the displayed item")
    for label, box in (("journal title", TITLE), ("item name", NAME), ("field note", NOTE)):
        require(changed(first, chinese, box) > 0.018, f"{label} unchanged after switching to zh_cn")
    refreshed = sum(changed(first, chinese, (x - 20, y + 25, x + 20, y + 35)) > 0.07
                    for y in GRID_Y for x in GRID_X)
    require(refreshed >= 12, f"only {refreshed} grid captions refreshed after switching to zh_cn")
    return {"grid_icons": len(icons), "min_icon_coverage": round(min(icons), 3),
            "recipe_change": round(product, 3), "translated_tiles": refreshed,
            "translation_change": round(changed(first, chinese, NOTE), 3)}
