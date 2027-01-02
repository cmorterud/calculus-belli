// Quick Match in the page: the search for an opponent, the offer of a match, and the way into it.
// The server's half is server/src/quick.ts, and docs/online-play.md tells the whole story.
//
// It runs in three places. The Quick Match view (#quick) searches as it opens. A match against the
// AI, opened from there to pass the time (&quick=1 in its address), goes on searching in a corner of
// the screen. And once both players accept, the online match's own page (also with &quick=1) shows
// its waiting room as one for two strangers, and searches again if the other never comes.
//
// It loads after the page's own script, and uses its mapLabel, storage, countCarry and
// what it has for factions: factionNames, factionKey, myFaction, showMyFaction and
// syncChoices.
// data/site.toml's [quick_match] switches it all on; while that is off the site leaves this file out.

(() => {
  const options = new URLSearchParams(location.search);
  const inMatch = playing && options.has('quick');
  const waitingRoom = inMatch && options.has('online');
  const SEAT = 'calculus-belli-online-seat';
  // This player's name against strangers: the server's, two words from its lists (server/src/names.ts).
  const NAME = 'calculus-belli-quick-name';
  // The game needs a mouse and keyboard, as the home page's buttons know too.
  const noMouse = matchMedia('(hover: none) and (pointer: coarse)').matches && !matchMedia('(any-pointer: fine)').matches;
  const at = (id) => document.getElementById(id);
  const make = (tag, properties = {}, ...inside) => {
    const made = Object.assign(document.createElement(tag), properties);
    made.append(...inside);
    return made;
  };

  // The online match itself: both seats are taken, so there is nobody to invite.
  if (waitingRoom) {
    const show = window.simOnlineLobby;
    let shown = false;
    window.simOnlineLobby = (text) => {
      show(text);
      if (!text) {
        // It started, or it ended because the other player never came: then look for another.
        if (shown) fetch(`/api/matches/${options.get('join')}`).then((r) => r.json()).then((match) => { if (match.phase === 'ended') location.replace(countCarry('/#quick=again')); }).catch(() => {});
        return;
      }
      shown = true;
      const state = JSON.parse(text);
      const other = state.players.find((player) => player.slot !== state.slot);
      document.querySelector('.lobby .invite').hidden = true;
      at('lobby-ready').hidden = true;
      at('lobby-faction-field').hidden = true;
      at('lobby-leave').href = '/';
      for (const said of document.querySelectorAll('#lobby-seats .state')) if (said.textContent === 'Reconnecting') said.textContent = 'Loading';
      if (!state.reconnecting) at('lobby-about').textContent = !other?.connected ? `Waiting for ${other?.name ?? 'the other player'} to load the game. If they don't come, the search starts again.` : 'Everyone is here. The match starts in a moment.';
    };
    return;
  }
  if (playing && !inMatch) return;

  /** idle, searching, offered, accepted, found or stopped. */
  let state = 'idle';
  let socket = null;
  let since = 0;
  /** What to say besides: why the search stopped, or that the connection is being tried again. */
  let note = '';
  let offer = null;
  let tries = 0;
  let retry = 0;
  let sound = null;
  let title = '';
  /** What this player plays, by its id: theirs to change until they accept a match. */
  let faction = myFaction();

  const here = () => !playing && /^#quick\b/.test(location.hash);
  /** {name, words} as the server last gave them. */
  let named = (() => { try { return JSON.parse(storage.get(NAME)) ?? {}; } catch { return {}; } })();
  const search = () => ({ t: 'search', words: named.words, faction });
  const clock = (ms) => `${Math.floor(ms / 60_000)}:${String(Math.floor(ms / 1000) % 60).padStart(2, '0')}`;
  const say = (message) => { if (socket?.readyState === WebSocket.OPEN) socket.send(JSON.stringify(message)); };

  // Two rising notes. Browsers let a page play once its visitor has clicked or typed something on it.
  const wakeSound = () => {
    try {
      sound ??= new AudioContext();
      void sound.resume();
    } catch {}
  };
  const chime = () => {
    wakeSound();
    if (sound?.state === 'closed' || !sound) return;
    for (const [pitch, wait] of [[659, 0], [988, 0.16]]) {
      const note = sound.createOscillator();
      const level = sound.createGain();
      const start = sound.currentTime + 0.05 + wait;
      note.type = 'triangle';
      note.frequency.value = pitch;
      level.gain.setValueAtTime(0, start);
      level.gain.linearRampToValueAtTime(0.25, start + 0.02);
      level.gain.exponentialRampToValueAtTime(0.001, start + 0.7);
      note.connect(level).connect(sound.destination);
      note.start(start);
      note.stop(start + 0.75);
    }
  };

  // The offer, over whatever is on the screen, and the search in a corner while its own view is not
  // open. Neither takes the keyboard in a match: a key meant for the game must not answer the offer.
  const offerMap = make('p', { className: 'map' });
  const offerLeft = make('p', { className: 'left' });
  // An opponent can turn up before anyone has had time to pick, so the offer has a choice of its own.
  const offerFaction = make('select', { id: 'quick-offer-faction' }, ...Object.entries(factionNames).map(([value, textContent]) => make('option', { value, textContent })));
  const acceptButton = make('button', { type: 'button', className: 'button primary', textContent: 'Accept' });
  const declineButton = make('button', { type: 'button', className: 'button ghost', textContent: 'Decline' });
  const offerPanel = make('section', { className: 'quick-offer', hidden: true }, make('h2', { id: 'quick-offer-title', textContent: 'Opponent found' }), offerMap, make('p', { className: 'faction' }, make('label', { htmlFor: offerFaction.id, textContent: 'You play' }), offerFaction), offerLeft, make('div', { className: 'actions' }, acceptButton, declineButton));
  offerPanel.setAttribute('role', 'alertdialog');
  offerPanel.setAttribute('aria-labelledby', 'quick-offer-title');
  const offerRated = make('p', { className: 'left', textContent: 'This match is rated.' });
  offerMap.after(offerRated);
  const cornerText = make('span');
  const cornerAgain = make('button', { type: 'button', className: 'button ghost small', textContent: 'Search again' });
  const cornerStop = make('button', { type: 'button', className: 'button ghost small' });
  const corner = make('section', { className: 'quick-corner', hidden: true }, cornerText, cornerAgain, cornerStop);
  corner.setAttribute('aria-label', 'Quick Match');
  document.body.append(corner, offerPanel);

  // Who is signed in, where the site has accounts: then they go by their account's name.
  let account = false;
  const knowAccount = async () => {
    const about = at('quick-account');
    if (playing || !about) return;
    const me = await fetch('/api/account').then((r) => r.json()).catch(() => null);
    if (!me?.signed_in) return;
    account = true;
    named = { ...named, name: me.name };
    about.textContent = 'You are signed in, so this match goes in your history. It is rated if your opponent is signed in too. ';
    about.append(make('a', { href: 'ratings/', textContent: 'Your matches and name' }));
    draw();
  };

  const draw = () => {
    const busy = state === 'searching';
    const waited = clock(Date.now() - since);
    if (!playing) {
      at('quick-heading').textContent = busy ? 'Looking for an opponent' : state === 'stopped' ? 'Search stopped' : state === 'idle' ? 'Quick Match' : 'Opponent found';
      at('quick-time').textContent = busy ? waited : '';
      at('quick-bar').hidden = !busy;
      if (at('quick-note').textContent !== note) at('quick-note').textContent = note;
      at('quick-start').hidden = noMouse || (state !== 'stopped' && state !== 'idle');
      at('quick-start').textContent = state === 'stopped' ? 'Search again' : 'Find an opponent';
      at('quick-stop').hidden = !busy;
      at('quick-ai').hidden = !busy;
      const settled = state === 'accepted' || state === 'found';
      at('quick-name').textContent = named.name ?? 'You get one when you search';
      at('quick-rename').hidden = !named.name || account;
      at('quick-rename').disabled = !busy && state !== 'offered';
      if (at('quick-faction').disabled !== settled) {
        at('quick-faction').disabled = settled;
        syncChoices();
      }
    }
    corner.hidden = here() || !(busy || state === 'stopped');
    cornerText.textContent = busy ? note || `Looking for an opponent ${waited}` : note;
    cornerAgain.hidden = busy;
    cornerStop.textContent = busy ? 'Stop' : 'Close';
    const offered = state === 'offered' || state === 'accepted';
    offerPanel.hidden = !offered;
    if (offered) {
      const left = Math.max(0, Math.ceil((offer.until - Date.now()) / 1000));
      offerLeft.textContent = state === 'accepted' ? `Waiting for the other player to accept (${left})` : `${left} seconds to accept${playing ? '. This leaves the match you are in.' : ''}`;
      if (offerFaction.value !== faction) offerFaction.value = faction;
      offerFaction.disabled = state === 'accepted';
      acceptButton.hidden = declineButton.hidden = state === 'accepted';
      document.title = state === 'accepted' ? title : 'Opponent found!';
      if (state === 'offered' && !offer.reminded && left <= 15) {
        offer.reminded = true;
        chime();
      }
    }
  };
  const become = (next, saying = '') => {
    if ((state === 'offered' || state === 'accepted') && next !== 'accepted') document.title = title;
    state = next;
    note = saying;
    draw();
  };

  const end = () => {
    clearTimeout(retry);
    const old = socket;
    socket = null;
    old?.close();
  };
  const connect = () => {
    const mine = new WebSocket(`${location.origin.replace(/^http/, 'ws')}/api/quick`);
    socket = mine;
    mine.addEventListener('open', () => say(search()));
    mine.addEventListener('message', (event) => {
      if (mine === socket && event.data !== 'pong') heard(JSON.parse(event.data));
    });
    mine.addEventListener('close', async () => {
      if (mine !== socket) return;
      // The server restarts whenever the site is published, and connections drop. Try again, unless
      // the server says why not.
      become('searching', 'Connection lost. Trying again…');
      tries += 1;
      const answer = await fetch('/api/quick').catch(() => null);
      if (mine !== socket) return;
      if (answer?.status === 404) {
        end();
        return become('stopped', 'Quick Match is closed for now.');
      }
      // Full for the day (server/src/full.ts), or refused by Cloudflare before the server was asked.
      if (answer?.status === 429 || answer?.status === 503) {
        const said = await answer.json().catch(() => null);
        if (mine !== socket) return;
        end();
        const why = typeof said?.error === 'string' ? said.error : 'online play is full for now. You can still play against the AI';
        return become('stopped', `${why[0].toUpperCase()}${why.slice(1)}.`);
      }
      // Not all at the same moment: everyone who searches loses their connection when the site is published.
      retry = setTimeout(connect, Math.min(1000 * 2 ** tries, 60_000) * (0.5 + Math.random() / 2));
    });
  };
  const heard = (message) => {
    switch (message.t) {
      case 'name':
        account = !message.words;
        // An account's name is not this browser's to keep for when they have signed out.
        named = { name: message.name, words: message.words ?? named.words };
        if (!account) storage.set(NAME, JSON.stringify(named));
        return draw();
      case 'searching':
        note = message.again ? 'The other player did not accept. Still looking.' : tries > 0 ? '' : note;
        tries = 0;
        return become('searching', note);
      case 'offer':
        if (state !== 'offered') title = document.title;
        offer = { until: Date.now() + message.seconds * 1000 };
        offerMap.textContent = `1v1 on ${mapLabel(message.map)}`;
        offerRated.hidden = !message.rated;
        become('offered');
        chime();
        window.simCount?.('quick', 'offer');
        if (here()) acceptButton.focus();
        return;
      case 'found': {
        end();
        become('found', 'Opening the match…');
        window.simCount?.('quick', 'found');
        // Where the game looks for its seat (src/app/online.rs). This tab's own comes first, so that
        // two windows of one browser can play each other.
        const seat = JSON.stringify({ server: location.origin, match_id: message.match_id, token: message.token });
        try { sessionStorage.setItem(SEAT, seat); } catch {}
        storage.set(SEAT, seat);
        // Leaving a match against the AI for this one was the player's choice: do not ask again.
        addEventListener('beforeunload', (event) => event.stopImmediatePropagation(), { capture: true });
        const params = new URLSearchParams({ online: location.origin, join: message.match_id, name: named.name ?? '', quick: '1', ready: '1' });
        location.assign(countCarry(`/?${params}`));
        return;
      }
      case 'stopped':
        end();
        become('stopped', message.message);
    }
  };

  const start = (saying = '') => {
    if (noMouse) return become('idle', 'You need a mouse and keyboard to play. Open this page on a computer.');
    if (state !== 'idle' && state !== 'stopped') return;
    end();
    since = Date.now();
    tries = 0;
    become('searching', saying);
    window.simCount?.('quick', 'search');
    connect();
  };
  const stop = () => {
    end();
    become('idle');
    // A reload, or the next match against the AI, does not start it again.
    if (playing) {
      const address = new URL(location.href);
      address.searchParams.delete('quick');
      history.replaceState(history.state, '', address.href);
    }
  };

  const pick = (picked) => {
    faction = picked;
    storage.set(factionKey, faction);
    showMyFaction();
    if (state === 'searching' || state === 'offered') say(search());
  };
  offerFaction.addEventListener('change', () => pick(offerFaction.value));
  acceptButton.addEventListener('click', () => {
    say({ t: 'accept' });
    become('accepted');
  });
  declineButton.addEventListener('click', () => say({ t: 'decline' }));
  cornerAgain.addEventListener('click', () => start());
  cornerStop.addEventListener('click', stop);
  setInterval(draw, 1000);
  setInterval(() => { if (socket?.readyState === WebSocket.OPEN) socket.send('ping'); }, 25_000);
  addEventListener('pointerdown', wakeSound, { once: true, capture: true });
  // Kept by the browser and come back to: its connection is gone.
  addEventListener('pageshow', (event) => { if (event.persisted && state !== 'stopped') { end(); become('idle'); arrive(); } });

  const arrive = () => {
    if (!here()) return draw();
    const again = location.hash === '#quick=again';
    if (again) history.replaceState(history.state, '', '#quick');
    start(again ? 'The other player did not arrive. Looking for someone else.' : '');
    draw();
  };
  if (playing) {
    start();
    return;
  }
  at('quick-start').addEventListener('click', () => start());
  at('quick-stop').addEventListener('click', stop);
  at('quick-rename').addEventListener('click', () => say({ t: 'rename' }));
  at('quick-faction').addEventListener('change', () => pick(at('quick-faction').value));
  // The AI to play meanwhile: the last match set up here again, or a first one with its guide.
  const last = (() => { try { return JSON.parse(storage.get(lastMatchKey) || 'null')?.query; } catch { return null; } })();
  at('quick-ai').addEventListener('click', (event) => {
    event.preventDefault();
    location.assign(countCarry(`${typeof last === 'string' && last.startsWith('?') ? last : `?map=skirmish&teams=1v1&ai=beginner&guide=on${faction === 'garrison' ? '' : `&factions=${faction},garrison`}`}&quick=1`));
  });
  addEventListener('hashchange', arrive);
  knowAccount();
  arrive();
})();
