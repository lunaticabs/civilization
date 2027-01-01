"""Exercise the survival inventory's real pack, unpack and Escape handlers."""


def exercise(ctl, wait_for):
    wood = ("civilization:firewood", 8)
    cord = ("civilization:fiber_cord", 1)
    bundle = ("civilization:firewood_bundle", 1)
    apples = ("minecraft:apple", 3)

    def stack(s):
        return (s["item"], s["count"]) if s and s.get("item") else None

    def move(source, target):
        ctl("click-slot", source)
        ctl("click-slot", target)

    def menu(step, grid, bag, cursor=None):
        # Compare every occupied slot, but let quick-move choose its own
        # destination. Include result 200 separately from the player's items.
        def matches():
            screen = ctl("screen")
            if screen.get("craft_size") != 2 or stack(screen.get("carried")) != cursor:
                return None
            slots = {s["slot"]: stack(s) for s in screen["slots"] if s.get("item")}
            if {i: s for i, s in slots.items() if i >= 100} != grid:
                return None
            inventory = {i: s for i, s in slots.items() if i < 36}
            return inventory if sorted(inventory.values()) == sorted(bag) else None

        try:
            return wait_for(step, matches, 5)
        except TimeoutError as error:
            raise AssertionError(f"{step}: {ctl('menu')}") from error

    wait_for("survival", lambda: ctl("state")["gamemode"] == "survival")
    ctl("command", "tp @s 10.5 69 0.5 0 0")
    wait_for("bundle test site", lambda: ctl("state")["player"]["block_pos"] == [10, 69, 0])
    ctl("command", "clear @s")
    supplies = (cord, wood, wood, apples)
    for i, (item, count) in enumerate(supplies):
        ctl("command", f"item replace entity @s hotbar.{i} with {item} {count}")
    wait_for("bundle supplies", lambda: tuple(map(stack, ctl("inventory")["hotbar"][:4])) == supplies)
    ctl("open-inventory")
    menu("empty inventory grid", {}, supplies)

    # A normal click must consume both entire stacks and exactly one cord.
    for i in range(3):
        move(i, 100 + i)
    menu("two-stack recipe", {100: cord, 101: wood, 102: wood, 200: bundle}, [apples])
    ctl("click-slot", 200)
    ctl("wait", 3)  # The server commits packing after the container click returns.
    menu("bundle on cursor", {}, [apples], bundle)
    ctl("click-slot", 100)
    unpack = {100: bundle, 200: wood}
    menu("bundle ready to unpack", unpack, [apples])
    move(200, 0)
    menu("one stack still bound", unpack, [wood, apples])
    move(200, 1)
    menu("last stack releases one cord", {100: cord}, [wood, wood, apples])

    # Use that very cord again. Shift-click takes the separate server-side
    # inventory destination, without leaving a second bundle on the cursor.
    move(0, 101)
    menu("repack with returned cord", {100: cord, 101: wood, 200: bundle}, [wood, apples])
    ctl("click-slot", 200, "shift")
    ctl("wait", 3)
    bag = menu("shift-click bundle", {}, [bundle, wood, apples])
    move(next(i for i, s in bag.items() if s == bundle), 100)
    ctl("click-slot", next(i for i, s in bag.items() if s == apples))
    menu("last stack outstanding with apples on cursor", unpack, [wood], apples)

    # A keyboard close parks the unrelated cursor stack, throws only the
    # eight wood in the output, and leaves vanilla to return the cord.
    before = {e["id"] for e in ctl("entities", 8, "minecraft:item")["entities"]}
    ctl("key", "escape", "tap")
    wait_for("Escape closes inventory", lambda: ctl("screen")["screen"] == "playing")

    def drops():
        return [stack(e["item"]) for e in ctl("entities", 8, "minecraft:item")["entities"]
                if e["id"] not in before]

    def settled():
        items = ctl("inventory")
        return (not items["carried"] and items["counts"] == dict([wood, cord, apples])
                and drops() == [wood])

    try:
        wait_for("cord and apples returned, exactly eight wood dropped", settled, 5)
    except TimeoutError as error:
        raise AssertionError(f"After Escape: inventory={ctl('inventory')}, drops={drops()}") from error
    print("Bundle: packed and recovered 16 wood, Esc left 8 in inventory and 8 on the ground, "
          "with 1 cord and all 3 apples returned", flush=True)
