//! The match's opening, planetfall (`render::planetfall`), as the window plays it: it moves the
//! camera, and on this machine holds the match's clock until it is done.

use sim_engine::render::camera::{Camera, HeightField};
use sim_engine::render::planetfall::Planetfall;
use sim_engine::sim::components::SimId;
use sim_engine::sim::world::{SimSnapshot, UnitView};

#[derive(Default)]
pub struct Opening {
    /// The pods on their way down, while any are.
    pub flight: Option<Planetfall>,
    /// Whether matches here open with planetfall at all.
    pub wanted: bool,
    /// Whether the match waits for it.
    waits: bool,
    /// Waiting for the first snapshot, or a campaign level's briefing to close.
    pub pending: bool,
    pub holds_camera: bool,
    holds_clock: bool,
    /// A campaign level's briefing is up, and the clock waits for it as well.
    briefing: bool,
    /// Where the opening hands the camera back, x, y and altitude: where it would have started.
    view: [f64; 3],
    /// Pictures taken of it so far (`--entrance-capture`).
    #[cfg(not(target_arch = "wasm32"))]
    pub frames: u32,
}

impl Opening {
    /// `briefed` for a match that waits behind a briefing first, and `view` for where the
    /// camera starts.
    pub fn new(wanted: bool, waits: bool, briefed: bool, view: [f64; 3]) -> Self {
        Self { wanted, waits, pending: wanted && !briefed, holds_clock: waits, briefing: briefed, view, ..Self::default() }
    }

    /// The match starts again, and opens again.
    pub fn again(&mut self, briefed: bool) {
        (self.flight, self.pending, self.holds_clock, self.briefing) = (None, self.wanted && !briefed, self.waits, briefed);
    }

    /// The match goes on from where it was saved: there is no opening until it starts again.
    pub fn pass(&mut self) {
        (self.flight, self.pending, self.holds_clock, self.briefing) = (None, false, false, false);
    }

    /// The briefing has been read: the opening is next.
    pub fn briefed(&mut self) {
        (self.pending, self.briefing) = (self.wanted, false);
    }

    /// Any key or click cuts it short, while it has the camera. Whether it did.
    pub fn skip(&mut self) -> bool {
        if self.holds_camera {
            if let Some(flight) = &mut self.flight {
                flight.skip();
            }
        }
        self.holds_camera
    }

    /// How far into its titles it is, while it has the camera.
    pub fn time(&self) -> Option<f64> {
        self.flight.as_ref().filter(|_| self.holds_camera).map(Planetfall::time)
    }

    /// Begins once there is a first snapshot to land the commanders of.
    pub fn begin_if_due(&mut self, snapshot: &SimSnapshot, is_commander: impl Fn(&UnitView) -> bool, heights: &HeightField, followed: Option<SimId>, middle: [f64; 2]) {
        if self.pending && !snapshot.units.is_empty() {
            self.pending = false;
            self.flight = Planetfall::new(snapshot, is_commander, heights, followed, middle);
            self.holds_camera = self.flight.is_some();
        }
    }

    /// Plays on by `dt` seconds, moving the camera. `online` has the pods follow commanders
    /// who are already under way. Returns true once, when the match's clock can start.
    pub fn advance(&mut self, dt: f64, online: bool, snapshot: &SimSnapshot, camera: &mut Camera, heights: &HeightField) -> bool {
        if let Some(flight) = &mut self.flight {
            flight.advance(dt);
            if online {
                flight.track(snapshot, heights);
            }
            if let Some(shot) = flight.shot(camera, self.view).filter(|_| self.holds_camera) {
                camera.look_at(shot.focus[0], shot.focus[1], shot.altitude);
                camera.set_view(shot.yaw, Some(shot.pitch));
            }
        }
        // Handed back: the usual view where the match always started, and the clock running.
        if self.holds_camera && self.flight.as_ref().is_none_or(Planetfall::camera_done) {
            self.holds_camera = false;
            camera.end_orbit();
            camera.look_at(self.view[0], self.view[1], self.view[2]);
        }
        let start_clock = self.holds_clock && !self.briefing && !self.pending && !self.holds_camera;
        if start_clock {
            self.holds_clock = false;
        }
        if self.flight.as_ref().is_some_and(Planetfall::finished) {
            self.flight = None;
        }
        start_clock
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn advance(opening: &mut Opening) -> bool {
        let heights = HeightField::new(2, vec![0; 4], 100.0, 1.0);
        opening.advance(0.1, false, &SimSnapshot::default(), &mut Camera::new(100.0, [100.0, 100.0]), &heights)
    }

    #[test]
    fn a_match_behind_a_briefing_waits_for_it() {
        let mut opening = Opening::new(true, true, true, [0.0; 3]);
        assert!(!advance(&mut opening), "the briefing is still up");
        opening.briefed();
        assert!(opening.pending && !advance(&mut opening), "and then the opening plays");
        opening.pass();
        assert!(!advance(&mut opening), "a saved match starts when its player says so");
    }
}
