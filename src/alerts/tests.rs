use super::*;

fn db() -> BlueprintDb {
    BlueprintDb::standard()
}

fn unit(id: u32, team: Team, key: &str, db: &BlueprintDb, at: [f64; 2]) -> UnitView {
    let blueprint = db.id(key);
    let def = db.get(blueprint);
    UnitView {
        id: SimId(id),
        team,
        x: (at[0] * 4096.0) as i32,
        y: (at[1] * 4096.0) as i32,
        z: 0,
        radius: def.radius.to_bits(), room: def.radius.to_bits(),
        blueprint: blueprint.0,
        faction: Default::default(),
        health_permille: 1000,
        built_permille: 1000,
        is_structure: def.is_structure(),
        facing: [0, 0],
        aim: [0, 0],
        extra_aims: [[0; 2]; 3],
        pitches: [0; 4],
        working: false,
        assembling: None,
        upgrade: None,
        remembered: false,
        ally: false,
        owner: None,
    }
}

fn snapshot(tick: u32, units: &[UnitView]) -> SimSnapshot {
    let mut units = units.to_vec();
    units.sort_by_key(|unit| unit.id);
    SimSnapshot { tick, units, ..SimSnapshot::default() }
}

fn hurt(mut unit: UnitView, health: u16) -> UnitView {
    unit.health_permille = health;
    unit
}

/// A fight in one place is one alert and one chime, however long it lasts; a fight somewhere
/// else is a new alert, but the chime waits out its gap.
#[test]
fn a_long_fight_in_one_place_is_one_alert() {
    let db = db();
    let tank = unit(1, Team::Blue, "t1_medium_tank", &db, [1_000.0, 1_000.0]);
    let far = unit(2, Team::Blue, "t1_medium_tank", &db, [6_000.0, 6_000.0]);
    let mut alerts = Alerts::default();
    let mut health = 1000;
    let mut chimes = 0;
    let mut before = snapshot(1, &[tank, far]);
    for tick in 2..200 {
        health -= 4;
        let now = snapshot(tick, &[hurt(tank, health), far]);
        chimes += u32::from(alerts.observe(&before, &now, Team::Blue, &db, None));
        alerts.age(0.1);
        before = now;
    }
    assert_eq!(chimes, 1, "20 s of fighting in one place chimes once");
    assert_eq!(alerts.feed().iter().filter(|alert| alert.kind == AlertKind::UnitsAttacked).count(), 1);

    // Now the far tank is hit too: a second place is its own line, and chimes, the gap long past.
    let now = snapshot(300, &[hurt(tank, health), hurt(far, 900)]);
    assert!(alerts.observe(&before, &now, Team::Blue, &db, None), "a new place, long after the last chime");
    let lines: Vec<_> = alerts.feed().iter().filter(|alert| alert.kind == AlertKind::UnitsAttacked).collect();
    assert_eq!(lines.len(), 2, "a second place is its own line");
    // A structure hit a moment later is a line too, but the chime waits out its gap.
    let generator = unit(3, Team::Blue, "power_generator", &db, [3_000.0, 3_000.0]);
    let before = snapshot(301, &[hurt(tank, health), hurt(far, 900), generator]);
    let now = snapshot(302, &[hurt(tank, health), hurt(far, 900), hurt(generator, 800)]);
    assert!(!alerts.observe(&before, &now, Team::Blue, &db, None), "within the chime gap");
    assert_eq!(alerts.feed().last().map(|alert| alert.text.as_str()), Some("Base under attack"));
    assert_eq!(alerts.jump(), Some([3_000.0, 3_000.0]));
    assert_eq!(alerts.jump(), Some([6_000.0, 6_000.0]), "Tab goes to the latest first");
    assert_eq!(alerts.jump(), Some([1_000.0, 1_000.0]), "and then the one before");
}

/// The commander has its own alarm, and what is being built is not under attack as its health
/// rises and settles.
#[test]
fn the_commander_and_unfinished_units_raise_no_alert() {
    let db = db();
    let commander = unit(1, Team::Blue, "command_rig", &db, [1_000.0, 1_000.0]);
    let mut site = unit(2, Team::Blue, "power_generator", &db, [1_200.0, 1_000.0]);
    site.built_permille = 500;
    let mut alerts = Alerts::default();
    let before = snapshot(1, &[commander, site]);
    let now = snapshot(2, &[hurt(commander, 900), hurt(site, 400)]);
    assert!(!alerts.observe(&before, &now, Team::Blue, &db, Some(SimId(1))));
    assert!(alerts.feed().is_empty(), "{:?}", alerts.feed());
}

/// A structure losing health to its own builders, who are reclaiming it, is not under attack.
#[test]
fn what_its_own_builders_reclaim_raises_no_alert() {
    let db = db();
    let generator = unit(2, Team::Blue, "power_generator", &db, [1_200.0, 1_000.0]);
    let mut alerts = Alerts::default();
    let before = snapshot(1, &[generator]);
    let mut now = snapshot(2, &[hurt(generator, 800)]);
    now.work_links = vec![WorkLinkView { builder: SimId(1), target: [generator.x, generator.y, 0], reclaim: true }];
    assert!(!alerts.observe(&before, &now, Team::Blue, &db, None));
    assert!(alerts.feed().is_empty(), "{:?}", alerts.feed());
    now.work_links.clear();
    assert!(alerts.observe(&before, &now, Team::Blue, &db, None), "without them, it is");
}

/// Structures finished together are one line with a count, and the factory among them is not
/// also called idle. Small works, walls, generators and extractors, are left out, as they go
/// up by the dozen.
#[test]
fn structures_finished_together_are_one_line() {
    let db = db();
    let mut sites = vec![
        unit(1, Team::Blue, "t1_point_defense", &db, [1_000.0, 1_000.0]),
        unit(2, Team::Blue, "land_factory_t1", &db, [1_300.0, 1_000.0]),
        unit(3, Team::Blue, "wall", &db, [1_500.0, 1_000.0]),
        unit(4, Team::Blue, "power_generator", &db, [1_700.0, 1_000.0]),
        unit(5, Team::Blue, "mass_extractor", &db, [1_900.0, 1_000.0]),
    ];
    for site in &mut sites {
        site.built_permille = 990;
    }
    let before = snapshot(1, &sites);
    let done: Vec<UnitView> = sites.iter().map(|site| UnitView { built_permille: 1000, ..*site }).collect();
    let mut now = snapshot(2, &done);
    now.idle_factories = vec![SimId(2)];
    let mut alerts = Alerts::default();
    assert!(!alerts.observe(&before, &now, Team::Blue, &db, None), "finishing never chimes");
    let texts: Vec<&str> = alerts.feed().iter().map(|alert| alert.text.as_str()).collect();
    assert_eq!(texts, ["2 structures finished"]);
    // A screen reader hears the line once, as it reads after the merge.
    assert_eq!(alerts.take_new_lines(), ["2 structures finished"]);
    assert!(alerts.take_new_lines().is_empty());
}

/// Running short says so once as it happens, then waits out its cooldown before saying it
/// again, however often the store empties and fills.
#[test]
fn running_short_is_said_once_a_while() {
    let db = db();
    let full = EconomyView { mass: 500, mass_capacity: 1_000, mass_income: 10, mass_demand: 20, energy: 1_000, energy_capacity: 5_000, energy_income: 100, energy_demand: 50, ..EconomyView::default() };
    let empty = EconomyView { mass: 0, ..full };
    let mut alerts = Alerts::default();
    let mut shorts = 0;
    for tick in 1..300 {
        let (before, now) = if tick % 20 < 10 { (full, empty) } else { (empty, full) };
        let before = SimSnapshot { tick, economy: before, ..SimSnapshot::default() };
        let now = SimSnapshot { tick: tick + 1, economy: now, ..SimSnapshot::default() };
        alerts.observe(&before, &now, Team::Blue, &db, None);
        shorts += alerts.feed().iter().filter(|alert| alert.kind == AlertKind::ShortOf(Resource::Materiel) && alert.age == 0.0).count();
        alerts.age(0.1);
    }
    assert_eq!(shorts, 1, "30 s of emptying and filling is one line");
}

/// An enemy launch is a line; our own is not. Neither chimes: the launch warning already sounds.
#[test]
fn only_an_enemy_launch_is_an_alert() {
    let db = db();
    let mut alerts = Alerts::default();
    let before = SimSnapshot { tick: 1, ..SimSnapshot::default() };
    let ours = SimSnapshot { tick: 2, strategic_launches: vec![Team::Blue], ..SimSnapshot::default() };
    assert!(!alerts.observe(&before, &ours, Team::Blue, &db, None));
    assert!(alerts.feed().is_empty());
    let theirs = SimSnapshot { tick: 3, strategic_launches: vec![Team::Red], ..SimSnapshot::default() };
    assert!(!alerts.observe(&ours, &theirs, Team::Blue, &db, None));
    assert_eq!(alerts.feed()[0].text, "Enemy strategic missile launched");
    assert!(alerts.feed()[0].kind.urgent());
}

/// The enemy's T4 artillery is a line when it is begun and one when it is finished; ours is neither.
#[test]
fn an_enemys_t4_artillery_is_an_alert() {
    use crate::sim::world::GameEnderNews;
    let db = db();
    let mut alerts = Alerts::default();
    let snapshot = |tick, team, finished| SimSnapshot { tick, game_enders: vec![GameEnderNews { team, blueprint: db.id("riveter").0, finished }], ..SimSnapshot::default() };
    let (ours, begun, finished) = (snapshot(2, Team::Blue, false), snapshot(3, Team::Red, false), snapshot(4, Team::Red, true));
    alerts.observe(&SimSnapshot { tick: 1, ..SimSnapshot::default() }, &ours, Team::Blue, &db, None);
    assert!(alerts.feed().is_empty());
    alerts.observe(&ours, &begun, Team::Blue, &db, None);
    alerts.observe(&begun, &finished, Team::Blue, &db, None);
    let lines: Vec<&str> = alerts.feed().iter().map(|alert| alert.text.as_str()).collect();
    assert_eq!(lines, ["The enemy has begun a T4 Riveter", "The enemy's Riveter is finished"]);
    assert!(alerts.feed().iter().all(|alert| alert.kind.urgent()));
}

/// The feed holds a few lines, and each goes after its time.
#[test]
fn the_feed_stays_short_and_lines_go() {
    let db = db();
    let mut alerts = Alerts::default();
    for index in 0..6 {
        let at = [1_000.0 + 3_000.0 * f64::from(index), 1_000.0];
        let tank = unit(index + 1, Team::Blue, "t1_medium_tank", &db, at);
        let before = snapshot(index * 2 + 1, &[tank]);
        let now = snapshot(index * 2 + 2, &[hurt(tank, 500)]);
        alerts.observe(&before, &now, Team::Blue, &db, None);
    }
    assert_eq!(alerts.feed().len(), FEED_LINES);
    alerts.age(FEED_SECONDS);
    assert!(alerts.feed().is_empty());
}

/// Storage that stays full keeps a line for as long as it is, through dips of a moment, and
/// loses it once materiel is being spent again. Energy, full for most of a match, gets none.
#[test]
fn full_storage_keeps_a_line_until_it_is_spent() {
    let db = db();
    let full = EconomyView { mass: 650, mass_capacity: 650, mass_income: 70, mass_demand: 40, energy: 4_000, energy_capacity: 4_000, energy_income: 100, energy_demand: 10, ..EconomyView::default() };
    let spending = EconomyView { mass: 600, mass_demand: 90, ..full };
    let mut alerts = Alerts::default();
    let mut look = |tick: u32, economy: EconomyView| {
        let at = |tick| SimSnapshot { tick, economy, ..SimSnapshot::default() };
        alerts.observe(&at(tick - 1), &at(tick), Team::Blue, &db, None);
        alerts.lasting().iter().map(|line| line.text.clone()).collect::<Vec<_>>()
    };
    for tick in 2..102 {
        assert!(look(tick, full).is_empty(), "nothing for the first ten seconds");
    }
    assert_eq!(look(102, full), ["Materiel storage full · 0:10"]);
    look(110, spending);
    assert_eq!(look(1_002, spending), [""; 0]);
    look(1_003, full);
    for tick in 1_004..2_003 {
        // A dip each second, as builders start and stop.
        look(tick, if tick % 10 == 0 { spending } else { full });
    }
    assert_eq!(look(2_003, full), ["Materiel storage full · 1:40"]);
}

/// Factories and engineers left idle get a line each kind, which selects them, one by its name;
/// one given work leaves it, and starts from nothing when next idle. None once the match is over.
#[test]
fn what_is_left_idle_keeps_a_line_that_selects_it() {
    let db = db();
    let factory = unit(1, Team::Blue, "land_factory_t2", &db, [0.0, 0.0]);
    let engineers = [2, 3].map(|id| unit(id, Team::Blue, "t2_engineer", &db, [100.0, 0.0]));
    let at = |tick: u32, idle: &[u32]| {
        let mut now = snapshot(tick, &[factory, engineers[0], engineers[1]]);
        now.idle_factories = vec![SimId(1)];
        now.idle_engineers = idle.iter().map(|&id| SimId(id)).collect();
        now
    };
    let mut alerts = Alerts::default();
    alerts.observe(&at(1, &[2, 3]), &at(2, &[2, 3]), Team::Blue, &db, None);
    alerts.observe(&at(300, &[2, 3]), &at(301, &[2, 3]), Team::Blue, &db, None);
    assert!(alerts.lasting().is_empty(), "nothing for the first thirty seconds");
    alerts.observe(&at(301, &[2, 3]), &at(302, &[2, 3]), Team::Blue, &db, None);
    let name = &db.get(db.id("land_factory_t2")).name;
    assert_eq!(alerts.lasting().iter().map(|line| line.text.clone()).collect::<Vec<_>>(), [format!("{name} idle · 0:30"), "2 engineers idle · 0:30".to_string()]);
    assert_eq!(alerts.lasting()[1].units, [SimId(2), SimId(3)]);
    alerts.observe(&at(302, &[2, 3]), &at(303, &[3]), Team::Blue, &db, None);
    alerts.observe(&at(303, &[3]), &at(304, &[2, 3]), Team::Blue, &db, None);
    assert_eq!(alerts.lasting()[1].units, [SimId(3)]);
    let over = SimSnapshot { match_result: Some(crate::sim::world::MatchResult::Winner(Team::Blue)), ..at(400, &[2, 3]) };
    alerts.observe(&at(399, &[2, 3]), &over, Team::Blue, &db, None);
    assert!(alerts.lasting().is_empty());
}
