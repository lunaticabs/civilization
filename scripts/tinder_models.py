"""Generate block and inventory geometry for the wild fire-starting materials."""
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1] / "assets/civilization"
FACES = "north east south west up down".split()


def write(name, obj):
    (ROOT / (name + ".json")).write_text(json.dumps(obj, indent=2) + "\n")


def box(a, b, texture, rotation=None, ends=None):
    faces = {f: {"texture": "#" + (ends if ends and f in ("up", "down") else texture)}
             for f in FACES}
    part = dict(zip(("from", "to", "faces"), (a, b, faces)))
    if rotation:
        axis, angle, pivot = rotation
        part["rotation"] = dict(axis=axis, angle=angle, origin=pivot)
    return part


def model(name, parts, scale=1, shift=0, *, materials=None, transforms=None):
    textures = {face["texture"][1:] for p in parts for face in p["faces"].values()}
    header = {"parent": "minecraft:block/block",
              "textures": materials or {t: "minecraft:block/" + t for t in sorted(textures)},
              "display": transforms or {"gui": {"rotation": [25, 330, 0], "scale": [scale]*3,
                                  "translation": [0, shift, 0]}}}
    header["textures"]["particle"] = header["textures"][parts[0]["faces"]["north"]["texture"][1:]]
    body = ",\n    ".join(json.dumps(p, separators=(",", ":")) for p in parts)
    (ROOT / f"models/{name}.json").write_text(json.dumps(header, indent=2)[:-2] +
                                             ',\n  "elements": [\n    ' + body + '\n  ]\n}\n')


def item(name, parts, scale=1, shift=0):
    model("item/" + name, parts, scale, shift)
    write("items/" + name, {"model": {"type": "minecraft:model",
                                      "model": "civilization:item/" + name}})


def sprite_item(name, *, held=None):
    ref = "civilization:item/" + name
    sprite = {"parent": "minecraft:item/generated", "textures": {"layer0": ref}}
    if held:
        sprite["display"] = {"firstperson_righthand": held, "firstperson_lefthand": held}
    write("models/item/" + name, sprite)
    write("items/" + name, {"model": {"type": "minecraft:model", "model": ref}})


def variants(name, states):
    write("blockstates/" + name, {"variants": {
        state: {"model": "civilization:block/" + block, "y": rot} for state, block, rot in states}})


def cattails():
    lower, upper, heads = [], [], []
    for x, z, h in [(6, 9, 15), (10, 6, 12)]:
        lower.append(box([x-.45, 0, z-.45], [x+.45, 16, z+.45], "bamboo_block"))
        upper.append(box([x-.45, 0, z-.45], [x+.45, h-6, z+.45], "bamboo_block"))
        heads.extend([box([x-1, h-6, z-1], [x+1, h, z+1], "brown_wool"),
                      box([x-.38, h, z-.38], [x+.38, h+1, z+.38], "stripped_oak_log")])
    for i, (x, z, h, axis, angle) in enumerate([(6, 6, 14, "z", 22.5), (10, 9, 12, "z", -22.5),
                                                (8, 8, 15, "x", -22.5), (7, 9, 13, "x", 22.5),
                                                (4, 9, 16, "z", 0), (12, 7, 16, "x", 0),
                                                (8, 7, 16, "z", 0)]):
        tex = ["moss_block", "green_concrete", "bamboo_block"][i % 3]
        lower.append(box([x-.85, 0, z-.4], [x+.85, h, z+.4], tex, (axis, angle, [x, 0, z])))
        if h == 16:
            upper.append(box([x-.55, 0, z-.3], [x+.55, i, z+.3], tex,
                             ("z", 22.5 if x < 8 else -22.5, [x, 0, z])))
    # Continue both aerial stalks underwater, widening only at the bed.
    stem = [box([x-.6, 0, z-.6], [x+.6, 16, z+.6], "bamboo_block")
            for x, z in [(6, 9), (10, 6)]]
    stem += [box([7.4, 0, 6.6], [8.6, 16, 7.4], "green_concrete")]
    roots = [box([4, 0, 7], [8, 3, 11], "moss_block"),
             box([8, 0, 4], [12, 2, 8], "moss_block"),
             box([5, 0, 6], [11, 1.5, 8], "stripped_oak_log", ("y", 22.5, [8, 0, 7]))]
    model("block/cattail_root", stem + roots)
    model("block/cattail_stem", stem)
    variants("cattail_stem", [("stage="+s, "cattail_"+s, 0) for s in ("root", "stem")])
    for stage, parts in [("base", lower), ("ripe", upper + heads), ("picked", upper)]:
        model("block/cattail_" + stage, parts)
    variants("cattail", [("stage="+s, "cattail_"+s, 0) for s in ("base", "ripe", "picked")])
    item("cattail_head", heads[:2] + [box([5.6, 1, 8.6], [6.4, 9, 9.4], "bamboo_block")])
    sprite_item("cattail_fluff")


def display(scale, tilt=0, cap=False):
    # Raise small pieces into view and turn the split face towards the player.
    held = {"rotation": [12, 208, tilt], "translation": [0 if cap else -1, 3.6, 0], "scale": [.41]*3}
    return {"gui": {"rotation": [20, 155 if cap else 330, tilt], "scale": [scale]*3},
            "firstperson_righthand": held, "firstperson_lefthand": held}


def tinder_item(name, parts, scale, tilt):
    textures = {f["texture"][1:] for part in parts for f in part["faces"].values()}
    model("item/" + name, parts, materials={t: "civilization:block/tinder_" + t
                                           for t in sorted(textures)},
          transforms=display(scale, tilt))
    write("items/" + name, {"model": {"type": "minecraft:model",
                                      "model": "civilization:item/" + name}})


def deadwood():
    from tinder_textures import generate
    generate(ROOT / "textures/block")
    write("models/block/tinder_fungus", {
        "parent": "minecraft:block/block", "loader": "civilization:hoof_fungus",
        "textures": {"particle": "civilization:block/tinder_shell",
                     "cap": "civilization:block/tinder_shell",
                     "cut": "civilization:block/tinder_cut",
                     "pores": "civilization:block/tinder_pores"},
        "display": display(.96, cap=True)})
    variants("tinder_fungus", [("facing="+f, "tinder_fungus", i*90) for i, f in enumerate(FACES[:4])])
    write("items/tinder_fungus", {"model": {"type": "minecraft:model",
                                             "model": "civilization:block/tinder_fungus"}})

    # A wedge cut across the pore tubes, with a thin strip of crust on the back.
    flesh = []
    for z, left, right, base, top in [
        (4, 5, 11, 6.7, 8), (5, 3, 13, 6.2, 8.9), (6, 2, 14, 6, 9.5),
        (7, 1.5, 14.5, 5.9, 10), (8, 1.8, 14.2, 5.8, 10.4),
        (9, 2.4, 13.8, 5.9, 10.7), (10, 3.2, 12.6, 6, 10.8),
        (11, 4.5, 11, 6.2, 10.5)
    ]:
        flesh.append(box([left, base, z], [right, base+.75, z+1], "pores"))
        flesh.append(box([left, base+.75, z], [right, top, z+1], "cut", ends="felt"))
    flesh += [box([4, 10.7, 9.25], [11, 11.2, 11.1], "rind"),
              box([5, 10.5, 11.1], [10, 10.88, 12], "rind")]
    tinder_item("fungus_flesh", flesh, 1.04, -12)

    # Thin folds of beaten felt. Tufts project from alternating torn edges.
    felt = []
    for x, y, z, w, d, angle in [
        (8.5, 6, 8, 10, 6, -22.5), (7.5, 7.3, 8, 11, 7, 22.5),
        (8.2, 8.6, 8, 10, 6, 0), (7.5, 9.9, 8, 8, 5, -22.5)
    ]:
        for i, (offset, width) in enumerate([(-.4, w-2), (0, w), (.4, w-1.5)]):
            a, b = x-width/2, z+d*offset
            rot = ("y", angle, [x, y, z])
            half = .1*d if offset else .3*d
            felt.append(box([a, y-.7, b-half], [a+width, y+.7, b+half],
                            "felt", rot, ends="nap"))
            tip = a+width if i == 1 else a
            felt.append(box([tip-1.2, y-.38, b-.36], [tip+1.2, y+.5, b+.36], "nap", rot))
    tinder_item("amadou", felt, 1.09, 8)

    write("models/block/rotted_log", {
        "parent": "minecraft:block/cube_column",
        "textures": {"side": "civilization:block/rotted_log",
                     "end": "civilization:block/rotted_log_top"}})
    log = "civilization:block/rotted_log"
    write("blockstates/rotted_log", {"variants": {
        "axis=y": {"model": log},
        "axis=x": {"model": log, "x": 90, "y": 90},
        "axis=z": {"model": log, "x": 90}}})
    # Ragged split along the grain. A few dark scales still cling to the back.
    punk = [
        box([2.4, 5.6, 5.5], [12.5, 8.9, 10.3], "split"),
        box([4.3, 4.7, 6.2], [13.5, 5.6, 10.1], "rind"),
        box([1.7, 5.1, 8.7], [10.6, 7.4, 11.3], "rind"),
        box([3.8, 7.4, 9.6], [12, 9.5, 10.9], "rind"),
        box([5, 5, 4.9], [10.5, 6.4, 6.5], "rind"),
        box([3.1, 6.4, 4.6], [13.3, 8.1, 5.5], "heart"),
        box([1.4, 7.2, 4.2], [8, 7.9, 4.6], "split"),
        box([5.8, 8.1, 4.8], [14.2, 8.7, 5.5], "heart"),
    ]
    for i, (left, right, height) in enumerate([
        (2.9, 12.9, 9.6), (1.3, 11.6, 10.4), (3.4, 13.7, 10),
        (2, 14.7, 10.9), (3.9, 12, 10.3), (2.6, 11.4, 9.7)
    ]):
        z = 5.5 + .75*i
        punk.append(box([left, 8.65, z], [right, height, z+.75], "heart" if i != 2 else "split"))
    for x, y, z, angle in [(4, 10.2, 6.5, -22.5), (10.4, 10.6, 8, 22.5),
                            (12.2, 8.2, 5, 22.5), (5, 9.9, 8.7, -22.5)]:
        punk.append(box([x-2.2, y-.28, z-.29], [x+2.2, y+.28, z+.29],
                        "heart", ("z", angle, [x, y, z])))
    tinder_item("punkwood", punk, 1.04, -17)
    item("birch_bark", [box([2, 4, 4], [14, 6, 12], "birch_log"),
                        box([2, 6, 4], [5, 10, 12], "birch_log", ("z", 22.5, [3, 6, 8])),
                        box([10, 6, 4], [14, 8, 12], "stripped_birch_log")])
    model("block/fallen_branch", [box([1, 0, 6], [15, 2, 8], "spruce_log"),
                                  box([6, .2, 6], [13, 1.7, 7.5], "oak_log", ("y", -45, [6, 1, 7]))])
    variants("fallen_branch", [(f"facing={f}", "fallen_branch", i*90) for i, f in enumerate(FACES[:4])])


def pyrite():
    cubes = []
    for i, (x, z, size) in enumerate([(8, 8, 4), (4, 10, 3), (11.5, 5, 3.5)], 1):
        r = size/2
        cubes += [box([x-r, 0, z-r], [x+r, size, z+r], "raw_gold_block", ("y", 22.5*i if i<3 else -22.5, [x, 0, z])),
                  box([x-1, size-1, z-1], [x+1, size+.7, z+1], "yellow_terracotta", ("y", 45, [x, size, z]))]
        model("block/pyrite_rubble_"+str(i), cubes)
    variants("pyrite_rubble", [(f"count={i},facing={f}", f"pyrite_rubble_{i}", j*90)
                               for i in range(1, 4) for j, f in enumerate(FACES[:4])])
    # Keep the broad crystal face in view on both sides of the screen.
    sprite_item("pyrite", held={"rotation": [0, -70, 25], "translation": [-.6, 3.8, 0],
                                "scale": [.49]*3})


if __name__ == "__main__":
    cattails()
    deadwood()
    pyrite()
