#!/usr/bin/env python3
"""Cuts the launch trailer, the short cut and the clips from the shots scripts/trailer_footage.sh
filmed, with the game's own score (docs/launch-media.md).

    scripts/trailer_cut.py <footage dir> <out dir> [trailer | short | discord | <clip name>...]

With nothing named it makes them all. Needs ffmpeg with libx264, Pillow, and for the score Rust.

The score keeps 80 beats a minute: a bar is 3 seconds and half a bar 1.5, so shots last multiples
of 1.5 seconds and every cut lands on the beat.

    --stills     only a sheet of one picture a cut, to check the joins before encoding
    --sound      only the sound again, under the pictures of the films already in <out dir>
"""
import argparse
import math
import pathlib
import re
import subprocess
import tempfile
import tomllib

from PIL import Image

ROOT = pathlib.Path(__file__).resolve().parent.parent
NAME = tomllib.loads((ROOT / "data/site.toml").read_text())["name"]
SIZE = (2560, 1440)
FPS = 60
SEMIBOLD = ROOT / "assets/fonts/IBMPlexSans-SemiBold.ttf"
REGULAR = ROOT / "assets/fonts/IBMPlexSans-Regular.ttf"
# The website's colors (assets/web/site.css).
GRAPHITE, BRASS, WHITE, MUTED = "0x0b0d0c", "0xe6bd66", "0xeceee8", "0xc9cdc3"

# A shot: its piece in data/trailer.toml, the second of its footage it starts at, how long it
# stays, and its caption: a line, or a small line over a large one.
TRAILER = [
    ("planetfall", 1.0, 6.0, None),
    ("first_factory", 5.5, 3.0, None),
    ("base_grows", 0.5, 6.0, "Build an economy"),
    ("base_garrison", 1.0, 3.0, ("Three factions", "Garrison Corps")),
    ("base_directorate", 1.0, 3.0, ("Three factions", "Survey Directorate")),
    ("zoom_out", 0.0, 1.5, ("Three factions", "Breakers\u2019 Union")),
    ("zoom_out", 1.5, 4.5, "Command it all from one view"),
    ("caldera_clash", 2.9, 3.0, "Every shot simulated"),
    ("caldera_clash", 11.7, 3.0, None),
    ("caldera_clash", 19.0, 3.0, None),
    ("point_defense", 2.3, 3.0, None),
    ("sound_battle", 0.6, 3.0, None),
    ("sound_battle", 8.2, 3.0, None),
    ("sound_battle", 28.8, 3.0, None),
    ("swarm", 9.3, 3.0, None),
    ("swarm", 16.8, 3.0, None),
    ("isobath", 0.5, 3.0, ("T4 \u00b7 Survey Directorate", "Isobath")),
    ("rampart", 3.5, 3.0, ("T4 \u00b7 Garrison Corps", "Rampart")),
    ("drophammer", 5.4, 1.5, ("T4 \u00b7 Garrison Corps", "Drophammer")),
    ("drophammer", 17.0, 1.5, None),
    ("courser", 7.6, 1.5, ("T4 \u00b7 Breakers\u2019 Union", "Courser")),
    ("courser", 16.9, 1.5, None),
    ("cleaver", 7.6, 3.0, ("T4 \u00b7 Breakers\u2019 Union", "Cleaver")),
    ("dreadnoughts", 14.6, 3.0, ("T4 \u00b7 Garrison Corps", "Dreadnought")),
    ("meridian", 1.6, 3.0, ("T4 \u00b7 Survey Directorate", "Meridian")),
    ("ecliptic", 3.2, 1.5, ("T4 \u00b7 Survey Directorate", "Ecliptic")),
    ("ecliptic", 9.3, 1.5, None),
    ("isochrone", 0.9, 1.5, ("T4 \u00b7 Survey Directorate", "Isochrone")),
    ("isochrone", 3.25, 4.5, None),
    ("nuke", 3.0, 1.5, None),
    ("nuke", 7.1, 4.5, None),
    ("nuke", 18.5, 3.0, None),
]
SHORT = [
    ("planetfall", 1.8, 3.0, None),
    ("base_grows", 3.0, 3.0, None),
    ("zoom_out", 1.5, 4.5, "Command it all from one view"),
    ("caldera_clash", 19.0, 3.0, "Every shot simulated"),
    ("sound_battle", 8.2, 3.0, None),
    ("isobath", 1.0, 1.5, None),
    ("swarm", 18.3, 1.5, None),
    ("nuke", 7.1, 3.0, None),
]
# Opens on a fight, for people who scroll past: small enough for Discord to take from anyone.
DISCORD = [
    ("war", 0.0, 3.0, "Every shot simulated"),
    ("war", 3.0, 4.5, "Command it all from one view"),
    ("sound_battle", 8.2, 3.0, None),
    ("sound_battle", 28.8, 3.0, None),
    ("broadside", 0.4, 1.5, None),
    ("dodge", 0.3, 4.5, "Shells take time to land. Dodge them."),
    ("isobath", 1.0, 1.5, None),
    ("swarm", 18.3, 1.5, None),
    ("nuke", 7.1, 3.0, None),
]
# How fierce the fight is over each film, for the score: seconds and 0 to 1.
CUTS = {
    "trailer": (TRAILER, "0:0.05,15:0.25,26:0.4,30:0.8,48:1,84:1,85.5:0.7,87:1,93.5:0.3,99.5:0.1"),
    "short": (SHORT, "0:0.3,9:0.7,18:1,22.5:0.6,27:0.1"),
    "discord": (DISCORD, "0:0.9,4:0.7,7.5:1,19:0.9,22:1,25:0.7,29:0.1"),
}
# The largest file a film may be, in bytes, and its size in pixels, where that matters.
LIMITS = {"discord": (9_500_000, (1280, 720), 30)}
# Each shows one thing, with the sounds of the fight alone, small enough to post anywhere.
CLIPS = {
    "planetfall": [("planetfall", 0.0, 6.95, None)],
    "base-in-nine-seconds": [("base_grows", 0.0, 8.9, None)],
    "zoom-out": [("zoom_out", 0.0, 7.4, None)],
    "tank-battle": [("caldera_clash", 15.3, 7.6, None)],
    "sea-battle": [("sound_battle", 8.1, 3.4, None), ("sound_battle", 27.8, 4.0, None)],
    "bomber-swarm": [("swarm", 9.0, 4.0, None), ("swarm", 15.8, 4.0, None)],
    "isobath-walks-ashore": [("isobath", 0.2, 9.0, None)],
    "nuclear-strike": [("nuke", 1.8, 3.2, None), ("nuke", 7.02, 6.0, None)],
}
# These two have next to no sound of their own.
CLIP_SCORES = {"base-in-nine-seconds": "0:0.3,9:0.8", "zoom-out": "0:0.5,7:0.8"}
CARD_SECONDS = 6.0
CARDS = {"discord": 4.5}


def run(*command):
    subprocess.run([str(part) for part in command], check=True)


def text(value, folder, font, size, color, x, y, extra=""):
    """A drawtext filter; the words go in a file, so that nothing in them needs escaping."""
    file = folder / f"text{len(list(folder.glob('text*')))}.txt"
    file.write_text(value)
    return f"drawtext=fontfile={font}:textfile={file}:fontsize={size}:fontcolor={color}:x={x}:y={y}{extra}"


def caption(words, length, folder):
    """The caption at the bottom left, fading in and out inside its shot."""
    if words is None:
        return ""
    fade = f":alpha='min(1,min(t/0.25,({length}-t)/0.25))':shadowcolor=black@0.55:shadowx=3:shadowy=3"
    if isinstance(words, str):
        return "," + text(words, folder, SEMIBOLD, 84, WHITE, 130, "h-230", fade)
    small, large = words
    return "," + text(small, folder, SEMIBOLD, 42, BRASS, 134, "h-292", fade) + "," + text(large, folder, SEMIBOLD, 96, WHITE, 130, "h-236", fade)


def shade(folder):
    """A soft dark patch for the bottom left corner, so that a caption reads on snow and on white
    hulls."""
    small = Image.new("L", (170, 60))
    small.putdata([round(170 * max(0.0, 1 - math.hypot(x / 170, (60 - y) / 60)) ** 0.8) for y in range(60) for x in range(170)])
    picture = Image.new("RGBA", (1700, 600), (0, 0, 0, 0))
    picture.putalpha(small.resize(picture.size, Image.Resampling.BICUBIC))
    picture.save(folder / "shade.png")
    return folder / "shade.png"


def card(folder):
    """The last picture: the game's name, its motto and where to play it."""
    show = lambda at: f":alpha='clip((t-{at})/0.6,0,1)'"
    return ",".join([
        text(NAME, folder, SEMIBOLD, 230, WHITE, "(w-tw)/2", 470, show(0.2)),
        text("Every shot simulated.", folder, REGULAR, 76, MUTED, "(w-tw)/2", 760, show(0.9)),
        text("Play free in your browser", folder, SEMIBOLD, 54, MUTED, "(w-tw)/2", 960, show(1.5)),
        text("calculusbelli.com", folder, SEMIBOLD, 92, BRASS, "(w-tw)/2", 1030, show(1.5)),
    ])


def stills(shots, footage, folder, out):
    """The first, middle and last picture of each shot, in rows."""
    pictures = []
    for piece, start, length, words in shots:
        for at in (0.0, length / 2, length - 1 / FPS):
            picture = folder / f"still{len(pictures):03}.jpg"
            shown = "" if words is None else "," + text(words if isinstance(words, str) else " / ".join(words), folder, SEMIBOLD, 60, WHITE, 40, 40)
            run("ffmpeg", "-loglevel", "error", "-y", "-ss", start + at, "-i", footage / f"{piece}.mp4", "-frames:v", 1, "-vf", "null" + shown + ",scale=480:-2", picture)
            pictures.append(picture)
    run("ffmpeg", "-loglevel", "error", "-y", "-framerate", 1, "-i", folder / "still%03d.jpg", "-vf", f"tile=6x{-(-len(pictures) // 6)}", "-frames:v", 1, "-q:v", 4, out)


def cut(name, shots, curve, footage, folder, out, sound_only=False):
    """Joins the shots with their sounds; with a curve, over the score. A whole film, not a clip,
    ends on the last card, and is louder and larger. With sound_only, the picture is the one
    already in the film's file."""
    whole = name in CUTS
    card_seconds = CARDS.get(name, CARD_SECONDS)
    inputs, graph, films, sounds = [], [], "", ""
    for index, (piece, start, length, words) in enumerate(shots):
        inputs += ["-ss", start, "-t", length, "-i", footage / f"{piece}.mp4", "-ss", start, "-t", length, "-i", footage / f"{piece}.wav"]
        # Not where the first picture is also the one shown before it plays.
        fade = ",fade=in:d=0.6" if index == 0 and whole and name not in LIMITS else ""
        graph.append(f"[{index * 2}:v]setpts=PTS-STARTPTS,fps={FPS},trim=duration={length},setsar=1[film{index}]")
        if words is not None:
            graph.append(f"movie={shade(folder)}:loop=0,setpts=N/({FPS}*TB),trim=duration={length},fade=in:d=0.25:alpha=1,fade=out:st={length - 0.25}:d=0.25:alpha=1[shade{index}]")
            graph.append(f"[film{index}][shade{index}]overlay=0:H-h:eof_action=pass[under{index}]")
        graph.append(f"[{'film' if words is None else 'under'}{index}]null{caption(words, length, folder)}{fade}[v{index}]")
        # A hair of fade at each end, or a cut in the middle of a sound clicks.
        graph.append(f"[{index * 2 + 1}:a]asetpts=PTS-STARTPTS,aresample=48000,apad,atrim=duration={length},afade=in:d=0.03,afade=out:st={length - 0.06}:d=0.06[a{index}]")
        films += f"[v{index}]"
        sounds += f"[a{index}]"
    count, seconds, following = len(shots), sum(shot[2] for shot in shots), len(shots) * 2
    total = seconds
    if whole:
        total += card_seconds
        inputs += ["-f", "lavfi", "-t", card_seconds, "-i", f"color={GRAPHITE}:s={SIZE[0]}x{SIZE[1]}:r={FPS}"]
        graph.append(f"[{following}:v]setsar=1,{card(folder)}[v{count}]")
        films += f"[v{count}]"
        following += 1
    size = "" if whole else "scale=1920:-2:flags=lanczos,"
    if name in LIMITS:
        most, (width, height), rate = LIMITS[name]
        size = f"fps={rate},scale={width}:{height}:flags=lanczos,"
    graph.append(f"{films}concat=n={count + whole}:v=1:a=0,{size}format=yuv420p[film]")
    graph.append(f"{sounds}concat=n={count}:v=0:a=1,apad,atrim=duration={total},afade=out:st={seconds - 0.2}:d={1.5 if whole else 0.2}[fight]")
    mix = "[fight]"
    if curve:
        score = folder / "score.wav"
        run("cargo", "run", "--quiet", "--release", "--manifest-path", ROOT / "Cargo.toml", "--example", "film_score", "--", score, total, curve)
        inputs += ["-i", score]
        end = 2.5 if whole else 0.8
        graph.append(f"[{following}:a]afade=out:st={total - end}:d={end}[score]")
        mix = "[fight][score]amix=inputs=2:normalize=0,"
    graph.append(f"{mix}loudnorm=I={-14 if whole else -16}:TP=-1:LRA=11,aresample=48000[sound]")
    film = out / f"{name}.mp4"
    colors = ["-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709"]
    audio = ["-c:a", "aac", "-b:a", "320k", "-movflags", "+faststart"]
    if sound_only:
        # The mix alone: the steps that read or make a picture are left out, so none is decoded.
        steps = [step for step in graph if step.endswith(("[fight]", "[score]", "[sound]")) or re.search(r"\[a\d+\]$", step)]
        picture, mixed = inputs.count("-i"), out / f"{name}.sound.mp4"
        run("ffmpeg", "-loglevel", "error", "-y", *inputs, "-i", film, "-filter_complex", ";".join(steps), "-map", f"{picture}:v", "-map", "[sound]",
            "-c:v", "copy", *colors, *audio, mixed)
        mixed.replace(film)
    elif name in LIMITS:
        # Two passes, to spend the bytes there are where the picture moves most.
        bits = int(most * 8 / total) - 140_000
        join = ["ffmpeg", "-loglevel", "error", "-y", *inputs, "-filter_complex", ";".join(graph)]
        encode = ["-map", "[film]", "-c:v", "libx264", "-preset", "veryslow", "-b:v", bits, "-profile:v", "high", "-g", rate * 2, "-passlogfile", folder / "passes"]
        run(*join, *encode, "-pass", 1, "-map", "[sound]", "-f", "null", "-")
        run(*join, *encode, "-pass", 2, "-map", "[sound]", *colors, "-c:a", "aac", "-b:a", "128k", "-movflags", "+faststart", film)
        if film.stat().st_size > most:
            raise SystemExit(f"{film} is {film.stat().st_size} bytes, over its {most}")
    else:
        run("ffmpeg", "-loglevel", "error", "-y", *inputs, "-filter_complex", ";".join(graph), "-map", "[film]", "-map", "[sound]",
            "-c:v", "libx264", "-preset", "medium", "-crf", 18 if whole else 24, "-profile:v", "high", "-bf", 2, "-g", FPS // 2,
            *colors, *audio, film)
    print(film)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("footage", type=pathlib.Path)
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("films", nargs="*", metavar="film")
    parser.add_argument("--stills", action="store_true")
    parser.add_argument("--sound", action="store_true")
    options = parser.parse_args()
    options.out.mkdir(parents=True, exist_ok=True)
    films = {name: (shots, curve) for name, (shots, curve) in CUTS.items()} | {name: (shots, CLIP_SCORES.get(name)) for name, shots in CLIPS.items()}
    for name in options.films or films:
        shots, curve = films[name]
        with tempfile.TemporaryDirectory() as folder:
            if options.stills:
                stills(shots, options.footage, pathlib.Path(folder), options.out / f"{name}-cuts.jpg")
            else:
                cut(name, shots, curve, options.footage, pathlib.Path(folder), options.out, options.sound)


if __name__ == "__main__":
    main()
