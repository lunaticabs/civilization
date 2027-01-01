"""Exercise a real menu, animal and ticking block entity across process restart."""
import re
from engine import wait_for

BASKET = (0, 69, 2)
HEARTH = (0, 69, -2)
BEAR = "@e[type=civilization:brown_bear,tag=civ_test,limit=1]"
NUTS = "civilization:hazelnut"


def expect(condition, details):
    if not condition:
        raise AssertionError(details)


def query(ctl, path):
    return "\n".join(ctl("command", "data get " + path)["chat"])


def check_bear(ctl):
    health = query(ctl, f"entity {BEAR} Health")
    expect(health.endswith("57.0f"), health)
    attrs = query(ctl, f"entity {BEAR} attributes")
    expect(attrs.count("civilization:wild_health") == 1 and "amount: 56.0d" in attrs, attrs)


def basket_slots(ctl):
    screen = ctl("screen")
    if screen["screen"] != "container" or screen["carried"]:
        return None
    slots = [s for s in screen["slots"] if 300 <= s["slot"] < 560]
    expect(len(slots) == 8, slots)
    return {s["slot"]: (s["item"], s["count"]) for s in slots if s.get("item")}


def progress(ctl):
    data = query(ctl, "block 0 69 -2")
    value = re.search(r"progress: (\d+)", data)
    expect(value and data.count("civilization:wild_yam") == 1, data)
    return int(value[1])


def carcasses(ctl):
    return [e for e in ctl("entities")["entities"] if e["type"] == "civilization:carcass_rabbit"]


def butcher(ctl):
    bodies = carcasses(ctl)
    expect(len(bodies) == 1, bodies)
    x, _, z = bodies[0]["pos"]
    ctl("command", f"tp @s {x} 69 {z - 2} 0 30")
    ctl("command", "item replace entity @s weapon.mainhand with civilization:flint_knife")
    ctl("wait", 5)
    ctl("look-at-entity", bodies[0]["id"])
    wait_for("aimed at rabbit carcass",
             lambda: (ctl("looking-at").get("entity") or {}).get("id") == bodies[0]["id"])
    ctl("mouse", "right", "click")

    def contents():
        return {s["slot"]: (s["item"], s["count"]) for s in ctl("screen").get("slots", [])
                if 300 <= s["slot"] < 327 and s.get("item")}

    try:
        loot = wait_for("carcass menu opened after reload", contents, 5)
    except TimeoutError as error:
        raise AssertionError(f"carcass: {ctl('looking-at')}, {ctl('messages', 2)['actionbar']}, {ctl('screen')}") from error
    expected = {"minecraft:rabbit": 1, "civilization:bone": 1, "civilization:raw_hide": 1}
    expect(sorted(loot.values()) == sorted(expected.items()), loot)
    for slot in sorted(loot):
        ctl("click-slot", slot, "shift")
    wait_for("emptied body disappeared", lambda: not carcasses(ctl))
    wait_for("loot moved once to the player",
             lambda: expected.items() <= ctl("inventory")["counts"].items())


def prepare(ctl):
    def command(line):
        return ctl("command", line)

    command("clear @s")
    command("tp @s 0.5 69 0.5 0 28")
    command('summon civilization:brown_bear 5 69 2 {NoAI:1b,PersistenceRequired:1b,Tags:["civ_test"]}')
    command(f"damage {BEAR} 7 minecraft:generic")
    check_bear(ctl)
    command('summon minecraft:rabbit -3.5 69 2.5 {NoAI:1b,Tags:["civ_rabbit"]}')
    command("damage @e[tag=civ_rabbit,limit=1] 100 minecraft:generic")
    bodies = wait_for("death converted to a rabbit carcass", lambda: carcasses(ctl))
    expect(len(bodies) == 1, bodies)
    command("item replace entity @s weapon.mainhand with civilization:gathering_basket")
    ctl("wait", 4)
    ctl("interact", 0, 68, 2)
    command(f"item replace entity @s hotbar.1 with {NUTS} 3")
    ctl("interact", *BASKET)
    wait_for("empty basket opened", lambda: basket_slots(ctl) == {})
    ctl("click-slot", 1)
    ctl("click-slot", 307)
    wait_for("three nuts in last slot", lambda: basket_slots(ctl) == {307: (NUTS, 3)})
    ctl("close")

    command('setblock 0 69 -2 civilization:hearth[stage=roaring]'
            '{fuel:16000,heat:660,dimension:"minecraft:overworld"}')
    command("item replace entity @s weapon.mainhand with civilization:wild_yam 2")
    ctl("wait", 3)
    placed = ctl("interact", *HEARTH)
    expect(placed.get("inventory_change") == {"civilization:wild_yam": -1}, placed)
    ctl("wait", 12)
    before = progress(ctl)
    expect(0 < before < 1920, before)
    ctl("save")
    return before


def verify(ctl, before):
    # A saved cooking timer resumes without replaying the initial click.
    after = progress(ctl)
    expect(before <= after < 1920, (before, after))
    check_bear(ctl)
    # This launch omits --game-tests. A saved test room alone must not enable the tests.
    dormant = ctl("command", "test run civilization:wood")
    expect(any("No matches for selector" in line for line in dormant.get("chat", [])), dormant)
    ctl("command", "item replace entity @s weapon.mainhand with minecraft:air")
    ctl("interact", *BASKET)
    wait_for("last slot survived restart", lambda: basket_slots(ctl) == {307: (NUTS, 3)})
    ctl("click-slot", 307, "shift")
    wait_for("withdrew all nuts", lambda: basket_slots(ctl) == {})
    ctl("close")
    inv = ctl("inventory")
    nuts = sum(s["count"] for s in inv["main"] + inv["hotbar"] if s.get("item") == NUTS)
    expect(nuts == 3, inv)

    # Advance the actual server, never rewrite the saved food or progress.
    ctl("command", "tick sprint 390")
    wait_for("yam cooked on the fire", lambda: progress(ctl) >= 1920, 30)
    picked = ctl("interact", *HEARTH)
    expect(picked.get("inventory_change") == {"civilization:roasted_wild_yam": 1}, picked)
    expect("civilization:wild_yam" not in query(ctl, "block 0 69 -2"), "meal still on fire")
    butcher(ctl)
