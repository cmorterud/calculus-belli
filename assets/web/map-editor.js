// The map editor (#map-editor): a page to shape a map on, keep it, share it and play it.
//
// A map here is a hand-shaped map file (docs/map-files.md) as JSON, with the same keys. The game
// itself opens, writes and draws it, in a worker of its own (src/map_editor.rs), so the page has no
// generator of its own to fall out of step: what it shows is the ground a match is played on, and
// what it calls wrong is what the game would refuse. What is drawn on top, the outlines and
// handles, is the page's.
//
// Maps are kept in this browser as they are worked on (window.simMaps, in index.html, which the match
// setup's map picker reads too), and sharing puts the whole map in the link, so neither needs the
// server. index.html loads this the first time the page is opened, after its own script.

(() => {
  const at = (id) => document.getElementById(id);
  const make = (tag, properties = {}, ...inside) => {
    const made = Object.assign(document.createElement(tag), properties);
    made.append(...inside);
    return made;
  };
  const view = at('view-map-editor');
  // Made here, not in index.html: a page with no game on it has no other canvas, and what looks for
  // the game's would find them.
  const canvas = make('canvas', { id: 'me-canvas', tabIndex: 0, ariaLabel: 'The map from above. Arrow keys move what is picked, or the view, and Enter puts down what the tool makes.' });
  const canvas3d = make('canvas', { id: 'me-canvas-3d', tabIndex: 0, hidden: true, ariaLabel: 'The map in 3D. Arrow keys turn it.' });
  for (const picture of [canvas, canvas3d]) picture.setAttribute('role', 'application');
  at('me-stage').prepend(canvas, canvas3d);
  const draws = canvas.getContext('2d');
  const KM = 1024;
  const clone = (value) => JSON.parse(JSON.stringify(value));
  const clamp = (value, least, most) => Math.min(Math.max(value, least), most);
  const round = (value) => Math.round(value / 10) * 10;
  const apart = ([ax, ay], [bx, by]) => Math.hypot(ax - bx, ay - by);
  const isPoint = (a, b) => a[0] === b[0] && a[1] === b[1];

  // The game, in a worker ------------------------------------------------------------------------

  const game = (() => {
    const href = (selector) => document.querySelector(selector)?.href;
    const glue = href("link[rel=modulepreload][href$='.js']");
    const wasm = href("link[rel=preload][href$='.wasm']");
    // Where the game is comes as the first message, so that no address is ever part of the code.
    const source = `let game;
      self.onmessage = async ({ data: { glue, wasm, id, ask, given } }) => {
        if (glue) {
          game = import(glue).then(async (game) => { await game.default({ module_or_path: wasm }); return game; });
          game.catch(() => {});
          return;
        }
        try {
          const answer = (await game)[ask](...given);
          self.postMessage({ id, answer }, answer?.picture ? [answer.picture.buffer, answer.heights.buffer, answer.ways.buffer] : []);
        } catch (error) { self.postMessage({ id, error: String(error?.message ?? error) }); }
      };`;
    const worker = new Worker(URL.createObjectURL(new Blob([source], { type: 'text/javascript' })), { type: 'module', name: 'map editor' });
    worker.postMessage({ glue, wasm });
    const waiting = new Map();
    let next = 0;
    worker.onmessage = ({ data: { id, answer, error } }) => {
      const { resolve, reject } = waiting.get(id);
      waiting.delete(id);
      if (error === undefined) resolve(answer); else reject(new Error(error));
    };
    return (ask, ...given) => new Promise((resolve, reject) => {
      waiting.set(next, { resolve, reject });
      worker.postMessage({ id: next++, ask: `map_editor_${ask}`, given });
    });
  })();

  // The map ----------------------------------------------------------------------------------------

  const MOST_PLAYERS = { 5: 2, 10: 6, 15: 8, 20: 12 };
  /** The sizes of team match a map for so many players has starts for, besides a 1v1. */
  const TEAMS = { 2: [], 4: [2], 6: [2, 3], 8: [2, 4], 12: [2, 4, 6] };
  /** How near another start may be, across or up: the two bases' ground (`BASE_CELLS`, shaped.rs). */
  const BASES_APART = 1200;
  const BLANK = { valleys: 0, water: '', water_level: null, start: null, teams: [], raise: [], crater: [], sea: [], level: [], deposits: [], vents: [], forest: [], rocks: [], landmark: [] };
  const anySeed = () => 1 + Math.floor(Math.random() * 99_999);
  const blank = (size_km) => {
    const share = (x, y) => [round(x * size_km * KM), round(y * size_km * KM)];
    const start = share(0.15, 0.85);
    const two = size_km >= 10;
    return { ...clone(BLANK), id: 'new_map', name: 'New map', kind: 'shaped', size_km, players: two ? 4 : 2, seed: anySeed(), resources: 'normal', reclaim: 'some', terrain: 'hilly', climate: 'temperate', start, teams: two ? [[share(0.15, 0.26), start]] : [] };
  };
  /** What a first visit opens: enough on it to see what the tools make. */
  const starter = () => ({
    ...blank(10), name: 'My first map', seed: 11, water_level: 200,
    sea: [{ points: [[5120, 5120]], width: 420, widths: [], edge: 480, height: [], profile: '', rough: 0 }],
    raise: [
      { points: [[2900, 6900], [3600, 6300], [4000, 5500]], width: 60, widths: [], edge: 230, height: [180], profile: 'round', rough: 40 },
      { points: [[5000, 8200]], width: 420, widths: [], edge: 70, height: [110], profile: 'flat', rough: 0 },
    ],
    level: [{ points: [[4150, 8350], [4750, 8250]], width: 110, widths: [], edge: 50, height: [], profile: '', rough: 0 }],
    deposits: [[4900, 8100], [5150, 8300], [2500, 5200], [2600, 5350], [6300, 6300]],
    vents: [[1700, 5700]],
    forest: [{ at: [3100, 8900], radius: 420, count: 30 }],
    rocks: [{ at: [2300, 4200], radius: 300, count: 14 }],
    landmark: [{ name: 'The Pond', at: [5120, 5120] }],
  });

  let map = null;
  /** Where the map is kept (simMaps), or null for one not touched yet. */
  let kept = null;
  /** What is picked: a list of the map's (`raise`, `deposits` and so on, or `starts`), and which of it. */
  let picked = null;
  /** The point of a picked line that Delete takes out, or -1. */
  let corner = -1;
  let tool = 'select';
  /** What the game last made of the map. */
  let made = null;
  let flat = true;

  const side = () => map.size_km * KM;
  const turned = ([x, y]) => [side() - x, side() - y];
  /** Every place Blue's side starts from, whichever sizes of match use it. */
  const starts = () => {
    const all = [];
    for (const start of [map.start, ...map.teams.flat()]) if (start && !all.some((other) => isPoint(other, start))) all.push(start);
    return all;
  };
  const LINES = ['raise', 'sea', 'level'];
  const PLACES = ['deposits', 'vents', 'starts'];
  const listOf = (kind) => (kind === 'starts' ? starts() : map[kind]);
  const thing = ({ list, index } = picked) => listOf(list)[index];
  const pointsOf = (list, item) => (LINES.includes(list) ? item.points : PLACES.includes(list) ? [item] : [item.at]);
  const widthAt = (stroke, index) => stroke.widths[index] ?? stroke.width;
  const nameOf = (list, item) => {
    const line = item.points?.length > 1;
    switch (list) {
      case 'raise': return item.height[0] < 0 ? (line ? 'Canyon' : 'Pit') : item.profile === 'round' ? (line ? 'Ridge' : 'Hill') : 'Plateau';
      case 'sea': return line ? 'River' : 'Lake';
      case 'level': return item.height.length ? 'Flat ground' : 'Ramp';
      case 'crater': return 'Crater';
      case 'forest': return 'Wood';
      case 'rocks': return 'Rock field';
      case 'landmark': return item.name || 'A name';
      case 'deposits': return 'Materiel deposit';
      case 'vents': return 'Energy vent';
      default: return 'Start';
    }
  };

  const moveTo = ({ list, index }, which, point) => {
    const to = point.map(round);
    const inside = to.map((units) => clamp(units, 0, side()));
    if (LINES.includes(list)) {
      // A line may run on a little way off the map, so that a river reaches its edge.
      map[list][index].points[which] = to.map((units) => clamp(units, -side() / 5, side() * 1.2)).map(round);
    } else if (list === 'starts') {
      const from = starts()[index];
      if (starts().some((other, which) => which !== index && isPoint(other, inside))) return;
      const moved = (start) => (isPoint(start, from) ? inside : start);
      map.start = moved(map.start);
      map.teams = map.teams.map((team) => team.map(moved));
    } else if (PLACES.includes(list)) map[list][index] = inside;
    else map[list][index].at = inside;
  };

  /** Room for another start for Blue: on open ground, clear of every other and of its own image. */
  const findStart = () => {
    const taken = starts().flatMap((start) => [start, turned(start)]);
    const far = ([ax, ay], [bx, by]) => Math.max(Math.abs(ax - bx), Math.abs(ay - by));
    const open = ([x, y]) => {
      if (!made?.ways) return true;
      const cells = side() / 20;
      return [[0, 0], [300, 0], [-300, 0], [0, 300], [0, -300]].every(([dx, dy]) => made.ways[Math.floor((y + dy) / 20) * cells + Math.floor((x + dx) / 20)] === 0);
    };
    let best = null;
    for (let y = 700; y <= side() - 700; y += 100) {
      for (let x = 700; x <= side() - 700; x += 100) {
        const spot = [x, y];
        if (apart(spot, map.start) > apart(spot, turned(map.start)) - 800 || far(spot, turned(spot)) < BASES_APART + 100) continue;
        const room = Math.min(...taken.map((other) => far(spot, other)));
        if (room < BASES_APART + 100) continue;
        const score = (open(spot) ? 0 : 1e6) + Math.abs(room - 2600) + apart(spot, map.start) * 0.3;
        if (!best || score < best.score) best = { spot, score };
      }
    }
    return best?.spot ?? null;
  };
  const setPlayers = (players) => {
    const teams = [];
    for (const size of TEAMS[players]) {
      const before = map.teams.find((team) => team.length === size);
      const team = before ? [...before] : [...(teams.at(-1) ?? [map.start])];
      teams.push(team);
      map.teams = teams;
      while (team.length < size) {
        // One that another size of match uses already, before a new one.
        const spare = starts().find((start) => !team.some((other) => isPoint(other, start))) ?? findStart();
        if (!spare) return say(`There is no room for ${players} bases. Move the starts further apart, or make the map larger.`);
        team.push(spare);
      }
    }
    map.teams = teams;
    map.players = players;
    return undefined;
  };
  const setSize = (size_km) => {
    const by = size_km / map.size_km;
    const scaled = (point) => point.map((units) => round(units * by));
    map.size_km = size_km;
    map.start = scaled(map.start);
    map.teams = map.teams.map((team) => team.map(scaled));
    for (const list of ['deposits', 'vents']) map[list] = map[list].map(scaled);
    for (const list of LINES) for (const stroke of map[list]) Object.assign(stroke, { points: stroke.points.map(scaled), width: Math.round(stroke.width * by), widths: stroke.widths.map((width) => Math.max(1, Math.round(width * by))), edge: Math.round(stroke.edge * by) });
    for (const crater of map.crater) Object.assign(crater, { at: scaled(crater.at), radius: Math.max(20, round(crater.radius * by)), rim_width: Math.max(20, round(crater.rim_width * by)) });
    for (const list of ['forest', 'rocks']) for (const clump of map[list]) Object.assign(clump, { at: scaled(clump.at), radius: Math.max(20, round(clump.radius * by)) });
    for (const landmark of map.landmark) landmark.at = scaled(landmark.at);
    if (map.players > MOST_PLAYERS[size_km]) setPlayers(MOST_PLAYERS[size_km]);
    fit();
  };

  // Changes, and taking them back --------------------------------------------------------------------

  let past = [];
  let undone = [];
  let doing = null;
  /** Changes the map. Changes in a row with the same `as` (a drag, a slider) are taken back as one. */
  const change = (as, how) => {
    if (doing !== as || as === null) {
      past.push(JSON.stringify(map));
      if (past.length > 200) past.shift();
      undone = [];
      doing = as;
    }
    how();
    changed(as !== null);
  };
  const settle = () => {
    if (doing === null) return;
    doing = null;
    changed();
  };
  const takeBack = (from, to) => {
    if (!from.length) return;
    to.push(JSON.stringify(map));
    map = JSON.parse(from.pop());
    doing = null;
    if (picked && !thing()) pick(null);
    corner = -1;
    changed();
    showPanel();
  };
  const undo = () => takeBack(past, undone);
  const redo = () => takeBack(undone, past);

  let saving = 0;
  const changed = (live = false) => {
    at('me-undo').disabled = !past.length;
    at('me-redo').disabled = !undone.length;
    setText(at('me-kept'), 'Saving…');
    clearTimeout(saving);
    saving = setTimeout(keep, 500);
    sketch(live);
    redraw();
  };
  const setText = (element, text) => { if (element.textContent !== text) element.textContent = text; };

  // Keeping maps in this browser ------------------------------------------------------------------------

  const maps = window.simMaps;
  /** The id a match knows the map by: its name in plain letters. Never one of the game's own. */
  const idFor = (name) => {
    const plain = name.normalize('NFD').toLowerCase().replace(/[^a-z0-9]+/g, '_').replace(/^_+|_+$/g, '').slice(0, 48) || 'my_map';
    return plain in mapNames ? `my_${plain}` : plain;
  };
  const thumbnail = () => {
    if (!made?.picture) return '';
    const small = make('canvas', { width: 320, height: 320 });
    const pen = small.getContext('2d');
    pen.imageSmoothingQuality = 'high';
    pen.drawImage(made.picture, 0, 0, 320, 320);
    return small.toDataURL('image/jpeg', 0.82);
  };
  const keep = async () => {
    clearTimeout(saving);
    saving = 0;
    map.id = idFor(map.name);
    const now = JSON.stringify(map);
    const toml = await game('file', now);
    kept ??= crypto.randomUUID?.() ?? String(Date.now());
    const stored = maps.put({ key: kept, map: JSON.parse(now), toml, picture: thumbnail(), changed: Date.now() });
    if (stored) maps.setOpen(kept);
    at('me-kept').classList.toggle('lost', !stored);
    setText(at('me-kept'), stored ? 'Saved in this browser' : 'Not saved: this browser has no room, or keeps nothing. Download the map to keep it.');
    return toml;
  };
  addEventListener('pagehide', () => {
    // No time for the game to write the file: the last one goes with it, and the next change puts that right.
    if (saving && kept) maps.put({ ...maps.get(kept), key: kept, map, changed: Date.now() });
  });

  const open = (next, key = null) => {
    map = { ...clone(BLANK), ...clone(next) };
    kept = key;
    if (key) maps.setOpen(key);
    past = [];
    undone = [];
    doing = null;
    picked = null;
    made = null;
    at('me-undo').disabled = at('me-redo').disabled = true;
    at('me-name').value = map.name;
    setText(at('me-kept'), key ? 'Saved in this browser' : '');
    setTool('select');
    fit();
    showPanel();
    return sketch();
  };
  /** Opens a map file's text as a new map. */
  const openFile = async (text, name) => {
    const next = JSON.parse(await game('open', text));
    if (name) next.name = name;
    await open(next);
    changed();
  };

  // What the game makes of it ------------------------------------------------------------------------

  let asking = false;
  let wanted = null;
  /** Has the game make the map. While something is being dragged, a coarser picture comes sooner. */
  const sketch = async (live = false) => {
    wanted = { live, of: map };
    if (asking) return;
    asking = true;
    while (wanted) {
      const { live: quick, of } = wanted;
      wanted = null;
      try {
        const answer = await game('sketch', JSON.stringify(of), quick ? 320 : 1024);
        // Another map may be open by now.
        if (of === map) take(answer);
      } catch (error) {
        showProblems([{ text: error.message, at: null }]);
      }
    }
    asking = false;
  };
  const take = ({ about, picture, heights, ways }) => {
    const said = JSON.parse(about);
    at('me-wait').hidden = true;
    if (picture.length) {
      const across = Math.sqrt(picture.length / 4);
      const drawn = make('canvas', { width: across, height: across });
      drawn.getContext('2d').putImageData(new ImageData(picture, across), 0, 0);
      made = { ...said, picture: drawn, heights, ways, cells: Math.sqrt(ways.length) };
      made.walk = null;
      if (solid && !flat) showSolid();
      if (kept && !maps.get(kept)?.picture) keep();
    }
    showProblems(said.problems);
    redraw();
  };
  /** Where armies can go, drawn over the map: too steep in red, open but cut off in amber. */
  const walkPicture = () => {
    if (made.walk) return made.walk;
    const { cells, ways } = made;
    const picture = new ImageData(cells, cells);
    const colors = { 1: [235, 70, 50, 150], 3: [250, 186, 70, 130] };
    for (let y = 0; y < cells; y++) {
      for (let x = 0; x < cells; x++) {
        const color = colors[ways[y * cells + x]];
        if (color) picture.data.set(color, ((cells - 1 - y) * cells + x) * 4);
      }
    }
    made.walk = make('canvas', { width: cells, height: cells });
    made.walk.getContext('2d').putImageData(picture, 0, 0);
    return made.walk;
  };

  /** What is wrong, and what is worth knowing. The game's own words, less the coordinates it gives. */
  let wrong = [];
  const showProblems = (problems) => {
    wrong = problems;
    const list = at('me-problems');
    const lines = problems.slice(0, 4).map(({ text, at: where }) => {
      const plain = text.replace(/ at -?\d+, -?\d+/, '');
      const line = plain[0].toUpperCase() + plain.slice(1);
      if (!where) return make('li', { className: 'bad', textContent: `${line}.` });
      const button = make('button', { type: 'button', textContent: 'Show me' });
      button.addEventListener('click', () => pickAt(where));
      return make('li', { className: 'bad' }, `${line}. `, button);
    });
    if (problems.length > 4) lines.push(make('li', { className: 'bad', textContent: `And ${problems.length - 4} more like these.` }));
    if (!problems.length && made) {
      const cut = made.cut_off.filter((place) => ![...starts().map(turned)].some((start) => apart(start, place) < 30));
      const cutStarts = starts().some((start) => made.cut_off.some((place) => apart(start, place) < 30));
      const cutDeposits = cut.filter((place) => !starts().some((start) => apart(start, place) < 30)).length;
      lines.push(make('li', { className: 'good', textContent: 'Ready to play.' }));
      if (!made.joined) lines.push(make('li', { textContent: 'No land joins the two sides: the war is ships, aircraft and hovercraft.' }));
      else if (cutDeposits) lines.push(make('li', { textContent: `${cutDeposits} ${cutDeposits === 1 ? 'deposit or vent' : 'deposits and vents'} cannot be reached over land.` }));
      if (made.joined && cutStarts) lines.push(make('li', { textContent: 'One of the starts cannot be reached over land.' }));
    }
    list.replaceChildren(...lines);
    for (const id of ['me-try', 'me-setup']) at(id).setAttribute('aria-disabled', String(problems.length > 0));
    const counts = made ? `${made.deposits.length} deposits, ${made.vents.length} vents` : '';
    setText(at('me-counts'), counts);
  };
  const pickAt = (where) => {
    for (const list of ['starts', 'deposits', 'vents']) {
      const index = listOf(list).findIndex((place) => isPoint(place, where));
      if (index >= 0) {
        setFlat(true);
        pick({ list, index });
        [eye.x, eye.y] = where;
        redraw();
        return;
      }
    }
  };

  // Looking at it from above --------------------------------------------------------------------------

  /** The place in the middle of the page, and how many pixels a unit takes. */
  const eye = { x: 0, y: 0, scale: 0.1 };
  let wide = 1;
  let high = 1;
  // Clear of the buttons over its top and bottom, where there is the height to be.
  const least = () => Math.min(wide - 24, high > 420 ? high - 120 : high - 16) / side();
  const fit = () => {
    Object.assign(eye, { x: side() / 2, y: side() / 2, scale: least() });
    redraw();
  };
  const toScreen = ([x, y]) => [wide / 2 + (x - eye.x) * eye.scale, high / 2 - (y - eye.y) * eye.scale];
  const toMap = ([x, y]) => [eye.x + (x - wide / 2) / eye.scale, eye.y - (y - high / 2) / eye.scale];
  const zoomAt = (spot, by) => {
    const before = toMap(spot);
    eye.scale = clamp(eye.scale * by, least() * 0.5, 2);
    const after = toMap(spot);
    eye.x = clamp(eye.x + before[0] - after[0], 0, side());
    eye.y = clamp(eye.y + before[1] - after[1], 0, side());
    redraw();
  };

  let asked = false;
  const redraw = () => {
    if (asked) return;
    asked = true;
    requestAnimationFrame(() => {
      asked = false;
      if (map && flat && !view.hidden) draw();
    });
  };

  const BRASS = '230 189 102';
  const dot = ([x, y], radius, fill, edge = 'rgb(11 13 12 / 0.85)', line = 1.5) => {
    draws.beginPath();
    draws.arc(x, y, radius, 0, 7);
    draws.fillStyle = fill;
    draws.fill();
    draws.lineWidth = line;
    draws.strokeStyle = edge;
    draws.stroke();
  };
  const diamond = ([x, y], radius, fill) => {
    draws.beginPath();
    draws.moveTo(x, y - radius);
    draws.lineTo(x + radius, y);
    draws.lineTo(x, y + radius);
    draws.lineTo(x - radius, y);
    draws.closePath();
    draws.fillStyle = fill;
    draws.fill();
    draws.lineWidth = 1.2;
    draws.strokeStyle = 'rgb(11 13 12 / 0.9)';
    draws.stroke();
  };
  /** All the ground a line covers, `more` beyond its width. */
  const band = (points, widths, more) => {
    const path = new Path2D();
    points.forEach((point, index) => {
      const [x, y] = toScreen(point);
      const reach = (widths[index] + more) * eye.scale;
      path.moveTo(x + reach, y);
      path.arc(x, y, reach, 0, Math.PI * 2);
      if (index + 1 === points.length) return;
      const [nx, ny] = toScreen(points[index + 1]);
      const next = (widths[index + 1] + more) * eye.scale;
      const long = Math.hypot(nx - x, ny - y) || 1;
      const [ox, oy] = [(ny - y) / long, -(nx - x) / long];
      path.moveTo(x + ox * reach, y + oy * reach);
      path.lineTo(nx + ox * next, ny + oy * next);
      path.lineTo(nx - ox * next, ny - oy * next);
      path.lineTo(x - ox * reach, y - oy * reach);
      path.closePath();
    });
    return path;
  };
  const trace = (points) => {
    draws.beginPath();
    points.map(toScreen).forEach(([x, y], index) => (index ? draws.lineTo(x, y) : draws.moveTo(x, y)));
  };
  const ring = (center, radius) => {
    draws.beginPath();
    draws.arc(...toScreen(center), Math.max(radius * eye.scale, 0), 0, 7);
  };
  /** What an item covers, as a light over the ground: full where it is at its full, fainter where it fades. */
  const light = (list, item, strength, image) => {
    const put = (point) => (image ? turned(point) : point);
    if (LINES.includes(list)) {
      const points = item.points.map(put);
      const widths = item.points.map((_, index) => widthAt(item, index));
      draws.fillStyle = `rgb(${BRASS} / ${0.16 * strength})`;
      draws.fill(band(points, widths, item.edge));
      draws.fillStyle = `rgb(${BRASS} / ${0.22 * strength})`;
      draws.fill(band(points, widths, 0));
      draws.setLineDash(image ? [6, 6] : []);
      draws.lineWidth = 2;
      draws.strokeStyle = `rgb(${BRASS} / ${0.9 * strength})`;
      if (points.length > 1) {
        trace(points);
        draws.stroke();
      }
      draws.setLineDash([]);
    } else if (item.radius) {
      ring(put(item.at), item.radius + (item.rim_width ?? 0) / 2);
      draws.fillStyle = `rgb(${BRASS} / ${0.16 * strength})`;
      draws.fill();
      ring(put(item.at), item.radius);
      draws.setLineDash(image ? [6, 6] : []);
      draws.lineWidth = 2;
      draws.strokeStyle = `rgb(${BRASS} / ${0.9 * strength})`;
      draws.stroke();
      draws.setLineDash([]);
    } else {
      const point = put(pointsOf(list, item)[0]);
      draws.beginPath();
      draws.arc(...toScreen(point), 17, 0, 7);
      draws.lineWidth = 2.5;
      draws.setLineDash(image ? [4, 4] : []);
      draws.strokeStyle = `rgb(${BRASS} / ${strength})`;
      draws.stroke();
      draws.setLineDash([]);
    }
  };

  /** How far out of its true place a width's handle stands, and a slope's twice as far, so that a thin line's do not cover its points. */
  const clear = () => 15 / eye.scale;
  /** What can be dragged on the picked thing. */
  const handles = () => {
    if (!picked || !thing()) return [];
    const item = thing();
    const { list } = picked;
    if (!LINES.includes(list)) return item.radius ? [{ does: 'radius', at: [item.at[0] + item.radius, item.at[1]] }] : [];
    const { points } = item;
    const all = points.map((point, index) => ({ does: 'point', index, at: point }));
    // The side of the line to put a width's handle on, at a point.
    const out = (index) => {
      if (points.length === 1) return [1, 0];
      const [from, to] = index + 1 < points.length ? [points[index], points[index + 1]] : [points[index - 1], points[index]];
      const long = apart(from, to) || 1;
      return [-(to[1] - from[1]) / long, (to[0] - from[0]) / long];
    };
    const beside = (index, by) => { const [x, y] = out(index); return [points[index][0] + x * by, points[index][1] + y * by]; };
    const middle = Math.floor((points.length - 1) / 2);
    for (const index of item.widths.length ? points.keys() : [middle]) all.push({ does: 'width', index, at: beside(index, widthAt(item, index) + clear()) });
    all.push({ does: 'edge', index: middle, at: beside(middle, widthAt(item, middle) + item.edge + clear() * 2) });
    for (let index = 0; index + 1 < points.length; index++) {
      if (apart(points[index], points[index + 1]) * eye.scale > 46) all.push({ does: 'between', index, at: [0, 1].map((axis) => (points[index][axis] + points[index + 1][axis]) / 2) });
    }
    return all;
  };

  const write = (text, [x, y], font, color = '#fff') => {
    draws.font = font;
    draws.textAlign = 'center';
    draws.textBaseline = 'middle';
    draws.lineJoin = 'round';
    draws.lineWidth = 4;
    draws.strokeStyle = 'rgb(11 13 12 / 0.8)';
    draws.strokeText(text, x, y);
    draws.fillStyle = color;
    draws.fillText(text, x, y);
  };

  let under = null;
  let line = null;
  const draw = () => {
    const dense = devicePixelRatio || 1;
    draws.setTransform(dense, 0, 0, dense, 0, 0);
    draws.fillStyle = '#0b0d0c';
    draws.fillRect(0, 0, wide, high);
    const [left, top] = toScreen([0, side()]);
    const across = side() * eye.scale;
    if (made?.picture) {
      draws.imageSmoothingEnabled = true;
      draws.imageSmoothingQuality = 'high';
      draws.drawImage(made.picture, left, top, across, across);
      if (at('me-walk').checked) {
        draws.imageSmoothingEnabled = eye.scale * 20 < 4;
        draws.drawImage(walkPicture(), left, top, across, across);
      }
    } else {
      draws.fillStyle = '#1b2418';
      draws.fillRect(left, top, across, across);
    }
    if (at('me-grid').checked) {
      draws.lineWidth = 1;
      draws.strokeStyle = 'rgb(255 255 255 / 0.16)';
      draws.beginPath();
      for (let km = 1; km < map.size_km; km++) {
        const [x, y] = toScreen([km * KM, km * KM]);
        draws.moveTo(x, top);
        draws.lineTo(x, top + across);
        draws.moveTo(left, y);
        draws.lineTo(left + across, y);
      }
      draws.stroke();
    }
    draws.strokeStyle = 'rgb(95 101 93)';
    draws.lineWidth = 1;
    draws.strokeRect(left - 0.5, top - 0.5, across + 1, across + 1);

    draws.save();
    draws.beginPath();
    draws.rect(left, top, across, across);
    draws.clip();
    const grain = clamp(eye.scale * 14, 1, 5);
    for (const [places, color] of [[made?.trees, 'rgb(24 60 26 / 0.85)'], [made?.rocks, 'rgb(176 172 160 / 0.9)']]) {
      draws.fillStyle = color;
      for (const place of places ?? []) {
        const [x, y] = toScreen(place);
        draws.fillRect(x - grain / 2, y - grain / 2, grain, grain);
      }
    }
    if (under && !(picked && under.list === picked.list && under.index === picked.index) && listOf(under.list)[under.index]) light(under.list, listOf(under.list)[under.index], 0.55);
    if (picked && thing()) {
      if (picked.list !== 'landmark') light(picked.list, thing(), 0.5, true);
      light(picked.list, thing(), 1);
    }
    draws.restore();

    const mark = clamp(eye.scale * 55, 4, 9);
    // While one of them is dragged the game is a moment behind: the page's own are drawn where they are now.
    const given = [...map.deposits, ...map.deposits.map(turned)];
    for (const place of made?.deposits ?? []) diamond(toScreen(place), mark * 0.85, '#84d65c');
    for (const place of given) diamond(toScreen(place), mark, '#84d65c');
    for (const place of [...map.vents, ...map.vents.map(turned)]) dot(toScreen(place), mark, '#faba46');
    const all = starts();
    all.forEach((start, index) => {
      for (const [place, color] of [[start, '#3c78ff'], [turned(start), '#e8503c']]) {
        const spot = toScreen(place);
        draws.lineWidth = 1.5;
        ring(place, 400);
        draws.strokeStyle = `${color}99`;
        draws.stroke();
        dot(spot, 11, color, '#fff', 2);
        if (all.length > 1) {
          draws.fillStyle = '#fff';
          draws.font = '600 13px Plex, sans-serif';
          draws.textAlign = 'center';
          draws.textBaseline = 'middle';
          draws.fillText(String(index + 1), spot[0], spot[1] + 0.5);
        }
      }
    });
    for (const { name, at: where } of map.landmark) write(name, toScreen(where), '600 14px Plex, sans-serif');
    for (const { at: where } of wrong) {
      if (!where) continue;
      for (const place of [where, turned(where)]) {
        draws.beginPath();
        draws.arc(...toScreen(place), 20, 0, 7);
        draws.lineWidth = 3;
        draws.strokeStyle = '#ff5a46';
        draws.stroke();
      }
    }
    if (line) {
      draws.lineWidth = 3;
      draws.lineCap = 'round';
      draws.strokeStyle = `rgb(${BRASS})`;
      trace(line);
      draws.stroke();
      draws.lineCap = 'butt';
    }
    for (const handle of handles()) {
      const spot = toScreen(handle.at);
      if (handle.does === 'point') dot(spot, handle.index === corner ? 8 : 6.5, handle.index === corner ? '#e6bd66' : '#fff', '#1a1408', 2);
      else if (handle.does === 'between') dot(spot, 4, 'rgb(255 255 255 / 0.55)', 'rgb(26 20 8 / 0.7)');
      else {
        draws.beginPath();
        draws.rect(spot[0] - 6, spot[1] - 6, 12, 12);
        draws.fillStyle = handle.does === 'edge' ? '#1a1408' : '#e6bd66';
        draws.fill();
        draws.lineWidth = 2;
        draws.strokeStyle = handle.does === 'edge' ? '#e6bd66' : '#1a1408';
        draws.stroke();
      }
    }
  };
  new ResizeObserver(() => {
    const box = at('me-stage').getBoundingClientRect();
    if (!box.width || !box.height) return;
    const first = wide === 1;
    const before = map && least();
    [wide, high] = [box.width, box.height];
    const dense = devicePixelRatio || 1;
    Object.assign(canvas, { width: Math.round(wide * dense), height: Math.round(high * dense) });
    if (!map) return;
    if (first) fit(); else eye.scale *= least() / before;
    if (flat) draw();
  }).observe(at('me-stage'));

  // The tools ---------------------------------------------------------------------------------------

  const stroke = (more) => ({ width: 0, widths: [], edge: 0, height: [], profile: '', rough: 0, ...more });
  const heightHere = ([x, y]) => {
    if (!made?.heights) return 300;
    const cell = (units) => clamp(Math.round(units / 20), 0, made.cells);
    return Math.round(made.heights[cell(y) * (made.cells + 1) + cell(x)] / 16);
  };
  /** Each tool: what it puts down (`list`, `make`), and how: `drawn` along a drag, `straight` from one end of it to the other, or at a click. */
  const TOOLS = {
    select: { key: 'v', hint: 'Click anything on the map to change it. Drag it to move it.' },
    hill: { key: 'h', list: 'raise', drawn: true, make: () => stroke({ width: 60, edge: 520, height: [110], profile: 'round' }), hint: 'Click for a hill, or drag to draw a long one. Armies can climb it.' },
    ridge: { key: 'r', list: 'raise', drawn: true, make: () => stroke({ width: 60, edge: 230, height: [180], profile: 'round', rough: 40 }), hint: 'Drag to draw a mountain ridge. Armies have to go round it.' },
    plateau: { key: 'p', list: 'raise', drawn: true, make: () => stroke({ width: 380, edge: 70, height: [110], profile: 'flat' }), hint: 'Click or drag for high ground with cliffs round it. A ramp makes a way up.' },
    canyon: { key: 'c', list: 'raise', drawn: true, make: () => stroke({ width: 170, edge: 60, height: [-110], profile: 'flat' }), hint: 'Drag to cut a canyon. A ramp makes a way down.' },
    crater: { key: 'k', list: 'crater', make: () => ({ radius: 700, depth: 80, rim: 90, rim_width: 420, rough: 30 }), hint: 'Click for a crater: a bowl with a raised rim.' },
    ramp: { key: 'm', list: 'level', straight: true, make: () => stroke({ width: 120, edge: 60 }), hint: 'Drag from low ground to high ground for a ramp, or from shore to shore for a causeway.' },
    level: { key: 'f', list: 'level', drawn: true, make: (point) => stroke({ width: 300, edge: 260, height: [heightHere(point)] }), hint: 'Click or drag to make the ground flat, for building on.' },
    water: { key: 'w', list: 'sea', drawn: true, make: (_, points) => stroke(points.length > 1 ? { width: 90, edge: 440 } : { width: 500, edge: 460 }), hint: 'Click for a lake, or drag to draw a river or a sea.' },
    start: { key: 's', hint: 'Click where a base should go to move the nearest start there. How many there are is under Map.' },
    deposit: { key: 'd', list: 'deposits', make: (point) => point, hint: 'Click to put down a materiel deposit. Every start has its own already.' },
    vent: { key: 'e', list: 'vents', make: (point) => point, hint: 'Click to put down a vent, for an energy plant.' },
    wood: { key: 't', list: 'forest', make: () => ({ radius: 380, count: 30 }), hint: 'Click to plant a wood.' },
    rocks: { key: 'b', list: 'rocks', make: () => ({ radius: 320, count: 16 }), hint: 'Click for a field of rocks, which engineers can reclaim.' },
    name: { key: 'n', list: 'landmark', make: () => ({ name: 'The Heights' }), hint: 'Click to name a place. Players see it when they zoom out.' },
  };
  const setTool = (next) => {
    tool = next;
    for (const button of at('me-tools').querySelectorAll('button')) button.setAttribute('aria-pressed', String(button.dataset.tool === tool));
    setText(at('me-hint'), TOOLS[tool].hint);
    if (tool !== 'select') setFlat(true);
    canvas.style.cursor = tool === 'select' ? 'default' : 'crosshair';
  };
  for (const button of at('me-tools').querySelectorAll('button')) {
    button.title = `${button.textContent.trim()} (${TOOLS[button.dataset.tool].key.toUpperCase()})`;
    button.addEventListener('click', () => setTool(button.dataset.tool));
  }

  /** Fewer points for a line drawn by hand: those it needs to keep within `slack` of itself. */
  const simpler = (points, slack) => {
    if (points.length < 3) return points;
    const [first, last] = [points[0], points.at(-1)];
    let most = 0;
    let where = 0;
    for (let index = 1; index + 1 < points.length; index++) {
      const off = fromPiece(points[index], first, last);
      if (off > most) [most, where] = [off, index];
    }
    return most <= slack ? [first, last] : [...simpler(points.slice(0, where + 1), slack).slice(0, -1), ...simpler(points.slice(where), slack)];
  };
  const fromPiece = (point, from, to) => {
    const [dx, dy] = [to[0] - from[0], to[1] - from[1]];
    const span = dx * dx + dy * dy;
    const t = span ? clamp(((point[0] - from[0]) * dx + (point[1] - from[1]) * dy) / span, 0, 1) : 0;
    return apart(point, [from[0] + dx * t, from[1] + dy * t]);
  };
  const fromLine = (point, points) => (points.length === 1 ? apart(point, points[0]) : Math.min(...points.slice(1).map((to, index) => fromPiece(point, points[index], to))));

  const putDown = (points) => {
    const { list, make: shape } = TOOLS[tool];
    if (list === 'sea' && map.water_level === null) map.water_level = 200;
    const given = points.map((point) => point.map(round));
    const item = shape(given[0], given);
    if (PLACES.includes(list)) map[list].push(item.map((units) => clamp(units, 0, side())));
    else if (LINES.includes(list)) map[list].push({ ...item, points: given });
    else map[list].push({ ...item, at: given[0].map((units) => clamp(units, 0, side())) });
    pick({ list, index: map[list].length - 1 });
  };

  /** The thing at a place: what is smallest first, so that a deposit on a plateau can be picked. */
  const thingAt = (point) => {
    const near = 14 / eye.scale;
    for (const list of ['starts', 'deposits', 'vents', 'landmark']) {
      const all = listOf(list);
      let best = null;
      all.forEach((item, index) => {
        const off = apart(point, pointsOf(list, item)[0]);
        if (off < near * (list === 'landmark' ? 1.6 : 1) && (!best || off < best.off)) best = { list, index, off };
      });
      if (best) return best;
    }
    const over = [];
    for (const list of ['forest', 'rocks', 'crater']) map[list].forEach((item, index) => { if (apart(point, item.at) < item.radius + (item.rim_width ?? 0) / 2) over.push({ list, index, size: item.radius }); });
    for (const list of LINES) map[list].forEach((item, index) => {
      const reach = Math.max(...item.points.map((_, which) => widthAt(item, which)));
      if (fromLine(point, item.points) < Math.max(reach + item.edge * 0.5, near)) over.push({ list, index, size: reach + item.edge * 0.5 });
    });
    return over.sort((a, b) => a.size - b.size)[0] ?? null;
  };

  const pick = (next) => {
    picked = next && { list: next.list, index: next.index };
    corner = -1;
    settle();
    showPanel();
    redraw();
  };
  const remove = () => {
    if (!picked || picked.list === 'starts') return;
    const item = thing();
    if (corner >= 0 && item.points?.length > 1) {
      change(null, () => {
        item.points.splice(corner, 1);
        if (item.widths.length) item.widths.splice(corner, 1);
      });
      corner = -1;
      return;
    }
    const { list, index } = picked;
    picked = null;
    change(null, () => map[list].splice(index, 1));
    showPanel();
  };
  const duplicate = () => {
    if (!picked || picked.list === 'starts') return;
    const { list } = picked;
    const by = Math.min(300, side() / 20);
    const copy = clone(thing());
    change(null, () => {
      map[list].push(copy);
      picked = { list, index: map[list].length - 1 };
      pointsOf(list, copy).forEach((point, which) => moveTo(picked, which, [point[0] + by, point[1] - by]));
    });
    showPanel();
  };

  // The pointer --------------------------------------------------------------------------------------

  const spotOf = (event) => {
    const box = canvas.getBoundingClientRect();
    return [event.clientX - box.left, event.clientY - box.top];
  };
  const handleAt = (spot) => {
    const order = { point: 0, width: 1, radius: 1, edge: 2, between: 3 };
    return handles().map((handle) => ({ ...handle, off: apart(toScreen(handle.at), spot) })).filter(({ off }) => off < 12).sort((a, b) => order[a.does] - order[b.does] || a.off - b.off)[0];
  };
  let drag = null;
  let spaceHeld = false;
  const touches = new Map();
  canvas.addEventListener('pointerdown', (event) => {
    canvas.focus({ preventScroll: true });
    canvas.setPointerCapture(event.pointerId);
    const spot = spotOf(event);
    const point = toMap(spot);
    touches.set(event.pointerId, spot);
    if (touches.size === 2) {
      drag = { does: 'pinch' };
      line = null;
      return;
    }
    if (event.button === 1 || event.button === 2 || spaceHeld) {
      drag = { does: 'look', from: spot };
      event.preventDefault();
      return;
    }
    const handle = handleAt(spot);
    if (handle) {
      drag = { ...handle, from: point, moved: false };
      if (handle.does === 'point') corner = handle.index;
      redraw();
      return;
    }
    if (tool === 'select') {
      const found = thingAt(point);
      const same = found && picked && found.list === picked.list && found.index === picked.index;
      if (!same) pick(found);
      drag = found ? { does: 'move', from: point, was: clone(pointsOf(found.list, thing())), moved: false } : { does: 'look', from: spot };
      return;
    }
    if (tool === 'start') {
      const all = starts();
      const nearest = all.map((start, index) => ({ index, off: apart(start, point), mirrored: apart(turned(start), point) })).sort((a, b) => Math.min(a.off, a.mirrored) - Math.min(b.off, b.mirrored))[0];
      const image = nearest.mirrored < nearest.off;
      picked = { list: 'starts', index: nearest.index };
      change('start', () => moveTo(picked, 0, image ? turned(point) : point));
      picked.index = starts().findIndex((start) => isPoint(start, (image ? turned(point) : point).map(round))) ;
      if (picked.index < 0) picked = null;
      settle();
      showPanel();
      return;
    }
    drag = { does: 'draw', from: spot };
    line = [point];
  });
  canvas.addEventListener('pointermove', (event) => {
    const spot = spotOf(event);
    const point = toMap(spot);
    showPlace(point);
    if (touches.has(event.pointerId)) {
      const before = [...touches.values()];
      touches.set(event.pointerId, spot);
      if (drag?.does === 'pinch' && touches.size === 2) {
        const now = [...touches.values()];
        const middle = (two) => [(two[0][0] + two[1][0]) / 2, (two[0][1] + two[1][1]) / 2];
        const [from, to] = [middle(before), middle(now)];
        eye.x -= (to[0] - from[0]) / eye.scale;
        eye.y += (to[1] - from[1]) / eye.scale;
        zoomAt(to, apart(...now) / Math.max(apart(...before), 1));
        return;
      }
    }
    if (!drag) {
      const handle = handleAt(spot);
      const found = handle || tool !== 'select' ? null : thingAt(point);
      if (found?.list !== under?.list || found?.index !== under?.index) {
        under = found;
        redraw();
      }
      canvas.style.cursor = handle ? 'grab' : found ? 'move' : tool === 'select' ? 'default' : 'crosshair';
      return;
    }
    if (drag.does === 'look') {
      eye.x = clamp(eye.x - (spot[0] - drag.from[0]) / eye.scale, 0, side());
      eye.y = clamp(eye.y + (spot[1] - drag.from[1]) / eye.scale, 0, side());
      drag.from = spot;
      redraw();
    } else if (drag.does === 'draw') {
      const { drawn, straight } = TOOLS[tool];
      if (straight) line = [line[0], point];
      else if (drawn && apart(toScreen(line.at(-1)), spot) > 5) line.push(point);
      redraw();
    } else if (drag.does !== 'pinch' && picked) {
      if (!drag.moved && apart(toScreen(drag.from), spot) < 3) return;
      drag.moved = true;
      dragging(point);
    }
  });
  const dragging = (point) => {
    const item = thing();
    const by = [point[0] - drag.from[0], point[1] - drag.from[1]];
    change('drag', () => {
      if (drag.does === 'move') {
        const { list } = picked;
        drag.was.forEach((was, which) => moveTo(picked, which, [was[0] + by[0], was[1] + by[1]]));
        if (list === 'starts') picked.index = Math.max(picked.index, 0);
      } else if (drag.does === 'between') {
        item.points.splice(drag.index + 1, 0, point.map(round));
        if (item.widths.length) item.widths.splice(drag.index + 1, 0, Math.round((item.widths[drag.index] + item.widths[drag.index + 1]) / 2));
        corner = drag.index + 1;
        drag = { ...drag, does: 'point', index: corner };
      } else if (drag.does === 'point') moveTo(picked, drag.index, point);
      else if (drag.does === 'radius') item.radius = clamp(round(apart(point, item.at)), 40, side() / 2);
      else if (drag.does === 'width') {
        const width = clamp(round((item.widths.length ? apart(point, item.points[drag.index]) : fromLine(point, item.points)) - clear()), 10, side() / 3);
        if (item.widths.length) item.widths[drag.index] = width; else item.width = width;
      } else if (drag.does === 'edge') item.edge = clamp(round(apart(point, item.points[drag.index]) - widthAt(item, drag.index) - clear() * 2), 0, side() / 3);
    });
    for (const sync of syncs) sync();
  };
  const letGo = (event) => {
    touches.delete(event.pointerId);
    const was = drag;
    drag = null;
    if (was?.does === 'draw' && line && event.type === 'pointerup') {
      const drawn = line;
      line = null;
      const { straight, drawn: freehand } = TOOLS[tool];
      const long = apart(toScreen(drawn[0]), toScreen(drawn.at(-1)));
      const points = long > 14 || drawn.length > 8 ? (freehand || straight ? simpler(drawn, Math.max(side() * 0.006, 4 / eye.scale)).slice(0, 60) : [drawn[0]]) : [drawn[0]];
      if (straight && points.length < 2) say('Drag from one end to the other.');
      else if (inside(points)) change(null, () => putDown(points));
      showPanel();
    }
    line = null;
    settle();
    redraw();
  };
  const inside = (points) => points.some((point) => point.every((units) => units >= 0 && units <= side()));
  canvas.addEventListener('pointerup', letGo);
  canvas.addEventListener('pointercancel', letGo);
  canvas.addEventListener('pointerleave', () => { setText(at('me-place'), ''); under = null; redraw(); });
  canvas.addEventListener('contextmenu', (event) => event.preventDefault());
  canvas.addEventListener('wheel', (event) => {
    event.preventDefault();
    zoomAt(spotOf(event), Math.exp(-event.deltaY * (event.ctrlKey ? 0.01 : event.deltaMode ? 0.05 : 0.0016)));
  }, { passive: false });
  const showPlace = (point) => {
    if (!made?.ways || !inside([point])) return setText(at('me-place'), '');
    const cell = (units) => clamp(Math.floor(units / 20), 0, made.cells - 1);
    const way = made.ways[cell(point[1]) * made.cells + cell(point[0])];
    return setText(at('me-place'), `Height ${heightHere(point)}${['', ', too steep for armies', ', water', ', cut off over land'][way]}`);
  };

  // Keys, while the editor is open and nothing is being typed.
  addEventListener('keydown', (event) => {
    if (view.hidden || !map || document.querySelector('dialog[open]')) return;
    const typing = event.target.matches?.('input:not([type=checkbox], [type=range], [type=radio]), textarea, select');
    const key = event.key.toLowerCase();
    if ((event.ctrlKey || event.metaKey) && !typing) {
      const does = { z: event.shiftKey ? redo : undo, y: redo, d: duplicate }[key];
      if (does) {
        event.preventDefault();
        does();
      }
      return;
    }
    if (typing || event.altKey || event.ctrlKey || event.metaKey) return;
    if (key === 'escape') {
      if (tool !== 'select') setTool('select'); else pick(null);
    } else if (key === 'delete' || key === 'backspace') {
      event.preventDefault();
      remove();
    } else if (key === 'enter' && event.target === canvas && TOOLS[tool].list) {
      // Without a pointer: in the middle of the page, to be moved from there with the arrow keys.
      event.preventDefault();
      const middle = [eye.x, eye.y];
      change(null, () => putDown(TOOLS[tool].straight ? [[middle[0] - 300, middle[1]], [middle[0] + 300, middle[1]]] : [middle]));
      showPanel();
    } else if (key === ' ' && event.target === canvas) {
      event.preventDefault();
      spaceHeld = true;
      canvas.style.cursor = 'grab';
    } else if (key.startsWith('arrow') && event.target === canvas) {
      event.preventDefault();
      const step = event.shiftKey ? 200 : 20;
      const by = { arrowleft: [-step, 0], arrowright: [step, 0], arrowup: [0, step], arrowdown: [0, -step] }[key];
      if (picked) change('nudge', () => pointsOf(picked.list, thing()).map((point) => [...point]).forEach((point, which) => { if (corner < 0 || which === corner) moveTo(picked, which, [point[0] + by[0], point[1] + by[1]]); }));
      else {
        eye.x = clamp(eye.x + by[0] * 10, 0, side());
        eye.y = clamp(eye.y + by[1] * 10, 0, side());
        redraw();
      }
    } else if (key === '+' || key === '=') zoomAt([wide / 2, high / 2], 1.3);
    else if (key === '-') zoomAt([wide / 2, high / 2], 1 / 1.3);
    else if (key === '0') fit();
    else if (!event.target.matches?.('input[type=range], input[type=radio]')) {
      const found = Object.keys(TOOLS).find((name) => TOOLS[name].key === key);
      if (found) setTool(found);
    }
  });
  addEventListener('keyup', (event) => {
    if (event.key === ' ') spaceHeld = false;
    if (doing === 'nudge') settle();
  });

  // The panel: what is picked, or the map ------------------------------------------------------------------

  /** Each puts one control back in step with the map, after a drag or Undo. */
  let syncs = [];
  const slider = (label, least, most, step, get, set, says = (value) => value) => {
    const input = make('input', { type: 'range', min: least, max: most, step });
    const output = make('output');
    const sync = () => {
      if (Number(input.value) !== get()) input.value = get();
      setText(output, String(says(get())));
      input.setAttribute('aria-valuetext', output.textContent);
    };
    input.addEventListener('input', () => {
      change(`slide ${label}`, () => set(Number(input.value)));
      for (const other of syncs) other();
    });
    input.addEventListener('change', settle);
    syncs.push(sync);
    sync();
    return make('label', { className: 'me-slider' }, make('span', { textContent: label }), output, input);
  };
  let groups = 0;
  const choice = (label, options, get, set) => {
    const name = `me-choice-${groups++}`;
    const title = make('span', { className: 'label', id: name, textContent: label });
    const group = make('div', { className: 'choice' });
    group.setAttribute('role', 'radiogroup');
    group.setAttribute('aria-labelledby', name);
    for (const [value, text, off] of options) {
      const radio = make('input', { type: 'radio', name, value: String(value), checked: get() === value, disabled: !!off });
      radio.addEventListener('change', () => { change(null, () => set(value)); showPanel(); });
      group.append(make('label', {}, radio, make('span', { textContent: text })));
      syncs.push(() => { radio.checked = get() === value; });
    }
    return make('div', { className: 'me-field' }, title, group);
  };
  const button = (text, does, className = 'button ghost small') => {
    const pressed = make('button', { type: 'button', className, textContent: text });
    pressed.addEventListener('click', does);
    return pressed;
  };
  /** Whether armies can walk up a side so steep: the most a cell may rise (`STEEP`, maps/draft.rs). */
  const climb = (rise, over) => {
    const note = make('p', { className: 'me-note' });
    syncs.push(() => {
      const steep = (1.5 * Math.abs(rise())) / Math.max(over(), 1) > 0.72;
      setText(note, steep ? 'Too steep for armies: a wall' : 'Armies can walk up its sides');
      note.classList.toggle('steep', steep);
    });
    return note;
  };
  const LOOKS = { temperate: 'Green fields', arid: 'Desert', volcanic: 'Volcanic', tropical: 'Tropical', winter: 'Snow', salt: 'Salt flats' };

  const panelOf = (list, item) => {
    const s = side();
    const strokeWidths = () => {
      const per = item.widths.length > 0;
      const parts = [];
      if (per) item.points.forEach((_, index) => { if (index < 8) parts.push(slider(`Width at ${index + 1}`, 10, Math.round(s / 6), 10, () => item.widths[index] ?? 10, (value) => { item.widths[index] = value; })); });
      else parts.push(slider('Width', 10, Math.round(s / 6), 10, () => item.width, (value) => { item.width = value; }));
      return parts;
    };
    const taper = () => {
      if (item.points.length < 2) return [];
      const box = make('input', { type: 'checkbox', checked: item.widths.length > 0 });
      box.addEventListener('change', () => {
        change(null, () => {
          if (box.checked) Object.assign(item, { widths: item.points.map(() => item.width), width: 0 });
          else Object.assign(item, { width: Math.round(item.widths.reduce((a, b) => a + b, 0) / item.widths.length), widths: [] });
        });
        showPanel();
      });
      return [make('label', { className: 'check' }, box, 'A different width at each point')];
    };
    switch (list) {
      case 'raise': return [
        slider('Height', -250, 400, 5, () => item.height[0], (value) => { item.height = [value]; }, (value) => (value < 0 ? `${-value} down` : value)),
        ...strokeWidths(),
        slider('Slope', 0, Math.round(s / 10), 10, () => item.edge, (value) => { item.edge = value; }, (value) => (value < 90 ? 'cliff' : value)),
        climb(() => item.height[0], () => (item.profile === 'round' ? Math.max(...item.points.map((_, index) => widthAt(item, index))) + item.edge : item.edge)),
        slider('Crags', 0, 150, 5, () => item.rough, (value) => { item.rough = value; }, (value) => value || 'none'),
        choice('Top', [['flat', 'Level'], ['round', 'Rounded']], () => item.profile || 'flat', (value) => { item.profile = value; }),
        ...taper(),
      ];
      case 'sea': return [
        ...strokeWidths(),
        slider('Shore', 0, Math.round(s / 8), 10, () => item.edge, (value) => { item.edge = value; }),
        climb(() => 50 + Math.max(300 - map.water_level, 0), () => item.edge),
        slider('Water level, whole map', 60, 290, 5, () => map.water_level, (value) => { map.water_level = value; }),
        ...taper(),
      ];
      case 'level': return [
        choice('Height', [['ends', 'Joins both ends'], ['one', 'One height']], () => (item.height.length ? 'one' : 'ends'), (value) => { item.height = value === 'ends' ? [] : [heightHere(item.points[0])]; }),
        ...(item.height.length === 1 ? [slider('Level', 60, 700, 5, () => item.height[0], (value) => { item.height = [value]; })] : []),
        ...(item.height.length === 2 ? [0, 1].map((end) => slider(end ? 'Level at the end' : 'Level at the start', 60, 700, 5, () => item.height[end] ?? 0, (value) => { item.height[end] = value; })) : []),
        ...strokeWidths(),
        slider('Slope', 0, Math.round(s / 10), 10, () => item.edge, (value) => { item.edge = value; }),
        ...taper(),
      ];
      case 'crater': return [
        slider('Radius', 100, Math.round(s / 4), 10, () => item.radius, (value) => { item.radius = value; }),
        slider('Depth', 0, 250, 5, () => item.depth, (value) => { item.depth = value; }),
        slider('Rim', 0, 350, 5, () => item.rim, (value) => { item.rim = value; }),
        slider('Rim width', 40, 1500, 10, () => item.rim_width, (value) => { item.rim_width = value; }),
        climb(() => item.rim, () => item.rim_width / 2),
        slider('Crags', 0, 150, 5, () => item.rough, (value) => { item.rough = value; }, (value) => value || 'none'),
      ];
      case 'forest': case 'rocks': return [
        slider('Radius', 60, Math.round(s / 8), 10, () => item.radius, (value) => { item.radius = value; }),
        slider(list === 'forest' ? 'Trees' : 'Rocks', 1, 200, 1, () => item.count, (value) => { item.count = value; }),
      ];
      case 'landmark': {
        const input = make('input', { className: 'text', type: 'text', maxLength: 40, value: item.name, id: 'me-landmark' });
        const label = make('label', { textContent: 'Name' });
        label.htmlFor = 'me-landmark';
        input.addEventListener('input', () => change('name a place', () => { item.name = input.value.replace(/["\\]/g, '').trimStart() || 'Unnamed'; }));
        input.addEventListener('change', settle);
        return [make('div', { className: 'me-field' }, label, input)];
      }
      case 'starts': {
        const used = ['1v1', ...map.teams.map((team) => `${team.length}v${team.length}`)].filter((_, index) => (index ? map.teams[index - 1] : [map.start]).some((start) => isPoint(start, item)));
        return [make('p', { className: 'me-note', textContent: `Used in ${used.join(', ').replace(/, ([^,]*)$/, ' and $1')}. It has ${{ sparse: 3, rich: 6 }[map.resources] ?? 4} deposits of its own, and the ground round it is made level.` })];
      }
      default: return [];
    }
  };

  const mapPanel = () => {
    const sizes = [5, 10, 15, 20].map((size) => [size, `${size} km`]);
    const players = Object.keys(TEAMS).map(Number).filter((count) => count <= MOST_PLAYERS[map.size_km]).map((count) => [count, `${count / 2}v${count / 2}`]);
    const look = make('select', { id: 'me-look' }, ...Object.entries(LOOKS).map(([value, textContent]) => make('option', { value, textContent })));
    look.value = map.climate || 'temperate';
    look.addEventListener('change', () => change(null, () => { map.climate = look.value; }));
    syncs.push(() => { look.value = map.climate || 'temperate'; });
    const label = make('label', { textContent: 'Look' });
    label.htmlFor = 'me-look';
    const pieces = ['raise', 'crater', 'sea', 'level', 'forest', 'rocks', 'landmark', 'deposits', 'vents', 'starts'].flatMap((list) => listOf(list).map((item, index) => ({ list, index, name: nameOf(list, item) })));
    const numbers = {};
    const rows = pieces.map(({ list, index, name }) => {
      numbers[name] = (numbers[name] ?? 0) + 1;
      return make('li', {}, button(list === 'landmark' ? name : `${name} ${numbers[name]}`, () => { pick({ list, index }); at('me-panel-heading').focus(); }, ''));
    });
    return [
      make('div', { className: 'me-field' }, label, look),
      choice('Size', sizes, () => map.size_km, setSize),
      choice('Largest match', players, () => map.players, setPlayers),
      choice('Open ground', [['flat', 'Flat'], ['hilly', 'Rolling'], ['rugged', 'Rugged']], () => map.terrain, (value) => { map.terrain = value; }),
      make('div', { className: 'me-field' }, button('Roll the open ground again', () => change(null, () => { map.seed = anySeed(); }))),
      choice('Deposits at each start', [['sparse', '3'], ['normal', '4'], ['rich', '6']], () => map.resources, (value) => { map.resources = value; }),
      choice('Woods and rocks', [['none', 'None'], ['some', 'As placed'], ['lots', 'Double']], () => map.reclaim, (value) => { map.reclaim = value; }),
      ...(map.water_level === null ? [] : [slider('Water level', 60, 290, 5, () => map.water_level ?? 200, (value) => { map.water_level = value; })]),
      make('details', { className: 'me-pieces', open: piecesOpen, ontoggle: (event) => { piecesOpen = event.target.open; } }, make('summary', { textContent: `Everything on the map (${pieces.length})` }), make('ul', {}, ...rows)),
      make('div', { className: 'me-field' }, button('Download the map file', async () => download(await keep(), map.id))),
    ];
  };
  let piecesOpen = false;

  const showPanel = () => {
    syncs = [];
    const item = picked && thing();
    const heading = at('me-panel-heading');
    setText(heading, item ? nameOf(picked.list, item) : 'Map');
    at('me-panel-back').hidden = !item;
    at('me-panel-body').replaceChildren(...(item ? panelOf(picked.list, item) : mapPanel()));
    if (item && picked.list !== 'starts') at('me-panel-body').append(make('div', { className: 'me-acts' }, button('Duplicate', duplicate), button('Delete', remove)));
    for (const sync of syncs) sync();
  };
  at('me-panel-back').addEventListener('click', () => pick(null));

  // The bar ---------------------------------------------------------------------------------------------

  let quiet = 0;
  const say = (text) => {
    const box = at('me-say');
    box.textContent = text;
    box.classList.add('shown');
    clearTimeout(quiet);
    quiet = setTimeout(() => box.classList.remove('shown'), 4500);
  };
  at('me-name').addEventListener('input', (event) => change('name', () => { map.name = event.target.value.replace(/["#\\]/g, '').trim().slice(0, 48) || 'My map'; }));
  at('me-name').addEventListener('change', (event) => { event.target.value = map.name; settle(); });
  at('me-undo').addEventListener('click', undo);
  at('me-redo').addEventListener('click', redo);
  at('me-in').addEventListener('click', () => (flat ? zoomAt([wide / 2, high / 2], 1.4) : solid?.zoom(1.25)));
  at('me-out').addEventListener('click', () => (flat ? zoomAt([wide / 2, high / 2], 1 / 1.4) : solid?.zoom(0.8)));
  at('me-fit').addEventListener('click', () => (flat ? fit() : solid?.reset()));
  for (const id of ['me-walk', 'me-grid']) at(id).addEventListener('change', redraw);

  /** Keeps the map, and puts it where the game and the match setup read a map file from. */
  const ready = async () => {
    settle();
    if (wrong.length) {
      say('Fix what is marked first.');
      const [first] = wrong;
      if (first.at) pickAt(first.at);
      return false;
    }
    try {
      const toml = await keep();
      if (!storage.set(mapFileKey, toml)) throw new Error('this browser keeps nothing. Allow site data for this page first');
      showMapFile();
      return true;
    } catch (error) {
      say(`The map cannot be played: ${error.message}.`);
      return false;
    }
  };
  at('me-try').addEventListener('click', async () => {
    if (await ready()) location.assign(countCarry(`${location.pathname}?map=file&teams=1v1&ai=beginner&fog=off&entrance=off`));
  });
  at('me-setup').addEventListener('click', async () => {
    if (!await ready()) return;
    at('landing').scrollTop = 0;
    location.hash = '#play=file';
  });

  // Sharing: the map's file, squeezed, is the link.
  const squeeze = async (bytes, how) => new Uint8Array(await new Response(new Blob([bytes]).stream().pipeThrough(how)).arrayBuffer());
  const toLink = async (toml) => {
    const small = await squeeze(new TextEncoder().encode(toml.replace(/^#.*\n/gm, '')), new CompressionStream('deflate-raw'));
    return btoa(String.fromCharCode(...small)).replaceAll('+', '-').replaceAll('/', '_').replace(/=+$/, '');
  };
  const MOST_LETTERS = 64 * 1024;
  const fromLink = async (link) => {
    const bytes = Uint8Array.from(atob(link.replaceAll('-', '+').replaceAll('_', '/')), (letter) => letter.charCodeAt(0));
    // Read a piece at a time, so that a link made to unfold into gigabytes is given up on.
    const reader = new Blob([bytes]).stream().pipeThrough(new DecompressionStream('deflate-raw')).getReader();
    const text = new TextDecoder();
    let all = '';
    for (let piece = await reader.read(); !piece.done; piece = await reader.read()) {
      all += text.decode(piece.value, { stream: true });
      if (all.length > MOST_LETTERS) throw new Error('it is too large');
    }
    return all;
  };
  at('me-share').addEventListener('click', async () => {
    settle();
    const link = `${location.origin}${location.pathname}#map-editor=${await toLink(await keep())}`;
    if (await copyLink(link)) say('Link copied. Whoever opens it gets a copy of this map to play or change.');
    else {
      at('me-link').value = link;
      at('me-link-box').showModal();
      at('me-link').select();
    }
  });
  const download = (toml, id) => {
    const link = make('a', { href: URL.createObjectURL(new Blob([toml], { type: 'text/plain' })), download: `${id}.toml` });
    link.click();
    setTimeout(() => URL.revokeObjectURL(link.href), 1000);
  };

  // My maps ----------------------------------------------------------------------------------------------

  const shelf = at('me-maps');
  const card = (picture, name, facts, does) => {
    const face = make('button', { type: 'button', className: 'me-card' }, make('img', { src: picture || 'maps/generate.png', alt: '', loading: 'lazy' }), make('strong', { textContent: name }), make('span', { textContent: facts }));
    face.addEventListener('click', does);
    return face;
  };
  const showShelf = () => {
    const mine = maps.all().sort((a, b) => b.changed - a.changed);
    at('me-mine-none').hidden = mine.length > 0;
    at('me-mine').replaceChildren(...mine.map((entry) => {
      const { map: its } = entry;
      const facts = `${its.size_km} km, up to ${its.players / 2}v${its.players / 2}`;
      const acts = make('div', { className: 'me-card-acts' });
      const sure = button('Delete', () => {
        if (sure.textContent === 'Delete') {
          sure.textContent = 'Delete for good?';
          setTimeout(() => { sure.textContent = 'Delete'; }, 4000);
          return;
        }
        maps.remove(entry.key);
        if (entry.key === kept) kept = null;
        showShelf();
      }, '');
      acts.append(button('Copy', async () => {
        shelf.close();
        await open({ ...its, name: `${its.name} copy`.slice(0, 48) });
        changed();
      }, ''), button('Download', () => download(entry.toml, its.id), ''), sure);
      for (const act of acts.children) act.setAttribute('aria-label', `${act.textContent} ${its.name}`);
      return make('li', {}, card(entry.picture, its.name, facts, () => { shelf.close(); open(its, entry.key); }), acts);
    }));
  };
  at('me-open').addEventListener('click', async () => {
    settle();
    if (saving) await keep();
    showShelf();
    shelf.showModal();
  });
  for (const close of document.querySelectorAll('#view-map-editor dialog [data-close]')) close.addEventListener('click', () => close.closest('dialog').close());
  at('me-blank').replaceChildren(...[5, 10, 15, 20].map((size) => {
    const pressed = button(`${size} km`, () => { shelf.close(); open(blank(size)); });
    pressed.setAttribute('aria-label', `A new ${size} km map`);
    return pressed;
  }));
  at('me-game-maps').replaceChildren(...['whetstone', 'caldera', 'dovetail', 'sunken_road', 'hoarfrost_sound', 'lantern_atoll', 'saltreach'].map((id) => make('li', {}, card(`maps/${id}.png`, mapNames[id], '', async () => {
    shelf.close();
    try {
      const answer = await fetch(`map-files/${id}.toml`);
      if (!answer.ok) throw new Error('it did not download');
      await openFile(await answer.text(), `My ${mapNames[id]}`);
    } catch (error) {
      say(`${mapNames[id]} cannot be opened: ${error.message}.`);
    }
  }))));
  at('me-file').addEventListener('change', async (event) => {
    const [file] = event.target.files;
    event.target.value = '';
    if (!file) return;
    shelf.close();
    try {
      if (file.size > MOST_LETTERS) throw new Error('it is too large for a map file');
      await openFile(await file.text());
    } catch (error) {
      say(`${file.name} cannot be opened: ${error.message}.`);
    }
  });

  // In 3D (assets/web/map-view.js) ---------------------------------------------------------------------------

  let solid = null;
  const showSolid = () => solid.show({ ...made, blue: new Set(starts().map((start) => String(start.map((units) => Math.floor(units / 20) * 20 + 10)))) });
  const setFlat = async (next) => {
    if (flat === next) return;
    flat = next;
    at('me-flat').setAttribute('aria-pressed', String(flat));
    at('me-solid').setAttribute('aria-pressed', String(!flat));
    canvas.hidden = !flat;
    canvas3d.hidden = flat;
    for (const id of ['me-walk', 'me-grid']) at(id).closest('label').hidden = !flat;
    setText(at('me-place'), '');
    if (flat) {
      setText(at('me-hint'), TOOLS[tool].hint);
      redraw();
      return;
    }
    setTool('select');
    setText(at('me-hint'), 'Drag to turn the map, scroll to come closer, right-drag to move along it. The sliders work here too.');
    try {
      solid ??= (await import(new URL('map-view.js', document.baseURI).href)).mapView(canvas3d);
      if (made) showSolid();
      solid.reset();
    } catch (error) {
      say(error.message);
      setFlat(true);
    }
  };
  at('me-flat').addEventListener('click', () => setFlat(true));
  at('me-solid').addEventListener('click', () => setFlat(false));

  // Opening ------------------------------------------------------------------------------------------------

  /** A link with a map in it opens as a copy; otherwise the map last worked on, or a first one. */
  const arrive = async () => {
    if (view.hidden) return;
    const link = location.hash.match(/^#map-editor=([\w-]+)$/)?.[1];
    if (link) {
      history.replaceState(history.state, '', '#map-editor');
      try {
        if (saving) await keep();
        const toml = await fromLink(link);
        const { name } = JSON.parse(await game('open', toml));
        // Opened before: the copy made then, unless it has been changed since.
        const plain = (text) => text.replace(/^#.*\n/gm, '');
        const same = maps.all().find((entry) => plain(entry.toml) === plain(toml));
        if (same) await open(same.map, same.key);
        else await openFile(toml);
        say(`This is your own copy of ${name}. Play it, or change it as you like.`);
        return;
      } catch {
        say('The map in this link cannot be read. Part of the link may be missing.');
      }
    }
    if (map) return redraw();
    const last = maps.get(maps.open());
    await (last ? open(last.map, last.key) : open(starter()));
  };
  addEventListener('hashchange', arrive);
  setTool('select');
  arrive();
})();
