#!/usr/bin/env python3
"""Draws the still art round the trailer: the website's link preview, and the YouTube channel's
banner, picture and trailer thumbnail (docs/launch-media.md).

    scripts/launch_art.py <screenshots dir> <commander.png> <out dir>
    scripts/launch_art.py <screenshots dir> --link-preview <picture.png>    # that one alone

The screenshots are 16:9 pictures from the shots, named title.jpg, sea-battle.jpg and
nuclear-strike.jpg. The commander is its portrait, drawn large:

    cargo run --release --example portrait_sheet -- --tile 900 --only command_rig --out commander.png

Needs Pillow.
"""
import pathlib
import sys
import tomllib

from PIL import Image, ImageDraw, ImageFilter, ImageFont

ROOT = pathlib.Path(__file__).resolve().parent.parent
NAME = tomllib.loads((ROOT / "data/site.toml").read_text())["name"]
# The website's colors (assets/web/site.css).
GRAPHITE, PANEL, BRASS, WHITE, TEXT = (11, 13, 12), (29, 34, 30), (230, 189, 102), (236, 238, 232), (201, 205, 195)


def font(size, weight="SemiBold"):
    return ImageFont.truetype(str(ROOT / f"assets/fonts/IBMPlexSans-{weight}.ttf"), size)


def cover(picture, width, height, x=0.5, y=0.5):
    """The largest part of the picture in that shape, centered at x and y (0 to 1), at that size."""
    scale = max(width / picture.width, height / picture.height)
    w, h = width / scale, height / scale
    left, top = (picture.width - w) * x, (picture.height - h) * y
    return picture.resize((width, height), Image.LANCZOS, (left, top, left + w, top + h)).convert("RGB")


def shade(picture, strengths, across=True):
    """Darkens towards graphite, by strengths from 0 to 1 spread evenly across (or down) it."""
    ramp = Image.new("L", (len(strengths), 1) if across else (1, len(strengths)))
    ramp.putdata([round(255 * strength) for strength in strengths])
    return Image.composite(Image.new("RGB", picture.size, GRAPHITE), picture, ramp.resize(picture.size, Image.BICUBIC))


def write(picture, at, words, size, color, anchor="ls", weight="SemiBold"):
    """Words with a soft shadow under them, so that they stand out from any picture."""
    shadow = Image.new("L", picture.size, 0)
    ImageDraw.Draw(shadow).text(at, words, 190, font(size, weight), anchor)
    picture.paste(GRAPHITE, (0, 0), shadow.filter(ImageFilter.GaussianBlur(size / 8)))
    ImageDraw.Draw(picture).text(at, words, color, font(size, weight), anchor)


def link_preview(shots):
    picture = shade(cover(Image.open(shots / "title.jpg"), 1200, 630), [0.86, 0.8, 0.45, 0, 0])
    write(picture, (60, 262), NAME, 96, WHITE)
    write(picture, (64, 326), "Every shot simulated.", 42, TEXT, weight="Regular")
    write(picture, (64, 498), "Free strategy game", 34, WHITE)
    write(picture, (64, 548), "Play in your browser", 34, BRASS)
    return picture


def banner(shots):
    # Phones and desktops show only the middle 1546x423 of it, and televisions all of it.
    picture = shade(cover(Image.open(shots / "sea-battle.jpg"), 2560, 1440), [0.25, 0.62, 0.7, 0.62, 0.25])
    write(picture, (1280, 722), NAME, 170, WHITE, "ms")
    write(picture, (1280, 800), "Every shot simulated.", 58, TEXT, "ms", "Regular")
    write(picture, (1280, 882), "Free in your browser \u00b7 calculusbelli.com", 46, BRASS, "ms")
    return picture


def channel_picture(commander):
    # Shown round, and as small as 24 pixels.
    side = 800
    picture = Image.new("RGB", (side, side), PANEL)
    ImageDraw.Draw(picture).ellipse((14, 14, side - 14, side - 14), GRAPHITE, BRASS, 26)
    unit = Image.open(commander).convert("RGBA").crop((0, 0, 900, 900))
    unit = unit.crop(unit.getchannel("A").point(lambda a: 255 * (a > 128)).getbbox())
    unit.thumbnail((540, 540), Image.LANCZOS)
    picture.paste(unit, ((side - unit.width) // 2 + 10, (side - unit.height) // 2), unit)
    return picture


def thumbnail(shots):
    picture = shade(cover(Image.open(shots / "nuclear-strike.jpg"), 1280, 720), [0, 0, 0.15, 0.75], across=False)
    write(picture, (50, 596), NAME, 132, WHITE)
    write(picture, (56, 672), "Launch trailer", 56, BRASS)
    return picture


def main():
    if sys.argv[2] == "--link-preview":
        link_preview(pathlib.Path(sys.argv[1])).save(sys.argv[3], optimize=True)
        return
    shots, commander, out = map(pathlib.Path, sys.argv[1:])
    out.mkdir(parents=True, exist_ok=True)
    link_preview(shots).save(out / "link-preview.png")
    banner(shots).save(out / "youtube-banner.jpg", quality=93)
    channel_picture(commander).save(out / "youtube-picture.png")
    thumbnail(shots).save(out / "youtube-thumbnail.jpg", quality=93)


if __name__ == "__main__":
    main()
