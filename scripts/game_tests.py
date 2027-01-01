"""Run opt-in Horizon GameTests, then the interactions that need a real client."""
import argparse
import json
import re
from pathlib import Path
import subprocess
import tempfile

import bundle_game_test
import knapping_game_test
import reload_game_test
from engine import client, options, wait_for

OUTPUT = Path("target/game-tests").resolve()
INPUT_CASES = {"bundle": bundle_game_test.exercise, "knapping": knapping_game_test.exercise}
WORLD = "GameTests"
FLAGS = "--offscreen --render-distance 4 --width 1152 --height 768"


def registered():
    # Keep one catalogue in the mod. This test checks registration only.
    run = subprocess.run(
        ["cargo", "test", "--locked", "--lib", "game_tests::tests::registry",
         "--", "--exact", "--nocapture"],
        text=True, stdout=subprocess.PIPE, check=True,
    )
    # In single-threaded libtest the first line follows "test ... " on the same line.
    cases = re.findall(r"GAME_TEST (civilization:[a-z0-9_./-]+)", run.stdout)
    if not cases or len(cases) != len(set(cases)):
        raise RuntimeError(f"invalid GameTest catalogue: {run.stdout}")
    return cases


def run_instance(ctl, name, index):
    # /test anchors the instance three blocks south of the player's surface
    # column. Use a fresh region per test so an old success can never match.
    x, z = 8 + index % 4 * 16, 8 + index // 4 * 16
    ctl("command", f"tp @s {x}.5 69 {z}.5 0 0")
    ctl("wait", 4)
    reply = ctl("command", f"test run {name}")
    if "Running 1 test(s)..." not in reply.get("chat", []):
        raise AssertionError(f"test was not admitted: {reply}")
    pos = f"{x} 69 {z + 3}"
    last = ""

    def finished():
        nonlocal last
        ctl("wait", 2)
        last = "\n".join(ctl("command", f"data get block {pos} data").get("chat", []))
        # Failed instances also reach 'finished'. Do not infer success from
        # command acceptance, elapsed ticks, or a previous chat summary.
        if f'test: "{name}"' not in last or 'status: "finished"' not in last:
            return False
        if "error_message:" in last:
            raise AssertionError(last)
        return True

    try:
        wait_for(f"{name} at {pos}", finished, 15)
    except TimeoutError as error:
        raise TimeoutError(f"{error}: {last}") from error


def ready(ctl):
    ctl("wait-ready", 90)
    for line in ("gamerule minecraft:spawn_mobs false", "weather clear", "time set noon"):
        ctl("command", line)


def run(binary, game, engine_cases, client_cases, results):
    with client(binary, game, WORLD, "test-world", FLAGS + " --game-tests", OUTPUT / "client.log") as ctl:
        ready(ctl)
        for i, name in enumerate(engine_cases):
            results[name] = "started"
            try:
                run_instance(ctl, name, i)
            except (AssertionError, TimeoutError) as error:
                results[name] = str(error)
                print(f"FAIL {name}: {error}", flush=True)
            else:
                results[name] = "passed"
                print(f"PASS {name}", flush=True)
        if client_cases:
            ctl("command", "gamemode survival")
        for name in client_cases:
            results[name] = "started"
            if name == "reload":
                before = reload_game_test.prepare(ctl)
            else:
                INPUT_CASES[name](ctl, wait_for)
                results[name] = "passed"
                print(f"PASS {name}", flush=True)

    if "reload" in client_cases:
        # New OS process and server, normal mod registration, same saved world.
        with client(binary, game, WORLD, "run", FLAGS, OUTPUT / "reload.log") as ctl:
            ready(ctl)
            reload_game_test.verify(ctl, before)
            results["reload"] = "passed"
            print("PASS reload", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("case", nargs="?")
    parser.add_argument("--list", action="store_true")
    args = parser.parse_args()
    cases = registered()
    client_cases = [*INPUT_CASES, "reload"]
    if args.list:
        print("\n".join(cases + client_cases))
        return
    if args.case:
        if args.case in client_cases:
            cases, client_cases = [], [args.case]
        else:
            name = args.case if ":" in args.case else f"civilization:{args.case}"
            if name not in cases:
                parser.error(f"unknown test {args.case!r}")
            cases, client_cases = [name], []

    OUTPUT.mkdir(parents=True, exist_ok=True)
    results = dict.fromkeys(cases + client_cases, "not run")
    report = OUTPUT / "results.json"
    try:
        with tempfile.TemporaryDirectory(dir=OUTPUT) as folder:
            game = Path(folder)
            options(game)
            run(args.binary.resolve(), game, cases, client_cases, results)
    except Exception as error:
        # A failed client interaction may leave a menu or cursor occupied.
        # Abort this world instead of feeding the next test stale inputs.
        active = next((name for name, state in results.items() if state == "started"), "client")
        results[active] = f"{type(error).__name__}: {error}"
        raise
    finally:
        report.write_text(json.dumps(results, indent=2, ensure_ascii=False) + "\n")
    failures = [name for name, result in results.items() if result != "passed"]
    if failures:
        raise SystemExit(f"Failed: {', '.join(failures)}. See {report}")
    print(f"{len(results)} engine checks passed. Report: {report}")


if __name__ == "__main__":
    main()
