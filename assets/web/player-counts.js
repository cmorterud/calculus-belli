// Player counts: tells the site how far people get, from arriving to finishing a match, so that its
// owner can see where they give up. Every page loads this first.
//
// It sends that something happened, never who it happened to: server/src/counts.ts lists what, and
// adds each to a sum for the day. Nothing is saved on the player's device for this, and nothing is
// read from it but the switch that turns it off (Settings, Sharing; or the privacy page). Which match of
// a visit this is goes from page to page in the address, as `played=1`, and out of it again at once.
// The privacy page (assets/web/privacy.html) says all this to players: keep the two in step.
//
// Pages count only once published (`data-counts="on"`, which src/site.rs writes): a local build
// sends nothing.

(() => {
  const published = document.currentScript?.dataset.counts === 'on';

  // What a link to the site carries besides the page: where it was posted (`?from=reddit`, or the
  // names other sites use), and `played`. Out of the address before anything reads it, since any
  // option left in it starts the game.
  const address = new URL(location.href);
  const inHash = new URLSearchParams(address.hash.slice(1));
  const tag = (address.searchParams.get('from') ?? address.searchParams.get('utm_source') ?? address.searchParams.get('ref') ?? '').toLowerCase().replace(/[^a-z0-9_-]+/g, '-').slice(0, 24);
  let played = Math.min(3, Math.max(0, Number.parseInt(address.searchParams.get('played') ?? inHash.get('played') ?? '0', 10) || 0));
  const arrivedWith = played;
  let changed = false;
  for (const name of [...address.searchParams.keys()]) {
    if (/^(from|ref|played|fbclid|gclid|msclkid|utm_\w+)$/.test(name)) {
      address.searchParams.delete(name);
      changed = true;
    }
  }
  if (inHash.has('played')) {
    address.hash = '';
    changed = true;
  }
  if (changed) {
    // `?host&map=…` stays as it was written.
    const search = address.searchParams.toString().replace(/=(?=&|$)/g, '');
    history.replaceState(history.state, '', `${address.pathname}${search && `?${search}`}${address.hash}`);
  }

  const SETTINGS = 'sim-engine-settings';
  const OFF = /^\s*player_counts\s*=\s*false/m;
  // The game keeps its settings as TOML (src/settings.rs).
  const wanted = () => {
    try {
      return !OFF.test(localStorage.getItem(SETTINGS) ?? '');
    } catch {
      return true;
    }
  };
  const counting = () => published && wanted();

  // The visitor counter (GoatCounter) follows the same switch. It sends the address's options with a
  // page view, and a match's can hold a player's name, so it stays off a match's page; and it hears of
  // the page before only where that was another site.
  const options = new URLSearchParams(location.search);
  const has = (name) => options.has(name);
  const inGame = location.search.length > 1 && document.currentScript?.dataset.page === 'game' && !has('units') && !has('scenarios') && !has('graphics-check');
  const fromElsewhere = () => !document.referrer.startsWith(`${location.origin}/`);
  window.goatcounter = { no_onload: !counting() || inGame, referrer: () => (fromElsewhere() ? document.referrer : '') };

  const mode = !inGame ? ''
    : has('tutorial') ? 'tutorial'
    : has('campaign') ? 'campaign'
    : has('online') ? 'online'
    : has('watch') || has('spectate') || has('replay') || has('battle') ? 'watch'
    : has('scenario') || options.get('map') === 'playtest' ? 'scenario'
    : options.get('guide') === 'on' ? 'guided' : 'ai';

  // What happened goes in batches: soon after the first, then at most twice a minute, with every
  // word that the game is still open, and whatever is left as the page goes away.
  let waiting = [];
  let timer = 0;
  let sentBefore = false;
  const send = () => {
    clearTimeout(timer);
    timer = 0;
    if (waiting.length === 0) return;
    const events = waiting.splice(0, 40);
    sentBefore = true;
    if (!counting()) return;
    // keepalive: it still goes when the player leaves.
    fetch('/api/counts', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ events }), keepalive: true }).catch(() => {});
  };
  const count = (event, detail = '', nth = 0) => {
    if (!counting()) return;
    waiting.push({ event, mode, nth, detail });
    timer ||= setTimeout(send, sentBefore ? 30_000 : 2_000);
  };

  // A match under way: its number in this visit, and the guide's step.
  let match = null;
  const hosting = has('host');
  let invited = false;
  let matchesHere = 0;
  const leave = () => {
    if (!match) return;
    const minutes = (window.simEngineStats?.tick ?? 0) / 600;
    count('left', String([60, 45, 30, 20, 15, 10, 5, 3, 2, 1, 0].find((from) => minutes >= from)), match.nth);
    if (match.step) count('guide_left', String(match.step), match.nth);
    match = null;
  };

  // Whether they play or only have it open: the minutes in which they gave an order, for this match,
  // and what they did since the game last said it was open. That says no more than that somebody is
  // playing: as many are as said so in the last five minutes (server/src/counts.ts).
  const ACTIVE = [1, 3, 5, 10, 20, 30, 60];
  const MINUTES_BETWEEN = 5;
  let effort = { ordered: false, minutes: 0 };
  let orderedThisMinute = false;
  let lately = { ordered: false, fought: false };
  const sayOpen = (doing) => {
    count('now', doing);
    send();
    lately = { ordered: false, fought: false };
  };
  const watchMinutes = () => {
    let open = 0;
    sayOpen('arrived');
    setInterval(() => {
      if (effort && orderedThisMinute && ACTIVE.includes(++effort.minutes)) count('active', String(effort.minutes), match?.nth ?? 0);
      orderedThisMinute = false;
      if (++open % MINUTES_BETWEEN !== 0) return;
      // Left open behind another tab, nobody plays it.
      if (document.visibilityState === 'hidden' && !lately.ordered) return;
      sayOpen(mode === 'watch' ? 'watching' : lately.fought && lately.ordered ? 'fighting' : lately.ordered ? 'orders' : 'idle');
    }, 60_000);
  };

  // The game says what happens in it (src/player_counts.rs).
  window.simCount = (event, detail = '') => {
    if (event === 'order') {
      orderedThisMinute = lately.ordered = true;
      if (!effort || effort.ordered) return;
      effort.ordered = true;
    }
    if (event === 'fighting') {
      lately.fought = true;
      return;
    }
    if (event === 'step') {
      if (match) match.step = Number(detail);
      return;
    }
    // The waiting room shows many times over. Only its host invites, and once.
    if (event === 'invite') {
      if (!hosting || invited) return;
      invited = true;
    }
    if (event === 'start') {
      leave();
      if (invited && played === arrivedWith) count('invite_filled');
      // Played again without leaving the page: a match opened like any other.
      if (matchesHere++ > 0) {
        count('play');
        count('drawn');
        effort = { ordered: false, minutes: 0 };
        orderedThisMinute = false;
      }
      played = Math.min(3, played + 1);
      match = { nth: played, step: 0 };
    }
    count(event, detail, match?.nth ?? 0);
    if (event === 'end') match = effort = null;
  };
  /** An address on this site, taking along how many matches this visit has had. */
  window.simCountCarry = (href) => {
    if (played === 0 || !counting()) return href;
    const to = new URL(href, location.href);
    if (to.origin !== location.origin) return href;
    if (to.search.length > 1) to.searchParams.set('played', played);
    else if (to.hash.length <= 1) to.hash = `played=${played}`;
    return to.href;
  };
  document.addEventListener('click', (event) => {
    const link = event.target.closest?.('a[href]');
    // Not to a place on this page, a file, or another site.
    if (!link || link.getAttribute('href').startsWith('#') || link.hasAttribute('download') || played === 0) return;
    if (link.origin === location.origin && link.search.length > 1) link.href = window.simCountCarry(link.href);
  });
  document.addEventListener('submit', (event) => {
    if (event.defaultPrevented || event.target.method !== 'get' || played === 0 || !counting()) return;
    const field = document.createElement('input');
    Object.assign(field, { type: 'hidden', name: 'played', value: String(played) });
    event.target.append(field);
    setTimeout(() => field.remove());
  });

  const reloaded = performance.getEntriesByType('navigation')[0]?.type;
  if (fromElsewhere() && reloaded !== 'reload' && reloaded !== 'back_forward') count('visit', tag);
  if (inGame) {
    count('play');
    // The first frame takes the loading picture away (src/app/page.rs, `show_canvas`).
    const page = document.documentElement;
    const watcher = new MutationObserver(() => {
      if (!page.classList.contains('drawn')) return;
      watcher.disconnect();
      const seconds = performance.now() / 1000;
      count('drawn', mode === 'online' ? '' : [[3, '0-2'], [6, '3-5'], [11, '6-10'], [21, '11-20'], [41, '21-40']].find(([under]) => seconds < under)?.[1] ?? '41+');
      watchMinutes();
    });
    watcher.observe(page, { attributes: true, attributeFilter: ['class'] });
  }
  addEventListener('pagehide', () => {
    leave();
    send();
  });
  document.addEventListener('visibilitychange', () => { if (document.visibilityState === 'hidden') send(); });

  // The switch, for the privacy page.
  window.simCountsSwitch = {
    on: wanted,
    set(on) {
      const saved = (localStorage.getItem(SETTINGS) ?? '').split('\n').filter((line) => !/^\s*player_counts\s*=/.test(line)).join('\n');
      // First, before any table: a line after one would belong to it.
      localStorage.setItem(SETTINGS, `player_counts = ${on}\n${saved}`);
      waiting = [];
    },
  };
})();
