# The website and the online match relay

One Cloudflare Worker serves both, at https://calculusbelli.com: the website's files are static
assets (trunk's build in `../dist`, see `[assets]` in `wrangler.toml`), and only `/api/*` runs the
relay's code. One address means the game in the browser reaches the relay with no other domain to
trust, and a player's saved settings and replays stay with the one site.

Online matches are deterministic lockstep: every player's machine runs the whole simulation, and
this relay only passes orders between them. It is a Cloudflare Worker with these Durable
Objects:

- **Match** (`src/match.ts`), one per match. It holds each player's WebSocket and closes a turn
  every 100 ms (one simulation tick), stamping each order with its sender's slot and sending the
  turn to everyone. It keeps the turn log, so a player who drops can come back and catch up, and
  the log downloads as a replay. Every 100 ticks the players send a world checksum, and the match
  has everyone go back to where they agreed if they differ. It holds the clock for a player who
  drops out, and hands their units to the AI if they stay away (docs/online-play.md).
- **Lobby** (`src/lobby.ts`), one in all, listing matches that are waiting for players.

**QuickMatch** (`src/quick.ts`), one in all, pairs players who look for an opponent, while
`data/site.toml` has Quick Match on (docs/online-play.md).

Three more keep the world tally (`src/world.ts`), the crash reports (`src/crashes.ts`) and the
player counts (`src/counts.ts`).

The game's half is `src/net/` in the Rust crate. The message types are in `src/protocol.ts` and
`src/net/protocol.rs`; change both together.

## Deploying it

CI deploys it on each push to `main`, once every required check passes (the Publish job in
`.github/workflows/ci.yml`): it builds the site into `dist/`, then runs `npx wrangler deploy` here.
That needs two repository secrets, set once in the repository's Settings > Secrets and variables >
Actions:

- `CLOUDFLARE_API_TOKEN`: a token made from the "Edit Cloudflare Workers" template, with the
  calculusbelli.com zone included (it adds the custom domain on the first deploy). It can do
  without R2: see "The token's permissions" below.
- `CLOUDFLARE_ACCOUNT_ID`: the account's id, shown on the Workers & Pages overview.

By hand, with Node.js 20 or later (Durable Objects with SQLite storage work on the free Workers
plan), after building the site into `../dist` (`trunk build --release --public-url /`, then
`cargo run --example site -- dist`):

```sh
cd server
npm install
npx wrangler login     # opens a browser to sign in to Cloudflare
npx wrangler deploy    # serves https://calculusbelli.com, and https://calculus-belli.<you>.workers.dev
```

### Shared replays: the R2 bucket (once, by hand)

Shared replays (`src/replays.ts`) are kept in an R2 bucket called `calculus-belli-replays`, bound
as `REPLAYS` in `wrangler.toml`. It was made on 2026-12-22, private: the Worker serves the files.
In another account:

1. In the Cloudflare dashboard, open **R2 Object Storage** and **Create bucket**, named exactly
   `calculus-belli-replays`, location Automatic, storage class Standard, public access off. The
   free tier holds 10 GB; a replay and its picture are about 0.5 MB.
2. For the first deploy with the binding, give the deploy token **Account > Workers R2 Storage >
   Read**, with which wrangler looks the bucket up. The "Edit Cloudflare Workers" template includes
   more, Edit.

Or from this folder: `npx wrangler login`, then `npx wrangler r2 bucket create calculus-belli-replays`.

### The token's permissions

Once the live Worker has the `REPLAYS` binding, remove **Workers R2 Storage** from the deploy token.
That permission covers every bucket in the account, and wrangler does not use it: it sees the same
binding on the live Worker and asks nothing about the bucket. The Worker reads and writes replays
through the binding, not with the token.

Edit the token's permissions rather than making a new one, so that its value, and the crash list's
key made from it, stay the same. If the binding's name or bucket changes, add
Workers R2 Storage > Read again for one publish. A deploy that Cloudflare refuses
fails the Publish job and leaves the live site as it was.

When a replay is shared, `src/press.ts` checks it and draws its link preview, a battle plan of the
match (`src/plan.ts`), from the orders in it. It runs in a Durable Object because the free Workers
plan gives a Worker 10 ms of processor time a request, and drawing takes about 100. Players never
upload a picture, so nobody can put one of their own on the site's address.

A replay plays only with the unit data it was recorded with. Its page compares that with
`units-hash.txt`, which `examples/site.rs` writes for the site's game, and says so when they
differ. Changes to the game's code alone are not caught there.

Then play with `--online https://calculusbelli.com` (below). The relay itself needs no secrets,
keys or environment variables; only the crash list has a key, which publishing sets.

## Playing through it

Desktop, one player hosts and the other joins with the id the host's terminal prints:

```sh
sim-engine --online https://calculusbelli.com --host --map stillwater --name Cody
sim-engine --online https://calculusbelli.com --join <id> --name Sam --faction breakers
```

The host's `--map`, `--seed`, `--teams` and `--fog` set the match. On the website, pick "Friends
online" on the setup page: it opens a waiting room with an invite link (`/#join=<id>`) to send. The
same as page parameters: `?online=<address>&host&map=stillwater&name=Cody` and
`?online=<address>&join=<id>&name=Sam&faction=breakers`. The first seats are Blue and the rest Red. The match starts
once every seat is taken and everyone is ready, after a 3 s countdown; see docs/online-play.md.

Both players need the same build: the relay turns away a client whose game version or unit data
differ from the host's. The version ends in a hash of the simulation's source, so any change to it
counts.

## Crash reports

When the game crashes in a browser, the page tells the player and sends a report
(`assets/web/crash-reports.js`, whose first comment says what goes in one and what never does).
Players can turn that off in the settings, under Sharing. The Worker gathers the same crash into
one row. The list is not public, since a report's words are free text and could name somebody. To
read it, sign in to Cloudflare: **Durable Objects**, the `CrashLog` namespace, **Data Studio**, the
object named `crashes`, then

```sql
SELECT * FROM crashes ORDER BY last DESC;
```

`GET /api/crashes?hours=168` lists them too, for the nightly check, with the key that
`scripts/crash_list_key.sh` makes from `CLOUDFLARE_API_TOKEN`. After changing that token, publish
again (`gh workflow run ci.yml -f run=pages`), or the check is refused.

Each night CI opens an issue for the new ones (`scripts/report_crashes.sh`; by hand,
`gh workflow run ci.yml -f run=crashes`). Those issues are as public as the repository. A panic's message names its line in the source. Anyone can
send a report, so read what one says as a quotation.

## Player counts

How many people are playing now and what they do, and how many arrive, open a match, give orders
in it and finish it, so that it shows whether they play or only look, and where they give up. The page sends what happened (`assets/web/player-counts.js`; the game tells it
through `src/player_counts.rs`), and the Worker adds it to the day's sums (`src/counts.ts`, one
Durable Object named "counts"). The sums hold nothing about anyone, and nothing is saved on the
player's device. Players can turn it off in the game's menu, under Sharing, or on the privacy page,
which turns GoatCounter off too. Neither stops Cloudflare's Web Analytics, which Cloudflare adds to
every page while it is on in the dashboard; the privacy page says so. Only the published site counts.

The private page `/counts/` shows them. All it can change is whether your own connection counts. Its link has a key, which the Worker made itself. To find
it, sign in to Cloudflare: **Durable Objects**, the `PlayerCounts` namespace, **Data Studio**, the
object named `counts`, then

```sql
SELECT link FROM private_page;
```

Save the link. `https://calculusbelli.com/counts/?key=…` opens it too; the page then moves the key behind
the `#`, which browsers don't send to servers. Anyone who has it can read the counts: if it gets out, `DELETE FROM private_page;`
and the next count or look makes another.

"Playing now" takes no ID: an open game in view says so as it starts and every five minutes after, so as
many are playing as said so in the last five. Whoever leaves stays in it for up to five minutes, and
someone who opens a second page is in it twice. Matches count as "really played" once five minutes of
them had an order in each.

To leave yourself out, tick "Leave this connection out of the counts" there, from each network you
play on, and again when its IP address changes. An IPv6 network counts as one by its first half. Only a
hash made with the page's key is stored, so a new key needs it ticked again. It covers these counts
alone: the switch on the privacy page also stops GoatCounter, for one browser.

To tell where visitors come from, post links with a name each, such as
`https://calculusbelli.com/?from=reddit` (letters, digits, `-` and `_`; `utm_source` and `ref` work too).
The page takes it out of the address at once.

**The privacy page** (`assets/web/privacy.html`, `/privacy/`) tells visitors what the site keeps and
for how long. Anything that changes what is sent or stored changes that page too, and its date.

## How many players it can take

Cloudflare's free plan allows the whole account so much a day, from midnight to midnight UTC, and every
Worker in the account shares it ([Durable Objects](https://developers.cloudflare.com/durable-objects/platform/pricing/),
[Workers](https://developers.cloudflare.com/workers/platform/limits/#daily-requests), read on
30 December 2026). The site's files are free and unlimited, so what counts is:

| Allowed a day | A half-hour online match, 1v1 | Half an hour against the AI | So at most, of that alone |
| --- | --- | --- | --- |
| 100,000 rows written | about 2,600 | about 6 | 38 matches |
| 13,000 GB-s of Durable Objects | 230 (128 MB for as long as it is played) | next to none | 56 matches |
| 100,000 requests to the Worker | about 40 | about 17 | 5,900 matches against the AI |

The rows are nearly all orders: each turn that has any is stored as it closes, so that a match survives a
restart. The figure is for 45 orders a minute from each player; busier players use more. Past the
allowance Cloudflare refuses every Durable Object, so online matches, Quick Match, shared replays and the counts stop
until midnight UTC, and players are told so (`src/full.ts`). The site and matches against the AI go on.

The Workers Paid plan, 5 dollars a month, has no daily limits. It includes about 1,700 half-hour matches a
month, and each one more costs about 0.3 cents, so 10,000 in a month come to about 31 dollars. Under Billing, Spend limits, in
Cloudflare's dashboard, Durable Objects can be given a most to spend.

What keeps the cost down: Cloudflare holds the players' sockets, so that a waiting room or a result left on
the screen uses no time (`Match.sockets`); a decided match stops its clock after three minutes (`rest`); the world
tally and the player counts write many players' reports together; and the home page asks for the tally
every two minutes, only while it is looked at.

Watching costs nearly nothing ([docs/online-play.md](../docs/online-play.md), "Watching a match"): the match's object is awake for its players anyway,
what it sends out is free, and Cloudflare answers watchers' pings without it (`setWebSocketAutoResponse`).
Opening a match to watch is one request and its `hello` a twentieth of one. Once a match is over its
watchers are sent the rest and let go. With `--watchers 20`, the crowd below put 400 watchers on 20 of its 40 matches: no
more rows, one message more each, and turns as punctual as without them.

`node test/crowd.mjs --matches 150 --visitors 600 --seconds 50` plays that many matches at once, half of
them through Quick Match, on a relay on this machine, and says whether every turn and order came on time and
what it all used. On four cores 300 at once kept time. That is one processor for all of them; on
Cloudflare each match has its own. Never point it at the live site.

## Security headers

`assets/web/_headers` tells browsers which scripts may run on the site's pages and what they may
connect to (a Content-Security-Policy), and that no other site may show them in a frame. Cloudflare
applies it to the site's files; the Worker's own pages repeat it (`src/headers.ts`, compared by a
test). `trunk serve` sends none of it, but `scripts/browser_smoke.py` and `npx wrangler dev` do.

- A new script, picture or connection from another address needs that address there, or browsers
  block it. The two counters are there: GoatCounter (`gc.zgo.at`, `calculusbelli.goatcounter.com`)
  and Cloudflare Web Analytics (`cloudflareinsights.com`), which Cloudflare adds to pages itself.
- On the published site, `?online=` and `?replay=` reach only the site itself. For a relay
  or a replay elsewhere, use the desktop game or a local build.
- Scripts written in the pages are allowed (`'unsafe-inline'`), so it does not stop
  markup put into a page. Text from players must still go in as text, never as HTML.

## Accounts

Players can sign in with Google or Discord for a match history and a rating (`src/accounts.ts`,
`src/players.ts`; how it works is in docs/online-play.md, "Accounts, match history and ratings"). It is
off until these steps are done. Neither Google nor Discord charges for this.

1. **Google.** In the [Google Cloud console](https://console.cloud.google.com/), make a project, open
   **Google Auth Platform** and give the app's name, a support email and the audience **External**. Under
   **Branding**, give the home page `https://calculusbelli.com`, the privacy policy
   `https://calculusbelli.com/privacy/` and the authorized domain `calculusbelli.com`. Under **Clients**,
   create a client of type **Web application** with the redirect URI
   `https://calculusbelli.com/api/account/back/google`. Under **Audience**, press **Publish app**: until
   then only test users can sign in. The only scope asked for is `openid`.
2. **Discord.** In the [developer portal](https://discord.com/developers/applications), make an
   application, and under **OAuth2** add the redirect `https://calculusbelli.com/api/account/back/discord`. The
   client ID and secret are on the same page. The only scope asked for is `identify`.
3. **The Worker.** In the Cloudflare dashboard, open the Worker, **Settings**, **Variables and Secrets**, and
   add four of type **Secret**: `GOOGLE_CLIENT_ID`, `GOOGLE_CLIENT_SECRET`, `DISCORD_CLIENT_ID` and
   `DISCORD_CLIENT_SECRET`. Publishing leaves them as they are. With one pair missing, only the other
   way to sign in is offered.
4. **The switch.** Set `on = true` under `[accounts]` in `data/site.toml`, give the privacy page a new
   "Last changed on" date, and merge.

`GET /api/account` then answers `"with":["google","discord"]`. To turn it off again, set `on = false`:
what is stored stays, and accounts unused for two years still go.

Everything is in one Durable Object, `Players`. Deleting its storage deletes every account. IDs are kept as hashes made
with a key that is in there too, so they cannot be moved without it.

## How long matches are kept

A match deletes itself, names and orders and all, 30 days after it ended (`KEPT_MS` in
`src/match.ts`); one that nobody joins, 30 days after it was opened and found abandoned. Cloudflare
can restore a deleted one for up to 30 days more. The privacy page says both.

Matches stored before 29 December 2026 have nothing set to delete them until something wakes them.
`gh workflow run ci.yml -f run=tidy-matches` wakes every one (`scripts/tidy_matches.sh`). It is
needed once, after this first goes live, and does no harm again.

## Running it locally

```sh
cd server
npm install
mkdir -p ../dist                     # the site's files: empty is fine for the relay alone
npx wrangler dev                     # the relay at http://127.0.0.1:8787
npm test                             # two fake clients play through it (starts its own wrangler dev)
npm run check                        # type check
```

With `wrangler dev` running, the Rust side's end-to-end test plays two real clients through it:

```sh
RELAY_URL=http://127.0.0.1:8787 cargo test --release --test online_test
```

`npx wrangler dev --var COUNTDOWN_MS:300 --var OPENED_PER_MINUTE:100 --var OPENED_PER_HOUR:100`
shortens the start countdown for it, and lets it open as many matches as it needs. Add
`--var WATCH_BEHIND:30` to keep watchers 3 seconds behind instead of 3 minutes, which its test of watching needs.

## Routes

| Route | What it does |
| --- | --- |
| `GET /api/health` | Whether the relay is up, and its protocol version |
| `GET /api/matches` | Matches waiting for players |
| `POST /api/matches` | Make a match: `{ name?, settings }`, the settings at most 16 KB; 2 a minute and 10 an hour per address, rematches not counted |
| `POST /api/matches/tidy` | Wake stored matches, with the crash list's key (`scripts/tidy_matches.sh`) |
| `GET /api/matches/:id` | One match's state |
| `GET /api/matches/:id/ws` | The WebSocket a player plays through |
| `GET /api/matches/:id/watch` | The WebSocket someone watches it through, 3 minutes behind the players (`src/watch.ts`) |
| `GET /api/matches/:id/replay` | The turn log as far as watchers may see it, as a replay |
| `GET /api/host?settings=&name=` | Make a match and join it in one WebSocket |
| `GET /api/account?before=` | Who is signed in, with their rating and a page of their matches, or the ways to sign in |
| `GET /api/account/sign-in/google`, `/discord` | To Google or Discord, and back by `/api/account/back/google` or `/discord`; 20 a minute per address |
| `GET /api/account/data` | Everything the account holds, as JSON |
| `POST /api/account/rename`, `/listed`, `/sign-out`, `/delete` | Another name, `{ listed }` for the public list, `{ everywhere? }`, and the whole account gone; from the site's own pages only |
| `GET /api/ratings` | The public list, cached at the edge |
| `GET /api/world` | The world tally's totals and its last 24 hours, cached at the edge for 10 s |
| `POST /api/world/report` | A match's running totals: `{ match, tick, totals }` |
| `GET /api/world/report` | The same, as the one message of a WebSocket (the desktop game) |
| `POST /api/counts` | What happened, added to the day's sums: `{ events: [{ event, mode?, nth?, detail? }] }`, at most 40 |
| `GET /api/counts?days=` | The sums, with the private page's key |
| `POST /api/replays` | Share a replay: the file's bytes, at most 2 MB, in; `{ id, url }` out. The same replay always gets the same link; 30 new shares an hour per address |
| `GET /api/replays/upload` | The same, as one binary message on a WebSocket (the desktop game) |
| `GET /w/:id` | A match's page for those who want to watch it: link preview, the sides, and Watch (`/?spectate=:id`) |
| `GET /r/:id/preview.png` | Its picture, 1200 x 630, for the link preview |
| `GET /r/:id` | A shared replay's page: link preview (title, picture), the sides and result, Watch and Download |
| `GET /r/:id/replay.simreplay` | A shared replay's file, which Watch plays (`/?replay=/r/:id/replay.simreplay`) |

## The world tally

Four totals across every match anyone has played: units built, units destroyed, commanders
fallen, strategic missiles launched (`src/world.ts`, one Durable Object named "world"). The home
page shows them as odometers, and the match summary says what the match added.

A game reports its match's running totals every 5 minutes of play and once at the end
(`src/world_tally.rs`): matches against the AI, campaign levels and online matches, not
watched matches, replays, the tutorial or test runs. Players can turn it off in the game's
menu, under Sharing. Reports are cumulative, so a resend, or each player of an online match
reporting the same match (`m:<id>`), counts once. Each increase is capped at what a match could
make in the time it says has passed and in the time since it was first heard of, and each
address may send 20 reports a minute. Online reports count only for a match the relay knows.
