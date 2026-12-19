//! The score: quiet music, made in code as the rest of the sound is, that builds as fighting
//! starts and settles again after.
//!
//! It is written for this game, not taken from any other: slow chords in D minor, two phrases
//! picked between at random so that it never plays the same way twice, with a few soft bell
//! notes drifting over them. As a fight grows, layers join in turn: a plucked bass pulse in
//! eighths, then low drums on the beat, then a held string line above. When the fighting stops
//! they leave in the same order, over some seconds, and only the chords stay.
//!
//! It is meant to be heard under the battlefield, never over it: at its fullest it is about as
//! loud as the sea, and it has its own volume, which goes down to off.

use super::{advance, LowPass, Noise, SoftPass};
use crate::sim::components::WreckKind;
use crate::sim::world::{ProjectileKind, SimSnapshot};

/// One beat, in seconds: 80 beats a minute.
pub const BEAT_SECONDS: f32 = 0.75;
/// Eighths in one chord: two bars of four.
const STEPS_PER_CHORD: u32 = 16;
/// How loud the score is, at its fullest and at full volume. Under the beds and the fighting.
pub const MUSIC_GAIN: f32 = 0.04;
/// How long the score takes to come in, or leave, when its level changes: slowly.
const LEVEL_SECONDS: f32 = 3.0;
/// How long the layers take to follow the fighting, once it is measured.
const INTENSITY_SECONDS: f32 = 1.5;
/// How long one chord takes to give way to the next.
const CHORD_FADE_SECONDS: f32 = 1.1;
/// The most bell notes ringing at once.
const MOST_BELLS: usize = 4;

/// The fighting measured: how much has happened lately, from what each new snapshot shows,
/// then how intense that is, from 0, none, to 1, a great battle. It rises within a few seconds
/// of a fight starting and falls away over some twenty seconds after it ends, so that the music
/// does not chop and change with every lull.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct FightHeat {
    /// Shots and losses lately, leaking away.
    store: f32,
    heat: f32,
}

/// How long shots and losses count for, in seconds.
const MEMORY_SECONDS: f32 = 5.0;
/// Shots a second for a fight to count as about two thirds of the way to a great battle.
const SHOTS_FOR_A_FIGHT: f32 = 9.0;
/// How fast the heat follows: quickly up, slowly down.
const RISE_SECONDS: f32 = 2.0;
const FALL_SECONDS: f32 = 12.0;
/// What a unit destroyed counts for, against a shot.
const LOSS_WEIGHT: f32 = 3.0;
/// What a commander blowing up, or a strategic missile striking, counts for.
const GREAT_WEIGHT: f32 = 60.0;

impl FightHeat {
    /// Counts what happened between two snapshots: shots fired, lasers, units destroyed, and the
    /// great explosions. Only what the viewer can see is in a snapshot, so this is the fighting
    /// they can see. Call once for each new snapshot.
    pub fn observe(&mut self, previous: &SimSnapshot, current: &SimSnapshot) {
        if current.tick == previous.tick || current.match_result.is_some() {
            return;
        }
        let mut count = 0.0;
        for projectile in current
            .projectiles
            .iter()
            .filter(|projectile| projectile.from.is_some())
        {
            if previous
                .projectiles
                .binary_search_by_key(&projectile.id, |seen| seen.id)
                .is_ok()
            {
                continue;
            }
            count += match projectile.kind {
                ProjectileKind::TacticalMissile => 2.0,
                ProjectileKind::StrategicMissile => 0.0,
                _ => 1.0,
            };
        }
        count += current
            .landed
            .iter()
            .filter(|struck| struck.kind == ProjectileKind::Beam)
            .count() as f32;
        let losses = current
            .wrecks
            .iter()
            .filter(|wreck| {
                wreck.kind == WreckKind::Debris
                    && previous
                        .wrecks
                        .binary_search_by_key(&wreck.id, |seen| seen.id)
                        .is_err()
            })
            .count();
        count += LOSS_WEIGHT * losses as f32;
        count += GREAT_WEIGHT * current.detonations.len() as f32;
        self.count(count);
    }

    /// Counts shots, each 1, and units destroyed, each `LOSS_WEIGHT`, as `observe` does.
    pub fn count(&mut self, shots: f32) {
        self.store += shots.max(0.0);
    }

    /// Moves on by `dt` seconds of real time, and gives how intense the fighting is, from 0 to 1.
    pub fn update(&mut self, dt: f32) -> f32 {
        let dt = dt.max(0.0);
        self.store *= (-dt / MEMORY_SECONDS).exp();
        let per_second = self.store / MEMORY_SECONDS;
        let target = 1.0 - (-per_second / SHOTS_FOR_A_FIGHT).exp();
        let seconds = if target > self.heat {
            RISE_SECONDS
        } else {
            FALL_SECONDS
        };
        self.heat += (1.0 - (-dt / seconds).exp()) * (target - self.heat);
        self.heat
    }

    pub fn heat(&self) -> f32 {
        self.heat
    }
}

/// A chord: its bass note and four held notes, as MIDI note numbers.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
struct Chord {
    root: u8,
    notes: [u8; 4],
}

const fn chord(root: u8, notes: [u8; 4]) -> Chord {
    Chord { root, notes }
}

/// The home phrase, round D minor: D minor with a ninth, B-flat with its seventh, F with a ninth,
/// and C with a second.
const HOME: [Chord; 4] = [
    chord(38, [57, 62, 64, 65]),
    chord(34, [53, 57, 58, 62]),
    chord(41, [57, 60, 65, 67]),
    chord(36, [55, 60, 62, 64]),
];
/// The phrase that leans away and back: G minor with a ninth, B-flat, A held with a fourth, then
/// A with its seventh, which leads home.
const AWAY: [Chord; 4] = [
    chord(43, [58, 62, 65, 69]),
    chord(34, [53, 57, 58, 62]),
    chord(45, [57, 62, 64, 69]),
    chord(45, [57, 61, 64, 67]),
];

fn pitch(note: u8) -> f32 {
    440.0 * ((f32::from(note) - 69.0) / 12.0).exp2()
}

/// A sine from a table: the score has some fifty tones going at once, and this is far cheaper
/// than working each out in full, and as clean to the ear.
#[derive(Clone, Debug)]
struct Table(Vec<f32>);

const TABLE_SIZE: usize = 2048;

impl Table {
    fn new() -> Self {
        Self(
            (0..=TABLE_SIZE)
                .map(|index| (index as f32 / TABLE_SIZE as f32 * std::f32::consts::TAU).sin())
                .collect(),
        )
    }

    /// The sine at `phase`, a share of a turn from 0 to 1.
    fn sine(&self, phase: f32) -> f32 {
        let at = phase.fract().abs() * TABLE_SIZE as f32;
        let index = (at as usize).min(TABLE_SIZE - 1);
        let within = at - index as f32;
        self.0[index] + within * (self.0[index + 1] - self.0[index])
    }
}

/// A smooth step from 0 at `from` to 1 at `to`.
fn smooth(from: f32, to: f32, value: f32) -> f32 {
    let x = ((value - from) / (to - from)).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// A one-pole follower: how far to move toward a target each sample, for a time constant.
fn follow(seconds: f32, rate: f32) -> f32 {
    1.0 - (-1.0 / (seconds * rate)).exp()
}

/// One chord held: four notes, each two tones a little out of tune with each other, one to
/// each side, with an octave above, and the bass note under them.
#[derive(Clone, Debug)]
struct Held {
    chord: Chord,
    phases: [[f32; 3]; 4],
    bass: [f32; 2],
    level: f32,
    target: f32,
}

/// How far the two tones of a held note are apart, as a share.
const HELD_DETUNE: f32 = 0.0018;

impl Held {
    fn new(chord: Chord) -> Self {
        Self {
            chord,
            phases: [
                [0.0, 0.31, 0.62],
                [0.13, 0.47, 0.81],
                [0.27, 0.59, 0.05],
                [0.41, 0.73, 0.19],
            ],
            bass: [0.0, 0.5],
            level: 0.0,
            target: 0.0,
        }
    }

    fn next(&mut self, table: &Table, rate: f32, fade: f32) -> [f32; 2] {
        self.level += fade * (self.target - self.level);
        if self.level < 1e-5 && self.target <= 0.0 {
            return [0.0, 0.0];
        }
        let (mut left, mut right) = (0.0, 0.0);
        for (note, phases) in self.chord.notes.iter().zip(&mut self.phases) {
            let frequency = pitch(*note);
            let [low, high, octave] = phases;
            let a = table.sine(advance(low, frequency * (1.0 - HELD_DETUNE), rate));
            let b = table.sine(advance(high, frequency * (1.0 + HELD_DETUNE), rate));
            let over = 0.18 * table.sine(advance(octave, frequency * 2.0, rate));
            left += 0.8 * a + 0.2 * b + over;
            right += 0.2 * a + 0.8 * b + over;
        }
        let bass = pitch(self.chord.root);
        let under = 0.4 * table.sine(advance(&mut self.bass[0], bass, rate))
            + 0.15 * table.sine(advance(&mut self.bass[1], bass * 2.0, rate));
        [
            self.level * (0.22 * left + under),
            self.level * (0.22 * right + under),
        ]
    }
}

/// A soft bell note, struck and ringing away, with a quieter octave that fades sooner.
#[derive(Clone, Debug)]
struct Bell {
    frequency: f32,
    phases: [f32; 2],
    age: f32,
    pan: f32,
}

const BELL_RING_SECONDS: f32 = 1.6;

impl Bell {
    fn next(&mut self, table: &Table, rate: f32) -> f32 {
        let age = self.age;
        self.age += 1.0 / rate;
        let envelope = (age / 0.008).min(1.0) * (-age / BELL_RING_SECONDS).exp();
        let tone = table.sine(advance(&mut self.phases[0], self.frequency, rate))
            + 0.22
                * (-age / 0.35).exp()
                * table.sine(advance(&mut self.phases[1], self.frequency * 2.0, rate));
        envelope * tone
    }

    fn done(&self) -> bool {
        self.age > BELL_RING_SECONDS * 7.0
    }
}

/// A plucked bass note for the pulse, and a low drum: each struck, then dying away.
#[derive(Clone, Debug, Default)]
struct Struck {
    frequency: f32,
    phases: [f32; 3],
    age: f32,
    accent: f32,
}

const PLUCK_SECONDS: f32 = 0.17;
const DRUM_SECONDS: f32 = 0.3;

impl Struck {
    fn pluck(&mut self, table: &Table, rate: f32) -> f32 {
        if self.accent <= 0.0 {
            return 0.0;
        }
        let age = self.age;
        self.age += 1.0 / rate;
        let envelope = (age / 0.004).min(1.0) * (-age / PLUCK_SECONDS).exp();
        let [first, second, third] = &mut self.phases;
        let tone = table.sine(advance(first, self.frequency, rate))
            + 0.45 * table.sine(advance(second, self.frequency * 2.0, rate))
            + 0.18 * table.sine(advance(third, self.frequency * 3.0, rate));
        self.accent * envelope * tone
    }

    /// A low drum: a tone that falls quickly in pitch, with a soft thud of noise as it is struck.
    fn drum(&mut self, table: &Table, noise: f32, rate: f32) -> f32 {
        if self.accent <= 0.0 {
            return 0.0;
        }
        let age = self.age;
        self.age += 1.0 / rate;
        let envelope = (age / 0.003).min(1.0) * (-age / DRUM_SECONDS).exp();
        let frequency = 50.0 + 55.0 * (-age / 0.045).exp();
        let tone = table.sine(advance(&mut self.phases[0], frequency, rate));
        self.accent * envelope * (tone + 0.6 * (-age / 0.02).exp() * noise)
    }
}

/// The held string line over the fight: a bowed tone of a few harmonics, with a slow vibrato,
/// swelling in and out.
#[derive(Clone, Debug, Default)]
struct Bowed {
    frequency: f32,
    phases: [f32; 5],
    vibrato: f32,
    level: f32,
    target: f32,
}

impl Bowed {
    fn next(&mut self, table: &Table, rate: f32, swell: f32, ease: f32) -> f32 {
        self.level += if self.target > self.level {
            swell
        } else {
            ease
        } * (self.target - self.level);
        if self.level < 1e-5 && self.target <= 0.0 {
            return 0.0;
        }
        let frequency =
            self.frequency * (1.0 + 0.004 * table.sine(advance(&mut self.vibrato, 4.8, rate)));
        let mut tone = 0.0;
        for (harmonic, phase) in self.phases.iter_mut().enumerate() {
            let n = harmonic as f32 + 1.0;
            tone += table.sine(advance(phase, frequency * n, rate)) / (n * n.sqrt());
        }
        self.level * tone
    }
}

/// Makes the score's samples, from how loud it should be and how intense the fighting is.
#[derive(Clone, Debug)]
pub struct Score {
    rate: f32,
    table: Table,
    random: Noise,
    noise: Noise,
    /// Samples left in this eighth, and which eighth of the chord it is.
    left_in_step: f32,
    step: u32,
    phrase: [Chord; 4],
    chord: usize,
    /// The chord sounding and the one before, fading out.
    held: [Held; 2],
    sounding: usize,
    bells: Vec<Bell>,
    plucks: [Struck; 2],
    drums: [Struck; 2],
    struck: usize,
    bowed: [Bowed; 2],
    bowing: usize,
    pulse_tone: SoftPass,
    drum_thud: LowPass,
    bow_tone: SoftPass,
    level: f32,
    intensity: f32,
    breath: f32,
}

impl Score {
    pub fn new(rate: f32) -> Self {
        Self {
            rate,
            table: Table::new(),
            random: Noise(0x5EED_CA1C),
            noise: Noise(0x0DD_BA11),
            left_in_step: 0.0,
            step: STEPS_PER_CHORD - 1,
            phrase: HOME,
            chord: HOME.len() - 1,
            held: [Held::new(HOME[3]), Held::new(HOME[3])],
            sounding: 0,
            bells: Vec::with_capacity(MOST_BELLS),
            plucks: Default::default(),
            drums: Default::default(),
            struck: 0,
            bowed: Default::default(),
            bowing: 0,
            pulse_tone: SoftPass::new(650.0, rate),
            drum_thud: LowPass::new(300.0, rate),
            bow_tone: SoftPass::new(1_400.0, rate),
            level: 0.0,
            intensity: 0.0,
            breath: 0.0,
        }
    }

    /// A share from 0 to 1, from the score's own generator.
    fn roll(&mut self) -> f32 {
        0.5 + 0.5 * self.random.next()
    }

    /// Plays the next eighth: a new chord every two bars, a bell now and then, the pulse, the
    /// drums on the beat, and a new note for the string line twice a chord.
    fn next_step(&mut self) {
        self.step = (self.step + 1) % STEPS_PER_CHORD;
        if self.step == 0 {
            self.chord += 1;
            if self.chord == self.phrase.len() {
                self.chord = 0;
                // Away always comes home; home goes away half the time.
                self.phrase = if self.phrase == HOME && self.roll() < 0.5 {
                    AWAY
                } else {
                    HOME
                };
            }
            let chord = self.phrase[self.chord];
            self.held[self.sounding].target = 0.0;
            self.sounding = 1 - self.sounding;
            self.held[self.sounding] = Held {
                target: 1.0,
                ..Held::new(chord)
            };
        }
        let chord = self.phrase[self.chord];
        // A bell now and then, from the chord, an octave or two up: fewer as the fight grows.
        if self.roll() < 0.11 * (1.0 - 0.6 * self.intensity) && self.bells.len() < MOST_BELLS {
            let note = chord.notes[(self.roll() * 3.99) as usize];
            let note = if note < 62 { note + 24 } else { note + 12 };
            let pan = 0.35 * (self.roll() * 2.0 - 1.0);
            self.bells.push(Bell {
                frequency: pitch(note),
                phases: [0.0, 0.0],
                age: 0.0,
                pan,
            });
        }
        // The pulse: eighths on the bass note, an octave up at the end of each bar.
        const ACCENTS: [f32; 8] = [1.0, 0.45, 0.7, 0.45, 0.85, 0.45, 0.7, 0.6];
        let in_bar = (self.step % 8) as usize;
        self.struck = 1 - self.struck;
        let bass = if in_bar == 7 {
            chord.root + 24
        } else {
            chord.root + 12
        };
        self.plucks[self.struck] = Struck {
            frequency: pitch(bass),
            accent: ACCENTS[in_bar],
            ..Struck::default()
        };
        // The drums: on the first and third beat, and a quiet pickup before the bar.
        let drum = match in_bar {
            0 => 1.0,
            4 => 0.6,
            7 => 0.35,
            _ => 0.0,
        };
        if drum > 0.0 {
            self.drums[self.struck] = Struck {
                accent: drum,
                ..Struck::default()
            };
        }
        // The string line: a chord note round A4 for each bar.
        if in_bar == 0 {
            let note = chord.notes[1 + (self.roll() * 2.99) as usize];
            let note = if note < 64 { note + 12 } else { note };
            self.bowed[self.bowing].target = 0.0;
            self.bowing = 1 - self.bowing;
            self.bowed[self.bowing] = Bowed {
                frequency: pitch(note),
                target: 1.0,
                ..Bowed::default()
            };
        }
    }

    /// The next sample for each speaker. `level` is how loud the score should be, from 0, off,
    /// to 1; `intensity` how intense the fighting is, from 0 to 1.
    pub fn next(&mut self, level: f32, intensity: f32) -> [f32; 2] {
        let rate = self.rate;
        self.level += follow(LEVEL_SECONDS, rate) * (level - self.level);
        self.intensity +=
            follow(INTENSITY_SECONDS, rate) * (intensity.clamp(0.0, 1.0) - self.intensity);
        if self.level < 1e-5 && level <= 0.0 {
            return [0.0, 0.0];
        }
        self.left_in_step -= 1.0;
        if self.left_in_step <= 0.0 {
            self.left_in_step += BEAT_SECONDS / 2.0 * rate;
            self.next_step();
        }
        let table = &self.table;
        let fade = follow(CHORD_FADE_SECONDS / 3.0, rate);
        let (mut left, mut right) = (0.0, 0.0);
        // The chords, breathing a little.
        let breath = 0.85 + 0.15 * super::swell(advance(&mut self.breath, 1.0 / 11.0, rate));
        for held in &mut self.held {
            let [l, r] = held.next(table, rate, fade);
            left += breath * l;
            right += breath * r;
        }
        for bell in &mut self.bells {
            let sound = 0.32 * bell.next(table, rate);
            left += sound * (1.0 - bell.pan);
            right += sound * (1.0 + bell.pan);
        }
        self.bells.retain(|bell| !bell.done());
        // The layers that the fight brings in, each in turn.
        let intensity = self.intensity;
        let pulse_layer = smooth(0.12, 0.5, intensity);
        let drum_layer = smooth(0.4, 0.8, intensity);
        let bow_layer = smooth(0.55, 0.95, intensity);
        if pulse_layer > 0.0 {
            let pulse = self
                .plucks
                .iter_mut()
                .map(|pluck| pluck.pluck(table, rate))
                .sum::<f32>();
            let pulse = 1.3 * pulse_layer * self.pulse_tone.run(pulse);
            left += pulse;
            right += pulse;
        }
        if drum_layer > 0.0 {
            let thud = self.drum_thud.run(self.noise.next());
            let drums = 1.0
                * drum_layer
                * self
                    .drums
                    .iter_mut()
                    .map(|drum| drum.drum(table, 4.0 * thud, rate))
                    .sum::<f32>();
            left += drums;
            right += drums;
        }
        let (swell, ease) = (follow(0.6, rate), follow(0.9, rate));
        let [first, second] = &mut self.bowed;
        let (first, second) = (
            first.next(table, rate, swell, ease),
            second.next(table, rate, swell, ease),
        );
        let bowed = 0.45 * bow_layer * self.bow_tone.run(first + second);
        left += bowed * 0.85;
        right += bowed * 1.15;
        // A little louder as it builds, but never by much.
        let gain = MUSIC_GAIN * self.level * (0.8 + 0.1 * intensity);
        [left * gain, right * gain]
    }
}
