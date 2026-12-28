// Tells the player when the game has crashed, and tells the site's owner why.
//
// A crash in a browser otherwise leaves a frozen picture and a line in a console nobody reads.
// index.html loads this before the game. It hears of:
//
//   panic   the game stopped for good (src/crash.rs calls simCrashed)
//   worker  the simulation's Web Worker failed, and the match started again on the page
//   script  an error in the page's own scripts, or a game that would not download
//
// A report goes to /api/crash (server/src/crashes.ts): what kind, the message and where in the
// code, the build, what draws, the names (never the values) of the options in the address, and how
// long the page had been open. The server adds the browser's name and version. No name, address,
// match or anything that tells players apart goes with it. "Send crash reports" in the settings
// turns it off, and a build that names no commit (a local one) sends nothing.

(() => {
  const MOST_REPORTS = 5; // from one page, so that an error in every frame is not a flood
  const said = new Set();
  let crashed = false;

  const commit = () => document.querySelector('meta[name="deployed-commit"]')?.content ?? '';
  const wanted = () => {
    if (!/^[0-9a-f]{7,40}$/.test(commit())) return false;
    try {
      // The game keeps its settings as TOML (src/settings.rs).
      return !/^\s*crash_reports\s*=\s*false/m.test(localStorage.getItem('sim-engine-settings') ?? '');
    } catch {
      return true;
    }
  };

  const report = (kind, message, where = '') => {
    // Addresses can hold a match's id or a player's name.
    const clean = (text, most) => String(text).replace(/\?[^\s:)]*/g, '').slice(0, most);
    message = clean(message, 1000);
    if (!wanted() || said.has(message) || said.size >= MOST_REPORTS) return false;
    said.add(message);
    const body = JSON.stringify({
      kind,
      message,
      where: clean(where, 2000),
      commit: commit(),
      backend: window.simEngineStats?.backend ?? 'none',
      tick: window.simEngineStats?.tick ?? 0,
      options: [...new Set(new URLSearchParams(location.search).keys())].slice(0, 12).map((name) => name.slice(0, 24)),
      seconds: Math.round(performance.now() / 1000),
    });
    // keepalive: a report still goes when the player leaves or reloads at once.
    fetch('/api/crash', { method: 'POST', headers: { 'content-type': 'application/json' }, body, keepalive: true }).catch(() => {});
    return true;
  };

  const notice = (heading, lines, lasting) => {
    const box = document.createElement('div');
    box.className = lasting ? 'crash-notice lasting' : 'crash-notice';
    box.setAttribute('role', 'alert');
    const title = document.createElement('p');
    title.className = 'heading';
    title.textContent = heading;
    box.append(title);
    for (const line of lines) {
      const p = document.createElement('p');
      p.textContent = line;
      box.append(p);
    }
    const buttons = document.createElement('p');
    const button = (label, act) => {
      const made = document.createElement('button');
      made.type = 'button';
      made.textContent = label;
      made.addEventListener('click', act);
      buttons.append(made);
      return made;
    };
    if (lasting) {
      button('Start again', () => location.reload());
      button('Your replays', () => { location.href = `${location.pathname}#watch=replays`; });
    } else {
      button('OK', () => box.remove());
    }
    box.append(buttons);
    document.body.append(box);
    buttons.querySelector('button').focus();
  };

  window.simCrashed = (kind, message, where, tick = 0) => {
    if (crashed) return;
    const sent = report(kind, message, where);
    const told = sent ? ['A report of what went wrong has been sent, so that it can be fixed.'] : [];
    if (kind === 'panic') {
      crashed = true;
      if (/graphics (adapter|device)|supports a surface/.test(message)) {
        notice('This browser cannot draw the game', ['It needs WebGPU or WebGL2, which this browser does not have or has turned off. Try the newest Chrome, Edge, Firefox or Safari, with hardware acceleration on.', ...told], true);
      } else {
        notice('The game has crashed', ['If you were playing a match, it is in your replays, up to at most half a minute ago.', ...told], true);
      }
    } else if (kind === 'worker' && tick > 0) {
      notice('The match had to start again', ['The simulation stopped with an error, so the match has gone back to its beginning.', ...told], false);
    }
  };

  // Errors in the page's own scripts. The game's own are left to simCrashed: a panic ends in an
  // "unreachable" error here too, and winit leaves its main function by throwing.
  const ours = (error, file) => {
    const where = `${error?.stack ?? ''}\n${file ?? ''}`;
    return where.includes(location.origin) && !/-extension:\/\//.test(where);
  };
  const ignored = /Using exceptions for control flow|ResizeObserver loop|^Script error/;
  // A publish takes the last build's files with it, and for a minute or so after one the site can
  // still hand out the last build's page, whose game is then gone. Loading the page again finds
  // the new one, and helps as well with a download that was cut short. It tries for a minute,
  // then says so and reports it.
  const TRIES = 6;
  const WAIT_MS = 10_000;
  const GAME_FILE = /\/sim-engine-[0-9a-f]+(_bg\.wasm|\.js)$/;
  const WITHOUT_ITS_GAME = /failed to fetch Wasm|Failed to fetch dynamically imported module|WebAssembly\.(instantiate|compile)/i;
  // What Chrome, Firefox and Safari say of a connection that dropped. They say it of any download,
  // so it is the game's only until the game has started (src/crash.rs sets simGameStarted).
  const CONNECTION_LOST = /failed to fetch|networkerror|network error|load failed|connection was lost|error in input stream/i;
  let missing = false;
  // A download can fail before the page has been read to its end, whose scripts would write over
  // what is said here.
  const whenRead = (act) => (document.readyState === 'loading' ? addEventListener('DOMContentLoaded', act, { once: true }) : act());
  const gameMissing = (message, where) => {
    // The landing page does without the game, which it leaves to the page that a match opens.
    if (missing || crashed || !document.documentElement.classList.contains('playing')) return;
    missing = true;
    let tries = 0;
    try {
      const last = JSON.parse(sessionStorage.getItem('sim-engine-missing') ?? 'null');
      if (last && Date.now() - last.at < 3 * WAIT_MS) tries = last.tries;
      sessionStorage.setItem('sim-engine-missing', JSON.stringify({ tries: tries + 1, at: Date.now() + WAIT_MS }));
    } catch {
      tries = TRIES; // Nowhere to count, so it could go on for good.
    }
    if (tries < TRIES) {
      whenRead(() => {
        const status = document.querySelector('#status p');
        if (status) status.textContent = 'The game did not download. Trying again in a few seconds…';
      });
      setTimeout(() => location.reload(), WAIT_MS);
    } else {
      const sent = report('script', message, where);
      whenRead(() => notice('The game did not load', ['Part of it could not be downloaded. Check the connection, then try again.', ...(sent ? ['A report has been sent, so that it can be fixed.'] : [])], true));
    }
  };
  // A file that does not load is told to its own element, on the way down to it.
  addEventListener('error', ({ target }) => {
    const address = target instanceof HTMLLinkElement ? target.href : target instanceof HTMLScriptElement ? target.src : '';
    if (GAME_FILE.test(address)) gameMissing(`The page's game is missing: ${new URL(address).pathname}`, address);
  }, true);

  const heard = (error, message, file) => {
    if (WITHOUT_ITS_GAME.test(message) || (!window.simGameStarted && CONNECTION_LOST.test(message))) return gameMissing(message, error?.stack ?? file);
    if (crashed || ignored.test(message) || !ours(error, file)) return;
    report('script', message, error?.stack ?? file);
  };
  addEventListener('error', (event) => { if (event.message) heard(event.error, event.message, event.filename); });
  addEventListener('unhandledrejection', (event) => heard(event.reason, String(event.reason?.message ?? event.reason), ''));
})();
