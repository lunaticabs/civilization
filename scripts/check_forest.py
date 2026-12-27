"""Sample the seed 237 forest through horizon-ctl and compare two runs. See docs/trees.md."""
from collections import Counter
import json
from pathlib import Path
import subprocess
import sys

YOUNG = "civilization:young_tree"
SMALL = "civilization:small_tree"
BRANCH = "civilization:fallen_branch"


def capture(ctl, socket, path):
    def call(*args):
        return json.loads(subprocess.check_output(
            [ctl, "--socket", socket, "--timeout", "90", *map(str, args)]))

    call("wait-ready", 75)
    call("command", "gamerule random_tick_speed 0")
    call("wait", 40)
    sample = []
    # Each request covers 32,768 positions (the control socket limit).
    for x in range(0, 112, 16):
        for z in range(-32, 96, 32):
            rows = call("blocks", x, 62, z, x+15, 125, z+31)["blocks"]
            sample.extend(row for row in rows if any(key in row[3] for key in
                          ("_log", "_leaves", "bee_nest", YOUNG, SMALL, BRANCH)))
    Path(path).write_text(json.dumps(sample) + "\n")


def unsupported(logs, leaves):
    # Recompute support from geometry rather than trusting stale distance properties.
    frontier, remaining = logs, set(leaves)
    for _ in range(6):
        frontier = remaining.intersection(
            (x+dx, y+dy, z+dz) for x, y, z in frontier
            for dx, dy, dz in ((1, 0, 0), (-1, 0, 0), (0, 1, 0),
                               (0, -1, 0), (0, 0, 1), (0, 0, -1)))
        remaining -= frontier
    # Ignore the six-block border, where a supporting log might be outside the sample.
    return {(x, y, z) for x, y, z in remaining
            if 6 <= x <= 105 and 68 <= y <= 119 and -26 <= z <= 89}


def compare(before, after):
    def read(path):
        states = {(x, y, z): state for x, y, z, state in json.loads(Path(path).read_text())}
        logs = {p: s for p, s in states.items()
                if s.startswith("minecraft:") and s.split("[")[0].endswith("_log")}
        leaves = {p for p, s in states.items() if "_leaves" in s}
        nests = {p: s for p, s in states.items() if "bee_nest" in s}
        return states, logs, unsupported(set(logs), leaves), nests

    old, trunks, floating, nests = read(before)
    new, remaining, now_floating, new_nests = read(after)
    assert trunks and not any(s.startswith((YOUNG, SMALL, BRANCH)) for s in old.values())
    assert nests == new_nests, "bee nests changed"
    assert not now_floating - floating, "new unsupported leaves"
    replaced, parts = set(), set()
    counts = Counter()
    for (x, y, z), state in new.items():
        name = state.split("[")[0]
        if name == BRANCH:
            counts[name] += 1
        if name not in (YOUNG, SMALL) or "part=base" not in state:
            continue
        counts[name] += 1
        assert (x, y, z) in trunks and (x, y-1, z) not in trunks, (x, y, z)
        species = trunks[x, y, z].split(":")[1].split("_log")[0]
        assert "form=" + species in state, (x, y, z, state)
        segments = ("base", "crown") if name == YOUNG else ("base", "stem", "crown")
        for i, part in enumerate(segments):
            assert new[x, y+i, z] == state.replace("part=base", "part=" + part)
            parts.add((x, y+i, z))
        while (x, y, z) in trunks:
            replaced.add((x, y, z))
            y += 1
    assert all(counts[k] for k in (YOUNG, SMALL, BRANCH)), counts
    assert parts == {p for p, s in new.items() if s.startswith((SMALL, YOUNG))}, "orphan parts"
    expected = {p: s for p, s in trunks.items() if p not in replaced}
    differences = sorted(remaining.items() ^ expected.items())
    assert not differences, f"unrelated log changes at {differences[:6]}"
    print(dict(counts), "original logs", len(trunks), "replaced logs", len(replaced),
          "remaining logs", len(remaining), "new unsupported leaves", len(now_floating - floating))


if __name__ == "__main__":
    if len(sys.argv) == 5 and sys.argv[1] == "capture":
        capture(*sys.argv[2:])
    elif len(sys.argv) == 4 and sys.argv[1] == "compare":
        compare(*sys.argv[2:])
    else:
        sys.exit("check_forest.py capture HORIZON_CTL SOCKET FILE | compare BEFORE AFTER")
