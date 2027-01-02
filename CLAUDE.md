# Working on Calculus Belli

A real-time strategy game in Rust: a deterministic simulation, a wgpu renderer over it, and a
browser build of both at https://calculusbelli.com. This page is the rules and where to look. The
details are in the documents it names.

## Where things are

| Path | What it holds |
| --- | --- |
| `crates/sim-core/` | The simulation, the AI, replays and the campaign. No drawing, no clocks, no floats. `sim/world.rs` is the match and its tick, with each step in `sim/world/`; `sim/production/` is building and the economy; `ai/` is what the AI does, by subject. |
| `crates/sim-balance/` | The balance model, the soak, the fuzz runs and the determinism tests. |
| `src/` | The game: drawing (`render/`), input, sound, menus, online play (`net/`). `app/` is the program around them: options, the window, a match in it. |
| `server/` | The Cloudflare Worker: the website, the online relay, shared replays. |
| `data/` | Units, factions, balance targets, maps, scenarios, lessons, campaign, site settings. |
| `scripts/`, `.github/workflows/ci.yml` | What CI runs. `ci.yml`'s first comment says what runs when. |

New tests of the simulation alone go in `crates/sim-core/tests`, tests of balance in
`crates/sim-balance/tests`, and only tests that need the game in `tests/`. Tests run in their own
crate's directory, so read data with `include_str!`.

## Rules

- **The simulation is deterministic.** Every platform must reach the same checksum. In
  `sim-core`, use fixed-point numbers (`math::fp`), never floats, `HashMap`, `HashSet`, or a
  clock; clippy refuses them. Loop over `SimWorld::units`, which is sorted, never over `hecs`
  queries whose order could matter.
- **A new field that can change a later tick goes into the checksum**
  (`SimWorld::compute_checksum`), with a test beside the others in `determinism_test.rs` that
  changing it changes the checksum. A new component also goes in `sim/ecs_copy.rs`.
- **Saved matches hold the whole simulation** (`sim-core/src/save.rs`). A field added to anything
  saved (the world, a component, the AI, the campaign's director) needs `#[serde(default)]` if older
  saves can do without it, or they no longer open. `save_test.rs` checks that a match goes on the
  same from a save.
- **Every stat has a source.** A number in `data/units.toml` comes from the model or from a target
  in `data/balance_targets.toml`, and a test fails for one with neither. Never copy one from
  another game. See `docs/how-balance-works.md`, then `BALANCE.md`.
- **Weapons never sit idle.** A unit fires at any valid target in reach while it follows orders.
- **No other game's name** outside `PROVENANCE.md`. CI checks `.github/denylist.txt`.
- **Do not run `cargo fmt`.** The code is not formatted by rustfmt, and it would rewrite
  every file. Match the lines around yours.
- **Unit pictures follow the models.** After changing a model, redraw every faction's
  portraits with `examples/portrait_sheet.rs` (its first comment says how); a test fails until
  they match.
- **A faction looks and fires like itself.** Its units, shots, wakes and blasts follow one idea: the
  Garrison's block, the Directorate's ring, the Breakers' pair (`docs/faction-design.md`).
- **The privacy page says what is so.** A change to what the site or the game sends, stores or shows
  others changes `assets/web/privacy.html` as well.
- **Look at what you draw.** For anything visible, compare before and after with
  `scripts/polish_views.sh`, and keep to `docs/frame-budget.md`.

## Checking a change

Building needs `libasound2-dev` and `libudev-dev` on Linux, and the Rust version `ci.yml` pins
(`RUST_VERSION`): clippy differs between versions.

```bash
cargo test --release -p sim-core --test combat_test    # the tests near your change
cargo clippy --all-targets -- -D warnings
cargo run --release -- --soak 20                       # AI matches, replayed and checked
cargo run --release -- --fuzz 8 --seed 1               # the same with random orders mixed in
scripts/tick_cost.sh                                   # what a tick costs against main
cargo run --release -p sim-balance --example match_checksums   # before and after a refactor: must not differ
```

The full suites take many minutes; push the branch and let CI run them. A change to a match's
course (movement, targeting, the AI) can shift balance, so check `balance_test` and a soak too.
Changes to the page need `trunk build` and `scripts/browser_smoke.py`.

Merging to `main` publishes the website. If something fails on `main`, CI's "Report a failure"
job tells the owner.

## Where to read more

| For | Read |
| --- | --- |
| How every mechanic works today, in plain English | `docs/design-document.md`. A change to a rule changes its section there; after changing units, run `python3 scripts/design_tables.py` |
| How the game should play | `GAME_SPECIFICATION.md`. It is long: search it for the section |
| How the engine is built | `SPECIFICATION.md` |
| Numbers | `docs/how-balance-works.md`, `BALANCE.md` |
| A T4 unit, a campaign level, a map | `docs/adding-a-t4-unit.md`, `docs/adding-a-campaign-level.md`, `docs/map-files.md` |
| Online play, the relay | `docs/online-play.md`, `server/README.md` |
| Each faction's look and weapon effects | `docs/faction-design.md` |
| Drawing cost, timing on a real card | `docs/frame-budget.md`, `tools/gpu-runner/README.md` |
| Rule checks and the fuzzer | `docs/fuzzing.md` |
| Website text, search engines, media | `docs/website-seo.md` |
| The trailer, clips, screenshots | `docs/launch-media.md` |
