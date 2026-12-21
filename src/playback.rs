//! When each tick's snapshot is shown. A frame draws the world between two snapshots, so the
//! motion on screen is only as even as the moments they are taken up. Taken up as they arrive,
//! which was how it worked until 2026-12-21, one that came a few milliseconds late held every
//! unit still for a frame, and the next one made them jump: a steady stutter in the browser,
//! where the simulation's worker keeps time by coarse timers and its messages wait their turn.
//!
//! So snapshots are taken up on an even beat instead, one tick apart, and wait here until
//! theirs. The beat finds its own place: a snapshot that misses it moves it back to when that
//! one came, after which others as late are in time, and while all of them come early, it
//! creeps forward again, so that the wait is no longer than the unevenness asks for. On the
//! desktop, whose simulation thread keeps close time, that is next to nothing.
//!
//! This is presentation code: the simulation's own clock is `driver`'s.

use std::collections::VecDeque;
use std::time::Duration;

use crate::driver::TICK_DURATION;

/// Snapshots kept waiting at normal speed before the picture catches up at once: more only
/// pile up when frames stopped for a while, as in a hidden tab.
const MOST_WAITING: usize = 3;
/// How many of the latest snapshots tell how early they come.
const REMEMBERED: usize = 20;
/// How early the latest of them may still come before the beat creeps forward.
const SLACK: Duration = Duration::from_millis(4);
/// The most the beat creeps forward in one tick, as a share of it: too little to see.
const CREEP: f64 = 0.03;

/// A snapshot waiting for its beat.
struct Waiting<T> {
    snapshot: T,
    tick: u32,
    /// When the frame that found it was.
    came: Duration,
}

/// Hands on snapshots (`T`) on an even beat. Times are since any fixed moment.
pub struct Playback<T> {
    waiting: VecDeque<Waiting<T>>,
    /// The tick of the snapshot shown now, once there is one.
    shown: Option<u32>,
    /// When the snapshot shown now was taken up, on the beat, and when the next is due.
    since: Duration,
    due: Duration,
    /// This frame and the one before it.
    now: Duration,
    before: Duration,
    /// How early each of the latest snapshots came, by the beat as it is now.
    early: VecDeque<Duration>,
    /// Whether it is catching up, after a pile of them.
    hurrying: bool,
}

impl<T> Default for Playback<T> {
    fn default() -> Self {
        Self {
            waiting: VecDeque::new(),
            shown: None,
            since: Duration::ZERO,
            due: Duration::ZERO,
            now: Duration::ZERO,
            before: Duration::ZERO,
            early: VecDeque::new(),
            hurrying: false,
        }
    }
}

impl<T> Playback<T> {
    /// Starts a frame, at `now`.
    pub fn frame(&mut self, now: Duration) {
        self.before = std::mem::replace(&mut self.now, now);
    }

    /// Takes in a snapshot this frame found, of `tick`.
    pub fn arrived(&mut self, snapshot: T, tick: u32) {
        self.waiting.push_back(Waiting { snapshot, tick, came: self.now });
    }

    /// The next snapshot to show, if its beat has come: call until there is none. `interval` is
    /// how long a tick lasts. A snapshot of any tick but the next, as after a seek or a change
    /// of view, is shown at once, with all before it.
    pub fn take(&mut self, interval: Duration) -> Option<T> {
        let mut last = self.shown;
        let jumps = self.waiting.iter().any(|waiting| last.replace(waiting.tick).is_none_or(|last| waiting.tick != last + 1));
        // Sped up, several ticks come and go within a frame.
        let most = MOST_WAITING.max((TICK_DURATION.as_secs_f64() / interval.as_secs_f64()) as usize);
        self.hurrying = if self.hurrying { self.waiting.len() > 1 } else { self.waiting.len() > most };
        let at_once = jumps || self.hurrying;
        if self.now < self.due && !at_once {
            return None;
        }
        let Waiting { snapshot, tick, came } = self.waiting.pop_front()?;
        // Late if a frame has already gone by that should have shown it.
        if at_once || came > self.due && self.before >= self.due {
            self.since = self.now;
            self.early.clear();
        } else {
            self.since = self.due;
            self.early.push_back(self.due.saturating_sub(came));
        }
        self.due = self.since + interval;
        if self.early.len() > REMEMBERED {
            self.early.pop_front();
        }
        if self.early.len() == REMEMBERED {
            let spare = self.early.iter().min().map_or(Duration::ZERO, |least| least.saturating_sub(SLACK)).min(interval.mul_f64(CREEP));
            self.due -= spare;
            for early in &mut self.early {
                *early -= spare;
            }
        }
        self.shown = Some(tick);
        Some(snapshot)
    }

    /// How far this frame is from the snapshot before the one shown, at 0, to it, at 1.
    pub fn alpha(&self) -> f64 {
        let span = self.due.saturating_sub(self.since).as_secs_f64();
        if span <= 0.0 {
            return 1.0;
        }
        (self.now.saturating_sub(self.since).as_secs_f64() / span).min(1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: f64 = 1000.0 / 60.0;

    fn ms(value: f64) -> Duration {
        Duration::from_secs_f64(value / 1000.0)
    }

    /// Plays `ticks` ticks that each come `late(tick)` ms after their time, at 60 frames a
    /// second, and returns for each frame after the first `settle` seconds how far, in ms, the
    /// motion went astray from the time that passed, and how far
    /// behind it plays at the end, beyond the one tick that drawing between two takes.
    fn play(ticks: u32, phase: f64, settle: f64, late: impl Fn(u32) -> f64) -> (Vec<f64>, f64) {
        let mut playback = Playback::default();
        let (mut astray, mut next, mut last, mut behind) = (Vec::new(), 0, None, 0.0);
        let mut current = 0;
        for frame in 0..(f64::from(ticks) * 100.0 / FRAME) as u32 {
            let now = f64::from(frame) * FRAME + phase;
            playback.frame(ms(now));
            while next < ticks && f64::from(next) * 100.0 + late(next) <= now {
                playback.arrived(next, next);
                next += 1;
            }
            while let Some(tick) = playback.take(TICK_DURATION) {
                assert!(tick == 0 || tick == current + 1, "every tick is shown, in turn");
                current = tick;
            }
            let shown = (f64::from(current) + playback.alpha()) * 100.0;
            behind = now - shown;
            if let Some(last) = last.replace(shown).filter(|_| now > settle * 1000.0) {
                let moved: f64 = shown - last;
                astray.push((moved - FRAME).abs());
            }
        }
        (astray, behind)
    }

    /// Up to `most` ms, a different amount each tick, without a pattern.
    fn jitter(tick: u32, most: f64) -> f64 {
        f64::from(tick.wrapping_mul(2_654_435_761) >> 16) / 65_536.0 * most
    }

    #[test]
    fn uneven_arrivals_still_play_evenly() {
        for phase in [0.0, 3.0, 8.0, 12.0, 16.0] {
            for most in [0.0, 2.0, 8.0, 25.0] {
                let (astray, behind) = play(600, phase, 10.0, |tick| jitter(tick, most));
                let hitches = astray.iter().filter(|&&off| off > FRAME * 0.5).count();
                assert_eq!(hitches, 0, "{most} ms of unevenness, frames {phase} ms off the ticks");
                // No later than the latest of them, but for a frame to find it in and the slack.
                assert!(behind < most + FRAME * 2.0 + 5.0, "{behind} ms behind with {most} ms of unevenness");
            }
        }
    }

    #[test]
    fn one_long_wait_is_made_up_again() {
        let (_, behind) = play(600, 5.0, 0.0, |tick| if tick == 40 { 90.0 } else { 0.0 });
        assert!(behind < FRAME * 2.0 + 5.0, "{behind} ms behind long after one late tick");
    }

    #[test]
    fn a_seek_and_a_pile_are_shown_at_once() {
        let mut playback = Playback::default();
        let all = |playback: &mut Playback<u32>| std::iter::from_fn(|| playback.take(TICK_DURATION)).collect::<Vec<_>>();
        playback.frame(ms(0.0));
        playback.arrived(0, 0);
        assert_eq!(all(&mut playback), [0]);
        playback.frame(ms(10.0));
        playback.arrived(1, 1);
        assert!(all(&mut playback).is_empty(), "the next tick waits for its beat");
        playback.frame(ms(20.0));
        playback.arrived(500, 500);
        assert_eq!(all(&mut playback), [1, 500], "after a seek nothing waits");
        // The same tick again, seen by another side, while paused.
        playback.frame(ms(30.0));
        playback.arrived(500, 500);
        assert_eq!(all(&mut playback), [500]);
        // Back from a hidden tab, where frames stop but the simulation goes on.
        playback.frame(ms(5_000.0));
        for tick in 501..550 {
            playback.arrived(tick, tick);
        }
        assert_eq!(all(&mut playback).len(), 48, "all but the last, which is the next to show");
    }

    #[test]
    fn a_match_sped_up_keeps_up() {
        let mut playback = Playback::default();
        let interval = TICK_DURATION / 16;
        let (mut next, mut shown) = (0, 0);
        for frame in 0..600 {
            let now = f64::from(frame) * FRAME;
            playback.frame(ms(now));
            while f64::from(next) * 6.25 <= now {
                playback.arrived(next, next);
                next += 1;
            }
            while let Some(tick) = playback.take(interval) {
                shown = tick;
            }
            assert!(next - shown < 8, "{} ticks behind", next - shown);
        }
    }
}
