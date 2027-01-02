"""Play whole matches in real browsers, from the first click to the winner, and fail when one breaks.

Two kinds, against a copy of the site served on this machine by `wrangler dev`, never the live one:

- quick: two browsers, Chromium and Firefox, find each other with Quick Match, pick a faction each,
  accept, and play until a commander falls. The two games must agree on every checksum the relay
  compares, on the factions and on who won.
- solo: a match against the AI at the fastest speed, in the browser named: chromium, firefox, or
  webkit, which is Safari's engine.

Each player does what a person would, with the mouse and keyboard: picks the commander, has it build a
generator, and one sends it to attack the enemy's start, which is what brings the match to an end.
What the script knows of the match it reads from `window.simEngineStats` (src/app/page.rs), the page's
words for screen readers, and the messages between the game and the relay.

Test machines have no graphics card, and drawing on the processor leaves a frame or two a second,
too few for clicks to land. So WebGL's draw calls do nothing here but for the pictures taken as each
match ends or fails; scripts/browser_smoke.py is what checks that the game draws.

Needs the finished site in dist, and server/'s packages:

    trunk build --release --public-url / && cargo run --release --example site -- dist
    (cd server && npm ci)
    python3 scripts/browser_matches.py [quick] [solo:chromium] [solo:firefox] [solo:webkit]

Firefox needs a screen: run it under `xvfb-run -a` where there is none.
"""

import argparse
import json
import os
import re
import signal
import subprocess
import sys
import tempfile
import time
import tomllib
import urllib.request
from pathlib import Path

from playwright.sync_api import Error, sync_playwright

ROOT = Path(__file__).resolve().parent.parent
PORT = int(os.environ.get("MATCHES_PORT", 8791))

# The smallest of Quick Match's maps, so that the armies soon meet.
MAP = "whetstone"
UNITS_PER_KM = 1024

# A match that has not ended after this many minutes never will. Quick Match runs at ten ticks a
# second and takes about eight; the AI's own push ends any solo match in time.
MOST_MINUTES = 20
# A match that stands still for this many seconds is stuck.
MOST_STILL = 60

BEFORE = """
    window.simDraws = false;
    for (const name of ["drawElementsInstanced", "drawArraysInstanced", "drawElements", "drawArrays",
                        "blitFramebuffer", "clear", "clearBufferfv", "clearBufferfi"]) {
        const draw = WebGL2RenderingContext.prototype[name];
        WebGL2RenderingContext.prototype[name] = function (...given) { if (window.simDraws) draw.apply(this, given); };
    }
    // Screen reader words on, which say what is selected.
    if (!localStorage.getItem("sim-engine-settings")) localStorage.setItem("sim-engine-settings", "announcements = true\\n");
"""

# As in scripts/browser_stutter.py: WebKit on Linux crashes in the system's sound library.
NO_SOUND = """
    window.AudioContext = function () {
        const context = new OfflineAudioContext(2, 48000, 48000);
        context.resume = context.suspend = context.close = async () => {};
        return context;
    };
"""


def start_and_goal():
    """Blue's start on the map and Red's, as shares of the map's side from its left and top."""
    laid_out = tomllib.loads((ROOT / "data" / "maps" / f"{MAP}.toml").read_text())
    side = laid_out["size_km"] * UNITS_PER_KM
    x, y = (at / side for at in laid_out["start"])
    # The minimap has north, the far edge, at its top. Red's start is Blue's turned about the middle.
    return {"blue": (x, 1 - y), "red": (1 - x, y)}


def launch(playwright, name):
    """Sent through a proxy that is not there for everything off this machine, such as the visit
    counter. (Playwright's own way to refuse requests stops workers from starting in WebKit.)"""
    nowhere = {"server": "http://127.0.0.1:9", "bypass": "127.0.0.1"}
    if name == "firefox":
        return playwright.firefox.launch(headless=False, proxy=nowhere, firefox_user_prefs={"webgl.force-enabled": True, "webgl.disable-fail-if-major-performance-caveat": True, "media.autoplay.default": 0})
    if name == "webkit":
        return playwright.webkit.launch(proxy=nowhere)
    return playwright.chromium.launch(proxy=nowhere, executable_path=os.environ.get("CHROMIUM_PATH"), args=["--use-angle=swiftshader", "--enable-unsafe-swiftshader"])


class Player:
    """One browser with the game in it, and everything it said."""

    def __init__(self, playwright, name, base, pictures):
        self.name = name
        self.base = base
        self.pictures = pictures
        self.browser = launch(playwright, name)
        self.page = self.browser.new_page(viewport={"width": 1280, "height": 800}, device_scale_factor=1)
        self.wrong = []
        self.said = []
        self.heard = []
        self.sent = []
        self.checked = 0
        self.match = ""
        self.moved = (0, time.monotonic())
        self.page.on("pageerror", lambda error: self.wrong.append(f"page error: {error}"))
        self.page.on("crash", lambda _: self.wrong.append("the page crashed"))
        self.page.on("console", self.hear)
        self.page.on("request", lambda request: self.wrong.append(f"crash report: {request.post_data}") if request.url.endswith("/api/crash") else None)
        self.page.on("websocket", self.listen)
        self.page.add_init_script(BEFORE + (NO_SOUND if name == "webkit" else ""))

    def hear(self, message):
        self.said.append(f"{message.type}: {message.text}")
        # The match goes on without its worker, but no longer beside the page's own work.
        if "worker failed" in message.text:
            self.wrong.append(message.text)

    def listen(self, socket):
        if "/api/matches/" not in socket.url:
            return
        self.match = socket.url.split("/api/matches/")[1].split("/")[0]
        socket.on("framesent", lambda data: self.note(self.sent, data, ("orders",)))
        socket.on("framereceived", lambda data: self.note(self.heard, data, ("welcome", "start", "desync", "error", "paused", "ended")))

    def note(self, where, data, kinds):
        try:
            message = json.loads(data)
        except ValueError:
            return
        if message.get("t") == "checked":
            self.checked += 1
        elif message.get("t") in kinds:
            where.append(message)
            if message["t"] in ("desync", "error"):
                self.wrong.append(f"the relay said {data[:500]}")

    def stats(self):
        return self.page.evaluate("window.simEngineStats ?? {}")

    def tick(self):
        """The match's tick, having made sure that nothing has gone wrong and the match goes on."""
        assert not self.wrong, "\n".join(self.wrong)
        stats = self.stats()
        tick = stats.get("tick", 0)
        if tick != self.moved[0]:
            self.moved = (tick, time.monotonic())
        still = time.monotonic() - self.moved[1]
        assert stats.get("result") or still < MOST_STILL, f"{self.name}: the match has stood at tick {tick} for {still:.0f} s"
        return tick

    def wait_for(self, what, test, seconds):
        """Asks the page again and again. Playwright's own wait needs eval, which the site's headers
        rightly refuse."""
        until = time.monotonic() + seconds
        while not self.ask(test):
            assert not self.wrong, "\n".join(self.wrong)
            assert time.monotonic() < until, f"{self.name}: no {what} after {seconds} s"
            self.page.wait_for_timeout(250)

    def ask(self, test):
        """No, too, while the page is on its way to the next."""
        try:
            return self.page.evaluate(test)
        except Error as error:
            if "context was destroyed" in str(error) or "navigation" in str(error):
                return False
            raise

    def wait_for_start(self):
        # Loading and the opening, before the first tick, take a while on a machine this slow.
        self.wait_for("match", "!!(window.simEngineStats?.tick > 5 && window.simEngineStats.minimap)", 180)
        self.moved = (0, time.monotonic())

    def press(self, *keys):
        """Held for long enough that a slow frame sees each key."""
        for key in keys:
            self.page.keyboard.press(key, delay=80)
            self.page.wait_for_timeout(150)

    def pick_commander(self):
        for _ in range(10):
            self.press(",", "F1")
            words = self.page.locator("#announcements").text_content() or ""
            if picked := re.search(r"Selected: ([^.]+)\.", words):
                return picked[1]
            self.page.wait_for_timeout(500)
        raise AssertionError(f"{self.name}: the comma key did not pick the commander: {words!r}")

    def build_generator(self):
        """Beside the commander, which picking it put in the middle of the view. Online, where the
        order can be seen to go, the next spot is tried when one is no good to build on."""
        self.press("s")
        for x, y in ((760, 330), (520, 330), (640, 260), (780, 460), (500, 460)):
            self.page.mouse.move(x, y)
            self.page.wait_for_timeout(200)
            self.page.mouse.click(x, y, delay=80)
            self.page.wait_for_timeout(500)
            if not self.heard or "Build" in json.dumps(self.sent):
                break
        self.press("Escape")

    def attack(self, spot, queued):
        """Alt and a right-click on the minimap is an attack-move; Shift puts it after the building."""
        self.pick_commander()
        left, top, side = self.stats()["minimap"]
        x, y = left + spot[0] * side, top + spot[1] * side
        keys = ["Alt"] + (["Shift"] if queued else [])
        self.page.mouse.move(x, y)
        for key in keys:
            self.page.keyboard.down(key)
        self.page.wait_for_timeout(150)
        self.page.mouse.click(x, y, button="right", delay=80)
        self.page.wait_for_timeout(150)
        for key in reversed(keys):
            self.page.keyboard.up(key)

    def picture(self, name):
        """What is on the screen, drawn for once."""
        try:
            self.page.evaluate("window.simDraws = true")
            self.page.wait_for_timeout(3000)
            self.page.screenshot(path=self.pictures / f"{name}.png", timeout=60_000)
            self.page.evaluate("window.simDraws = false")
        except Exception as error:  # a page that crashed has no picture
            print(f"No picture of {name}: {str(error).splitlines()[0]}", flush=True)

    def tell(self):
        """All that may explain a failure."""
        print(f"--- {self.name} ---", flush=True)
        for what, lines in (("wrong", self.wrong), ("console", self.said[-40:]), ("relay", self.heard[-10:]), ("orders", self.sent[-5:])):
            for line in lines:
                print(f"{what}: {str(line)[:600]}", flush=True)
        try:
            print("stats:", self.stats(), "at", self.page.url, "with the menu", self.page.locator("#menu-access").text_content(timeout=2000), flush=True)
        except Exception:
            print("the page does not answer", flush=True)


def play_out(players, before_each=lambda: None):
    """Waits for the end. Each player's result."""
    until = time.monotonic() + MOST_MINUTES * 60
    told = 0
    while True:
        ticks = [player.tick() for player in players]
        results = [player.stats().get("result") for player in players]
        if all(results):
            return results
        assert time.monotonic() < until, f"no winner after {MOST_MINUTES} minutes, at tick {ticks}"
        before_each()
        if time.monotonic() - told > 60:
            told = time.monotonic()
            print(f"  ticks {ticks}", flush=True)
        for player in players:
            player.page.wait_for_timeout(500)


def settled(player):
    """How the relay says the match came out, which it does once both games have told it."""
    about = player.page.evaluate("location.origin") + "/api/matches/" + player.match
    for _ in range(20):
        with urllib.request.urlopen(about, timeout=10) as answer:
            if result := json.load(answer).get("result"):
                return result
        player.page.wait_for_timeout(500)
    return None


def quick(playwright, base, pictures):
    starts = start_and_goal()
    picks = {"chromium": "directorate", "firefox": "breakers"}
    players = []
    try:
        for name in picks:
            players.append(Player(playwright, name, base, pictures))
        for player in players:
            page = player.page
            page.goto(f"{base}/", wait_until="domcontentloaded")
            page.locator("a[href='#quick']").first.click()
            page.locator("#quick-faction").select_option(picks[player.name], force=True)
        for player in players:
            player.page.get_by_role("button", name="Accept").click(timeout=60_000)
        for player in players:
            player.wait_for_start()
        print("  Found each other, and the match started", flush=True)

        slots = {}
        for player in players:
            welcome = next(message for message in player.heard if message["t"] == "welcome")
            slots[player.name] = welcome["slot"]
            begun = next(message for message in player.heard if message["t"] == "start")
            factions = {seat["slot"]: seat["faction"] for seat in begun["players"]}
            assert factions[welcome["slot"]] == picks[player.name], f"{player.name} picked {picks[player.name]}, and the match has {factions}"
        assert sorted(slots.values()) == [0, 1], slots

        attacker, defender = players
        for player in players:
            player.pick_commander()
            player.build_generator()
        attacker.attack(starts["blue" if slots[attacker.name] == 1 else "red"], queued=True)
        attacker.page.wait_for_timeout(1000)
        for player in players:
            orders = json.dumps(player.sent)
            assert "Build" in orders, f"{player.name}: no order to build went out: {orders[:500]}"
        assert '"attack": true' in json.dumps(attacker.sent), f"no attack went out: {json.dumps(attacker.sent)[:500]}"

        results = play_out(players)
        assert results[0] == results[1], f"the two games disagree about who won: {results}"
        result = settled(players[0])
        side = {"blue": 0, "red": 1}.get(results[0], results[0])
        assert result == {"winner": side, "how": "played"}, f"the games say {results[0]}, and the relay {result}"
        ticks = [player.tick() for player in players]
        # Every 100 ticks (HASH_EVERY in server/src/protocol.ts), and the last may not have come yet.
        for player in players:
            assert player.checked >= min(ticks) // 100 - 2, f"{player.name}: the relay found only {player.checked} checksums alike by tick {min(ticks)}"
            player.picture(f"quick-{player.name}")
        won = "a draw" if results[0] == "draw" else f"{next(name for name, slot in slots.items() if slot == (0 if results[0] == 'blue' else 1))} won"
        return f"{won}, {min(ticks) / 600:.1f} minutes in, {players[0].checked} checksums alike"
    except Exception:
        for player in players:
            player.tell()
            player.picture(f"quick-{player.name}-failed")
        raise
    finally:
        for player in players:
            player.browser.close()


def solo(playwright, base, pictures, name):
    factions = {"chromium": "garrison,breakers", "firefox": "directorate,garrison", "webkit": "breakers,directorate"}[name]
    player = None
    try:
        player = Player(playwright, name, base, pictures)
        player.page.goto(f"{base}/?map={MAP}&seed=7&teams=1v1&ai=easy&factions={factions}", wait_until="domcontentloaded")
        player.wait_for_start()
        player.pick_commander()
        player.build_generator()
        goal = start_and_goal()["red"]
        player.attack(goal, queued=True)
        player.press(*["Alt+="] * 6)
        began = (player.tick(), time.monotonic())
        sent = [time.monotonic()]

        def press_on():
            # The enemy may be elsewhere by the time the commander gets there, and killed there or not.
            if time.monotonic() - sent[0] > 60:
                sent[0] = time.monotonic()
                player.attack(goal, queued=False)

        [result] = play_out([player], press_on)
        tick = player.tick()
        speed = (tick - began[0]) / 10 / (time.monotonic() - began[1])
        # The end's own window, in its words for screen readers.
        title = {"blue": "Victory", "red": "Defeat", "draw": "Draw"}[result]
        player.wait_for(f"summary that says {title}", f"document.getElementById('menu-access-title')?.textContent === '{title}'", 30)
        player.picture(f"solo-{name}")
        assert not player.wrong, "\n".join(player.wrong)
        return f"{title.lower()}, {tick / 600:.1f} minutes in, at {speed:.1f} times the usual speed"
    except Exception:
        if player:
            player.tell()
            player.picture(f"solo-{name}-failed")
        raise
    finally:
        if player:
            player.browser.close()


def serve(folder):
    """The site and the relay, as one Worker (server/wrangler.toml), with Quick Match on one map only."""
    offered = json.loads((ROOT / "dist" / "quick-match.json").read_text())
    maps = [each for each in offered["maps"] if MAP in json.dumps(each)]
    assert maps, f"Quick Match no longer plays {MAP}: pick another map for this test"
    settings = {"QUICK_MATCH": json.dumps({**offered, "maps": maps}), "OPENED_PER_MINUTE": "100", "OPENED_PER_HOUR": "100"}
    command = ["npx", "wrangler", "dev", "--port", str(PORT), "--ip", "127.0.0.1", "--inspector-port", str(PORT + 1), "--persist-to", str(folder / "state")]
    for name, value in settings.items():
        command += ["--var", f"{name}:{value}"]
    log = open(folder / "wrangler.log", "w")
    server = subprocess.Popen(command, cwd=ROOT / "server", stdout=log, stderr=log, stdin=subprocess.DEVNULL, start_new_session=True, env={**os.environ, "WRANGLER_SEND_METRICS": "false"})
    base = f"http://127.0.0.1:{PORT}"
    for _ in range(120):
        try:
            urllib.request.urlopen(f"{base}/api/health", timeout=2)
            return server, base
        except OSError:
            time.sleep(0.5)
    os.killpg(server.pid, signal.SIGTERM)
    sys.exit("wrangler dev did not start:\n" + (folder / "wrangler.log").read_text())


def main():
    every = ["quick", "solo:chromium", "solo:firefox", "solo:webkit"]
    parser = argparse.ArgumentParser(description="Play whole matches in real browsers.")
    parser.add_argument("matches", nargs="*", metavar="match", help=f"which to play, of {', '.join(every)} (all of them)")
    parser.add_argument("--pictures", type=Path, default=Path("browser-matches"), help="where the pictures and the report go")
    options = parser.parse_args()
    asked = options.matches or every
    if unknown := set(asked) - set(every):
        parser.error(f"no such match: {', '.join(sorted(unknown))}")
    assert (ROOT / "dist" / "quick-match.json").is_file(), "Build and finish the site first (see the top of this script)"
    options.pictures.mkdir(parents=True, exist_ok=True)
    rows, failed = [], 0
    with tempfile.TemporaryDirectory() as folder:
        server, base = serve(Path(folder))
        try:
            with sync_playwright() as playwright:
                for match in asked:
                    kind, _, browser = match.partition(":")
                    print(f"{match}:", flush=True)
                    began = time.monotonic()
                    try:
                        said = quick(playwright, base, options.pictures) if kind == "quick" else solo(playwright, base, options.pictures, browser)
                        passed = True
                    except Exception as error:
                        said, passed = (str(error).strip() or repr(error)).splitlines()[0][:300], False
                        failed += 1
                    took = (time.monotonic() - began) / 60
                    print(f"  {'passed' if passed else 'FAILED'} in {took:.1f} min: {said}", flush=True)
                    rows.append(f"| {match} | {'passed' if passed else '**failed**'} | {said.replace('|', '/')} |")
            if failed:
                log = [line for line in (Path(folder) / "wrangler.log").read_text().splitlines() if line.startswith("[wrangler:") and "200 OK" not in line]
                print("--- wrangler dev ---\n" + "\n".join(log[-60:]), flush=True)
        finally:
            os.killpg(server.pid, signal.SIGTERM)
            server.wait()
    (options.pictures / "browser-matches.md").write_text("\n".join(["| Match in the browser | | What happened |", "| --- | --- | --- |", *rows]) + "\n")
    if failed:
        sys.exit(f"{failed} of {len(asked)} matches failed")


if __name__ == "__main__":
    main()
