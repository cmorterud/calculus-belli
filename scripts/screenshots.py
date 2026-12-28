#!/usr/bin/env python3
"""Takes the launch screenshots again: the moments data/screenshots.toml lists of the trailer's
shots, and one with the game's interface (docs/launch-media.md).

    scripts/screenshots.py <out dir> [name...]

With nothing named it takes them all. Needs a release build (cargo build --release) and ffmpeg,
and a display or xvfb-run. With no graphics card each takes a minute or two.
"""
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile
import tomllib

ROOT = pathlib.Path(__file__).resolve().parent.parent
GAME = pathlib.Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")) / "release/sim-engine"
SIZE = "3840x2160"
# The one with the interface: a player's own base, 15 minutes into a match.
INTERFACE = "15-interface-dovetail"
MATCH = ("--map", "dovetail", "--factions", "directorate,breakers", "--seed", 11, "--fast-forward", 10000, "--autotest", 12, "--look-at", "1380,1480,520")


def windowed(size, *command):
    """Runs a command that opens a window, on a made-up screen where there is none."""
    if not (os.environ.get("DISPLAY") or os.environ.get("WAYLAND_DISPLAY")) and shutil.which("xvfb-run"):
        command = ("xvfb-run", "-a", "-s", f"-screen 0 {size}x24", *command)
    subprocess.run([str(part) for part in command], check=True)


def convert(picture, out, *options):
    subprocess.run(["ffmpeg", "-loglevel", "error", "-y", "-i", picture, *options, out], check=True, stdin=subprocess.DEVNULL)
    print(out, flush=True)


def take(shot, out):
    with tempfile.TemporaryDirectory() as folder:
        windowed(SIZE, GAME, "--quality", "high", "--set-pieces", folder, "--set-pieces-file", ROOT / "data/trailer.toml",
                 "--set-pieces-only", shot["piece"], "--set-pieces-still", shot["tick"], "--set-pieces-size", SIZE)
        convert(pathlib.Path(folder) / shot["piece"] / "frame_00000.bmp", out / f"{shot['name']}.jpg", "-q:v", "2", "-pix_fmt", "yuvj444p")


def take_interface(out):
    with tempfile.TemporaryDirectory() as folder:
        windowed("1440x900", GAME, *MATCH, "--capture", folder, "--capture-ui")
        convert(sorted(pathlib.Path(folder).glob("tick_*.bmp"))[-1], out / f"{INTERFACE}.png")


def main():
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    out, names = pathlib.Path(sys.argv[1]), sys.argv[2:]
    shots = {shot["name"]: shot for shot in tomllib.loads((ROOT / "data/screenshots.toml").read_text())["screenshot"]}
    if unknown := [name for name in names if name not in shots and name != INTERFACE]:
        sys.exit(f"no screenshot named {', '.join(unknown)}")
    out.mkdir(parents=True, exist_ok=True)
    for name in names or [*shots, INTERFACE]:
        take_interface(out) if name == INTERFACE else take(shots[name], out)


if __name__ == "__main__":
    main()
