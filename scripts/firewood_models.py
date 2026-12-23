"""Generate one continuous, bound stack of long billets at each fill level."""
import json
from math import sqrt
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1] / "assets/civilization"
SIDES = ("down", "up", "north", "south", "west", "east")
# Rows from the ground up, billet width, row height, binding locations.
# The same profiles in src/hearth.rs define the selection and collision boxes.
PROFILES = [
    ((3, 3, 2), 2.30, 2.05, (8,)),
    ((3, 5, 5, 3), 2.20, 2.18, (4.8, 11.2)),
    ((4, 5, 6, 5, 4), 2.18, 2.32, (4.3, 11.7)),
    ((4, 6, 6, 6, 6, 4), 2.42, 2.30, (4, 12)),
]
WOOD = ("oak_log", "spruce_log", "stripped_oak_log", "dark_oak_log")
BARK = (0, 1, 0, 2, 1, 3, 0, 1, 2, 0, 3, 1, 0)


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
    for y, bevel in ((.17, bottom), (height, top)):
        span = radius - bevel
        yield box((left, y - .16, 8 - span - .09),
                  (right, y + .16, 8 + span + .09), "cord")
    for sign in (-1, 1):
        z = 8 + radius * sign
        yield box((left, .09 + bottom, z - .16),
                  (right, height - top + .09, z + .16), "cord")
        for y, slope, bevel in ((.17, -1, bottom), (height, 1, top)):
            if not bevel:
                continue
            cy = y - slope * bevel / 2
            cz = z - sign * bevel / 2
            extent = bevel / sqrt(2) + .09
            yield box((left, cy - extent, cz - .16), (right, cy + extent, cz + .16),
                      "cord", ("x", -45 * sign * slope, (x, cy, cz)))


def bundle(n):
    rows, pitch, step, ties = PROFILES[n - 1]
    assert sum(rows) == 8 * n
    for row, count in enumerate(rows):
        for col in range(count):
            # Stagger the split ends independently, keeping all pieces under both loops.
            seed = 13 * row + 7 * col + 11 * n
            y = .30 + row * step
            z = 8 + (col - count / 2) * pitch
            start = .08 + .18 * (seed % 8)
            end = 15.92 - .16 * ((seed * 5 + row) % 9)
            bark = WOOD[BARK[(seed + row * 3) % len(BARK)]]
            yield box((start, y, z + .025), (end, y + step - .045, z + pitch - .025), bark)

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


def generate():
    stages = ("unlit", "small", "roaring", "banked", "ash")
    variants = {f"stage={s}": {"model": f"civilization:block/hearth_{s}"} for s in stages}
    textures = {wood + suffix: "minecraft:block/" + wood + suffix
                for wood in WOOD for suffix in ("", "_top")}
    textures.update(particle="minecraft:block/oak_log", cord="minecraft:block/stripped_birch_log",
                    knot="minecraft:block/stripped_oak_log")
    entries = []
    for n in range(1, len(PROFILES) + 1):
        variants[f"stage=stack_{n}"] = {"model": model(n)["model"]}
        entries.append({"threshold": n, "model": model(n)})
        scale = (.79, .71, .66, .61)[n - 1]
        gui = {"rotation": [28, 328, 0], "translation": [0, (3, 2, 1.2, .4)[n - 1], 0],
               "scale": [scale] * 3}
        header = {"parent": "minecraft:block/block", "textures": textures, "display": {"gui": gui}}
        lines = [json.dumps(e, separators=(",", ":")) for e in bundle(n)]
        content = json.dumps(header, indent=2)[:-2] + ',\n  "elements": [\n    '
        content += ",\n    ".join(lines) + "\n  ]\n}\n"
        (ROOT / f"models/block/firewood_{n}.json").write_text(content)
    write(ROOT / "blockstates/hearth.json", {"variants": variants})
    write(ROOT / "items/firewood_bundle.json", {"model": {
        "type": "minecraft:range_dispatch", "property": "civilization:firewood_groups",
        "fallback": model(1), "entries": entries}})


if __name__ == "__main__":
    generate()
