//! Writes the game's own score to a WAV file for as long as a film runs, its intensity following a
//! curve in place of a match's fighting: `<second>:<intensity from 0 to 1>` points, straight lines
//! between them. For the launch trailer (docs/launch-media.md).
//!
//! `cargo run --release --example film_score -- out.wav 75 0:0.1,12:0.4,40:1`
//!
//! A chord lasts six seconds and a bar three, from the first sample, so cuts on multiples of three
//! seconds land on the beat.
use sim_engine::audio::{wav, Score};

const RATE: u32 = 48_000;

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [out, seconds, curve] = arguments.as_slice() else { panic!("film_score <out.wav> <seconds> <second:intensity,...>") };
    let seconds: f32 = seconds.parse().expect("a number of seconds");
    let number = |text: &str| text.parse::<f32>().expect("numbers in the curve");
    let points: Vec<(f32, f32)> = curve.split(',').map(|point| point.split_once(':').expect("second:intensity")).map(|(at, level)| (number(at), number(level))).collect();
    let intensity = |time: f32| {
        let next = points.iter().position(|point| point.0 > time);
        match next {
            Some(0) => points[0].1,
            None => points.last().expect("a point").1,
            Some(next) => {
                let (from, to) = (points[next - 1], points[next]);
                from.1 + (to.1 - from.1) * (time - from.0) / (to.0 - from.0)
            }
        }
    };
    let mut score = Score::new(RATE as f32);
    // Louder than under a match: the film's sounds are mixed round it.
    let frames: Vec<[f32; 2]> = (0..(seconds * RATE as f32) as usize).map(|sample| score.next(1.0, intensity(sample as f32 / RATE as f32)).map(|side| side * 4.0)).collect();
    std::fs::write(out, wav(&frames, RATE)).expect("the score saves");
}
