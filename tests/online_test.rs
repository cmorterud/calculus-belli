//! Two players of an online match, in one process, through a real relay: one hosts, the other
//! joins, both give orders (one also tries to order the other's commander), and after 25
//! seconds of play both worlds must be the same and the relay must have seen no desync.
//!
//! Needs a relay: start `npx wrangler dev` in server/ and run with
//! `RELAY_URL=http://127.0.0.1:8787 cargo test --release --test online_test`. Without
//! RELAY_URL it does nothing.
#![allow(clippy::disallowed_types)]

use std::time::{Duration, Instant};

use sim_engine::math::fp::{Fp, Vec2Fp};
use sim_engine::net::protocol::{build_version, MarkKind, MatchSettings};
use sim_engine::net::talk::{Heard, Said};
use sim_engine::net::{Connecting, Join, OnlineMatch, Step, Waiting};
use sim_engine::replay::MapRef;
use sim_engine::sim::commands::SimCommand;
use sim_engine::sim::components::{PlayerId, Team};
use sim_engine::sim::scenario::Scenario;
use sim_engine::sim::world::SimWorld;

#[path = "support/bad_network.rs"]
mod bad_network;

use bad_network::BadNetwork;

const TICKS: u32 = 250;

struct Player {
    online: OnlineMatch,
    world: SimWorld,
    opening: Vec<SimCommand>,
}

fn wait(mut connecting: Connecting, mut news: impl FnMut(Waiting)) -> OnlineMatch {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        connecting = match connecting.poll().expect("the wait goes on") {
            Step::Started(online) => return *online,
            Step::Waiting(connecting, seen) => {
                seen.into_iter().for_each(&mut news);
                connecting
            }
        };
        assert!(Instant::now() < deadline, "the match did not start");
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn two_players_stay_in_step_through_the_relay() {
    let Ok(server) = std::env::var("RELAY_URL") else {
        eprintln!("RELAY_URL is not set: skipping the online test");
        return;
    };
    let (host, guest) = start_pair(&server, 11);
    assert_eq!((host.player.0, guest.player.0), (0, 1));
    assert_eq!(host.settings, guest.settings);

    let mut players: Vec<Player> = [host, guest]
        .into_iter()
        .map(|online| {
            let Scenario { world, opening_commands } = online.scenario().expect("the map builds");
            Player { online, world, opening: opening_commands }
        })
        .collect();
    let commander = |world: &SimWorld, player| world.units.iter().map(|&(id, _)| id).find(|&id| world.owns(player, id)).expect("a unit");
    let (blue, red) = (commander(&players[0].world, players[0].online.player), commander(&players[1].world, players[1].online.player));
    let mut sent = [false, false];
    let deadline = Instant::now() + Duration::from_secs(60);
    while players.iter().any(|player| player.world.current_tick < TICKS) {
        assert!(Instant::now() < deadline, "the match did not reach {TICKS} ticks");
        for (index, player) in players.iter_mut().enumerate() {
            if player.world.current_tick >= 20 && !sent[index] {
                sent[index] = true;
                let east = |id| {
                    let at = player.world.unit_position(id).unwrap();
                    Vec2Fp::new(at.x + Fp::from_num(300), at.y)
                };
                let west = |id| {
                    let at = player.world.unit_position(id).unwrap();
                    Vec2Fp::new(at.x - Fp::from_num(300), at.y)
                };
                // Each sends their own commander east; the guest also tries to send the host's
                // west, which must not move it.
                let orders = if index == 0 { vec![SimCommand::Move { units: vec![blue], goal: east(blue) }] } else { vec![SimCommand::Move { units: vec![red], goal: east(red) }, SimCommand::Move { units: vec![blue], goal: west(blue) }] };
                player.online.send(orders);
            }
            player.online.poll(&player.world);
            while player.world.current_tick < TICKS {
                let Some(commands) = player.online.next_tick(&player.world, &player.opening) else { break };
                player.world.advance_tick(&commands);
                player.online.ran(&player.world);
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    // The guest pings and the host answers in chat: each hears both, themselves included.
    let mark = Said::Mark { kind: MarkKind::Attack, at: [640.0, 320.0] };
    players[1].online.talk().say(false, mark.clone());
    players[0].online.talk().say(false, Said::Text("on my way".into()));
    let mut heard = [Vec::new(), Vec::new()];
    // Give the relay time to compare the last checksums.
    let settle = Instant::now();
    while settle.elapsed() < Duration::from_millis(500) {
        for player in &mut players {
            player.online.poll(&player.world);
        }
        for (player, heard) in players.iter().zip(&mut heard) {
            heard.extend(player.online.talk().take_heard());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    for heard in &heard {
        assert_eq!(heard.len(), 2, "{heard:?}");
        assert!(heard.contains(&Heard { slot: 1, team: false, said: mark.clone() }), "{heard:?}");
        assert!(heard.contains(&Heard { slot: 0, team: false, said: Said::Text("on my way".into()) }), "{heard:?}");
    }
    let [a, b] = [&players[0], &players[1]];
    assert_eq!(a.world.compute_checksum(), b.world.compute_checksum(), "both machines play the same match");
    for player in &players {
        let status = player.online.status();
        let status = status.lock().unwrap();
        assert_eq!(status.desync, None, "the relay saw no desync");
        assert_eq!(status.error, None);
    }
    // Both commanders went east: the host's only by the host's order.
    let start = sim_engine::sim::scenario::skirmish(11).world;
    let x = |world: &SimWorld, id| world.unit_position(id).unwrap().x;
    assert!(x(&a.world, blue) > x(&start, blue) + Fp::from_num(100), "the host's commander went where the host sent it");
    assert!(x(&a.world, red) > x(&start, red) + Fp::from_num(100), "the guest's commander went where the guest sent it");
    for player in &mut players {
        player.online.leave();
        player.online.poll(&player.world);
    }
}

/// Hosts a match and joins it as a second player, returning both once it has started.
fn start_pair(server: &str, seed: u64) -> (OnlineMatch, OnlineMatch) {
    start_pair_across([server, server], seed)
}

/// `start_pair`, with the host and the guest each reaching the relay by an address of their own.
fn start_pair_across(servers: [&str; 2], seed: u64) -> (OnlineMatch, OnlineMatch) {
    start_pair_as(servers, seed, [None; 2])
}

/// `start_pair_across`, with the factions the host and the guest ask for.
fn start_pair_as([server, guests]: [&str; 2], seed: u64, factions: [Option<&str>; 2]) -> (OnlineMatch, OnlineMatch) {
    let units_hash = sim_engine::sim::blueprints::BlueprintDb::standard().content_hash();
    let settings = MatchSettings { seed, map: MapRef::Skirmish, per_team: 1, starts: Vec::new(), fog: true, strangers: false, lobby: false, version: build_version(units_hash) };
    let mut host = Connecting::start(server, &Join::Host(settings), "Host", factions[0], units_hash, None).expect("host connects");
    host.set_ready(true);
    loop {
        host = match host.poll().expect("hosting works") {
            Step::Waiting(host, Some(Waiting::Joined { match_id, .. })) => {
                let mut guest = Connecting::start(guests, &Join::Match(match_id), "Guest", factions[1], units_hash, None).expect("guest connects");
                guest.set_ready(true);
                let guest = std::thread::spawn(move || wait(guest, |_| {}));
                let host = wait(host, |_| {});
                return (host, guest.join().expect("guest waits"));
            }
            Step::Waiting(host, _) => {
                std::thread::sleep(Duration::from_millis(10));
                host
            }
            Step::Started(_) => panic!("a match of two cannot start with one"),
        };
    }
}

/// Polls both players and runs every tick that has come, until `done` says so or time is up.
fn play_until(players: &mut [Player], seconds: u64, done: impl FnMut(&[Player]) -> bool) {
    play_up_to(players, u32::MAX, seconds, done);
}

/// `play_until`, with nobody playing past tick `last`.
fn play_up_to(players: &mut [Player], last: u32, seconds: u64, mut done: impl FnMut(&[Player]) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(seconds);
    while !done(players) {
        assert!(Instant::now() < deadline, "timed out at ticks {:?}", players.iter().map(|p| p.world.current_tick).collect::<Vec<_>>());
        for player in players.iter_mut() {
            player.online.poll(&player.world);
            if let Some(checked) = player.online.go_back() {
                player.world = checked;
            }
            while player.world.current_tick < last {
                let Some(commands) = player.online.next_tick(&player.world, &player.opening) else { break };
                player.world.advance_tick(&commands);
                player.online.ran(&player.world);
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_player_who_drops_comes_back_and_the_match_waits_for_them() {
    let Ok(server) = std::env::var("RELAY_URL") else {
        eprintln!("RELAY_URL is not set: skipping the online test");
        return;
    };
    let (host, guest) = start_pair(&server, 12);
    let mut players: Vec<Player> = [host, guest]
        .into_iter()
        .map(|online| {
            let Scenario { world, opening_commands } = online.scenario().expect("the map builds");
            Player { online, world, opening: opening_commands }
        })
        .collect();
    play_until(&mut players, 20, |p| p.iter().all(|player| player.world.current_tick >= 40));

    // The guest's connection drops for 3 s, longer than the relay's 2 s grace: the relay pauses
    // the match for the host, the guest gets back in by itself and the match resumes.
    players[1].online.drop_connection_for(Duration::from_secs(3));
    let mut paused = false;
    play_until(&mut players, 20, |p| {
        let status = p[0].online.status();
        let status = status.lock().unwrap();
        paused |= !status.paused_for.is_empty();
        paused && status.paused_for.is_empty()
    });
    assert!(paused, "the host saw the match paused for the guest");
    let tick_after_pause = players[0].world.current_tick;
    play_until(&mut players, 60, |p| p.iter().all(|player| player.world.current_tick >= tick_after_pause + 150));
    play_until(&mut players, 10, |p| p[0].world.current_tick == p[1].world.current_tick);
    assert_eq!(players[0].world.compute_checksum(), players[1].world.compute_checksum(), "the guest caught up to the same match");
    for player in &players {
        let status = player.online.status();
        let status = status.lock().unwrap();
        assert_eq!(status.reconnecting, None);
        assert_eq!(status.ended, None);
        assert_eq!(status.desync, None);
    }
    for player in &mut players {
        player.online.leave();
        player.online.poll(&player.world);
    }
}

/// The relay to test against, if there is one (`RELAY_URL`).
fn relay() -> Option<String> {
    let server = std::env::var("RELAY_URL").ok();
    if server.is_none() {
        eprintln!("RELAY_URL is not set: skipping the online test");
    }
    server
}

fn player(online: OnlineMatch) -> Player {
    let Scenario { world, opening_commands } = online.scenario().expect("the map builds");
    Player { online, world, opening: opening_commands }
}

fn commander(player: &Player) -> sim_engine::sim::components::SimId {
    player.world.units.iter().map(|&(id, _)| id).find(|&id| player.world.owns(player.online.player, id)).expect("a unit")
}

/// Sends a player's commander east, and returns where it stood.
fn send_east(player: &mut Player) -> Fp {
    let id = commander(player);
    let at = player.world.unit_position(id).unwrap();
    player.online.send(vec![SimCommand::Move { units: vec![id], goal: Vec2Fp::new(at.x + Fp::from_num(300), at.y) }]);
    at.x
}

/// Plays both to the same tick, `more` on from here, and checks that they play the same match and
/// that nothing is wrong with it. Each stops there: one across a slow network is always a few
/// ticks behind the other, and would be on the same one only by chance.
fn in_step_after(players: &mut [Player], more: u32) {
    let from = players.iter().map(|player| player.world.current_tick).max().unwrap();
    let last = from + more;
    play_up_to(players, last, 60, |p| p.iter().all(|player| player.world.current_tick == last));
    assert_eq!(players[0].world.compute_checksum(), players[1].world.compute_checksum());
    for player in players {
        let status = player.online.status();
        let status = status.lock().unwrap();
        assert_eq!((status.desync, status.ended.clone(), status.reconnecting), (None, None, None));
    }
}

fn leave(players: Vec<Player>) {
    for mut player in players {
        player.online.leave();
        player.online.poll(&player.world);
    }
}

fn ai_plays_for(player: &Player, slot: usize) -> bool {
    player.online.status().lock().unwrap().players[slot].ai
}

#[test]
fn a_slow_uneven_connection_stays_in_step() {
    let Some(server) = relay() else { return };
    let network = BadNetwork::before(&server, Duration::from_millis(150));
    let (host, guest) = start_pair_across([&server, &network.url], 21);
    let mut players = vec![player(host), player(guest)];
    play_until(&mut players, 20, |p| p.iter().all(|player| player.world.current_tick >= 20));
    let from = send_east(&mut players[1]);
    in_step_after(&mut players, 120);
    let id = commander(&players[1]);
    assert!(players[0].world.unit_position(id).unwrap().x > from + Fp::from_num(50), "the order arrived");
    let round_trip = players[1].online.status().lock().unwrap().round_trip.expect("pings are answered");
    assert!(round_trip > Duration::from_millis(280) && round_trip < Duration::from_millis(700), "{round_trip:?}");
    leave(players);
}

#[test]
fn a_connection_that_goes_silent_is_noticed_on_both_sides_and_loses_no_order() {
    let Some(server) = relay() else { return };
    let network = BadNetwork::before(&server, Duration::from_millis(10));
    let (host, guest) = start_pair_across([&server, &network.url], 22);
    let mut players = vec![player(host), player(guest)];
    play_until(&mut players, 20, |p| p.iter().all(|player| player.world.current_tick >= 20));
    network.go_silent();
    let silent = Instant::now();
    // The guest gives an order before anyone can know.
    play_until(&mut players, 5, |_| silent.elapsed() > Duration::from_secs(1));
    let from = send_east(&mut players[1]);
    play_until(&mut players, 10, |p| p[0].online.status().lock().unwrap().paused_for.iter().any(|awaited| awaited.slot == 1));
    play_until(&mut players, 10, |p| p[1].online.status().lock().unwrap().reconnecting.is_some());
    network.speak();
    play_until(&mut players, 15, |p| p.iter().all(|player| {
        let status = player.online.status();
        let status = status.lock().unwrap();
        status.paused_for.is_empty() && status.reconnecting.is_none()
    }));
    in_step_after(&mut players, 50);
    let id = commander(&players[1]);
    assert!(players[0].world.unit_position(id).unwrap().x > from + Fp::from_num(20), "the order given while silent arrived");
    leave(players);
}

#[test]
fn the_ai_plays_for_one_who_leaves_and_hands_back_when_they_return() {
    let Some(server) = relay() else { return };
    let (host, guest) = start_pair(&server, 23);
    let seat = guest.seat();
    let mut players = vec![player(host), player(guest)];
    play_until(&mut players, 20, |p| p.iter().all(|player| player.world.current_tick >= 20));
    let units = |world: &SimWorld| world.units.iter().filter(|&&(id, _)| world.owns(sim_engine::sim::components::PlayerId(1), id)).count();
    let before = units(&players[0].world);
    let mut left = players.pop().unwrap();
    left.online.leave();
    left.online.poll(&left.world);
    drop(left);
    play_until(&mut players, 5, |p| ai_plays_for(&p[0], 1));
    play_until(&mut players, 40, |p| units(&p[0].world) > before);

    // Back, from the start, as after starting the game again.
    let units_hash = sim_engine::sim::blueprints::BlueprintDb::standard().content_hash();
    let back = Connecting::start(&server, &Join::Match(seat.match_id), "Guest", None, units_hash, Some(seat.token)).expect("connects");
    players.push(player(wait(back, |_| {})));
    play_until(&mut players, 20, |p| p.iter().all(|player| !ai_plays_for(player, 1)));
    in_step_after(&mut players, 120);
    leave(players);
}

#[test]
fn each_plays_the_faction_they_picked_and_keeps_it_on_coming_back() {
    let Some(server) = relay() else { return };
    let (host, guest) = start_pair_as([&server, &server], 25, [Some("breakers"), Some("directorate")]);
    let seat = guest.seat();
    let mut players = vec![player(host), player(guest)];
    let factions = |world: &SimWorld| world.factions.iter().map(|&faction| world.blueprints.faction(faction).key.clone()).collect::<Vec<_>>();
    for player in &players {
        assert_eq!(factions(&player.world), ["breakers", "directorate"]);
    }
    in_step_after(&mut players, 120);

    // The game started again: the seat has its faction, whatever this one asks for.
    drop(players.pop());
    let units_hash = sim_engine::sim::blueprints::BlueprintDb::standard().content_hash();
    let back = Connecting::start(&server, &Join::Match(seat.match_id), "Guest", Some("garrison"), units_hash, Some(seat.token)).expect("connects");
    players.push(player(wait(back, |_| {})));
    assert_eq!(factions(&players[1].world), ["breakers", "directorate"]);
    in_step_after(&mut players, 120);
    leave(players);
}

#[test]
fn two_friends_play_together_against_ais() {
    let Some(server) = relay() else { return };
    let units_hash = sim_engine::sim::blueprints::BlueprintDb::standard().content_hash();
    let settings = MatchSettings { seed: 26, map: MapRef::Skirmish, per_team: 1, starts: Vec::new(), fog: true, strangers: false, lobby: true, version: build_version(units_hash) };
    let mut host = Connecting::start(&server, &Join::Host(settings), "Host", Some("breakers"), units_hash, None).expect("host connects");
    // What the page's lobby sends once the match exists: a 2v2 on another map, against two AIs.
    let setup = r#"{"t":"setup","per_team":2,"map":{"Bundled":{"name":"stillwater"}},"starts":[1,6,5,2],"seats":[{"slot":1,"computer":null},{"slot":2,"computer":{"level":"hard","strategy":"random"},"faction":"directorate"},{"slot":3,"computer":{"level":"normal","strategy":"rush"}}]}"#;
    let (mut sent, mut guest) = (false, None);
    let deadline = Instant::now() + Duration::from_secs(20);
    let host = loop {
        assert!(Instant::now() < deadline, "the match did not start");
        host = match host.poll().expect("hosting works") {
            Step::Started(online) => break *online,
            Step::Waiting(mut host, news) => {
                sent = sent || host.send_text(setup.to_string());
                if let Some(Waiting::Joined { match_id, settings, players, .. }) = news {
                    if settings.per_team == 2 && guest.is_none() {
                        let mut joining = Connecting::start(&server, &Join::Match(match_id), "Guest", Some("garrison"), units_hash, None).expect("guest connects");
                        joining.set_ready(true);
                        guest = Some(std::thread::spawn(move || wait(joining, |_| {})));
                    }
                    if players.len() == 4 && !host.is_ready() {
                        host.set_ready(true);
                    }
                }
                std::thread::sleep(Duration::from_millis(5));
                host
            }
        };
    };
    let mut players = vec![player(host), player(guest.expect("the guest joined").join().expect("guest waits"))];
    assert_eq!(players[1].online.player, PlayerId(1));
    for player in &players {
        let world = &player.world;
        assert_eq!(world.factions.iter().map(|&faction| world.blueprints.faction(faction).key.as_str()).collect::<Vec<_>>(), ["breakers", "garrison", "directorate", "garrison"]);
        assert_eq!(player.online.team(world), Team::Blue);
        // The two friends in opposite corners, where the host put them.
        let (host, guest) = (world.start_of(PlayerId(0)), world.start_of(PlayerId(1)));
        assert!(host.x < guest.x && host.y > guest.y, "{host:?} {guest:?}");
    }
    in_step_after(&mut players, 300);
    // The AIs have started to build, and nobody else has.
    let structures = |world: &SimWorld, player| world.snapshot_for(None).units.iter().filter(|unit| unit.owner == Some(PlayerId(player)) && unit.is_structure).count();
    let built: Vec<usize> = (0..4).map(|player| structures(&players[0].world, player)).collect();
    assert!(built[0] == 0 && built[1] == 0 && built[2] > 0 && built[3] > 0, "{built:?}");
    leave(players);
}

#[test]
fn games_that_part_go_back_to_where_they_matched() {
    let Some(server) = relay() else { return };
    let (host, guest) = start_pair(&server, 24);
    let mut players = vec![player(host), player(guest)];
    play_until(&mut players, 30, |p| p.iter().all(|player| player.world.current_tick >= 120));
    send_east(&mut players[0]);
    play_until(&mut players, 30, |p| p.iter().all(|player| player.world.current_tick >= 150));
    // Something goes wrong in the guest's game alone.
    let id = commander(&players[1]);
    let entity = players[1].world.units.iter().find(|&&(unit, _)| unit == id).unwrap().1;
    players[1].world.ecs.get::<&mut sim_engine::sim::components::Position>(entity).unwrap().0.x += Fp::from_num(40);
    let mut parted = false;
    play_until(&mut players, 20, |p| {
        parted |= p.iter().all(|player| player.online.status().lock().unwrap().desync.is_some_and(|desync| !desync.lasting));
        parted && p.iter().all(|player| player.online.status().lock().unwrap().desync.is_none())
    });
    in_step_after(&mut players, 120);
    leave(players);
}

/// A match's last report reaches the world tally over the desktop's WebSocket, and the answer
/// carries the world's totals for the summary.
/// A commander blows itself up, and both games tell the relay that the other side has won.
#[test]
fn the_relay_hears_who_won() {
    let Some(server) = relay() else { return };
    let (host, guest) = start_pair(&server, 29);
    let mut players = vec![player(host), player(guest)];
    play_until(&mut players, 20, |p| p.iter().all(|player| player.world.current_tick >= 10));
    let doomed = commander(&players[0]);
    players[0].online.send(vec![SimCommand::SelfDestruct { units: vec![doomed] }]);
    let id = players[0].online.match_id.clone();
    play_until(&mut players, 40, |p| p.iter().all(|player| player.world.match_result.is_some()));
    let decided = Instant::now();
    play_until(&mut players, 20, |_| state_of(&server, &id).contains("\"result\":") || decided.elapsed() > Duration::from_secs(10));
    let state = state_of(&server, &id);
    assert!(state.contains(r#""result":{"winner":1,"how":"played"}"#), "the relay does not say that Red won: {state}");
    assert!(state.contains(r#""phase":"running""#), "a decided match stays open for a while: {state}");
    leave(players);
}

/// What the relay says of a match (`/api/matches/:id`), as it sends it.
fn state_of(server: &str, id: &str) -> String {
    use std::io::{Read, Write};
    let address = server.strip_prefix("http://").expect("a relay on this machine");
    let mut stream = std::net::TcpStream::connect(address).expect("the relay is up");
    write!(stream, "GET /api/matches/{id} HTTP/1.0\r\nHost: {address}\r\nConnection: close\r\n\r\n").unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).unwrap();
    answer
}

#[test]
fn a_match_reports_to_the_world_tally() {
    use sim_engine::sim::world::{MatchResult, PlayerStatsView, PlayerTally, SimSnapshot};
    use sim_engine::world_tally::Reporter;
    let Ok(server) = std::env::var("RELAY_URL") else {
        eprintln!("RELAY_URL is not set: skipping the world tally test");
        return;
    };
    let tally = PlayerTally { built: 30, losses: 12, commanders_lost: 1, ..PlayerTally::default() };
    let snapshot = SimSnapshot { tick: 2_000, match_result: Some(MatchResult::Draw), player_stats: vec![PlayerStatsView { tally, ..PlayerStatsView::default() }; 2], ..SimSnapshot::default() };
    let mut reporter = Reporter::local(&server);
    reporter.note(&snapshot);
    let started = Instant::now();
    loop {
        let line = reporter.line.lock().unwrap().clone();
        if let Some((world, _)) = line.world {
            assert_eq!(line.added.map(|added| (added.built, added.destroyed, added.commanders)), Some((60, 24, 2)));
            assert!(world.built >= 60 && world.commanders >= 2, "the world's totals include this match: {world:?}");
            return;
        }
        assert!(started.elapsed() < Duration::from_secs(10), "no answer from the world tally");
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn the_desktop_shares_a_replay_and_gets_its_link() {
    let Ok(server) = std::env::var("RELAY_URL") else {
        eprintln!("RELAY_URL is not set: skipping the online test");
        return;
    };
    use sim_engine::replay::{MapRef, Replay};
    let map = MapRef::Bundled { name: "highland".into() };
    let mut world = map.resolve(1).expect("highland builds").scenario(5).world;
    let mut replay = Replay::new(Replay::header_for(&world, 5, map, 1, |slot| format!("Player {slot}")));
    while world.current_tick < 50 {
        replay.step(&mut world);
        replay.after_tick(&world);
    }
    replay.finish(&world);
    let bytes = replay.to_bytes();
    let link = sim_engine::replay_vault::disk::share(&server, &bytes).expect("the relay keeps it");
    let id = link.rsplit('/').next().expect("a link ends with its id").to_string();
    assert!(link.contains("/r/") && id.len() == 10, "{link}");
    // The same replay shared again is the same link.
    assert_eq!(sim_engine::replay_vault::disk::share(&server, &bytes).expect("shared again"), link);
}

/// Needs a relay that keeps watchers only 30 turns behind (`--var WATCH_BEHIND:30`), as CI's does:
/// three minutes is long for a test.
#[test]
fn someone_watching_sees_the_match_the_players_play_some_time_later() {
    let Some(server) = relay() else { return };
    let (host, guest) = start_pair(&server, 31);
    let id = host.match_id.clone();
    let mut players = [player(host), player(guest)];
    let units_hash = sim_engine::sim::blueprints::BlueprintDb::standard().content_hash();
    let watch = |from_start| {
        let watching = Connecting::start(&server, &Join::Watch { id: id.clone(), from_start }, "Watcher", None, units_hash, None).expect("the watcher connects");
        player(wait(watching, |_| {}))
    };
    let mut watchers = [watch(false)];
    assert!(watchers[0].online.is_watched());
    let start = send_east(&mut players[0]);
    // At the speed a watcher's machine would: none of it comes before the players are well past it.
    let run = |watchers: &mut [Player], speed: u32, latest: u32| {
        for watcher in watchers {
            watcher.online.poll(&watcher.world);
            for _ in 0..watcher.online.watched_ticks(&watcher.world, false, speed).expect("it is watched") {
                let commands = watcher.online.next_tick(&watcher.world, &watcher.opening).expect("the turn is there");
                watcher.world.advance_tick(&commands);
                watcher.online.ran(&watcher.world);
            }
            assert!(watcher.world.current_tick <= latest.saturating_sub(20), "at {} while the players are at {latest}", watcher.world.current_tick);
        }
    };
    let mut sums = std::collections::BTreeMap::new();
    play_until(&mut players, 60, |players| {
        sums.entry(players[0].world.current_tick).or_insert_with(|| players[0].world.compute_checksum());
        run(&mut watchers, 1, players[0].world.current_tick + 12);
        players[0].world.current_tick >= 260
    });
    let watcher = &watchers[0];
    assert!(watcher.world.current_tick > 150, "it plays on: {}", watcher.world.current_tick);
    let same = sums.get(&watcher.world.current_tick).is_none_or(|&sum| sum == watcher.world.compute_checksum());
    assert!(same, "the watcher sees another match");
    assert!(watcher.world.unit_position(commander(&players[0])).unwrap().x > start, "the host's order is in it");
    {
        let status = watcher.online.status();
        let status = status.lock().unwrap();
        let watch = status.watch.expect("how watching goes");
        assert!(watch.live.turn > 200 && watch.live.behind == 30 && !watch.live.over, "{watch:?}");
        assert_eq!((status.desync, &status.error), (None, &None), "the players' checksums agree");
    }
    assert_eq!(players[1].online.status().lock().unwrap().watchers, 1);

    // The watcher's connection drops, and comes back to what they missed. The players leave, and
    // the rest of the match comes at once: for one who opens it only now, too, from its start.
    watchers[0].online.drop_connection_for(Duration::from_secs(1));
    for player in &mut players {
        player.online.leave();
        player.online.poll(&player.world);
    }
    let [first] = watchers;
    let mut watchers = [first, watch(false)];
    let deadline = Instant::now() + Duration::from_secs(40);
    while watchers.iter().any(|watcher| !watcher.online.is_over() || watcher.online.backlog(watcher.world.current_tick) > 0) {
        assert!(Instant::now() < deadline, "at {:?}", watchers.iter().map(|watcher| watcher.world.current_tick).collect::<Vec<_>>());
        run(&mut watchers, 16, u32::MAX);
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(watchers[0].world.current_tick >= 260);
    assert_eq!(watchers[0].world.current_tick, watchers[1].world.current_tick);
    assert_eq!(watchers[0].world.compute_checksum(), watchers[1].world.compute_checksum());
    assert_eq!(watchers[1].online.status().lock().unwrap().desync, None);
}
