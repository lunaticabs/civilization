"""Drive the survival player's knapping screen in the disposable test world."""

CORE = (-9, 69, 2)
FLINT = "minecraft:flint"
QUARTZITE = "civilization:quartzite_pebble"
BASALT = "civilization:basalt_chunk"


def exercise(ctl, wait_for):
    def command(line):
        return ctl("command", line)

    def held():
        return (ctl("state")["held"] or {}).get("item")

    def select(slot, item):
        ctl("select", slot)
        wait_for(f"holding {item}", lambda: held() == item)

    def screen(name):
        return ctl("state")["screen"] == name

    def open_with(slot, hammer):
        select(slot, hammer)
        ctl("interact", *CORE)
        wait_for(f"knapping screen with {hammer}", lambda: screen("mod"))

    def check_paused():
        # Escape closes the client first. Do not retry the click while the
        # server is still releasing the previous session.
        wait_for("back in the world", lambda: screen("playing"))

        def released():
            lines = command("data get block -9 69 2")["chat"]
            return next((line for line in lines if 'active_player: ""' in line), None)

        saved = wait_for("knapping core released", released)
        block = ctl("block", *CORE)
        if (block["block"] != "civilization:knapping_core" or
                'material: "flint"' not in saved or 'target: "blade"' not in saved or
                "progress: 0" not in saved):
            raise AssertionError(f"lost unfinished blade: {block}, {saved}")

    wait_for("survival", lambda: ctl("state")["gamemode"] == "survival")
    command("tp @s -8.5 69 0.5 0 30")
    wait_for("knapping station", lambda: ctl("state")["player"]["block_pos"] == [-9, 69, 0])
    if not screen("playing") or ctl("block", *CORE)["block"] != "minecraft:air":
        raise AssertionError("expected an empty knapping site and no open menu")

    # Commands number hotbar slots from zero, the player's number keys from one.
    for slot, item in enumerate((FLINT, QUARTZITE, BASALT), 6):
        command(f"item replace entity @s hotbar.{slot} with {item}")
    select(7, FLINT)
    ctl("interact", -9, 68, 2, "up", "--sneak")
    wait_for("placed stone", lambda: ctl("block", *CORE)["block"] == "civilization:knapping_core")
    wait_for("consumed the flint", lambda: held() is None)
    ctl("interact", *CORE)  # Empty hand cycles from flake to blade.
    check_paused()

    open_with(8, QUARTZITE)
    ctl("key", "escape", "tap")
    check_paused()

    open_with(9, BASALT)
    # The server must pause the session on tool loss, before its idle timeout.
    command("item replace entity @s weapon.mainhand with minecraft:stick")
    wait_for("pause on hammer loss", lambda: held() == "minecraft:stick" and screen("playing"), 5)
    check_paused()

    open_with(8, QUARTZITE)
    ctl("key", "escape", "tap")
    check_paused()
    if held() != QUARTZITE:
        raise AssertionError("opening and closing without striking consumed the hammer")
    command("setblock -9 69 2 air")
    for slot in (7, 8):
        command(f"item replace entity @s hotbar.{slot} with minecraft:air")
