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
    mesh.detail(|mesh| {
        // Road wheels, lamps, lockers and spare parts along the fenders, twin exhausts, and hatches.
        road_wheels(mesh, 0.466, &[-0.36, -0.2, -0.04, 0.12, 0.28], -0.4, 0.06);
        headlamps(mesh, 0.19, 0.4, -0.29);
        for side in [-1.0_f32, 1.0] {
            mesh.paint(Material::Hull);
            for (y, half) in [(-0.33_f32, 0.09_f32), (0.02, 0.11)] {
                mesh.bevel([side * 0.38 - 0.07, y - half, -0.25], [side * 0.38 + 0.07, y + half, -0.18], 0.014);
            }
            mesh.paint(Material::Metal);
            mesh.rod([side * 0.33, 0.18, -0.225], [side * 0.33, 0.4, -0.225], 0.02);
            mesh.rod([side * 0.42, 0.18, -0.225], [side * 0.42, 0.4, -0.225], 0.02);
            mesh.rod([side * 0.18, -0.34, -0.15], [side * 0.18, -0.43, -0.09], 0.03);
        }
        mesh.paint(Material::Panel);
        for y in [-0.36_f32, -0.3, -0.24] {
            mesh.block([-0.13, y - 0.016, -0.132], [0.13, y + 0.016, -0.122]);
        }
        mesh.bevel([-0.2, 0.06, -0.182], [-0.06, 0.18, -0.165], 0.01);
        mesh.paint(Material::Glass);
        mesh.block([0.04, 0.15, -0.182], [0.2, 0.19, -0.15]);
    });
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
    mesh.detail(|mesh| {
        // Plates bolted on the chest and shoulders, a radiator and exhausts on its back, a drum of rounds
        // feeding the gun, and an aerial.
        mesh.paint(Material::Hull);
        mesh.bevel([-0.15, 0.17, 0.02], [0.15, 0.215, 0.25], 0.02);
        for side in [-1.0_f32, 1.0] {
            mesh.bevel([side * 0.3 - 0.075, -0.1, 0.39], [side * 0.3 + 0.075, 0.09, 0.43], 0.018);
        }
        mesh.paint(Material::Panel);
        for z in [0.05_f32, 0.12, 0.19, 0.26] {
            mesh.block([-0.13, -0.2, z - 0.018], [0.13, -0.175, z + 0.018]);
        }
        mesh.paint(Material::Metal);
        for x in [-0.17_f32, 0.17] {
            mesh.rod([x, -0.2, 0.2], [x, -0.23, 0.47], 0.028);
        }
        mesh.rod([0.22, -0.02, 0.1], [0.38, -0.02, 0.1], 0.07);
        mesh.beam([-0.3, -0.1, 0.42], [-0.33, -0.16, 0.485], 0.006, 0.006);
    });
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
            mesh.detail(|mesh| {
                mesh.bevel([x - 0.065, 0.055, -0.34], [x + 0.065, 0.105, -0.2], 0.018);
                mesh.paint(Material::Panel);
                mesh.rod([x - 0.07, 0.03, -0.265], [x + 0.07, 0.03, -0.265], 0.035);
            });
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

/// A track's road wheels, seen under its skirt from the side: flat discs with a hub on each, `x` out
/// from the middle, at each of `along`.
fn road_wheels(mesh: &mut MeshBuilder, x: f32, along: &[f32], z: f32, radius: f32) {
    let mut disc = |material: Material, out: f32, y: f32, radius: f32| {
        mesh.paint(material);
        mesh.round = true;
        let rim: [Vec3; 8] = std::array::from_fn(|index| {
            let (sin, cos) = ((index as f32 + 0.5) / 8.0 * std::f32::consts::TAU).sin_cos();
            Vec3::new(out, y + cos * radius, z + sin * radius)
        });
        mesh.face(&rim, Vec3::new(0.0, y, z));
        mesh.round = false;
    };
    for side in [-1.0_f32, 1.0] {
        for &y in along {
            disc(Material::Metal, side * x, y, radius);
            disc(Material::Hull, side * (x + 0.006), y, radius * 0.55);
        }
    }
}

/// Three smoke grenade tubes fanned out from each side of a gun house.
fn smoke_tubes(mesh: &mut MeshBuilder, x: f32, y: f32, z: f32) {
    mesh.paint(Material::Metal);
    for side in [-1.0_f32, 1.0] {
        for step in 0..3 {
            let back = step as f32 * 0.035;
            mesh.rod([side * x, y - back, z], [side * (x + 0.05), y - back + 0.035, z + 0.03], 0.014);
        }
    }
}

/// A pair of headlamps in armored boxes on a hull's nose.
fn headlamps(mesh: &mut MeshBuilder, x: f32, y: f32, z: f32) {
    for side in [-x, x] {
        mesh.paint(Material::Panel);
        mesh.block([side - 0.03, y - 0.045, z - 0.022], [side + 0.03, y, z + 0.022]);
        mesh.paint(Material::Glow);
        mesh.block([side - 0.02, y, z - 0.014], [side + 0.02, y + 0.008, z + 0.014]);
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
    mesh.detail(|mesh| {
        // Road wheels, lamps, exhausts either side of the engine, and a spare plate bolted on the nose.
        road_wheels(mesh, 0.383, &[-0.36, -0.22, -0.08, 0.06, 0.2], -0.4, 0.06);
        headlamps(mesh, 0.13, 0.35, -0.24);
        mesh.paint(Material::Metal);
        for x in [-0.15_f32, 0.15] {
            mesh.rod([x, -0.49, -0.16], [x, -0.3, -0.16], 0.026);
        }
        // Stowage on the rear of each fender, strapped down.
        for x in [-0.295_f32, 0.295] {
            mesh.paint(Material::Hull);
            mesh.bevel([x - 0.06, -0.38, -0.17], [x + 0.06, -0.2, -0.11], 0.014);
            mesh.paint(Material::Panel);
            for y in [-0.335_f32, -0.255] {
                mesh.block([x - 0.063, y - 0.008, -0.17], [x + 0.063, y + 0.008, -0.106]);
            }
        }
    });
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
    mesh.detail(|mesh| {
        // The roof plate bare metal, a hatch lid, slabs of spaced armor on the cheeks, a gun beside the
        // gun, stowage behind and an aerial.
        mesh.paint(Material::Panel);
        mesh.frustum([0.07, -0.13], [0.16, 0.166], [0.034, 0.03], 6);
        mesh.paint(Material::Hull);
        mesh.bevel([-0.12, -0.12, 0.115], [0.0, 0.04, 0.136], 0.012);
        for side in [-1.0_f32, 1.0] {
            mesh.cuboid(
                [[0.225, -0.17, -0.07], [0.25, -0.17, -0.07], [0.265, 0.0, -0.07], [0.24, 0.0, -0.07]].map(|[x, y, z]| Vec3::new(side * x, y, z)),
                [[0.19, -0.15, 0.06], [0.215, -0.15, 0.06], [0.225, -0.005, 0.06], [0.2, -0.005, 0.06]].map(|[x, y, z]| Vec3::new(side * x, y, z)),
            );
        }
        smoke_tubes(mesh, 0.15, 0.08, 0.05);
        mesh.paint(Material::Metal);
        mesh.rod([-0.055, 0.17, 0.045], [-0.055, 0.27, 0.045], 0.012);
        mesh.bevel([-0.15, -0.3, -0.06], [0.15, -0.21, 0.05], 0.016);
        mesh.beam([-0.15, -0.19, 0.1], [-0.17, -0.24, 0.36], 0.005, 0.005);
    });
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
    mesh.detail(|mesh| {
        // Road wheels under the skirts, the skirts split into plates, lamps, twin exhausts and a tow bar.
        road_wheels(mesh, 0.474, &[-0.36, -0.23, -0.1, 0.03, 0.16], -0.42, 0.055);
        headlamps(mesh, 0.2, 0.33, -0.2);
        mesh.paint(Material::Panel);
        for x in [-0.482_f32, 0.482] {
            for y in [-0.3_f32, -0.16, -0.02, 0.12] {
                mesh.block([x - 0.012, y - 0.007, -0.37], [x + 0.012, y + 0.007, -0.21]);
            }
        }
        mesh.paint(Material::Metal);
        for x in [-0.27_f32, 0.27] {
            mesh.rod([x, -0.48, -0.12], [x, -0.26, -0.12], 0.032);
            mesh.rod([x * 0.55, 0.3, -0.33], [x * 0.55, 0.365, -0.33], 0.018);
        }
    });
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
    // The team's stripe down the roof, on the plate raised over it close up.
    mesh.paint(Material::Trim);
    mesh.block([-0.12, -0.31, 0.15], [-0.06, 0.02, 0.186]);
    mesh.detail(|mesh| {
        // Slabs of armor stood off the cheeks, a raised roof plate with the team's stripe down it, a
        // machine gun on the cupola, smoke tubes, periscopes, and rails round the bustle.
        for side in [-1.0_f32, 1.0] {
            mesh.paint(Material::Hull);
            mesh.cuboid(
                [[0.29, -0.3, -0.05], [0.325, -0.3, -0.05], [0.335, 0.02, -0.05], [0.3, 0.02, -0.05]].map(|[x, y, z]| Vec3::new(side * x, y, z)),
                [[0.265, -0.28, 0.12], [0.3, -0.28, 0.12], [0.31, 0.01, 0.12], [0.275, 0.01, 0.12]].map(|[x, y, z]| Vec3::new(side * x, y, z)),
            );
            mesh.cuboid(
                [[0.17, 0.17, -0.05], [0.31, 0.05, -0.05], [0.335, 0.07, -0.05], [0.19, 0.2, -0.05]].map(|[x, y, z]| Vec3::new(side * x, y, z)),
                [[0.14, 0.13, 0.12], [0.265, 0.02, 0.12], [0.29, 0.04, 0.12], [0.16, 0.16, 0.12]].map(|[x, y, z]| Vec3::new(side * x, y, z)),
            );
            mesh.paint(Material::Panel);
            mesh.block([side * 0.23 - 0.012, -0.5, 0.03], [side * 0.23 + 0.012, -0.36, 0.05]);
        }
        smoke_tubes(mesh, 0.26, -0.08, 0.13);
        mesh.paint(Material::Hull);
        mesh.bevel([-0.2, -0.33, 0.155], [0.02, 0.04, 0.18], 0.016);
        mesh.paint(Material::Metal);
        mesh.rod([0.1, -0.14, 0.24], [0.1, 0.06, 0.25], 0.013);
        mesh.block([0.075, -0.19, 0.22], [0.125, -0.11, 0.25]);
        mesh.rod([-0.075, 0.18, 0.085], [-0.075, 0.29, 0.085], 0.014);
        mesh.beam([0.21, -0.38, 0.14], [0.24, -0.44, 0.42], 0.005, 0.005);
        mesh.paint(Material::Glass);
        for x in [0.03_f32, 0.17] {
            mesh.block([x - 0.02, 0.0, 0.155], [x + 0.02, 0.025, 0.18]);
        }
    });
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
    // A plated skirt, its corners cut off square: a rectangle with eight sides.
    let (half, cut) = (0.346_f32, 0.15_f32);
    let outline = [[cut - half, -0.5], [half - cut, -0.5], [half, cut - 0.5], [half, 0.5 - cut], [half - cut, 0.5], [cut - half, 0.5], [-half, 0.5 - cut], [-half, cut - 0.5]];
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
    mesh.detail(|mesh| {
        // Ribs down its sides, a jack either side that lifts it, and its aiming sight.
        for side in [-1.0_f32, 1.0] {
            mesh.paint(Material::Hull);
            for y in [-0.36_f32, -0.225, -0.075, 0.09] {
                let at = Vec3::from(back).lerp(Vec3::from(front), (y + 0.4) / 0.6);
                mesh.block([side * 0.096 - 0.01, at.y - 0.02, at.z - 0.06], [side * 0.096 + 0.01, at.y + 0.02, at.z + 0.055]);
            }
            mesh.paint(Material::Metal);
            mesh.rod([side * 0.07, -0.02, -0.25], [side * 0.07, 0.12, -0.15], 0.014);
        }
        mesh.paint(Material::Panel);
        mesh.bevel([-0.13, 0.02, -0.09], [-0.09, 0.12, -0.04], 0.01);
        mesh.paint(Material::Glass);
        mesh.block([-0.125, 0.12, -0.08], [-0.095, 0.128, -0.05]);
    });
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

/// Where Rampart's six howitzers stand, and the height of the bastion each turns on: the front
/// pair low, the middle pair out over the tracks, the rear pair high enough to fire over them all.
/// The mounts in `render::instances` are the same.
pub const RAMPART_BASTIONS: [[f32; 3]; 6] = [[-0.24, 0.27, -0.2], [0.24, 0.27, -0.2], [-0.33, -0.02, -0.165], [0.33, -0.02, -0.165], [-0.24, -0.3, -0.105], [0.24, -0.3, -0.105]];

/// The Garrison's siege T4 (data/experimentals.toml): a fortress on four track units, two a
/// side, fore and aft, wider than it is long. Its deck climbs in three steps from the bow to a
/// redoubt over its engines, each step walled with battlements, and an eight-sided bastion
/// stands out of its walls under each of six huge howitzers (`Shape::RampartGun`). A toothed
/// ram crosses its nose, siege jacks stand at its corners, and four stacks at its stern.
pub fn rampart_hull(mesh: &mut MeshBuilder) {
    // The tracks: four units, each with its road wheels under a skirt of three hanging plates.
    mesh.paint(Material::Metal);
    mesh.motion = motion::TREAD;
    for x in [-0.385_f32, 0.385] {
        for y in [[-0.48_f32, -0.03_f32], [0.03, 0.47]] {
            mesh.bevel([x - 0.09, y[0], -0.5], [x + 0.09, y[1], -0.36], 0.04);
        }
    }
    mesh.motion = 0;
    for side in [-1.0_f32, 1.0] {
        for y in [[-0.48_f32, -0.03_f32], [0.03, 0.47]] {
            mesh.paint(Material::Hull);
            mesh.armor([side * 0.385, 0.1], y, [-0.385, -0.325], 0.03, 0.05, 0.9);
            let long = (y[1] - y[0] - 0.05) / 3.0;
            for plate in 0..3 {
                let from = y[0] + 0.02 + long * plate as f32;
                // The middle plate of each wears the team's color.
                mesh.paint(if plate == 1 { Material::Trim } else { Material::Hull });
                let at = |out: f32, y: f32, z: f32| Vec3::new(side * out, y, z);
                mesh.cuboid(
                    [at(0.478, from, -0.43), at(0.492, from, -0.43), at(0.492, from + long - 0.012, -0.43), at(0.478, from + long - 0.012, -0.43)],
                    [at(0.468, from, -0.33), at(0.482, from, -0.33), at(0.482, from + long - 0.012, -0.33), at(0.468, from + long - 0.012, -0.33)],
                );
            }
        }
    }
    // The hull between the tracks, and the wall round it, leaning in to the first deck.
    mesh.paint(Material::Hull);
    mesh.prism(&[[-0.28, -0.47], [0.28, -0.47], [0.29, 0.36], [0.2, 0.46], [-0.2, 0.46], [-0.29, 0.36]], [-0.46, -0.33], [0.92, 1.0]);
    mesh.prism(&[[-0.4, -0.46], [0.4, -0.46], [0.46, -0.4], [0.46, 0.3], [0.34, 0.42], [-0.34, 0.42], [-0.46, 0.3], [-0.46, -0.4]], [-0.335, -0.25], [1.0, 0.95]);
    // The second deck, and the redoubt over the engines.
    mesh.prism(&[[-0.36, -0.44], [0.36, -0.44], [0.4, -0.38], [0.4, 0.06], [0.33, 0.13], [-0.33, 0.13], [-0.4, 0.06], [-0.4, -0.38]], [-0.25, -0.205], [1.0, 0.97]);
    mesh.prism(&[[-0.32, -0.44], [0.32, -0.44], [0.35, -0.4], [0.35, -0.2], [0.29, -0.14], [-0.29, -0.14], [-0.35, -0.2], [-0.35, -0.4]], [-0.205, -0.14], [1.0, 0.94]);
    // The bastions, broad at the foot, each with a collar of steel its gun turns on.
    for (index, [x, y, top]) in RAMPART_BASTIONS.into_iter().enumerate() {
        let foot = [-0.33_f32, -0.33, -0.25][index / 2];
        mesh.paint(Material::Hull);
        mesh.frustum([x, y], [foot, top - 0.014], [0.128, 0.104], 8);
        mesh.paint(Material::Metal);
        mesh.frustum([x, y], [top - 0.014, top], [0.09, 0.084], 8);
    }
    // The glacis, down from the first deck to the nose, in the team's color down its middle.
    let slope = |x: [f32; 2], lift: f32| {
        let at = |x: f32, y: f32, z: f32| Vec3::new(x, y + lift * 0.6, z + lift);
        ([at(x[0], 0.35, -0.44), at(x[1], 0.35, -0.44), at(x[1], 0.475, -0.41), at(x[0], 0.475, -0.41)], [at(x[0], 0.35, -0.265), at(x[1], 0.35, -0.265), at(x[1], 0.4, -0.265), at(x[0], 0.4, -0.265)])
    };
    mesh.paint(Material::Hull);
    let (bottom, top) = slope([-0.15, 0.15], 0.0);
    mesh.cuboid(bottom, top);
    mesh.paint(Material::Trim);
    let (bottom, top) = slope([-0.055, 0.055], 0.008);
    mesh.cuboid(bottom, top);
    // The ram: a wedge of bare steel with five teeth.
    mesh.paint(Material::Metal);
    mesh.prism(&[[-0.29, 0.4], [0.29, 0.4], [0.25, 0.47], [-0.25, 0.47]], [-0.49, -0.4], [1.0, 0.94]);
    for x in [-0.2_f32, -0.1, 0.0, 0.1, 0.2] {
        mesh.prism(&[[x - 0.034, 0.46], [x + 0.034, 0.46], [x, 0.499]], [-0.485, -0.42], [1.0, 0.8]);
    }
    // Four stacks at the stern, hot at the mouth, and the engines' light behind.
    for x in [-0.38_f32, -0.32, 0.32, 0.38] {
        let y = -0.435;
        mesh.paint(Material::Metal);
        mesh.frustum([x, y], [-0.3, -0.1], [0.024, 0.02], 6);
        mesh.paint(Material::Glow);
        mesh.frustum([x, y], [-0.1, -0.096], [0.014, 0.014], 6);
    }
    mesh.paint(Material::Glow);
    for x in [-0.16_f32, 0.0, 0.16] {
        mesh.block([x - 0.055, -0.475, -0.3], [x + 0.055, -0.458, -0.275]);
    }
    // The team's color along the edge of the redoubt, and on the wings of the first deck.
    mesh.paint(Material::Trim);
    mesh.block([-0.14, -0.196, -0.142], [0.14, -0.155, -0.132]);
    mesh.block([-0.3, -0.466, -0.268], [0.3, -0.446, -0.244]);
    mesh.block([-0.3, 0.392, -0.252], [0.3, 0.402, -0.236]);
    for side in [-1.0_f32, 1.0] {
        mesh.half(side, &[[0.34, 0.16], [0.43, 0.12], [0.43, 0.29], [0.34, 0.37]], [-0.25, -0.242], [1.0, 1.0]);
        mesh.half(side, &[[0.375, -0.2], [0.44, -0.2], [0.44, -0.11], [0.375, -0.13]], [-0.25, -0.242], [1.0, 1.0]);
        // The wall below the first deck, in the team's color from bow to stern.
        let at = |out: f32, y: f32, z: f32| Vec3::new(side * out, y, z);
        mesh.cuboid([at(0.45, -0.38, -0.317), at(0.464, -0.38, -0.317), at(0.464, 0.28, -0.317), at(0.45, 0.28, -0.317)], [at(0.43, -0.37, -0.262), at(0.446, -0.37, -0.262), at(0.446, 0.27, -0.262), at(0.43, 0.27, -0.262)]);
    }
    // The siege jacks: a great hydraulic leg at each corner, on a foot as broad as a tank's track.
    for [x, y] in [[-1.0_f32, 1.0], [1.0, 1.0], [-1.0, -1.0], [1.0, -1.0]] {
        mesh.paint(Material::Hull);
        mesh.beam([x * 0.36, y * 0.4, -0.29], [x * 0.445, y * 0.455, -0.29], 0.028, 0.024);
        mesh.paint(Material::Metal);
        mesh.frustum([x * 0.455, y * 0.462], [-0.43, -0.25], [0.017, 0.024], 6);
        mesh.paint(Material::Panel);
        mesh.frustum([x * 0.455, y * 0.455], [-0.455, -0.425], [0.044, 0.03], 6);
    }
    mesh.detail(|mesh| {
        // Battlements: a row of merlons along each deck's edge, between the bastions.
        mesh.paint(Material::Hull);
        for x in [-0.12_f32, -0.04, 0.04, 0.12] {
            mesh.block([x - 0.024, 0.39, -0.25], [x + 0.024, 0.408, -0.215]);
            mesh.block([x - 0.024, -0.445, -0.14], [x + 0.024, -0.428, -0.108]);
        }
        for side in [-1.0_f32, 1.0] {
            for y in [0.17_f32, 0.25] {
                mesh.block([side * 0.44 - 0.009, y - 0.02, -0.25], [side * 0.44 + 0.009, y + 0.02, -0.215]);
            }
            for y in [-0.33_f32, -0.24, -0.15] {
                mesh.block([side * 0.435 - 0.009, y - 0.02, -0.25], [side * 0.435 + 0.009, y + 0.02, -0.215]);
            }
            // Shells in their racks beside the front guns, and hoists by the middle pair.
            mesh.paint(Material::Panel);
            mesh.block([side * 0.1 - 0.035, 0.19, -0.25], [side * 0.1 + 0.035, 0.33, -0.236]);
            mesh.paint(Material::Metal);
            for y in [0.22_f32, 0.26, 0.3] {
                mesh.rod([side * 0.13, y, -0.225], [side * 0.075, y, -0.225], 0.012);
            }
            mesh.paint(Material::Hull);
            mesh.bevel([side * 0.3 - 0.035, 0.09, -0.205], [side * 0.3 + 0.035, 0.12, -0.17], 0.008);
            // A ladder up the bow, lamps, and a tow shackle.
            mesh.paint(Material::Metal);
            for x in [0.09_f32, 0.125] {
                mesh.rod([side * x, 0.47, -0.4], [side * x, 0.41, -0.26], 0.005);
            }
            // Vision blocks in the bastions' faces.
            mesh.paint(Material::Glass);
            mesh.block([side * 0.24 - 0.04, 0.376, -0.245], [side * 0.24 + 0.04, 0.386, -0.225]);
        }
        headlamps(mesh, 0.2, 0.452, -0.355);
        road_wheels(mesh, 0.476, &[-0.41, -0.31, -0.2, -0.1, 0.1, 0.2, 0.3, 0.4], -0.455, 0.042);
        // The stern: buttresses, radiators between them, and a door with its ladder.
        for x in [-0.27_f32, -0.09, 0.09, 0.27] {
            let at = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
            mesh.paint(Material::Hull);
            mesh.cuboid(
                [at(x - 0.016, -0.495, -0.42), at(x + 0.016, -0.495, -0.42), at(x + 0.016, -0.44, -0.42), at(x - 0.016, -0.44, -0.42)],
                [at(x - 0.016, -0.452, -0.15), at(x + 0.016, -0.452, -0.15), at(x + 0.016, -0.43, -0.15), at(x - 0.016, -0.43, -0.15)],
            );
        }
        mesh.paint(Material::Panel);
        for x in [-0.18_f32, 0.18] {
            for z in [-0.235_f32, -0.195] {
                mesh.block([x - 0.06, -0.456, z - 0.008], [x + 0.06, -0.43, z + 0.008]);
            }
        }
        mesh.block([-0.045, -0.455, -0.25], [0.045, -0.43, -0.17]);
        // Louvers and hatches over the engines.
        mesh.paint(Material::Panel);
        for y in [-0.27_f32, -0.24, -0.21] {
            mesh.block([-0.1, y - 0.01, -0.14], [0.1, y + 0.01, -0.13]);
        }
        mesh.block([-0.055, -0.41, -0.14], [0.055, -0.34, -0.13]);
    });
}

/// Rampart's keep, turning to its target: a buttressed tower that narrows and then steps out
/// again into a walled gallery, a bridge with windows all round over that, a rangefinder as wide as the
/// tower across its crown, and a mast of radars behind.
pub fn rampart_citadel(mesh: &mut MeshBuilder) {
    let eight = |half: f32, back: f32, front: f32, cut: f32| [[-half + cut, back], [half - cut, back], [half, back + cut], [half, front - cut], [half - cut, front], [-half + cut, front], [-half, front - cut], [-half, back + cut]];
    mesh.paint(Material::Hull);
    mesh.prism(&eight(0.15, -0.17, 0.16, 0.05), [-0.25, -0.02], [1.0, 0.74]);
    // The gallery, out over the tower on all sides, with a wall round it.
    mesh.prism(&eight(0.135, -0.15, 0.14, 0.045), [-0.045, -0.01], [0.84, 1.0]);
    mesh.prism(&eight(0.135, -0.15, 0.14, 0.045), [-0.01, 0.008], [1.0, 1.0]);
    mesh.paint(Material::Trim);
    mesh.prism(&eight(0.138, -0.153, 0.143, 0.046), [-0.03, 0.0], [0.95, 1.0]);
    // The bridge: windows all the way round under a heavy, sloping roof.
    mesh.paint(Material::Hull);
    mesh.prism(&eight(0.088, -0.09, 0.1, 0.03), [0.008, 0.05], [1.0, 0.96]);
    mesh.paint(Material::Glass);
    mesh.prism(&eight(0.086, -0.088, 0.098, 0.03), [0.05, 0.074], [0.98, 1.0]);
    mesh.paint(Material::Hull);
    mesh.prism(&eight(0.098, -0.1, 0.112, 0.034), [0.074, 0.1], [1.0, 0.74]);
    mesh.paint(Material::Trim);
    mesh.block([-0.06, -0.055, 0.098], [0.06, 0.06, 0.106]);
    // The rangefinder: a long armored arm across the crown, a lens at each end.
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, 0.01], [0.1, 0.13], [0.036, 0.03], 8);
    mesh.beam([-0.2, 0.01, 0.142], [0.2, 0.01, 0.142], 0.018, 0.014);
    for x in [-0.21_f32, 0.21] {
        mesh.paint(Material::Hull);
        mesh.bevel([x - 0.032, -0.03, 0.118], [x + 0.032, 0.045, 0.168], 0.012);
        mesh.paint(Material::Glass);
        mesh.block([x - 0.02, 0.045, 0.13], [x + 0.02, 0.052, 0.156]);
    }
    // The mast, with a broad radar panel on it, leaning back.
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, -0.115], [0.0, 0.27], [0.018, 0.009], 6);
    mesh.paint(Material::Panel);
    mesh.cuboid(
        [Vec3::new(-0.095, -0.105, 0.165), Vec3::new(0.095, -0.105, 0.165), Vec3::new(0.095, -0.09, 0.165), Vec3::new(-0.095, -0.09, 0.165)],
        [Vec3::new(-0.08, -0.125, 0.24), Vec3::new(0.08, -0.125, 0.24), Vec3::new(0.08, -0.11, 0.24), Vec3::new(-0.08, -0.11, 0.24)],
    );
    mesh.detail(|mesh| {
        // Buttresses up the tower's faces, and slits between them.
        for side in [-1.0_f32, 1.0] {
            mesh.paint(Material::Hull);
            let at = |out: f32, y: f32, z: f32| Vec3::new(side * out, y, z);
            for y in [-0.09_f32, -0.005, 0.08] {
                mesh.cuboid(
                    [at(0.13, y - 0.014, -0.25), at(0.172, y - 0.014, -0.25), at(0.172, y + 0.014, -0.25), at(0.13, y + 0.014, -0.25)],
                    [at(0.09, y - 0.012, -0.05), at(0.122, y - 0.012, -0.05), at(0.122, y + 0.012, -0.05), at(0.09, y + 0.012, -0.05)],
                );
            }
            mesh.paint(Material::Glass);
            for y in [-0.048_f32, 0.038] {
                mesh.block([side * 0.124 - 0.012, y - 0.02, -0.12], [side * 0.124 + 0.012, y + 0.02, -0.105]);
            }
            // The gallery's merlons, and a searchlight at each front corner.
            mesh.paint(Material::Hull);
            for y in [-0.08_f32, -0.03, 0.02, 0.07] {
                mesh.block([side * 0.128 - 0.007, y - 0.015, 0.008], [side * 0.128 + 0.007, y + 0.015, 0.032]);
            }
            for y in [-0.143_f32, 0.133] {
                mesh.block([side * 0.05 - 0.018, y - 0.007, 0.008], [side * 0.05 + 0.018, y + 0.007, 0.032]);
            }
            mesh.paint(Material::Metal);
            mesh.rod([side * 0.1, 0.1, 0.028], [side * 0.1, 0.13, 0.03], 0.016);
            mesh.paint(Material::Glow);
            mesh.block([side * 0.1 - 0.01, 0.13, 0.02], [side * 0.1 + 0.01, 0.133, 0.04]);
            // Stays to the mast, and an aerial either side of it.
            mesh.paint(Material::Metal);
            mesh.rod([side * 0.07, -0.13, 0.0], [0.0, -0.115, 0.17], 0.006);
            mesh.rod([side * 0.09, -0.12, 0.0], [side * 0.105, -0.14, 0.3], 0.004);
        }
        // The gate in its front, over the deck.
        mesh.paint(Material::Panel);
        mesh.block([-0.04, 0.13, -0.24], [0.04, 0.162, -0.15]);
        mesh.paint(Material::Metal);
        mesh.rod([-0.05, -0.115, 0.255], [0.05, -0.115, 0.255], 0.006);
    });
}

/// A huge howitzer in an angular house, as wide as a heavy tank: a sloped face with a mantlet, the
/// team's color down its roof, shells stowed in the bustle behind, and one long barrel as thick as
/// a tank's turret between two recoil cylinders, with a heavy muzzle brake, raised to lob, which
/// kicks back as it fires.
pub fn rampart_gun(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, -0.01], [0.0, 0.022], [0.078, 0.074], 10);
    mesh.paint(Material::Hull);
    let house = [[-0.062, -0.085], [0.062, -0.085], [0.084, -0.05], [0.084, 0.03], [0.05, 0.08], [-0.05, 0.08], [-0.084, 0.03], [-0.084, -0.05]];
    mesh.paint(Material::Trim);
    mesh.prism(&house, [0.02, 0.042], [0.98, 1.03]);
    mesh.paint(Material::Hull);
    mesh.prism(&house, [0.042, 0.096], [1.0, 0.76]);
    // The bustle, hung out behind.
    mesh.bevel([-0.05, -0.115, 0.034], [0.05, -0.06, 0.084], 0.012);
    // The team's color: a broad stripe over the roof, either side of the gun.
    mesh.paint(Material::Trim);
    for side in [-1.0_f32, 1.0] {
        mesh.half(side, &[[0.014, -0.066], [0.046, -0.066], [0.066, -0.04], [0.066, 0.024], [0.04, 0.062], [0.014, 0.062]], [0.09, 0.103], [1.0, 0.95]);
    }
    let pivot = [0.0, 0.06, 0.055];
    // A round of the barrel at `y`, `half` as wide, along its slope up from the pivot, or `up` over it.
    let round = |y: f32, half: f32, up: f32| [y, half, half, 0.055 + (y - 0.06) * (0.095 / 0.27) + up];
    // The mantlet the barrel comes through.
    mesh.paint(Material::Hull);
    mesh.body(0.0, &[round(0.04, 0.05, 0.0), round(0.1, 0.044, 0.0)], 8);
    mesh.paint(Material::Metal);
    mesh.moving(motion::RECOIL, pivot, |mesh| {
        mesh.body(0.0, &[round(0.06, 0.028, 0.0), round(0.33, 0.022, 0.0)], 8);
        // A sleeve at the breech, a band down the barrel, and the muzzle brake in two rings.
        mesh.body(0.0, &[round(0.08, 0.039, 0.0), round(0.18, 0.034, 0.0)], 8);
        mesh.body(0.0, &[round(0.225, 0.031, 0.0), round(0.24, 0.031, 0.0)], 8);
        mesh.body(0.0, &[round(0.278, 0.034, 0.0), round(0.296, 0.036, 0.0)], 8);
        mesh.body(0.0, &[round(0.306, 0.036, 0.0), round(0.326, 0.038, 0.0)], 8);
        // A recoil cylinder either side of it.
        for x in [-0.034_f32, 0.034] {
            mesh.body(x, &[round(0.08, 0.013, 0.02), round(0.215, 0.012, 0.016)], 6);
        }
        // The bore, black, in the muzzle.
        mesh.paint(Material::Glass);
        mesh.body(0.0, &[round(0.32, 0.026, 0.0), round(0.3295, 0.026, 0.0)], 8);
    });
    mesh.flash([0.0, 0.335, 0.152], 0.045);
    mesh.detail(|mesh| {
        // A sight on the roof, bolted plates on the cheeks, the bustle's shells, and grab rails.
        mesh.paint(Material::Metal);
        mesh.bevel([-0.014, -0.05, 0.096], [0.014, -0.02, 0.116], 0.005);
        mesh.paint(Material::Glass);
        mesh.block([-0.01, -0.02, 0.101], [0.01, -0.017, 0.111]);
        for side in [-1.0_f32, 1.0] {
            mesh.paint(Material::Panel);
            mesh.block([side * 0.082 - 0.006, -0.04, 0.036], [side * 0.082 + 0.006, 0.022, 0.064]);
            mesh.paint(Material::Metal);
            mesh.rod([side * 0.03, -0.1, 0.09], [side * 0.03, -0.065, 0.09], 0.01);
            mesh.rod([side * 0.01, -0.1, 0.09], [side * 0.01, -0.065, 0.09], 0.01);
            mesh.rod([side * 0.06, -0.09, 0.05], [side * 0.075, -0.1, 0.13], 0.003);
        }
        mesh.paint(Material::Hull);
        for y in [0.0_f32, 0.03] {
            mesh.block([-0.018, y - 0.008, 0.094], [0.018, y + 0.008, 0.102]);
        }
    });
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
    mesh.detail(|mesh| {
        // Plates stood off the shoulders and the chest, a radiator and four stacks on its back, brakes at
        // the guns' muzzles, jacks at the waist, and an aerial.
        mesh.paint(Material::Hull);
        for side in [-1.0_f32, 1.0] {
            mesh.bevel([side * 0.4 - 0.085, -0.15, 0.3], [side * 0.4 + 0.085, 0.13, 0.345], 0.02);
            mesh.bevel([side * 0.485 - 0.012, -0.14, 0.09], [side * 0.485 + 0.012, 0.13, 0.27], 0.008);
        }
        mesh.bevel([-0.13, 0.17, 0.13], [0.13, 0.225, 0.28], 0.02);
        mesh.paint(Material::Panel);
        for z in [0.13_f32, 0.18, 0.23] {
            mesh.block([-0.15, -0.205, z - 0.015], [0.15, -0.165, z + 0.015]);
        }
        for side in [-1.0_f32, 1.0] {
            mesh.block([side * 0.4 - 0.06, -0.1, 0.343], [side * 0.4 + 0.06, -0.04, 0.352]);
        }
        mesh.paint(Material::Metal);
        for x in [-0.19_f32, -0.12, 0.12, 0.19] {
            mesh.rod([x, -0.17, 0.26], [x, -0.21, 0.42], 0.024);
        }
        for side in [-1.0_f32, 1.0] {
            mesh.rod([side * 0.13, 0.06, -0.04], [side * 0.22, 0.09, 0.12], 0.018);
        }
        mesh.moving(motion::RECOIL, [0.0, 0.16, 0.14], |mesh| {
            for x in [-0.4_f32, 0.4] {
                mesh.body(x, &[[0.42, 0.062, 0.062, 0.14], [0.485, 0.062, 0.062, 0.14]], 6);
            }
        });
        mesh.beam([0.28, -0.14, 0.32], [0.31, -0.19, 0.49], 0.005, 0.005);
    });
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
    mesh.detail(|mesh| {
        // The cab's roof hatch and lamps, a spare wheel and lockers along the bed, and exhausts behind it.
        headlamps(mesh, 0.09, 0.488, -0.28);
        mesh.paint(Material::Panel);
        mesh.block([-0.06, 0.33, -0.125], [0.06, 0.43, -0.11]);
        for side in [-1.0_f32, 1.0] {
            mesh.block([side * 0.143 - 0.004, 0.32, -0.24], [side * 0.143 + 0.004, 0.42, -0.15]);
        }
        mesh.paint(Material::Hull);
        for x in [-0.165_f32, 0.165] {
            for y in [-0.36_f32, -0.2, 0.08, 0.2] {
                mesh.bevel([x - 0.032, y - 0.06, -0.32], [x + 0.032, y + 0.06, -0.255], 0.01);
            }
        }
        mesh.paint(Material::Metal);
        for x in [-0.115_f32, 0.115] {
            mesh.rod([x, 0.272, -0.28], [x, 0.272, -0.04], 0.018);
        }
    });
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

/// An outline with its four corners cut, `half` wide, from `back` to `front`.
fn cut_plate(half: f32, back: f32, front: f32, cut: f32) -> [[f32; 2]; 8] {
    [[-half + cut, back], [half - cut, back], [half, back + cut], [half, front - cut], [half - cut, front], [-half + cut, front], [-half, front - cut], [-half, back + cut]]
}

/// The legs of the Garrison's T4 bots: two pillars, each a square column of plate on a foot like a
/// bridge's footing.
pub fn great_walker_legs(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Metal);
    mesh.beam([-0.25, 0.0, -0.06], [0.25, 0.0, -0.06], 0.075, 0.06);
    mesh.paint(Material::Hull);
    mesh.prism(&cut_plate(0.12, -0.13, 0.14, 0.03), [-0.15, 0.0], [0.7, 1.0]);
    for side in [-1.0_f32, 1.0] {
        let hip = [0.23 * side, 0.0, -0.05];
        let (knee, ankle) = ([0.265 * side, 0.09, -0.22], [0.27 * side, -0.02, -0.42]);
        mesh.moving(motion::SWING, hip, |mesh| {
            // The thigh and the shin: thick plate over a dark joint.
            mesh.paint(Material::Metal);
            mesh.beam(hip, knee, 0.075, 0.06);
            mesh.beam(knee, ankle, 0.062, 0.055);
            mesh.rod([ankle[0], -0.11, -0.42], [hip[0] + 0.02 * side, -0.08, -0.1], 0.02);
            mesh.paint(Material::Hull);
            mesh.beam([0.236 * side, 0.02, -0.065], [0.26 * side, 0.085, -0.175], 0.098, 0.082);
            mesh.prism(&cut_plate(0.105, -0.085, 0.115, 0.025).map(|[x, y]| [x + ankle[0], y]), [-0.44, -0.27], [1.0, 0.86]);
            // The knee, in the team's color, a square block of plate standing out over the shin.
            mesh.paint(Material::Trim);
            mesh.bevel([knee[0] - 0.09, 0.08, -0.285], [knee[0] + 0.09, 0.175, -0.165], 0.025);
            // The foot, and three square toes.
            mesh.paint(Material::Metal);
            mesh.prism(&cut_plate(0.135, -0.17, 0.18, 0.03).map(|[x, y]| [x + ankle[0], y]), [-0.5, -0.465], [1.0, 1.0]);
            mesh.paint(Material::Hull);
            mesh.prism(&cut_plate(0.13, -0.165, 0.175, 0.03).map(|[x, y]| [x + ankle[0], y]), [-0.465, -0.415], [1.0, 0.8]);
            for toe in [-0.085_f32, 0.0, 0.085] {
                mesh.bevel([ankle[0] + toe - 0.036, 0.13, -0.5], [ankle[0] + toe + 0.036, 0.235, -0.435], 0.015);
            }
        });
    }
    mesh.detail(|mesh| {
        for side in [-1.0_f32, 1.0] {
            let hip = [0.23 * side, 0.0, -0.05];
            mesh.moving(motion::SWING, hip, |mesh| {
                mesh.paint(Material::Trim);
                mesh.block([side * 0.374 - 0.006, -0.045, -0.42], [side * 0.374 + 0.006, 0.075, -0.33]);
                mesh.paint(Material::Panel);
                for z in [-0.4_f32, -0.36, -0.32] {
                    mesh.block([side * 0.27 - 0.05, 0.1, z - 0.01], [side * 0.27 + 0.05, 0.118, z + 0.01]);
                }
            });
        }
    });
}

/// The Drophammer: one block of a body that carries one colossal gun over its right shoulder, as
/// long as it is tall, with a slab of armor on its left arm to stand behind while it loads.
pub fn drophammer(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Metal);
    mesh.prism(&cut_plate(0.14, -0.13, 0.13, 0.04), [-0.05, 0.04], [1.0, 1.1]);
    // The trunk: broader as it rises, then drawn in to a flat roof.
    mesh.paint(Material::Hull);
    mesh.prism(&cut_plate(0.25, -0.22, 0.2, 0.06), [0.03, 0.2], [0.74, 1.0]);
    mesh.prism(&cut_plate(0.25, -0.22, 0.2, 0.06), [0.2, 0.37], [1.0, 0.86]);
    // Its breastplate, in the team's color, and the furnace grille under it.
    mesh.paint(Material::Trim);
    let at = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
    mesh.cuboid([at(-0.17, 0.17, 0.2), at(0.12, 0.17, 0.2), at(0.12, 0.225, 0.2), at(-0.17, 0.225, 0.2)], [at(-0.14, 0.14, 0.355), at(0.09, 0.14, 0.355), at(0.09, 0.19, 0.355), at(-0.14, 0.19, 0.355)]);
    mesh.paint(Material::Glow);
    for z in [0.09_f32, 0.12, 0.15] {
        mesh.block([-0.09, 0.15, z - 0.008], [0.09, 0.178 + (z - 0.09) * 0.25, z + 0.008]);
    }
    // The bridge: a low armored box left of the gun, one slit of glass across it.
    mesh.paint(Material::Hull);
    mesh.prism(&cut_plate(0.09, -0.09, 0.12, 0.025).map(|[x, y]| [x - 0.07, y + 0.03]), [0.36, 0.41], [1.0, 1.0]);
    mesh.paint(Material::Glass);
    mesh.prism(&cut_plate(0.086, -0.086, 0.116, 0.025).map(|[x, y]| [x - 0.07, y + 0.03]), [0.41, 0.432], [1.0, 1.0]);
    mesh.paint(Material::Hull);
    mesh.prism(&cut_plate(0.098, -0.1, 0.13, 0.028).map(|[x, y]| [x - 0.07, y + 0.03]), [0.432, 0.475], [1.0, 0.8]);
    // The cradle the gun lies in: two cheeks of plate on the right shoulder, on a buttress.
    mesh.paint(Material::Metal);
    mesh.block([0.09, -0.16, 0.34], [0.31, 0.12, 0.385]);
    mesh.paint(Material::Hull);
    for x in [0.062_f32, 0.338] {
        mesh.cuboid([at(x - 0.02, -0.17, 0.3), at(x + 0.02, -0.17, 0.3), at(x + 0.02, 0.13, 0.3), at(x - 0.02, 0.13, 0.3)], [at(x - 0.02, -0.1, 0.535), at(x + 0.02, -0.1, 0.535), at(x + 0.02, 0.06, 0.535), at(x - 0.02, 0.06, 0.535)]);
    }
    mesh.bevel([0.22, -0.16, 0.1], [0.36, 0.12, 0.31], 0.04);
    mesh.paint(Material::Trim);
    mesh.block([0.354, -0.1, 0.14], [0.366, 0.07, 0.27]);
    mesh.block([0.354, -0.07, 0.4], [0.364, 0.03, 0.51]);
    // The left shoulder, square and broad, for the flak to stand on.
    mesh.paint(Material::Hull);
    mesh.prism(&cut_plate(0.115, -0.17, 0.13, 0.03).map(|[x, y]| [x - 0.31, y]), [0.2, 0.34], [0.85, 1.0]);
    mesh.paint(Material::Trim);
    mesh.prism(&cut_plate(0.115, -0.17, 0.13, 0.03).map(|[x, y]| [x - 0.31, y]), [0.34, 0.385], [1.0, 0.86]);
    mesh.paint(Material::Metal);
    mesh.frustum([-0.3, -0.04], [0.38, 0.405], [0.06, 0.05], 8);
    // The arm under it, and the slab it holds before it.
    mesh.beam([-0.34, -0.02, 0.24], [-0.36, 0.0, 0.06], 0.045, 0.05);
    mesh.beam([-0.36, -0.03, 0.05], [-0.37, 0.22, 0.05], 0.04, 0.045);
    mesh.paint(Material::Hull);
    let slab = |y: f32, out: f32, z: [f32; 2]| ([at(-0.47 - out, y, z[0]), at(-0.2 + out, y, z[0]), at(-0.2 + out, y + 0.05, z[0]), at(-0.47 - out, y + 0.05, z[0])], [at(-0.49 - out, y - 0.03, z[1]), at(-0.18 + out, y - 0.03, z[1]), at(-0.18 + out, y + 0.03, z[1]), at(-0.49 - out, y + 0.03, z[1])]);
    let (bottom, top) = slab(0.24, 0.0, [-0.22, 0.24]);
    mesh.cuboid(bottom, top);
    mesh.paint(Material::Trim);
    let (bottom, top) = slab(0.258, -0.055, [-0.14, 0.18]);
    mesh.cuboid(bottom, top);
    // Its engines behind: a block of radiators, two square stacks, and the magazine under the breech.
    mesh.paint(Material::Hull);
    mesh.bevel([-0.21, -0.31, 0.07], [0.05, -0.19, 0.32], 0.03);
    mesh.paint(Material::Panel);
    mesh.bevel([0.07, -0.34, 0.06], [0.33, -0.18, 0.3], 0.03);
    mesh.paint(Material::Metal);
    for x in [-0.16_f32, -0.05] {
        mesh.block([x - 0.03, -0.29, 0.31], [x + 0.03, -0.23, 0.52]);
        mesh.paint(Material::Glow);
        mesh.block([x - 0.02, -0.28, 0.52], [x + 0.02, -0.24, 0.525]);
        mesh.paint(Material::Metal);
    }
    mesh.detail(|mesh| {
        mesh.paint(Material::Panel);
        for z in [0.13_f32, 0.18, 0.23, 0.28] {
            mesh.block([-0.18, -0.322, z - 0.014], [0.02, -0.3, z + 0.014]);
        }
        mesh.paint(Material::Metal);
        for z in [0.12_f32, 0.18, 0.24] {
            mesh.rod([0.1, -0.35, z], [0.3, -0.35, z], 0.022);
        }
        for x in [-0.44_f32, -0.23] {
            for z in [-0.17_f32, 0.2] {
                mesh.block([x - 0.013, 0.27, z - 0.013], [x + 0.013, 0.3, z + 0.013]);
            }
        }
        mesh.rod([-0.15, 0.0, 0.47], [-0.16, -0.05, 0.68], 0.005);
        mesh.rod([-0.2, -0.16, 0.36], [-0.21, -0.2, 0.6], 0.005);
    });
}

/// The Drophammer's gun, about its trunnions: a square barrel as thick as a tank, stepped down
/// from a breech like a safe to a slotted brake.
pub fn drophammer_gun(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Metal);
    mesh.beam([-0.125, 0.0, 0.0], [0.125, 0.0, 0.0], 0.05, 0.05);
    mesh.moving(motion::RECOIL, [0.0; 3], |mesh| {
        mesh.paint(Material::Hull);
        mesh.beam([0.0, -0.36, 0.0], [0.0, 0.14, 0.0], 0.1, 0.1);
        mesh.paint(Material::Trim);
        mesh.block([-0.07, -0.3, 0.098], [0.07, 0.1, 0.112]);
        mesh.paint(Material::Metal);
        mesh.beam([0.0, -0.4, 0.0], [0.0, -0.36, 0.0], 0.07, 0.07);
        mesh.beam([0.0, 0.14, 0.0], [0.0, 0.42, 0.0], 0.08, 0.08);
        mesh.beam([0.0, 0.42, 0.0], [0.0, 0.8, 0.0], 0.062, 0.062);
        for y in [0.2_f32, 0.4] {
            mesh.beam([0.0, y - 0.02, 0.0], [0.0, y + 0.02, 0.0], 0.092, 0.092);
        }
        mesh.paint(Material::Hull);
        mesh.beam([0.0, 0.7, 0.0], [0.0, 0.76, 0.0], 0.092, 0.09);
        mesh.beam([0.0, 0.79, 0.0], [0.0, 0.88, 0.0], 0.096, 0.094);
        mesh.paint(Material::Trim);
        mesh.beam([0.0, 0.55, 0.0], [0.0, 0.62, 0.0], 0.067, 0.067);
        mesh.paint(Material::Glass);
        mesh.beam([0.0, 0.87, 0.0], [0.0, 0.884, 0.0], 0.055, 0.055);
        // The recoil cylinders over the barrel.
        mesh.paint(Material::Metal);
        for x in [-0.045_f32, 0.045] {
            mesh.rod([x, 0.1, 0.1], [x, 0.38, 0.1], 0.022);
        }
    });
    mesh.flash([0.0, 0.9, 0.0], 0.12);
}

/// The Gatehouse: a broad wall of a body with a barred gate in its breast between two square
/// towers, two flak guns on each tower's roof, and a gun for each arm.
pub fn gatehouse(mesh: &mut MeshBuilder) {
    let at = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
    mesh.paint(Material::Metal);
    mesh.prism(&cut_plate(0.15, -0.14, 0.14, 0.04), [-0.05, 0.03], [1.0, 1.15]);
    // The wall between the towers, and the gate in it, lit behind its bars.
    mesh.paint(Material::Hull);
    mesh.prism(&cut_plate(0.2, -0.2, 0.16, 0.04), [0.02, 0.36], [0.9, 1.0]);
    mesh.paint(Material::Glow);
    mesh.block([-0.09, 0.15, 0.06], [0.09, 0.166, 0.25]);
    mesh.paint(Material::Metal);
    for x in [-0.075_f32, -0.025, 0.025, 0.075] {
        mesh.block([x - 0.011, 0.16, 0.05], [x + 0.011, 0.19, 0.26]);
    }
    for z in [0.11_f32, 0.18] {
        mesh.block([-0.1, 0.16, z - 0.01], [0.1, 0.186, z + 0.01]);
    }
    // The lintel over it in the team's color, and the bridge above.
    mesh.paint(Material::Trim);
    mesh.cuboid([at(-0.13, 0.13, 0.26), at(0.13, 0.13, 0.26), at(0.13, 0.22, 0.26), at(-0.13, 0.22, 0.26)], [at(-0.13, 0.11, 0.355), at(0.13, 0.11, 0.355), at(0.13, 0.18, 0.355), at(-0.13, 0.18, 0.355)]);
    mesh.paint(Material::Hull);
    mesh.prism(&cut_plate(0.12, -0.12, 0.15, 0.03), [0.36, 0.385], [1.0, 1.0]);
    mesh.paint(Material::Glass);
    mesh.prism(&cut_plate(0.114, -0.114, 0.144, 0.03), [0.385, 0.41], [1.0, 1.0]);
    mesh.paint(Material::Hull);
    mesh.prism(&cut_plate(0.126, -0.126, 0.156, 0.03), [0.41, 0.45], [1.0, 0.82]);
    for side in [-1.0_f32, 1.0] {
        let tower = |half: f32, cut: f32| cut_plate(half, -half * 1.75 - 0.03, half * 1.75 - 0.03, cut).map(|[x, y]| [x + 0.25 * side, y]);
        // The tower: square, broad at the foot, its head standing out over its walls.
        mesh.paint(Material::Hull);
        mesh.prism(&tower(0.115, 0.025), [0.0, 0.4], [1.05, 0.92]);
        mesh.paint(Material::Trim);
        mesh.prism(&tower(0.125, 0.025), [0.4, 0.44], [0.92, 1.0]);
        mesh.paint(Material::Hull);
        mesh.prism(&tower(0.125, 0.025), [0.44, 0.475], [1.0, 1.0]);
        // A shutter of the team's color down each tower's face.
        mesh.paint(Material::Trim);
        mesh.cuboid([at(side * 0.25 - 0.06, 0.15, 0.06), at(side * 0.25 + 0.06, 0.15, 0.06), at(side * 0.25 + 0.06, 0.19, 0.06), at(side * 0.25 - 0.06, 0.19, 0.06)], [at(side * 0.25 - 0.055, 0.14, 0.33), at(side * 0.25 + 0.055, 0.14, 0.33), at(side * 0.25 + 0.055, 0.172, 0.33), at(side * 0.25 - 0.055, 0.172, 0.33)]);
        mesh.paint(Material::Metal);
        for y in [0.08_f32, -0.14] {
            mesh.frustum([side * 0.25, y], [0.47, 0.5], [0.06, 0.05], 8);
        }
        // The shoulder each gun hangs from, under a plate.
        mesh.beam([side * 0.3, 0.02, 0.13], [side * 0.46, 0.02, 0.13], 0.06, 0.06);
        mesh.paint(Material::Hull);
        mesh.cuboid([at(side * 0.43 - 0.09, -0.18, 0.235), at(side * 0.43 + 0.09, -0.18, 0.235), at(side * 0.43 + 0.09, 0.18, 0.235), at(side * 0.43 - 0.09, 0.18, 0.235)], [at(side * 0.42 - 0.07, -0.14, 0.31), at(side * 0.42 + 0.07, -0.14, 0.31), at(side * 0.42 + 0.07, 0.14, 0.31), at(side * 0.42 - 0.07, 0.14, 0.31)]);
        mesh.paint(Material::Trim);
        mesh.block([side * 0.42 - 0.055, -0.12, 0.305], [side * 0.42 + 0.055, 0.12, 0.318]);
        // Merlons round the tower's head.
        mesh.paint(Material::Hull);
        for y in [-0.21_f32, -0.11, -0.01, 0.09, 0.16] {
            mesh.block([side * 0.36 - 0.012, y - 0.022, 0.475], [side * 0.36 + 0.012, y + 0.022, 0.51]);
        }
        for x in [-0.08_f32, 0.0, 0.08] {
            mesh.block([side * 0.25 + x - 0.022, 0.165, 0.475], [side * 0.25 + x + 0.022, 0.189, 0.51]);
        }
        mesh.paint(Material::Metal);
        mesh.block([side * 0.09 - 0.03, -0.29, 0.28], [side * 0.09 + 0.03, -0.22, 0.52]);
    }
    mesh.paint(Material::Panel);
    mesh.bevel([-0.17, -0.29, 0.06], [0.17, -0.18, 0.29], 0.03);
    mesh.detail(|mesh| {
        mesh.paint(Material::Glass);
        for side in [-1.0_f32, 1.0] {
            for z in [0.2_f32, 0.29] {
                mesh.block([side * 0.363 - 0.006, -0.05, z + 0.05], [side * 0.363 + 0.006, 0.05, z + 0.065]);
            }
        }
        mesh.paint(Material::Metal);
        for z in [0.12_f32, 0.17, 0.22] {
            mesh.block([-0.14, -0.302, z - 0.012], [0.14, -0.28, z + 0.012]);
        }
        mesh.rod([0.0, -0.08, 0.44], [0.0, -0.1, 0.7], 0.007);
        mesh.rod([-0.05, -0.095, 0.63], [0.05, -0.095, 0.63], 0.005);
    });
}

/// One of the Gatehouse's guns: a short square barrel out of a block as big as a heavy tank.
pub fn gatehouse_gun(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Hull);
    mesh.bevel([-0.085, -0.24, -0.095], [0.085, 0.16, 0.085], 0.025);
    mesh.paint(Material::Trim);
    for x in [-0.087_f32, 0.087] {
        mesh.block([x - 0.006, -0.17, -0.05], [x + 0.006, 0.09, 0.05]);
    }
    mesh.moving(motion::RECOIL, [0.0; 3], |mesh| {
        mesh.paint(Material::Metal);
        mesh.beam([0.0, 0.14, 0.0], [0.0, 0.5, 0.0], 0.05, 0.05);
        mesh.beam([0.0, 0.14, 0.0], [0.0, 0.28, 0.0], 0.066, 0.066);
        mesh.paint(Material::Hull);
        mesh.beam([0.0, 0.43, 0.0], [0.0, 0.53, 0.0], 0.07, 0.068);
        mesh.paint(Material::Glass);
        mesh.beam([0.0, 0.52, 0.0], [0.0, 0.534, 0.0], 0.04, 0.04);
    });
    mesh.flash([0.0, 0.545, 0.0], 0.08);
}
