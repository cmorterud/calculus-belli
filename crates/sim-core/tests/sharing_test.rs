//! Sharing with allies (GAME_SPECIFICATION.md §16): what a player has stored, and units and
//! structures, given to a player of their own team.

use sim_core::invariants::Invariants;
use sim_core::math::fp::{fp_int, Vec2Fp};
use sim_core::sim::blueprints::Res;
use sim_core::sim::commands::{PlayerCommand, SimCommand};
use sim_core::sim::components::{Factory, MissileQueue, Order, OrderKind, PlayerId, SimId, Team, Upgrading, UnitStats};
use sim_core::sim::config::{SimConfig, TerrainStyle};
use sim_core::sim::world::SimWorld;

const ME: PlayerId = PlayerId(0);
const ALLY: PlayerId = PlayerId(1);
const ENEMY: PlayerId = PlayerId(2);

fn point(x: i32, y: i32) -> Vec2Fp {
    Vec2Fp::new(fp_int(x), fp_int(y))
}

/// A 2v2 on open ground, each player with a commander far from the others and a store half full.
fn two_on_two() -> (SimWorld, [SimId; 4]) {
    let config = SimConfig { map_units: 10_240, terrain: TerrainStyle::Flat, fog_of_war: false, ..SimConfig::default() };
    let mut world = SimWorld::new(config, 1);
    world.set_players(&[Team::Blue, Team::Blue, Team::Red, Team::Red]);
    let rig = world.blueprints.id("command_rig");
    let at = [point(1_500, 1_500), point(8_700, 1_500), point(1_500, 8_700), point(8_700, 8_700)];
    let commanders = [0, 1, 2, 3].map(|player| world.spawn_mobile_for(rig, PlayerId(player), at[player as usize]));
    for economy in &mut world.economies {
        (economy.base_mass_capacity, economy.base_energy_capacity) = (Res::from_num(1_000), Res::from_num(4_000));
    }
    world.start_economy(1_000, 4_000);
    for economy in &mut world.economies {
        (economy.mass, economy.energy) = (Res::from_num(500), Res::from_num(2_000));
    }
    (world, commanders)
}

fn owner(world: &SimWorld, id: SimId) -> PlayerId {
    world.ecs.get::<&UnitStats>(world.unit_entity(id).unwrap()).unwrap().owner
}

/// What each player has stored, as (materiel, energy).
fn stores(world: &SimWorld) -> Vec<(Res, Res)> {
    world.economies.iter().map(|economy| (economy.mass, economy.energy)).collect()
}

/// Plays a tick with these commands and one without them, and gives how much more each player has
/// stored for them: income and upkeep are the same in both.
fn moved(world: &SimWorld, commands: &[SimCommand]) -> Vec<(i64, i64)> {
    let (mut with, mut without) = (world.clone(), world.clone());
    with.advance_tick(commands);
    without.advance_tick(&[]);
    stores(&with).into_iter().zip(stores(&without)).map(|(a, b)| ((a.0 - b.0).to_num(), (a.1 - b.1).to_num())).collect()
}

#[test]
fn resources_go_from_one_store_to_the_other_and_none_are_lost() {
    let (world, _) = two_on_two();
    let send = |mass, energy| SimCommand::SendResources { from: ME, to: ALLY, mass, energy };
    assert_eq!(moved(&world, &[send(200, 700)]), [(-200, -700), (200, 700), (0, 0), (0, 0)]);
    assert_eq!(moved(&world, &[send(u32::MAX, 0)]), [(-500, 0), (500, 0), (0, 0), (0, 0)], "no more than there is");
    // Room for 100 more materiel only: the rest stays with whoever sent it.
    let mut full = world.clone();
    full.economies[1].mass = full.economies[1].mass_capacity - Res::from_num(100);
    let mut after = full.clone();
    after.advance_tick(&[send(400, 0)]);
    let mut quiet = full.clone();
    quiet.advance_tick(&[]);
    assert_eq!((quiet.economies[0].mass - after.economies[0].mass).to_num::<i64>(), 100);
    let gift = after.snapshot_for_player(ALLY).gifts[0];
    assert_eq!((gift.from, gift.to, gift.mass, gift.energy, gift.units, gift.tick), (ME, ALLY, 100, 0, 0, after.current_tick));
}

#[test]
fn nothing_goes_to_an_enemy_to_nobody_or_to_a_player_who_is_out() {
    let (mut world, commanders) = two_on_two();
    let tank = world.spawn_mobile_for(world.blueprints.id("t1_medium_tank"), ME, point(3_000, 3_000));
    let give = |to| [SimCommand::SendResources { from: ME, to, mass: 100, energy: 100 }, SimCommand::GiveUnits { units: vec![tank], to }];
    for to in [ME, ENEMY, PlayerId(9), PlayerId(255)] {
        assert_eq!(moved(&world, &give(to)), [(0, 0); 4], "{to:?}");
        world.advance_tick(&give(to));
        assert_eq!(owner(&world, tank), ME, "{to:?}");
    }
    world.advance_tick(&[SimCommand::SendResources { from: PlayerId(77), to: ME, mass: 100, energy: 100 }]);
    world.advance_tick(&[SimCommand::SelfDestruct { units: vec![commanders[1]] }]);
    for _ in 0..80 {
        world.advance_tick(&[]);
    }
    assert!(world.eliminated[1]);
    assert_eq!(moved(&world, &give(ALLY)), [(0, 0); 4]);
    world.advance_tick(&give(ALLY));
    assert_eq!(owner(&world, tank), ME, "a player who is out gets nothing");
    assert!(world.snapshot().gifts.is_empty());
}

/// Online, every machine cuts each command to its sender's own (`SimWorld::owned_by`): nobody
/// empties an ally's store, or gives away an ally's units.
#[test]
fn online_a_player_gives_only_their_own() {
    let (mut world, _) = two_on_two();
    let kind = world.blueprints.id("t1_medium_tank");
    let (mine, theirs) = (world.spawn_mobile_for(kind, ME, point(3_000, 3_000)), world.spawn_mobile_for(kind, ALLY, point(3_200, 3_000)));
    let steal = SimCommand::SendResources { from: ALLY, to: ME, mass: 100, energy: 100 };
    assert_eq!(world.owned_by(ME, &steal), None);
    assert_eq!(world.owned_by(ALLY, &steal), Some(steal.clone()));
    let give = SimCommand::GiveUnits { units: vec![mine, theirs], to: ALLY };
    assert_eq!(world.owned_by(ME, &give), Some(SimCommand::GiveUnits { units: vec![mine], to: ALLY }));
    let take = SimCommand::GiveUnits { units: vec![theirs], to: ME };
    assert!(world.owned_commands(&[PlayerCommand { player: ME, command: take }]).is_empty());
}

#[test]
fn a_unit_given_away_is_the_allys_with_its_damage_and_no_orders() {
    let (mut world, commanders) = two_on_two();
    let kind = world.blueprints.id("t1_medium_tank");
    let tank = world.spawn_mobile_for(kind, ME, point(3_000, 3_000));
    world.advance_tick(&[SimCommand::Move { units: vec![tank], goal: point(5_000, 3_000) }, SimCommand::QueueMove { units: vec![tank], goal: point(5_000, 5_000), attack: false }]);
    world.strike(tank, fp_int(20));
    world.advance_tick(&[]);
    let health = world.unit_health(tank);
    let before = world.compute_checksum();
    let mut invariants = Invariants::default();
    invariants.check(&world);
    let mut same = world.clone();
    same.advance_tick(&[]);
    world.advance_tick(&[SimCommand::GiveUnits { units: vec![tank, commanders[0]], to: ALLY }]);
    assert_ne!(world.compute_checksum(), same.compute_checksum());
    assert_ne!(world.compute_checksum(), before);
    assert_eq!(owner(&world, tank), ALLY);
    assert_eq!(owner(&world, commanders[0]), ME, "a commander is never given");
    assert_eq!(world.unit_health(tank), health);
    assert_eq!(world.unit_order(tank).map(|order: Order| order.kind), Some(OrderKind::Idle));
    assert_eq!(invariants.check(&world), 0);
    // Each sees whose it is now, and is told.
    let (mine, theirs) = (world.snapshot_for_player(ME), world.snapshot_for_player(ALLY));
    let ally = |snapshot: &sim_core::sim::world::SimSnapshot| snapshot.units.iter().find(|unit| unit.id == tank).unwrap().ally;
    assert!(ally(&mine) && !ally(&theirs));
    assert_eq!((mine.gifts.len(), mine.gifts[0].units), (1, 1));
    assert!(world.snapshot_for_player(ENEMY).gifts.is_empty(), "an enemy is not told");
    // It outlives whoever gave it.
    world.advance_tick(&[SimCommand::SelfDestruct { units: vec![commanders[0]] }]);
    for _ in 0..80 {
        world.advance_tick(&[]);
    }
    assert!(world.eliminated[0] && world.unit_position(tank).is_some());
    assert!(world.snapshot_for_player(ALLY).gifts.is_empty(), "old news goes");
}

#[test]
fn a_structure_goes_on_with_its_work_at_its_new_owners_cost() {
    let (mut world, _) = two_on_two();
    let db = std::sync::Arc::clone(&world.blueprints);
    let factory = world.spawn_finished_structure_for(db.id("land_factory_t1"), ME, 100, 100).unwrap();
    let radar = world.spawn_finished_structure_for(db.id("radar"), ME, 120, 100).unwrap();
    let generator = world.spawn_finished_structure_for(db.id("power_generator"), ME, 140, 100).unwrap();
    let silo = world.spawn_finished_structure_for(db.id("tactical_missile_launcher"), ME, 130, 100).unwrap();
    let tank = db.id("t1_medium_tank");
    world.advance_tick(&[
        SimCommand::QueueUnit { factory, blueprint: tank, count: 2 },
        SimCommand::SetRepeat { factory, repeat: true },
        SimCommand::SetRally { factory, point: point(4_000, 4_000) },
        SimCommand::Upgrade { units: vec![radar] },
        SimCommand::BuildMissiles { silos: vec![silo], count: 1 },
    ]);
    for _ in 0..20 {
        world.advance_tick(&[]);
    }
    let progress = |world: &SimWorld| {
        let entity = |id| world.unit_entity(id).unwrap();
        (
            world.ecs.get::<&Factory>(entity(factory)).unwrap().progress,
            world.ecs.get::<&Upgrading>(entity(radar)).map(|upgrading| upgrading.progress).unwrap_or_default(),
            world.ecs.get::<&MissileQueue>(entity(silo)).unwrap().progress,
        )
    };
    let before = progress(&world);
    assert!(before.0 > Res::ZERO && before.1 > Res::ZERO && before.2 > Res::ZERO, "{before:?}");
    world.advance_tick(&[SimCommand::GiveUnits { units: vec![factory, radar, silo, generator], to: ALLY }]);
    let after = progress(&world);
    assert!(after.0 > before.0 && after.1 > before.1 && after.2 > before.2, "{before:?} then {after:?}");
    {
        let given = world.ecs.get::<&Factory>(world.unit_entity(factory).unwrap()).unwrap();
        assert_eq!((given.queue.len(), given.repeat, given.rally), (2, false, None));
    }
    assert!(world.economies[1].mass_demand > Res::ZERO, "the ally pays for it now");
    assert_eq!(world.economies[0].mass_demand, Res::ZERO);
    world.advance_tick(&[]);
    assert!(world.economies[1].energy_income > world.economies[0].energy_income, "and has what it makes");
}

/// An ally of another faction makes what their own faction fields with it, and what it does not
/// field leaves the queue rather than blocking it.
#[test]
fn a_factory_given_to_another_faction_drops_what_that_faction_does_without() {
    let config = SimConfig { map_units: 10_240, terrain: TerrainStyle::Flat, fog_of_war: false, ..SimConfig::default() };
    let mut world = SimWorld::new(config, 1);
    world.set_players(&[Team::Blue, Team::Blue, Team::Red]);
    let db = std::sync::Arc::clone(&world.blueprints);
    let mine = world.faction_of(ME);
    let factory = db.id("land_factory_t2");
    let (theirs, unshared) = db
        .factions()
        .iter()
        .filter(|faction| faction.id != mine)
        .find_map(|faction| Some((faction.id, db.builds_for(factory, mine).find(|&made| !db.get(made).fielded_by(faction.id))?)))
        .expect("a T2 land unit another faction goes without");
    world.set_faction(ALLY, theirs);
    let shared = db.id("t1_medium_tank");
    let factory = world.spawn_finished_structure_for(factory, ME, 100, 100).unwrap();
    world.start_economy(1_000, 4_000);
    world.advance_tick(&[SimCommand::QueueUnit { factory, blueprint: unshared, count: 1 }, SimCommand::QueueUnit { factory, blueprint: shared, count: 1 }]);
    world.advance_tick(&[SimCommand::GiveUnits { units: vec![factory], to: ALLY }]);
    assert_eq!(world.ecs.get::<&Factory>(world.unit_entity(factory).unwrap()).unwrap().queue, [shared]);
}

#[test]
fn a_transport_takes_its_own_cargo_with_it_and_leaves_an_allys_theirs() {
    let (mut world, _) = two_on_two();
    let transport = world.spawn_mobile_for(world.blueprints.id("t2_transport"), ME, point(3_000, 3_000));
    let tank = world.blueprints.id("t1_medium_tank");
    let (mine, theirs) = (world.spawn_mobile_for(tank, ME, point(3_040, 3_000)), world.spawn_mobile_for(tank, ALLY, point(3_000, 3_040)));
    world.advance_tick(&[SimCommand::Load { units: vec![mine, theirs], transport }]);
    for _ in 0..300 {
        world.advance_tick(&[]);
    }
    assert_eq!(world.carried.len(), 2, "both are aboard");
    let aboard = |world: &SimWorld, id: SimId| {
        let entity = world.carried.iter().find(|unit| unit.0 == id).unwrap().1;
        world.ecs.get::<&UnitStats>(entity).unwrap().owner
    };
    world.advance_tick(&[SimCommand::GiveUnits { units: vec![transport], to: ALLY }]);
    assert_eq!((aboard(&world, mine), aboard(&world, theirs)), (ALLY, ALLY));
    world.advance_tick(&[SimCommand::GiveUnits { units: vec![transport], to: ME }]);
    assert_eq!((aboard(&world, mine), aboard(&world, theirs)), (ME, ME), "all of it was the ally's by then");
}

#[test]
fn an_unfinished_structure_is_not_given() {
    let (mut world, commanders) = two_on_two();
    world.ecs.get::<&mut sim_core::sim::components::Builder>(world.unit_entity(commanders[0]).unwrap()).unwrap().power = fp_int(1);
    let before = world.next_sim_id;
    world.advance_tick(&[SimCommand::Build { units: vec![commanders[0]], blueprint: world.blueprints.id("power_generator"), cell_x: 78, cell_y: 78, queued: false }]);
    let site = (0..200).find_map(|_| {
        world.advance_tick(&[]);
        world.units.iter().map(|unit| unit.0).find(|id| id.0 >= before && !world.can_be_given(*id))
    });
    let site = site.expect("it should start on the generator");
    world.advance_tick(&[SimCommand::GiveUnits { units: vec![site], to: ALLY }]);
    assert_eq!(owner(&world, site), ME);
}
