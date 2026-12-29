//! What it drives and walks: hulls, turrets, legs, and the commander.

use super::super::*;

/// A broad walking figure, the one unit that must never be missed: a team-colored chest
/// with a glowing core, a backpack, shoulder pads, an arm either side with a gun in the
/// right, and a helmet with a glowing visor.
pub fn commander(mesh: &mut MeshBuilder) {
    // A walking keep: two slab shoulders far wider than anything else on legs, a helm sunk
    // between them under a crest, and stacks standing over its back.
    let mirrored = |mesh: &mut MeshBuilder, side: f32, bottom: [[f32; 3]; 4], top: [[f32; 3]; 4]| {
        let across = |corners: [[f32; 3]; 4]| corners.map(|[x, y, z]| Vec3::new(x * side, y, z));
        mesh.cuboid(across(bottom), across(top));
    };
    mesh.paint(Material::Hull);
    mesh.prism(&[[-0.27, -0.17], [0.27, -0.17], [0.3, 0.02], [0.17, 0.23], [-0.17, 0.23], [-0.3, 0.02]], [-0.08, 0.32], [0.62, 1.0]);
    // The reactor in its chest, seen through two slits drawn down to a point.
    mesh.paint(Material::Glow);
    for side in [-1.0_f32, 1.0] {
        mesh.beam([0.11 * side, 0.215, 0.24], [0.025 * side, 0.2, 0.06], 0.02, 0.022);
    }
    for side in [-1.0_f32, 1.0] {
        // Shoulders falling away outward, plated in the team's color.
        mesh.paint(Material::Hull);
        mirrored(mesh, side, [[0.24, -0.21, 0.1], [0.46, -0.19, 0.05], [0.46, 0.12, 0.05], [0.24, 0.17, 0.1]], [[0.2, -0.24, 0.43], [0.5, -0.22, 0.24], [0.5, 0.15, 0.24], [0.2, 0.2, 0.43]]);
        mesh.paint(Material::Trim);
        mirrored(mesh, side, [[0.25, -0.2, 0.385], [0.48, -0.18, 0.24], [0.48, 0.11, 0.24], [0.25, 0.15, 0.385]], [[0.26, -0.185, 0.425], [0.47, -0.165, 0.285], [0.47, 0.095, 0.285], [0.26, 0.135, 0.425]]);
        // A stack behind each, open and lit at the top.
        mesh.paint(Material::Metal);
        mesh.block([0.13 * side - 0.05, -0.33, 0.06], [0.13 * side + 0.05, -0.22, 0.48]);
        mesh.paint(Material::Glow);
        mesh.block([0.13 * side - 0.032, -0.31, 0.478], [0.13 * side + 0.032, -0.24, 0.49]);
        mesh.block([0.13 * side - 0.03, -0.34, 0.12], [0.13 * side + 0.03, -0.325, 0.28]);
        mesh.paint(Material::Metal);
        mesh.beam([0.38 * side, 0.0, 0.1], [0.38 * side, 0.04, -0.02], 0.06, 0.06);
    }
    mesh.paint(Material::Hull);
    mesh.bevel([-0.2, -0.26, 0.0], [0.2, -0.15, 0.36], 0.05);
    // A blunt gauntlet on its left, and on its end the build emitter its beam leaves from.
    mesh.armor([-0.37, 0.1], [-0.12, 0.22], [-0.13, 0.05], 0.03, 0.07, 0.86);
    mesh.paint(Material::Metal);
    mesh.body(-0.37, &[[0.2, 0.055, 0.055, -0.02], [0.3, 0.035, 0.035, -0.02]], 6);
    mesh.paint(Material::Glow);
    mesh.moving(motion::PULSE, [-0.37, 0.32, -0.02], |mesh| mesh.body(-0.37, &[[0.3, 0.028, 0.028, -0.02], [0.34, 0.012, 0.012, -0.02]], 6));
    // A square cannon on its right, braked at the muzzle.
    mesh.paint(Material::Hull);
    mesh.armor([0.385, 0.1], [-0.18, 0.2], [-0.12, 0.09], 0.03, 0.05, 0.86);
    mesh.paint(Material::Metal);
    mesh.moving(motion::RECOIL, [0.385, 0.0, 0.0], |mesh| {
        mesh.beam([0.385, 0.1, 0.0], [0.385, 0.42, 0.0], 0.042, 0.042);
        mesh.beam([0.385, 0.4, 0.0], [0.385, 0.5, 0.0], 0.062, 0.058);
    });
    mesh.flash([0.385, 0.48, 0.0], 0.07);
    // The helm, pushed forward between the shoulders, with a crest from brow to nape.
    mesh.paint(Material::Hull);
    mesh.armor([0.0, 0.11], [-0.06, 0.25], [0.3, 0.42], 0.03, 0.09, 0.7);
    mesh.paint(Material::Glow);
    mesh.block([-0.07, 0.225, 0.335], [0.07, 0.262, 0.365]);
    mesh.paint(Material::Trim);
    mesh.fin(0.0, [-0.17, 0.2], 0.4, [-0.2, 0.06], 0.5, 0.022);
}

/// A pelvis and two legs, each a thigh, a shin, and a foot pointing the way it walks.
pub fn commander_legs(mesh: &mut MeshBuilder) {
    // Two legs like gate towers, planted wide.
    mesh.paint(Material::Metal);
    mesh.bevel([-0.22, -0.12, -0.17], [0.22, 0.1, -0.06], 0.03);
    mesh.paint(Material::Trim);
    mesh.cuboid([[-0.07, 0.1, -0.24], [0.07, 0.1, -0.24], [0.07, 0.13, -0.24], [-0.07, 0.13, -0.24]].map(Vec3::from), [[-0.1, 0.09, -0.06], [0.1, 0.09, -0.06], [0.1, 0.14, -0.06], [-0.1, 0.14, -0.06]].map(Vec3::from));
    for x in [-0.21_f32, 0.21] {
        mesh.moving(motion::SWING, [x, 0.0, -0.12], |mesh| {
            mesh.paint(Material::Metal);
            mesh.beam([x, 0.0, -0.1], [x, 0.05, -0.28], 0.075, 0.075);
            // A greave flaring down over the foot, and a knee plate standing out of it.
            mesh.paint(Material::Hull);
            mesh.prism(&[[x - 0.11, -0.1], [x + 0.11, -0.1], [x + 0.11, 0.08], [x + 0.05, 0.15], [x - 0.05, 0.15], [x - 0.11, 0.08]], [-0.45, -0.23], [1.0, 0.76]);
            mesh.beam([x, 0.09, -0.3], [x, 0.15, -0.19], 0.06, 0.03);
            mesh.armor([x, 0.125], [-0.16, 0.24], [-0.5, -0.42], 0.03, 0.09, 0.84);
        });
    }
}

/// Tracks with fenders either side of a hull with a sloped front, and a team-colored deck.
pub fn engineer_hull(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Metal);
    // Tracks or wheels, crawling as it drives.
    mesh.motion = motion::TREAD;
    for (low, high) in [(-0.46_f32, -0.26_f32), (0.26, 0.46)] {
        mesh.bevel([low, -0.46, -0.5], [high, 0.44, -0.28], 0.04);
    }
    mesh.motion = 0;
    mesh.paint(Material::Hull);
    for (low, high) in [(-0.48_f32, -0.24_f32), (0.24, 0.48)] {
        mesh.block([low, -0.46, -0.28], [high, 0.44, -0.25]);
    }
    mesh.cuboid(
        [Vec3::new(-0.27, -0.42, -0.46), Vec3::new(0.27, -0.42, -0.46), Vec3::new(0.27, 0.42, -0.46), Vec3::new(-0.27, 0.42, -0.46)],
        [Vec3::new(-0.27, -0.42, -0.18), Vec3::new(0.27, -0.42, -0.18), Vec3::new(0.27, 0.2, -0.18), Vec3::new(-0.27, 0.2, -0.18)],
    );
    mesh.paint(Material::Trim);
    mesh.bevel([-0.23, -0.42, -0.18], [0.23, -0.12, -0.13], 0.02);
}

/// A team-colored turntable carrying a jointed arm, with a tool at its end that glows at work.
pub fn engineer(mesh: &mut MeshBuilder) {
    mesh.engineer_arms(1);
}

/// A narrow two-legged walker, with a gun in its weapons bay and its fabrication bay raised.
pub fn bot(mesh: &mut MeshBuilder) {
    mesh.bevel([-0.22, -0.18, -0.02], [0.22, 0.18, 0.36], 0.05);
    mesh.paint(Material::Hull);
    mesh.bevel([-0.2, -0.18, 0.36], [0.2, -0.02, 0.4], 0.02);
    mesh.bevel([-0.36, -0.14, 0.18], [-0.22, 0.12, 0.4], 0.04);
    mesh.bevel([0.22, -0.14, 0.18], [0.36, 0.12, 0.4], 0.04);
    mesh.beam([-0.3, 0.0, 0.2], [-0.3, 0.28, 0.12], 0.05, 0.05);
    mesh.beam([0.3, -0.02, 0.2], [0.3, 0.2, 0.18], 0.06, 0.06);
    mesh.paint(Material::Metal);
    mesh.moving(motion::RECOIL, [0.3, 0.18, 0.18], |mesh| mesh.beam([0.3, 0.18, 0.18], [0.3, 0.5, 0.18], 0.045, 0.045));
    mesh.flash([0.3, 0.47, 0.18], 0.05);
    mesh.paint(Material::Hull);
    mesh.bevel([-0.1, -0.08, 0.36], [0.1, 0.1, 0.5], 0.03);
    mesh.paint(Material::Glow);
    mesh.block([-0.07, 0.1, 0.41], [0.07, 0.12, 0.45]);
}

/// Two legs, each a thigh, a shin, and a foot.
pub fn bot_legs(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Metal);
    mesh.block([-0.17, -0.08, -0.08], [0.17, 0.08, -0.02]);
    for x in [-0.2_f32, 0.2] {
        mesh.moving(motion::SWING, [x, 0.0, -0.05], |mesh| {
            mesh.paint(Material::Metal);
            mesh.beam([x, 0.0, -0.05], [x, 0.05, -0.27], 0.06, 0.055);
            mesh.beam([x, 0.05, -0.27], [x, -0.02, -0.44], 0.05, 0.045);
            mesh.paint(Material::Hull);
            mesh.bevel([x - 0.07, -0.08, -0.5], [x + 0.07, 0.14, -0.43], 0.02);
        });
    }
}

/// Splayed legs and broad toe plates carry the heavy walker's shoulder guns.
pub fn heavy_walker_legs(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Metal);
    mesh.bevel([-0.23, -0.10, -0.10], [0.23, 0.10, 0.02], 0.03);
    for side in [-1.0_f32, 1.0] {
        let hip = [side * 0.18, 0.0, -0.05];
        let knee = [side * 0.34, 0.15, -0.25];
        let ankle = [side * 0.36, -0.07, -0.43];
        mesh.moving(motion::SWING, hip, |mesh| {
            mesh.paint(Material::Hull);
            mesh.beam(hip, knee, 0.094, 0.075);
            mesh.paint(Material::Metal);
            mesh.beam(knee, ankle, 0.069, 0.058);
            mesh.paint(Material::Trim);
            mesh.bevel([knee[0] - 0.083, 0.09, -0.30], [knee[0] + 0.083, 0.22, -0.20], 0.026);
            mesh.paint(Material::Hull);
            mesh.bevel([ankle[0] - 0.11, -0.17, -0.50], [ankle[0] + 0.11, 0.24, -0.41], 0.043);
        });
    }
}

/// A hull with a sloped front and an engine grille, between tracks under fenders.
pub fn tank_hull(mesh: &mut MeshBuilder) {
    // Separate track pods stay visible either side of the round, swivelling turret.
    for side in [-1.0_f32, 1.0] {
        let x = side * 0.295;
        mesh.paint(Material::Metal);
        mesh.moving(motion::TREAD, [0.0; 3], |mesh| mesh.bevel([x - 0.088, -0.49, -0.50], [x + 0.088, 0.39, -0.27], 0.057));
        mesh.paint(Material::Hull);
        mesh.armor([x, 0.095], [-0.43, 0.29], [-0.29, -0.17], 0.04, 0.1, 0.9);
        mesh.paint(Material::Trim);
        mesh.armor([x, 0.085], [0.15, 0.27], [-0.18, -0.15], 0.0, 0.07, 0.92);
    }
    // The body, a faceted wedge: flat sloped sides and a long glacis to a blunt nose.
    mesh.paint(Material::Hull);
    mesh.armor([0.0, 0.234], [-0.47, 0.36], [-0.44, -0.27], 0.07, 0.2, 1.0);
    mesh.armor([0.0, 0.234], [-0.47, 0.36], [-0.27, -0.1], 0.07, 0.2, 0.7);
    mesh.paint(Material::Metal);
    for y in [-0.42_f32, -0.35, -0.28] {
        mesh.block([-0.11, y - 0.022, -0.1], [0.11, y + 0.022, -0.085]);
    }
}

/// A team-colored turret with a sloped front, a mantlet, a long gun with a muzzle brake,
/// and a hatch.
pub fn tank(mesh: &mut MeshBuilder) {
    // A plated, six-sided gun house in team colors, its faces sloped in and its front
    // drawn to a blunt point: short from above, where the heavy tank's is a long wedge.
    mesh.prism(&[[-0.2, -0.22], [0.2, -0.22], [0.23, 0.0], [0.12, 0.15], [-0.12, 0.15], [-0.23, 0.0]], [-0.1, 0.12], [1.0, 0.72]);
    mesh.paint(Material::Metal);
    mesh.block([-0.07, 0.13, -0.04], [0.07, 0.19, 0.07]);
    mesh.moving(motion::RECOIL, [0.0, 0.16, 0.015], |mesh| {
        mesh.body(0.0, &[[0.17, 0.034, 0.034, 0.015], [0.43, 0.03, 0.03, 0.015]], 6);
        mesh.body(0.0, &[[0.43, 0.046, 0.046, 0.015], [0.49, 0.046, 0.046, 0.015]], 6);
    });
    mesh.flash([0.0, 0.47, 0.015], 0.06);
    mesh.paint(Material::Hull);
    mesh.frustum([0.07, -0.13], [0.11, 0.16], [0.05, 0.045], 6);
}

pub fn heavy_tank_hull(mesh: &mut MeshBuilder) {
    // A wide slab, wider than it is long: tracks out to the edges, under skirts.
    mesh.paint(Material::Metal);
    // Tracks or wheels, crawling as it drives.
    mesh.motion = motion::TREAD;
    for (low, high) in [(-0.47_f32, -0.31_f32), (0.31, 0.47)] {
        mesh.bevel([low, -0.46, -0.5], [high, 0.3, -0.26], 0.05);
    }
    // Armored skirts over the upper run of the tracks, team-colored along their length:
    // the heavy tank's mark from above.
    mesh.motion = 0;
    mesh.paint(Material::Hull);
    for x in [-0.39_f32, 0.39] {
        mesh.armor([x, 0.1], [-0.44, 0.28], [-0.38, -0.2], 0.06, 0.16, 0.88);
    }
    mesh.paint(Material::Trim);
    for x in [-0.395_f32, 0.395] {
        mesh.armor([x, 0.085], [-0.42, 0.26], [-0.2, -0.17], 0.04, 0.09, 1.0);
    }
    // The body, faceted: flat sloped sides and a long glacis to a blunt nose.
    mesh.paint(Material::Hull);
    mesh.armor([0.0, 0.31], [-0.44, 0.32], [-0.46, -0.26], 0.08, 0.2, 1.0);
    mesh.armor([0.0, 0.31], [-0.44, 0.32], [-0.26, -0.06], 0.08, 0.2, 0.68);
    // Engine grilles on the back deck.
    mesh.paint(Material::Panel);
    for y in [-0.39_f32, -0.31, -0.23] {
        mesh.block([-0.2, y - 0.025, -0.06], [0.2, y + 0.025, -0.05]);
    }
}

pub fn heavy_tank(mesh: &mut MeshBuilder) {
    // A wide wedge, sharp in front and long behind, over the gun's mantlet.
    mesh.paint(Material::Hull);
    mesh.prism(&[[-0.24, -0.42], [0.24, -0.42], [0.3, -0.12], [0.3, 0.02], [0.14, 0.18], [-0.14, 0.18], [-0.3, 0.02], [-0.3, -0.12]], [-0.06, 0.16], [1.0, 0.85]);
    mesh.paint(Material::Metal);
    mesh.block([-0.1, 0.13, -0.02], [0.1, 0.2, 0.11]);
    mesh.moving(motion::RECOIL, [0.0, 0.18, 0.045], |mesh| {
        mesh.body(0.0, &[[0.18, 0.046, 0.046, 0.045], [0.44, 0.038, 0.038, 0.045]], 6);
        mesh.body(0.0, &[[0.43, 0.058, 0.058, 0.045], [0.5, 0.058, 0.058, 0.045]], 6);
    });
    mesh.flash([0.0, 0.46, 0.045], 0.07);
    // A commander's cupola, a vision slit, and a stowage rack at the end of the bustle.
    mesh.paint(Material::Hull);
    mesh.frustum([0.1, -0.16], [0.14, 0.22], [0.07, 0.06], 8);
    mesh.paint(Material::Glass);
    mesh.block([-0.16, 0.12, 0.07], [-0.06, 0.135, 0.1]);
    mesh.paint(Material::Panel);
    mesh.block([-0.2, -0.47, -0.02], [0.2, -0.41, 0.1]);
}

pub fn mallet_hull(mesh: &mut MeshBuilder) {
    // A block: hardly longer than it is wide, on short, deep tracks behind flat plates, with a ram
    // across its front.
    for side in [-1.0_f32, 1.0] {
        mesh.paint(Material::Metal);
        mesh.moving(motion::TREAD, [0.0; 3], |mesh| mesh.bevel([side * 0.325 - 0.105, -0.5, -0.5], [side * 0.325 + 0.105, 0.44, -0.24], 0.06));
        mesh.paint(Material::Hull);
        mesh.bevel([side * 0.335 - 0.1, -0.46, -0.38], [side * 0.335 + 0.1, 0.38, -0.17], 0.03);
        mesh.paint(Material::Trim);
        mesh.block([side * 0.345 - 0.07, -0.42, -0.17], [side * 0.345 + 0.07, 0.34, -0.15]);
    }
    mesh.paint(Material::Hull);
    mesh.bevel([-0.24, -0.49, -0.44], [0.24, 0.4, -0.14], 0.05);
    mesh.bevel([-0.42, 0.38, -0.44], [0.42, 0.5, -0.24], 0.04);
    mesh.paint(Material::Panel);
    for y in [-0.41_f32, -0.35] {
        mesh.block([-0.2, y - 0.018, -0.14], [0.2, y + 0.018, -0.125]);
    }
}

pub fn mallet(mesh: &mut MeshBuilder) {
    // A square house of flat plates, bolted together, and one short barrel half as wide as it.
    mesh.paint(Material::Hull);
    mesh.bevel([-0.27, -0.33, -0.13], [0.27, 0.14, 0.17], 0.05);
    mesh.paint(Material::Trim);
    for side in [-1.0_f32, 1.0] {
        mesh.bevel([side * 0.285 - 0.03, -0.27, -0.1], [side * 0.285 + 0.03, 0.09, 0.12], 0.02);
    }
    mesh.block([-0.19, -0.27, 0.17], [0.19, -0.09, 0.185]);
    mesh.paint(Material::Metal);
    mesh.bevel([-0.16, 0.1, -0.09], [0.16, 0.2, 0.16], 0.03);
    mesh.moving(motion::RECOIL, [0.0, 0.16, 0.035], |mesh| {
        mesh.body(0.0, &[[0.16, 0.1, 0.1, 0.035], [0.38, 0.09, 0.09, 0.035]], 8);
        mesh.body(0.0, &[[0.37, 0.125, 0.125, 0.035], [0.49, 0.125, 0.125, 0.035]], 8);
        mesh.paint(Material::Panel);
        mesh.body(0.0, &[[0.48, 0.085, 0.085, 0.035], [0.5, 0.085, 0.085, 0.035]], 8);
    });
    mesh.flash([0.0, 0.48, 0.035], 0.14);
    mesh.paint(Material::Hull);
    mesh.frustum([0.13, -0.01], [0.16, 0.22], [0.06, 0.05], 6);
}

pub fn hover_hull(mesh: &mut MeshBuilder) {
    // A rounded oval: a rectangle with deep round corners, the only vehicle without
    // corners.
    let (half_width, corner) = (0.346_f32, 0.2_f32);
    let mut outline = Vec::new();
    for (cx, cy, from) in [(half_width - corner, 0.5 - corner, 0.0_f32), (corner - half_width, 0.5 - corner, 90.0), (corner - half_width, corner - 0.5, 180.0), (half_width - corner, corner - 0.5, 270.0)] {
        for step in 0..=4 {
            let angle = (from + step as f32 * 22.5).to_radians();
            outline.push([cx + angle.cos() * corner, cy + angle.sin() * corner]);
        }
    }
    mesh.paint(Material::Metal);
    mesh.prism(&outline, [-0.5, -0.36], [0.92, 1.0]);
    mesh.paint(Material::Hull);
    mesh.prism(&outline, [-0.36, -0.1], [0.9, 0.8]);
    // Two big fan ducts in the team's colors at the stern.
    for x in [-0.15_f32, 0.15] {
        mesh.paint(Material::Metal);
        mesh.beam([x, -0.28, -0.1], [x, -0.34, 0.0], 0.02, 0.02);
        mesh.paint(Material::Trim);
        mesh.body(x, &[[-0.47, 0.13, 0.13, -0.02], [-0.34, 0.13, 0.13, -0.02]], 10);
        mesh.paint(Material::Panel);
        mesh.body(x, &[[-0.485, 0.095, 0.095, -0.02], [-0.465, 0.095, 0.095, -0.02]], 10);
    }
}

pub fn wheeled_hull(mesh: &mut MeshBuilder) {
    // Long and narrow, twice as long as it is wide, on six wheels.
    mesh.paint(Material::Metal);
    // Tracks or wheels, crawling as it drives.
    mesh.motion = motion::TREAD;
    for x in [-0.19_f32, 0.19] {
        for y in [-0.36_f32, -0.17, 0.32] {
            mesh.bevel([x - 0.045, y - 0.075, -0.5], [x + 0.045, y + 0.075, -0.32], 0.02);
        }
    }
    // Fenders over the wheels.
    mesh.motion = 0;
    mesh.paint(Material::Hull);
    for x in [-0.19_f32, 0.19] {
        for y in [-0.265_f32, 0.32] {
            let reach = if y < 0.0 { 0.19 } else { 0.09 };
            mesh.block([x - 0.05, y - reach, -0.32], [x + 0.05, y + reach, -0.29]);
        }
    }
    mesh.paint(Material::Hull);
    mesh.armor([0.0, 0.15], [-0.48, 0.48], [-0.44, -0.28], 0.04, 0.1, 0.95);
    mesh.armor([0.0, 0.14], [-0.48, 0.22], [-0.28, -0.22], 0.04, 0.0, 0.94);
    // The cab in front, a faceted wedge with its windscreen, and a pedestal on the bed for
    // what it carries.
    mesh.armor([0.0, 0.14], [0.24, 0.46], [-0.28, -0.06], 0.03, 0.12, 0.74);
    mesh.paint(Material::Trim);
    mesh.block([-0.1, 0.27, -0.06], [0.1, 0.43, -0.045]);
    mesh.paint(Material::Glass);
    mesh.block([-0.11, 0.46, -0.18], [0.11, 0.475, -0.1]);
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, -0.08], [-0.22, -0.16], [0.09, 0.08], 8);
}

pub fn heavy_artillery(mesh: &mut MeshBuilder) {
    // A sloped casemate in armor, with a team-colored roof, and a very long barrel.
    mesh.paint(Material::Hull);
    mesh.bevel([-0.17, -0.42, -0.16], [0.17, 0.1, 0.06], 0.04);
    mesh.paint(Material::Trim);
    mesh.block([-0.13, -0.38, 0.06], [0.13, 0.02, 0.075]);
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, 0.06], [-0.08, 0.04], [0.08, 0.07], 8);
    mesh.moving(motion::RECOIL, [0.0, 0.0, -0.02], |mesh| {
        mesh.beam([0.0, 0.0, -0.02], [0.0, 0.48, 0.16], 0.055, 0.055);
        for x in [-0.055_f32, 0.055] {
            mesh.beam([x, 0.04, 0.04], [x, 0.22, 0.1], 0.025, 0.025);
        }
    });
    mesh.flash([0.0, 0.48, 0.16], 0.07);
}

pub fn missile_rack(mesh: &mut MeshBuilder) {
    // A long, low box of missile tubes along the bed, in the team's colors, tilted up a
    // little to fire, with the tubes' caps at its front end.
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, -0.1], [-0.27, -0.22], [0.08, 0.07], 6);
    mesh.paint(Material::Trim);
    let (back, front) = ([0.0, -0.4, -0.18], [0.0, 0.2, -0.08]);
    mesh.beam(back, front, 0.09, 0.07);
    let along = (Vec3::from(front) - Vec3::from(back)).normalize();
    let up = Vec3::X.cross(along).normalize();
    mesh.paint(Material::Panel);
    for x in [-0.05_f32, 0.0, 0.05] {
        for lift in [-0.035_f32, 0.035] {
            let cap = Vec3::from(front) + Vec3::X * x + up * lift;
            mesh.beam(cap.to_array(), (cap + along * 0.02).to_array(), 0.02, 0.025);
            mesh.launcher_mouth((cap + along * 0.02).to_array(), 0.025);
        }
    }
    mesh.paint(Material::Metal);
    for y in [-0.3_f32, -0.15, 0.0] {
        let at = Vec3::from(back).lerp(Vec3::from(front), (y + 0.4) / 0.6);
        mesh.block([-0.095, at.y - 0.015, at.z + 0.06], [0.095, at.y + 0.015, at.z + 0.075]);
    }
}

/// A narrow tracked carriage with spades at the back, to brace against the recoil.
pub fn artillery_hull(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Metal);
    // Tracks or wheels, crawling as it drives.
    mesh.motion = motion::TREAD;
    for (low, high) in [(-0.21_f32, -0.13_f32), (0.13, 0.21)] {
        mesh.bevel([low, -0.3, -0.5], [high, 0.12, -0.3], 0.03);
    }
    mesh.motion = 0;
    mesh.paint(Material::Hull);
    for (low, high) in [(-0.227_f32, -0.12_f32), (0.12, 0.227)] {
        mesh.block([low, -0.32, -0.3], [high, 0.14, -0.27]);
    }
    mesh.armor([0.0, 0.14], [-0.44, 0.12], [-0.46, -0.22], 0.05, 0.12, 0.8);
    // A team-colored ammunition locker on the back deck.
    mesh.paint(Material::Trim);
    mesh.armor([0.0, 0.11], [-0.42, -0.28], [-0.24, -0.17], 0.03, 0.0, 0.85);
    mesh.paint(Material::Metal);
    for x in [-0.1_f32, 0.1] {
        mesh.beam([x, -0.4, -0.3], [x * 1.4, -0.465, -0.44], 0.03, 0.02);
    }
}

/// A team-colored gun shield over a cradle, and a long barrel reaching far ahead, with
/// its recoil cylinder above it.
pub fn artillery(mesh: &mut MeshBuilder) {
    mesh.bevel([-0.15, -0.14, -0.22], [0.15, 0.02, 0.04], 0.03);
    mesh.paint(Material::Hull);
    mesh.bevel([-0.08, -0.36, -0.22], [0.08, -0.12, -0.06], 0.03);
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, -0.18], [-0.06, 0.02], [0.06, 0.055], 8);
    mesh.moving(motion::RECOIL, [0.0, -0.2, -0.06], |mesh| {
        mesh.beam([0.0, -0.2, -0.06], [0.0, 0.47, 0.14], 0.04, 0.04);
        mesh.beam([0.0, -0.1, 0.0], [0.0, 0.14, 0.07], 0.022, 0.022);
    });
    mesh.flash([0.0, 0.47, 0.14], 0.06);
    // A wide gun shield across the barrel, leaning back.
    mesh.paint(Material::Hull);
    mesh.cuboid(
        [Vec3::new(-0.25, 0.02, -0.2), Vec3::new(0.25, 0.02, -0.2), Vec3::new(0.25, 0.06, -0.2), Vec3::new(-0.25, 0.06, -0.2)],
        [Vec3::new(-0.22, -0.01, 0.06), Vec3::new(0.22, -0.01, 0.06), Vec3::new(0.22, 0.03, 0.06), Vec3::new(-0.22, 0.03, 0.06)],
    );
}

/// The Garrison's siege T4 (data/experimentals.toml): a plated gun platform on four
/// track units, two a side, fore and aft, under faceted skirts, wider than it is long,
/// its deck a field of barbettes for six huge howitzers (`Shape::RampartGun`), with
/// stowed siege jacks at its corners, a ram across its nose and its engines aft.
pub fn rampart_hull(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Metal);
    mesh.motion = motion::TREAD;
    for x in [-0.37_f32, 0.37] {
        for y in [[-0.47_f32, -0.04_f32], [0.04, 0.46]] {
            mesh.bevel([x - 0.085, y[0], -0.5], [x + 0.085, y[1], -0.37], 0.035);
        }
    }
    mesh.motion = 0;
    for x in [-0.37_f32, 0.37] {
        let out = x.signum();
        for y in [[-0.49_f32, -0.03_f32], [0.03, 0.48]] {
            mesh.paint(Material::Hull);
            mesh.armor([x, 0.1], y, [-0.4, -0.33], 0.04, 0.07, 0.88);
            // The team's stripe down each skirt.
            mesh.paint(Material::Trim);
            mesh.block([x + out * 0.097 - 0.007, y[0] + 0.05, -0.395], [x + out * 0.097 + 0.007, y[1] - 0.08, -0.34]);
            // Road wheels showing under the skirt.
            mesh.paint(Material::Metal);
            for step in 0..3 {
                let along = y[0] + 0.08 + (y[1] - y[0] - 0.16) * step as f32 / 2.0;
                mesh.frustum([x + out * 0.088, along], [-0.47, -0.44], [0.04, 0.04], 6);
            }
        }
    }
    // A low hull between the tracks, and a broad deck over them with its corners cut.
    mesh.paint(Material::Hull);
    mesh.prism(&[[-0.27, -0.47], [0.27, -0.47], [0.29, -0.4], [0.29, 0.36], [0.2, 0.46], [-0.2, 0.46], [-0.29, 0.36], [-0.29, -0.4]], [-0.46, -0.33], [0.9, 1.0]);
    mesh.prism(&[[-0.4, -0.45], [0.4, -0.45], [0.47, -0.38], [0.47, 0.3], [0.36, 0.43], [-0.36, 0.43], [-0.47, 0.3], [-0.47, -0.38]], [-0.33, -0.25], [1.0, 0.97]);
    // A sloped glacis from the deck down to the nose.
    mesh.paint(Material::Hull);
    mesh.cuboid(
        [Vec3::new(-0.3, 0.36, -0.46), Vec3::new(0.3, 0.36, -0.46), Vec3::new(0.3, 0.47, -0.42), Vec3::new(-0.3, 0.47, -0.42)],
        [Vec3::new(-0.3, 0.36, -0.28), Vec3::new(0.3, 0.36, -0.28), Vec3::new(0.3, 0.43, -0.3), Vec3::new(-0.3, 0.43, -0.3)],
    );
    // Its ram: a wedge of bare steel across the nose.
    mesh.paint(Material::Metal);
    mesh.prism(&[[-0.3, 0.41], [0.3, 0.41], [0.24, 0.5], [-0.24, 0.5]], [-0.49, -0.37], [1.0, 0.9]);
    // Hazard chevrons in the team's color on the front corners, and a band round the deck.
    mesh.paint(Material::Trim);
    for side in [-1.0_f32, 1.0] {
        mesh.prism(&[[side * 0.36, 0.43], [side * 0.47, 0.3], [side * 0.44, 0.28], [side * 0.34, 0.4]], [-0.25, -0.243], [1.0, 1.0]);
    }
    mesh.prism(&[[-0.39, -0.452], [0.39, -0.452], [0.39, -0.44], [-0.39, -0.44]], [-0.3, -0.26], [1.0, 1.0]);
    // Armor plates in the team's color bolted over the deck, between the barbettes.
    mesh.paint(Material::Trim);
    for [x, y] in [[-0.41_f32, 0.13], [0.41, 0.13], [-0.41, -0.17], [0.41, -0.17], [0.0, 0.33], [0.0, -0.34]] {
        mesh.block([x - 0.05, y - 0.06, -0.25], [x + 0.05, y + 0.06, -0.235]);
    }
    // The barbettes its guns turn on: the rear pair raised to fire over the middle.
    mesh.paint(Material::Metal);
    for [x, y, top] in [[-0.24_f32, 0.27, -0.21], [0.24, 0.27, -0.21], [-0.33, -0.02, -0.21], [0.33, -0.02, -0.21], [-0.24, -0.3, -0.17], [0.24, -0.3, -0.17]] {
        mesh.frustum([x, y], [-0.25, top], [0.085, 0.08], 10);
    }
    // Vision slits and lamps in the nose.
    mesh.paint(Material::Glass);
    mesh.block([-0.22, 0.425, -0.31], [0.22, 0.436, -0.28]);
    mesh.paint(Material::Glow);
    for x in [-0.27_f32, 0.27] {
        mesh.block([x - 0.025, 0.43, -0.36], [x + 0.025, 0.445, -0.34]);
    }
    // The engine deck aft: grilles, and four exhausts glowing from the heat.
    mesh.paint(Material::Panel);
    for x in [-0.16_f32, -0.05, 0.05, 0.16] {
        mesh.block([x - 0.04, -0.44, -0.25], [x + 0.04, -0.38, -0.235]);
    }
    mesh.paint(Material::Glow);
    for x in [-0.33_f32, -0.25, 0.25, 0.33] {
        mesh.block([x - 0.025, -0.462, -0.31], [x + 0.025, -0.45, -0.27]);
    }
    // Siege jacks stowed up at the corners, their pads ready to drop.
    for [x, y] in [[-1.0_f32, 1.0], [1.0, 1.0], [-1.0, -1.0], [1.0, -1.0]] {
        mesh.paint(Material::Metal);
        mesh.beam([x * 0.4, y * 0.36, -0.27], [x * 0.47, y * 0.43, -0.42], 0.018, 0.018);
        mesh.paint(Material::Hull);
        mesh.block([x * 0.47 - 0.03, y * 0.43 - 0.03, -0.46], [x * 0.47 + 0.03, y * 0.43 + 0.03, -0.42]);
    }
}

/// Rampart's command citadel, turning to its target: a stepped, plated tower with a
/// bridge slit, the team's color on its roof, a rangefinder as wide as the tower across
/// its crown, a radar dish and aerials.
pub fn rampart_citadel(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Hull);
    mesh.prism(&[[-0.12, -0.22], [0.12, -0.22], [0.16, -0.17], [0.16, 0.09], [0.1, 0.17], [-0.1, 0.17], [-0.16, 0.09], [-0.16, -0.17]], [-0.25, -0.1], [1.0, 0.88]);
    mesh.bevel([-0.11, -0.18, -0.1], [0.11, 0.1, 0.0], 0.03);
    mesh.paint(Material::Trim);
    mesh.block([-0.09, -0.16, 0.0], [0.09, 0.06, 0.012]);
    mesh.paint(Material::Hull);
    mesh.bevel([-0.07, -0.08, 0.012], [0.07, 0.1, 0.09], 0.02);
    mesh.paint(Material::Glass);
    mesh.block([-0.085, 0.148, -0.08], [0.085, 0.17, -0.05]);
    mesh.block([-0.062, 0.098, 0.04], [0.062, 0.106, 0.07]);
    // Armored vision blocks down its flanks.
    mesh.paint(Material::Metal);
    for side in [-1.0_f32, 1.0] {
        for y in [-0.12_f32, -0.03, 0.06] {
            mesh.block([side * 0.16 - 0.012, y - 0.02, -0.2], [side * 0.16 + 0.012, y + 0.02, -0.16]);
        }
    }
    // The rangefinder: a long arm across the crown, a lens at each end.
    mesh.paint(Material::Metal);
    mesh.beam([-0.25, 0.02, 0.105], [0.25, 0.02, 0.105], 0.016, 0.016);
    for x in [-0.25_f32, 0.25] {
        mesh.paint(Material::Hull);
        mesh.bevel([x - 0.028, -0.012, 0.083], [x + 0.028, 0.052, 0.13], 0.01);
        mesh.paint(Material::Glass);
        mesh.block([x - 0.018, 0.052, 0.094], [x + 0.018, 0.058, 0.118]);
    }
    mesh.paint(Material::Hull);
    mesh.frustum([0.0, 0.02], [0.09, 0.12], [0.04, 0.034], 8);
    // A radar dish on a short mast aft, and two aerials.
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, -0.13], [0.0, 0.18], [0.014, 0.009], 6);
    mesh.paint(Material::Hull);
    mesh.cuboid(
        [Vec3::new(-0.08, -0.14, 0.15), Vec3::new(0.08, -0.14, 0.15), Vec3::new(0.08, -0.12, 0.15), Vec3::new(-0.08, -0.12, 0.15)],
        [Vec3::new(-0.08, -0.12, 0.23), Vec3::new(0.08, -0.12, 0.23), Vec3::new(0.08, -0.1, 0.23), Vec3::new(-0.08, -0.1, 0.23)],
    );
    mesh.paint(Material::Metal);
    for x in [-0.08_f32, 0.08] {
        mesh.beam([x, -0.17, 0.0], [x, -0.18, 0.27], 0.005, 0.005);
    }
}

/// A huge howitzer in an angular house, as wide as a heavy tank: a sloped face, the team's
/// color on its roof, a sighting cupola, and one long barrel as thick as a tank's turret under
/// a recoil cylinder, with a heavy muzzle brake, raised to lob, which kicks back as it fires.
pub fn rampart_gun(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, -0.01], [0.0, 0.022], [0.076, 0.072], 10);
    mesh.paint(Material::Hull);
    let house = [[-0.065, -0.095], [0.065, -0.095], [0.08, -0.06], [0.08, 0.035], [0.05, 0.075], [-0.05, 0.075], [-0.08, 0.035], [-0.08, -0.06]];
    mesh.prism(&house, [0.02, 0.04], [1.0, 1.0]);
    mesh.paint(Material::Trim);
    mesh.prism(&house, [0.04, 0.085], [1.0, 0.82]);
    mesh.prism(&house.map(|[x, y]| [x * 0.8, y * 0.8 - 0.005]), [0.085, 0.093], [1.0, 0.95]);
    mesh.paint(Material::Metal);
    mesh.bevel([-0.062, -0.075, 0.093], [-0.028, -0.04, 0.115], 0.008);
    mesh.paint(Material::Glass);
    mesh.block([-0.058, -0.04, 0.1], [-0.032, -0.036, 0.11]);
    // Stowage boxes on the house's flanks.
    mesh.paint(Material::Panel);
    for x in [-0.083_f32, 0.083] {
        mesh.block([x - 0.006, -0.07, 0.035], [x + 0.006, 0.0, 0.07]);
    }
    mesh.paint(Material::Hull);
    mesh.block([-0.058, 0.06, 0.03], [0.058, 0.09, 0.085]);
    mesh.paint(Material::Metal);
    let pivot = [0.0, 0.06, 0.055];
    // A round of the barrel at `y`, `half` as wide, along its slope up from the pivot, or `up` over it.
    let round = |y: f32, half: f32, up: f32| [y, half, half, 0.055 + (y - 0.06) * (0.095 / 0.27) + up];
    mesh.moving(motion::RECOIL, pivot, |mesh| {
        mesh.body(0.0, &[round(0.06, 0.027, 0.0), round(0.33, 0.023, 0.0)], 8);
        // A sleeve at the breech, a band down the barrel, and the muzzle brake.
        mesh.body(0.0, &[round(0.08, 0.04, 0.0), round(0.17, 0.036, 0.0)], 8);
        mesh.body(0.0, &[round(0.215, 0.031, 0.0), round(0.23, 0.031, 0.0)], 8);
        mesh.body(0.0, &[round(0.285, 0.034, 0.0), round(0.322, 0.037, 0.0)], 8);
        // The recoil cylinder over it.
        mesh.body(0.0, &[round(0.08, 0.014, 0.042), round(0.21, 0.014, 0.036)], 6);
    });
    mesh.flash([0.0, 0.335, 0.152], 0.045);
}

/// A team-colored turret with a sloped front, a long gun, and a sensor with a glowing eye.
/// A fast buggy, twice as long as it is wide, whose team color is the radar dish turning
/// at its back and a stripe down its nose.
pub fn land_scout(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Metal);
    for x in [-0.215_f32, 0.215] {
        for y in [-0.3_f32, 0.3] {
            mesh.bevel([x - 0.05, y - 0.09, -0.5], [x + 0.05, y + 0.09, -0.3], 0.03);
        }
    }
    mesh.paint(Material::Hull);
    mesh.bevel([-0.17, -0.46, -0.42], [0.17, 0.46, -0.26], 0.04);
    mesh.bevel([-0.13, -0.1, -0.26], [0.13, 0.16, -0.12], 0.03);
    mesh.paint(Material::Glass);
    mesh.block([-0.11, 0.16, -0.22], [0.11, 0.175, -0.15]);
    mesh.paint(Material::Trim);
    mesh.block([-0.07, 0.17, -0.26], [0.07, 0.44, -0.25]);
    // Its gun is a `Shape::PintleGun` of its own on the cab's roof, which turns to aim.
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, -0.3], [-0.26, 0.2], [0.025, 0.02], 6);
    mesh.paint(Material::Trim);
    mesh.moving(motion::SPIN, [0.0, -0.3, 0.0], |mesh| {
        mesh.cuboid(
            [Vec3::new(-0.2, -0.32, 0.16), Vec3::new(0.2, -0.32, 0.16), Vec3::new(0.2, -0.29, 0.16), Vec3::new(-0.2, -0.29, 0.16)],
            [Vec3::new(-0.2, -0.28, 0.32), Vec3::new(0.2, -0.28, 0.32), Vec3::new(0.2, -0.25, 0.32), Vec3::new(-0.2, -0.25, 0.32)],
        );
    });
}

/// A broad, low body under a rack of four grenade tubes on its back, raised over its
/// shoulders: from above, four barrels side by side, where the light walker is a small
/// body with a head and one gun arm.
pub fn grenadier_walker(mesh: &mut MeshBuilder) {
    mesh.bevel([-0.3, -0.16, -0.02], [0.3, 0.2, 0.24], 0.06);
    // The rack's housing, in the team's colors, behind and over the body.
    mesh.cuboid(
        [Vec3::new(-0.3, -0.34, 0.1), Vec3::new(0.3, -0.34, 0.1), Vec3::new(0.3, -0.1, 0.2), Vec3::new(-0.3, -0.1, 0.2)],
        [Vec3::new(-0.3, -0.3, 0.3), Vec3::new(0.3, -0.3, 0.3), Vec3::new(0.3, -0.06, 0.4), Vec3::new(-0.3, -0.06, 0.4)],
    );
    mesh.paint(Material::Metal);
    // Four tubes, each with a heavy ring at its mouth, which all four fire from in turn.
    mesh.moving(motion::RECOIL, [0.0, -0.1, 0.3], |mesh| {
        for x in [-0.21_f32, -0.07, 0.07, 0.21] {
            mesh.body(
                x,
                &[[-0.3, 0.055, 0.055, 0.27], [0.12, 0.055, 0.055, 0.43]],
                6,
            );
            mesh.body(
                x,
                &[[0.04, 0.066, 0.066, 0.4], [0.14, 0.066, 0.066, 0.432]],
                6,
            );
        }
    });
    for x in [-0.21_f32, -0.07, 0.07, 0.21] {
        mesh.flash([x, 0.14, 0.44], 0.055);
    }
    // A stub arm either side, to steady it, and a visor low on its front.
    mesh.paint(Material::Hull);
    for x in [-0.4_f32, 0.4] {
        mesh.bevel([x - 0.08, -0.1, 0.0], [x + 0.08, 0.14, 0.2], 0.04);
    }
    mesh.paint(Material::Glow);
    mesh.block([-0.12, 0.2, 0.1], [0.12, 0.215, 0.16]);
}

/// A big glowing dome on a low mount, ringed in the team's colors, over most of a carrier.
pub fn shield_emitter(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Hull);
    mesh.bevel([-0.2, -0.32, -0.22], [0.2, 0.16, -0.12], 0.03);
    mesh.paint(Material::Trim);
    mesh.frustum([0.0, -0.08], [-0.12, -0.07], [0.31, 0.3], 16);
    mesh.paint(Material::Glow);
    mesh.moving(motion::PULSE, [0.0; 3], |mesh| {
        mesh.frustum([0.0, -0.08], [-0.07, 0.02], [0.28, 0.25], 16);
        mesh.frustum([0.0, -0.08], [0.02, 0.1], [0.25, 0.17], 16);
        mesh.frustum([0.0, -0.08], [0.1, 0.14], [0.17, 0.0], 16);
    });
}

pub fn bulwark_emitter(mesh: &mut MeshBuilder) {
    // A faceted armored pylon on a broad team-colored plinth, braced by four struts,
    // under four stacked rings of light, pulsing.
    mesh.paint(Material::Trim);
    mesh.bevel([-0.2, -0.36, -0.24], [0.2, 0.2, -0.14], 0.03);
    mesh.paint(Material::Hull);
    mesh.prism(&[[-0.16, -0.24], [0.16, -0.24], [0.19, -0.08], [0.16, 0.08], [-0.16, 0.08], [-0.19, -0.08]], [-0.14, -0.1], [1.0, 1.0]);
    mesh.paint(Material::Metal);
    mesh.prism(&[[-0.09, -0.16], [0.09, -0.16], [0.11, -0.08], [0.09, 0.0], [-0.09, 0.0], [-0.11, -0.08]], [-0.1, 0.2], [1.0, 0.55]);
    for (x, y) in [(-0.17_f32, -0.29_f32), (0.17, -0.29), (-0.17, 0.13), (0.17, 0.13)] {
        mesh.beam([x, y, -0.14], [x * 0.3, -0.08 + (y + 0.08) * 0.3, 0.1], 0.018, 0.018);
    }
    mesh.paint(Material::Glow);
    mesh.moving(motion::PULSE, [0.0; 3], |mesh| {
        for (index, z) in [-0.06_f32, 0.03, 0.12, 0.2].into_iter().enumerate() {
            let radius = 0.26 - index as f32 * 0.045;
            mesh.frustum([0.0, -0.08], [z, z + 0.04], [radius, radius - 0.03], 6);
        }
        mesh.frustum([0.0, -0.08], [0.24, 0.3], [0.08, 0.0], 6);
    });
}

pub fn heavy_walker(mesh: &mut MeshBuilder) {
    // Narrow waist below the armored shoulder yoke exposes the articulated knees.
    mesh.paint(Material::Metal);
    mesh.bevel([-0.15, -0.13, -0.06], [0.15, 0.12, 0.14], 0.035);
    mesh.paint(Material::Trim);
    mesh.prism(&[[-0.26, -0.18], [0.26, -0.18], [0.33, 0.03], [0.18, 0.20], [-0.18, 0.20], [-0.33, 0.03]], [0.09, 0.30], [0.78, 1.0]);
    mesh.paint(Material::Hull);
    for x in [-0.4_f32, 0.4] {
        mesh.bevel([x - 0.1, -0.19, 0.065], [x + 0.1, 0.18, 0.31], 0.055);
    }
    mesh.paint(Material::Metal);
    mesh.moving(motion::RECOIL, [0.0, 0.16, 0.14], |mesh| {
        for x in [-0.4_f32, 0.4] {
            mesh.body(x, &[[0.16, 0.05, 0.05, 0.14], [0.48, 0.042, 0.042, 0.14]], 6);
        }
    });
    mesh.flash([0.4, 0.47, 0.14], 0.07);
    mesh.flash([-0.4, 0.47, 0.14], 0.07);
    // Its shield: an emitter on each shoulder.
    mesh.paint(Material::Glow);
    for x in [-0.25_f32, 0.25] {
        mesh.ball([x, -0.04, 0.32], 0.055, 6, 3);
    }
    mesh.paint(Material::Hull);
    mesh.bevel([-0.1, -0.04, 0.3], [0.1, 0.14, 0.44], 0.03);
    mesh.paint(Material::Glow);
    mesh.block([-0.08, 0.14, 0.35], [0.08, 0.155, 0.4]);
}

pub fn siege_walker(mesh: &mut MeshBuilder) {
    mesh.bevel([-0.3, -0.26, -0.04], [0.3, 0.2, 0.3], 0.06);
    mesh.paint(Material::Hull);
    mesh.bevel([-0.26, -0.24, 0.3], [0.26, 0.02, 0.34], 0.02);
    mesh.bevel([-0.27, 0.2, -0.02], [0.27, 0.27, 0.24], 0.03);
    mesh.bevel([-0.36, -0.14, 0.18], [-0.18, 0.1, 0.34], 0.03);
    mesh.paint(Material::Metal);
    mesh.moving(motion::RECOIL, [0.18, -0.1, 0.38], |mesh| {
        mesh.body(0.18, &[[-0.12, 0.085, 0.085, 0.38], [0.2, 0.08, 0.08, 0.38], [0.5, 0.06, 0.06, 0.38]], 8);
    });
    mesh.flash([0.18, 0.48, 0.38], 0.09);
    mesh.paint(Material::Glow);
    mesh.block([-0.22, 0.27, 0.12], [0.06, 0.28, 0.17]);
}

pub fn engineer_t2(mesh: &mut MeshBuilder) {
    mesh.engineer_arms(2);
}

pub fn engineer_t3(mesh: &mut MeshBuilder) {
    mesh.engineer_arms(3);
}

/// Slender where the commander is broad: a narrow body, collar, and backpack in team
/// colors, a small head, a mast and dish over its back, a thin tool arm on its left, and a
/// thin gun on its right.
pub fn field_rig(mesh: &mut MeshBuilder) {
    // A walking crane where the commander is a keep: a sharp cab on a slim waist, a lattice
    // boom over its left shoulder with the build emitter at its end, and its counterweight.
    mesh.paint(Material::Hull);
    mesh.prism(&[[-0.14, -0.14], [0.14, -0.14], [0.16, 0.02], [0.09, 0.17], [-0.09, 0.17], [-0.16, 0.02]], [-0.1, 0.12], [0.7, 1.0]);
    mesh.prism(&[[-0.17, -0.18], [0.17, -0.18], [0.18, 0.02], [0.1, 0.19], [-0.1, 0.19], [-0.18, 0.02]], [0.12, 0.24], [1.0, 0.72]);
    mesh.paint(Material::Trim);
    mesh.prism(&[[-0.17, -0.18], [0.17, -0.18], [0.18, 0.02], [0.1, 0.19], [-0.1, 0.19], [-0.18, 0.02]], [0.09, 0.135], [1.04, 1.03]);
    mesh.block([-0.03, -0.13, 0.235], [0.03, 0.05, 0.25]);
    mesh.paint(Material::Glass);
    mesh.cuboid([[-0.075, 0.12, 0.14], [0.075, 0.12, 0.14], [0.06, 0.2, 0.14], [-0.06, 0.2, 0.14]].map(Vec3::from), [[-0.06, 0.06, 0.225], [0.06, 0.06, 0.225], [0.05, 0.155, 0.225], [-0.05, 0.155, 0.225]].map(Vec3::from));
    mesh.paint(Material::Glow);
    mesh.block([-0.05, 0.155, 0.02], [0.05, 0.172, 0.055]);
    // The boom: two chords and their lacing, from a post at its back out over its front.
    let (foot, head) = ([-0.13_f32, -0.24_f32, 0.3_f32], [-0.13_f32, 0.42_f32, 0.45_f32]);
    let along = |t: f32, up: f32| [foot[0], foot[1] + (head[1] - foot[1]) * t, foot[2] + (head[2] - foot[2]) * t + up * (1.0 - t * 0.55)];
    mesh.paint(Material::Metal);
    mesh.beam([-0.13, -0.12, 0.1], [-0.13, -0.1, 0.36], 0.045, 0.045);
    for x in [-0.045_f32, 0.045] {
        let beside = |[at_x, y, z]: [f32; 3]| [at_x + x, y, z];
        mesh.paint(Material::Hull);
        mesh.beam(beside(along(0.0, -0.05)), beside(along(1.0, -0.05)), 0.014, 0.016);
        mesh.beam(beside(along(0.0, 0.06)), beside(along(1.0, 0.06)), 0.014, 0.016);
        mesh.paint(Material::Metal);
        for bay in 0..4 {
            let (from, to) = (bay as f32 * 0.25, (bay + 1) as f32 * 0.25);
            let (low, high) = if bay % 2 == 0 { (-0.05, 0.06) } else { (0.06, -0.05) };
            mesh.beam(beside(along(from, low)), beside(along(to, high)), 0.009, 0.011);
        }
    }
    mesh.paint(Material::Trim);
    mesh.bevel([-0.23, -0.42, 0.18], [-0.03, -0.22, 0.38], 0.04);
    mesh.paint(Material::Metal);
    mesh.bevel([-0.19, 0.38, 0.38], [-0.07, 0.48, 0.49], 0.03);
    mesh.frustum([-0.13, 0.43], [0.31, 0.38], [0.03, 0.045], 6);
    mesh.paint(Material::Glow);
    mesh.moving(motion::PULSE, [-0.13, 0.43, 0.28], |mesh| mesh.frustum([-0.13, 0.43], [0.24, 0.31], [0.012, 0.034], 6));
    // The gun, slung low on the right to balance it.
    mesh.paint(Material::Hull);
    mesh.beam([0.14, 0.0, 0.1], [0.25, 0.02, 0.04], 0.035, 0.035);
    mesh.armor([0.26, 0.055], [-0.12, 0.2], [-0.04, 0.09], 0.02, 0.04, 0.86);
    mesh.paint(Material::Metal);
    mesh.moving(motion::RECOIL, [0.26, 0.0, 0.03], |mesh| {
        mesh.beam([0.26, 0.15, 0.03], [0.26, 0.44, 0.03], 0.026, 0.026);
        mesh.beam([0.26, 0.42, 0.03], [0.26, 0.5, 0.03], 0.038, 0.034);
    });
    mesh.flash([0.26, 0.48, 0.03], 0.05);
}

pub fn field_rig_legs(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Hull);
    mesh.bevel([-0.13, -0.08, -0.17], [0.13, 0.08, -0.08], 0.025);
    for x in [-0.11_f32, 0.11] {
        mesh.moving(motion::SWING, [x, 0.0, -0.12], |mesh| {
            mesh.paint(Material::Hull);
            mesh.beam([x, 0.0, -0.12], [x, -0.13, -0.28], 0.04, 0.038);
            mesh.paint(Material::Metal);
            mesh.beam([x, -0.13, -0.28], [x, 0.03, -0.45], 0.032, 0.032);
            mesh.ball([x, -0.13, -0.28], 0.035, 6, 3);
            mesh.paint(Material::Hull);
            for (toe, spread) in [(-0.035_f32, -0.02_f32), (0.0, 0.0), (0.035, 0.02)] {
                mesh.beam([x, 0.0, -0.47], [x + toe + spread, 0.15, -0.47], 0.018, 0.025);
            }
            mesh.beam([x, 0.02, -0.47], [x, -0.1, -0.47], 0.018, 0.025);
        });
    }
}

/// A half-track, long and narrow: wheels under fenders at the front, a hood and a cab, a
/// pedestal for the guns over the tracks, outriggers either side of it, and an ammunition
/// locker on the bed behind.
pub fn flak_hull(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Metal);
    // Tracks or wheels, crawling as it drives.
    mesh.motion = motion::TREAD;
    for (low, high) in [(-0.22_f32, -0.11_f32), (0.11, 0.22)] {
        mesh.bevel([low, -0.5, -0.5], [high, 0.12, -0.3], 0.04);
    }
    for x in [-0.165_f32, 0.165] {
        mesh.bevel([x - 0.05, 0.24, -0.5], [x + 0.05, 0.44, -0.32], 0.05);
    }
    mesh.motion = 0;
    mesh.paint(Material::Hull);
    for x in [-0.165_f32, 0.165] {
        mesh.block([x - 0.055, 0.22, -0.32], [x + 0.055, 0.46, -0.29]);
    }
    mesh.bevel([-0.13, -0.48, -0.46], [0.13, 0.2, -0.2], 0.03);
    // The hood, sloping down to the nose, and the cab behind it.
    mesh.cuboid(
        [Vec3::new(-0.11, 0.2, -0.46), Vec3::new(0.11, 0.2, -0.46), Vec3::new(0.11, 0.5, -0.46), Vec3::new(-0.11, 0.5, -0.46)],
        [Vec3::new(-0.11, 0.2, -0.2), Vec3::new(0.11, 0.2, -0.2), Vec3::new(0.11, 0.48, -0.3), Vec3::new(-0.11, 0.48, -0.3)],
    );
    mesh.bevel([-0.12, 0.16, -0.2], [0.12, 0.3, -0.1], 0.03);
    mesh.paint(Material::Glass);
    mesh.block([-0.09, 0.3, -0.17], [0.09, 0.31, -0.12]);
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, 0.0], [-0.2, -0.1], [0.12, 0.11], 8);
    // Outriggers either side at mid-length, each on a pad: with the hull, a cross from above.
    for x in [-1.0_f32, 1.0] {
        mesh.beam([x * 0.13, 0.0, -0.24], [x * 0.41, 0.0, -0.44], 0.035, 0.03);
        mesh.bevel([x * 0.41 - 0.06, -0.07, -0.5], [x * 0.41 + 0.06, 0.07, -0.44], 0.015);
    }
    mesh.paint(Material::Trim);
    mesh.bevel([-0.11, -0.46, -0.2], [0.11, -0.3, -0.14], 0.02);
}

/// Eight wheels under a long chassis, a cab in front, and a bed for the missile box.
pub fn missile_truck(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Metal);
    // Tracks or wheels, crawling as it drives.
    mesh.motion = motion::TREAD;
    for x in [-0.165_f32, 0.165] {
        for y in [-0.38_f32, -0.22, -0.06, 0.36] {
            mesh.bevel([x - 0.035, y - 0.06, -0.5], [x + 0.035, y + 0.06, -0.34], 0.02);
        }
    }
    mesh.motion = 0;
    mesh.paint(Material::Hull);
    for x in [-0.165_f32, 0.165] {
        mesh.block([x - 0.04, -0.45, -0.34], [x + 0.04, 0.01, -0.315]);
        mesh.block([x - 0.04, 0.29, -0.34], [x + 0.04, 0.43, -0.315]);
    }
    mesh.paint(Material::Hull);
    mesh.bevel([-0.125, -0.5, -0.46], [0.125, 0.48, -0.32], 0.02);
    mesh.bevel([-0.14, -0.48, -0.32], [0.14, 0.27, -0.27], 0.02);
    mesh.bevel([-0.14, 0.29, -0.32], [0.14, 0.47, -0.12], 0.03);
    mesh.paint(Material::Glass);
    mesh.block([-0.11, 0.47, -0.23], [0.11, 0.485, -0.16]);
}

pub fn bulwark_hull(mesh: &mut MeshBuilder) {
    // Two broad tracks under armored skirts, a long hull of hard-edged plates, a raised
    // cab at its nose, and team-colored plates along the skirts.
    mesh.paint(Material::Metal);
    mesh.motion = motion::TREAD;
    for x in [-0.25_f32, 0.25] {
        mesh.bevel([x - 0.08, -0.47, -0.5], [x + 0.08, 0.45, -0.36], 0.04);
    }
    mesh.motion = 0;
    mesh.paint(Material::Hull);
    for x in [-0.25_f32, 0.25] {
        mesh.prism(&[[x - 0.1, -0.46], [x + 0.1, -0.46], [x + 0.1, 0.38], [x, 0.47], [x - 0.1, 0.38]], [-0.4, -0.3], [1.0, 0.92]);
    }
    mesh.paint(Material::Trim);
    for x in [-0.355_f32, 0.355] {
        mesh.block([x - 0.006, -0.3, -0.39], [x + 0.006, 0.25, -0.33]);
    }
    for x in [-0.28_f32, 0.28] {
        mesh.block([x - 0.05, -0.36, -0.3], [x + 0.05, 0.3, -0.29]);
    }
    mesh.paint(Material::Hull);
    mesh.prism(&[[-0.2, -0.48], [0.2, -0.48], [0.22, 0.3], [0.12, 0.46], [-0.12, 0.46], [-0.22, 0.3]], [-0.36, -0.24], [1.0, 0.9]);
    mesh.bevel([-0.13, 0.24, -0.24], [0.13, 0.44, -0.14], 0.03);
    mesh.paint(Material::Glass);
    mesh.block([-0.1, 0.44, -0.21], [0.1, 0.452, -0.16]);
    mesh.paint(Material::Metal);
    for y in [-0.4_f32, -0.3] {
        mesh.block([-0.17, y - 0.03, -0.24], [0.17, y + 0.03, -0.21]);
    }
}

/// Four wheels under a short, wide body, a cab in front, and team-colored fenders.
pub fn shield_carrier(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Metal);
    // Tracks or wheels, crawling as it drives.
    mesh.motion = motion::TREAD;
    for x in [-0.34_f32, 0.34] {
        for y in [-0.28_f32, 0.28] {
            mesh.bevel([x - 0.06, y - 0.11, -0.5], [x + 0.06, y + 0.11, -0.28], 0.03);
        }
    }
    mesh.motion = 0;
    mesh.paint(Material::Trim);
    for x in [-0.34_f32, 0.34] {
        for y in [-0.28_f32, 0.28] {
            mesh.block([x - 0.065, y - 0.13, -0.28], [x + 0.065, y + 0.13, -0.25]);
        }
    }
    mesh.paint(Material::Hull);
    mesh.bevel([-0.28, -0.46, -0.44], [0.28, 0.46, -0.22], 0.03);
    mesh.bevel([-0.24, 0.26, -0.22], [0.24, 0.45, -0.06], 0.03);
    mesh.paint(Material::Glass);
    mesh.block([-0.2, 0.45, -0.16], [0.2, 0.465, -0.09]);
}

/// Narrow tracks under fenders, either side of a long body for the casemate.
pub fn casemate_hull(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Metal);
    // Tracks or wheels, crawling as it drives.
    mesh.motion = motion::TREAD;
    for (low, high) in [(-0.265_f32, -0.17_f32), (0.17, 0.265)] {
        mesh.bevel([low, -0.46, -0.5], [high, 0.2, -0.28], 0.04);
    }
    mesh.motion = 0;
    mesh.paint(Material::Hull);
    for (low, high) in [(-0.267_f32, -0.16_f32), (0.16, 0.267)] {
        mesh.block([low, -0.48, -0.28], [high, 0.22, -0.25]);
    }
    mesh.cuboid(
        [Vec3::new(-0.18, -0.44, -0.46), Vec3::new(0.18, -0.44, -0.46), Vec3::new(0.18, 0.24, -0.46), Vec3::new(-0.18, 0.24, -0.46)],
        [Vec3::new(-0.18, -0.44, -0.16), Vec3::new(0.18, -0.44, -0.16), Vec3::new(0.18, 0.1, -0.16), Vec3::new(-0.18, 0.1, -0.16)],
    );
    mesh.paint(Material::Panel);
    for y in [-0.4_f32, -0.33] {
        mesh.block([-0.12, y - 0.02, -0.16], [0.12, y + 0.02, -0.15]);
    }
    // Stabilizer spades splayed out behind, dug in when it fires.
    for x in [-1.0_f32, 1.0] {
        mesh.paint(Material::Metal);
        mesh.beam([x * 0.14, -0.42, -0.3], [x * 0.3, -0.45, -0.45], 0.03, 0.02);
        mesh.paint(Material::Hull);
        mesh.bevel([x * 0.3 - 0.07, -0.49, -0.5], [x * 0.3 + 0.07, -0.44, -0.42], 0.01);
    }
}

/// An engineer's hull, longer, with a gun turret over its right track: it fights too.
pub fn combat_engineer_hull(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Metal);
    // Tracks or wheels, crawling as it drives.
    mesh.motion = motion::TREAD;
    for (low, high) in [(-0.39_f32, -0.24_f32), (0.24, 0.39)] {
        mesh.bevel([low, -0.5, -0.5], [high, 0.36, -0.3], 0.04);
    }
    mesh.motion = 0;
    mesh.paint(Material::Hull);
    for (low, high) in [(-0.395_f32, -0.22_f32), (0.22, 0.395)] {
        mesh.block([low, -0.5, -0.3], [high, 0.36, -0.27]);
    }
    mesh.cuboid(
        [Vec3::new(-0.24, -0.46, -0.46), Vec3::new(0.24, -0.46, -0.46), Vec3::new(0.24, 0.34, -0.46), Vec3::new(-0.24, 0.34, -0.46)],
        [Vec3::new(-0.24, -0.46, -0.18), Vec3::new(0.24, -0.46, -0.18), Vec3::new(0.24, 0.14, -0.18), Vec3::new(-0.24, 0.14, -0.18)],
    );
    mesh.paint(Material::Trim);
    mesh.bevel([-0.2, -0.46, -0.18], [0.2, -0.38, -0.14], 0.02);
    // Its gun over its right track is a `Shape::PintleGun` of its own, which turns to aim.
    // A dozer blade across the front, wider than the tracks, on push arms.
    mesh.paint(Material::Metal);
    for x in [-0.3_f32, 0.3] {
        mesh.beam([x, 0.2, -0.36], [x, 0.41, -0.42], 0.025, 0.025);
    }
    mesh.paint(Material::Hull);
    mesh.cuboid(
        [Vec3::new(-0.46, 0.4, -0.5), Vec3::new(0.46, 0.4, -0.5), Vec3::new(0.46, 0.46, -0.5), Vec3::new(-0.46, 0.46, -0.5)],
        [Vec3::new(-0.46, 0.43, -0.31), Vec3::new(0.46, 0.43, -0.31), Vec3::new(0.46, 0.49, -0.31), Vec3::new(-0.46, 0.49, -0.31)],
    );
    mesh.paint(Material::Trim);
    mesh.cuboid(
        [Vec3::new(-0.46, 0.43, -0.31), Vec3::new(0.46, 0.43, -0.31), Vec3::new(0.46, 0.49, -0.31), Vec3::new(-0.46, 0.49, -0.31)],
        [Vec3::new(-0.46, 0.432, -0.29), Vec3::new(0.46, 0.432, -0.29), Vec3::new(0.46, 0.492, -0.29), Vec3::new(-0.46, 0.492, -0.29)],
    );
}

/// A team-colored twin anti-aircraft gun on a mount, for a truck's bed.
pub fn truck_anti_air(mesh: &mut MeshBuilder) {
    mesh.frustum([0.0, -0.08], [-0.16, -0.06], [0.12, 0.11], 8);
    mesh.block([-0.11, -0.18, -0.06], [0.11, 0.04, 0.06]);
    mesh.paint(Material::Metal);
    for x in [-0.065_f32, 0.065] {
        mesh.moving(motion::RECOIL, [x, -0.02, 0.0], |mesh| mesh.beam([x, -0.02, 0.0], [x, 0.3, 0.22], 0.028, 0.028));
        mesh.flash([x, 0.3, 0.22], 0.04);
    }
}

/// A square team-colored turret with four barrels side by side, raised for aircraft.
/// A wide round gun tub in team colors, overhanging the hull either side, with four
/// barrels and a radar panel turning on a mast at its back.
pub fn flak_turret(mesh: &mut MeshBuilder) {
    mesh.frustum([0.0, 0.0], [-0.1, 0.05], [0.27, 0.25], 12);
    mesh.paint(Material::Panel);
    mesh.frustum([0.0, 0.0], [0.05, 0.06], [0.2, 0.2], 12);
    mesh.paint(Material::Hull);
    mesh.bevel([-0.1, -0.12, 0.06], [0.1, 0.08, 0.16], 0.03);
    mesh.paint(Material::Metal);
    for x in [-0.075_f32, -0.025, 0.025, 0.075] {
        mesh.moving(motion::RECOIL, [x, 0.04, 0.1], |mesh| mesh.beam([x, 0.04, 0.1], [x, 0.36, 0.26], 0.018, 0.018));
    }
    mesh.flash([0.0, 0.36, 0.26], 0.07);
    mesh.frustum([0.0, -0.2], [0.05, 0.28], [0.016, 0.012], 6);
    mesh.paint(Material::Trim);
    mesh.moving(motion::SPIN, [0.0, -0.2, 0.0], |mesh| {
        mesh.cuboid(
            [Vec3::new(-0.13, -0.23, 0.26), Vec3::new(0.13, -0.23, 0.26), Vec3::new(0.13, -0.2, 0.26), Vec3::new(-0.13, -0.2, 0.26)],
            [Vec3::new(-0.13, -0.19, 0.38), Vec3::new(0.13, -0.19, 0.38), Vec3::new(0.13, -0.16, 0.38), Vec3::new(-0.13, -0.16, 0.38)],
        );
    });
}

pub fn pintle_gun(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Trim);
    mesh.frustum([0.0, 0.0], [0.0, 0.2], [0.2, 0.17], 8);
    mesh.paint(Material::Hull);
    mesh.bevel([-0.1, -0.12, 0.2], [0.1, 0.06, 0.26], 0.02);
    mesh.paint(Material::Metal);
    mesh.moving(motion::RECOIL, [0.0, 0.05, 0.12], |mesh| {
        mesh.beam([0.0, 0.05, 0.12], [0.0, 0.48, 0.12], 0.045, 0.045)
    });
    mesh.flash([0.0, 0.49, 0.12], 0.08);
}
