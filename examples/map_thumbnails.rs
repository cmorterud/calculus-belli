//! Draws the website's map pictures (assets/web/maps/<name>.png): each map from above, as the
//! game itself draws it, with its deposits in cyan and vents in orange, the 1v1 starts blue and
//! red, and the team starts yellow. North is up, as on the minimap. Needs no window.
//!
//! `cargo run --release --example map_thumbnails -- <folder> [name...]`
//!
//! Without names it draws every picture the website uses: the bundled maps, `skirmish`, and
//! `generate`, the three kinds of generated map side by side. `scripts/site_media.sh` runs it and
//! makes the files small.
use sim_engine::math::fp::Vec2Fp;
use sim_engine::player_colors::{AllyColors, PlayerColors};
use sim_engine::render::camera::{Camera, HeightField};
use sim_engine::render::climate::Climate;
use sim_engine::render::flora::Flora;
use sim_engine::render::instances::{unit_looks, InstanceBatches};
use sim_engine::render::pipeline::{FrameScene, Renderer};
use sim_engine::render::scene::{FrameInputs, MapFeatures, WorldScene};
use sim_engine::sim::config::TERRAIN_CELL_UNITS;
use sim_engine::sim::maps::{self, Choices, MapSettings};
use sim_engine::sim::scenario::{self, MapData, Scenario};
use sim_engine::sim::terrain::HEIGHT_FRAC_BITS;
use std::io::BufWriter;

/// Pixels a side: the map a player picks shows large.
const SIDE: usize = 512;
/// How many times larger each picture is drawn, then averaged down.
const FINER: usize = 2;
/// The seed the game starts a skirmish with, which makes its map.
const SKIRMISH_SEED: u64 = 0x5EED_2026;
/// How high the camera stands, as a share of the map's side: where its 45 degrees just take in the
/// whole map, so that a place on the map is at the same place in the picture. Shared replays' plans
/// are drawn over these pictures and count on it.
const HEIGHT: f64 = 1.207_106_8;

const DEPOSIT: [u8; 3] = [90, 235, 215];
const VENT: [u8; 3] = [255, 160, 50];
const BLUE_START: [u8; 3] = [70, 130, 255];
const RED_START: [u8; 3] = [245, 75, 65];
const TEAM_START: [u8; 3] = [250, 220, 50];

type Picture = Vec<[u8; 3]>;

fn main() {
    let mut args = std::env::args().skip(1);
    let out = std::path::PathBuf::from(args.next().expect("the folder to write to"));
    let mut names: Vec<String> = args.collect();
    if names.is_empty() {
        names = ["skirmish", "highland", "twin_passes", "saddleback", "stillwater", "scattered_isles", "caldera", "sunken_road", "lantern_atoll", "whetstone", "dovetail", "hoarfrost_sound", "saltreach", "generate"].map(String::from).to_vec();
    }
    for name in names {
        let picture = match name.as_str() {
            "skirmish" => {
                let scenario = scenario::skirmish(SKIRMISH_SEED);
                let starts = scenario.world.starts.iter().map(|at| [at.x.to_num(), at.y.to_num()]).collect::<Vec<_>>();
                draw(&scenario, Climate::default(), Flora::default(), &starts, &[])
            }
            "generate" => side_by_side(&MapSettings::KINDS.map(|kind| {
                let choices = Choices { kind: kind.into(), ..Choices::default() };
                bundled(&maps::generate(&MapSettings::chosen(&choices).expect("settings the generator makes")))
            })),
            name => bundled(&maps::bundled(name).unwrap_or_else(|| panic!("no map {name}"))),
        };
        let path = out.join(format!("{name}.png"));
        let file = std::fs::File::create(&path).expect("the picture's file");
        let mut encoder = png::Encoder::new(BufWriter::new(file), SIDE as u32, SIDE as u32);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.write_header().expect("a PNG header").write_image_data(&picture.concat()).expect("the picture");
        println!("{}", path.display());
    }
}

fn bundled(map: &MapData) -> Picture {
    let places = |points: &[Vec2Fp]| points.iter().map(|at| [at.x.to_num(), at.y.to_num()]).collect::<Vec<_>>();
    let teams: Vec<_> = map.layouts.iter().flat_map(|layout| places(layout)).collect();
    draw(&scenario::from_map(map, 1), Climate::for_map(&map.name), Flora::for_map(&map.name), &places(&map.starts), &teams)
}

/// A match's map from straight above, before anyone has built, with its starts marked.
fn draw(scenario: &Scenario, climate: Climate, flora: Flora, starts: &[[f64; 2]], team_starts: &[[f64; 2]]) -> Picture {
    let world = &scenario.world;
    let cell = f64::from(TERRAIN_CELL_UNITS);
    let heights = HeightField::new(world.terrain.samples_per_side(), world.terrain.heights().to_vec(), cell, 1.0 / f64::from(1 << HEIGHT_FRAC_BITS));
    // Walls, one terrain cell at a time.
    let mut wall_cells = Vec::new();
    for wall in &world.obstacles {
        let cells = |least: f64, most: f64| (least / cell).floor() as i32..(most / cell).ceil() as i32;
        for y in cells(wall.min.y.to_num(), wall.max.y.to_num()) {
            for x in cells(wall.min.x.to_num(), wall.max.x.to_num()) {
                let corner = [f64::from(x) * cell, f64::from(y) * cell];
                wall_cells.push((corner, heights.height_at(corner[0] + 0.5 * cell, corner[1] + 0.5 * cell) + 1.0));
            }
        }
    }
    let water_level = world.terrain.water_level().to_num::<f32>();
    let features = MapFeatures {
        flora,
        wall_cells,
        deposits: world.deposits.clone(),
        vents: world.vents.clone(),
        water: world.terrain.has_water().then_some(f64::from(water_level)),
        water_level: f64::from(water_level),
        cell,
    };

    let side = (SIDE * FINER) as u32;
    let mut renderer = Renderer::offscreen([side, side], &heights, None);
    renderer.set_water_level(water_level);
    renderer.set_climate(&climate);
    let map_units = f64::from(world.terrain.map_units());
    let mut camera = Camera::new(map_units, [f64::from(side), f64::from(side)]);
    // The camera eases onto the ground's height under it, which may be a hill's top, while the map is
    // measured across the plain that armies start on.
    let middle = map_units * 0.5;
    let hill = heights.height_at(middle, middle) - starts.first().map_or(0.0, |[x, y]| heights.height_at(*x, *y));
    camera.look_at(middle, middle, map_units * HEIGHT - hill);
    for _ in 0..100 {
        camera.update(0.1, &heights);
    }

    let mut snapshot = world.snapshot();
    snapshot.units.clear();
    let mut scene = WorldScene::new(unit_looks(&world.blueprints), &heights);
    let mut instances = InstanceBatches::default();
    let frame = FrameInputs {
        skipped: &[],
        previous: &snapshot,
        current: &snapshot,
        alpha: 1.0,
        eye: camera.eye(),
        selected: &[],
        palette: &PlayerColors::assign(&world.players).shown(AllyColors::default()),
        shown: &snapshot,
        beams: None,
        beam_time: 0.0,
        wave_time: 0.0,
        ground_cover: false,
    };
    scene.build(&frame, &features, &mut instances);
    let (_, _, pixels) = renderer.capture_rgba(&FrameScene { camera: &camera, instances: &instances, selection_box: None, time: 0.0 }, None);
    let mut picture = smaller(&pixels);

    let at = |[x, y]: [f64; 2]| camera.world_to_screen([x, y, heights.height_at(x, y)]).map(|screen| screen.map(|across| across / FINER as f64));
    let middle = |&(x, y): &(u32, u32)| [(f64::from(x) + 0.5) * cell, (f64::from(y) + 0.5) * cell];
    let marks = world.deposits.iter().map(|place| (middle(place), DEPOSIT, 1.5)).chain(world.vents.iter().map(|place| (middle(place), VENT, 2.0)));
    let marks = marks.chain(team_starts.iter().map(|place| (*place, TEAM_START, 5.0)));
    let sides = starts.iter().zip([BLUE_START, RED_START]).map(|(place, color)| (*place, color, 6.0));
    for (place, color, radius) in marks.chain(sides) {
        if let Some(center) = at(place) {
            dot(&mut picture, center, radius, color);
        }
    }
    picture
}

/// Averages the picture drawn down to `SIDE`.
fn smaller(pixels: &[u8]) -> Picture {
    let average = |x: usize, y: usize, channel: usize| {
        let total: usize = (0..FINER * FINER).map(|index| usize::from(pixels[((y * FINER + index / FINER) * SIDE * FINER + x * FINER + index % FINER) * 4 + channel])).sum();
        (total / (FINER * FINER)) as u8
    };
    (0..SIDE * SIDE).map(|index| std::array::from_fn(|channel| average(index % SIDE, index / SIDE, channel))).collect()
}

/// A round mark with a dark edge, so that it shows on any ground.
fn dot(picture: &mut Picture, [x, y]: [f64; 2], radius: f64, color: [u8; 3]) {
    let edge = radius + if radius > 3.0 { 1.8 } else { 0.8 };
    let span = |center: f64| (center - edge - 1.0).max(0.0) as usize..((center + edge + 2.0).max(0.0) as usize).min(SIDE);
    for py in span(y) {
        for px in span(x) {
            let away = (px as f64 + 0.5 - x).hypot(py as f64 + 0.5 - y);
            let mut paint = |color: [u8; 3], cover: f64| {
                let pixel = &mut picture[py * SIDE + px];
                *pixel = std::array::from_fn(|channel| (f64::from(pixel[channel]) + (f64::from(color[channel]) - f64::from(pixel[channel])) * cover) as u8);
            };
            paint([16, 18, 16], (edge + 0.5 - away).clamp(0.0, 1.0) * 0.8);
            paint(color, (radius + 0.5 - away).clamp(0.0, 1.0));
        }
    }
}

/// Three pictures in slanting strips, a dark line between them.
fn side_by_side(pictures: &[Picture; 3]) -> Picture {
    let side = SIDE as f64;
    (0..SIDE * SIDE)
        .map(|index| {
            let (x, y) = ((index % SIDE) as f64, (index / SIDE) as f64);
            let across = x / side + (0.5 - y / side) * 0.3;
            if [1.0 / 3.0, 2.0 / 3.0].iter().any(|line| (across - line).abs() * side < 2.5) {
                return [16, 18, 16];
            }
            pictures[((across * 3.0).floor().clamp(0.0, 2.0)) as usize][index]
        })
        .collect()
}
