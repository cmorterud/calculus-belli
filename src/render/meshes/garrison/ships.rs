//! Its ships and submarines, and what is mounted on them.

use super::super::*;

/// The Garrison's sea T4: longer than the Battleship and broad, with a raked clipper bow,
/// a stepped, plated tower with a rangefinder across it and a tripod mast over it, one
/// great trunked funnel, casemate guns down both sides, and barbettes for its two
/// quadruple turrets (`Shape::DreadnoughtTurret`), one forward and one aft.
pub fn dreadnought(mesh: &mut MeshBuilder) {
    mesh.hull(&side(&[[0.115, -0.5], [0.15, -0.4]], [0.15, 0.16], [0.14, 0.46], 3), 0.02);
    // A breakwater across the forecastle, ahead of the forward turret.
    mesh.paint(Material::Hull);
    for side in [-1.0_f32, 1.0] {
        let arm = [[side * 0.1, 0.39], [0.0, 0.43], [0.0, 0.445], [side * 0.1, 0.4]];
        mesh.prism(&if side < 0.0 { arm } else { [arm[3], arm[2], arm[1], arm[0]] }, [-0.16, -0.135], [1.0, 1.0]);
    }
    // The tower: three tiers, each set in, the bridge on the third.
    mesh.bevel([-0.12, -0.15, -0.2], [0.12, 0.15, -0.1], 0.03);
    mesh.bevel([-0.09, -0.12, -0.1], [0.09, 0.11, 0.0], 0.025);
    mesh.paint(Material::Trim);
    mesh.block([-0.075, -0.1, 0.0], [0.075, 0.09, 0.01]);
    mesh.paint(Material::Hull);
    mesh.bevel([-0.065, -0.06, 0.01], [0.065, 0.09, 0.09], 0.02);
    mesh.paint(Material::Glass);
    mesh.block([-0.06, 0.09, 0.04], [0.06, 0.098, 0.07]);
    mesh.block([-0.085, 0.11, -0.07], [0.085, 0.116, -0.04]);
    // A rangefinder across the tower's crown, and its fire control above.
    mesh.paint(Material::Metal);
    mesh.beam([-0.13, 0.03, 0.1], [0.13, 0.03, 0.1], 0.011, 0.011);
    mesh.paint(Material::Hull);
    for x in [-0.13_f32, 0.13] {
        mesh.bevel([x - 0.02, 0.01, 0.085], [x + 0.02, 0.05, 0.115], 0.008);
    }
    mesh.bevel([-0.04, -0.02, 0.09], [0.04, 0.05, 0.15], 0.012);
    mesh.paint(Material::Trim);
    mesh.block([-0.03, -0.01, 0.15], [0.03, 0.04, 0.16]);
    // The tripod mast, its yard and radar.
    mesh.paint(Material::Metal);
    for foot in [[-0.05_f32, -0.04], [0.05, -0.04], [0.0, 0.05]] {
        mesh.beam([foot[0], foot[1], 0.15], [0.0, 0.0, 0.42], 0.007, 0.007);
    }
    mesh.beam([-0.08, 0.0, 0.34], [0.08, 0.0, 0.34], 0.005, 0.005);
    mesh.block([-0.04, -0.012, 0.37], [0.04, 0.012, 0.4]);
    // One great funnel aft of the tower, trunked from two, raked back.
    mesh.paint(Material::Hull);
    mesh.cuboid(
        [Vec3::new(-0.06, -0.24, -0.2), Vec3::new(0.06, -0.24, -0.2), Vec3::new(0.06, -0.14, -0.2), Vec3::new(-0.06, -0.14, -0.2)],
        [Vec3::new(-0.045, -0.27, 0.12), Vec3::new(0.045, -0.27, 0.12), Vec3::new(0.045, -0.2, 0.12), Vec3::new(-0.045, -0.2, 0.12)],
    );
    mesh.paint(Material::Metal);
    mesh.block([-0.04, -0.265, 0.12], [0.04, -0.205, 0.14]);
    mesh.paint(Material::Trim);
    mesh.block([-0.047, -0.27, 0.07], [0.047, -0.2, 0.09]);
    // Casemate guns down both sides of the tower, in armored boxes.
    for side in [-1.0_f32, 1.0] {
        for y in [-0.1_f32, 0.0, 0.1] {
            mesh.paint(Material::Hull);
            mesh.bevel([side * 0.12 - 0.02, y - 0.025, -0.17], [side * 0.12 + 0.02, y + 0.025, -0.13], 0.008);
            mesh.paint(Material::Metal);
            mesh.beam([side * 0.13, y, -0.15], [side * 0.16, y + 0.05, -0.145], 0.006, 0.006);
        }
    }
    // Anchors at the bow, and the deck's planking lines.
    mesh.paint(Material::Metal);
    for side in [-1.0_f32, 1.0] {
        mesh.block([side * 0.1 - 0.012, 0.4, -0.24], [side * 0.1 + 0.012, 0.42, -0.2]);
    }
    // A landing pad on the quarterdeck, aft of the aft turret.
    mesh.paint(Material::Panel);
    mesh.block([-0.07, -0.48, -0.2], [0.07, -0.43, -0.195]);
    mesh.paint(Material::Trim);
    mesh.block([-0.05, -0.457, -0.195], [0.05, -0.453, -0.192]);
    // The barbettes its turrets turn on.
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, 0.27], [-0.16, -0.12], [0.072, 0.067], 10);
    mesh.frustum([0.0, -0.345], [-0.2, -0.16], [0.072, 0.067], 10);
}

/// A quadruple turret, the largest on any ship: a team-colored gun house with a sloped
/// face and armored roof, rangefinder ears either side, and four long guns.
pub fn dreadnought_turret(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, -0.01], [0.0, 0.015], [0.095, 0.092], 12);
    mesh.turret([0.0, 0.0], [0.015, 0.095], 0.095, 4, 0.12, false);
    mesh.paint(Material::Hull);
    mesh.prism(&[[-0.06, -0.06], [0.06, -0.06], [0.06, 0.03], [0.035, 0.06], [-0.035, 0.06], [-0.06, 0.03]], [0.09, 0.1], [1.0, 0.9]);
    mesh.paint(Material::Metal);
    for x in [-0.1_f32, 0.1] {
        mesh.beam([x * 0.85, -0.04, 0.07], [x, -0.04, 0.07], 0.014, 0.014);
        mesh.paint(Material::Glass);
        mesh.block([x - 0.008, -0.03, 0.062], [x + 0.008, -0.026, 0.078]);
        mesh.paint(Material::Metal);
    }
}

pub fn torpedo_boat(mesh: &mut MeshBuilder) {
    // A wedge, wide and square at the stern: a fast planing boat, the only one so short
    // and so wide.
    mesh.hull(&[[0.208, -0.5], [0.208, -0.167], [0.015, 0.5]], 0.05);
    mesh.paint(Material::Hull);
    mesh.bevel([-0.1, -0.375, -0.2], [0.1, -0.146, -0.06], 0.03);
    mesh.paint(Material::Metal);
    for x in [-0.17_f32, 0.17] {
        mesh.body(x, &[[-0.46, 0.03, 0.03, -0.19], [-0.2, 0.03, 0.03, -0.19]], 6);
    }
    mesh.frustum([0.0, -0.26], [-0.06, 0.2], [0.015, 0.01], 6);
    // A team-colored chevron on the foredeck, pointing ahead.
    mesh.paint(Material::Trim);
    mesh.prism(&[[-0.142, -0.042], [0.0, 0.092], [0.0, 0.375]], [-0.2, -0.15], [1.0, 1.0]);
    mesh.prism(&[[0.0, 0.092], [0.142, -0.042], [0.0, 0.375]], [-0.2, -0.15], [1.0, 1.0]);
    mesh.paint(Material::Glow);
    mesh.ball([0.0, -0.26, 0.21], 0.025, 6, 3);
}

pub fn frigate(mesh: &mut MeshBuilder) {
    // Short, with a square stern for its helipad.
    mesh.hull(&side(&[[0.118, -0.5]], [0.118, 0.18], [0.093, 0.41], 2), 0.06);
    mesh.paint(Material::Hull);
    mesh.bevel([-0.07, -0.22, -0.2], [0.07, 0.03, -0.02], 0.03);
    mesh.paint(Material::Trim);
    mesh.bevel([-0.05, -0.06, -0.02], [0.05, 0.03, 0.06], 0.02);
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, -0.015], [0.06, 0.38], [0.016, 0.01], 6);
    mesh.block([-0.06, -0.025, 0.28], [0.06, -0.005, 0.3]);
    // Its anti-air gun, on the deckhouse behind the bridge, and its gun on the foredeck,
    // are a `Shape::ShipAntiAir` and a `Shape::DeckGun` of their own, which turn to aim.
    // A team-colored helipad on the stern.
    mesh.paint(Material::Trim);
    mesh.frustum([0.0, -0.345], [-0.2, -0.19], [0.09, 0.09], 12);
    mesh.paint(Material::Hull);
    mesh.frustum([0.0, -0.345], [-0.19, -0.186], [0.05, 0.05], 12);
}

pub fn destroyer(mesh: &mut MeshBuilder) {
    // Long and lean, with a long raked bow.
    mesh.hull(&side(&[[0.076, -0.5]], [0.076, 0.087], [0.065, 0.348], 2), 0.1);
    mesh.paint(Material::Hull);
    mesh.bevel([-0.055, -0.15, -0.2], [0.055, 0.17, -0.03], 0.025);
    mesh.paint(Material::Trim);
    mesh.bevel([-0.045, 0.06, -0.03], [0.045, 0.16, 0.07], 0.02);
    // Its anti-air gun, on the deckhouse behind the bridge, and its guns fore and aft are
    // a `Shape::ShipAntiAir` and `Shape::DeckGun`s of their own, which turn to aim.
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, 0.11], [0.07, 0.42], [0.015, 0.009], 6);
    mesh.block([-0.06, 0.1, 0.32], [0.06, 0.12, 0.34]);
    // A big raked funnel behind the tower: a fast ship, low and lean.
    mesh.paint(Material::Hull);
    mesh.beam([0.0, -0.1, -0.06], [0.0, -0.17, 0.16], 0.038, 0.05);
    mesh.paint(Material::Metal);
    mesh.beam([0.0, -0.165, 0.15], [0.0, -0.172, 0.17], 0.033, 0.044);
    // A second funnel behind the first. (Its anti-torpedo charges, like every ship's,
    // leave from the hull under the water, and are not modeled.)
    mesh.paint(Material::Hull);
    mesh.beam([0.0, -0.21, -0.08], [0.0, -0.27, 0.11], 0.032, 0.042);
    mesh.paint(Material::Metal);
    mesh.beam([0.0, -0.266, 0.1], [0.0, -0.272, 0.12], 0.028, 0.037);
    // Torpedo tubes either side, behind the tower.
    for x in [-0.058_f32, 0.058] {
        mesh.beam([x, -0.33, -0.17], [x, -0.23, -0.17], 0.013, 0.013);
    }
}

pub fn cruiser(mesh: &mut MeshBuilder) {
    // Widest amidships, where sponsons carry its radar domes out past its sides.
    mesh.hull(&side(&[[0.105, -0.5], [0.125, -0.2]], [0.125, 0.2], [0.09, 0.4], 2), 0.08);
    mesh.paint(Material::Hull);
    mesh.bevel([-0.09, -0.2, -0.2], [0.09, 0.07, 0.0], 0.035);
    // Its anti-air missiles, the SAM launcher's rack on the quarterdeck, and its gun on the
    // bow are a `Shape::ShipSam` and a `Shape::DeckGun` of their own, which turn to aim.
    // Its cruise missiles: cells under dark hatches in a team-colored deck, forward,
    // which they climb out of.
    for (y0, y1, z) in [(0.12_f32, 0.28_f32, -0.16_f32)] {
        mesh.paint(Material::Trim);
        mesh.block([-0.075, y0, z], [0.075, y1, z + 0.03]);
        mesh.paint(Material::Metal);
        for x in [-0.04_f32, 0.0, 0.04] {
            mesh.block(
                [x - 0.014, y0 + 0.02, z + 0.03],
                [x + 0.014, y1 - 0.02, z + 0.035],
            );
            mesh.launcher_mouth([x, (y0 + y1) * 0.5, z + 0.035], 0.03);
        }
    }
    mesh.paint(Material::Trim);
    mesh.bevel([-0.06, -0.06, 0.0], [0.06, 0.05, 0.12], 0.025);
    // Its tactical missile defense: two of the fleet's mount, on the deckhouse aft of the mast.
    for foot in missile_defense_mounts(Shape::Cruiser) {
        mesh.missile_defense_mount(*foot, MISSILE_DEFENSE_WIDTH / 40.0);
    }
    // A tall, square block over the bridge, its radar faces in team colors.
    mesh.paint(Material::Hull);
    mesh.bevel([-0.05, -0.04, 0.12], [0.05, 0.04, 0.24], 0.015);
    mesh.paint(Material::Trim);
    mesh.block([-0.052, 0.035, 0.15], [0.052, 0.042, 0.22]);
    // The sponsons, just under the deck so that it covers them inside the hull, and a big
    // team-colored radar house on each: the fleet's anti-air at a glance, and from above a
    // cross.
    mesh.paint(Material::Hull);
    mesh.block([-0.2, -0.06, -0.26], [0.2, 0.06, -0.21]);
    for x in [-0.175_f32, 0.175] {
        mesh.paint(Material::Metal);
        mesh.frustum([x, 0.0], [-0.21, -0.1], [0.03, 0.025], 6);
        mesh.paint(Material::Trim);
        mesh.bevel([x - 0.07, -0.07, -0.12], [x + 0.07, 0.07, 0.03], 0.04);
    }
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, -0.12], [0.0, 0.4], [0.016, 0.011], 6);
    mesh.paint(Material::Hull);
    mesh.cuboid(
        [Vec3::new(-0.08, -0.14, 0.32), Vec3::new(0.08, -0.14, 0.32), Vec3::new(0.08, -0.11, 0.32), Vec3::new(-0.08, -0.11, 0.32)],
        [Vec3::new(-0.08, -0.11, 0.44), Vec3::new(0.08, -0.11, 0.44), Vec3::new(0.08, -0.08, 0.44), Vec3::new(-0.08, -0.08, 0.44)],
    );
}

pub fn battleship(mesh: &mut MeshBuilder) {
    // Broad, with bulged sides and a faceted bow.
    mesh.hull(&side(&[[0.136, -0.5], [0.163, -0.39]], [0.163, 0.24], [0.152, 0.457], 2), 0.06);
    // A stepped tower amidships, clear of the turrets fore and aft.
    mesh.paint(Material::Hull);
    mesh.bevel([-0.11, -0.22, -0.2], [0.11, 0.02, -0.04], 0.03);
    mesh.bevel([-0.075, -0.17, -0.04], [0.075, 0.0, 0.08], 0.025);
    mesh.paint(Material::Trim);
    mesh.bevel([-0.05, -0.1, 0.08], [0.05, -0.01, 0.18], 0.02);
    mesh.paint(Material::Hull);
    mesh.frustum([0.0, -0.19], [-0.04, 0.12], [0.032, 0.028], 8);
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, -0.06], [0.18, 0.44], [0.014, 0.008], 6);
    mesh.block([-0.06, -0.07, 0.34], [0.06, -0.05, 0.36]);
    // Its anti-air, four of the T1 anti-air gun two each side of the tower, are
    // `Shape::ShipAntiAir`s of their own, which turn to aim.
    // Its tactical missile defense: two of the fleet's mount, on the tower behind the bridge.
    for foot in missile_defense_mounts(Shape::Battleship) {
        mesh.missile_defense_mount(*foot, MISSILE_DEFENSE_WIDTH / 92.0);
    }
    // Its three turrets are `Shape::NavalTurret`s of their own, which turn to aim. The
    // middle one stands on a barbette, to fire over the front one.
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, 0.109], [-0.16, -0.11], [0.085, 0.085], 8);
}

pub fn battlecruiser(mesh: &mut MeshBuilder) {
    // Long and narrow. Its two laser turrets, one on the forecastle and one on the
    // quarterdeck, are `Shape::LaserTurret`s of their own, which turn to aim.
    mesh.hull(&side(&[[0.077, -0.5]], [0.087, 0.14], [0.07, 0.384], 2), 0.0);
    // A great tower raked back, as wide as the hull: low at the stern, high at the bow.
    mesh.paint(Material::Hull);
    mesh.cuboid(
        [Vec3::new(-0.082, -0.24, -0.2), Vec3::new(0.082, -0.24, -0.2), Vec3::new(0.082, 0.08, -0.2), Vec3::new(-0.082, 0.08, -0.2)],
        [Vec3::new(-0.062, -0.19, -0.03), Vec3::new(0.062, -0.19, -0.03), Vec3::new(0.062, 0.05, 0.1), Vec3::new(-0.062, 0.05, 0.1)],
    );
    mesh.paint(Material::Trim);
    mesh.cuboid(
        [Vec3::new(-0.05, -0.05, 0.03), Vec3::new(0.05, -0.05, 0.03), Vec3::new(0.05, 0.03, 0.09), Vec3::new(-0.05, 0.03, 0.09)],
        [Vec3::new(-0.04, -0.04, 0.12), Vec3::new(0.04, -0.04, 0.12), Vec3::new(0.04, 0.02, 0.18), Vec3::new(-0.04, 0.02, 0.18)],
    );
    // Two raked funnels side by side, and a mast.
    for x in [-0.036_f32, 0.036] {
        mesh.paint(Material::Hull);
        mesh.beam([x, -0.2, -0.1], [x, -0.27, 0.1], 0.024, 0.032);
        mesh.paint(Material::Metal);
        mesh.beam([x, -0.266, 0.09], [x, -0.272, 0.11], 0.02, 0.027);
    }
    mesh.frustum([0.0, -0.02], [0.16, 0.44], [0.014, 0.008], 6);
    // Its tactical missile defense: one of the fleet's mount, on a platform behind the bridge.
    mesh.paint(Material::Hull);
    mesh.block([-0.035, -0.15, -0.03], [0.035, -0.07, 0.03]);
    for foot in missile_defense_mounts(Shape::Battlecruiser) {
        mesh.missile_defense_mount(*foot, MISSILE_DEFENSE_WIDTH / 86.0);
    }
    // Its torpedoes: a pair of tubes under a hood on a sponson out from each side
    // amidships. Wide at the waist, where a destroyer is lean from end to end.
    for x in [-0.105_f32, 0.105] {
        mesh.paint(Material::Hull);
        mesh.bevel([x - 0.035, -0.1, -0.3], [x + 0.035, 0.06, -0.17], 0.02);
        mesh.paint(Material::Trim);
        mesh.bevel([x - 0.03, -0.08, -0.17], [x + 0.03, -0.01, -0.135], 0.01);
        mesh.paint(Material::Metal);
        for tube in [-0.014_f32, 0.014] {
            mesh.beam([x + tube, -0.02, -0.152], [x + tube, 0.07, -0.152], 0.01, 0.01);
        }
    }
    // The barbettes its turrets stand on.
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, 27.0 / 86.0], [-0.16, -0.15], [0.085, 0.085], 8);
    mesh.frustum([0.0, -31.0 / 86.0], [-0.2, -0.19], [0.085, 0.085], 8);
}

pub fn submarine(mesh: &mut MeshBuilder) {
    let outline = [[-0.03, -0.5], [0.03, -0.5], [0.08, -0.38], [0.09, 0.24], [0.045, 0.44], [-0.045, 0.44], [-0.09, 0.24], [-0.08, -0.38]];
    mesh.paint(Material::Hull);
    mesh.prism(&outline, [-0.5, -0.32], [0.55, 1.0]);
    mesh.prism(&outline, [-0.32, -0.25], [1.0, 0.7]);
    // A swept, slab-sided sail: its leading edge raked back.
    mesh.paint(Material::Trim);
    mesh.cuboid(
        [Vec3::new(-0.035, 0.02, -0.27), Vec3::new(0.035, 0.02, -0.27), Vec3::new(0.035, 0.2, -0.27), Vec3::new(-0.035, 0.2, -0.27)],
        [Vec3::new(-0.025, 0.02, -0.08), Vec3::new(0.025, 0.02, -0.08), Vec3::new(0.025, 0.11, -0.08), Vec3::new(-0.025, 0.11, -0.08)],
    );
    // The team's stripe down the deck.
    mesh.block([-0.03, -0.36, -0.255], [0.03, 0.36, -0.245]);
    mesh.paint(Material::Hull);
    mesh.block([-0.1, 0.1, -0.13], [0.1, 0.14, -0.115]);
    // Broad diving planes at the bow and the stern: a hunter, slim between its fins,
    // where the missile submarine is a long broad deck.
    mesh.block([-0.18, 0.3, -0.34], [0.18, 0.37, -0.325]);
    mesh.block([-0.15, -0.47, -0.38], [0.15, -0.4, -0.365]);
    mesh.block([-0.008, -0.47, -0.33], [0.008, -0.39, -0.21]);
    // The deck gun, forward of the sail, is a `Shape::DeckGun` of its own, which turns to
    // aim. Its torpedo tubes, out of the bow either side of the stem.
    mesh.paint(Material::Metal);
    for x in [-0.028_f32, 0.028] {
        mesh.body(
            x,
            &[[0.38, 0.016, 0.016, -0.31], [0.47, 0.016, 0.016, -0.31]],
            6,
        );
        mesh.launcher_mouth([x, 0.47, -0.31], 0.016);
    }
}

pub fn missile_submarine(mesh: &mut MeshBuilder) {
    let outline = [[-0.03, -0.5], [0.03, -0.5], [0.076, -0.38], [0.084, 0.28], [0.042, 0.46], [-0.042, 0.46], [-0.084, 0.28], [-0.076, -0.38]];
    mesh.paint(Material::Hull);
    mesh.prism(&outline, [-0.5, -0.3], [0.55, 1.0]);
    mesh.prism(&outline, [-0.3, -0.23], [1.0, 0.75]);
    // A broad missile deck behind the tower, wider than the hull under it, with the
    // team's stripe down each edge.
    let deck = [[-0.13, -0.42], [0.13, -0.42], [0.13, 0.06], [0.09, 0.15], [-0.09, 0.15], [-0.13, 0.06]];
    mesh.prism(&deck, [-0.34, -0.2], [0.85, 1.0]);
    mesh.paint(Material::Trim);
    mesh.cuboid(
        [Vec3::new(-0.036, 0.16, -0.25), Vec3::new(0.036, 0.16, -0.25), Vec3::new(0.036, 0.36, -0.25), Vec3::new(-0.036, 0.36, -0.25)],
        [Vec3::new(-0.026, 0.16, -0.04), Vec3::new(0.026, 0.16, -0.04), Vec3::new(0.026, 0.27, -0.04), Vec3::new(-0.026, 0.27, -0.04)],
    );
    for x in [-0.108_f32, 0.108] {
        mesh.block([x - 0.018, -0.4, -0.2], [x + 0.018, 0.05, -0.192]);
    }
    mesh.paint(Material::Hull);
    mesh.block([-0.095, 0.24, -0.09], [0.095, 0.28, -0.075]);
    mesh.block([-0.008, -0.47, -0.3], [0.008, -0.4, -0.17]);
    // Its nuclear missiles: three great hatches down the middle of the deck, one for each
    // it can keep. Its cruise missiles: two rows of small hatches forward of them.
    for y in [-0.35_f32, -0.23, -0.11] {
        mesh.paint(Material::Metal);
        mesh.block([-0.075, y - 0.05, -0.2], [0.075, y + 0.05, -0.192]);
        mesh.paint(Material::Glow);
        mesh.block([-0.055, y - 0.036, -0.192], [0.055, y + 0.036, -0.186]);
        mesh.launcher_mouth([0.0, y, -0.186], 0.05);
    }
    mesh.paint(Material::Glow);
    mesh.weapon = 1;
    for y in [-0.025_f32, 0.035] {
        for x in [-0.045_f32, 0.045] {
            mesh.block([x - 0.024, y - 0.022, -0.2], [x + 0.024, y + 0.022, -0.19]);
            mesh.launcher_mouth([x, y, -0.19], 0.024);
        }
    }
}

pub fn escort_corvette(mesh: &mut MeshBuilder) {
    // A slim hull with a broad, angular sponson either side under a team-colored cross
    // deck, flared out from the waterline: wide for a small ship, with hard edges where
    // the Survey Directorate's ships are smooth and round.
    mesh.hull(&side(&[[0.087, -0.5]], [0.087, 0.133], [0.06, 0.383], 2), 0.08);
    mesh.paint(Material::Hull);
    for sign in [-1.0_f32, 1.0] {
        let sponson = [[0.06, -0.4], [0.2, -0.36], [0.253, -0.26], [0.253, 0.12], [0.18, 0.233], [0.06, 0.233]].map(|[x, y]| [x * sign, y]);
        let sponson: Vec<[f32; 2]> = if sign < 0.0 { sponson.iter().rev().copied().collect() } else { sponson.to_vec() };
        mesh.prism(&sponson, [-0.34, -0.24], [0.55, 1.0]);
    }
    // Just under the deck, so that the deck covers it inside the middle hull.
    mesh.paint(Material::Trim);
    mesh.block([-0.24, -0.3, -0.25], [0.24, 0.033, -0.205]);
    mesh.paint(Material::Hull);
    mesh.bevel([-0.065, -0.25, -0.2], [0.065, 0.12, 0.0], 0.03);
    mesh.paint(Material::Trim);
    mesh.bevel([-0.05, 0.03, 0.0], [0.05, 0.11, 0.08], 0.02);
    // The shield emitter on a tall mast, over the cross deck.
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, -0.133], [0.0, 0.28], [0.03, 0.022], 8);
    mesh.paint(Material::Glow);
    mesh.frustum([0.0, -0.133], [0.28, 0.42], [0.13, 0.13], 12);
    mesh.frustum([0.0, -0.133], [0.42, 0.5], [0.1, 0.04], 12);
}

pub fn naval_turret(mesh: &mut MeshBuilder) {
    mesh.turret([0.0, 0.0], [0.0, 0.09], 0.095, 2, 0.06, false);
}

/// Drawn as large as its ship (`TurretMount::scale`), where it stands on the deck.
pub fn deck_gun(mesh: &mut MeshBuilder) {
    mesh.turret([0.0, 0.0], [0.0, 0.15], 0.1, 1, 0.17, false);
    // A sighting hood on the drum's roof, so that it reads as a gun house from above.
    mesh.paint(Material::Hull);
    mesh.bevel([-0.05, -0.07, 0.15], [0.05, 0.0, 0.18], 0.012);
}

pub fn ship_anti_air(mesh: &mut MeshBuilder) {
    mesh.anti_air_gun([0.0, 0.0, 0.0], SHIP_MOUNT_SHARE);
}

pub fn ship_sam(mesh: &mut MeshBuilder) {
    mesh.sam_rack([0.0, 0.0, 0.0], SHIP_MOUNT_SHARE);
}

pub fn laser_turret(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Trim);
    mesh.prism(&[[-0.08, -0.06], [0.08, -0.06], [0.08, 0.02], [0.04, 0.07], [-0.04, 0.07], [-0.08, 0.02]], [0.0, 0.065], [1.0, 0.85]);
    mesh.paint(Material::Hull);
    mesh.bevel([-0.045, -0.065, 0.065], [0.045, 0.05, 0.115], 0.015);
    // The emitter: a long rod through cooling ribs, to a lens that glows, and flares as it fires.
    mesh.paint(Material::Metal);
    mesh.beam([0.0, 0.04, 0.09], [0.0, 0.21, 0.09], 0.013, 0.013);
    for y in [0.075_f32, 0.105, 0.135, 0.165] {
        mesh.block([-0.032, y, 0.064], [0.032, y + 0.009, 0.116]);
    }
    mesh.paint(Material::Glow);
    mesh.block([-0.02, LASER_LENS[0] - 0.0125, LASER_LENS[1] - 0.02], [0.02, LASER_LENS[0] + 0.0125, LASER_LENS[1] + 0.02]);
    mesh.flash([0.0, LASER_LENS[0] + 0.0225, LASER_LENS[1]], 0.035);
}
