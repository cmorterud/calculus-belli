//! Its aircraft, and the turrets under and on them.

use super::super::*;

/// A tiltrotor: a team-colored cargo body with a glazed cockpit and a ramp at the back,
/// stub wings, and a ducted rotor at each wingtip, its blades turning.
pub fn transport(mesh: &mut MeshBuilder) {
    mesh.body(0.0, &[[-0.46, 0.07, 0.06, 0.02], [-0.3, 0.12, 0.11, 0.02], [0.22, 0.13, 0.12, 0.02], [0.38, 0.1, 0.09, 0.0], [0.48, 0.04, 0.04, -0.02]], 8);
    mesh.paint(Material::Glass);
    mesh.body(0.0, &[[0.3, 0.05, 0.03, 0.1], [0.4, 0.07, 0.045, 0.08], [0.46, 0.025, 0.02, 0.04]], 6);
    mesh.paint(Material::Panel);
    mesh.block([-0.08, -0.47, -0.07], [0.08, -0.42, 0.06]);
    mesh.paint(Material::Hull);
    mesh.wings(0.1, 0.24, [-0.08, 0.12], [-0.06, 0.08], [0.022, 0.012], 0.05);
    mesh.fin(0.0, [-0.46, -0.32], 0.1, [-0.46, -0.38], 0.28, 0.015);
    for x in [-0.34_f32, 0.34] {
        mesh.paint(Material::Metal);
        mesh.frustum([x, 0.0], [0.0, 0.1], [0.15, 0.15], 12);
        mesh.paint(Material::Panel);
        mesh.frustum([x, 0.0], [0.1, 0.104], [0.125, 0.125], 12);
        mesh.paint(Material::Trim);
        mesh.moving(motion::SPIN, [x, 0.0, 0.0], |mesh| {
            mesh.block([x - 0.12, -0.018, 0.104], [x + 0.12, 0.018, 0.118]);
            mesh.block([x - 0.018, -0.12, 0.104], [x + 0.018, 0.12, 0.118]);
        });
    }
    mesh.paint(Material::Glow);
    mesh.block([-0.05, 0.43, 0.04], [0.05, 0.45, 0.07]);
}

/// A fighter: a team-colored body tapering to a point, delta wings, and a swept fin.
pub fn aircraft(mesh: &mut MeshBuilder) {
    mesh.body(0.0, &[[-0.46, 0.065, 0.05, 0.0], [-0.2, 0.09, 0.075, 0.0], [0.12, 0.085, 0.07, 0.0], [0.34, 0.05, 0.045, -0.005], [0.5, 0.006, 0.006, -0.01]], 6);
    mesh.paint(Material::Glow);
    mesh.body(0.0, &[[-0.5, 0.05, 0.04, 0.0], [-0.46, 0.062, 0.048, 0.0]], 6);
    mesh.paint(Material::Hull);
    mesh.main_wing(Shape::Aircraft, None);
    mesh.wings(0.05, 0.2, [-0.46, -0.32], [-0.47, -0.42], [0.01, 0.004], 0.0);
    mesh.paint(Material::Trim);
    mesh.fin(0.0, [-0.44, -0.22], 0.05, [-0.47, -0.37], 0.28, 0.012);
    mesh.paint(Material::Glass);
    mesh.body(
        0.0,
        &[
            [0.08, 0.02, 0.012, 0.065],
            [0.16, 0.042, 0.03, 0.07],
            [0.27, 0.03, 0.02, 0.058],
            [0.32, 0.006, 0.005, 0.05],
        ],
        6,
    );
    // Its guns: a cannon in each wing root, fixed to fire ahead.
    mesh.paint(Material::Metal);
    for x in [-0.1_f32, 0.1] {
        mesh.moving(motion::RECOIL, [x, 0.06, -0.02], |mesh| {
            mesh.beam([x, 0.06, -0.02], [x, 0.3, -0.02], 0.01, 0.01)
        });
        mesh.flash([x, 0.31, -0.02], 0.025);
    }
    mesh.detail(|mesh| {
        // Intakes under the wing roots, a missile on each wing, flaps, a spine, and lamps at the tips.
        for side in [-1.0_f32, 1.0] {
            mesh.paint(Material::Hull);
            mesh.bevel([side * 0.1 - 0.032, -0.16, -0.055], [side * 0.1 + 0.032, 0.12, 0.03], 0.014);
            mesh.paint(Material::Glass);
            mesh.block([side * 0.1 - 0.024, 0.12, -0.04], [side * 0.1 + 0.024, 0.124, 0.014]);
            mesh.paint(Material::Panel);
            mesh.block([side * 0.26 - 0.09, -0.4, 0.002], [side * 0.26 + 0.09, -0.36, 0.014]);
            mesh.paint(Material::Metal);
            mesh.body(side * 0.27, &[[-0.32, 0.012, 0.012, -0.035], [-0.06, 0.014, 0.014, -0.035], [0.01, 0.002, 0.002, -0.035]], 5);
            mesh.paint(Material::Glow);
            mesh.block([side * 0.488 - 0.008, -0.38, -0.012], [side * 0.488 + 0.008, -0.34, 0.004]);
        }
        mesh.paint(Material::Panel);
        mesh.bevel([-0.022, -0.2, 0.06], [0.022, 0.08, 0.086], 0.008);
        mesh.paint(Material::Metal);
        mesh.rod([0.0, 0.45, -0.008], [0.0, 0.493, -0.01], 0.006);
        mesh.body(0.0, &[[-0.485, 0.066, 0.052, 0.0], [-0.45, 0.072, 0.057, 0.0]], 8);
    });
}

pub fn scout(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Hull);
    mesh.body(0.0, &[[-0.5, 0.02, 0.02, 0.03], [-0.25, 0.045, 0.045, 0.01], [0.15, 0.06, 0.055, 0.0], [0.38, 0.045, 0.04, -0.01], [0.5, 0.008, 0.008, -0.02]], 6);
    // Long, straight, narrow wings, set high, for loitering over what it watches.
    mesh.wings(0.04, 0.5, [-0.04, 0.08], [-0.02, 0.05], [0.012, 0.005], 0.04);
    mesh.paint(Material::Trim);
    mesh.fin(0.0, [-0.5, -0.38], 0.02, [-0.5, -0.44], 0.13, 0.01);
    mesh.paint(Material::Hull);
    mesh.wings(0.01, 0.17, [-0.5, -0.43], [-0.5, -0.46], [0.008, 0.004], 0.13);
    mesh.paint(Material::Glow);
    mesh.body(0.0, &[[0.18, 0.025, 0.02, 0.045], [0.3, 0.02, 0.015, 0.035]], 6);
    // The radar disc on its pylon, in team colors.
    mesh.paint(Material::Metal);
    mesh.beam([0.0, -0.16, 0.04], [0.0, -0.16, 0.13], 0.012, 0.035);
    mesh.paint(Material::Trim);
    mesh.frustum([0.0, -0.16], [0.13, 0.17], [0.17, 0.17], 14);
}

pub fn fighter_bomber(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Hull);
    mesh.body(0.0, &[[-0.44, 0.07, 0.05, 0.0], [-0.1, 0.09, 0.07, 0.0], [0.2, 0.07, 0.06, 0.0], [0.4, 0.035, 0.035, -0.01], [0.5, 0.006, 0.006, -0.015]], 6);
    // Half a fighter and half a bomber: wings swept back half as far as a fighter's,
    // broad at the root and tapering to the tips, and a swept tailplane.
    mesh.main_wing(Shape::FighterBomber, Some((Material::Trim, 0.4)));
    mesh.wings(0.06, 0.22, [-0.5, -0.36], [-0.5, -0.45], [0.01, 0.004], 0.0);
    mesh.paint(Material::Trim);
    for x in [-0.075_f32, 0.075] {
        mesh.fin(x, [-0.48, -0.3], 0.04, [-0.5, -0.42], 0.22, 0.01);
    }
    mesh.paint(Material::Glow);
    for x in [-0.035_f32, 0.035] {
        mesh.body(x, &[[-0.5, 0.028, 0.028, 0.0], [-0.44, 0.034, 0.034, 0.0]], 6);
    }
    mesh.paint(Material::Glass);
    mesh.body(0.0, &[[0.14, 0.03, 0.02, 0.06], [0.24, 0.045, 0.035, 0.06], [0.34, 0.025, 0.02, 0.04]], 6);
    mesh.paint(Material::Metal);
    // Bombs and napalm canisters under the wings.
    for x in [-0.3_f32, -0.18, 0.18, 0.3] {
        mesh.body(x, &[[-0.24, 0.008, 0.008, -0.055], [-0.18, 0.028, 0.028, -0.055], [-0.02, 0.028, 0.028, -0.055], [0.04, 0.01, 0.01, -0.055]], 6);
    }
    // Its bomb drops from its belly, and its gun against aircraft, its second weapon, is a
    // cannon along each side of its nose.
    mesh.launcher_mouth([0.0, -0.05, -0.07], 0.04);
    mesh.weapon = 1;
    for x in [-0.062_f32, 0.062] {
        mesh.moving(motion::RECOIL, [x, 0.2, 0.0], |mesh| mesh.beam([x, 0.16, 0.005], [x, 0.4, -0.005], 0.012, 0.012));
        mesh.flash([x, 0.415, -0.005], 0.025);
    }
}

/// Twin booms: a short central pod with the torpedo slung under it, straight wings with
/// an engine at the front of each boom, and a team-colored tailplane joining the booms.
/// From above the only aircraft with a hole in its outline.
pub fn torpedo_bomber(mesh: &mut MeshBuilder) {
    // Its torpedo, slung under its belly, drops from there.
    mesh.launcher_mouth([0.0, 0.0, -0.1], 0.04);
    // One deep, slab-sided body from nose to tail: two booms are the Breakers' own.
    let station = |y: f32, half: f32, z: [f32; 2]| [Vec3::new(-half, y, z[0]), Vec3::new(half, y, z[0]), Vec3::new(half, y, z[1]), Vec3::new(-half, y, z[1])];
    mesh.paint(Material::Hull);
    for pair in [(-0.5_f32, 0.022_f32, [0.02_f32, 0.06_f32]), (-0.2, 0.06, [-0.045, 0.08]), (0.28, 0.07, [-0.055, 0.085]), (0.44, 0.05, [-0.04, 0.05]), (0.5, 0.025, [-0.02, 0.02])].windows(2) {
        let [(from, wide, low), (to, narrow, high)] = [pair[0], pair[1]];
        mesh.cuboid(station(from, wide, low), station(to, narrow, high));
    }
    // An engine in a square nacelle under each wing.
    for x in [-0.2_f32, 0.2] {
        mesh.paint(Material::Metal);
        mesh.block([x - 0.036, -0.1, -0.02], [x + 0.036, 0.2, 0.05]);
        mesh.paint(Material::Glow);
        mesh.block([x - 0.024, -0.115, -0.008], [x + 0.024, -0.098, 0.036]);
    }
    // A tall fin, and the tailplane across the top of it.
    mesh.paint(Material::Trim);
    mesh.fin(0.0, [-0.5, -0.34], 0.06, [-0.5, -0.4], 0.2, 0.012);
    mesh.wings(0.0, 0.2, [-0.5, -0.4], [-0.5, -0.42], [0.012, 0.008], 0.2);
    mesh.paint(Material::Hull);
    mesh.main_wing(Shape::TorpedoBomber, None);
    mesh.paint(Material::Trim);
    mesh.wing_tips(0.05, 0.5, [-0.06, 0.12], [-0.03, 0.07], [0.025, 0.008], 0.03, 0.3);
    mesh.paint(Material::Glass);
    mesh.body(0.0, &[[0.3, 0.045, 0.03, 0.07], [0.4, 0.05, 0.035, 0.06], [0.46, 0.02, 0.016, 0.03]], 6);
    mesh.paint(Material::Metal);
    // The torpedo, long, slung under the body, with a team-colored warhead and fins.
    mesh.body(0.0, &[[-0.42, 0.006, 0.006, -0.1], [-0.36, 0.038, 0.038, -0.1], [0.16, 0.038, 0.038, -0.1], [0.2, 0.034, 0.034, -0.1]], 6);
    mesh.paint(Material::Trim);
    mesh.body(0.0, &[[0.2, 0.034, 0.034, -0.1], [0.28, 0.008, 0.008, -0.1]], 6);
    mesh.wings(0.0, 0.065, [-0.42, -0.36], [-0.42, -0.39], [0.004, 0.003], -0.1);
    mesh.paint(Material::Metal);
    mesh.beam([0.0, -0.06, -0.06], [0.0, -0.06, -0.02], 0.01, 0.03);
    mesh.beam([0.0, 0.12, -0.06], [0.0, 0.12, -0.02], 0.01, 0.03);
}

/// A canard delta: a long team-colored body with a long nose, the delta wing set far
/// back, small canard wings near the cockpit, and two engines. From above an arrow,
/// where the interceptor is a triangle.
pub fn air_superiority(mesh: &mut MeshBuilder) {
    mesh.body(0.0, &[[-0.44, 0.05, 0.045, 0.02], [-0.18, 0.07, 0.065, 0.02], [0.1, 0.06, 0.055, 0.0], [0.36, 0.035, 0.035, -0.01], [0.5, 0.005, 0.005, -0.015]], 6);
    for x in [-0.065_f32, 0.065] {
        mesh.paint(Material::Hull);
        mesh.body(x, &[[-0.46, 0.045, 0.04, 0.0], [-0.16, 0.05, 0.045, 0.0], [0.02, 0.03, 0.03, -0.01]], 6);
        mesh.paint(Material::Glow);
        mesh.body(x, &[[-0.5, 0.036, 0.032, 0.0], [-0.46, 0.045, 0.04, 0.0]], 6);
    }
    mesh.paint(Material::Hull);
    mesh.main_wing(Shape::AirSuperiority, Some((Material::Trim, 0.3)));
    mesh.wings(0.04, 0.15, [0.17, 0.3], [0.19, 0.24], [0.01, 0.004], 0.01);
    mesh.paint(Material::Trim);
    for x in [-0.07_f32, 0.07] {
        mesh.fin(x, [-0.46, -0.3], 0.04, [-0.48, -0.4], 0.2, 0.01);
    }
    mesh.paint(Material::Glass);
    mesh.body(
        0.0,
        &[
            [0.2, 0.018, 0.012, 0.05],
            [0.28, 0.035, 0.026, 0.055],
            [0.38, 0.022, 0.016, 0.04],
            [0.42, 0.005, 0.004, 0.03],
        ],
        6,
    );
    // Its guns: a cannon either side of its nose, fixed to fire ahead.
    mesh.paint(Material::Metal);
    for x in [-0.05_f32, 0.05] {
        mesh.moving(motion::RECOIL, [x, 0.1, -0.01], |mesh| {
            mesh.beam([x, 0.1, -0.01], [x, 0.3, -0.012], 0.009, 0.009)
        });
        mesh.flash([x, 0.31, -0.012], 0.022);
    }
}

/// A bomber: a thick team-colored body, straight wings with engines under them, and a glazed nose.
pub fn bomber(mesh: &mut MeshBuilder) {
    mesh.body(
        0.0,
        &[
            [-0.5, 0.03, 0.03, 0.04],
            [-0.3, 0.09, 0.09, 0.01],
            [0.1, 0.14, 0.13, 0.0],
            [0.35, 0.11, 0.1, -0.01],
            [0.48, 0.04, 0.04, -0.02],
        ],
        6,
    );
    // Its bombs drop from its belly.
    mesh.launcher_mouth([0.0, 0.05, -0.12], 0.06);
    mesh.paint(Material::Hull);
    mesh.main_wing(Shape::Bomber, None);
    mesh.wings(0.02, 0.24, [-0.5, -0.38], [-0.48, -0.42], [0.012, 0.004], 0.04);
    mesh.paint(Material::Trim);
    mesh.fin(0.0, [-0.48, -0.3], 0.07, [-0.5, -0.42], 0.3, 0.014);
    for x in [-0.3_f32, 0.3] {
        mesh.paint(Material::Metal);
        mesh.body(x, &[[-0.12, 0.045, 0.04, -0.03], [0.1, 0.055, 0.05, -0.03], [0.27, 0.035, 0.035, -0.03]], 6);
        mesh.paint(Material::Glow);
        mesh.body(x, &[[-0.17, 0.036, 0.03, -0.03], [-0.12, 0.045, 0.04, -0.03]], 6);
    }
    mesh.paint(Material::Glass);
    mesh.body(0.0, &[[0.28, 0.05, 0.025, 0.09], [0.37, 0.065, 0.04, 0.08], [0.45, 0.03, 0.02, 0.04]], 6);
    mesh.paint(Material::Metal);
    mesh.detail(|mesh| {
        // Bomb doors, a dorsal gun, engine lips and props of plate, flaps, and lamps at the tips.
        mesh.paint(Material::Panel);
        mesh.block([-0.06, -0.12, -0.132], [0.06, 0.2, -0.12]);
        for side in [-1.0_f32, 1.0] {
            mesh.block([side * 0.3 - 0.11, -0.045, 0.03], [side * 0.3 + 0.11, -0.012, 0.042]);
            mesh.block([side * 0.3 - 0.02, -0.06, 0.012], [side * 0.3 + 0.02, 0.12, 0.034]);
        }
        mesh.paint(Material::Hull);
        mesh.frustum([0.0, -0.06], [0.11, 0.155], [0.055, 0.04], 8);
        for side in [-1.0_f32, 1.0] {
            mesh.body(side * 0.3, &[[0.24, 0.046, 0.045, -0.03], [0.28, 0.042, 0.041, -0.03]], 8);
        }
        mesh.paint(Material::Metal);
        for x in [-0.016_f32, 0.016] {
            mesh.rod([x, -0.08, 0.14], [x, -0.2, 0.16], 0.009);
        }
        mesh.rod([0.05, 0.12, 0.11], [0.05, 0.08, 0.2], 0.005);
        mesh.paint(Material::Glow);
        for x in [-0.485_f32, 0.485] {
            mesh.block([x - 0.01, 0.06, 0.018], [x + 0.01, 0.1, 0.034]);
        }
    });
}

/// A gunship: a rounded body tapering into a tail boom, stub wings with rocket pods, a
/// canopy at the nose, and a rotor of four slim team-colored blades.
pub fn gunship(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Hull);
    mesh.body(0.0, &[[-0.12, 0.11, 0.1, -0.13], [0.05, 0.15, 0.14, -0.12], [0.28, 0.13, 0.12, -0.13], [0.42, 0.08, 0.08, -0.16], [0.49, 0.02, 0.02, -0.18]], 6);
    mesh.body(0.0, &[[-0.5, 0.025, 0.03, -0.07], [-0.12, 0.06, 0.06, -0.1]], 6);
    mesh.paint(Material::Trim);
    mesh.fin(0.0, [-0.5, -0.4], -0.06, [-0.5, -0.45], 0.1, 0.01);
    mesh.wings(0.02, 0.14, [-0.5, -0.43], [-0.49, -0.45], [0.008, 0.004], -0.07);
    mesh.bevel([-0.06, -0.08, -0.01], [0.06, 0.22, 0.03], 0.015);
    mesh.paint(Material::Hull);
    mesh.wings(0.12, 0.33, [-0.02, 0.12], [0.02, 0.1], [0.02, 0.01], -0.15);
    mesh.paint(Material::Metal);
    for x in [-0.31_f32, 0.31] {
        mesh.body(x, &[[-0.06, 0.028, 0.028, -0.19], [0.17, 0.034, 0.034, -0.19], [0.22, 0.016, 0.016, -0.19]], 6);
    }
    mesh.paint(Material::Glass);
    mesh.body(
        0.0,
        &[
            [0.26, 0.06, 0.03, -0.03],
            [0.36, 0.085, 0.05, -0.07],
            [0.46, 0.035, 0.025, -0.13],
        ],
        6,
    );
    // Its guns are a `Shape::ChinTurret` of their own under its nose, which turns to
    // what it fires at.
    mesh.paint(Material::Metal);
    mesh.moving(motion::SPIN, [0.0; 3], |mesh| {
        mesh.paint(Material::Metal);
        mesh.frustum([0.0, 0.0], [0.03, 0.17], [0.05, 0.04], 6);
        mesh.paint(Material::Trim);
        for index in 0..4 {
            let angle = std::f32::consts::FRAC_PI_4 + index as f32 * std::f32::consts::FRAC_PI_2;
            let (x, y) = (angle.cos(), angle.sin());
            mesh.beam([x * 0.06, y * 0.06, 0.14], [x * 0.47, y * 0.47, 0.14], 0.022, 0.007);
        }
    });
}

pub fn heavy_gunship(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Hull);
    mesh.body(0.0, &[[-0.48, 0.07, 0.07, -0.14], [-0.3, 0.14, 0.13, -0.14], [0.25, 0.14, 0.13, -0.14], [0.4, 0.09, 0.09, -0.17], [0.49, 0.025, 0.025, -0.2]], 6);
    mesh.paint(Material::Trim);
    mesh.bevel([-0.06, -0.34, -0.02], [0.06, 0.32, 0.02], 0.015);
    mesh.fin(0.0, [-0.5, -0.4], -0.08, [-0.5, -0.45], 0.08, 0.012);
    mesh.paint(Material::Hull);
    mesh.wings(0.12, 0.34, [-0.1, 0.06], [-0.07, 0.04], [0.02, 0.01], -0.16);
    // An ammunition pod under each wing tip. Its guns at the ground are a
    // `Shape::ChinTurret` under its nose, and its guns against aircraft a
    // `Shape::DorsalTurret` on its back between the rotors, each of its own, which turn
    // to aim.
    mesh.paint(Material::Metal);
    for x in [-0.32_f32, 0.32] {
        mesh.body(
            x,
            &[
                [-0.14, 0.03, 0.03, -0.2],
                [0.1, 0.036, 0.036, -0.2],
                [0.15, 0.018, 0.018, -0.2],
            ],
            6,
        );
    }
    mesh.paint(Material::Glass);
    mesh.body(
        0.0,
        &[
            [0.28, 0.06, 0.03, -0.06],
            [0.37, 0.08, 0.045, -0.09],
            [0.46, 0.035, 0.025, -0.15],
        ],
        6,
    );
    mesh.paint(Material::Metal);
    // A rotor at each end, on a mast.
    for y in [-0.26_f32, 0.24] {
        mesh.moving(motion::SPIN, [0.0, y, 0.0], |mesh| {
            mesh.paint(Material::Metal);
            mesh.frustum([0.0, y], [-0.02, 0.15], [0.045, 0.035], 6);
            mesh.paint(Material::Trim);
            for index in 0..4 {
                let angle = std::f32::consts::FRAC_PI_4 + index as f32 * std::f32::consts::FRAC_PI_2;
                let (x, dy) = (angle.cos(), angle.sin());
                mesh.beam([x * 0.045, y + dy * 0.045, 0.13], [x * 0.24, y + dy * 0.24, 0.13], 0.018, 0.006);
            }
        });
    }
}

/// The largest aircraft with wings, a heavy jet: one long, slab-sided body of plate, long wings
/// swept back from its shoulders with their outer halves in the team's color, four square engine
/// pods slung ahead of them, two engines to a pod, and one tall, raked fin.
pub fn strategic_bomber(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Hull);
    // The body, flat-sided, its shoulders cut back to a narrower spine.
    let station = |y: f32, half: f32, z: [f32; 2]| [Vec3::new(-half, y, z[0]), Vec3::new(half, y, z[0]), Vec3::new(half, y, z[1]), Vec3::new(-half, y, z[1])];
    let body = [(-0.5_f32, 0.022_f32, [0.0_f32, 0.03_f32], 0.05_f32), (-0.3, 0.05, [-0.045, 0.03], 0.062), (0.26, 0.06, [-0.07, 0.03], 0.068), (0.42, 0.045, [-0.06, 0.008], 0.03), (0.5, 0.018, [-0.04, -0.018], -0.01)];
    for pair in body.windows(2) {
        let [(from, wide, low, crown), (to, narrow, high, brow)] = [pair[0], pair[1]];
        mesh.cuboid(station(from, wide, low), station(to, narrow, high));
        let shoulder = |y: f32, half: f32, z: f32, top: f32| [Vec3::new(-half, y, z), Vec3::new(half, y, z), Vec3::new(half * 0.55, y, top), Vec3::new(-half * 0.55, y, top)];
        mesh.cuboid(shoulder(from, wide, low[1], crown), shoulder(to, narrow, high[1], brow));
    }
    mesh.main_wing(Shape::StrategicBomber, Some((Material::Trim, 0.5)));
    // Its engines, in pairs, each pod hung on a pylon ahead of the wing: a dark intake at its
    // face and two square exhausts behind.
    for (x, y) in [(0.19_f32, 0.1_f32), (0.335, 0.01)] {
        for x in [-x, x] {
            mesh.paint(Material::Hull);
            mesh.block([x - 0.01, y - 0.09, -0.04], [x + 0.01, y + 0.05, 0.012]);
            mesh.paint(Material::Metal);
            mesh.bevel([x - 0.038, y - 0.1, -0.078], [x + 0.038, y + 0.11, -0.03], 0.01);
            mesh.paint(Material::Glass);
            mesh.block([x - 0.03, y + 0.108, -0.07], [x + 0.03, y + 0.114, -0.042]);
            mesh.paint(Material::Glow);
            for engine in [-0.018_f32, 0.018] {
                mesh.block([x + engine - 0.012, y - 0.112, -0.068], [x + engine + 0.012, y - 0.098, -0.044]);
            }
        }
    }
    // The tail: one fin, and a swept tailplane low on the body.
    mesh.paint(Material::Hull);
    mesh.wings(0.03, 0.2, [-0.44, -0.31], [-0.5, -0.44], [0.012, 0.005], 0.015);
    mesh.paint(Material::Trim);
    mesh.fin(0.0, [-0.37, -0.19], 0.055, [-0.47, -0.38], 0.25, 0.011);
    // Its cockpit: a flat windshield across the brow, and a pane down either side.
    mesh.paint(Material::Glass);
    mesh.cuboid(
        [Vec3::new(-0.034, 0.33, 0.045), Vec3::new(0.034, 0.33, 0.045), Vec3::new(0.026, 0.425, 0.02), Vec3::new(-0.026, 0.425, 0.02)],
        [Vec3::new(-0.026, 0.335, 0.072), Vec3::new(0.026, 0.335, 0.072), Vec3::new(0.02, 0.395, 0.055), Vec3::new(-0.02, 0.395, 0.055)],
    );
    // Its bomb: the bay's doors, along its belly, which it drops from.
    mesh.paint(Material::Panel);
    mesh.block([-0.04, -0.2, -0.082], [0.04, 0.16, -0.06]);
    mesh.launcher_mouth([0.0, -0.02, -0.095], 0.04);
    // Its guns against aircraft on its tail, behind the fin's foot, facing aft.
    mesh.dorsal_turret([0.0, -0.41, 0.045], 0.03, true, Material::Hull);
}

pub fn transport_t2(mesh: &mut MeshBuilder) {
    mesh.body(0.0, &[[-0.48, 0.07, 0.06, 0.02], [-0.32, 0.12, 0.11, 0.02], [0.26, 0.12, 0.11, 0.02], [0.4, 0.09, 0.08, 0.0], [0.49, 0.035, 0.035, -0.02]], 8);
    mesh.paint(Material::Glass);
    mesh.body(0.0, &[[0.32, 0.05, 0.03, 0.1], [0.41, 0.07, 0.045, 0.08], [0.47, 0.025, 0.02, 0.04]], 6);
    mesh.paint(Material::Panel);
    mesh.block([-0.08, -0.49, -0.07], [0.08, -0.44, 0.06]);
    mesh.paint(Material::Hull);
    for y in [-0.27_f32, 0.2] {
        mesh.wings(0.1, 0.22, [y - 0.06, y + 0.06], [y - 0.05, y + 0.04], [0.02, 0.012], 0.05);
    }
    mesh.fin(0.0, [-0.48, -0.36], 0.1, [-0.48, -0.42], 0.26, 0.015);
    for x in [-0.34_f32, 0.34] {
        for y in [-0.27_f32, 0.2] {
            mesh.ducted_rotor([x, y], 0.13, true);
        }
    }
    mesh.paint(Material::Glow);
    mesh.block([-0.05, 0.44, 0.04], [0.05, 0.46, 0.07]);
}

pub fn transport_t3(mesh: &mut MeshBuilder) {
    // A wide, flat-topped cargo body, a cockpit at its nose, and a ramp at its tail.
    mesh.paint(Material::Hull);
    mesh.bevel([-0.17, -0.46, -0.1], [0.17, 0.3, 0.1], 0.05);
    mesh.cuboid(
        [Vec3::new(-0.17, 0.3, -0.1), Vec3::new(0.17, 0.3, -0.1), Vec3::new(0.1, 0.48, -0.06), Vec3::new(-0.1, 0.48, -0.06)],
        [Vec3::new(-0.17, 0.3, 0.05), Vec3::new(0.17, 0.3, 0.05), Vec3::new(0.1, 0.48, 0.0), Vec3::new(-0.1, 0.48, 0.0)],
    );
    mesh.paint(Material::Glass);
    mesh.block([-0.09, 0.38, 0.02], [0.09, 0.44, 0.05]);
    mesh.paint(Material::Trim);
    mesh.bevel([-0.12, -0.42, 0.1], [0.12, 0.26, 0.13], 0.02);
    mesh.paint(Material::Panel);
    mesh.block([-0.12, -0.5, -0.08], [0.12, -0.46, 0.06]);
    // A spar either side, carrying three rotors.
    mesh.paint(Material::Hull);
    for y in [-0.3_f32, 0.0, 0.3] {
        mesh.wings(0.17, 0.26, [y - 0.04, y + 0.04], [y - 0.04, y + 0.04], [0.02, 0.02], 0.04);
    }
    mesh.paint(Material::Metal);
    for x in [-0.36_f32, 0.36] {
        mesh.block([x - 0.025, -0.42, 0.02], [x + 0.025, 0.42, 0.06]);
        for y in [-0.3_f32, 0.0, 0.3] {
            mesh.ducted_rotor([x, y], 0.12, false);
        }
    }
    mesh.paint(Material::Glow);
    mesh.block([-0.05, 0.47, -0.04], [0.05, 0.49, -0.01]);
    // Its guns at the ground, a `Shape::ChinTurret` under its nose, and its guns against
    // aircraft, a `Shape::DorsalTurret` on its back behind the cockpit, are drawn on their
    // own, and turn to aim.
    // Its shield: an emitter on a short mast on its back, aft.
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, -0.22], [0.13, 0.19], [0.025, 0.02], 6);
    mesh.paint(Material::Glow);
    mesh.frustum([0.0, -0.22], [0.19, 0.24], [0.075, 0.075], 8);
    mesh.frustum([0.0, -0.22], [0.24, 0.27], [0.06, 0.025], 8);
}

pub fn spy_plane(mesh: &mut MeshBuilder) {
    mesh.body(0.0, &[[-0.5, 0.03, 0.02, 0.0], [-0.2, 0.06, 0.04, 0.0], [0.2, 0.05, 0.035, 0.0], [0.42, 0.025, 0.02, -0.005], [0.5, 0.004, 0.004, -0.01]], 8);
    mesh.paint(Material::Hull);
    mesh.wings(0.04, 0.3, [-0.42, 0.15], [-0.42, -0.3], [0.014, 0.006], 0.0);
    mesh.paint(Material::Metal);
    for x in [-0.15_f32, 0.15] {
        mesh.body(x, &[[-0.46, 0.035, 0.03, 0.01], [-0.1, 0.045, 0.04, 0.01], [0.12, 0.03, 0.03, 0.01]], 8);
    }
    mesh.paint(Material::Hull);
    for x in [-0.15_f32, 0.15] {
        mesh.fin(x, [-0.44, -0.3], 0.04, [-0.44, -0.38], 0.16, 0.008);
    }
    mesh.paint(Material::Glass);
    mesh.body(0.0, &[[0.24, 0.02, 0.012, 0.03], [0.32, 0.025, 0.018, 0.03], [0.38, 0.008, 0.006, 0.02]], 6);
}

/// Hung from its foot, at the top of its box, under the aircraft's nose.
pub fn chin_turret(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, 0.0], [-0.08, 0.0], [0.1, 0.12], 6);
    mesh.paint(Material::Trim);
    mesh.ball([0.0, 0.0, -0.2], 0.16, 7, 4);
    mesh.paint(Material::Glass);
    mesh.block([-0.05, 0.1, -0.16], [0.05, 0.15, -0.11]);
    mesh.paint(Material::Metal);
    for x in [-0.07_f32, 0.07] {
        mesh.moving(motion::RECOIL, [x, 0.0, -0.22], |mesh| {
            mesh.beam([x, 0.0, -0.22], [x, 0.46, -0.22], 0.025, 0.025)
        });
        mesh.flash([x, 0.47, -0.22], 0.05);
    }
}

pub fn dorsal_turret(mesh: &mut MeshBuilder) {
    mesh.dorsal_turret([0.0, 0.0, 0.0], 0.2, false, Material::Hull);
}
