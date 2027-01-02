"""Serve Trunk's dist and smoke-test the home page, the game, the lobby, the map editor, and what a crash does, in headless Chromium."""

import os
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from threading import Thread

from playwright.sync_api import sync_playwright


def check_game(browser, url):
    page = browser.new_page(viewport={"width": 720, "height": 480}, device_scale_factor=1)
    errors = []
    page.on("pageerror", lambda error: errors.append(str(error)))
    page.on("console", lambda message: errors.append(message.text) if message.type == "error" else None)

    # Winit's web set_title writes the canvas's alt attribute. The game updates its FPS
    # title from the redraw handler every half second, so repeated writes prove progress.
    page.add_init_script("""
        window.fpsUpdates = 0;
        window.smokeError = false;
        window.addEventListener("error", () => { window.smokeError = true; });
        window.addEventListener("unhandledrejection", () => { window.smokeError = true; });
        new MutationObserver(records => {
            for (const {target} of records) {
                if (target.matches("canvas[alt*=' FPS |']")) window.fpsUpdates++;
            }
        }).observe(document, {subtree: true, attributes: true, attributeFilter: ["alt"]});
    """)
    try:
        response = page.goto(f"{url}/?map=highland&seed=7", wait_until="domcontentloaded")
        assert response and response.ok, "Could not load the game page"
        page.wait_for_function("window.smokeError || window.fpsUpdates >= 2", timeout=45_000)
        assert not errors, "\n".join(errors)
        print("Game rendered repeatedly without input", flush=True)

        page.set_viewport_size({"width": 800, "height": 520})
        page.wait_for_function("""
            () => {
                const canvas = document.querySelector("canvas");
                return window.smokeError || (canvas?.width === 800 && canvas.height === 520);
            }
        """, timeout=20_000)
        updates = page.evaluate("window.fpsUpdates")
        page.wait_for_function("count => window.smokeError || window.fpsUpdates > count",
                               arg=updates, timeout=20_000)
        assert not errors, "\n".join(errors)
        print("Game continued rendering after resize", flush=True)
    except Exception:
        if errors:
            print("Browser errors:\n" + "\n".join(errors), flush=True)
        raise
    finally:
        page.close()


def check_crashes(browser, url):
    """What a crash does (assets/web/crash-reports.js): the player is told, and one report goes."""
    page = browser.new_page(viewport={"width": 720, "height": 480}, device_scale_factor=1)
    sent = []
    page.route("**/api/crash", lambda route: (sent.append(route.request.post_data_json), route.fulfill(json={"id": "test"})))
    # A local build names no commit and reports nothing, so the page is given one.
    page.route(lambda address: address.split("?")[0] == f"{url}/", lambda route: route.fulfill(
        content_type="text/html", body=(Path("dist") / "index.html").read_text().replace("__DEPLOYED_COMMIT__", "abcdef1")))
    # The simulation's worker, to fail it, and a browser with no graphics, for the second half.
    page.add_init_script("""
        window.workers = [];
        window.Worker = class extends Worker { constructor(...given) { super(...given); window.workers.push(this); } };
        if (location.search.includes("without-graphics")) {
            HTMLCanvasElement.prototype.getContext = () => null;
            Object.defineProperty(navigator, "gpu", { value: undefined });
        }
    """)
    try:
        # No opening: the match waits for it, for over a minute on a machine that draws slowly.
        page.goto(f"{url}/?map=highland&seed=7&entrance=off", wait_until="domcontentloaded")
        page.wait_for_function("window.simEngineStats?.tick > 3", timeout=60_000)
        page.evaluate("""window.workers.at(-1).dispatchEvent(new MessageEvent("message", { data: "a test at src/x.rs:1:1" }))""")
        page.get_by_role("alert").filter(has_text="The match had to start again").wait_for(timeout=20_000)
        assert [(report["kind"], report["message"]) for report in sent] == [("worker", "a test at src/x.rs:1:1")], sent
        assert sent[0]["options"] == ["map", "seed", "entrance"] and sent[0]["commit"] == "abcdef1" and sent[0]["tick"] > 0, sent
        page.get_by_role("button", name="OK").click()
        page.wait_for_function("window.simEngineStats.tick > 3", timeout=60_000)

        sent.clear()
        page.goto(f"{url}/?map=highland&seed=7&name=Somebody&without-graphics", wait_until="domcontentloaded")
        page.get_by_role("alert").filter(has_text="This browser cannot draw the game").wait_for(timeout=45_000)
        page.wait_for_timeout(500)
        assert [report["kind"] for report in sent] == ["panic"], sent
        assert ".rs:" in sent[0]["message"] and "Somebody" not in str(sent), sent

        sent.clear()
        page.evaluate("""localStorage.setItem("sim-engine-settings", "volume = 60\\ncrash_reports = false\\n")""")
        page.reload(wait_until="domcontentloaded")
        page.get_by_role("alert").filter(has_text="This browser cannot draw the game").wait_for(timeout=45_000)
        page.wait_for_timeout(500)
        assert not sent, sent
        print("Crashes are told to the player, and reported unless turned off", flush=True)

        # Just after a publish: the page is the last build's, whose game is gone. It loads itself
        # again, and is the new build's by then.
        page.evaluate("localStorage.clear()")
        # The same for a download cut short, which leaves half a game, and for a connection that
        # drops, which leaves none.
        half = next(Path("dist").glob("sim-engine-*_bg.wasm")).read_bytes()[:1_000_000]
        for answer in (lambda route: route.fulfill(status=404),
                       lambda route: route.fulfill(body=half, content_type="application/wasm"),
                       lambda route: route.abort("connectionreset")):
            wrong = [answer]
            page.route("**/sim-engine-*_bg.wasm", lambda route: wrong.pop()(route) if wrong else route.fallback())
            page.goto(f"{url}/?map=highland&seed=7&entrance=off", wait_until="domcontentloaded")
            page.get_by_text("The game did not download").wait_for(timeout=20_000)
            page.wait_for_function("window.simEngineStats?.tick > 3", timeout=90_000)
            assert not wrong and not sent, (wrong, sent)
            page.unroute("**/sim-engine-*_bg.wasm")

        # A game that stays missing is told and reported, once.
        page.route("**/sim-engine-*_bg.wasm", lambda route: route.fulfill(status=404))
        page.evaluate("sessionStorage.setItem('sim-engine-missing', JSON.stringify({ tries: 6, at: Date.now() }))")
        page.reload(wait_until="domcontentloaded")
        page.get_by_role("alert").filter(has_text="The game did not load").wait_for(timeout=20_000)
        page.wait_for_timeout(500)
        assert [report["kind"] for report in sent] == ["script"], sent
        print("A page whose game is gone after a publish loads itself again", flush=True)
    except Exception:
        print("Crash reports sent:", sent, flush=True)
        page.screenshot(path=os.environ.get("CRASH_PICTURE", "/tmp/crash.png"))
        raise
    finally:
        page.close()


def check_tally(browser, url):
    """The world tally's rolling digits each come to rest filling their window (index.html)."""
    page = browser.new_page(viewport={"width": 1280, "height": 800}, device_scale_factor=1)
    totals = {"built": 1234567890, "destroyed": 516, "commanders": 4, "missiles": 0}
    page.route("**/api/world", lambda route: route.fulfill(json={"totals": totals, "hours": [{}, {}], "at": 0}))
    try:
        page.goto(f"{url}/", wait_until="domcontentloaded")
        page.locator("#world-tally").wait_for(timeout=20_000)
        page.wait_for_function("""
            () => [...document.querySelectorAll("#world-tally .odo")].every(odo => {
                const digits = odo.dataset.text.replaceAll(",", "");
                const cells = [...odo.querySelectorAll(".d")];
                return cells.length === digits.length && cells.every((cell, index) => {
                    const face = cell.firstChild.children[digits[index]];
                    return Math.abs(face.getBoundingClientRect().top - cell.getBoundingClientRect().top) < 0.5;
                });
            })
        """, timeout=10_000)
        print("The world tally's digits line up", flush=True)
    finally:
        page.close()


def check_lobby(browser, url):
    """The lobby (assets/web/lobby.js) sets up a match with a player and an AI in each other seat, and starts it."""
    page = browser.new_page(viewport={"width": 1280, "height": 800}, device_scale_factor=1)
    errors = []
    page.on("pageerror", lambda error: errors.append(str(error)))
    try:
        page.goto(f"{url}/#lobby=stillwater", wait_until="domcontentloaded")
        page.locator("#room-size").get_by_role("radio", name="2v2").check()
        page.get_by_label("Take this seat: Blue seat 2").click()
        page.get_by_label("Red seat 1: who plays").select_option("expert")
        page.get_by_label("Red seat 1: the AI's strategy").select_option("rush")
        page.get_by_label("Red seat 1: the AI's faction").select_option("breakers")
        # Blue's first seat to a start the 2v2 leaves free, by its number, and the player to Red's by clicks.
        page.get_by_label("Blue seat 1: start on the map").select_option("3")
        page.locator(".spot.mine").click()
        page.locator("#room-spots").get_by_role("button", name="Start 6: Easy AI, Red").click()
        page.locator("#graphics-fold summary").click()
        page.get_by_role("radio", name="Straight in").check()
        page.get_by_role("button", name="Start match").click()
        page.wait_for_function("window.simEngineStats?.tick > 3", timeout=60_000)
        assert "seats=garrison.easy.balanced,garrison,breakers.expert.rush,garrison.easy.balanced" in page.url, page.url
        assert "starts=3,6,2,5" in page.url, page.url
        # Where the site has it on, the Play links open it, with the map they name.
        page.goto(f"{url}/#play=highland", wait_until="domcontentloaded")
        if page.locator('meta[name="match-lobby"]').get_attribute("content") == "on":
            page.locator("#room-map-name", has_text="Highland").wait_for(timeout=10_000)
        # The form it borrows its map picker from has it back once another page shows.
        page.evaluate("location.hash = '#watch'")
        page.locator("#setup #map-step").wait_for(state="attached", timeout=10_000)
        assert not errors, "\n".join(errors)
        print("The lobby set up a 2v2 and started it", flush=True)
    finally:
        page.close()


def check_map_editor(browser, url):
    """The map editor (assets/web/map-editor.js) makes a map, keeps it, opens it from a link, and plays it."""
    context = browser.new_context(viewport={"width": 1280, "height": 800}, device_scale_factor=1)
    page = context.new_page()
    errors = []
    page.on("pageerror", lambda error: errors.append(str(error)))
    try:
        page.goto(f"{url}/#map-editor", wait_until="domcontentloaded")
        fine = page.get_by_text("Ready to play")
        fine.wait_for(timeout=30_000)
        page.get_by_role("textbox", name="The map's name").fill("Smoke Hills")
        page.get_by_role("button", name="Hill", exact=True).click()
        box = page.locator("#me-canvas").bounding_box()
        page.mouse.click(box["x"] + box["width"] * 0.45, box["y"] + box["height"] * 0.3)
        page.get_by_text("Saved in this browser").wait_for(timeout=20_000)
        kept = page.evaluate("window.simMaps.all()[0]")
        assert kept["map"]["name"] == "Smoke Hills" and len(kept["map"]["raise"]) == 3, kept["map"]
        assert 'name = "Smoke Hills"' in kept["toml"], kept["toml"]
        # Its link, in a browser that has no such map.
        page.evaluate("Object.defineProperty(navigator, 'clipboard', { value: { writeText: async (text) => { window.copied = text; } } })")
        page.get_by_role("button", name="Share", exact=True).click()
        page.wait_for_function("window.copied", timeout=10_000)
        link = page.evaluate("window.copied")
        friend = browser.new_context(viewport={"width": 1280, "height": 800}).new_page()
        friend.on("pageerror", lambda error: errors.append(str(error)))
        friend.goto(link, wait_until="domcontentloaded")
        friend.wait_for_function("window.simMaps.all()[0]?.toml", timeout=30_000)
        assert friend.evaluate("window.simMaps.all()[0].toml") == kept["toml"], "the link's map differs"
        friend.context.close()
        # A browser with no room for it says so, on a page too narrow to say that a map is saved.
        full = browser.new_context(viewport={"width": 900, "height": 700}).new_page()
        full.add_init_script("Storage.prototype.setItem = () => { throw new Error('full'); }")
        full.goto(f"{url}/#map-editor", wait_until="domcontentloaded")
        full.get_by_text("Ready to play").wait_for(timeout=30_000)
        full.get_by_role("textbox", name="The map's name").fill("Nowhere")
        full.get_by_text("Not saved").wait_for(timeout=20_000)
        full.context.close()
        page.get_by_role("button", name="Try it").click()
        page.wait_for_function("window.simEngineStats?.tick > 3", timeout=60_000)
        assert "map=file" in page.url, page.url
        assert not errors, "\n".join(errors)
        print("The map editor made a map, shared it and played it", flush=True)
    finally:
        context.close()


class Site(SimpleHTTPRequestHandler):
    """dist, with the headers the published site sends (assets/web/_headers): a script or connection
    they block is a console error, which fails check_game. These tests' own waits need eval, which
    the site does not allow."""

    def end_headers(self):
        for line in (Path("dist") / "_headers").read_text().splitlines():
            if line.startswith("  "):
                name, value = line.strip().split(": ", 1)
                self.send_header(name, value.replace("'wasm-unsafe-eval'", "'wasm-unsafe-eval' 'unsafe-eval'"))
        super().end_headers()


def main():
    dist = Path("dist").resolve()
    assert (dist / "index.html").is_file(), "Run trunk build before the browser smoke test"
    handler = partial(Site, directory=dist)
    with ThreadingHTTPServer(("127.0.0.1", 0), handler) as server:
        thread = Thread(target=server.serve_forever, daemon=True)
        thread.start()
        try:
            with sync_playwright() as playwright:
                browser = playwright.chromium.launch(
                    executable_path=os.environ.get("CHROMIUM_PATH"),
                    args=["--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
                )
                check_tally(browser, f"http://127.0.0.1:{server.server_port}")
                check_game(browser, f"http://127.0.0.1:{server.server_port}")
                check_lobby(browser, f"http://127.0.0.1:{server.server_port}")
                check_map_editor(browser, f"http://127.0.0.1:{server.server_port}")
                check_crashes(browser, f"http://127.0.0.1:{server.server_port}")
                browser.close()
        finally:
            server.shutdown()
            thread.join()


if __name__ == "__main__":
    main()
