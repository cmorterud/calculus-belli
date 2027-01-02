# Online play

Online matches are lockstep: every player's machine runs the whole simulation from the same seed,
and a relay (server/, a Cloudflare Worker) passes orders between them. Nothing else crosses the
network, so a match costs a few hundred bytes a second per player. The full plan, with its
trade-offs and later phases, is in the project's "Online multiplayer plan" document.

## How a tick happens

1. The person clicks. The order goes to the relay at once, as `SimCommand` JSON.
2. Every 100 ms the relay closes a turn: the orders that arrived since the last one, each stamped
   with its sender's slot, in slot order and then the order each player sent them.
3. Every client runs tick N only once turn N has arrived (`net::lockstep`). Before applying a
   player's command it drops every unit that player does not own (`SimWorld::owned_by`), the same
   way on every machine. The simulation itself trusts the ids it is given.
4. A client that falls behind runs several ticks a frame to catch up (`driver::ticks_to_run`).

Input delay is half the round trip to the relay plus up to one turn: the click's marker and line
show at once, so it mostly goes unnoticed.

## Staying in step

Every 100 ticks each client sends `compute_checksum()`, and the relay compares them. While they
agree it says so (`checked`), and each game keeps a copy of its world at the last checked tick,
which takes a few milliseconds every ten seconds.

When two differ, the relay says so (`desync`). Every game then goes back to its last checked copy
(`Lockstep::go_back`), asks for the turns since then (`log`), plays them again and sends its
checksums again. That puts right whatever went wrong once, on one machine. If they still differ,
the machines really do play the match differently, which is a bug in the simulation: the relay says
`lasting`, and the game shows "Out of sync". A game that sees a gap in the turns' numbers asks for
the log too, rather than play on without them.

Both players must run the same build: the relay
refuses a client whose `build_version` differs from the host's. That is the game's version, which
ends in a hash of the simulation's source and data (`crates/sim-core/build.rs`), and the unit data.

CI checks determinism across four native platforms and the browser's WebAssembly build (run by
wasmtime), so the web and desktop builds play the same match.

## Dropping out and coming back

**Noticing.** A phone that loses its signal closes no connection, so each game pings the relay
every second (`ping`, `net::link`). A player not heard from for 5 s counts as gone (`SILENT_MS`), and
a game that hears nothing for 6 s takes its connection for lost.

**Coming back.** The game opens a new connection at once, then every few seconds, for up to 10
minutes, and says "Reconnecting" meanwhile. The relay recognises the player by the token it gave
them (`welcome`) and sends every turn they missed (`catchup`), and the game runs those quickly to
catch up. Orders are numbered, and any that had not come back in a turn when the connection dropped
are sent again, if they are less than 20 s old. The relay counts each once.

**Waiting.** The relay stops the clock while a player is away: a drop shorter than 2 s does not
stop it (`PAUSE_GRACE_MS`), and after 60 s (`RECONNECT_WAIT_MS`), or 3 minutes in all over the match
(`MAX_WAIT_MS`), the match goes on. It waits the same way for a player who is there but has yet to
catch up: one whose game is still loading, or who reloaded the page and plays the match again from
its start. It does not wait for a player who is out of the match, or once the match is decided.
Everyone sees who the match waits for, why, and for how long (`paused`, `resumed`).

**The AI takes over** for a player who leaves, or whom the match has waited for long enough. The
relay puts a handover in a turn (`{ player, control: "ai" }`), and from that tick every game runs the
same AI for that player's units, as it does for the computer's in a match offline: its orders come
from the world alone, so nothing more crosses the network. When the player is back and has caught
up, another handover gives them their army back.

**Slow machines.** Pings say how far a game has played. When one that is connected falls 3 s
behind, the relay runs the clock slower, down to half speed (`pace`), so that its player can still
play; 10 s behind, it waits for them.

**In the browser** the match runs in a worker, as a match offline does, so that a slow tick late in a
big match does not hold up a frame (`net::handover`). The page keeps the connection it opened and
hands each message on; `?worker=off` keeps the whole match on the page.

**In a hidden browser tab** no frames run, but the worker goes on: looking at another tab holds
nobody up. Where the match runs on the page, a small worker's timer keeps it going (`net::ticker`).
The page's own timers would not do: Chrome slows them to one a minute once a tab has been hidden for
five.

**When the relay restarts**, which it does each time the website is published, every connection
closes. The turn log is stored as it goes, and in a quiet stretch the number of the next turn every 20
turns, so the relay goes on from past the last number that it can have used. Each game reconnects by itself.

Restarting the game, or reloading the page, during a match also takes the same seat again: the
game saves the seat (`net::Seat`) in `online-seat.json` on the desktop and in the browser's storage
on the web, and the host's page address changes to the match's join link so that a reload rejoins.
A page that loads a newer version of the game than the match started with is turned away, since it
would play another match.

## The waiting room

A match starts only when every seat is taken and every player is ready (`ready`); the relay then
counts down 3 s (`countdown`, `COUNTDOWN_MS`) and anyone who un-readies or leaves stops the count.
On the web, picking "Friends online" on the setup page opens a waiting room: the seats, who is
ready, the invite link (`/#join=<id>`) and a Ready button. The invite link opens a page that says
whose match it is and on which map, asks for a name and joins. The desktop game is ready as soon as
it joins.

A player who leaves the waiting room gives up their seat at once; one whose connection drops keeps
it for 30 s (`WAITING_SEAT_MS`), while the game reconnects. New players take the lowest free seat, so the host is always Blue.

## The lobby, and co-op

A match whose settings say `lobby` can still be changed while its players wait. Its host, the player
who made it, sends `setup`: another map, other rules, more or fewer players a side, and which seats
are AIs'. Any player may send `move` to take a free seat, or an AI's, which then gets theirs, so
friends choose whether to play on one side or against each other. After either, nobody is ready
until they say so again. Giving a player's seat to an AI turns that player out. When the host goes,
the next player is host. What a host asks for that cannot be is left as it was, and everyone is sent
how the match stands (`setup`, `players`, and `seated` for whoever has another seat).

**AIs in seats.** A seat's AI (`PlayerInfo.computer`: a level and a strategy) is settled as the match
starts. From tick 0 every game runs it for itself (`Lockstep::computers`), like the AI that takes over
for a player who leaves, so it costs the network nothing, and the relay neither waits for it nor
counts it as someone there. A rematch keeps the AIs. A game says with its `hello` that it plays them
(`lobby`), and one that does not, being older, is turned away from such a match.

**The screen.** `assets/web/lobby.js` is one screen for every match, alone or online: a row for each
seat, the map, the rules and Start. Alone (`#lobby`), Start opens the match against the AIs. Giving a
seat to a friend opens the game's online page (`?online=&host&lobby`), which shows the same screen
over the loading page while friends arrive. From then on the relay has the match: the screen asks it for
each change (`simLobbySend`, sent on by `src/app/online.rs`) and shows what it answers. The host's
Start is their word that they are ready. The site's Play links (`#play`) open it while `[lobby]` in
`data/site.toml` has `on = true`; with `on = false` they open the older setup form.

Alone, the same choices are `--seats`, or `?seats=` (`src/seats.rs`): who plays each seat, and as what.

**Who starts where.** Every start a map has, for whatever size, has a number, from north to south and
from west to east in a row (`MapSource::every_start`). Each seat takes one of them: the map's own for the
size, unless the host gives them others, by clicks on the map's picture or by number. The match then
says so in `starts`, one number a seat (`MapSource::at_starts`): in the settings online, in `--starts` and
`?starts=` alone, and in replays and saved matches. A start belongs to the seat, so a player who changes
seats changes starts, and another map or size goes back to the map's own. The page knows where the
starts are from `assets/web/map-starts.js`, which a test holds to the maps.

## Factions

Each player picks their own: on the setup page or the invite's page, and again in the waiting room,
where everyone sees who plays what. On the desktop it is `--faction <id>`. The pick goes to the relay
with the game's `hello`, or as `faction` from the waiting room, and is kept with the player's seat, so
it survives a reload, and a rematch starts with it. Whoever changes theirs is no longer ready, so
nobody can switch as the match starts. The relay's `start` lists the players with their factions
(`PlayerInfo`), and every game builds its world from that (`OnlineMatch::scenario`).

The browser remembers the faction last picked. In Quick Match each player picks before or during the
search or on the offer itself, and learns the other's only once both have accepted, so that nobody turns down a match over it.

## Quick Match

One button finds an opponent: a 1v1 against whoever else is looking, on a map picked at random.
**It is off until `on = true` under `[quick_match]` in `data/site.toml`**, the only switch. While it is
off, `examples/site.rs` leaves everything between `<!--quick-match-->` and `<!--/quick-match-->` out of
the landing page and the privacy page, and publishes neither `quick-match.js` nor `quick-match.json`,
without which the server answers that there is no Quick Match.

1. The page (`assets/web/quick-match.js`) opens a WebSocket to `/api/quick` and searches. One Durable
   Object (`server/src/quick.ts`) pairs whoever has waited longest with someone in the same part of the
   world, or failing that anyone.
2. Both are offered the match and have 30 s to accept: someone may have walked off while they waited.
   Whoever declines or misses it stops searching, and the other goes on, first in line.
3. Once both accept, the server makes the match with both seats taken, near one of them, and gives each
   page its seat's token. The page opens the game, which takes that seat, ready, and the match starts
   when both are in. If one is not there within 90 s (`ARRIVE_MS`), or leaves, the match ends and the
   other's page searches again.

**Names.** Players who meet here never typed their names: the server gives each two words from its own
lists (`server/src/names.ts`), such as "Quiet Heron", so there is nothing to filter. The page shows it,
asks for another when the player clicks New name (`rename`), and keeps it as the two words' places in
the lists. The server takes no typed name from a page or a game, and never gives both players the
same. The match is marked `strangers` in its settings, which only Quick Match can do and a rematch
keeps, and in such a match typed chat is off until a player turns it on (see below). In a match with
friends, names are still typed.

The search goes on during a match against the AI opened from it (`&quick=1` in the address), so nobody
has to sit and wait. The match's version is the published site's own (`quick-match.json`), not the
page's: both players load the game afresh, so both get that one. It is for the website only; the
desktop game has no Quick Match. A match counts towards the 2 a minute and 10 an hour that one address
may open. Ratings (below) do not choose who meets whom, so a beginner can meet a veteran.

To try it locally: set `on = true`, `trunk build --release --public-url /`, `cargo run --release --example
site -- dist`, then `npx wrangler dev` in `server/`, and open http://127.0.0.1:8787 in two windows.

## Chat and pings

Enter opens a chat box under the minimap, and H pings the spot under the pointer, on the ground or
the minimap: "Look here", with Alt "Attack here", and with Shift "Help here". In a team match both
go to the player's team; Shift+Enter, or Tab while typing, writes to everyone instead. In a 1v1 both
go to the opponent. A ping shows for 6 s on the ground and the minimap in its player's color, plays
the alert chime, and is where Tab jumps next.

Against an opponent from Quick Match only pings work at first: what the other types does not show, and
Enter says that chat is off. "Chat with opponents from Quick Match" under Settings, Sharing turns it
on, and each player sees the other's lines only with their own switch on. The game does this, not the
relay, which passes lines on as ever.

They go through the relay beside the match (`chat` and `mark`, `net::talk`), in no turn, checksum,
replay or storage, so they cannot affect how a match plays. The relay sends a team's lines only to
that team's players, takes out control characters, cuts a line at 200 characters, and drops what a
player sends past 8 in 10 s; the game stops at 6 and says so. Whose chat and pings show (everyone,
my team, nobody) is in the menu under Settings, Sharing. A player who reloads the page loses the
lines from before.

## Results

The relay plays nothing, so it asks the games. From the tick a match is decided, each game says who
won in its pings (`result`: `"blue"`, `"red"` or `"draw"`), and the relay settles it
(`server/src/results.ts`) once every player still there has said the same, or those who are there
have and the others stay away. A match also ends with everyone gone. What is kept is the
winning side (`winner`: 0 for Blue, 1 for Red or `"draw"`) and `how`:

| How | When |
| --- | --- |
| `played` | The games say so, and agree. |
| `left` | A side left for good while the match was on, so the other won. If both did, the first to go lost. |
| `unfinished` | Nobody won: someone left in the first two minutes, or both dropped within 10 s of each other. |
| `disputed` | The games said different things, or one played on past the end another claimed. |

The result goes in the match's record (`result` in `/api/matches/:id`) whether or not anyone is signed in.

## Accounts, match history and ratings

Signing in is for players who want a history of their matches and a rating; nobody else needs to.
**It is off until `on = true` under `[accounts]` in `data/site.toml`**, the only switch on the site:
`examples/site.rs` then publishes `accounts.json`, which tells the server, and `ratings/`, and keeps what the pages
have between `<!--accounts-->` and `<!--/accounts-->` instead of `<!--no-accounts-->`. Setting it up is in
server/README.md, "Accounts".

- **Signing in** is with Google or Discord (`server/src/accounts.ts`), on the page `/ratings/`
  (`assets/web/ratings.html`). The site asks for nothing but an ID, and keeps that only as a keyed hash.
  The account's name comes from the same word lists as Quick Match's.
- **Who is who.** The browser sends the sign-in's cookie as it opens the match's WebSocket, and the
  Worker tells the match whose it is. The game itself knows nothing of it, and desktop players are
  always guests. Whoever holds a seat as the match starts has it to the end: signing in or out later
  changes nothing.
- **What is kept** is in one Durable Object (`server/src/players.ts`): every online match that a
  signed-in player played in, whoever with. Guests are "a guest" there, with their name only if the site gave it.
- **What is rated**: Quick Match between two signed-in players, and its rematches, when it was
  `played` or `left`; at most five a day between the same two. A friend could lose on purpose,
  so matches by invite go in the history only.
- **The rating** is Glicko-2 (`server/src/glicko.ts`), worked out after each match: 1500 to start, and how sure it is of
  that. One that it is not sure of yet shows with a "?". The public list shows players with five rated
  matches or more who have not turned it off.
- At the end of a rated match the relay sends each player's change (`rated`), which the end window shows.

To try it without Google or Discord: build the site as for Quick Match, with both switches on, then `node
test/pretend-sign-in.mjs` in `server/` in place of `npx wrangler dev`. It signs you in as whoever you type.

## Watching a match

`/w/<id>` is a match's page for whoever wants to watch it (`server/src/watch-page.ts`): who plays, a
preview for where the link is posted, and Watch, which opens `/?spectate=<id>`. On the desktop,
`--spectate <id>`. It works from before the match starts until the match is deleted, 30 days after it
ended.

**What watchers are sent.** The same turns as the players, `WATCH_BEHIND` turns late: 1,800, 3 minutes of
play. A watcher sees everything, so this is what keeps a player, or a friend of theirs, from using it
to cheat: what they see is 3 minutes old. It is counted in turns, so a match that waits for a player
does not catch up with itself. The relay never sends a watcher a turn sooner, whatever they ask for,
and `/api/matches/:id/replay` stops at the same turn. Once the match is over, or has been decided and its clock has stopped
(`Match.over`), the rest goes out at once, and the relay closes the connection.

**What the relay does** (`server/src/watch.ts`). Watchers' connections are kept apart from the players':
they have no seat, the match never waits for them, and the relay reads nothing of what they send but
`hello`. Once a second it sends each the turns they lack (`catchup`), after how the match stands (`live`)
and the checksums the players agreed on for those ticks (`sums`). The players are told how many are
watching (`watchers`). Watchers are not told who has dropped out or left, which gives away what is yet to
come, and they are sent no chat. At most 200 can watch one match.

**What a watcher's game does** (`net::watch`). It runs the match as a player's does, the AIs too, and
never sends an order or a checksum; it compares its world with the players' checksums, and says so if it
has parted from them. It starts by playing everything so far as fast as it can, up to the latest there
is, or with `begin=start` (`--from-start`) from the first turn. Nobody waits for it, so it can pause, play
faster until it has caught up, and catch up again (L). It keeps about a second and a half of turns in
hand, as they come ten at a time. It cannot go back, other than to the start.

As everywhere online, both must be the same build. A page loaded after the game was updated cannot watch
a match that began before.

**Its switch** is `[live_watching]` in `data/site.toml`. While it is off, players are not offered the
link, but every match can be watched by whoever makes the address themselves. To be offered it in one
browser, open `/#try-watching` there (`/#try-watching=off` undoes it); on the desktop, set
`CALCULUS_BELLI_TRY_WATCHING`.

## When online play is full

The relay runs on a plan that allows only so much a day (server/README.md, "How many players it can
take"). Past that, a game that hosts, joins or reconnects, an invite's page and Quick Match all say that online play is
full for today and when it opens again. Matches against the AI need no relay.

## Rematch

Once a match is decided for everyone in it, its clock runs on for three minutes and then stops
(`RESULT_MS`), so a result left on the screen costs nothing. Chat and Rematch still work.

When the match ends, Rematch asks the relay for another match with the same players: it makes it
the first time anyone asks (sides swapped, seed plus one) and tells everyone (`rematch`), who see
"Cody wants a rematch". Each player's seat and token carry over, so joining it needs no new
handshake; the game reloads into its waiting room already ready.

## Not yet

Saving the online match's replay from the game. The relay's own copy of the match
(`/api/matches/:id/replay`) lacks what the AIs ordered. Going back in a match being watched.

## Testing it

```bash
cd server && npm test                 # fake clients: drops, silence, slow machines, a restart
npx wrangler dev                      # then, from the repository's root:
RELAY_URL=http://127.0.0.1:8787 cargo test --release --test online_test
```

The second plays real games through the relay, some across a proxy that delays everything
unevenly or goes silent (`tests/support/bad_network.rs`).

Every night CI also plays whole matches in real browsers against a copy of the site on its own machine
(`scripts/browser_matches.py`, the job "Whole matches in browsers"): Chromium and Firefox find each
other with Quick Match and play until a commander falls, and Chromium, Firefox and Safari's engine each
play the AI. By hand: `gh workflow run ci.yml -f run=browser-matches`.
