"""Measure stutter in the browser build, and fail when a match does not play evenly.

Serves Trunk's dist and plays matches in a headless browser at 60 frames a second: Chromium, or
WebKit, which is Safari's engine (--browser webkit). Test machines
have no graphics card, and drawing on the processor takes a third of a second a frame, which
would hide everything else, so WebGL's draw calls are made to do nothing. All the rest is the
real game: the simulation in its worker, the messages between, and everything the page works
out and uploads for each frame. What this cannot see is a graphics card that is too slow for the
picture (docs/frame-budget.md is for that), or a browser that is slow to put it on the screen, as
Safari was with WebGPU (2026-12-21). So in WebKit it also checks that the game picks WebGL2.

The game writes down each frame (`log_frame` in src/app/page.rs), and three things count as stutter:

- slow: the page worked far longer on a frame than it usually does, long enough to miss one on
  many computers, as when it redid the whole map's ground ten times a second (2026-12-21);
- uneven: the match moved on by half a frame more or less than the time that passed, so that
  everything in motion hangs or jumps, as when a tick's snapshot comes late;
- missed: the browser had no new frame when the screen was ready for one.

Usage: browser_stutter.py [--browser webkit] [--dist dist] [--seconds 12] [--report-only]
"""

import argparse
import os
import statistics
import sys
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from threading import Thread

from playwright.sync_api import sync_playwright

FRAME_MS = 1000 / 60

# What each match is there for, and the seconds it plays before it is measured.
MATCHES = [
    ("two AIs building their bases", "map=highland&seed=7&watch&entrance=off&fog=off", 5),
    ("your own match, with fog", "map=highland&seed=7&entrance=off", 3),
    ("a battle of 5,000 units", "battle", 5),
]

# The most frames of each kind, as a share of all.
MOST = {"slow": 0.02, "uneven": 0.02, "missed": 0.05}

# A frame is slow from this many times the usual, and at least this many milliseconds.
SLOW_TIMES = 3
SLOW_MS = 8

NO_DRAWING = """
    window.simEngineFrames = [];
    for (const name of ["drawElementsInstanced", "drawArraysInstanced", "drawElements", "drawArrays",
                        "blitFramebuffer", "clear", "clearBufferfv", "clearBufferfi"]) {
        WebGL2RenderingContext.prototype[name] = () => {};
    }
"""

# WebKit on Ubuntu 26.04 crashes in the system's sound library (GStreamer, which Safari does not
# use) as soon as the game's sound starts, so there the sound plays into nothing. Chromium has it.
NO_SOUND = """
    window.AudioContext = function () {
        const context = new OfflineAudioContext(2, 48000, 48000);
        context.resume = context.suspend = context.close = async () => {};
        return context;
    };
"""


class QuietHandler(SimpleHTTPRequestHandler):
    def log_message(self, *args):
        pass


def measure(frames):
    """The share of frames that stutter each way, and the page's work a frame, in ms."""
    work = [worked for _, _, worked in frames]
    usual = statistics.median(work)
    steps = [(now - before, (shows - shown) * 100) for (before, shown, _), (now, shows, _) in zip(frames, frames[1:])]
    shares = {
        "slow": sum(worked > max(SLOW_MS, usual * SLOW_TIMES) for worked in work) / len(work),
        "uneven": sum(abs(moved - passed) > FRAME_MS / 2 for passed, moved in steps) / len(steps),
        "missed": sum(passed > FRAME_MS * 1.5 for passed, _ in steps) / len(steps),
    }
    ranked = sorted(work)
    return shares, {"usual": usual, "99th": ranked[int(len(ranked) * 0.99)], "worst": ranked[-1]}


def launch(playwright, name):
    """The browser, what to ask the game to draw with, and what to run on the page before it."""
    if name == "webkit":
        # Nothing asked for: the game must pick WebGL2 here by itself.
        return playwright.webkit.launch(), "", NO_DRAWING + NO_SOUND
    browser = playwright.chromium.launch(
        executable_path=os.environ.get("CHROMIUM_PATH"),
        args=["--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
    )
    return browser, "&gpu=webgl", NO_DRAWING


def play(browser, graphics, before, url, query, settle, seconds):
    """Yields the measures of one stretch of a match after another."""
    page = browser.new_page(viewport={"width": 1280, "height": 800}, device_scale_factor=1)
    errors = []
    page.on("pageerror", lambda error: errors.append(str(error)))
    page.add_init_script(before)
    try:
        page.goto(f"{url}/?{query}{graphics}", wait_until="domcontentloaded")
        # The match under way, by the moment of it that the frames show.
        page.wait_for_function("simEngineFrames.length && simEngineFrames.at(-1)[1] > 1", timeout=60_000)
        page.wait_for_function("window.simEngineStats", timeout=60_000)
        backend = page.evaluate("simEngineStats.backend")
        assert backend == "webgl2", f"drew with {backend}, not webgl2"
        page.wait_for_timeout(settle * 1000)
        while True:
            page.evaluate("simEngineFrames.length = 0")
            page.wait_for_timeout(seconds * 1000)
            frames = page.evaluate("simEngineFrames")
            assert not errors, "\n".join(errors)
            assert len(frames) > seconds * 10, f"only {len(frames)} frames in {seconds} s"
            assert frames[-1][1] - frames[0][1] > seconds * 5, "the match stood still"
            yield measure(frames)
    finally:
        page.close()


def main():
    parser = argparse.ArgumentParser(description="Measure stutter in the browser build.")
    parser.add_argument("--browser", choices=["chromium", "webkit"], default="chromium")
    parser.add_argument("--dist", type=Path, default=Path("dist"))
    parser.add_argument("--seconds", type=int, default=12, help="how long each match is measured for")
    parser.add_argument("--report-only", action="store_true", help="measure, but never fail")
    options = parser.parse_args()
    assert (options.dist / "index.html").is_file(), "Run trunk build first"
    stuttered = []
    with ThreadingHTTPServer(("127.0.0.1", 0), partial(QuietHandler, directory=options.dist.resolve())) as server:
        Thread(target=server.serve_forever, daemon=True).start()
        with sync_playwright() as playwright:
            for name, query, settle in MATCHES:
                browser, graphics, before = launch(playwright, options.browser)
                stretches = play(browser, graphics, before, f"http://127.0.0.1:{server.server_port}", query, settle, options.seconds)
                # Something else on a shared machine can disturb one stretch. The game's own
                # stutter is in the next as well.
                for attempt in range(1 if options.report_only else 3):
                    shares, work = next(stretches)
                    over = [kind for kind, share in shares.items() if share > MOST[kind]]
                    print(f"{options.browser}, {name}: " + ", ".join(f"{kind} {share:.1%}" for kind, share in shares.items())
                          + "; page's work a frame: " + ", ".join(f"{which} {ms:.1f} ms" for which, ms in work.items())
                          + (f"  <- too much: {', '.join(over)}" if over else ""), flush=True)
                    if not over:
                        break
                else:
                    if over:
                        stuttered.append(name)
                stretches.close()
                browser.close()
        server.shutdown()
    if stuttered and not options.report_only:
        sys.exit("Stutter, three stretches in a row: " + "; ".join(stuttered))


if __name__ == "__main__":
    main()
