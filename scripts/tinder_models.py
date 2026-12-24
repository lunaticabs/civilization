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


def model(name, parts, scale=1, shift=0):
    textures = {face["texture"][1:] for p in parts for face in p["faces"].values()}
    header = {"parent": "minecraft:block/block",
              "textures": {t: "minecraft:block/" + t for t in sorted(textures)},
              "display": {"gui": {"rotation": [25, 330, 0], "scale": [scale]*3,
                                  "translation": [0, shift, 0]}}}
    header["textures"]["particle"] = "minecraft:block/" + parts[0]["faces"]["north"]["texture"][1:]
    body = ",\n    ".join(json.dumps(p, separators=(",", ":")) for p in parts)
    (ROOT / f"models/{name}.json").write_text(json.dumps(header, indent=2)[:-2] +
                                             ',\n  "elements": [\n    ' + body + '\n  ]\n}\n')


def item(name, parts, scale=1, shift=0):
    model("item/" + name, parts, scale, shift)
    write("items/" + name, {"model": {"type": "minecraft:model",
                                      "model": "civilization:item/" + name}})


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
    write("models/item/cattail_fluff", {
        "parent": "minecraft:item/generated",
        "textures": {"layer0": "civilization:item/cattail_fluff"}})
    write("items/cattail_fluff", {"model": {"type": "minecraft:model",
                                         "model": "civilization:item/cattail_fluff"}})


def deadwood():
    # The same curved mesh is baked for the inventory and the four trunk facings.
    write("models/block/tinder_fungus", {
        "parent": "minecraft:block/block", "loader": "civilization:hoof_fungus",
        "textures": {"particle": "minecraft:block/mushroom_stem",
                     "cap": "minecraft:block/mushroom_stem",
                     "ring": "minecraft:block/stripped_pale_oak_log",
                     "lip": "minecraft:block/stripped_pale_oak_log",
                     "pores": "minecraft:block/mushroom_stem"},
        "display": {"gui": {"rotation": [25, 330, 0], "scale": [.91]*3,
                            "translation": [0, 1, 0]}}})
    variants("tinder_fungus", [("facing="+f, "tinder_fungus", i*90) for i, f in enumerate(FACES[:4])])
    write("items/tinder_fungus", {"model": {"type": "minecraft:model",
                                             "model": "civilization:block/tinder_fungus"}})
    item("fungus_flesh", [box([2, 5, 4], [14, 8, 12], "stripped_oak_log"),
                          box([3, 8, 5], [13, 10, 11], "brown_mushroom_block")])
    item("amadou", [box([2, 5, 5], [13, 9, 12], "brown_wool"),
                    box([4, 7, 4], [14, 11, 10], "brown_mushroom_block", ("z", 22.5, [8]*3)),
                    box([1, 8, 6], [8, 10, 9], "stripped_spruce_log", ("z", -22.5, [8]*3))])
    rotten = [box([0, 0, 0], [16, 16, 16], "stripped_dark_oak_log", ends="dark_oak_log_top")]
    for x, z, w, d in [(0, 0, 4, 16), (12, 0, 4, 16), (4, 0, 8, 3), (4, 13, 8, 3)]:
        rotten.append(box([x, -.04, z], [x+w, 16.04, z+d], "spruce_log"))
    for x, z in [(5, 5), (9, 7), (6, 10)]:
        rotten.append(box([x, -.08, z], [x+2, 16.08, z+2], "brown_terracotta"))
    model("block/rotted_log", rotten)
    write("blockstates/rotted_log", {"variants": {"axis="+a: {"model": "civilization:block/rotted_log",
          "x": 90, "y": rot} for a, rot in [("x", 90), ("z", 0)]}})
    item("punkwood", [box([2, 4, 5], [14, 9, 11], "stripped_spruce_log"),
                      box([4, 8, 6], [12, 11, 10], "brown_mushroom_block", ("z", -22.5, [8]*3)),
                      box([1, 6, 6], [6, 10, 9], "spruce_log")])
    item("birch_bark", [box([2, 4, 4], [14, 6, 12], "birch_log"),
                        box([2, 6, 4], [5, 10, 12], "birch_log", ("z", 22.5, [3, 6, 8])),
                        box([10, 6, 4], [14, 8, 12], "stripped_birch_log")])
    model("block/fallen_branch", [box([1, 0, 6], [15, 2, 8], "spruce_log"),
                                  box([6, .2, 6], [13, 1.7, 7.5], "oak_log", ("y", -45, [6, 1, 7]))])
    variants("fallen_branch", [("", "fallen_branch", 0)])


def pyrite():
    cubes = []
    for i, (x, z, size) in enumerate([(8, 8, 4), (4, 10, 3), (11.5, 5, 3.5)], 1):
        r = size/2
        cubes += [box([x-r, 0, z-r], [x+r, size, z+r], "raw_gold_block", ("y", 22.5*i if i<3 else -22.5, [x, 0, z])),
                  box([x-1, size-1, z-1], [x+1, size+.7, z+1], "yellow_terracotta", ("y", 45, [x, size, z]))]
        model("block/pyrite_rubble_"+str(i), cubes)
    variants("pyrite_rubble", [(f"count={i},facing={f}", f"pyrite_rubble_{i}", j*90)
                               for i in range(1, 4) for j, f in enumerate(FACES[:4])])
    # Rubble is scattered on the ground, but the player grips one nodule.
    item("pyrite", [
        box([4, 5, 5], [12, 10, 11], "raw_gold_block", ("y", 22.5, [8]*3)),
        box([5, 8, 6], [10, 12, 10], "raw_gold_block", ("z", -22.5, [8]*3)),
        box([8, 6, 4], [11, 9, 7], "yellow_terracotta", ("y", 22.5, [8]*3))
    ], 1.45)


if __name__ == "__main__":
    cattails()
    deadwood()
    pyrite()
