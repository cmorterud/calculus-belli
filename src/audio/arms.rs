//! How the Survey Directorate's and the Breakers' Union's missiles, big artillery, lasers and
//! explosions sound: each faction's idea (docs/faction-design.md), heard. The Garrison Corps' one
//! heavy blow is in `voices`.
//!
//! - The Directorate's are rings: a clean, round note, and more after it, evenly spaced, as its
//!   rings follow each other. Little noise, and nothing rough.
//! - The Breakers' are pairs: two shots just apart, dry and rough-edged, as two rails fire. Where
//!   they land is one cut: a crack, a tear, and shards falling after it.
//!
//! Each is about as loud and as long as the Garrison's of its kind, so that no side's fire is easier to
//! hear, and the great explosions keep the same thump and rumble under what is their own.

use std::f32::consts::TAU;

use super::voices::{envelope, moving, OneShot};
use super::LowPass;
use crate::render::instances::Gunnery;

/// How many times its `decay` a note is worked out for: by then it is too soft to hear.
const SPENT: f32 = 9.0;
/// How long a shard's tick lasts, in seconds, at most.
const SHARD_SECONDS: f32 = 0.003 + SPENT * 0.012;

/// One moment of a sound that plays once.
pub(super) struct Moment<'a> {
    /// How long it has played, and how long it lasts, in seconds.
    pub age: f32,
    pub length: f32,
    pub rate: f32,
    pub white: f32,
    /// From 0 to 1: how this one differs from the last of its kind.
    pub vary: f32,
    pub filters: &'a mut [LowPass; 5],
}

impl Moment<'_> {
    /// Noise through two low-passes in a row: a soft rush.
    fn rush(&mut self, cutoff: f32) -> f32 {
        let once = moving(&mut self.filters[0], cutoff, self.white, self.rate);
        moving(&mut self.filters[1], cutoff, once, self.rate)
    }

    /// The same without what is below `low`: drier, with no body to it.
    fn dry(&mut self, low: f32, high: f32) -> f32 {
        let rush = self.rush(high);
        rush - moving(&mut self.filters[2], low, rush, self.rate)
    }

    /// Noise below `cutoff`, a rumble, with nothing of a hiss left in it.
    fn rumble(&mut self, cutoff: f32) -> f32 {
        let once = moving(&mut self.filters[3], cutoff, self.white, self.rate);
        moving(&mut self.filters[4], cutoff, once, self.rate)
    }

    /// A note struck at `at`, sliding from one pitch to another over about `slide` seconds, and
    /// dying away by `decay`. Nothing before it is struck.
    fn note(&self, at: f32, (from, to): (f32, f32), slide: f32, attack: f32, decay: f32) -> f32 {
        let since = self.age - at;
        // Once it has died away it is not worked out: shards are many, and soon over.
        if since <= 0.0 || since > attack + SPENT * decay {
            return 0.0;
        }
        let cycles = to * since + (from - to) * slide * (1.0 - (-since / slide).exp());
        (cycles.fract() * TAU).sin() * self.struck(at, attack, decay)
    }

    /// The rise and fall of something struck at `at`.
    fn struck(&self, at: f32, attack: f32, decay: f32) -> f32 {
        let since = self.age - at;
        if since <= 0.0 {
            return 0.0;
        }
        envelope(since, attack, decay, self.length - at)
    }

    /// From 1 as it starts to 0, over about `seconds`.
    fn fading(&self, seconds: f32) -> f32 {
        (-self.age / seconds).exp()
    }

    /// A steady rise and fall from 0 to 1, `times` a second, highest as it starts.
    fn pulse(&self, times: f32) -> f32 {
        0.5 + 0.5 * (self.age * times * TAU).cos()
    }

    /// Shards falling: `count` dull ticks, scattered unevenly from `from` over `over` seconds, each
    /// two notes that do not agree, gone too soon to be heard as notes. Longer ones chime.
    fn shards(&self, count: u32, from: f32, over: f32, pitch: f32) -> f32 {
        // Only those falling now: each is over soon after it is struck.
        let along = |age: f32| ((age - from) * count as f32 / over).max(0.0) as u32;
        let (first, last) = (along(self.age - SHARD_SECONDS).saturating_sub(1), along(self.age));
        (first..count.min(last + 1))
            .map(|index| {
                let turn = (index + 1) as f32;
                // Scattered with no pattern, but the same all through one sound.
                let (stray, off) = ((turn * turn * 0.618_034 + self.vary).fract(), (turn * turn * 0.414_214 + self.vary * 3.0).fract());
                let at = from + over * (index as f32 + off) / count as f32;
                let pitch = pitch * (0.7 + 0.8 * stray);
                let tick = self.note(at, (pitch * 1.3, pitch), 0.01, 0.003, 0.012) + 0.7 * self.note(at, (pitch * 2.1, pitch * 1.57), 0.01, 0.003, 0.01);
                (1.0 - 0.75 * at / (from + over)) * tick
            })
            .sum()
    }
}

/// The next sample of a faction's own sound, or `None` where it is the same for all.
pub(super) fn next(sound: OneShot, moment: &mut Moment) -> Option<f32> {
    match sound.gunnery() {
        Gunnery::Powder => None,
        Gunnery::Field => survey(sound, moment),
        Gunnery::Rail => breakers(sound, moment),
    }
}

/// The Survey Directorate's: rings.
fn survey(sound: OneShot, now: &mut Moment) -> Option<f32> {
    let bend = 0.96 + 0.08 * now.vary;
    Some(match sound {
        // A thread of light through a row of rings: a soft, airy note, falling, in quick beads.
        OneShot::Laser(_) => {
            let beads = 0.25 + 0.75 * now.pulse(27.0);
            let thread = now.note(0.0, (640.0 * bend, 330.0 * bend), 0.09, 0.006, 0.09);
            let air = now.dry(500.0, 900.0 + 900.0 * now.fading(0.06)) * now.struck(0.0, 0.006, 0.07);
            beads * (0.75 * thread + 2.6 * air)
        }
        // A sealed pod leaving on its field: two notes a fifth apart, gliding up a little and away,
        // beating as its rings go by, under a breath of air. No roar.
        OneShot::Missile(_) => {
            let rings = 0.4 + 0.6 * now.pulse(9.0);
            let hum = now.note(0.0, (150.0 * bend, 235.0 * bend), 0.2, 0.05, 0.28) + 0.5 * now.note(0.0, (225.0 * bend, 352.0 * bend), 0.2, 0.05, 0.22);
            let air = now.rush(350.0 + 650.0 * (1.0 - now.fading(0.15))) * now.struck(0.0, 0.05, 0.25);
            rings * (0.7 * hum + 0.45 * now.note(0.0, (450.0 * bend, 704.0 * bend), 0.2, 0.06, 0.2)) + 5.2 * air
        }
        // A deep, round note struck clean, and its rings going out: the same note four times more,
        // evenly spaced, each softer and lower. Further off, the snap at its front is gone.
        OneShot::Artillery { size, far, .. } => {
            let (high, low) = ((104.0 - 34.0 * size) * bend, (52.0 - 14.0 * size) * bend);
            let decay = 0.2 + 0.22 * size;
            let over = 1.0 - 0.6 * far;
            let boom = now.note(0.0, (high, low), 0.07, 0.006, decay) + over * (0.5 * now.note(0.0, (high * 3.0, low * 3.0), 0.09, 0.008, decay * 0.6) + 0.3 * now.note(0.0, (high * 5.0, low * 5.0), 0.09, 0.008, decay * 0.4));
            let rings: f32 = (1..=4)
                .map(|ring| {
                    let ring = ring as f32;
                    let lower = low * (1.0 - 0.06 * ring);
                    0.72_f32.powf(ring) * (now.note(0.27 * ring, (lower * 4.4, lower * 3.0), 0.12, 0.04, 0.15 + 0.08 * size) + 0.45 * over * now.note(0.27 * ring, (lower * 8.8, lower * 6.0), 0.12, 0.04, 0.12))
                })
                .sum();
            let snap = now.dry(500.0, 2_200.0 - 1_400.0 * far) * now.struck(0.0, 0.005, 0.02) * (1.0 - 0.7 * far);
            let mist = now.rumble(260.0) * now.struck(0.0, 0.03, 0.35 + 0.35 * size);
            0.95 * boom + 0.95 * rings + 11.0 * snap + 6.0 * mist
        }
        // One smooth ball of light, and a ring running out from it: a round thump, and a note over it
        // that opens a moment later and slides down as it spreads.
        OneShot::Impact(size, _) => {
            let low = (112.0 - 48.0 * size) * bend;
            let thump = now.note(0.0, (low, low * 0.5), 0.08, 0.005, 0.08 + 0.26 * size);
            let ring = now.note(0.02 + 0.03 * size, (low * 4.2, low * 1.7), 0.1 + 0.1 * size, 0.025, 0.09 + 0.16 * size);
            let mist = now.rush(650.0 - 300.0 * size) * now.struck(0.0, 0.01, 0.05 + 0.15 * size);
            0.8 * thump + (0.6 - 0.15 * size) * ring + (0.2 - 0.1 * size) * now.note(0.02 + 0.03 * size, (low * 8.4, low * 3.4), 0.1 + 0.1 * size, 0.025, 0.07 + 0.1 * size) + 2.0 * mist
        }
        // The same, larger, with a second ring after the first, and its field running down to nothing.
        OneShot::Destroyed(size, _) => {
            let low = (96.0 - 42.0 * size) * bend;
            let thump = now.note(0.0, (low, low * 0.45), 0.12, 0.006, 0.15 + 0.35 * size);
            let gap = 0.17 + 0.12 * size;
            let rings = now.note(0.03, (low * 6.2, low * 2.6), 0.14 + 0.1 * size, 0.03, 0.12 + 0.16 * size) + 0.65 * now.note(0.03 + gap, (low * 5.4, low * 2.2), 0.14 + 0.1 * size, 0.03, 0.12 + 0.16 * size);
            let field = now.note(0.0, (low * 2.6, low * 0.8), 0.3 + 0.2 * size, 0.02, 0.2 + 0.3 * size);
            let mist = now.rush(550.0 - 250.0 * size) * now.struck(0.0, 0.01, 0.1 + 0.25 * size);
            0.7 * thump + 0.62 * rings + 0.3 * field + 2.6 * mist
        }
        // The thump and rumble of any commander's, a smoother, darker roar, and four deep rings.
        OneShot::CommanderExplosion(_) => {
            let thump = now.note(0.0, (58.0, 26.0), 0.18, 0.008, 0.35);
            let rings: f32 = (0..4)
                .map(|ring| {
                    let ring = ring as f32;
                    0.78_f32.powf(ring) * (now.note(0.08 + 0.42 * ring, (270.0 - 26.0 * ring, 104.0 - 9.0 * ring), 0.22, 0.05, 0.26) + 0.5 * now.note(0.08 + 0.42 * ring, (540.0 - 52.0 * ring, 208.0 - 18.0 * ring), 0.22, 0.05, 0.2))
                })
                .sum();
            let roar = now.rush(170.0 + 500.0 * now.fading(0.7)) * now.struck(0.0, 0.012, 1.0);
            let rumble = now.rumble(90.0) * now.struck(0.0, 0.05, 1.6);
            0.8 * thump + 0.75 * rings + 5.0 * roar + 7.0 * rumble
        }
        // One cloud, ringed up its column: the same thump and rumble, and through its roar six slow
        // swells, each a little higher than the last as they climb.
        OneShot::Nuke(_) => {
            let thump = now.note(0.0, (48.0, 22.0), 0.3, 0.015, 0.6);
            let opening = (1.0 - now.fading(0.3)) * now.fading(2.5);
            let rings: f32 = (0..6)
                .map(|ring| {
                    let ring = ring as f32;
                    0.82_f32.powf(ring) * (now.note(0.35 + 0.7 * ring, (150.0 + 22.0 * ring, 92.0 + 16.0 * ring), 0.35, 0.12, 0.34) + 0.5 * now.note(0.35 + 0.7 * ring, (300.0 + 44.0 * ring, 184.0 + 32.0 * ring), 0.35, 0.12, 0.28))
                })
                .sum();
            let roar = now.rush(110.0 + 480.0 * opening) * now.struck(0.0, 0.02, 2.8);
            let rumble = now.rumble(70.0) * now.struck(0.0, 0.2, 4.0);
            0.8 * thump + 0.7 * rings + 6.0 * roar + 10.0 * rumble
        }
        _ => return None,
    })
}

/// The Breakers' Union's: pairs in flight, and one cut where they land.
fn breakers(sound: OneShot, now: &mut Moment) -> Option<f32> {
    let bend = 0.95 + 0.1 * now.vary;
    Some(match sound {
        // Two thin bars: two dry zaps just apart, each a snap and a short buzz of two notes that
        // fight, the second a little higher.
        OneShot::Laser(_) => {
            let second = 0.075;
            let zap = |at: f32, pitch: f32| now.note(at, (pitch * 0.8, pitch), 0.02, 0.005, 0.035) + 0.8 * now.note(at, (pitch * 0.87, pitch * 1.09), 0.02, 0.005, 0.035);
            let buzz = zap(0.0, 260.0 * bend) + 0.9 * zap(second, 310.0 * bend);
            let snaps = now.struck(0.0, 0.005, 0.02) + 0.9 * now.struck(second, 0.005, 0.02);
            0.52 * buzz + 3.4 * now.dry(500.0, 1_900.0) * snaps
        }
        // Two darts braced together: two motors catching, one after the other, each a rough, dry
        // rush, and their two low notes beating against each other as they go.
        OneShot::Missile(_) => {
            let second = 0.15;
            let rasp = 0.1 + 0.9 * now.pulse(29.0);
            let motors = now.struck(0.0, 0.012, 0.045) + now.struck(second, 0.012, 0.2);
            let rush = now.dry(260.0, 700.0 + 700.0 * (1.0 - now.fading(0.12))) * motors * rasp;
            let drive = now.note(0.0, (150.0 * bend, 205.0 * bend), 0.15, 0.012, 0.06) + now.note(second, (168.0 * bend, 236.0 * bend), 0.15, 0.012, 0.24) + 0.8 * now.note(second, (180.0 * bend, 255.0 * bend), 0.15, 0.012, 0.24);
            6.4 * rush + 0.45 * drive * (0.4 + 0.6 * rasp)
        }
        // Two rails, one after the other: a crack and a deep thud, twice, the second heavier, and the
        // charge left on the rails humming down after them. Further off, only the thuds carry.
        OneShot::Artillery { size, far, .. } => {
            let second = 0.13 + 0.03 * size;
            let (high, low) = ((112.0 - 36.0 * size) * bend, (46.0 - 13.0 * size) * bend);
            let thuds = 0.75 * now.note(0.0, (high, low * 1.2), 0.05, 0.006, 0.06 + 0.03 * size) + now.note(second, (high, low), 0.06, 0.006, 0.2 + 0.24 * size);
            let cracks = now.struck(0.0, 0.005, 0.016) + now.struck(second, 0.005, 0.02 + 0.01 * size);
            let crack = now.dry(420.0, 2_300.0 - 1_500.0 * far) * cracks * (1.0 - 0.65 * far);
            let charge = (now.note(second, (low * 5.2, low * 3.8), 0.4, 0.04, 0.3 + 0.25 * size) + now.note(second, (low * 5.5, low * 4.1), 0.4, 0.04, 0.3 + 0.25 * size)) * (0.5 + 0.5 * now.pulse(15.0));
            let echo = 0.3 * now.note(second + 0.33 + 0.12 * now.vary, (high * 0.9, low), 0.06, 0.02, 0.2 + 0.2 * size);
            let body = now.rumble(150.0) * now.struck(second, 0.01, 0.3 + 0.35 * size);
            thuds + 9.0 * crack + 0.42 * charge + echo + 6.0 * body
        }
        // One cut: a dry crack, a tear that falls fast through the middle of the range, a short thud,
        // and shards after it. No ball of fire, so no burst.
        OneShot::Impact(size, _) => {
            let low = (125.0 - 55.0 * size) * bend;
            let thud = now.note(0.0, (low, low * 0.55), 0.05, 0.004, 0.06 + 0.16 * size);
            let tear = now.dry(180.0, (1_500.0 - 700.0 * size) * (0.25 + 0.75 * now.fading(0.05 + 0.06 * size))) * now.struck(0.0, 0.004, 0.05 + 0.12 * size);
            let shards = now.shards(4 + (6.0 * size) as u32, 0.07 + 0.05 * size, 0.18 + 0.45 * size, 620.0 - 260.0 * size);
            0.85 * thud + 3.2 * tear + 0.45 * shards
        }
        // The same, larger: a longer tear, its hull splitting in a rough, slowing rattle, and more
        // shards, falling for longer.
        OneShot::Destroyed(size, _) => {
            let low = (104.0 - 44.0 * size) * bend;
            let thud = now.note(0.0, (low, low * 0.5), 0.08, 0.006, 0.12 + 0.28 * size);
            let split = 0.08 + 0.92 * now.pulse(19.0 - 7.0 * size).powi(2);
            let tear = now.dry(130.0, (350.0 + 950.0 * now.fading(0.16)) * (1.0 - 0.4 * size)) * now.struck(0.0, 0.006, 0.12 + 0.26 * size) * split;
            let shards = now.shards(7 + (8.0 * size) as u32, 0.12 + 0.1 * size, 0.35 + 0.75 * size, 520.0 - 240.0 * size);
            0.8 * thud + 7.4 * tear + 0.55 * shards
        }
        // The thump and rumble of any commander's under one great cut: a crack, a tear that rattles as
        // it opens, and shards coming down for two seconds.
        OneShot::CommanderExplosion(_) => {
            let thump = now.note(0.0, (58.0, 26.0), 0.18, 0.008, 0.35);
            let split = 1.0 - 0.8 * now.fading(0.5) * (1.0 - now.pulse(9.0).powi(2));
            let tear = now.dry(110.0, 200.0 + 1_500.0 * now.fading(0.45)) * now.struck(0.0, 0.008, 0.75) * split;
            let shards = now.shards(22, 0.35, 2.4, 330.0);
            let rumble = now.rumble(90.0) * now.struck(0.0, 0.05, 1.6);
            0.8 * thump + 8.2 * tear + 0.5 * shards + 7.0 * rumble
        }
        // One mushroom cloud: the same thump, roar and rumble, opened by one crack, its roar beating
        // like their drives until it evens out.
        OneShot::Nuke(_) => {
            let thump = now.note(0.0, (48.0, 22.0), 0.3, 0.015, 0.6);
            let opening = (1.0 - now.fading(0.3)) * now.fading(2.5);
            let crack = 1_300.0 * now.fading(0.07);
            let beat = 1.0 - 0.75 * now.fading(1.2) * (1.0 - now.pulse(4.0));
            let roar = now.rush(120.0 + 700.0 * opening + crack) * now.struck(0.0, 0.012, 2.6) * beat;
            let charge = now.note(0.1, (236.0, 104.0), 1.6, 0.3, 1.8) + now.note(0.1, (247.0, 111.0), 1.6, 0.3, 1.8);
            let rumble = now.rumble(70.0) * now.struck(0.0, 0.2, 4.0);
            0.8 * thump + 6.2 * roar + 0.26 * charge + 10.0 * rumble
        }
        _ => return None,
    })
}
