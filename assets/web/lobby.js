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
   * `starts` has the number of each seat's start on the map, or is null for the map's usual ones.
   */
  let room = { map: 'Skirmish', per: 1, fog: true, seed: '', me: 0, seats: [], starts: null };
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
  /** What a map is called, says of itself and looks like, and how many a side it has starts for. */
  const aboutMap = (map) => {
    const card = radioOf(map)?.closest('.map');
    const picture = card?.querySelector('img').getAttribute('src') ?? 'maps/generate.png';
    if (map.Generated) {
      const { kind, size_km, players } = map.Generated.choices;
      return { name: `${kindNames[kind] ?? 'Generated map'}, ${size_km} km`, facts: `Generated, up to ${players} players`, picture, sizes: sizesFor(players) };
    }
    if (map.Custom) {
      const file = readMapFile(map.Custom.toml);
      // One made here has its picture; a friend's, or one from a file, has none to show.
      const mine = window.simMaps.all().find((entry) => entry.toml === map.Custom.toml && entry.picture);
      return { name: file.name, facts: `${mine ? 'Your own map' : 'A map file'}, up to ${file.players} players`, picture: mine?.picture ?? picture, sizes: file.sizes, seen: !!mine };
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

  // Starts. Which ones a map has, and which it uses for each size, is in map-starts.js, by the map's
  // name or, for a generated one, by what moves them. A map file of the player's own says it itself.
  const generatedStarts = ({ kind, size_km, players, water }) => window.mapStarts?.[`${kind}.${size_km}.${players}${kind === 'central_lake' && water === 'lots' ? '.lots' : ''}`];
  /** The starts of a hand-shaped map file, numbered as the game does (`MapSource::every_start`). */
  const shapedStarts = (toml, size_km) => {
    const text = toml.replace(/#.*$/gm, '');
    const start = text.match(/^\s*start\s*=\s*(\[[\s\d,]*\])/m)?.[1];
    const teams = text.match(/^\s*teams\s*=\s*(\[[\s\d[\],]*\])\s*$/m)?.[1] ?? '[]';
    const list = (written) => JSON.parse(written.replace(/,(\s*\])/g, '$1'));
    const cells = (size_km * 1024) / 20;
    const sides = [[list(start)], ...list(teams)].map((side) => {
      const mine = side.map((point) => point.map((units) => Math.min(Math.floor(units / 20), cells - 1)));
      return [...mine, ...mine.map(([x, y]) => [cells - 1 - x, cells - 1 - y])];
    });
    const every = [...new Map(sides.flat().map((cell) => [String(cell), cell])).values()].sort((a, b) => b[1] - a[1] || a[0] - b[0]);
    const share = (cell) => Math.round(((cell + 0.5) / cells) * 1000);
    return {
      at: every.map(([x, y]) => [share(x), 1000 - share(y)]),
      usual: Object.fromEntries(sides.map((side) => [side.length / 2, side.map((cell) => every.findIndex((other) => String(other) === String(cell)) + 1)])),
    };
  };
  /** A map's starts: `at`, where each is, and `usual`, each seat's for each size. Null if unknown. */
  const startsOn = (map) => {
    if (map === 'Skirmish') return window.mapStarts?.skirmish ?? null;
    if (map.Bundled) return window.mapStarts?.[map.Bundled.name] ?? null;
    if (map.Generated) return generatedStarts(map.Generated.choices) ?? null;
    try {
      const { toml } = map.Custom;
      const { kind, size, players } = readMapFile(toml);
      return (kind === 'shaped' ? shapedStarts(toml, Number(size)) : generatedStarts({ kind, size_km: size, players, water: toml.match(/^\s*water\s*=\s*"(\w+)"/m)?.[1] })) ?? null;
    } catch {
      return null;
    }
  };
  /** The number of each seat's start, or none where the map's are unknown. */
  const startsNow = () => room.starts ?? startsOn(room.map)?.usual[room.per] ?? [];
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
    return { ...room, per, seats: next, me, starts: null };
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
  /** Gives a seat another start. Whoever had it gets that seat's. */
  const setStart = (slot, number) => {
    const before = startsNow();
    const starts = before.map((other, seat) => (seat === slot ? number : other === number ? before[slot] : other));
    const usual = String(starts) === String(startsOn(room.map).usual[room.per]);
    if (online) return send({ t: 'setup', starts: usual ? null : starts });
    room.starts = usual ? null : starts;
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
    if (room.starts) params.set('starts', room.starts.join(','));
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
  const rows = Array.from({ length: 12 }, (_, slot) => {
    const row = { item: make('li'), start: make('select', { className: 'at' }), who: make('span', { className: 'who' }), pick: Object.assign(select([...LEVELS, ['open', 'A friend (open seat)']]), { className: 'pick' }), tag: make('span', { className: 'tag' }), plays: make('span', { className: 'plays' }), strategy: select(STRATEGIES), faction: select(FACTIONS), take: make('button', { type: 'button', className: 'button ghost small take', textContent: 'Take this seat' }) };
    row.sitting = make('option', { value: 'person', hidden: true });
    row.pick.prepend(row.sitting);
    row.item.append(row.start, row.who, row.pick, row.tag, row.take, row.plays, row.strategy, row.faction);
    row.pick.addEventListener('change', () => {
      const seat = room.seats[slot];
      const picked = row.pick.value;
      if (seat?.person && !confirm(`Take ${seat.person.name} out of the match?`)) return draw();
      if (picked === 'open') openSeat(slot);
      else setAi(slot, { level: picked, strategy: seat?.computer?.strategy ?? FIRST_AI.strategy }, seat?.computer ? seat.faction : 'garrison');
    });
    row.start.addEventListener('change', () => setStart(slot, Number(row.start.value)));
    for (const [on, lit] of [['mouseenter', true], ['focusin', true], ['mouseleave', false], ['focusout', false]]) row.item.addEventListener(on, () => spots[startsNow()[slot] - 1]?.classList.toggle('lit', lit));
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
    const starts = startsNow();
    row.start.hidden = !starts.length;
    if (row.start.length !== spotsShown) row.start.replaceChildren(...Array.from({ length: spotsShown }, (_, index) => make('option', { value: String(index + 1), textContent: String(index + 1) })));
    row.start.value = String(starts[slot]);
    row.start.disabled = !host;
    row.start.setAttribute('aria-label', `${place}: start on the map`);
    row.start.title = `Start ${starts[slot]} on the map`;
    row.start.className = `at ${slot < room.per ? 'blue' : 'red'}`;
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

  // The starts on the map's picture. A click on one takes up whoever starts there, and a click on
  // another puts them down there, changing places with whoever that is.
  let held = 0;
  let spotsShown = 0;
  const spots = [];
  const spotsBox = at('room-spots');
  const seatAt = (number) => startsNow().indexOf(number);
  const whoSits = (slot) => {
    const seat = room.seats[slot];
    return slot === room.me && seat?.person ? 'You' : seat?.person ? seat.person.name : seat?.computer ? nameOf(LEVELS, seat.computer.level) : 'Open seat';
  };
  const mayPlace = () => isHost() && !opening;
  const hold = (number) => { held = number; drawSpots(); };
  const spot = (index) => {
    const number = index + 1;
    const button = make('button', { type: 'button', className: 'spot' }, make('span', { textContent: String(number) }));
    button.addEventListener('click', () => {
      if (!mayPlace()) return;
      const [from, to] = [seatAt(held), seatAt(number)];
      if (!held || (from < 0 && to < 0)) return hold(number);
      const first = held;
      held = 0;
      if (first === number) return drawSpots();
      if (from >= 0) setStart(from, number);
      else setStart(to, first);
      drawSpots();
    });
    for (const [on, lit] of [['mouseenter', true], ['mouseleave', false]]) button.addEventListener(on, () => rows[seatAt(number)]?.item.classList.toggle('lit', lit));
    return button;
  };
  spotsBox.addEventListener('keydown', (event) => {
    if (event.key !== 'Escape' || !held) return;
    event.stopPropagation();
    hold(0);
  });
  const drawSpots = () => {
    const known = startsOn(room.map);
    const places = known?.at ?? [];
    if (held > places.length || !mayPlace()) held = 0;
    if (spotsShown !== places.length) {
      spotsShown = places.length;
      while (spots.length < spotsShown) spots.push(spot(spots.length));
      spotsBox.replaceChildren(...spots.slice(0, spotsShown));
    }
    places.forEach(([x, y], index) => {
      const button = spots[index];
      const slot = seatAt(index + 1);
      const side = slot < 0 ? '' : slot < room.per ? 'blue' : 'red';
      const who = slot < 0 ? 'nobody' : `${whoSits(slot)}, ${side === 'blue' ? 'Blue' : 'Red'}${room.seats[slot] ? `, ${nameOf(FACTIONS, room.seats[slot].faction)}` : ''}`;
      button.style.left = `${x / 10}%`;
      button.style.top = `${y / 10}%`;
      button.className = `spot ${side || 'free'}${slot >= 0 && slot === room.me ? ' mine' : ''}`;
      button.title = `Start ${index + 1}: ${who}`;
      button.setAttribute('aria-label', button.title);
      button.setAttribute('aria-pressed', String(held === index + 1));
      // Not `disabled`, which would hide who starts there.
      button.setAttribute('aria-disabled', String(!mayPlace()));
    });
    at('room-spots-note').hidden = !places.length;
    const holder = seatAt(held);
    setText(at('room-spots-text'), !mayPlace() ? 'The host chooses who starts where.'
      : !held ? 'Click a start, then another, to move whoever starts there.'
      : holder < 0 ? `Start ${held} is free. Click who starts there.`
      : `Click where ${holder === room.me ? 'you start' : `${room.seats[holder]?.person ? '' : 'the '}${room.seats[holder] ? whoSits(holder) : 'open seat'} starts`}.`);
    at('room-spots-reset').hidden = !room.starts || !mayPlace();
  };
  at('room-spots-reset').addEventListener('click', () => {
    if (online) return send({ t: 'setup', starts: null });
    room.starts = null;
    changed();
  });

  // How many a side.
  const sizes = [1, 2, 3, 4, 6].map((per) => {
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
    setText(at('room-about'), !online ? 'Choose who plays each seat, and where on the map they start. Give a seat to a friend to play online together.'
      : opening ? 'Opening your match online…'
      : net.reconnecting ? 'The connection was lost. Reconnecting…'
      : host ? 'Send the invite link to your friends. You can still change everything until the match starts.'
      : 'Take the seat you want, pick your faction, and say when you are ready.');

    at('room-new').hidden = online;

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
    drawSpots();
    rows.slice(0, room.per * 2).forEach(drawSeat);

    setText(at('room-map-name'), about.name);
    setText(at('room-map-facts'), about.facts + (online && !host && !room.fog ? '. No fog of war' : ''));
    if (at('room-map-picture').getAttribute('src') !== about.picture) at('room-map-picture').src = about.picture;
    // The picture of a map not made yet would be of another, with other starts.
    at('room-map-picture').hidden = !!startsOn(room.map) && !!(room.map.Generated || (room.map.Custom && !about.seen));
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
    at('room-copy-watch').hidden = !offersWatching();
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
    Object.assign(room, { map, starts: null });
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
  at('room-copy-watch').addEventListener('click', async () => {
    const button = at('room-copy-watch');
    setText(button, await copyLink(`${location.origin}/w/${net.match_id}`) ? 'Copied' : 'Could not copy it');
    setTimeout(() => setText(button, 'Copy watch link'), 2000);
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
      const places = startsOn(kept.map)?.at.length ?? 0;
      const starts = Array.isArray(kept.starts) && new Set(kept.starts).size === seats.length && kept.starts.length === seats.length && kept.starts.every((n) => Number.isInteger(n) && n >= 1 && n <= places) ? kept.starts : null;
      return { map: kept.map, per: kept.per, starts, fog: kept.fog !== false, seed: /^\d*$/.test(kept.seed) ? String(kept.seed) : '', me: kept.me, seats };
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
        if (map && JSON.stringify(map) !== JSON.stringify(room.map)) {
          Object.assign(room, { map, starts: null });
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
    const { map, per_team, fog, seed, starts } = state.settings;
    room = { map, per: per_team, fog, seed: String(seed), starts: starts?.length ? starts : null, me: state.slot, seats: Array.from({ length: per_team * 2 }, (_, slot) => {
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
