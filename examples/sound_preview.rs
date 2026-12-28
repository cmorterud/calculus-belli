//! Writes each of the game's sounds to a WAV file in a folder, as the game makes them, for
//! listening to them without playing a match: the continuous sounds, the fighting, and the great
//! explosions. Each plays at the default volume, zoomed all the way in, fading in at the start
//! and out at the end as it does in the game.
//!
//! `cargo run --release --example sound_preview -- <output folder>`
use std::path::{Path, PathBuf};

use sim_engine::audio::{Bed, BedLevel, Cue, FightHeat, OneShot, SoundEvent, SoundTargets, Synth, BEDS};
use sim_engine::render::instances::Gunnery;

const RATE: u32 = 48_000;

/// Plays `targets` for `seconds`, then lets it fade out for a second, in stereo.
fn render(scenes: &[(f32, SoundTargets)]) -> Vec<[f32; 2]> {
    let mut synth = Synth::new(RATE as f32);
    let mut frames = Vec::new();
    for (seconds, targets) in scenes {
        frames.extend((0..(seconds * RATE as f32) as usize).map(|_| synth.next_frame(targets)));
    }
    let quiet = SoundTargets { volume: sim_engine::settings::Settings::default().master_gain(), ..SoundTargets::default() };
    frames.extend((0..RATE as usize).map(|_| synth.next_frame(&quiet)));
    frames
}

/// Plays `targets` for `seconds`, starting each sound once at its time, in stereo.
fn render_events(targets: SoundTargets, events: &[(f32, SoundEvent)], seconds: f32) -> Vec<[f32; 2]> {
    let mut synth = Synth::new(RATE as f32);
    let mut events: Vec<(f32, SoundEvent)> = events.to_vec();
    events.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut next = 0;
    (0..(seconds * RATE as f32) as usize)
        .map(|sample| {
            let now = sample as f32 / RATE as f32;
            while next < events.len() && events[next].0 <= now {
                synth.play(events[next].1);
                next += 1;
            }
            synth.next_frame(&targets)
        })
        .collect()
}

/// The same sound as another faction makes it.
fn made_by(gunnery: Gunnery, sound: OneShot) -> OneShot {
    match (sound, gunnery) {
        (OneShot::Gun(size), Gunnery::Field) => OneShot::SurveyGun(size),
        (OneShot::Gun(size), Gunnery::Rail) => OneShot::RailGun(size),
        (OneShot::Laser(_), _) => OneShot::Laser(gunnery),
        (OneShot::Missile(_), _) => OneShot::Missile(gunnery),
        (OneShot::Impact(size, _), _) => OneShot::Impact(size, gunnery),
        (OneShot::Destroyed(size, _), _) => OneShot::Destroyed(size, gunnery),
        _ => sound,
    }
}

/// A preview of sounds that play once: its name, each sound with its time, and how long it runs.
type Preview<'a> = (&'a str, Vec<(f32, SoundEvent)>, f32);

/// Two sounds of a kind, as whichever faction is asked for makes them.
type Pair = [fn(Gunnery) -> OneShot; 2];

fn save(path: &Path, frames: &[[f32; 2]]) {
    std::fs::write(path, sim_engine::audio::wav(frames, RATE)).expect("the sound saves");
    println!("saved {}", path.display());
}

fn main() {
    let out = PathBuf::from(std::env::args().nth(1).expect("output folder"));
    std::fs::create_dir_all(&out).expect("output folder can be made");
    let quiet = SoundTargets { volume: sim_engine::settings::Settings::default().master_gain(), ..SoundTargets::default() };
    let one = |bed: Bed, level: BedLevel| quiet.with(bed, level);
    let sounds: [(&str, Vec<(f32, SoundTargets)>); 14] = [
        ("1-one-builder", vec![(10.0, one(Bed::Build, BedLevel::new(1.0, 0.0, 0.33)))]),
        ("2-ten-builders", vec![(10.0, one(Bed::Build, BedLevel::new(1.0, 0.0, 0.83)))]),
        // A builder starting work, stopping, and starting again: its beam powers on and off.
        ("2b-a-builder-starting-and-stopping", vec![(3.0, one(Bed::Build, BedLevel::new(1.0, 0.0, 0.33))), (2.0, quiet), (3.0, one(Bed::Build, BedLevel::new(1.0, 0.0, 0.33)))]),
        ("3-factories", vec![(10.0, one(Bed::Factory, BedLevel::new(1.0, 0.0, 0.6)))]),
        // From the left of the screen, then the middle, then the right.
        ("4-the-sea", vec![(6.0, one(Bed::Ocean, BedLevel::new(1.0, -1.0, 0.0))), (6.0, one(Bed::Ocean, BedLevel::new(1.0, 0.0, 0.0))), (6.0, one(Bed::Ocean, BedLevel::new(1.0, 1.0, 0.0)))]),
        ("5-one-ship-then-a-fleet", vec![(6.0, one(Bed::Sailing, BedLevel::new(0.5, 0.0, 0.0))), (6.0, one(Bed::Sailing, BedLevel::new(0.85, 0.0, 0.0)))]),
        ("6-land-units-moving", vec![(8.0, one(Bed::Engines, BedLevel::new(0.75, 0.0, 0.0)))]),
        ("7-aircraft-passing", vec![(8.0, one(Bed::Aircraft, BedLevel::new(0.75, 0.0, 0.0)))]),
        // The Survey Directorate's vehicles gliding, then a Garrison army's engines, to compare.
        ("22-directorate-vehicles-gliding", vec![(8.0, one(Bed::Glide, BedLevel::new(0.75, 0.0, 0.0)))]),
        ("23-garrison-engines-then-directorate-glide", vec![(5.0, one(Bed::Engines, BedLevel::new(0.75, 0.0, 0.0))), (5.0, one(Bed::Glide, BedLevel::new(0.75, 0.0, 0.0)))]),
        // The Breakers' Union's vehicles, then all three factions' in turn, to compare.
        ("36-breakers-vehicles-driving", vec![(8.0, one(Bed::Drive, BedLevel::new(0.75, 0.0, 0.0)))]),
        ("37-garrison-directorate-then-breakers-vehicles", [Bed::Engines, Bed::Glide, Bed::Drive].map(|bed| (5.0, one(bed, BedLevel::new(0.75, 0.0, 0.0)))).to_vec()),
        // A coast while building: the sea on the left, ships under way, builders at work.
        ("8-a-coast-while-building", {
            let mut beds = [BedLevel::default(); BEDS];
            beds[Bed::Ocean as usize] = BedLevel::new(0.7, -0.6, 0.0);
            beds[Bed::Sailing as usize] = BedLevel::new(0.6, -0.3, 0.0);
            beds[Bed::Build as usize] = BedLevel::new(1.0, 0.4, 0.6);
            vec![(14.0, SoundTargets { beds, ..quiet })]
        }),
        // An army on the move inland, with aircraft overhead and a factory working.
        ("9-an-army-on-the-move", {
            let mut beds = [BedLevel::default(); BEDS];
            beds[Bed::Engines as usize] = BedLevel::new(0.85, 0.2, 0.0);
            beds[Bed::Aircraft as usize] = BedLevel::new(0.5, -0.4, 0.0);
            beds[Bed::Factory as usize] = BedLevel::new(1.0, 0.5, 0.33);
            vec![(14.0, SoundTargets { beds, ..quiet })]
        }),
    ];
    for (name, scenes) in sounds {
        save(&out.join(format!("{name}.wav")), &render(&scenes));
    }

    // The fighting, a little apart so that each is heard, and the great explosions.
    let shot = |sound: OneShot, pan: f32| SoundEvent { sound, gain: 1.0, pan };
    let apart = |sounds: &[OneShot]| sounds.iter().enumerate().map(|(index, &sound)| (0.4 + 1.1 * index as f32, shot(sound, 0.0))).collect::<Vec<_>>();
    let report = |size: f32, far: f32| OneShot::Artillery { size, far, gunnery: Gunnery::Powder };
    let once: [Preview; 13] = [
        ("10-guns-light-to-heavy", apart(&[OneShot::Gun(0.1), OneShot::Gun(0.5), OneShot::Gun(0.9)]), 4.0),
        ("24-directorate-guns-light-to-heavy", apart(&[OneShot::SurveyGun(0.1), OneShot::SurveyGun(0.5), OneShot::SurveyGun(0.9)]), 4.0),
        // A Garrison gun, then a Directorate one, each light, middling, and heavy, in turn.
        ("25-garrison-then-directorate-guns", apart(&[OneShot::Gun(0.1), OneShot::SurveyGun(0.1), OneShot::Gun(0.5), OneShot::SurveyGun(0.5), OneShot::Gun(0.9), OneShot::SurveyGun(0.9)]), 7.5),
        ("38-breakers-guns-light-to-heavy", apart(&[OneShot::RailGun(0.1), OneShot::RailGun(0.5), OneShot::RailGun(0.9)]), 4.0),
        // Each faction's gun in turn, Garrison, Directorate, Breakers: light, then heavy.
        ("39-garrison-directorate-then-breakers-guns", apart(&[OneShot::Gun(0.1), OneShot::SurveyGun(0.1), OneShot::RailGun(0.1), OneShot::Gun(0.9), OneShot::SurveyGun(0.9), OneShot::RailGun(0.9)]), 7.5),
        ("11-lasers-then-a-missile", apart(&[OneShot::Laser(Gunnery::Powder), OneShot::Laser(Gunnery::Powder), OneShot::Missile(Gunnery::Powder)]), 4.5),
        ("12-shells-striking-small-to-large", apart(&[OneShot::Impact(0.1, Gunnery::Powder), OneShot::Impact(0.5, Gunnery::Powder), OneShot::Impact(0.9, Gunnery::Powder)]), 5.0),
        ("13-units-destroyed-small-to-large", apart(&[OneShot::Destroyed(0.2, Gunnery::Powder), OneShot::Destroyed(0.5, Gunnery::Powder), OneShot::Destroyed(0.9, Gunnery::Powder)]), 6.0),
        // A shield struck lightly, harder, and hardest, then breaking, then coming back up.
        ("29-a-shield-struck-broken-and-back-up", apart(&[OneShot::ShieldStrike(0.1), OneShot::ShieldStrike(0.5), OneShot::ShieldStrike(0.9), OneShot::ShieldDown(0.8), OneShot::ShieldUp(0.8)]), 7.0),
        ("17-a-strategic-launch-warning", vec![(0.3, shot(OneShot::LaunchWarning, 0.0))], 3.5),
        // The interface: an order to move, attack, help, build, then one refused, and a button.
        ("27-orders-move-attack-help-build-refused", apart(&[OneShot::Order(Cue::Move), OneShot::Order(Cue::Attack), OneShot::Order(Cue::Support), OneShot::Order(Cue::Build), OneShot::Order(Cue::Refused), OneShot::Click]), 7.0),
        ("28-units-under-attack-alert", apart(&[OneShot::Alert]), 1.5),
        // Artillery installations: the T3 close by three times (each a little different), the T2
        // twice from either side, then the T3 further off and far off, softer and duller.
        (
            "20-artillery-installations",
            vec![
                (0.3, shot(report(1.0, 0.0), 0.0)),
                (3.5, shot(report(1.0, 0.0), 0.0)),
                (6.7, shot(report(1.0, 0.0), 0.0)),
                (9.9, shot(report(0.55, 0.0), -0.5)),
                (12.1, shot(report(0.55, 0.0), 0.5)),
                (14.3, SoundEvent { sound: report(1.0, 0.4), gain: 0.4, pan: 0.4 }),
                (17.3, SoundEvent { sound: report(1.0, 0.85), gain: 0.12, pan: -0.5 }),
            ],
            20.0,
        ),
    ];
    for (name, events, seconds) in once {
        save(&out.join(format!("{name}.wav")), &render_events(quiet, &events, seconds));
    }
    // A battle in view: tanks moving, guns firing across the screen, shells striking, now and
    // then a unit destroyed. Drawn from a fixed sequence, the same every time.
    let mut battle = Vec::new();
    let mut seed = 12_345_u32;
    let mut roll = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as f32 / (1 << 24) as f32
    };
    let mut time = 0.3;
    while time < 11.0 {
        let pan = roll() * 2.0 - 1.0;
        let pick = roll();
        let sound = if pick < 0.5 { OneShot::Gun(roll() * 0.6) } else if pick < 0.85 { OneShot::Impact(roll() * 0.7, Gunnery::Powder) } else if pick < 0.95 { OneShot::Laser(Gunnery::Powder) } else { OneShot::Destroyed(0.2 + roll() * 0.6, Gunnery::Powder) };
        battle.push((time, shot(sound, pan)));
        time += 0.08 + roll() * 0.35;
    }
    let mut armies = [BedLevel::default(); BEDS];
    armies[Bed::Engines as usize] = BedLevel::new(0.8, 0.0, 0.0);
    save(&out.join("14-a-battle.wav"), &render_events(SoundTargets { beds: armies, ..quiet }, &battle, 12.0));
    // The same battle fought by the Survey Directorate, with its fire and its vehicles' hum, and by
    // the Breakers' Union, with its fire and its vehicles' drives.
    for (name, gunnery, bed) in [("26-a-directorate-battle", Gunnery::Field, Bed::Glide), ("40-a-breakers-battle", Gunnery::Rail, Bed::Drive)] {
        let theirs: Vec<_> = battle.iter().map(|&(time, event)| (time, SoundEvent { sound: made_by(gunnery, event.sound), ..event })).collect();
        save(&out.join(format!("{name}.wav")), &render_events(quiet.with(bed, BedLevel::new(0.8, 0.0, 0.0)), &theirs, 12.0));
    }
    // Each kind of fire as the Garrison Corps, the Survey Directorate, then the Breakers' Union make
    // it: each twice, or small then large, as every one is a little different from the last.
    let kinds: [(&str, Pair, f32); 7] = [
        ("41-three-factions-missiles", [OneShot::Missile, OneShot::Missile], 1.3),
        ("42-three-factions-artillery", [|gunnery| OneShot::Artillery { size: 0.55, far: 0.0, gunnery }, |gunnery| OneShot::Artillery { size: 1.0, far: 0.0, gunnery }], 3.2),
        ("43-three-factions-lasers", [OneShot::Laser, OneShot::Laser], 0.7),
        ("44-three-factions-blasts", [|gunnery| OneShot::Impact(0.2, gunnery), |gunnery| OneShot::Impact(0.9, gunnery)], 1.5),
        ("45-three-factions-units-destroyed", [|gunnery| OneShot::Destroyed(0.3, gunnery), |gunnery| OneShot::Destroyed(0.9, gunnery)], 2.1),
        ("46-three-factions-commanders-blowing-up", [OneShot::CommanderExplosion, OneShot::CommanderExplosion], 4.5),
        ("47-three-factions-strategic-missiles", [OneShot::Nuke, OneShot::Nuke], 10.5),
    ];
    for (name, pair, apart) in kinds {
        // The great explosions are long, and once each is enough.
        let pair = if pair[0](Gunnery::Powder).is_great() { &pair[..1] } else { &pair[..] };
        let sounds: Vec<_> = [Gunnery::Powder, Gunnery::Field, Gunnery::Rail].iter().flat_map(|&gunnery| pair.iter().map(move |sound| sound(gunnery))).collect();
        let timed: Vec<_> = sounds.iter().enumerate().map(|(index, &sound)| (0.3 + apart * index as f32, shot(sound, 0.0))).collect();
        save(&out.join(format!("{name}.wav")), &render_events(quiet, &timed, 0.3 + apart * sounds.len() as f32));
    }
    // The same battle with a Heavy Artillery Installation firing beside it every 8 seconds, as a
    // ringed one does, to judge it against the rest of the fighting.
    let mut shelled = battle.clone();
    shelled.extend([(1.0, shot(report(1.0, 0.0), 0.2)), (9.0, shot(report(1.0, 0.0), 0.2))]);
    shelled.sort_by(|a, b| a.0.total_cmp(&b.0));
    save(&out.join("21-a-battle-beside-heavy-artillery.wav"), &render_events(SoundTargets { beds: armies, ..quiet }, &shelled, 12.0));
    // The great explosions, over a coast while building, to hear how everything dips under them
    // and comes back.
    let mut coast = [BedLevel::default(); BEDS];
    coast[Bed::Ocean as usize] = BedLevel::new(0.8, -0.4, 0.0);
    coast[Bed::Build as usize] = BedLevel::new(1.0, 0.4, 0.5);
    let coast = SoundTargets { beds: coast, ..quiet };
    save(&out.join("15-a-commander-blowing-up.wav"), &render_events(coast, &[(1.5, shot(OneShot::CommanderExplosion(Gunnery::Powder), 0.2))], 8.0));
    save(&out.join("16-a-strategic-missile-striking.wav"), &render_events(coast, &[(0.5, shot(OneShot::LaunchWarning, 0.0)), (4.0, shot(OneShot::Nuke(Gunnery::Powder), 0.0))], 17.0));
    // A match's opening (`render::planetfall`), timed as it plays: the pod's fall, its rockets,
    // its touchdown, another commander's landing nearby, and the pod opening.
    let opening = [
        (0.6, shot(OneShot::Reentry, -0.2)),
        (3.2, shot(OneShot::RetroBurn, 0.0)),
        (4.2, shot(OneShot::Touchdown, 0.0)),
        (4.5, SoundEvent { sound: OneShot::Touchdown, gain: 0.35, pan: 0.5 }),
        (4.9, shot(OneShot::PodOpen, 0.0)),
    ];
    save(&out.join("18-planetfall-match-opening.wav"), &render_events(quiet, &opening, 8.0));

    // The score (`audio::Score`), at its default volume.
    let music = sim_engine::settings::Settings::default().music_gain();
    let scored = SoundTargets { music, ..quiet };
    // On its own, as it plays through a quiet stretch of a match.
    save(&out.join("30-score-while-building.wav"), &render_score(scored, &[], &|_| 0.0, 50.0));
    // A fight that grows and ends, measured as the game measures it: quiet, a skirmish of a few
    // shots a second, a battle, then quiet again as the score settles. With the battle's own
    // sounds, a coast and engines, as in a match.
    let shots_a_second = |time: f32| match time {
        t if t < 14.0 => 0.0,
        t if t < 26.0 => 3.0,
        t if t < 48.0 => 22.0,
        _ => 0.0,
    };
    let mut fighting = Vec::new();
    let mut time = 14.0;
    while time < 48.0 {
        let pan = roll() * 2.0 - 1.0;
        let pick = roll();
        let sound = if pick < 0.5 { OneShot::Gun(roll() * 0.6) } else if pick < 0.85 { OneShot::Impact(roll() * 0.7, Gunnery::Powder) } else if pick < 0.95 { OneShot::Laser(Gunnery::Powder) } else { OneShot::Destroyed(0.2 + roll() * 0.6, Gunnery::Powder) };
        fighting.push((time, SoundEvent { sound, gain: 0.8, pan }));
        time += if time < 26.0 { 0.45 + roll() * 0.6 } else { 0.08 + roll() * 0.35 };
    }
    let mut field = [BedLevel::default(); BEDS];
    field[Bed::Ocean as usize] = BedLevel::new(0.5, -0.5, 0.0);
    field[Bed::Engines as usize] = BedLevel::new(0.6, 0.2, 0.0);
    let field = SoundTargets { beds: field, ..scored };
    save(&out.join("31-score-a-fight-builds-and-settles.wav"), &render_score(field, &fighting, &shots_a_second, 85.0));
    // The score alone through the same fight, with its own slider at 100%, to hear its layers
    // come and go.
    save(&out.join("32-score-alone-through-a-fight-at-100.wav"), &render_score(SoundTargets { music: 1.0, ..quiet }, &[], &shots_a_second, 85.0));
}

/// Plays `targets` with the score for `seconds`, the fighting measured from `shots_a_second` at
/// each moment as the game measures it from snapshots, and the sounds in `events` at their times.
fn render_score(targets: SoundTargets, events: &[(f32, SoundEvent)], shots_a_second: &dyn Fn(f32) -> f32, seconds: f32) -> Vec<[f32; 2]> {
    let mut synth = Synth::new(RATE as f32);
    let mut heat = FightHeat::default();
    let mut next = 0;
    // The game measures once a frame: here, sixty times a second.
    let frame = RATE as usize / 60;
    (0..(seconds * RATE as f32) as usize)
        .map(|sample| {
            let now = sample as f32 / RATE as f32;
            if sample % frame == 0 {
                heat.count(shots_a_second(now) / 60.0);
                heat.update(1.0 / 60.0);
            }
            while next < events.len() && events[next].0 <= now {
                synth.play(events[next].1);
                next += 1;
            }
            synth.next_frame(&SoundTargets { intensity: heat.heat(), ..targets })
        })
        .collect()
}
