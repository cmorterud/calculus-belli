// The lobby: one screen to set up any match. Each seat is this player's, an AI's with a level, a
// strategy and a faction of its own, or a friend's, online.
//
// It runs in two places. On its own page (#lobby) the match is only in this browser, and Start opens
// it against the AIs (?seats=, src/seats.rs). Giving a seat to a friend opens the game's online page
// (?online=&host&lobby), where the same screen shows over the loading page while friends arrive by the
// invite link. There the relay has the match (server/src/match.ts, `setUp` and `move`): what is
// changed here goes to it as messages (`simLobbySend`, which src/app/online.rs sends on), and what is
// shown is what it says back (`simOnlineLobby`). docs/online-play.md tells the whole story.
//
// It loads after the page's own script, and uses its map picker, rules and graphics fields, and
// its mapNames, kindNames, readMapFile, storage, countCarry, factionNames and the like.
// data/site.toml's [lobby] says whether the site's Play links open it.

(() => {
  const options = new URLSearchParams(location.search);
  const online = playing && options.has('online');
  if (playing && !online) return;

  /** The match as last set up here, for next time. */
  const KEPT = 'calculus-belli-lobby';
  /** The match being opened online, until the relay has it. */
  const OPENING = 'calculus-belli-lobby-opening';
  const LEVELS = [...document.getElementById('ai').options].map((o) => [o.value, `${o.textContent} AI`]);
  const STRATEGIES = [...document.getElementById('strategy').options].map((o) => [o.value, o.textContent]);
  const FACTIONS = Object.entries(factionNames);
  const FIRST_AI = { level: 'easy', strategy: 'balanced' };
  const at = (id) => document.getElementById(id);
  const make = (tag, properties = {}, ...inside) => {
    const made = Object.assign(document.createElement(tag), properties);
    made.append(...inside);
    return made;
  };
  const setText = (element, text) => { if (element.textContent !== text) element.textContent = text; };
  const plural = (n, one, many) => (n === 1 ? one : many.replace('#', n));

  /**
   * The match: `map` as the replay format has it (MapRef), `per` players a side, and a seat for each,
   * Blue's first: {person, faction} for a player, {computer, faction} for an AI, null for a free one.
   */
  let room = { map: 'Skirmish', per: 1, fog: true, seed: '', me: 0, seats: [] };
  /** What the relay last said, once it has said anything, and what is waited for before showing it. */
  let net = null;
  let opening = null;
  let changedByOthers = false;

  const you = () => ({ person: { name: 'You' }, faction: myFaction() });
  const ai = (like) => ({ computer: { ...(like?.computer ?? FIRST_AI) }, faction: like?.faction ?? 'garrison' });
  const isHost = () => (online ? !!net?.players.find((p) => p.slot === net.slot)?.host : true);
  const send = (message) => window.simLobbySend.push(JSON.stringify(message));

  // Maps. The picker is the setup form's; a map is known here by its MapRef.
  const radioOf = (map) => document.querySelector(`input[name="map"][value="${map === 'Skirmish' ? 'skirmish' : map.Bundled ? CSS.escape(map.Bundled.name) : map.Generated ? 'generate' : 'file'}"]`);
  const holds = (most) => [1, 2, 3, 4].filter((per) => per * 2 <= most && (per !== 3 || most === 6));
  /** What a map is called, says of itself and looks like, and how many a side it has starts for. */
  const aboutMap = (map) => {
    const card = radioOf(map)?.closest('.map');
    const picture = card?.querySelector('img').getAttribute('src') ?? 'maps/generate.png';
    if (map.Generated) {
      const { kind, size_km, players } = map.Generated.choices;
      return { name: `${kindNames[kind] ?? 'Generated map'}, ${size_km} km`, facts: `Generated, up to ${players} players`, picture, sizes: holds(players) };
    }
    if (map.Custom) {
      const file = readMapFile(map.Custom.toml);
      return { name: file.name, facts: `A map file, up to ${file.players} players`, picture, sizes: holds(file.players) };
    }
    return { name: card?.querySelector('strong').textContent ?? 'A map', facts: card?.querySelector('.facts').textContent ?? '', picture, sizes: (card?.querySelector('input').dataset.teams ?? '1v1').split(' ').map((teams) => Number(teams[0])) };
  };
  const pickedMap = () => {
    const value = chosenMap().value;
    if (value === 'skirmish') return 'Skirmish';
    if (value === 'file') return storedMapFile() ? { Custom: { toml: storedMapFile() } } : null;
    if (value !== 'generate') return { Bundled: { name: value } };
    const get = (id) => at(id).value;
    return { Generated: { choices: { kind: get('kind'), size_km: Number(get('size')), players: Number(get('map-players')), resources: get('resources'), reclaim: get('reclaim'), terrain: get('terrain'), water: get('kind') === 'passes' ? null : get('water'), seed: Number(get('mapseed')) || 1 } } };
  };
  const showInPicker = (map) => {
    const radio = radioOf(map);
    if (radio) radio.checked = true;
    if (map.Custom && storedMapFile() !== map.Custom.toml) {
      storage.set(mapFileKey, map.Custom.toml);
      showMapFile();
    }
    if (map.Generated) {
      const c = map.Generated.choices;
      for (const [id, value] of Object.entries({ kind: c.kind, size: c.size_km, 'map-players': c.players, resources: c.resources, reclaim: c.reclaim, terrain: c.terrain, water: c.water, mapseed: c.seed })) if (value !== null && value !== undefined) at(id).value = String(value);
    }
    syncAll();
  };
  /** The map as the game's address has it. */
  const mapParams = (map) => {
    if (map === 'Skirmish') return { map: 'skirmish' };
    if (map.Bundled) return { map: map.Bundled.name };
    if (map.Custom) return { map: 'file' };
    const c = map.Generated.choices;
    return { map: 'generate', kind: c.kind, size: c.size_km, players: c.players, resources: c.resources, reclaim: c.reclaim, terrain: c.terrain, ...(c.water ? { water: c.water } : {}), mapseed: c.seed };
  };
  const nearestSize = (sizes, per) => (sizes.includes(per) ? per : Math.max(...sizes.filter((size) => size < per), sizes[0]));

  // Changes. Alone they change the match here; online they are asked of the relay.
  const changed = () => {
    if (!online) storage.set(KEPT, JSON.stringify(room));
    draw();
  };
  /** The match with another number of players a side: everyone keeps their side and place on it. */
  const resized = (per) => {
    const { seats, per: before } = room;
    const like = [...seats].reverse().find((seat) => seat?.computer);
    const next = Array.from({ length: per * 2 }, (_, slot) => {
      const place = slot % per;
      return (place < before ? seats[slot < per ? place : before + place] : undefined) ?? ai(like);
    });
    let me = next.findIndex((seat) => seat.person);
    if (me < 0) {
      me = room.me < before ? 0 : per;
      next[me] = seats[room.me];
    }
    return { ...room, per, seats: next, me };
  };
  const setSize = (per) => {
    if (online) return send({ t: 'setup', per_team: per });
    room = resized(per);
    changed();
  };
  const take = (slot) => {
    changedByOthers = false;
    if (online) return send({ t: 'move', slot });
    const seats = [...room.seats];
    [seats[slot], seats[room.me]] = [seats[room.me], seats[slot]];
    room = { ...room, seats, me: slot };
    changed();
  };
  const setAi = (slot, computer, faction) => {
    if (online) return send({ t: 'setup', seats: [{ slot, computer, faction }] });
    room.seats[slot] = { computer, faction };
    changed();
  };
  const openSeat = (slot) => {
    if (online) return send({ t: 'setup', seats: [{ slot, computer: null }] });
    room.seats[slot] = null;
    goOnline();
  };
  const setMyFaction = (faction) => {
    storage.set(factionKey, faction);
    showMyFaction();
    if (online) {
      send({ t: 'faction', faction });
      // For a reload that finds the seat given up.
      const address = new URL(location.href);
      address.searchParams.set('faction', faction);
      history.replaceState(history.state, '', address.href);
      return;
    }
    room.seats[room.me].faction = faction;
    changed();
  };

  // Starting.
  const matchParams = () => {
    if (room.map.Custom) storage.set(mapFileKey, room.map.Custom.toml);
    const params = new URLSearchParams({ ...mapParams(room.map), teams: `${room.per}v${room.per}`, fog: room.fog ? 'on' : 'off' });
    if (room.seed !== '') params.set('seed', room.seed);
    for (const id of ['quality', 'bloom', 'entrance']) if (at(id).value) params.set(id, at(id).value);
    return params;
  };
  const startAlone = () => {
    const params = matchParams();
    params.set('seats', room.seats.map((seat) => (seat.computer ? `${seat.faction}.${seat.computer.level}.${seat.computer.strategy}` : seat.faction)).join(','));
    const query = `?${params.toString().replaceAll('%2C', ',')}`;
    const levels = new Set(room.seats.filter((seat) => seat.computer).map((seat) => nameOf(LEVELS, seat.computer.level)));
    storage.set(lastMatchKey, JSON.stringify({ query, text: `${aboutMap(room.map).name}, ${room.per}v${room.per}, ${levels.size === 1 ? [...levels][0] : 'several AIs'}` }));
    location.assign(countCarry(location.pathname + query));
  };
  /** Opens the match online: the game's page makes it on the relay and shows this screen again. */
  const goOnline = () => {
    const name = at('room-name').value.trim() || 'Commander';
    storage.set(nameKey, name);
    try { sessionStorage.setItem(OPENING, JSON.stringify(room)); } catch {}
    const params = new URLSearchParams({ online: location.origin, host: '', lobby: '' });
    for (const [key, value] of matchParams()) params.set(key, value);
    params.set('name', name);
    params.set('faction', room.seats[room.me].faction);
    location.assign(countCarry(`${location.pathname}?${params}`).replace('host=&lobby=&', 'host&lobby&'));
  };
  const inviteFriend = () => {
    // A seat on your own side comes first, to play together.
    const mine = room.me < room.per;
    const slots = room.seats.map((seat, slot) => slot).filter((slot) => room.seats[slot]?.computer);
    openSeat(slots.find((slot) => slot < room.per === mine) ?? slots[0]);
  };

  // The rows, one for each seat, made once and then changed in place, so that what the keyboard is on
  // stays there when a friend arrives.
  const nameOf = (list, value) => list.find(([key]) => key === value)?.[1] ?? value;
  const select = (choices) => make('select', {}, ...choices.map(([value, textContent]) => make('option', { value, textContent })));
  const rows = Array.from({ length: 8 }, (_, slot) => {
    const row = { item: make('li'), who: make('span', { className: 'who' }), pick: select([...LEVELS, ['open', 'A friend (open seat)']]), tag: make('span', { className: 'tag' }), plays: make('span', { className: 'plays' }), strategy: select(STRATEGIES), faction: select(FACTIONS), take: make('button', { type: 'button', className: 'button ghost small take', textContent: 'Take this seat' }) };
    row.sitting = make('option', { value: 'person', hidden: true });
    row.pick.prepend(row.sitting);
    row.item.append(row.who, row.pick, row.tag, row.take, row.plays, row.strategy, row.faction);
    row.pick.addEventListener('change', () => {
      const seat = room.seats[slot];
      const picked = row.pick.value;
      if (seat?.person && !confirm(`Take ${seat.person.name} out of the match?`)) return draw();
      if (picked === 'open') openSeat(slot);
      else setAi(slot, { level: picked, strategy: seat?.computer?.strategy ?? FIRST_AI.strategy }, seat?.computer ? seat.faction : 'garrison');
    });
    row.strategy.addEventListener('change', () => setAi(slot, { ...room.seats[slot].computer, strategy: row.strategy.value }, room.seats[slot].faction));
    row.faction.addEventListener('change', () => {
      if (slot === room.me) setMyFaction(row.faction.value);
      else setAi(slot, room.seats[slot].computer, row.faction.value);
    });
    row.take.addEventListener('click', () => {
      take(slot);
      row.faction.focus();
    });
    return row;
  });
  const drawSeat = (row, slot) => {
    const seat = room.seats[slot];
    const mine = slot === room.me && !!seat?.person;
    const host = isHost() && !opening;
    const place = `${slot < room.per ? 'Blue' : 'Red'} seat ${slot % room.per + 1}`;
    const { person, computer } = seat ?? {};
    const mayPick = host && !mine;
    row.item.className = mine ? 'mine' : seat ? '' : 'open';
    row.item.setAttribute('aria-label', place);
    row.who.hidden = mayPick;
    setText(row.who, mine ? (online ? `${person.name} (you)` : 'You') : person ? person.name : computer ? nameOf(LEVELS, computer.level) : 'Open seat');
    row.pick.hidden = !mayPick;
    row.pick.setAttribute('aria-label', `${place}: who plays`);
    row.sitting.hidden = !person;
    setText(row.sitting, person?.name ?? '');
    row.pick.value = person ? 'person' : computer ? computer.level : 'open';
    const state = !online || opening || computer ? '' : !seat ? 'Waiting for a player' : !person.connected ? 'Reconnecting' : person.ready ? 'Ready' : person.host ? 'Host' : 'Not ready';
    setText(row.tag, state);
    row.tag.className = `tag${state === 'Ready' ? ' ready' : ''}`;
    row.take.hidden = !!person || !!opening;
    row.take.setAttribute('aria-label', `Take this seat: ${place}`);
    row.tag.hidden = !state || (!row.take.hidden && mayPick);
    row.take.className = `button ghost small take${!row.tag.hidden && !mayPick ? ' all' : ''}`;
    row.strategy.hidden = !(mayPick && computer);
    row.strategy.setAttribute('aria-label', `${place}: the AI's strategy`);
    if (computer) row.strategy.value = computer.strategy;
    row.faction.hidden = !(mine || (mayPick && computer));
    row.faction.className = mine ? 'all' : '';
    row.faction.setAttribute('aria-label', mine ? 'Your faction' : `${place}: the AI's faction`);
    if (seat) row.faction.value = seat.faction;
    // Settled while they are ready, so that nobody switches as the match starts.
    row.faction.disabled = !!opening || (mine && online && !!person.ready);
    row.plays.hidden = !row.faction.hidden;
    setText(row.plays, !seat ? (net ? 'Send the invite link to fill it.' : '') : `${computer ? `${nameOf(STRATEGIES, computer.strategy)}, ` : ''}${nameOf(FACTIONS, seat.faction)}`);
  };

  // How many a side.
  const sizes = [1, 2, 3, 4].map((per) => {
    const radio = make('input', { type: 'radio', name: 'room-size', value: String(per) });
    radio.addEventListener('change', () => setSize(per));
    at('room-size').append(make('label', {}, radio, `${per}v${per}`));
    return radio;
  });

  let shownPlaces = 0;
  const draw = () => {
    const about = aboutMap(room.map);
    const host = isHost() && !opening;
    const people = room.seats.filter((seat) => seat?.person);
    const others = people.filter((seat) => seat !== room.seats[room.me]);
    const open = room.seats.filter((seat) => !seat).length;
    const me = room.seats[room.me];
    const hostName = people.find((seat) => seat.person.host)?.person.name;

    setText(at('room-heading'), !online || opening ? 'Set up a match' : host ? 'Your match' : `${hostName ?? 'A friend'}'s match`);
    setText(at('room-about'), !online ? 'Choose who plays each seat, then start. Give a seat to a friend to play online together.'
      : opening ? 'Opening your match online…'
      : net.reconnecting ? 'The connection was lost. Reconnecting…'
      : host ? 'Send the invite link to your friends. You can still change everything until the match starts.'
      : 'Take the seat you want, pick your faction, and say when you are ready.');

    for (const radio of sizes) {
      const per = Number(radio.value);
      radio.checked = per === room.per;
      radio.disabled = !host || !about.sizes.includes(per) || people.length > per * 2;
    }
    setText(at('room-size-hint'), about.sizes.length > 1 ? `${about.name} has room for up to ${Math.max(...about.sizes) * 2}.` : `${about.name} has room for 2.`);
    if (shownPlaces !== room.per) {
      shownPlaces = room.per;
      at('room-seats-blue').replaceChildren(...rows.slice(0, room.per).map((row) => row.item));
      at('room-seats-red').replaceChildren(...rows.slice(room.per, room.per * 2).map((row) => row.item));
    }
    rows.slice(0, room.per * 2).forEach(drawSeat);

    setText(at('room-map-name'), about.name);
    setText(at('room-map-facts'), about.facts + (online && !host && !room.fog ? '. No fog of war' : ''));
    if (at('room-map-picture').getAttribute('src') !== about.picture) at('room-map-picture').src = about.picture;
    at('room-map-change').hidden = !host;
    at('rules-fold').hidden = !host;
    at('graphics-fold').hidden = online;

    // Start is the host's word that they are ready: the match begins once everyone has given theirs.
    const start = at('room-start');
    const ready = online && !!me?.person?.ready;
    const waiting = others.filter((seat) => !seat.person.ready || !seat.person.connected);
    setText(start, ready ? 'Wait' : host || !online || opening ? 'Start match' : "I'm ready");
    start.className = `button big ${ready ? 'ghost' : 'primary'}`;
    start.disabled = !!opening || !!net?.reconnecting || (host && !ready && (open > 0 || waiting.length > 0));
    const names = waiting.map((seat) => seat.person.name).join(' and ');
    setText(at('room-status'), !online || opening ? ''
      : open > 0 ? `${plural(open, 'A seat is', '# seats are')} open. ${host ? `Send the invite link, or give ${open === 1 ? 'it' : 'them'} to an AI.` : 'The match starts once every seat is taken.'}`
      : net.countdown ? 'Everyone is ready.'
      : host && waiting.length ? `Waiting for ${names} to be ready.`
      : ready ? `Waiting for ${waiting.length ? names : 'everyone'}.`
      : changedByOthers ? 'The match changed. Say again when you are ready.'
      : host ? 'Everyone is ready. Start when you like.' : `The match starts once you and ${others.length > 1 ? 'everyone else are' : `${hostName ?? 'your friend'} are`} ready.`);

    at('room-name-field').hidden = at('room-invite').hidden = online;
    at('room-link-field').hidden = !net;
    setText(at('room-friends-heading'), online ? 'Invite friends' : 'Play with friends');
    setText(at('room-friends-about'), !online ? (room.per === 1 ? 'Play against a friend online. For a friend on your own side against the AI, choose 2v2 or larger first.' : 'Open a seat, send your friend the link, and play together against the AIs, or against each other.')
      : open > 0 || !net ? 'Whoever opens this link takes an open seat.' : `Every seat is taken.${host ? ' Open one to invite someone else.' : ''}`);
    const leave = at('room-leave');
    leave.hidden = !online;
    leave.textContent = host && others.length === 0 ? 'Play alone instead' : 'Leave';
  };

  // The map picker, in a dialog.
  const maps = at('room-maps');
  let mapBefore = null;
  at('room-map-change').addEventListener('click', () => {
    mapBefore = room.map;
    showInPicker(room.map);
    setText(at('room-maps-note'), '');
    maps.showModal();
  });
  at('room-maps-done').addEventListener('click', () => {
    const map = pickedMap();
    if (!map) return setText(at('room-maps-note'), 'Pick a map file first.');
    const about = aboutMap(map);
    const people = room.seats.filter((seat) => seat?.person).length;
    if (people > Math.max(...about.sizes) * 2) return setText(at('room-maps-note'), `${about.name} has room for ${Math.max(...about.sizes) * 2}, and there are ${people} of you.`);
    mapBefore = null;
    maps.close();
    if (JSON.stringify(map) === JSON.stringify(room.map)) return;
    // Enough seats for everyone here, on a map that may hold fewer sizes.
    const per = about.sizes.find((size) => size >= nearestSize(about.sizes, room.per) && size * 2 >= people);
    if (online) return send({ t: 'setup', map, ...(per === room.per ? {} : { per_team: per }) });
    room.map = map;
    if (per !== room.per) room = resized(per);
    changed();
  });
  // Closed with Esc: as it was.
  maps.addEventListener('close', () => { if (mapBefore) showInPicker(mapBefore); });

  at('room-start').addEventListener('click', () => {
    if (!online) return startAlone();
    changedByOthers = false;
    send({ t: 'ready', ready: !room.seats[room.me]?.person?.ready });
  });
  at('room-invite').addEventListener('click', inviteFriend);
  at('room-copy').addEventListener('click', async () => {
    const button = at('room-copy');
    if (await copyLink(at('room-link').value)) {
      button.textContent = 'Copied';
      setTimeout(() => { button.textContent = 'Copy invite link'; }, 2000);
    } else {
      at('room-link').select();
    }
  });
  at('room-leave').addEventListener('click', () => {
    // What was set up here waits on the lobby's page, with AIs in the seats left open.
    if (isHost() && room.seats.some((seat, slot) => seat?.person && slot === room.me)) storage.set(KEPT, JSON.stringify(room));
  });
  const readRules = () => {
    const fog = at('fog').value === 'on';
    const seed = at('seed').value.trim();
    if (online) {
      if (fog !== room.fog) send({ t: 'setup', fog });
      if (/^\d+$/.test(seed) && seed !== room.seed) send({ t: 'setup', seed: Number(seed) });
      return;
    }
    Object.assign(room, { fog, seed: /^\d*$/.test(seed) ? seed : '' });
    changed();
  };
  const showRules = () => {
    at('fog').value = room.fog ? 'on' : 'off';
    if (document.activeElement !== at('seed')) at('seed').value = room.seed;
    syncAll();
  };

  // The setup form's own parts, borrowed while this screen shows and given back after.
  const borrowed = [['map-step', 'room-maps-body'], ['rules-fold', 'room-folds'], ['graphics-fold', 'room-folds'], ['saves', 'room-saves']].map(([id, to]) => ({ part: at(id), to: at(to), home: document.createComment(id) }));
  const borrow = () => {
    for (const { part, to, home } of borrowed) {
      if (part.parentNode === to) continue;
      part.before(home);
      to.append(part);
    }
  };
  const giveBack = () => {
    for (const { part, home } of borrowed) if (home.parentNode) home.replaceWith(part);
    at('rules-fold').hidden = at('graphics-fold').hidden = false;
  };
  // Outside the form, its listeners do not hear them.
  const screen = at('match-lobby');
  screen.addEventListener('change', (event) => {
    if (!event.target.closest('#map-step, #rules-fold, #graphics-fold')) return;
    syncAll();
    if (event.target.closest('#rules-fold')) readRules();
  });
  screen.addEventListener('input', (event) => { if (event.target.closest('#map-step, #rules-fold, #graphics-fold')) syncSummary(); });

  /** A match kept as text, if it still makes sense: a map this game has, and a seat for each place. */
  const readKept = (text) => {
    try {
      const kept = JSON.parse(text);
      const seats = kept.seats.map((seat, slot) => (slot === kept.me ? you() : seat?.computer && LEVELS.some(([level]) => level === seat.computer.level) && STRATEGIES.some(([id]) => id === seat.computer.strategy) && seat.faction in factionNames ? { computer: seat.computer, faction: seat.faction } : null));
      if (!radioOf(kept.map) || !aboutMap(kept.map).sizes.includes(kept.per) || seats.length !== kept.per * 2 || !seats[kept.me]) return null;
      return { map: kept.map, per: kept.per, fog: kept.fog !== false, seed: /^\d*$/.test(kept.seed) ? String(kept.seed) : '', me: kept.me, seats };
    } catch {
      return null;
    }
  };

  if (!online) {
    room.seats = [you(), ai()];
    room = readKept(storage.get(KEPT)) ?? room;
    room.seats = room.seats.map((seat) => seat ?? ai());
    const arrive = () => {
      const [asked, argument] = decodeURIComponent(location.hash.slice(1)).split('=');
      if (asked !== 'lobby' && !(asked === 'play' && lobbyOn)) return giveBack();
      borrow();
      room.seats[room.me].faction = myFaction();
      at('room-name').value ||= storage.get(nameKey) || '';
      const radio = argument && document.querySelector(`input[name="map"][value="${CSS.escape(argument)}"]`);
      if (radio) {
        radio.checked = true;
        syncAll();
        const map = pickedMap();
        if (map) {
          room.map = map;
          const per = nearestSize(aboutMap(map).sizes, room.per);
          if (per !== room.per) room = resized(per);
        }
      }
      showInPicker(room.map);
      showRules();
      draw();
      if (argument === 'online') at('room-invite').scrollIntoView({ block: 'center' });
    };
    addEventListener('hashchange', arrive);
    arrive();
    return;
  }

  // Online, over the loading page: the game calls simOnlineLobby with how the match stands. One that
  // was not set up in the lobby keeps the page's own waiting room.
  const layer = at('room-layer');
  const waitingRoom = window.simOnlineLobby;
  window.simLobbySend = [];
  let countdown = 0;
  const drawCountdown = (seconds) => {
    clearInterval(countdown);
    let left = seconds;
    const say = () => setText(at('room-countdown'), !seconds ? '' : left > 0 ? `Starting in ${left}…` : 'Starting…');
    say();
    if (seconds) countdown = setInterval(() => { left -= 1; say(); if (left <= 0) clearInterval(countdown); }, 1000);
  };
  const open = () => {
    if (!layer.hidden) return;
    borrow();
    at('saves').hidden = true;
    layer.append(screen);
    layer.hidden = false;
  };
  window.simOnlineLobby = (text) => {
    const state = text && JSON.parse(text);
    if (!state?.settings?.lobby) {
      layer.hidden = true;
      if (maps.open) maps.close();
      clearInterval(countdown);
      return waitingRoom(text);
    }
    // The seats asked for on the way here are not there yet: a moment more.
    if (opening && Date.now() < opening.until && state.players.filter((p) => p.computer).length < opening.ais) return;
    if (opening) {
      opening = null;
      try { sessionStorage.removeItem(OPENING); } catch {}
      window.simCount?.('invite');
    }
    const before = net?.players.find((p) => p.slot === net.slot);
    const now = state.players.find((p) => p.slot === state.slot);
    if (before?.ready && !now?.ready) changedByOthers = true;
    if (now?.ready) changedByOthers = false;
    net = state;
    const { map, per_team, fog, seed } = state.settings;
    room = { map, per: per_team, fog, seed: String(seed), me: state.slot, seats: Array.from({ length: per_team * 2 }, (_, slot) => {
      const player = state.players.find((p) => p.slot === slot);
      if (!player) return null;
      return player.computer ? { computer: player.computer, faction: player.faction } : { person: player, faction: player.faction };
    }) };
    open();
    at('room-link').value = state.invite;
    drawCountdown(state.countdown);
    if (isHost()) showRules();
    draw();
  };
  // Straight from setting it up: the same screen at once, while the game loads and opens the match.
  const asked = options.has('host') && options.has('lobby') && readKept((() => { try { return sessionStorage.getItem(OPENING); } catch { return null; } })());
  if (asked) {
    room = asked;
    opening = { until: Date.now() + 60_000, ais: room.seats.filter((seat) => seat?.computer).length };
    // The relay seats whoever opens the match first.
    if (room.me !== 0) send({ t: 'move', slot: room.me });
    send({ t: 'setup', seats: room.seats.flatMap((seat, slot) => (slot === room.me ? [] : [{ slot, computer: seat?.computer ?? null, faction: seat?.faction }])) });
    open();
    draw();
  }
})();
