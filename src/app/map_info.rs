//! The parts of a match's map that never change, read once for drawing and placing.

use std::sync::Arc;

use sim_engine::input::orders::PlacementMap;
use sim_engine::math::fp::Fp;
use sim_engine::render::camera::HeightField;
use sim_engine::render::climate::Climate;
use sim_engine::render::flora::Flora;
use sim_engine::render::scene::MapFeatures;
use sim_engine::sim::blueprints::BlueprintDb;
use sim_engine::sim::config::TERRAIN_CELL_UNITS;
use sim_engine::sim::scenario::{MapSource, Scenario};
use sim_engine::sim::terrain::{Terrain, HEIGHT_FRAC_BITS};

/// A map's file name as players see it: `twin_passes` as Twin Passes.
pub fn display_name(name: &str) -> String {
    name.split('_')
        .map(|word| {
            let mut letters = word.chars();
            letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
        })
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn raw_to_world(raw: i32) -> f64 {
    f64::from(raw) / 4096.0
}

/// The parts of a scenario that never change, for drawing and placement previews.
pub struct MapInfo {
    pub heights: HeightField,
    pub map_units: f64,
    pub cells_per_side: u32,
    /// Terrain cells covered by walls: the lower corners for drawing, and sorted (y, x) for lookups.
    wall_cells: Vec<([f64; 2], f64)>,
    blocked_cells: Vec<(u32, u32)>,
    water_cells: Vec<(u32, u32)>,
    terrain: Terrain,
    pub deposits: Vec<(u32, u32)>,
    pub vents: Vec<(u32, u32)>,
    pub blueprints: Arc<BlueprintDb>,
    pub fog_side: Option<usize>,
    /// Below this height, ground is drawn as water.
    pub water_level: f32,
    /// Whether any of the map is under water, which changes how amphibians route (`formation::arrival_spots`).
    pub has_water: bool,
    /// Where each kind of mover can go, to refuse attacks it could never carry out.
    pub reach: sim_engine::input::reach::ReachMap,
    /// A hand-shaped map's named places, drawn over the ground from far out.
    pub landmarks: Vec<(String, [f64; 2])>,
}

/// The colors a map is drawn in (render/climate.rs), by its name.
pub fn climate_of(source: &MapSource) -> Climate {
    match source {
        MapSource::Map(map) | MapSource::Teams(map, _) | MapSource::Campaign(_, map) => Climate::for_map(&map.name),
        MapSource::Skirmish | MapSource::SkirmishSwapped | MapSource::Playtest | MapSource::Scenario(_) | MapSource::Lesson(_) => Climate::default(),
    }
}

/// What grows on a map, and what its rocks are like (render/flora.rs), by its name.
pub fn flora_of(source: &MapSource) -> Flora {
    match source {
        MapSource::Map(map) | MapSource::Teams(map, _) | MapSource::Campaign(_, map) => Flora::for_map(&map.name),
        MapSource::Skirmish | MapSource::SkirmishSwapped | MapSource::Playtest | MapSource::Scenario(_) | MapSource::Lesson(_) => Flora::default(),
    }
}

pub fn read_map(source: &MapSource, scenario: &Scenario) -> MapInfo {
    let world = &scenario.world;
    let cell = f64::from(TERRAIN_CELL_UNITS);
    let heights = HeightField::new(
        world.terrain.samples_per_side(),
        world.terrain.heights().to_vec(),
        cell,
        1.0 / f64::from(1 << HEIGHT_FRAC_BITS),
    );
    let mut wall_cells = Vec::new();
    let mut blocked_cells = Vec::new();
    // Walls are drawn one terrain cell at a time, so that they follow the hills.
    for rect in &world.obstacles {
        let raw = |value: Fp| raw_to_world(value.to_bits());
        let mut y = (raw(rect.min.y) / cell).floor();
        while y * cell < raw(rect.max.y) {
            let mut x = (raw(rect.min.x) / cell).floor();
            while x * cell < raw(rect.max.x) {
                let top = heights.height_at((x + 0.5) * cell, (y + 0.5) * cell) + 1.0;
                wall_cells.push(([x * cell, y * cell], top));
                blocked_cells.push((y as u32, x as u32));
                x += 1.0;
            }
            y += 1.0;
        }
    }
    // Ground too steep or too deep to build on, from maps that have it.
    let cells = world.terrain.cells_per_side() as u32;
    for y in 0..cells {
        for x in 0..cells {
            if !world.terrain.cell_is_open(x, y) {
                blocked_cells.push((y, x));
            }
        }
    }
    blocked_cells.sort_unstable();
    blocked_cells.dedup();
    let water_cells: Vec<(u32, u32)> = (0..cells).flat_map(|y| (0..cells).map(move |x| (y, x))).filter(|&(y, x)| world.terrain.cell_is_navigable(x, y)).collect();
    MapInfo {
        reach: sim_engine::input::reach::ReachMap::new(&world.terrain),
        water_level: world.terrain.water_level().to_num::<f32>(),
        has_water: world.terrain.has_water(),
        map_units: f64::from(world.terrain.map_units()),
        cells_per_side: world.terrain.cells_per_side() as u32,
        wall_cells,
        blocked_cells,
        water_cells,
        terrain: world.terrain.clone(),
        deposits: world.deposits.clone(),
        vents: world.vents.clone(),
        blueprints: Arc::clone(&world.blueprints),
        fog_side: world.config.fog_of_war.then(|| world.visibility.side()),
        heights,
        landmarks: landmarks_of(source),
    }
}

/// A map's named places, where it has any (a hand-shaped map's landmarks), in world units.
fn landmarks_of(source: &MapSource) -> Vec<(String, [f64; 2])> {
    match source {
        MapSource::Map(map) | MapSource::Teams(map, _) | MapSource::Campaign(_, map) => map.landmarks.iter().map(|(name, at)| (name.clone(), [at.x.to_num(), at.y.to_num()])).collect(),
        MapSource::Skirmish | MapSource::SkirmishSwapped | MapSource::Playtest | MapSource::Scenario(_) | MapSource::Lesson(_) => Vec::new(),
    }
}

impl MapInfo {
    /// What on the map the world scene draws every frame.
    pub fn features(&self, flora: Flora) -> MapFeatures {
        MapFeatures {
            flora,
            wall_cells: self.wall_cells.clone(),
            deposits: self.deposits.clone(),
            vents: self.vents.clone(),
            water: self.water(),
            water_level: f64::from(self.water_level),
            cell: f64::from(TERRAIN_CELL_UNITS),
        }
    }

    /// The water's height, if the map has any.
    pub fn water(&self) -> Option<f64> {
        (self.water_level > -1.0e5).then_some(f64::from(self.water_level))
    }

    pub fn placement_map(&self) -> PlacementMap<'_> {
        PlacementMap {
            cells_per_side: self.cells_per_side,
            blocked_cells: &self.blocked_cells,
            deposits: &self.deposits,
            vents: &self.vents,
            water_cells: &self.water_cells,
            terrain: Some(&self.terrain),
            blueprints: &self.blueprints,
        }
    }
}
