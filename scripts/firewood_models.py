"""Generate loose firewood and tied bundles at each fill level."""
import json
from math import cos, radians, sin, sqrt
from pathlib import Path
from random import Random

ROOT = Path(__file__).resolve().parents[1] / "assets/civilization"
SIDES = ("down", "up", "north", "south", "west", "east")
# Rows from the ground up, average width, row height, binding locations.
# The same profiles in src/hearth.rs define the selection and collision boxes.
PROFILES = [
    ((3, 3, 2), 2.30, 2.05, (8,)),
    ((3, 5, 5, 3), 2.20, 2.18, (4.8, 11.2)),
    ((4, 5, 6, 5, 4), 2.18, 2.32, (4.3, 11.7)),
    ((4, 6, 6, 6, 6, 4), 2.42, 2.30, (4, 12)),
]
WOOD = ("oak_log", "spruce_log", "stripped_oak_log", "dark_oak_log")
BARK = (0, 1, 0, 2, 1, 3, 0, 1, 0, 0, 3, 1, 0)


def write(path, data):
    path.write_text(json.dumps(data, ensure_ascii=False, indent=2) + "\n")


def coords(values):
    return [round(v, 3) for v in values]


def box(lo, hi, material, rotation=None):
    faces = {}
    for side in SIDES:
        face = {"texture": "#" + material}
        if material in WOOD:
            if side in ("west", "east"):
                face.update(texture="#" + material + "_top", uv=[1, 1, 15, 15])
            else:
                face.update(uv=[4, 0, 8, 16], rotation=90)
        else:
            face["uv"] = [5, 1, 9, 15]
        faces[side] = face
    part = {"from": coords(lo), "to": coords(hi), "faces": faces}
    if rotation:
        axis, angle, pivot = rotation
        part["rotation"] = dict(axis=axis, angle=angle, origin=coords(pivot))
    return part


def binding(x, radius, height, bottom, top):
    """Trace a closed loop in the yz plane, clipping the shoulders at 45 degrees."""
    left, right = x - .38, x + .38
    for y, bevel in ((.19, bottom), (height, top)):
        span = radius - bevel
        yield box((left, y - .16, 8 - span - .09),
                  (right, y + .16, 8 + span + .09), "cord")
    for sign in (-1, 1):
        z = 8 + radius * sign
        yield box((left, .09 + bottom, z - .16),
                  (right, height - top + .09, z + .16), "cord")
        for y, slope, bevel in ((.19, -1, bottom), (height, 1, top)):
            if not bevel:
                continue
            cy = y - slope * bevel / 2
            cz = z - sign * bevel / 2
            extent = bevel / sqrt(2) + .09
            yield box((left, cy - extent, cz - .16), (right, cy + extent, cz + .16),
                      "cord", ("x", -45 * sign * slope, (x, cy, cz)))


def limb(x, y, z, direction, length, width, bark, axis, angle):
    """Start the offshoot inside the parent so the fork stays connected."""
    # Keep the rotated tip inside the block, even on the widest bundle.
    r = width / 2
    c, s = cos(radians(angle)), abs(sin(radians(angle)))
    along = 16 - x if direction > 0 else x
    across = (16 - y if angle > 0 else y) if axis == "z" else (z if angle > 0 else 16 - z)
    length = min(length, (along - .04 - r * s) / c, (across - .04 - r * c) / s)
    left, right = sorted((x - direction * .3, x + direction * length))
    return box((left, y - r, z - r), (right, y + r, z + r),
               bark, (axis, direction * angle, (x, y, z)))


def bundle(n):
    rows, pitch, step, ties = PROFILES[n - 1]
    assert sum(rows) == 8 * n
    rng = Random(317 * n)
    # Row, column, end, axis and angle. Keep the forks outside the bindings.
    forks = {
        (len(rows) - 1, 0): (-1, "z", 45),
        (1, 0): (1, "y", 45),
        (1, rows[1] - 1): (-1, "y", -45),
    }
    if n > 1:
        forks[len(rows) - 1, rows[-1] - 1] = (1, "z", 22.5)
    if n > 2:
        forks[len(rows) - 2, 0] = (-1, "z", 45)
        forks[len(rows) - 2, rows[-2] - 1] = (1, "z", 45)

    for row, count in enumerate(rows):
        # Vary individual diameters while filling the same span inside the rope.
        widths = [rng.uniform(.68, 1.32) for _ in range(count)]
        unit = count * pitch / sum(widths)
        edge = 8 - count * pitch / 2
        for col, weight in enumerate(widths):
            width = weight * unit
            z = edge + width / 2
            edge += width
            y = .30 + (row + .5) * step + rng.uniform(-.16, .16)
            start, end = rng.uniform(.05, 2.85), rng.uniform(13.15, 15.95)
            bark = WOOD[rng.choice(BARK)]
            roll = rng.choice((-45, -22.5, 0, 22.5, 45))
            scale = {0: .99, 22.5: .84, 45: .78}[abs(roll)]
            rz = width * scale / 2
            ry = step * scale * rng.uniform(.38, .54)
            if row == 0:
                y = max(y, .12 + (ry if not roll else (ry + rz) / sqrt(2)))
            fork = forks.get((row, col))
            if fork:
                direction, axis, angle = fork
                x = ties[-1] + .65 if direction > 0 else ties[0] - .65
                if n == 1:
                    x = 10 if direction > 0 else 6
                if direction > 0:
                    end = max(end, 15.35)
                else:
                    start = min(start, .65)
                length = min(4.7, min(x, 16 - x) + .45)
                yield limb(x, y, z, direction, length, rng.uniform(.68, 1.04), bark, axis, angle)
            elif rng.random() < .38:
                # A thinner, crooked tip breaks up the lines of the long shafts.
                direction = rng.choice((-1, 1))
                if direction > 0:
                    end = max(13, end - 1.8)
                    x = end - .45
                else:
                    start = min(3, start + 1.8)
                    x = start + .45
                angle = 22.5 if row == 0 else rng.choice((-22.5, 22.5))
                yield limb(x, y, z, direction, rng.uniform(2, 3.25),
                           min(ry, rz) * 1.35, bark, "z", angle)
            yield box((start, y - ry, z - rz), (end, y + ry, z + rz), bark,
                      ("x", roll, (8, y, z)) if roll else None)

    radius = max(rows) * pitch / 2 + .12
    height = .40 + len(rows) * step
    bottom = (max(rows) - rows[0]) * pitch / 2
    top = (max(rows) - rows[-1]) * pitch / 2
    for x in ties:
        yield from binding(x, radius, height, bottom, top)
    # A single length of cord runs over the crown and ends in a crossed knot.
    if len(ties) == 2:
        yield box((ties[0], height - .09, 7.72), (ties[1], height + .21, 8.28), "cord")
    knot = ties[-1]
    yield box((knot - .59, height + .11, 7.45), (knot + .59, height + .55, 8.55), "knot")
    for sign in (-1, 1):
        yield box((knot - 1.94, height + .13, 7.78), (knot, height + .44, 8.22),
                  "cord", ("y", sign * 22.5, (knot, height, 8)))


def model(n):
    return {"type": "minecraft:model", "model": f"civilization:block/firewood_{n}"}


def split_textures():
    from forage_textures import png

    # End grain curves around the narrow tip. The last two pixels along
    # the convex edge are the bark seen in section.
    palette = [bytes.fromhex(c + "ff") for c in (
        "39251e 563622 775036 996139 b97742 cf9155 e1a762 ebba75 "
        "f4cb8a ffe1aa").split()]
    rim = [10, 11, 12, 13, 13, 14, 14, 14, 14, 14, 13, 13, 12, 11, 10, 9]
    rng = Random(461)

    def cut(x, y):
        depth = rim[x] - y
        if depth <= 0:
            return rng.choice([0, 1, 1, 2])
        if (x == 8 and y >= 11) or (x == 7 and 9 <= y <= 10):
            return 3
        if depth == 1:
            return 8
        radius = sqrt(((x-7)*1.25)**2 + (y+1)**2)
        return (4, 5, 6, 6, 5, 7, 7, 6, 5, 7, 8, 6, 5, 7, 8, 7, 6)[int(radius)]

    # Fibres turn around the dark eye and lighten towards the sapwood.
    grain = [
        "6546555556665566",
        "7766776667677777",
        "6666655555666665",
        "5566566777566656",
        "7666677788655666",
        "6667777655687776",
        "5556656433576666",
        "7766655422477665",
        "8877777433566777",
        "7778888654677888",
        "6655677888877777",
        "7766677777788877",
        "8888777666666778",
        "7777888899988887",
        "9998888888888999",
        "5456677655456667",
    ]
    folder = ROOT / "textures/block"
    png(folder / "firewood_end.png", [[palette[cut(x,y)] for x in range(16)] for y in range(16)])
    png(folder / "firewood_grain.png", [[palette[int(v)] for v in row] for row in grain])


def split_model():
    return {"parent": "minecraft:block/block", "loader": "civilization:split_firewood",
            "textures": {"bark": "civilization:block/tinder_rind",
                         "end": "civilization:block/firewood_end",
                         "grain": "civilization:block/firewood_grain", "particle": "#bark"}}


def write_model(name, header, parts):
    lines = [json.dumps(e, separators=(",", ":")) for e in parts]
    content = json.dumps(header, indent=2)[:-2] + ',\n  "elements": [\n    '
    content += ",\n    ".join(lines) + "\n  ]\n}\n"
    (ROOT / f"models/{name}.json").write_text(content)


def firewood_item():
    first = {"rotation": [32, 163, 40], "translation": [-.45, 3.1, 0], "scale": [.6]*3}
    third = {"rotation": [90, 55, -46], "translation": [0, 3, 1], "scale": [.75]*3}
    display = {"gui": {"rotation": [-54, -27, 34], "scale": [1.15]*3},
               "firstperson_righthand": first, "firstperson_lefthand": first,
               "thirdperson_righthand": third, "thirdperson_lefthand": third,
               "ground": {"rotation": [0, 0, 0], "translation": [0, 2, 0], "scale": [.65]*3}}
    write(ROOT / "models/item/firewood.json", dict(split_model(), display=display))
    write(ROOT / "items/firewood.json", {"model": {
        "type": "minecraft:model", "model": "civilization:item/firewood"}})


def generate():
    stages = ("unlit", "small", "roaring", "banked", "ash", "coals", "hot_ash")
    variants = {f"stage={s}": {"model": f"civilization:block/hearth_{s}"} for s in stages}
    textures = {wood + suffix: "minecraft:block/" + wood + suffix
                for wood in WOOD for suffix in ("", "_top")}
    textures.update(particle="minecraft:block/oak_log", cord="minecraft:block/stripped_birch_log",
                    knot="minecraft:block/stripped_oak_log")
    split_textures()
    firewood_item()
    loose_variants = {}
    for n in range(1, 5):
        name = f"loose_firewood_{n}"
        loose_variants[f"count={n}"] = {"model": f"civilization:block/{name}"}
        write(ROOT / f"models/block/{name}.json", split_model())
    write(ROOT / "blockstates/loose_firewood.json", {"variants": loose_variants})
    entries = []
    for n in range(1, len(PROFILES) + 1):
        variants[f"stage=stack_{n}"] = {"model": model(n)["model"]}
        entries.append({"threshold": n, "model": model(n)})
        scale = (.79, .71, .66, .61)[n - 1]
        gui = {"rotation": [28, 328, 0], "translation": [0, (3, 2, 1.2, .4)[n - 1], 0],
               "scale": [scale] * 3}
        header = {"parent": "minecraft:block/block", "textures": textures, "display": {"gui": gui}}
        write_model(f"block/firewood_{n}", header, bundle(n))
    write(ROOT / "blockstates/hearth.json", {"variants": variants})
    write(ROOT / "items/firewood_bundle.json", {"model": {
        "type": "minecraft:range_dispatch", "property": "civilization:firewood_groups",
        "fallback": model(1), "entries": entries}})


if __name__ == "__main__":
    generate()
