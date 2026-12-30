//! Its ships and submarines, and what is mounted on them.

use super::super::*;
use super::*;

/// The Survey Directorate's ships are single smooth round hulls (Cody, 2026-12-12: each
/// navy its own shapes and silhouettes; side floats tried and dropped): every edge
/// rounded, bows blunt and round, where a Garrison ship is plated and sharp-edged. The
/// guns stand where the shared ships' do, down the middle.
pub fn frigate(mesh: &mut MeshBuilder) {
    // One round, broad hull, blunt at the bow.
    mesh.survey_hull(&survey_side(0.118, 0.18), 0.06);
    mesh.survey_teardrop(0.075, [-0.27, 0.1], 0.0);
    mesh.survey_mast(-0.05, -0.02, 0.38, 0.05);
    // A gold-foiled helipad on the stern.
    mesh.paint(Material::Panel);
    mesh.frustum([0.0, -0.345], [-0.19, -0.18], [0.085, 0.085], 16);
    mesh.paint(Material::Hull);
    mesh.frustum([0.0, -0.345], [-0.18, -0.176], [0.05, 0.05], 16);
}

pub fn destroyer(mesh: &mut MeshBuilder) {
    // A long, lean round hull.
    mesh.survey_hull(&survey_side(0.076, 0.12), 0.1);
    // One long, low sealed deckhouse instead of funnels, rising to the bridge forward.
    mesh.survey_teardrop(0.058, [-0.32, 0.22], 0.04);
    mesh.survey_mast(0.08, 0.05, 0.42, 0.04);
    mesh.paint(Material::Metal);
    let tubes = 0.058;
    for x in [-tubes, tubes] {
        mesh.beam([x, -0.3, -0.2], [x, -0.2, -0.2], 0.012, 0.012);
    }
}

pub fn cruiser(mesh: &mut MeshBuilder) {
    // A round hull with a round-ended sponson across it amidships, carrying its radar
    // domes past its sides: from above a cross.
    mesh.survey_hull(&survey_side(0.125, 0.18), 0.08);
    let domes = 0.15;
    mesh.paint(Material::Hull);
    mesh.prism(&rounded_outline(0.2, [-0.07, 0.07], 0.06), [-0.3, -0.21], [1.0, 1.0]);
    mesh.survey_teardrop(0.09, [-0.24, 0.11], 0.0);
    // Its cruise missile cells, a flush field of dark hatches in gold foil down the spine.
    for (y0, y1, z) in [(0.12_f32, 0.3_f32, -0.16_f32)] {
        mesh.paint(Material::Panel);
        mesh.prism(&ellipse([0.0, (y0 + y1) * 0.5], [0.08, (y1 - y0) * 0.55], 20), [z, z + 0.012], [1.0, 0.96]);
        mesh.paint(Material::Metal);
        for x in [-0.035_f32, 0.0, 0.035] {
            let long = if x == 0.0 { 0.075 } else { 0.055 };
            mesh.prism(&ellipse([x, (y0 + y1) * 0.5], [0.014, long], 10), [z + 0.012, z + 0.016], [1.0, 1.0]);
            mesh.launcher_mouth([x, (y0 + y1) * 0.5, z + 0.016], 0.03);
        }
    }
    for foot in missile_defense_mounts(Shape::SurveyCruiser) {
        mesh.survey_missile_defense(*foot, MISSILE_DEFENSE_WIDTH / 40.0);
    }
    mesh.survey_teardrop(0.05, [-0.08, 0.08], 0.16);
    for x in [-domes, domes] {
        mesh.paint(Material::Glass);
        mesh.frustum([x, 0.0], [-0.21, -0.12], [0.07, 0.045], 8);
        mesh.frustum([x, 0.0], [-0.12, -0.09], [0.045, 0.0], 8);
    }
    mesh.survey_mast(-0.12, 0.0, 0.4, 0.06);
}

pub fn zenith(mesh: &mut MeshBuilder) {
    // A broad round hull, and amidships, in place of a tower or a row of turrets, one gold ring
    // with its volley's eight cells round it. The deckhouse is well aft, clear of their smoke.
    mesh.survey_hull(&survey_side(0.125, 0.16), 0.3);
    let (ring, cells) = (0.07, 8);
    mesh.paint(Material::Trim);
    mesh.frustum([0.0, ring], [-0.21, -0.165], [0.121, 0.116], 24);
    mesh.paint(Material::Panel);
    mesh.frustum([0.0, ring], [-0.165, -0.157], [0.106, 0.104], 24);
    mesh.paint(Material::Hull);
    mesh.lens([0.0, ring], -0.158, [0.05, 0.05], 0.02);
    for cell in 0..cells {
        let angle = (cell as f32 + 0.5) / cells as f32 * std::f32::consts::TAU;
        let (x, y) = (0.077 * angle.sin(), ring + 0.077 * angle.cos());
        mesh.paint(Material::Metal);
        mesh.frustum([x, y], [-0.158, -0.151], [0.021, 0.019], 8);
        mesh.launcher_mouth([x, y, -0.151], 0.016);
    }
    // Two shallow radar domes forward, one behind the other on the middle.
    mesh.paint(Material::Glass);
    mesh.lens([0.0, 0.27], -0.2, [0.055, 0.055], 0.05);
    mesh.survey_teardrop(0.075, [-0.3, -0.07], 0.0);
    mesh.survey_mast(-0.19, 0.0, 0.3, 0.06);
    for foot in missile_defense_mounts(Shape::SurveyZenith) {
        mesh.survey_missile_defense(*foot, MISSILE_DEFENSE_WIDTH / 84.0);
    }
}

pub fn battleship(mesh: &mut MeshBuilder) {
    // The biggest of them: one long, broad round hull for its three turrets.
    mesh.survey_hull(&survey_side(0.163, 0.22), 0.06);
    // One great sealed citadel amidships, stepped once, clear of the turrets.
    mesh.survey_teardrop(0.12, [-0.25, 0.06], -0.02);
    mesh.survey_teardrop(0.08, [-0.2, 0.03], 0.1);
    for foot in missile_defense_mounts(Shape::SurveyBattleship) {
        mesh.survey_missile_defense(*foot, MISSILE_DEFENSE_WIDTH / 92.0);
    }
    mesh.survey_mast(-0.06, 0.07, 0.46, 0.06);
    // The middle turret's barbette, a lens it stands on to fire over the front one.
    mesh.paint(Material::Hull);
    mesh.frustum([0.0, 0.109], [-0.16, -0.11], [0.095, 0.085], 12);
}

pub fn battlecruiser(mesh: &mut MeshBuilder) {
    // A long, narrow round hull, finer than the battleship's.
    mesh.survey_hull(&survey_side(0.087, 0.16), 0.0);
    // A sealed teardrop tower, swept forward to a point, and no funnels.
    mesh.survey_teardrop(0.082, [-0.27, 0.1], -0.04);
    mesh.survey_teardrop(0.06, [-0.19, 0.08], 0.09);
    mesh.survey_mast(-0.03, 0.08, 0.44, 0.045);
    for foot in missile_defense_mounts(Shape::SurveyBattlecruiser) {
        mesh.survey_missile_defense(*foot, MISSILE_DEFENSE_WIDTH / 86.0);
    }
    // Its torpedo tubes, either side amidships.
    mesh.paint(Material::Metal);
    let tubes = 0.07;
    for x in [-tubes, tubes] {
        for tube in [-0.013_f32, 0.013] {
            mesh.beam([x + tube, -0.08, -0.25], [x + tube, -0.02, -0.25], 0.009, 0.009);
        }
    }
    // The lenses its turrets stand on.
    mesh.paint(Material::Hull);
    mesh.frustum([0.0, 27.0 / 86.0], [-0.17, -0.16], [0.09, 0.085], 12);
    mesh.frustum([0.0, -31.0 / 86.0], [-0.21, -0.2], [0.09, 0.085], 12);
}

/// The Survey Directorate's submarines are flat lens bodies with no sail, blended into
/// manta wings: from above a broad leaf, where the Garrison's are a slim hull with a
/// conning tower.
pub fn submarine(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Hull);
    mesh.pod([0.0, -0.02], [-0.5, -0.25], [0.11, 0.48]);
    for sign in [-1.0_f32, 1.0] {
        let wing = [[0.06, -0.36], [0.22, -0.4], [0.24, -0.3], [0.08, 0.18]].map(|[x, y]| [x * sign, y]);
        mesh.prism(&wing, [-0.4, -0.36], [1.0, 0.85]);
    }
    mesh.paint(Material::Trim);
    mesh.prism(&ellipse([0.0, -0.02], [0.112, 0.475], 20), [-0.37, -0.31], [1.0, 1.0]);
    // A black-glass sensor lens where a sail would be.
    mesh.paint(Material::Glass);
    mesh.lens([0.0, 0.12], -0.27, [0.04, 0.08], 0.03);
    mesh.paint(Material::Glow);
    mesh.block([-0.05, -0.5, -0.4], [0.05, -0.48, -0.36]);
    mesh.paint(Material::Metal);
    for x in [-0.03_f32, 0.03] {
        mesh.launcher_mouth([x, 0.44, -0.34], 0.016);
    }
    mesh.detail(|mesh| {
        // A gold rim to the lens.
        mesh.paint(Material::Panel);
        mesh.prism(&ellipse([0.0, 0.12], [0.05, 0.092], 16), [-0.275, -0.262], [1.0, 1.0]);
    });
}

/// The hunter: longer and slimmer than the attack submarine's leaf, its fins swept back,
/// and its bow one great black-glass sonar dome, the instrument it hunts by.
pub fn fathom(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Hull);
    mesh.pod([0.0, -0.04], [-0.5, -0.26], [0.085, 0.44]);
    for sign in [-1.0_f32, 1.0] {
        let fin = [[0.05, -0.46], [0.2, -0.5], [0.2, -0.42], [0.06, -0.1]].map(|[x, y]| [x * sign, y]);
        mesh.prism(&fin, [-0.41, -0.37], [1.0, 0.8]);
    }
    // Its one team band, round the body behind the dome.
    mesh.paint(Material::Trim);
    mesh.prism(&ellipse([0.0, -0.04], [0.087, 0.436], 20), [-0.37, -0.33], [1.0, 1.0]);
    mesh.paint(Material::Glass);
    mesh.lens([0.0, 0.33], -0.31, [0.07, 0.09], 0.05);
    // A gold-foiled sensor strip down its back.
    mesh.paint(Material::Panel);
    mesh.prism(&rounded_outline(0.025, [-0.34, 0.16], 0.02), [-0.27, -0.262], [1.0, 1.0]);
    mesh.paint(Material::Glow);
    mesh.block([-0.04, -0.5, -0.41], [0.04, -0.48, -0.37]);
    mesh.paint(Material::Metal);
    for x in [-0.045_f32, 0.045] {
        mesh.launcher_mouth([x, 0.26, -0.36], 0.014);
    }
}

pub fn missile_submarine(mesh: &mut MeshBuilder) {
    // Broader, with its missile hatches in a gold-foiled field down its back.
    mesh.paint(Material::Hull);
    mesh.pod([0.0, -0.02], [-0.5, -0.2], [0.13, 0.48]);
    for sign in [-1.0_f32, 1.0] {
        let wing = [[0.07, -0.4], [0.26, -0.44], [0.28, -0.32], [0.1, 0.2]].map(|[x, y]| [x * sign, y]);
        mesh.prism(&wing, [-0.38, -0.34], [1.0, 0.85]);
    }
    mesh.paint(Material::Trim);
    mesh.prism(&ellipse([0.0, -0.02], [0.132, 0.475], 20), [-0.35, -0.29], [1.0, 1.0]);
    mesh.paint(Material::Panel);
    mesh.prism(&rounded_outline(0.1, [-0.41, 0.08], 0.05), [-0.215, -0.205], [1.0, 1.0]);
    mesh.paint(Material::Glass);
    mesh.lens([0.0, 0.22], -0.23, [0.045, 0.09], 0.03);
    for y in [-0.35_f32, -0.23, -0.11] {
        mesh.paint(Material::Metal);
        mesh.block([-0.07, y - 0.045, -0.205], [0.07, y + 0.045, -0.198]);
        mesh.paint(Material::Glow);
        mesh.block([-0.05, y - 0.032, -0.198], [0.05, y + 0.032, -0.192]);
        mesh.launcher_mouth([0.0, y, -0.192], 0.05);
    }
    mesh.paint(Material::Glow);
    mesh.weapon = 1;
    for y in [-0.025_f32, 0.035] {
        for x in [-0.045_f32, 0.045] {
            mesh.block([x - 0.022, y - 0.02, -0.205], [x + 0.022, y + 0.02, -0.196]);
            mesh.launcher_mouth([x, y, -0.196], 0.022);
        }
    }
    mesh.weapon = 0;
    mesh.block([-0.06, -0.5, -0.38], [0.06, -0.48, -0.34]);
}

pub fn escort_corvette(mesh: &mut MeshBuilder) {
    // Compact and almost round: a short, broad oval hull under its dome emitter.
    let outline = ellipse([0.0, -0.02], [0.2, 0.46], 24);
    mesh.paint(Material::Metal);
    mesh.prism(&outline, [-0.5, -0.46], [0.5, 0.6]);
    mesh.paint(Material::Hull);
    for pair in [[-0.46_f32, 0.6_f32], [-0.36, 0.86], [-0.27, 0.97], [-0.22, 1.0], [-0.2, 0.95]].windows(2) {
        mesh.prism(&outline, [pair[0][0], pair[1][0]], [pair[0][1], pair[1][1]]);
    }
    mesh.paint(Material::Trim);
    mesh.prism(&outline, [-0.27, -0.205], [0.985, 1.0]);
    mesh.paint(Material::Panel);
    mesh.prism(&ellipse([0.0, -0.13], [0.14, 0.16], 20), [-0.2, -0.19], [1.0, 1.0]);
    mesh.survey_teardrop(0.065, [-0.27, 0.2], 0.0);
    // The shield emitter: rings of light stacked on a tall mast.
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, -0.133], [0.0, 0.3], [0.03, 0.022], 8);
    mesh.paint(Material::Glow);
    for (z, radius) in [(0.3_f32, 0.13_f32), (0.37, 0.11), (0.44, 0.08)] {
        mesh.frustum([0.0, -0.133], [z, z + 0.035], [radius, radius], 16);
    }
    mesh.ball([0.0, -0.133, 0.48], 0.02, 6, 3);
}

pub fn torpedo_boat(mesh: &mut MeshBuilder) {
    mesh.survey_hull(&[[0.208, -0.5], [0.208, -0.167], [0.015, 0.5]], 0.05);
    mesh.paint(Material::Hull);
    mesh.prism(&rounded_outline(0.1, [-0.38, -0.14], 0.06), [-0.2, -0.08], [1.0, 0.85]);
    mesh.paint(Material::Glass);
    mesh.prism(&rounded_outline(0.07, [-0.3, -0.16], 0.04), [-0.08, -0.04], [1.0, 0.8]);
    mesh.paint(Material::Metal);
    for x in [-0.17_f32, 0.17] {
        mesh.body(x, &[[-0.46, 0.03, 0.03, -0.19], [-0.2, 0.03, 0.03, -0.19]], 6);
    }
    mesh.paint(Material::Panel);
    mesh.prism(&[[-0.1, 0.0], [0.0, 0.1], [0.0, 0.33]], [-0.2, -0.15], [1.0, 1.0]);
    mesh.prism(&[[0.0, 0.1], [0.1, 0.0], [0.0, 0.33]], [-0.2, -0.15], [1.0, 1.0]);
    mesh.survey_mast(-0.26, -0.06, 0.2, 0.03);
}

pub fn naval_turret(mesh: &mut MeshBuilder) {
    mesh.survey_turret([0.0, 0.09], 0.095, 2, 0.06);
}

pub fn deck_gun(mesh: &mut MeshBuilder) {
    mesh.survey_turret([0.0, 0.15], 0.1, 1, 0.17);
}

pub fn ship_anti_air(mesh: &mut MeshBuilder) {
    mesh.sealed(|mesh| mesh.anti_air_gun([0.0, 0.0, 0.0], SHIP_MOUNT_SHARE));
}

pub fn ship_sam(mesh: &mut MeshBuilder) {
    mesh.sealed(|mesh| mesh.sam_rack([0.0, 0.0, 0.0], SHIP_MOUNT_SHARE));
}

pub fn laser_turret(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Hull);
    mesh.frustum([0.0, 0.0], [0.0, 0.065], [0.08, 0.068], 12);
    mesh.paint(Material::Trim);
    mesh.frustum([0.0, 0.0], [0.03, 0.042], [0.0745, 0.072], 12);
    mesh.paint(Material::Hull);
    mesh.prism(&rounded_outline(0.045, [-0.065, 0.05], 0.03), [0.065, 0.115], [1.0, 0.9]);
    mesh.paint(Material::Metal);
    mesh.beam([0.0, 0.04, 0.09], [0.0, 0.21, 0.09], 0.013, 0.013);
    for y in [0.08_f32, 0.12, 0.16] {
        mesh.block([-0.028, y, 0.068], [0.028, y + 0.012, 0.112]);
    }
    mesh.paint(Material::Glow);
    mesh.block([-0.02, LASER_LENS[0] - 0.0125, LASER_LENS[1] - 0.02], [0.02, LASER_LENS[0] + 0.0125, LASER_LENS[1] + 0.02]);
    mesh.flash([0.0, LASER_LENS[0] + 0.0225, LASER_LENS[1]], 0.035);
}
