"""Seed a new 26.4 test save with the game's own superflat generator."""
import gzip
import json
from itertools import product
from pathlib import Path
import struct
import sys


def string(value):
    raw = value.encode("utf-8")
    return struct.pack(">H", len(raw)) + raw


def nbt(value):
    """The subset of NBT used by the flat preset and new-world metadata."""
    if isinstance(value, bool):
        return 1, bytes([value])
    if isinstance(value, int):
        return 3, struct.pack(">i", value)
    if isinstance(value, str):
        return 8, string(value)
    if isinstance(value, list):
        entries = [nbt(item) for item in value]
        kind = entries[0][0] if entries else 0
        if any(tag != kind for tag, _ in entries):
            raise ValueError("Mixed NBT list")
        return 9, struct.pack(">Bi", kind, len(entries)) + b"".join(v for _, v in entries)
    if isinstance(value, dict):
        payload = bytearray()
        for key, v in value.items():
            tag, data = nbt(v)
            payload += bytes([tag]) + string(key) + data
        return 10, payload + b"\x00"
    raise TypeError(value)


def document(fields):
    return gzip.compress(b"\x0a\x00\x00" + nbt(fields)[1], mtime=0)


def create(resources, game, world, *, game_tests=False):
    if not world or world in (".", "..") or Path(world).name != world:
        raise ValueError("Expected a single new world folder name")
    save = game / "saves" / world
    version = json.loads((resources / "horizon-resources.json").read_text())
    preset = resources / "data/minecraft/worldgen/world_preset/flat.json"
    dimensions = json.loads(preset.read_text())["dimensions"]
    generator = dimensions["minecraft:overworld"]["generator"]
    if generator["type"] != "minecraft:flat":
        raise ValueError("The installed flat preset has no flat overworld")
    settings = generator["settings"]
    settings["structure_overrides"] = []
    # Keep the wildlife test coordinates. The overworld floor starts at -64.
    settings["layers"].insert(1, {"block": "minecraft:stone", "height": 129})
    data_version = version["data_version"]
    gen = document({"DataVersion": data_version, "data": {
        "dimensions": dimensions, "generate_structures": False, "bonus_chest": False, "seed": 237,
    }})
    level = document({"Data": {
        "DataVersion": data_version, "version": 19133, "LevelName": world,
        "GameType": 1, "allowCommands": True, "initialized": False,
        "Version": {"Name": version["minecraft"], "Id": data_version, "Series": "main", "Snapshot": False},
    }})
    # Never replace the generator of a world with existing chunks.
    save.mkdir(parents=True, exist_ok=False)
    (save / "data/minecraft").mkdir(parents=True)
    (save / "data/minecraft/world_gen_settings.dat").write_bytes(gen)
    (save / "level.dat").write_bytes(level)
    if game_tests:
        # The built-in minecraft:empty is a single cell, enclosed in barriers.
        # Supply an air room in this save only, before /test resolves templates.
        arena = save / "generated/civilization/structures/gametest/arena.nbt"
        arena.parent.mkdir(parents=True)
        arena.write_bytes(document({
            "DataVersion": data_version,
            "size": [7, 7, 7],
            "palette": [{"id": "minecraft:air"}],
            "blocks": [{"pos": list(p), "state": 0} for p in product(range(7), repeat=3)],
            "entities": [],
        }))


if __name__ == "__main__":
    create(Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3], game_tests="--game-tests" in sys.argv[4:])
