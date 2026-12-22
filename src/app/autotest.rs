//! `--autotest`: what a test run in the window measures and captures.

use std::path::PathBuf;
use std::time::Duration;

use sim_engine::driver::DriverResult;
use sim_engine::render::pipeline::{FrameScene, Renderer, UiFrame};

use web_time::Instant;

/// Frames ignored at the start of a test run, while shaders and buffers warm up. A machine too
/// slow to draw that many warms up for this share of the run instead, so that it still measures.
const WARMUP_FRAMES: usize = 120;
const WARMUP_SHARE: f64 = 0.125;

/// At 60 Hz, a frame interval this long means a vsync was missed. Intervals near
/// the nominal 16.67 ms carry timestamp jitter, so they cannot be compared directly.
const DROPPED_FRAME_MS: f64 = 25.0;

/// What a test run measures and which screenshots it still owes.
pub struct Autotest {
    pub duration: Duration,
    pub started: Option<Instant>,
    pub frame_times: Vec<Duration>,
    /// Frame time with the wait for a drawable removed: the work this program actually does.
    pub work_times: Vec<Duration>,
    /// Frame time paired with altitude, for finding which zoom levels are slow.
    pub frames_by_altitude: Vec<(f64, Duration)>,
    pub capture_dir: Option<PathBuf>,
    pub capture_points: Vec<f64>,
    /// A fixed view held instead of the zoom sweep (`--look-at`).
    pub look_at: Option<[f64; 3]>,
    pub peak_projectiles: usize,
    pub peak_instances: usize,
}

impl Autotest {
    /// Whether frames count yet, `frames` into the run and `fraction` of the way through it.
    pub fn is_warm(frames: usize, fraction: Option<f64>) -> bool {
        frames > WARMUP_FRAMES || fraction.is_some_and(|fraction| fraction >= WARMUP_SHARE)
    }

    pub fn new(seconds: u32, capture_dir: Option<PathBuf>, look_at: Option<[f64; 3]>) -> Self {
        Self {
            duration: Duration::from_secs(u64::from(seconds)),
            started: None,
            frame_times: Vec::new(),
            work_times: Vec::new(),
            frames_by_altitude: Vec::new(),
            capture_dir,
            // Progress through the run at which to take screenshots: over the zoom sweep, or
            // every twentieth of the run from a fixed view.
            capture_points: if look_at.is_some() { (1..20).map(|step| f64::from(step) / 20.0).collect() } else { vec![0.02, 0.15, 0.22, 0.30, 0.42, 0.50] },
            look_at,
            peak_projectiles: 0,
            peak_instances: 0,
        }
    }

    /// Zooms from the minimum to the maximum altitude and back over the whole run.
    pub fn altitude_at(progress: f64, min_altitude: f64, max_altitude: f64) -> f64 {
        let sweep = 1.0 - (progress * 2.0 - 1.0).abs();
        (min_altitude.ln() + (max_altitude.ln() - min_altitude.ln()) * sweep).exp()
    }

    pub fn report(&mut self, result: DriverResult) {
        let mut times = self.frame_times.clone();
        times.sort_unstable();
        // The checksum says the match played, whether or not a frame was drawn in time.
        if times.is_empty() {
            println!("autotest: no frames recorded");
            println!("autotest: tick {} checksum {:016x}", result.tick, result.checksum);
            return;
        }
        let at = |percent: usize| times[(times.len() * percent / 100).min(times.len() - 1)].as_secs_f64() * 1000.0;
        let total: f64 = times.iter().map(Duration::as_secs_f64).sum();
        let average_fps = times.len() as f64 / total;
        let dropped = times.iter().filter(|time| time.as_secs_f64() * 1000.0 > DROPPED_FRAME_MS).count();
        let mut work = self.work_times.clone();
        work.sort_unstable();
        let work_p99 = work[(work.len() * 99 / 100).min(work.len() - 1)].as_secs_f64() * 1000.0;
        let verdict = |passed: bool| if passed { "PASS" } else { "FAIL" };
        println!("autotest: {} frames over {total:.1} s", times.len());
        println!("  average FPS {average_fps:.1}   limit 59.5: {}", verdict(average_fps >= 59.5));
        println!(
            "  frame interval p50 {:.2} ms   p99 {:.2} ms   max {:.2} ms   p99 limit {DROPPED_FRAME_MS:.0} ms: {}",
            at(50),
            at(99),
            times[times.len() - 1].as_secs_f64() * 1000.0,
            verdict(at(99) <= DROPPED_FRAME_MS),
        );
        println!("  dropped frames (over {DROPPED_FRAME_MS:.0} ms): {dropped}");
        println!("  work per frame p99 {work_p99:.2} ms   limit 16.70 ms: {}", verdict(work_p99 <= 16.7));
        let bands = [(0.0, 100.0), (100.0, 1_000.0), (1_000.0, 10_000.0), (10_000.0, f64::MAX)];
        for (low, high) in bands {
            let mut band: Vec<Duration> = self
                .frames_by_altitude
                .iter()
                .filter(|(altitude, _)| *altitude >= low && *altitude < high)
                .map(|(_, time)| *time)
                .collect();
            band.sort_unstable();
            if !band.is_empty() {
                let at = |percent: usize| band[(band.len() * percent / 100).min(band.len() - 1)].as_secs_f64() * 1000.0;
                println!("  altitude {low:>6.0}+  {:>5} frames   p50 {:>5.2} ms   p99 {:>5.2} ms", band.len(), at(50), at(99));
            }
        }
        println!("  peak {} instances, {} projectiles", self.peak_instances, self.peak_projectiles);
        println!("autotest: tick {} checksum {:016x}", result.tick, result.checksum);
    }
}

/// Saves a picture of the scene to `path`, and with `both`, once without bloom there and once
/// with it beside it, named with _bloom, leaving bloom on.
pub fn capture(renderer: &mut Renderer, scene: &FrameScene<'_>, ui: Option<&UiFrame>, path: &std::path::Path, both: bool) -> std::io::Result<()> {
    if !both {
        return renderer.capture(scene, ui, path);
    }
    renderer.set_bloom(false);
    renderer.capture(scene, ui, path)?;
    if !renderer.set_bloom(true) {
        return Ok(());
    }
    let stem = path.file_stem().map_or_else(String::new, |stem| stem.to_string_lossy().into_owned());
    renderer.capture(scene, ui, &path.with_file_name(format!("{stem}_bloom.bmp")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slow_machine_still_measures_frames() {
        assert!(!Autotest::is_warm(120, Some(0.03)));
        assert!(Autotest::is_warm(121, Some(0.03)));
        assert!(Autotest::is_warm(20, Some(0.125)), "20 frames in an eighth of the run is all there will be");
    }

    #[test]
    fn the_zoom_sweep_goes_out_and_back() {
        let at = |progress| Autotest::altitude_at(progress, 100.0, 10_000.0).round();
        assert_eq!([at(0.0), at(0.25), at(0.5), at(1.0)], [100.0, 1_000.0, 10_000.0, 100.0]);
    }
}
