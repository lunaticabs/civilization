"""Render isolated, repeatable game views and check the recorded pixels."""
import argparse
import json
from pathlib import Path
import tempfile

from engine import client, options
import journal_visual
import world_visual


OUTPUT = Path("target/visual").resolve()
SCENES = {"world": world_visual, "journal": journal_visual}


def capture(binary, scenes, output):
    flags = "--offscreen --width 1152 --height 768 --render-distance 4"
    with tempfile.TemporaryDirectory(dir=OUTPUT) as folder:
        game = Path(folder)
        options(game)
        with client(binary, game, "Rendering", "test-world", flags, OUTPUT / "client.log",
                    journal_debug=True) as ctl:
            ctl("wait-ready", 90)
            for name in scenes:
                print(f"Rendering {name}", flush=True)
                SCENES[name].capture(ctl, output)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("scene", nargs="?", choices=[*SCENES, ""], default="")
    args = parser.parse_args()
    scenes = [args.scene] if args.scene else list(SCENES)
    OUTPUT.mkdir(parents=True, exist_ok=True)
    results = dict.fromkeys(scenes, "not run")
    report = OUTPUT / "results.json"
    try:
        # Never let a PNG from a previous run satisfy a failed capture.
        with tempfile.TemporaryDirectory(dir=OUTPUT) as folder:
            frames = Path(folder)
            try:
                capture(args.binary.resolve(), scenes, frames)
                for name in scenes:
                    results[name] = SCENES[name].check(frames)
                    print(f"PASS {name}: {results[name]}", flush=True)
            finally:
                for frame in frames.glob("*.png"):
                    frame.replace(OUTPUT / frame.name)
    except Exception as error:
        results["error"] = str(error)
        raise
    finally:
        report.write_text(json.dumps(results, indent=2) + "\n")
    print(f"Visual checks passed. Frames and measurements: {OUTPUT}")


if __name__ == "__main__":
    main()
