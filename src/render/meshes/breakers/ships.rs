//! Its ships and submarines, and what is mounted on them.

use super::super::*;

/// The Breakers' ships: one hull each, split at the bow like a tuning fork with the drive
/// line lit in the slot, towers in two leaning halves round a standing core, and rail guns.
/// The guns stand where the shared ships' do, down the middle.
pub fn frigate(mesh: &mut MeshBuilder) {
    mesh.breakers_hull([0.1, 0.12], 0.08, 0.026, [0.1, 0.29]);
    mesh.breakers_tower([0.024, 0.08], [-0.24, 0.06], [-0.2, -0.03]);
    mesh.breakers_core([0.0, -0.11], [-0.24, 0.02], 0.026, 3);
    mesh.paint(Material::Metal);
    mesh.block([-0.05, -0.19, -0.05], [0.05, -0.09, -0.02]);
    mesh.frustum([0.0, 0.2], [-0.2, -0.16], [0.045, 0.04], 8);
    mesh.breakers_mast(0.04, [0.02, -0.03], 0.36, 0.009);
    // A helipad on the stern, its ring broken in two.
    mesh.halves(|mesh, side| {
        mesh.paint(Material::Trim);
        mesh.half(side, &[[0.012, -0.45], [0.06, -0.43], [0.085, -0.36], [0.06, -0.29], [0.012, -0.27]], [-0.2, -0.186], [1.0, 1.0]);
    });
}

pub fn destroyer(mesh: &mut MeshBuilder) {
    // Long and lean, its fork the deepest of the small ships'.
    mesh.breakers_hull([0.056, 0.082], 0.1, 0.02, [0.068, 0.31]);
    mesh.breakers_tower([0.02, 0.066], [-0.22, 0.08], [-0.2, -0.03]);
    mesh.breakers_core([0.0, -0.11], [-0.3, 0.06], 0.024, 4);
    mesh.paint(Material::Metal);
    mesh.block([-0.045, -0.08, -0.06], [0.045, 0.0, -0.03]);
    mesh.frustum([0.0, 0.28], [-0.2, -0.16], [0.038, 0.034], 8);
    mesh.breakers_mast(0.036, [0.05, -0.03], 0.4, 0.008);
    // Two raked drive stacks astern of the tower, and torpedo tubes outside them.
    mesh.halves(|mesh, side| {
        mesh.paint(Material::Hull);
        mesh.beam([0.04 * side, -0.2, -0.18], [0.048 * side, -0.29, 0.07], 0.014, 0.034);
        mesh.paint(Material::Glow);
        mesh.beam([0.048 * side, -0.288, 0.066], [0.0485 * side, -0.293, 0.08], 0.009, 0.026);
        mesh.paint(Material::Metal);
        mesh.beam([0.06 * side, -0.34, -0.17], [0.06 * side, -0.23, -0.17], 0.011, 0.011);
    });
}

pub fn cruiser(mesh: &mut MeshBuilder) {
    // Its missiles stand in cells down both prongs of a broad fork, and two raked radar
    // panels stand out over its sides: the fleet's anti-air at a glance.
    mesh.breakers_hull([0.098, 0.128], 0.08, 0.028, [0.112, 0.3]);
    mesh.breakers_tower([0.024, 0.095], [-0.25, 0.08], [-0.2, 0.0]);
    mesh.breakers_core([0.0, -0.06], [-0.24, 0.05], 0.034, 4);
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, 0.36], [-0.2, -0.16], [0.045, 0.04], 8);
    mesh.halves(|mesh, side| {
        for y in [0.13_f32, 0.2, 0.27] {
            let x = (0.07 - (y - 0.13) * 0.08) * side;
            mesh.paint(Material::Metal);
            mesh.block([x - 0.024, y - 0.026, -0.16], [x + 0.024, y + 0.026, -0.142]);
            mesh.paint(Material::Glow);
            mesh.block([x - 0.013, y - 0.015, -0.142], [x + 0.013, y + 0.015, -0.137]);
            mesh.launcher_mouth([x, y, -0.137], 0.024);
        }
        // The radar panels, on arms, faced in the team's color.
        mesh.paint(Material::Metal);
        mesh.beam([0.08 * side, -0.06, -0.12], [0.17 * side, -0.05, -0.02], 0.014, 0.014);
        let panel = |out: f32, thick: f32| {
            let x = |x: f32| (x + thick) * side;
            [Vec3::new(x(0.13 + out), -0.13, -0.1), Vec3::new(x(0.13 + out), 0.06, -0.1), Vec3::new(x(0.18 + out), 0.02, 0.1), Vec3::new(x(0.18 + out), -0.16, 0.1)]
        };
        mesh.paint(Material::Hull);
        mesh.cuboid(panel(0.0, 0.0), panel(0.012, 0.0));
        mesh.paint(Material::Trim);
        mesh.cuboid(panel(0.012, 0.0), panel(0.02, 0.0));
    });
    for foot in missile_defense_mounts(Shape::BreakersCruiser) {
        mesh.breakers_missile_defense(*foot, MISSILE_DEFENSE_WIDTH / 40.0);
    }
    mesh.breakers_mast(0.05, [0.02, 0.0], 0.44, 0.01);
}

pub fn battleship(mesh: &mut MeshBuilder) {
    // The broadest fork, a gun over its slot and one behind, and a tall tower in two
    // tiers with the core standing between.
    mesh.breakers_hull([0.13, 0.166], 0.2, 0.034, [0.146, 0.37]);
    mesh.breakers_tower([0.03, 0.115], [-0.25, 0.04], [-0.2, -0.04]);
    mesh.breakers_tower([0.026, 0.085], [-0.2, 0.02], [-0.04, 0.08]);
    mesh.breakers_core([0.0, -0.02], [-0.27, 0.03], 0.04, 5);
    mesh.paint(Material::Metal);
    mesh.beam([-0.06, -0.06, 0.06], [0.06, -0.06, 0.06], 0.02, 0.012);
    mesh.frustum([0.0, 0.304], [-0.2, -0.16], [0.09, 0.085], 10);
    mesh.frustum([0.0, 0.109], [-0.2, -0.11], [0.088, 0.083], 10);
    mesh.frustum([0.0, -0.337], [-0.21, -0.196], [0.088, 0.085], 10);
    for foot in missile_defense_mounts(Shape::BreakersBattleship) {
        mesh.breakers_missile_defense(*foot, MISSILE_DEFENSE_WIDTH / 92.0);
    }
    mesh.breakers_mast(0.055, [0.0, 0.08], 0.46, 0.009);
}

pub fn battlecruiser(mesh: &mut MeshBuilder) {
    // A long needle of a hull, split more than a third of its length, a lit spine down
    // the middle that feeds both of its lasers.
    mesh.breakers_hull([0.062, 0.088], 0.12, 0.018, [0.074, 0.35]);
    mesh.breakers_core([0.0, -0.12], [-0.27, 0.2], 0.03, 7);
    mesh.breakers_tower([0.026, 0.08], [-0.24, 0.12], [-0.2, 0.03]);
    mesh.halves(|mesh, side| {
        // Raked blades over the tower, and a drive stack each behind.
        mesh.paint(Material::Hull);
        mesh.beam([0.05 * side, 0.03, 0.02], [0.035 * side, -0.03, 0.2], 0.01, 0.036);
        mesh.beam([0.045 * side, -0.2, -0.1], [0.052 * side, -0.27, 0.1], 0.012, 0.03);
        mesh.paint(Material::Glow);
        mesh.beam([0.052 * side, -0.268, 0.096], [0.0523 * side, -0.272, 0.108], 0.008, 0.022);
        // Its torpedoes: a pair of tubes under a hood on a sponson out from each side.
        mesh.paint(Material::Hull);
        mesh.half(side, &[[0.075, -0.13], [0.12, -0.1], [0.138, -0.03], [0.11, 0.07], [0.075, 0.08]], [-0.3, -0.17], [0.85, 0.95]);
        mesh.paint(Material::Trim);
        mesh.half(side, &[[0.082, -0.1], [0.115, -0.08], [0.128, -0.03], [0.108, 0.02], [0.082, 0.03]], [-0.172, -0.145], [1.0, 0.8]);
        mesh.paint(Material::Metal);
        for x in [0.092_f32, 0.115] {
            mesh.beam([x * side, 0.0, -0.158], [x * side, 0.085, -0.158], 0.009, 0.009);
        }
    });
    mesh.paint(Material::Metal);
    mesh.block([-0.034, -0.15, -0.0], [0.034, -0.07, 0.03]);
    for foot in missile_defense_mounts(Shape::BreakersBattlecruiser) {
        mesh.breakers_missile_defense(*foot, MISSILE_DEFENSE_WIDTH / 86.0);
    }
    mesh.breakers_mast(0.035, [-0.02, 0.18], 0.45, 0.007);
    mesh.frustum([0.0, 27.0 / 86.0], [-0.2, -0.158], [0.08, 0.075], 8);
    mesh.frustum([0.0, -31.0 / 86.0], [-0.21, -0.198], [0.08, 0.075], 8);
}

pub fn submarine(mesh: &mut MeshBuilder) {
    // Low and dark, its bow a claw with a torpedo tube in each point, and its sail two
    // raked fins with the core between.
    let body = [[-0.024, -0.5], [0.024, -0.5], [0.078, -0.36], [0.088, 0.16], [-0.088, 0.16], [-0.078, -0.36]];
    mesh.paint(Material::Hull);
    mesh.prism(&body, [-0.5, -0.36], [0.55, 1.0]);
    mesh.prism(&body, [-0.36, -0.25], [1.0, 0.72]);
    mesh.halves(|mesh, side| {
        mesh.paint(Material::Hull);
        let claw = [[0.016, 0.1], [0.086, 0.1], [0.076, 0.28], [0.034, 0.45], [0.016, 0.45]];
        mesh.half(side, &claw, [-0.46, -0.35], [0.7, 1.0]);
        mesh.half(side, &claw, [-0.35, -0.26], [1.0, 0.78]);
        mesh.paint(Material::Trim);
        mesh.half(side, &[[0.03, -0.34], [0.052, -0.35], [0.062, -0.2], [0.062, 0.0], [0.03, 0.0]], [-0.256, -0.24], [1.0, 1.0]);
        mesh.half(side, &[[0.03, 0.13], [0.066, 0.13], [0.06, 0.26], [0.034, 0.36], [0.03, 0.36]], [-0.268, -0.248], [1.0, 1.0]);
        // The sail's fins, and planes at the bow and the stern.
        let sail = |thick: f32| {
            let (foot, tip) = (0.03 * side + thick, 0.044 * side + thick);
            [Vec3::new(foot, -0.02, -0.26), Vec3::new(foot, 0.2, -0.26), Vec3::new(tip, 0.09, -0.06), Vec3::new(tip, -0.05, -0.06)]
        };
        mesh.cuboid(sail(-0.008), sail(0.008));
        mesh.paint(Material::Hull);
        mesh.half(side, &[[0.06, 0.18], [0.18, 0.27], [0.18, 0.32], [0.06, 0.29]], [-0.345, -0.33], [1.0, 1.0]);
        mesh.half(side, &[[0.03, -0.42], [0.15, -0.49], [0.15, -0.44], [0.03, -0.32]], [-0.385, -0.37], [1.0, 1.0]);
        mesh.paint(Material::Metal);
        mesh.body(0.032 * side, &[[0.38, 0.017, 0.017, -0.33], [0.47, 0.017, 0.017, -0.33]], 6);
        mesh.launcher_mouth([0.032 * side, 0.47, -0.33], 0.016);
    });
    mesh.breakers_core([0.0, -0.21], [-0.03, 0.15], 0.018, 2);
    mesh.paint(Material::Glow);
    mesh.block([-0.016, 0.155, -0.4], [0.016, 0.36, -0.32]);
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, 0.29], [-0.3, -0.25], [0.034, 0.03], 8);
}

pub fn missile_submarine(mesh: &mut MeshBuilder) {
    // Two long missile casings either side of a lit keel, wider than the hull under them.
    let body = [[-0.024, -0.5], [0.024, -0.5], [0.07, -0.38], [0.08, 0.24], [0.03, 0.44], [-0.03, 0.44], [-0.08, 0.24], [-0.07, -0.38]];
    mesh.paint(Material::Hull);
    mesh.prism(&body, [-0.5, -0.3], [0.55, 1.0]);
    mesh.halves(|mesh, side| {
        mesh.paint(Material::Hull);
        mesh.half(side, &[[0.022, -0.44], [0.1, -0.46], [0.132, -0.36], [0.132, 0.05], [0.07, 0.32], [0.022, 0.5]], [-0.36, -0.2], [0.85, 0.96]);
        mesh.paint(Material::Trim);
        mesh.half(side, &[[0.096, -0.38], [0.122, -0.35], [0.122, 0.04], [0.096, 0.12]], [-0.204, -0.188], [1.0, 1.0]);
        let sail = |thick: f32| {
            let (foot, tip) = (0.032 * side + thick, 0.05 * side + thick);
            [Vec3::new(foot, 0.14, -0.21), Vec3::new(foot, 0.35, -0.21), Vec3::new(tip, 0.25, -0.02), Vec3::new(tip, 0.12, -0.02)]
        };
        mesh.cuboid(sail(-0.008), sail(0.008));
        mesh.paint(Material::Hull);
        mesh.half(side, &[[0.03, -0.44], [0.13, -0.5], [0.13, -0.46], [0.03, -0.36]], [-0.4, -0.385], [1.0, 1.0]);
    });
    mesh.breakers_core([0.0, -0.17], [0.13, 0.3], 0.018, 2);
    mesh.paint(Material::Glow);
    mesh.block([-0.022, -0.44, -0.3], [0.022, 0.38, -0.235]);
    // Its nuclear missiles: a great hatch across both casings for each it can keep. Its
    // cruise missiles: small hatches forward of them.
    for y in [-0.35_f32, -0.23, -0.11] {
        mesh.paint(Material::Metal);
        mesh.prism(&[[-0.075, y - 0.03], [-0.045, y - 0.05], [0.045, y - 0.05], [0.075, y - 0.03], [0.075, y + 0.03], [0.045, y + 0.05], [-0.045, y + 0.05], [-0.075, y + 0.03]], [-0.21, -0.19], [1.0, 0.95]);
        mesh.paint(Material::Glow);
        mesh.halves(|mesh, side| mesh.half(side, &[[0.008, y - 0.034], [0.046, y - 0.03], [0.054, y], [0.046, y + 0.03], [0.008, y + 0.034]], [-0.19, -0.184], [1.0, 1.0]));
        mesh.launcher_mouth([0.0, y, -0.184], 0.05);
    }
    mesh.paint(Material::Glow);
    mesh.weapon = 1;
    for y in [-0.02_f32, 0.045] {
        for x in [-0.055_f32, 0.055] {
            mesh.block([x - 0.022, y - 0.022, -0.2], [x + 0.022, y + 0.022, -0.19]);
            mesh.launcher_mouth([x, y, -0.19], 0.024);
        }
    }
}

pub fn escort_corvette(mesh: &mut MeshBuilder) {
    // Decks flared out from one slim hull, clear of the water, and its shield's emitter
    // high in the grip of two claws.
    mesh.breakers_hull([0.07, 0.09], 0.12, 0.022, [0.076, 0.31]);
    mesh.halves(|mesh, side| {
        mesh.paint(Material::Hull);
        mesh.half(side, &[[0.06, -0.38], [0.2, -0.43], [0.255, -0.29], [0.24, 0.0], [0.17, 0.2], [0.06, 0.1]], [-0.3, -0.205], [0.7, 1.0]);
        mesh.paint(Material::Trim);
        mesh.half(side, &[[0.12, -0.34], [0.195, -0.37], [0.236, -0.26], [0.223, -0.02], [0.165, 0.13], [0.12, 0.08]], [-0.21, -0.188], [1.0, 1.0]);
        // The claws.
        mesh.paint(Material::Hull);
        mesh.beam([0.06 * side, -0.13, -0.16], [0.15 * side, -0.13, 0.16], 0.022, 0.04);
        mesh.paint(Material::Trim);
        mesh.beam([0.15 * side, -0.13, 0.15], [0.1 * side, -0.13, 0.42], 0.018, 0.036);
    });
    mesh.breakers_tower([0.02, 0.066], [-0.28, 0.1], [-0.2, -0.06]);
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, -0.13], [-0.2, 0.16], [0.035, 0.02], 8);
    mesh.paint(Material::Glow);
    mesh.ball([0.0, -0.13, 0.27], 0.11, 12, 6);
}

pub fn torpedo_boat(mesh: &mut MeshBuilder) {
    // The shortest and the broadest, split almost from end to end: two raked blades with
    // a torpedo rail down each, and the drive between them.
    mesh.breakers_hull([0.18, 0.21], -0.12, 0.05, [0.17, 0.12]);
    mesh.breakers_tower([0.045, 0.12], [-0.4, -0.1], [-0.2, -0.03]);
    mesh.breakers_core([0.0, -0.13], [-0.42, -0.1], 0.045, 3);
    mesh.halves(|mesh, side| {
        mesh.paint(Material::Metal);
        mesh.body(0.165 * side, &[[-0.46, 0.028, 0.028, -0.16], [-0.18, 0.028, 0.028, -0.16]], 6);
        mesh.paint(Material::Glow);
        mesh.block([0.1 * side - 0.035, -0.5, -0.32], [0.1 * side + 0.035, -0.485, -0.26]);
    });
    mesh.breakers_mast(0.07, [-0.2, -0.03], 0.24, 0.012);
}

pub fn cutter(mesh: &mut MeshBuilder) {
    // A knife: the narrowest hull and the longest fork, its drives lit across the whole
    // stern, and two tall fins swept back over them where other ships have a tower.
    mesh.breakers_hull([0.085, 0.092], 0.16, 0.018, [0.062, 0.33]);
    mesh.breakers_core([0.0, -0.12], [-0.4, -0.06], 0.034, 4);
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, 0.1], [-0.2, -0.16], [0.062, 0.056], 10);
    mesh.halves(|mesh, side| {
        mesh.paint(Material::Hull);
        let fin = |x: f32| [Vec3::new((x + 0.04) * side, -0.1, -0.2), Vec3::new((x + 0.04) * side, -0.36, -0.2), Vec3::new((x + 0.105) * side, -0.5, 0.2), Vec3::new((x + 0.105) * side, -0.4, 0.2)];
        mesh.cuboid(fin(0.0), fin(0.022));
        mesh.paint(Material::Trim);
        let band = |x: f32| [Vec3::new((x + 0.0858) * side, -0.322, 0.08), Vec3::new((x + 0.0858) * side, -0.462, 0.08), Vec3::new((x + 0.1055) * side, -0.4995, 0.202), Vec3::new((x + 0.1055) * side, -0.398, 0.202)];
        mesh.cuboid(band(-0.004), band(0.026));
        mesh.paint(Material::Glow);
        mesh.block([0.045 * side - 0.026, -0.5, -0.33], [0.045 * side + 0.026, -0.485, -0.23]);
    });
    mesh.paint(Material::Metal);
    mesh.beam([-0.075, -0.36, 0.01], [0.075, -0.36, 0.01], 0.012, 0.014);
}

pub fn harrow(mesh: &mut MeshBuilder) {
    // Split from end to end: two hulls side by side, each with a rack of four torpedo tubes and a
    // tall fin of a tower raked aft, and nothing between them but the drive core and what holds
    // them together.
    mesh.halves(|mesh, side| {
        mesh.paint(Material::Metal);
        mesh.half(side, &[[0.085, -0.47], [0.165, -0.47], [0.195, -0.25], [0.19, 0.08], [0.135, 0.34], [0.085, 0.47], [0.08, 0.47]], [-0.5, -0.37], [0.8, 1.0]);
        mesh.paint(Material::Hull);
        mesh.half(side, &[[0.075, -0.488], [0.18, -0.488], [0.215, -0.26], [0.21, 0.08], [0.15, 0.34], [0.085, 0.5], [0.075, 0.5]], [-0.39, -0.17], [0.88, 1.0]);
        // Armor standing off the sides, a step below the deck.
        for y in [-0.3_f32, -0.17, -0.04] {
            mesh.half(side, &[[0.2, y - 0.05], [0.226, y - 0.04], [0.226, y + 0.035], [0.2, y + 0.05]], [-0.34, -0.215], [1.0, 1.0]);
        }
        mesh.paint(Material::Trim);
        mesh.half(side, &[[0.095, 0.16], [0.19, 0.12], [0.14, 0.335], [0.09, 0.45]], [-0.175, -0.158], [1.0, 0.98]);
        mesh.half(side, &[[0.1, -0.48], [0.17, -0.48], [0.185, -0.36], [0.1, -0.36]], [-0.175, -0.158], [1.0, 0.98]);
        // The drive's light along the inside of each bow, across the slot from the other's.
        mesh.paint(Material::Glow);
        mesh.beam([0.074 * side, 0.2, -0.22], [0.074 * side, 0.45, -0.22], 0.006, 0.012);
        mesh.block([0.13 * side - 0.03, -0.5, -0.34], [0.13 * side + 0.03, -0.478, -0.23]);
        // The torpedo rack: two tubes over two in an armored case, lit at their mouths, and the
        // hoist that reloads them abaft it.
        let middle = 0.165 * side;
        mesh.paint(Material::Hull);
        mesh.bevel([middle - 0.05, -0.3, -0.17], [middle + 0.05, 0.0, -0.06], 0.02);
        for (x, z) in [(0.141_f32, -0.138_f32), (0.189, -0.138), (0.141, -0.09), (0.189, -0.09)] {
            mesh.paint(Material::Metal);
            mesh.body(x * side, &[[-0.32, 0.022, 0.022, z], [0.075, 0.022, 0.022, z]], 8);
            mesh.paint(Material::Glow);
            mesh.body(x * side, &[[0.07, 0.015, 0.015, z], [0.08, 0.015, 0.015, z]], 8);
        }
        mesh.paint(Material::Trim);
        for y in [-0.26_f32, -0.04] {
            mesh.block([middle - 0.055, y - 0.012, -0.12], [middle + 0.055, y + 0.012, -0.052]);
        }
        mesh.paint(Material::Metal);
        mesh.beam([middle, -0.34, -0.17], [middle, -0.31, -0.03], 0.012, 0.012);
        mesh.beam([middle, -0.315, -0.035], [middle, -0.2, -0.035], 0.012, 0.01);
        // The fin: a bridge lit across the slot, team color at its head.
        let fin = |x: f32| [Vec3::new(x * side, -0.08, -0.18), Vec3::new(x * side, -0.36, -0.18), Vec3::new((x + 0.03) * side, -0.47, 0.2), Vec3::new((x + 0.03) * side, -0.36, 0.2)];
        mesh.paint(Material::Hull);
        mesh.cuboid(fin(0.07), fin(0.1));
        mesh.paint(Material::Glass);
        for z in [-0.04_f32, 0.03] {
            let (front, back) = (-0.08 - (z + 0.18) * 0.72, -0.36 - (z + 0.18) * 0.29);
            let x = 0.068 + (z + 0.18) * 0.079;
            mesh.beam([x * side, front - 0.02, z], [x * side, (front + back) * 0.5, z], 0.006, 0.012);
        }
        mesh.paint(Material::Trim);
        mesh.beam([0.115 * side, -0.35, 0.2], [0.115 * side, -0.475, 0.2], 0.02, 0.015);
    });
    // What joins them: trusses under the core and across the bows, a stay between the fins, and the
    // plated deck its turret stands on.
    mesh.breakers_core([0.0, -0.22], [-0.42, 0.0], 0.05, 8);
    mesh.paint(Material::Metal);
    for y in [-0.4_f32, -0.24, -0.08, 0.3, 0.38] {
        mesh.beam([-0.1, y, -0.27], [0.1, y, -0.27], 0.016, 0.018);
    }
    mesh.breakers_truss(0.095, [0.2, 0.3], -0.27, 0.009);
    mesh.beam([-0.105, -0.41, 0.15], [0.105, -0.41, 0.15], 0.009, 0.009);
    mesh.beam([-0.09, -0.34, 0.02], [0.09, -0.34, 0.02], 0.009, 0.009);
    mesh.paint(Material::Hull);
    mesh.prism(&[[-0.1, 0.0], [0.1, 0.0], [0.09, 0.19], [-0.09, 0.19]], [-0.3, -0.16], [0.9, 1.0]);
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, 0.1], [-0.17, -0.12], [0.075, 0.07], 10);
}

pub fn harrow_turret(mesh: &mut MeshBuilder) {
    // Four guns side by side, eight rails, between two great cheeks.
    mesh.breakers_gun_house(0.062, 0.122, [0.0, 0.1]);
    mesh.paint(Material::Metal);
    mesh.bevel([-0.066, -0.09, 0.02], [0.066, 0.02, 0.085], 0.01);
    mesh.paint(Material::Trim);
    mesh.prism(&[[-0.045, -0.075], [0.045, -0.075], [0.05, -0.01], [-0.05, -0.01]], [0.084, 0.094], [1.0, 0.95]);
    for x in [-0.048_f32, -0.016, 0.016, 0.048] {
        mesh.breakers_rails([x, 0.0, 0.055], [x, 0.215, 0.055], 0.0095, 0.0052);
    }
}

pub fn naval_turret(mesh: &mut MeshBuilder) {
    mesh.breakers_gun_house(0.052, 0.1, [0.0, 0.09]);
    mesh.paint(Material::Metal);
    mesh.block([-0.056, -0.075, 0.02], [0.056, 0.015, 0.07]);
    mesh.paint(Material::Trim);
    mesh.prism(&[[-0.04, -0.064], [0.04, -0.064], [0.045, -0.006], [-0.045, -0.006]], [0.069, 0.079], [1.0, 0.95]);
    for x in [-0.029_f32, 0.029] {
        mesh.breakers_rails([x, 0.0, 0.05], [x, 0.155, 0.05], 0.0145, 0.0075);
    }
}

/// Drawn as large as its ship (`TurretMount::scale`), where it stands on the deck.
pub fn deck_gun(mesh: &mut MeshBuilder) {
    mesh.breakers_gun_house(0.044, 0.105, [0.0, 0.15]);
    mesh.breakers_core([0.0, 0.07], [-0.1, 0.02], 0.034, 2);
    mesh.breakers_rails([0.0, 0.0, 0.075], [0.0, 0.27, 0.075], 0.026, 0.013);
}

pub fn ship_anti_air(mesh: &mut MeshBuilder) {
    mesh.breakers_anti_air(0.0);
}

pub fn ship_sam(mesh: &mut MeshBuilder) {
    mesh.breakers_sam(0.0);
}

pub fn laser_turret(mesh: &mut MeshBuilder) {
    // Its emitter hangs between two long prongs that run out past it, the lens
    // (`LASER_LENS`) at their points.
    mesh.breakers_gun_house(0.034, 0.088, [0.0, 0.1]);
    mesh.breakers_core([0.0, 0.07], [-0.075, 0.05], 0.028, 2);
    mesh.halves(|mesh, side| {
        mesh.paint(Material::Hull);
        mesh.half(side, &[[0.026, 0.02], [0.046, 0.02], [0.044, 0.12], [0.03, 0.205], [0.026, 0.205]], [0.07, 0.108], [1.0, 1.0]);
    });
    mesh.paint(Material::Metal);
    for y in [0.09_f32, 0.13, 0.17] {
        mesh.beam([-0.03, y, 0.09], [0.03, y, 0.09], 0.005, 0.012);
    }
    mesh.paint(Material::Glow);
    mesh.beam([0.0, 0.05, 0.09], [0.0, LASER_LENS[0] - 0.01, 0.09], 0.008, 0.008);
    mesh.block([-0.02, LASER_LENS[0] - 0.0125, LASER_LENS[1] - 0.02], [0.02, LASER_LENS[0] + 0.0125, LASER_LENS[1] + 0.02]);
    mesh.flash([0.0, LASER_LENS[0] + 0.0225, LASER_LENS[1]], 0.035);
}
