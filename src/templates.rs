//! Build templates: a group of structures, kept as their kinds and where each stands beside the
//! others, to order again anywhere with one click. Kept with the player's settings, and turned
//! into plain build orders before they reach the simulation.

use serde::{Deserialize, Serialize};

use crate::input::orders::{PendingBuild, PlacementMap, RAW_TO_WORLD, placement_cell, placement_is_valid};
use crate::sim::blueprints::{Blueprint, BlueprintDb, BlueprintId};
use crate::sim::components::SimId;
use crate::sim::config::TERRAIN_CELL_UNITS;
use crate::sim::world::UnitView;

/// The most templates kept, and the most structures in one.
pub const MAX_TEMPLATES: usize = 24;
pub const MAX_PARTS: usize = 64;
/// The widest a template is, in cells.
const MAX_SIDE: u32 = 128;
/// A template with an extractor or a geothermal plant in it moves up to this many cells to put
/// it on a deposit or a vent.
const SNAP_CELLS: i64 = 4;

/// One structure of a template: the cell of its low corner, from the template's own.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Part {
    pub unit: String,
    pub x: u32,
    pub y: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Template {
    /// In the order they are built.
    pub parts: Vec<Part>,
}

/// What a player starts with: storage on all four sides of an extractor, which raises its income.
pub fn starters() -> Vec<Template> {
    let part = |unit: &str, x, y| Part { unit: unit.to_string(), x, y };
    vec![Template { parts: vec![part("mass_extractor", 1, 1), part("mass_storage", 1, 0), part("mass_storage", 2, 1), part("mass_storage", 1, 2), part("mass_storage", 0, 1)] }]
}

/// Whether a part of a template can go where it falls.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Fit {
    Open,
    Blocked,
    /// It is there already, or ordered there.
    Standing,
    /// Nothing selected can build it.
    Beyond,
}

/// Where a part of a template falls on the map.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Spot {
    pub blueprint: BlueprintId,
    pub cell: (u32, u32),
    pub fit: Fit,
}

/// A template taken up to place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Held {
    pub index: usize,
    /// As it lies now, turned as the player turned it.
    pub template: Template,
}

/// What a structure is built as: itself, or, for a level only reached by upgrading, the one below
/// that a builder can start.
fn built_as(db: &BlueprintDb, id: BlueprintId) -> Option<BlueprintId> {
    let mut id = id;
    for _ in 0..4 {
        if db.iter().any(|unit| !unit.is_factory() && unit.builds.contains(&id)) {
            return Some(id);
        }
        id = db.iter().position(|unit| unit.upgrades_to == Some(id)).map(|index| BlueprintId(index as u16))?;
    }
    None
}

/// Whether `standing` is `wanted`, or what it upgrades to.
fn is_or_became(db: &BlueprintDb, wanted: BlueprintId, standing: BlueprintId) -> bool {
    let mut level = Some(wanted);
    for _ in 0..4 {
        match level {
            Some(id) if id == standing => return true,
            Some(id) => level = db.get(id).upgrades_to,
            None => return false,
        }
    }
    false
}

fn center(unit: &UnitView) -> [f64; 2] {
    [f64::from(unit.x) * RAW_TO_WORLD, f64::from(unit.y) * RAW_TO_WORLD]
}

fn needs_a_site(unit: &Blueprint) -> bool {
    unit.requires_deposit || unit.requires_vent
}

impl Template {
    /// The selected structures as a template, oldest first. Says why if they make none.
    pub fn of(selected: &[SimId], units: &[UnitView], db: &BlueprintDb) -> Result<Self, &'static str> {
        let mut parts = Vec::new();
        for id in selected {
            let Some(unit) = units.binary_search_by_key(id, |unit| unit.id).ok().map(|index| &units[index]).filter(|unit| unit.is_structure && !unit.ally && unit.blueprint != u16::MAX) else {
                continue;
            };
            let Some(built) = built_as(db, BlueprintId(unit.blueprint)) else {
                continue;
            };
            let (x, y) = placement_cell(center(unit), db.get(BlueprintId(unit.blueprint)).footprint);
            parts.push(Part { unit: db.get(built).key.clone(), x, y });
        }
        if parts.len() < 2 {
            return Err("Select two or more buildings to save as a template");
        }
        if parts.len() > MAX_PARTS {
            return Err("Too many buildings for one template: 64 at most");
        }
        let (left, top) = (parts.iter().map(|part| part.x).min().unwrap_or(0), parts.iter().map(|part| part.y).min().unwrap_or(0));
        for part in &mut parts {
            part.x -= left;
            part.y -= top;
        }
        let template = Self { parts };
        let (width, height) = template.size(db);
        if width.max(height) > MAX_SIDE {
            return Err("Those buildings are too far apart for a template");
        }
        Ok(template)
    }

    /// Its parts of a kind this version of the game has, with their footprints.
    fn known<'a>(&'a self, db: &'a BlueprintDb) -> impl Iterator<Item = (BlueprintId, &'a Part, u32)> + 'a {
        self.parts.iter().filter_map(|part| {
            let id = db.find(&part.unit).filter(|id| db.get(*id).is_structure())?;
            Some((id, part, u32::from(db.get(id).footprint)))
        })
    }

    /// How many cells wide and tall it is.
    pub fn size(&self, db: &BlueprintDb) -> (u32, u32) {
        self.known(db).fold((0, 0), |(width, height), (_, part, size)| (width.max(part.x.saturating_add(size)), height.max(part.y.saturating_add(size))))
    }

    /// Its structures, each with its low corner and width in cells, to draw a plan of it.
    pub fn plan(&self, db: &BlueprintDb) -> Vec<(BlueprintId, (u32, u32), u32)> {
        self.known(db).map(|(id, part, size)| (id, (part.x, part.y), size)).collect()
    }

    /// How many of each kind it has, in the order they are built.
    pub fn summary(&self, db: &BlueprintDb) -> String {
        let mut kinds: Vec<(BlueprintId, u32)> = Vec::new();
        for (id, _, _) in self.known(db) {
            match kinds.iter_mut().find(|(kind, _)| *kind == id) {
                Some((_, count)) => *count += 1,
                None => kinds.push((id, 1)),
            }
        }
        kinds.iter().map(|&(id, count)| if count == 1 { db.get(id).name.clone() } else { format!("{} x{count}", db.get(id).name) }).collect::<Vec<_>>().join(", ")
    }

    /// Turned a quarter of the way round.
    pub fn turned(&self, db: &BlueprintDb) -> Self {
        let (_, height) = self.size(db);
        Self { parts: self.known(db).map(|(_, part, size)| Part { unit: part.unit.clone(), x: height - part.y - size, y: part.x }).collect() }
    }

    /// Where its parts fall with its middle on `ground`, or moved a little to put an extractor on
    /// a deposit. `buildable` is what the selection can build.
    pub fn spots(&self, map: &PlacementMap<'_>, ground: [f64; 2], units: &[UnitView], pending: &[PendingBuild], buildable: &[BlueprintId]) -> Vec<Spot> {
        let db = map.blueprints;
        let cell = f64::from(TERRAIN_CELL_UNITS);
        let (width, height) = self.size(db);
        let corner = |value: f64, side: u32| (value / cell - f64::from(side) * 0.5 + 0.5).floor() as i64;
        let mut origin = (corner(ground[0], width), corner(ground[1], height));
        let mut nearest: Option<(i64, (i64, i64))> = None;
        for (id, part, size) in self.known(db).filter(|(id, _, _)| needs_a_site(db.get(*id))) {
            // A vent is under the middle of its plant.
            let (sites, half) = if db.get(id).requires_vent { (map.vents, i64::from(size / 2)) } else { (map.deposits, 0) };
            for site in sites {
                let shift = (i64::from(site.0) - half - origin.0 - i64::from(part.x), i64::from(site.1) - half - origin.1 - i64::from(part.y));
                let far = shift.0.abs().max(shift.1.abs());
                let away = shift.0 * shift.0 + shift.1 * shift.1;
                if far <= SNAP_CELLS && nearest.is_none_or(|(closest, _)| away < closest) {
                    nearest = Some((away, shift));
                }
            }
        }
        if let Some((_, shift)) = nearest {
            origin = (origin.0 + shift.0, origin.1 + shift.1);
        }
        self.known(db)
            .filter_map(|(blueprint, part, size)| {
                let at = (origin.0 + i64::from(part.x), origin.1 + i64::from(part.y));
                let at = (u32::try_from(at.0).ok()?, u32::try_from(at.1).ok()?);
                let middle = [(f64::from(at.0) + f64::from(size) * 0.5) * cell, (f64::from(at.1) + f64::from(size) * 0.5) * cell];
                let here = |other: [f64; 2]| (other[0] - middle[0]).abs() < cell * 0.25 && (other[1] - middle[1]).abs() < cell * 0.25;
                let standing = units.iter().any(|unit| unit.is_structure && unit.blueprint != u16::MAX && here(center(unit)) && is_or_became(db, blueprint, BlueprintId(unit.blueprint)))
                    || pending.iter().any(|build| here([build.center[0], build.center[1]]) && (build.width - f64::from(size) * cell).abs() < cell * 0.25);
                let fit = if standing {
                    Fit::Standing
                } else if !buildable.contains(&blueprint) {
                    Fit::Beyond
                } else if placement_is_valid(map, blueprint, at, units, pending) {
                    Fit::Open
                } else {
                    Fit::Blocked
                };
                Some(Spot { blueprint, cell: at, fit })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(unit: &str, x: u32, y: u32) -> Part {
        Part { unit: unit.to_string(), x, y }
    }

    fn at(template: &Template) -> Vec<(u32, u32)> {
        template.parts.iter().map(|part| (part.x, part.y)).collect()
    }

    fn plain_unit(id: u32) -> UnitView {
        UnitView { id: SimId(id), team: crate::sim::components::Team::Blue, x: 0, y: 0, z: 0, radius: 4096, room: 4096, blueprint: u16::MAX, faction: Default::default(), health_permille: 1000, built_permille: 1000, is_structure: false, facing: [0, 0], aim: [0, 0], extra_aims: [[0; 2]; 3], pitches: [0; 4], working: false, assembling: None, upgrade: None, remembered: false, ally: false, owner: None }
    }

    struct Ground {
        db: BlueprintDb,
        deposits: Vec<(u32, u32)>,
    }

    impl Ground {
        fn map(&self) -> PlacementMap<'_> {
            PlacementMap { cells_per_side: 200, blocked_cells: &[], deposits: &self.deposits, vents: &[], water_cells: &[], terrain: None, blueprints: &self.db }
        }

        fn everything(&self) -> Vec<BlueprintId> {
            (0..self.db.iter().count()).map(|index| BlueprintId(index as u16)).collect()
        }

        fn structure(&self, id: u32, key: &str, cell: (u32, u32)) -> UnitView {
            let blueprint = self.db.id(key);
            let raw = |cell: u32| ((f64::from(cell) + f64::from(self.db.get(blueprint).footprint) * 0.5) * f64::from(TERRAIN_CELL_UNITS) / RAW_TO_WORLD) as i32;
            UnitView { id: SimId(id), blueprint: blueprint.0, is_structure: true, x: raw(cell.0), y: raw(cell.1), radius: 10 * 4096, room: 10 * 4096, ..plain_unit(id) }
        }
    }

    fn ground() -> Ground {
        Ground { db: BlueprintDb::standard(), deposits: vec![(50, 50)] }
    }

    #[test]
    fn a_template_is_where_the_buildings_stand_beside_each_other() {
        let ground = ground();
        // A T2 factory is only ever upgraded to, so the template starts it as the T1.
        let units = [ground.structure(1, "power_generator", (40, 30)), ground.structure(2, "land_factory_t2", (42, 33)), ground.structure(3, "wall", (39, 36))];
        let ids: Vec<SimId> = units.iter().map(|unit| unit.id).collect();
        let template = Template::of(&ids, &units, &ground.db).unwrap();
        assert_eq!(template.parts, [part("power_generator", 1, 0), part("land_factory_t1", 3, 3), part("wall", 0, 6)]);
        assert!(Template::of(&ids[..1], &units, &ground.db).is_err(), "one building is no template");
    }

    #[test]
    fn four_turns_bring_a_template_back() {
        let db = BlueprintDb::standard();
        let factory = u32::from(db.get(db.id("land_factory_t1")).footprint);
        let template = Template { parts: vec![part("land_factory_t1", 0, 0), part("wall", factory + 1, 0)] };
        let turned = template.turned(&db);
        assert_eq!(turned.size(&db), (factory, factory + 2));
        assert_eq!(at(&turned), [(0, 0), (factory - 1, factory + 1)]);
        assert_eq!(turned.turned(&db).turned(&db).turned(&db), template);
    }

    #[test]
    fn an_extractor_in_a_template_goes_on_the_deposit_near_the_pointer() {
        let ground = ground();
        let starter = &starters()[0];
        let cell = f64::from(TERRAIN_CELL_UNITS);
        let spots = |at: [f64; 2], units: &[UnitView], buildable: &[BlueprintId]| starter.spots(&ground.map(), [at[0] * cell, at[1] * cell], units, &[], buildable);
        let all = ground.everything();
        let near = spots([52.5, 48.5], &[], &all);
        assert_eq!(near[0].cell, (50, 50));
        assert!(near.iter().all(|spot| spot.fit == Fit::Open), "{near:?}");
        let far = spots([70.5, 48.5], &[], &all);
        assert_eq!((far[0].cell, far[0].fit), ((70, 48), Fit::Blocked), "no deposit for it there");
        assert!(far[1..].iter().all(|spot| spot.fit == Fit::Open));
        // Round an extractor already there, even one upgraded since, only the storage is left.
        let round = spots([50.5, 50.5], &[ground.structure(1, "mass_extractor_t2", (50, 50))], &all);
        assert_eq!(round.iter().map(|spot| spot.fit).collect::<Vec<_>>(), [Fit::Standing, Fit::Open, Fit::Open, Fit::Open, Fit::Open]);
        let beyond = spots([50.5, 50.5], &[], &[ground.db.id("mass_extractor")]);
        assert_eq!(beyond[1].fit, Fit::Beyond);
    }

    #[test]
    fn a_template_naming_what_the_game_no_longer_has_leaves_it_out() {
        let ground = ground();
        let template = Template { parts: vec![part("gone", 9, 9), part("wall", 0, 0)] };
        assert_eq!(template.size(&ground.db), (1, 1));
        assert_eq!(template.spots(&ground.map(), [500.0, 500.0], &[], &[], &ground.everything()).len(), 1);
        assert_eq!(template.turned(&ground.db).parts, [part("wall", 0, 0)]);
    }
}
