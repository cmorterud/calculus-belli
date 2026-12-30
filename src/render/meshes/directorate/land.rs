//! What it drives and walks: hulls, turrets, legs, and the commander.

use super::super::*;
use super::*;

/// The Directorate's sea T4: a trimaran, a slim round main hull between two long
/// outrigger hulls joined by sealed wing decks, one great teardrop citadel, and over it
/// an arch of ceramic lit along its inside from outrigger to outrigger, its meridian,
/// with an array mast; its two lasers (`Shape::SurveyMeridianLaser`) fore and aft.
pub fn meridian(mesh: &mut MeshBuilder) {
    mesh.survey_hull(&survey_side(0.1, 0.18), 0.04);
    for side in [-1.0_f32, 1.0] {
        let ama = ellipse([side * 0.22, -0.1], [0.045, 0.34], 14);
        mesh.paint(Material::Hull);
        mesh.prism(&ama, [-0.48, -0.4], [0.6, 1.0]);
        mesh.paint(Material::Trim);
        mesh.prism(&ama, [-0.4, -0.37], [1.0, 1.0]);
        mesh.paint(Material::Hull);
        mesh.prism(&ama, [-0.37, -0.32], [1.0, 0.8]);
    }
    // The wing decks, sealed, in the team's color, with gold foil set in them.
    mesh.paint(Material::Trim);
    mesh.prism(&rounded_outline(0.22, [-0.32, 0.1], 0.06), [-0.27, -0.22], [1.0, 0.97]);
    mesh.paint(Material::Panel);
    for side in [-1.0_f32, 1.0] {
        mesh.prism(&ellipse([side * 0.15, -0.11], [0.035, 0.15], 8), [-0.22, -0.215], [1.0, 1.0]);
    }
    mesh.survey_teardrop(0.1, [-0.22, 0.14], 0.0);
    mesh.survey_teardrop(0.068, [-0.17, 0.1], 0.12);
    // The meridian: an arch across the ship, ceramic outside, light inside.
    const SEGMENTS: usize = 8;
    let (y, half, rise) = (-0.05_f32, 0.22_f32, 0.5_f32);
    let at = |index: usize, inset: f32, along: f32| {
        let angle = index as f32 / SEGMENTS as f32 * std::f32::consts::PI;
        Vec3::new(angle.cos() * (half - inset), along, -0.27 + angle.sin() * (rise - inset) * 0.9)
    };
    for (material, from, to, width) in [(Material::Hull, 0.0_f32, 0.022_f32, 0.03_f32), (Material::Glow, 0.022, 0.03, 0.016)] {
        mesh.paint(material);
        for index in 0..SEGMENTS {
            let ring = |along: f32| [at(index, to, along), at(index + 1, to, along), at(index + 1, from, along), at(index, from, along)];
            mesh.cuboid(ring(y - width * 0.5), ring(y + width * 0.5));
        }
    }
    mesh.paint(Material::Glass);
    mesh.block([-0.045, y - 0.02, 0.15], [0.045, y + 0.02, 0.175]);
    // No higher than it dives, or it would show above the water.
    mesh.survey_mast(-0.15, 0.12, 0.285, 0.034);
    // Lenses its lasers stand on.
    mesh.paint(Material::Hull);
    mesh.frustum([0.0, 0.29], [-0.17, -0.155], [0.068, 0.061], 12);
    mesh.frustum([0.0, -0.33], [-0.21, -0.195], [0.068, 0.061], 12);
}

/// Meridian's laser: a broad lens turret holding a long sealed emitter in a yoke, ringed
/// with gold collars and lit coils, to a lens that glows and flares as it fires.
pub fn meridian_laser(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Hull);
    mesh.lens([0.0, -0.01], 0.0, [0.08, 0.09], 0.055);
    mesh.paint(Material::Trim);
    mesh.frustum([0.0, -0.01], [0.008, 0.02], [0.081, 0.078], 16);
    mesh.paint(Material::Hull);
    for x in [-0.04_f32, 0.04] {
        mesh.bevel([x - 0.012, -0.03, 0.04], [x + 0.012, 0.04, 0.1], 0.006);
    }
    mesh.body(0.0, &[[-0.06, 0.03, 0.03, LASER_LENS[1]], [0.0, 0.034, 0.034, LASER_LENS[1]], [0.12, 0.022, 0.022, LASER_LENS[1]], [LASER_LENS[0] - 0.012, 0.018, 0.018, LASER_LENS[1]]], 10);
    for (material, y, radius) in [(Material::Panel, 0.02_f32, 0.038_f32), (Material::Glow, 0.07, 0.03), (Material::Glow, 0.11, 0.027), (Material::Panel, 0.15, 0.025)] {
        mesh.paint(material);
        mesh.body(0.0, &[[y, radius, radius, LASER_LENS[1]], [y + 0.012, radius, radius, LASER_LENS[1]]], 10);
    }
    mesh.paint(Material::Glow);
    mesh.block([-0.02, LASER_LENS[0] - 0.0125, LASER_LENS[1] - 0.02], [0.02, LASER_LENS[0] + 0.0125, LASER_LENS[1] + 0.02]);
    mesh.flash([0.0, LASER_LENS[0] + 0.0225, LASER_LENS[1]], 0.035);
}

/// Where Isobath's legs join it, about its middle: one either side forward and one behind.
const ISOBATH_HIPS: [[f32; 2]; 3] = [[-0.83, 0.55], [0.83, 0.55], [0.0, -1.0]];

/// The Directorate's T4 walker: a broad disc in steep terraces, each edged with a line of light, as
/// the lines of equal depth on a chart that it is named for, stepping up to a crown
/// with one great black-glass lens in a halo of its own, over a sounding bell hung beneath. A ring in the team's color runs round it, which its legs hang from
/// (`isobath_legs`), and its lasers (`isobath_laser`) stand on the ring between them.
pub fn isobath(mesh: &mut MeshBuilder) {
    // Under it: a gunmetal belly, and the sounding bell hung from it, lit at its mouth.
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, 0.0], [-0.2, -0.14], [0.19, 0.29], 24);
    mesh.paint(Material::Hull);
    mesh.frustum([0.0, 0.0], [-0.265, -0.2], [0.125, 0.165], 18);
    mesh.paint(Material::Panel);
    mesh.frustum([0.0, 0.0], [-0.24, -0.226], [0.143, 0.152], 18);
    mesh.paint(Material::Glow);
    mesh.frustum([0.0, 0.0], [-0.29, -0.265], [0.06, 0.105], 14);
    // The terraces, each a step in from the one below it.
    for [out, foot, top] in [[0.3_f32, -0.14_f32, -0.075_f32], [0.232, -0.075, -0.02], [0.172, -0.02, 0.026]] {
        mesh.paint(Material::Hull);
        mesh.frustum([0.0, 0.0], [foot, top], [out, out * 0.95], 24);
        mesh.paint(Material::Glow);
        mesh.frustum([0.0, 0.0], [foot, foot + 0.009], [out * 1.018, out * 1.018], 24);
    }
    // Gold foil laid in the middle terrace, and the great eye at the top.
    mesh.paint(Material::Panel);
    mesh.frustum([0.0, 0.0], [-0.055, -0.041], [0.2325, 0.231], 24);
    // The crown: a waist of light, a drum, the great eye, and a halo of its own held round them.
    mesh.paint(Material::Glow);
    mesh.frustum([0.0, 0.0], [0.026, 0.044], [0.108, 0.108], 20);
    mesh.paint(Material::Hull);
    mesh.frustum([0.0, 0.0], [0.042, 0.072], [0.13, 0.118], 20);
    mesh.paint(Material::Glass);
    mesh.lens_of([0.0, 0.0], 0.07, [0.108, 0.108], 0.046, 16);
    mesh.survey_orbit([0.152, 0.176], [0.05, 0.066], 24, Material::Trim);
    // Soundings: black-glass listening ports let into the lowest terrace, two to each sixth of it,
    // and ribs over the middle one, as a compass's points are.
    let round = |angle: f32, out: f32, half: f32, z: [f32; 2], depth: f32, mesh: &mut MeshBuilder| {
        let (sin, cos) = angle.sin_cos();
        let at = |r: f32, across: f32, z: f32| Vec3::new(cos * r - sin * across, sin * r + cos * across, z);
        let ring = |z: f32| [at(out - depth, -half, z), at(out, -half, z), at(out, half, z), at(out - depth, half, z)];
        mesh.cuboid(ring(z[0]), ring(z[1]));
    };
    for sixth in 0..6 {
        let angle = (sixth as f32 + 0.5) / 6.0 * std::f32::consts::TAU;
        mesh.paint(Material::Glass);
        for off in [-0.17_f32, 0.17] {
            round(angle + off, 0.281, 0.018, [-0.08, -0.068], 0.03, mesh);
        }
        mesh.paint(Material::Metal);
        round(angle, 0.226, 0.009, [-0.025, -0.011], 0.05, mesh);
        round(angle, 0.16, 0.006, [0.052, 0.062], 0.045, mesh);
        mesh.paint(Material::Panel);
        round(angle, 0.167, 0.008, [0.02, 0.032], 0.03, mesh);
    }
    // The ring, held off the hull by spokes, with a line of light inside it.
    mesh.survey_orbit([0.315, 0.375], [-0.135, -0.075], 24, Material::Trim);
    mesh.survey_orbit([0.302, 0.315], [-0.12, -0.092], 24, Material::Glow);
}

/// Isobath's laser: Meridian's, on the round pad it stands on, which hides that it turns.
pub fn isobath_laser(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Hull);
    mesh.frustum([0.0, 0.0], [-0.084, 0.002], [0.097, 0.086], 16);
    mesh.paint(Material::Panel);
    mesh.frustum([0.0, 0.0], [-0.04, -0.028], [0.0945, 0.0935], 16);
    meridian_laser(mesh);
}

/// Isobath's legs: each rises from the ring to a knee out past it and comes down to a broad foot,
/// ceramic over gunmetal joints, with a band of light round the shin, and over each hip a ceramic
/// shoulder ringed in gold, which an anti-air gun stands on.
pub fn isobath_legs(mesh: &mut MeshBuilder) {
    for [x, y] in ISOBATH_HIPS {
        let (hip, knee, foot) = ([x * 0.34, y * 0.34, -0.12], [x * 0.42, y * 0.42, -0.07], [x * 0.425, y * 0.425, -0.465]);
        let shoulder = [x * 0.35, y * 0.35];
        mesh.paint(Material::Hull);
        mesh.lens_of(shoulder, -0.1, [0.082, 0.082], 0.04, 10);
        mesh.paint(Material::Panel);
        mesh.frustum(shoulder, [-0.085, -0.074], [0.083, 0.082], 14);
        let along = |t: f32| -> [f32; 3] { std::array::from_fn(|axis| knee[axis] + (foot[axis] - knee[axis]) * t) };
        mesh.moving(motion::SWING | motion::TROT, hip, |mesh| {
            mesh.paint(Material::Metal);
            mesh.beam(hip, knee, 0.05, 0.042);
            mesh.beam(along(0.0), along(0.98), 0.024, 0.024);
            mesh.ball(knee, 0.062, 8, 4);
            // The shin's shell: broad at the knee, drawn in to the ankle, open at the light.
            for (material, [from, to], [wide, narrow]) in [(Material::Hull, [0.1, 0.3], [0.05, 0.075]), (Material::Panel, [0.3, 0.33], [0.077, 0.077]), (Material::Hull, [0.33, 0.52], [0.075, 0.068]), (Material::Glow, [0.53, 0.56], [0.062, 0.062]), (Material::Hull, [0.57, 0.9], [0.068, 0.044])] {
                mesh.paint(material);
                let (top, bottom) = (along(from), along(to));
                mesh.frustum([(top[0] + bottom[0]) * 0.5, (top[1] + bottom[1]) * 0.5], [bottom[2], top[2]], [narrow, wide], 8);
            }
            mesh.paint(Material::Metal);
            mesh.frustum([foot[0], foot[1]], [-0.5, -0.47], [0.073, 0.068], 10);
            mesh.frustum([foot[0], foot[1]], [-0.47, -0.425], [0.066, 0.034], 10);
        });
    }
}

/// What shows on a sealed hull's deck, flush with it and round: a rim of black glass about the
/// turret at `center` with lights set in it, and a fan of slots at the stern.
fn deck_ring(mesh: &mut MeshBuilder, center: [f32; 2], z: f32, inner: f32, stern: f32) {
    mesh.paint(Material::Glass);
    mesh.prism(&ellipse(center, [inner + 0.03, inner + 0.03], 24), [z - 0.02, z + 0.005], [1.0, 1.0]);
    mesh.paint(Material::Glow);
    for step in 0..8 {
        let (sin, cos) = ((step as f32 + 0.5) / 8.0 * std::f32::consts::TAU).sin_cos();
        mesh.frustum([center[0] + cos * (inner + 0.014), center[1] + sin * (inner + 0.014)], [z, z + 0.01], [0.011, 0.007], 4);
    }
    mesh.paint(Material::Metal);
    for step in -2..=2 {
        let (sin, cos) = (step as f32 * 0.26).sin_cos();
        let at = |reach: f32| [center[0] + sin * reach, center[1] - cos * reach, z];
        mesh.beam(at(inner + 0.045), at(stern), 0.011, 0.01);
    }
}

/// Small round eyes of black glass in gold rims, on a sealed body.
fn eyes(mesh: &mut MeshBuilder, at: &[[f32; 3]], radius: f32) {
    for &[x, y, z] in at {
        mesh.paint(Material::Panel);
        mesh.frustum([x, y], [z - 0.012, z + 0.006], [radius * 1.35, radius * 1.25], 8);
        mesh.paint(Material::Glass);
        mesh.ball([x, y, z], radius, 6, 3);
    }
}

pub fn heavy_tank_hull(mesh: &mut MeshBuilder) {
    mesh.survey_skirted_slab(0.49, [-0.47, 0.34], 0.2, [-0.46, -0.07]);
    mesh.paint(Material::Glass);
    mesh.block([-0.22, 0.27, -0.25], [0.22, 0.3, -0.14]);
    mesh.detail(|mesh| {
        deck_ring(mesh, [0.0, -0.08], -0.07, 0.262, 0.32);
        eyes(mesh, &[[-0.33, 0.2, -0.085], [0.33, 0.2, -0.085]], 0.026);
    });
}

pub fn tank_hull(mesh: &mut MeshBuilder) {
    mesh.survey_skirted_slab(0.4, [-0.48, 0.38], 0.13, [-0.46, -0.09]);
    mesh.paint(Material::Glass);
    mesh.block([-0.2, 0.36, -0.3], [0.2, 0.385, -0.16]);
    mesh.paint(Material::Panel);
    mesh.prism(&ellipse([0.0, -0.36], [0.17, 0.07], 16), [-0.095, -0.08], [1.0, 1.0]);
    mesh.detail(|mesh| {
        deck_ring(mesh, [0.0, -0.05], -0.09, 0.2, 0.26);
        eyes(mesh, &[[-0.25, 0.25, -0.1], [0.25, 0.25, -0.1]], 0.024);
    });
}

pub fn tank(mesh: &mut MeshBuilder) {
    tank_turret(mesh);
    mesh.survey_gun([0.0, 0.15, 0.015], 0.49, 0.028, &[0.28, 0.35]);
}

/// The Medium Tank's, which fires a laser. The Assault Hovercraft's is the gun's above.
pub fn laser_tank(mesh: &mut MeshBuilder) {
    tank_turret(mesh);
    mesh.survey_laser([0.0, 0.15, 0.015], 0.49, 0.03, &[0.24, 0.31, 0.38]);
}

fn tank_turret(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Hull);
    mesh.lens([0.0, -0.05], -0.1, [0.19, 0.2], 0.19);
    mesh.paint(Material::Panel);
    mesh.prism(&ellipse([0.0, -0.05], [0.19, 0.2], 20), [-0.06, -0.045], [0.985, 0.98]);
    mesh.paint(Material::Glass);
    mesh.block([0.05, 0.1, -0.04], [0.13, 0.13, 0.04]);
    mesh.paint(Material::Hull);
    mesh.body(0.0, &[[0.06, 0.06, 0.05, 0.01], [0.18, 0.04, 0.035, 0.015]], 10);
    mesh.detail(|mesh| {
        // A cap of black glass in a gold rim on the crown, an eye on its shoulder, and collars where the
        // gun leaves it.
        mesh.paint(Material::Panel);
        mesh.frustum([0.0, -0.07], [0.07, 0.1], [0.075, 0.066], 16);
        mesh.paint(Material::Glass);
        mesh.lens([0.0, -0.07], 0.098, [0.058, 0.058], 0.026);
        eyes(mesh, &[[-0.105, 0.03, 0.045]], 0.022);
    });
}

pub fn bot_legs(mesh: &mut MeshBuilder) {
    mesh.survey_pillar_legs(0.2, 0.06, [0.0, 0.0], 0.07);
}

pub fn bot(mesh: &mut MeshBuilder) {
    // A smooth egg of a body, an array face, and a gun pod flowing off the right side.
    mesh.paint(Material::Hull);
    mesh.pod([0.0, 0.0], [-0.04, 0.4], [0.22, 0.19]);
    mesh.paint(Material::Trim);
    mesh.prism(&ellipse([0.0, 0.0], [0.22, 0.19], 20), [0.1, 0.19], [1.004, 1.004]);
    mesh.paint(Material::Glass);
    mesh.block([-0.12, 0.16, 0.2], [0.08, 0.19, 0.3]);
    mesh.paint(Material::Hull);
    mesh.body(0.3, &[[-0.1, 0.02, 0.02, 0.18], [-0.04, 0.06, 0.06, 0.18], [0.14, 0.06, 0.06, 0.18], [0.2, 0.04, 0.04, 0.18]], 10);
    mesh.survey_gun([0.3, 0.18, 0.18], 0.5, 0.028, &[0.28, 0.36]);
    mesh.detail(|mesh| {
        // Gold round the crown and the gun's pod, eyes beside its face, and slots down its back.
        mesh.paint(Material::Panel);
        mesh.prism(&ellipse([0.0, 0.0], [0.22, 0.19], 20), [0.205, 0.222], [1.0, 0.995]);
        mesh.body(0.3, &[[0.02, 0.065, 0.065, 0.18], [0.045, 0.065, 0.065, 0.18]], 10);
        mesh.paint(Material::Glass);
        mesh.lens([0.0, 0.0], 0.385, [0.06, 0.055], 0.03);
        mesh.ball([0.13, 0.13, 0.26], 0.026, 8, 4);
        mesh.paint(Material::Metal);
        for x in [-0.08_f32, 0.0, 0.08] {
            mesh.rod([x, -0.17, 0.08], [x, -0.165, 0.27], 0.014);
        }
    });
}

pub fn heavy_walker_legs(mesh: &mut MeshBuilder) {
    mesh.survey_pillar_legs(0.3, 0.09, [0.02, -0.02], 0.11);
}

pub fn heavy_walker(mesh: &mut MeshBuilder) {
    // One broad egg across both shoulders, gold foil round its waist, a black-glass array
    // face in front, and a shrouded gun flowing out of each end. Its shield emitters glow on top.
    mesh.paint(Material::Hull);
    mesh.pod([0.0, 0.0], [-0.08, 0.34], [0.46, 0.21]);
    mesh.paint(Material::Panel);
    mesh.prism(&ellipse([0.0, 0.0], [0.46, 0.21], 20), [0.07, 0.09], [1.004, 1.004]);
    mesh.paint(Material::Trim);
    mesh.prism(&ellipse([0.0, 0.0], [0.46, 0.21], 20), [0.18, 0.24], [0.97, 0.965]);
    mesh.paint(Material::Glass);
    mesh.block([-0.18, 0.18, 0.1], [0.18, 0.205, 0.22]);
    for x in [-0.38_f32, 0.38] {
        mesh.survey_gun([x, 0.12, 0.14], 0.48, 0.042, &[0.26, 0.33, 0.4]);
    }
    mesh.paint(Material::Glow);
    for x in [-0.22_f32, 0.22] {
        mesh.ball([x, -0.04, 0.33], 0.05, 6, 3);
    }
    mesh.detail(|mesh| {
        // A cap of black glass amidships in a gold rim, an eye beside each gun, and slots down its back.
        mesh.paint(Material::Panel);
        mesh.frustum([0.0, 0.0], [0.3, 0.335], [0.105, 0.085], 20);
        mesh.paint(Material::Glass);
        mesh.lens([0.0, 0.0], 0.33, [0.075, 0.07], 0.035);
        mesh.ball([-0.27, 0.135, 0.2], 0.03, 8, 4);
        mesh.ball([0.27, 0.135, 0.2], 0.03, 8, 4);
        mesh.paint(Material::Metal);
        for x in [-0.12_f32, -0.04, 0.04, 0.12] {
            mesh.rod([x, -0.2, 0.06], [x, -0.195, 0.16], 0.014);
        }
    });
}

pub fn artillery_hull(mesh: &mut MeshBuilder) {
    // An egg narrowing to the front: artillery's plan.
    mesh.survey_skirted(&egg(0.23, [-0.48, 0.2], 0.55, 20), 0.23, [-0.48, 0.2], [-0.46, -0.22]);
    mesh.paint(Material::Panel);
    mesh.prism(&ellipse([0.0, -0.36], [0.1, 0.07], 12), [-0.225, -0.21], [1.0, 1.0]);
}

pub fn artillery(mesh: &mut MeshBuilder) {
    // A ceramic lens for a cradle, and a long thin barrel ringed with collars, raised to fire.
    mesh.paint(Material::Hull);
    mesh.lens([0.0, -0.14], -0.22, [0.13, 0.2], 0.2);
    mesh.paint(Material::Glass);
    mesh.block([0.04, 0.02, -0.15], [0.1, 0.045, -0.06]);
    mesh.paint(Material::Metal);
    mesh.moving(motion::RECOIL, [0.0, -0.2, -0.06], |mesh| {
        mesh.tube([0.0, -0.2, -0.06], [0.0, 0.47, 0.14], 0.032);
        for along in [0.3_f32, 0.48, 0.66] {
            let at = |t: f32| [0.0, -0.2 + 0.67 * t, -0.06 + 0.2 * t];
            mesh.tube(at(along), at(along + 0.04), 0.05);
        }
        mesh.paint(Material::Hull);
        mesh.tube([0.0, 0.41, 0.122], [0.0, 0.47, 0.14], 0.046);
    });
    mesh.flash([0.0, 0.47, 0.14], 0.06);
}

pub fn wheeled_hull(mesh: &mut MeshBuilder) {
    // A round disc: anti-air's plan.
    mesh.survey_skirted(&ellipse([0.0, 0.0], [0.34, 0.4], 24), 0.3, [-0.4, 0.4], [-0.46, -0.24]);
    mesh.paint(Material::Glass);
    mesh.prism(&ellipse([0.0, 0.3], [0.12, 0.05], 12), [-0.26, -0.225], [1.0, 0.9]);
}

pub fn truck_anti_air(mesh: &mut MeshBuilder) {
    // A black-glass tracking array leaning back on a ceramic lens, a thin rail gun either side.
    mesh.paint(Material::Hull);
    mesh.lens([0.0, -0.07], -0.16, [0.13, 0.14], 0.14);
    mesh.survey_array(0.11, [-0.01, -0.03], [0.05, 0.17]);
    mesh.paint(Material::Metal);
    for x in [-0.12_f32, 0.12] {
        mesh.moving(motion::RECOIL, [x, -0.02, 0.0], |mesh| {
            mesh.tube([x, -0.02, 0.0], [x, 0.3, 0.22], 0.024);
            mesh.tube([x, 0.12, 0.096], [x, 0.15, 0.117], 0.036);
            mesh.paint(Material::Hull);
            mesh.tube([x, 0.26, 0.192], [x, 0.3, 0.22], 0.036);
            mesh.paint(Material::Metal);
        });
        mesh.flash([x, 0.3, 0.22], 0.04);
    }
}

pub fn flak_hull(mesh: &mut MeshBuilder) {
    // A broad round disc: anti-air's plan.
    mesh.survey_skirted(&ellipse([0.0, 0.0], [0.4, 0.48], 24), 0.36, [-0.48, 0.48], [-0.46, -0.2]);
    mesh.paint(Material::Glass);
    mesh.prism(&ellipse([0.0, 0.36], [0.14, 0.06], 12), [-0.24, -0.2], [1.0, 0.9]);
}

pub fn flak_turret(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Hull);
    mesh.lens([0.0, 0.0], -0.1, [0.26, 0.25], 0.2);
    mesh.paint(Material::Trim);
    mesh.prism(&ellipse([0.0, 0.0], [0.26, 0.25], 20), [-0.05, 0.01], [0.99, 0.985]);
    mesh.paint(Material::Metal);
    for x in [-0.075_f32, -0.025, 0.025, 0.075] {
        mesh.moving(motion::RECOIL, [x, 0.04, 0.1], |mesh| {
            mesh.tube([x, 0.04, 0.1], [x, 0.36, 0.26], 0.016);
            mesh.paint(Material::Hull);
            mesh.tube([x, 0.32, 0.24], [x, 0.36, 0.26], 0.023);
            mesh.paint(Material::Metal);
        });
    }
    mesh.flash([0.0, 0.36, 0.26], 0.07);
    // A black-glass array leaning back behind the guns.
    mesh.survey_array(0.16, [-0.18, 0.05], [-0.24, 0.32]);
}

pub fn missile_truck(mesh: &mut MeshBuilder) {
    // A long, slim oval: missiles' plan.
    mesh.survey_skirted(&ellipse([0.0, -0.01], [0.17, 0.49], 24), 0.17, [-0.5, 0.48], [-0.46, -0.27]);
    mesh.paint(Material::Hull);
    mesh.lens([0.0, 0.34], -0.27, [0.11, 0.1], 0.12);
    mesh.paint(Material::Glass);
    mesh.prism(&ellipse([0.0, 0.4], [0.07, 0.035], 12), [-0.2, -0.17], [1.0, 0.9]);
    mesh.detail(|mesh| {
        // An inlay of black glass along the deck under the drum, and lights down either side of it.
        mesh.prism(&ellipse([0.0, -0.12], [0.1, 0.3], 24), [-0.275, -0.262], [1.0, 1.0]);
        mesh.paint(Material::Glow);
        for y in [-0.36_f32, -0.2, -0.04, 0.12] {
            for x in [-0.125_f32, 0.125] {
                mesh.ball([x, y, -0.268], 0.012, 5, 2);
            }
        }
    });
}

pub fn missile_rack(mesh: &mut MeshBuilder) {
    // One sealed round drum, raised on a pivot, hooped in gold, its six tubes' mouths in a ring in
    // its face.
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, -0.1], [-0.27, -0.2], [0.08, 0.06], 10);
    let height = |y: f32| -0.145 + (y + 0.1) * 0.17;
    let drum = |mesh: &mut MeshBuilder, stations: &[[f32; 2]]| {
        let stations: Vec<[f32; 4]> = stations.iter().map(|&[y, radius]| [y, radius, radius, height(y)]).collect();
        mesh.body(0.0, &stations, 16);
    };
    mesh.paint(Material::Hull);
    drum(mesh, &[[-0.45, 0.04], [-0.42, 0.085], [-0.36, 0.11], [0.16, 0.11], [0.2, 0.095]]);
    mesh.paint(Material::Trim);
    drum(mesh, &[[-0.2, 0.114], [-0.02, 0.114]]);
    mesh.paint(Material::Panel);
    for y in [-0.33_f32, 0.12] {
        drum(mesh, &[[y, 0.117], [y + 0.022, 0.117]]);
    }
    mesh.paint(Material::Metal);
    for step in 0..6 {
        let (sin, cos) = ((step as f32 + 0.5) / 6.0 * std::f32::consts::TAU).sin_cos();
        let mouth = |y: f32| [cos * 0.06, y, height(0.2) + sin * 0.06];
        mesh.tube(mouth(0.195), mouth(0.215), 0.022);
        mesh.launcher_mouth(mouth(0.215), 0.025);
    }
    mesh.detail(|mesh| {
        // Its cradle, a level half hoop either side, and a rim of black glass round the tubes.
        mesh.paint(Material::Glass);
        drum(mesh, &[[0.165, 0.113], [0.185, 0.106]]);
        mesh.paint(Material::Hull);
        for x in [-0.112_f32, 0.112] {
            mesh.body(x, &[[-0.32, 0.01, 0.01, height(-0.32) - 0.03], [-0.27, 0.026, 0.026, height(-0.27) - 0.03], [0.02, 0.026, 0.026, height(0.02) - 0.03], [0.07, 0.01, 0.01, height(0.07) - 0.03]], 8);
        }
    });
}

pub fn shield_carrier(mesh: &mut MeshBuilder) {
    mesh.survey_skirted_slab(0.4, [-0.46, 0.46], 0.16, [-0.46, -0.22]);
    mesh.paint(Material::Glass);
    mesh.block([-0.22, 0.44, -0.36], [0.22, 0.465, -0.26]);
    mesh.detail(|mesh| {
        deck_ring(mesh, [0.0, 0.0], -0.22, 0.29, 0.35);
        eyes(mesh, &[[-0.26, 0.34, -0.23], [0.26, 0.34, -0.23], [-0.26, -0.34, -0.23], [0.26, -0.34, -0.23]], 0.024);
    });
}

pub fn shield_emitter(mesh: &mut MeshBuilder) {
    // A ceramic plinth under three stacked rings of light, pulsing, with gold foil round
    // its foot.
    mesh.paint(Material::Hull);
    mesh.prism(&rounded_outline(0.22, [-0.3, 0.14], 0.1), [-0.22, -0.12], [1.0, 0.95]);
    mesh.paint(Material::Panel);
    mesh.frustum([0.0, -0.08], [-0.12, -0.1], [0.2, 0.2], 16);
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, -0.08], [-0.1, 0.1], [0.05, 0.04], 8);
    mesh.paint(Material::Glow);
    mesh.moving(motion::PULSE, [0.0; 3], |mesh| {
        for (z, radius) in [(-0.06_f32, 0.3_f32), (0.02, 0.24), (0.09, 0.16)] {
            mesh.frustum([0.0, -0.08], [z, z + 0.025], [radius, radius], 16);
        }
        mesh.ball([0.0, -0.08, 0.13], 0.04, 8, 4);
    });
}

pub fn casemate_hull(mesh: &mut MeshBuilder) {
    mesh.survey_skirted_slab(0.27, [-0.48, 0.24], 0.1, [-0.46, -0.16]);
    mesh.paint(Material::Metal);
    for x in [-1.0_f32, 1.0] {
        mesh.beam([x * 0.14, -0.42, -0.36], [x * 0.2, -0.45, -0.45], 0.03, 0.02);
    }
}

pub fn heavy_artillery(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Hull);
    mesh.lens([0.0, -0.16], -0.16, [0.18, 0.26], 0.22);
    mesh.paint(Material::Panel);
    mesh.prism(&ellipse([0.0, -0.16], [0.18, 0.26], 20), [-0.12, -0.105], [0.985, 0.98]);
    mesh.paint(Material::Glass);
    mesh.block([0.06, 0.06, -0.1], [0.13, 0.085, 0.0]);
    mesh.paint(Material::Metal);
    mesh.moving(motion::RECOIL, [0.0, 0.0, -0.02], |mesh| {
        mesh.tube([0.0, 0.0, -0.02], [0.0, 0.48, 0.16], 0.044);
        for along in [0.25_f32, 0.42, 0.59, 0.76] {
            let at = |t: f32| [0.0, 0.48 * t, -0.02 + 0.18 * t];
            mesh.tube(at(along), at(along + 0.04), 0.066);
        }
        mesh.paint(Material::Hull);
        mesh.tube([0.0, 0.43, 0.141], [0.0, 0.48, 0.16], 0.058);
    });
    mesh.flash([0.0, 0.48, 0.16], 0.07);
}

pub fn grenadier_walker(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Hull);
    mesh.pod([0.0, 0.02], [-0.04, 0.26], [0.3, 0.18]);
    mesh.paint(Material::Trim);
    mesh.prism(&ellipse([0.0, 0.02], [0.3, 0.18], 20), [0.06, 0.12], [1.004, 1.004]);
    mesh.paint(Material::Glass);
    mesh.block([-0.12, 0.17, 0.08], [0.12, 0.2, 0.17]);
    mesh.paint(Material::Hull);
    for x in [-0.4_f32, 0.4] {
        mesh.pod([x, 0.02], [0.0, 0.18], [0.07, 0.12]);
    }
    // A smooth ceramic launcher pod over its back, a band of the team's color round it,
    // the four tubes' mouths dark in its face.
    mesh.moving(motion::RECOIL, [0.0, -0.1, 0.3], |mesh| {
        mesh.paint(Material::Hull);
        mesh.body(0.0, &[[-0.33, 0.14, 0.05, 0.24], [-0.26, 0.26, 0.09, 0.28], [-0.14, 0.273, 0.094, 0.314]], 8);
        mesh.paint(Material::Trim);
        mesh.body(0.0, &[[-0.14, 0.275, 0.096, 0.314], [-0.06, 0.283, 0.099, 0.337]], 8);
        mesh.paint(Material::Hull);
        mesh.body(0.0, &[[-0.06, 0.281, 0.097, 0.337], [0.02, 0.29, 0.1, 0.36], [0.12, 0.27, 0.08, 0.4]], 8);
        mesh.paint(Material::Metal);
        for x in [-0.21_f32, -0.07, 0.07, 0.21] {
            mesh.body(x, &[[0.1, 0.05, 0.05, 0.42], [0.14, 0.05, 0.05, 0.432]], 8);
        }
    });
    for x in [-0.21_f32, -0.07, 0.07, 0.21] {
        mesh.flash([x, 0.14, 0.44], 0.055);
    }
}

pub fn siege_walker(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Hull);
    mesh.pod([0.0, -0.02], [-0.06, 0.34], [0.3, 0.25]);
    mesh.paint(Material::Trim);
    mesh.prism(&ellipse([0.0, -0.02], [0.3, 0.25], 20), [0.1, 0.16], [1.004, 1.004]);
    mesh.paint(Material::Panel);
    mesh.prism(&ellipse([0.0, -0.02], [0.3, 0.25], 20), [0.04, 0.055], [0.99, 0.99]);
    mesh.paint(Material::Glass);
    mesh.block([-0.22, 0.2, 0.14], [0.02, 0.225, 0.24]);
    mesh.paint(Material::Hull);
    mesh.body(0.18, &[[-0.2, 0.03, 0.03, 0.38], [-0.12, 0.1, 0.09, 0.38], [0.04, 0.1, 0.09, 0.38], [0.12, 0.07, 0.065, 0.38]], 10);
    mesh.survey_gun([0.18, 0.1, 0.38], 0.5, 0.06, &[0.2, 0.28, 0.36]);
}

pub fn engineer_hull(mesh: &mut MeshBuilder) {
    mesh.survey_skirted_slab(0.47, [-0.46, 0.44], 0.16, [-0.46, -0.18]);
    mesh.paint(Material::Panel);
    mesh.prism(&ellipse([0.0, -0.3], [0.2, 0.12], 16), [-0.185, -0.17], [1.0, 1.0]);
    mesh.detail(|mesh| {
        deck_ring(mesh, [0.0, 0.02], -0.18, 0.245, 0.3);
        eyes(mesh, &[[-0.3, 0.32, -0.19], [0.3, 0.32, -0.19], [-0.34, -0.3, -0.19], [0.34, -0.3, -0.19]], 0.026);
    });
}

pub fn combat_engineer_hull(mesh: &mut MeshBuilder) {
    mesh.survey_skirted_slab(0.39, [-0.5, 0.36], 0.13, [-0.46, -0.18]);
    mesh.paint(Material::Metal);
    for x in [-0.3_f32, 0.3] {
        mesh.beam([x, 0.2, -0.36], [x, 0.41, -0.42], 0.025, 0.025);
    }
    mesh.paint(Material::Hull);
    mesh.prism(&rounded_outline(0.46, [0.4, 0.49], 0.04), [-0.5, -0.31], [1.0, 1.0]);
    mesh.paint(Material::Trim);
    mesh.prism(&rounded_outline(0.462, [0.398, 0.492], 0.04), [-0.36, -0.3], [1.0, 1.0]);
}

pub fn land_scout(mesh: &mut MeshBuilder) {
    mesh.survey_skirted_slab(0.2, [-0.46, 0.46], 0.1, [-0.46, -0.24]);
    mesh.paint(Material::Hull);
    mesh.prism(&rounded_outline(0.13, [-0.12, 0.17], 0.07), [-0.24, -0.12], [1.0, 0.9]);
    mesh.paint(Material::Glass);
    mesh.block([-0.1, 0.16, -0.21], [0.1, 0.175, -0.15]);
    // A black-glass array on a mast, turning as it scans.
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, -0.3], [-0.24, 0.18], [0.02, 0.016], 6);
    mesh.moving(motion::SPIN, [0.0, -0.3, 0.0], |mesh| {
        mesh.survey_array(0.2, [-0.33, 0.12], [-0.25, 0.4]);
    });
}

pub fn hover_hull(mesh: &mut MeshBuilder) {
    // A sealed oval: a gunmetal skirt with a ring of light where it meets the water or the
    // ground, the ceramic deck over it with the team's band, and black-glass vents astern.
    let outline = rounded_outline(0.36, [-0.5, 0.5], 0.22);
    mesh.paint(Material::Glow);
    mesh.prism(&outline, [-0.5, -0.47], [0.9, 0.92]);
    mesh.paint(Material::Metal);
    mesh.prism(&outline, [-0.47, -0.36], [0.92, 1.0]);
    mesh.paint(Material::Hull);
    mesh.prism(&outline, [-0.36, -0.31], [0.98, 0.98]);
    mesh.paint(Material::Trim);
    mesh.prism(&outline, [-0.31, -0.22], [0.985, 0.985]);
    mesh.paint(Material::Hull);
    mesh.prism(&outline, [-0.22, -0.1], [0.98, 0.86]);
    mesh.paint(Material::Glass);
    for x in [-0.15_f32, 0.15] {
        mesh.block([x - 0.08, -0.44, -0.2], [x + 0.08, -0.3, -0.105]);
    }
    mesh.paint(Material::Panel);
    mesh.prism(&ellipse([0.0, 0.25], [0.19, 0.1], 16), [-0.11, -0.095], [1.0, 1.0]);
}

pub fn sextant_hull(mesh: &mut MeshBuilder) {
    // Anti-air's round plan a tier up, with a gold ring let into its deck.
    mesh.survey_skirted(&ellipse([0.0, 0.0], [0.406, 0.47], 28), 0.37, [-0.47, 0.47], [-0.48, -0.24]);
    mesh.survey_orbit([0.29, 0.34], [-0.25, -0.225], 24, Material::Panel);
    mesh.paint(Material::Glass);
    mesh.prism(&ellipse([0.0, 0.38], [0.12, 0.045], 12), [-0.27, -0.23], [1.0, 0.9]);
}

pub fn sextant(mesh: &mut MeshBuilder) {
    // One gun as long as the hull, raised, held at its middle in a standing ring.
    mesh.paint(Material::Hull);
    mesh.lens([0.0, -0.08], -0.23, [0.24, 0.24], 0.16);
    mesh.paint(Material::Trim);
    mesh.prism(&ellipse([0.0, -0.08], [0.24, 0.24], 20), [-0.19, -0.13], [1.0, 0.99]);
    mesh.survey_hoop([0.17, 0.215], 0.05, [-0.06, -0.01], 20, Material::Hull);
    mesh.survey_hoop([0.155, 0.17], 0.05, [-0.055, -0.015], 20, Material::Glow);
    mesh.survey_raised_gun([0.0, -0.3, -0.09], [0.0, 0.42, 0.31], 0.03, &[0.2, 0.52, 0.68]);
    mesh.survey_array(0.13, [-0.24, -0.1], [-0.33, 0.1]);
}

pub fn azimuth_hull(mesh: &mut MeshBuilder) {
    // A broad, long oval: the missiles' plan a tier up, with gold foil down both flanks.
    mesh.survey_skirted(&ellipse([0.0, -0.01], [0.24, 0.49], 28), 0.24, [-0.5, 0.48], [-0.46, -0.27]);
    mesh.paint(Material::Hull);
    mesh.lens([0.0, 0.33], -0.27, [0.13, 0.11], 0.12);
    mesh.paint(Material::Glass);
    mesh.prism(&ellipse([0.0, 0.4], [0.08, 0.035], 12), [-0.2, -0.17], [1.0, 0.9]);
    mesh.paint(Material::Panel);
    for x in [-0.17_f32, 0.17] {
        mesh.prism(&ellipse([x, -0.12], [0.025, 0.2], 12), [-0.275, -0.265], [1.0, 1.0]);
    }
}

pub fn azimuth_rack(mesh: &mut MeshBuilder) {
    // A low lens turret carrying two sealed pods of two missiles each, one volley's four,
    // their mouths dark in the pods' blunt noses.
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, -0.12], [-0.27, -0.23], [0.11, 0.1], 12);
    mesh.paint(Material::Hull);
    mesh.lens([0.0, -0.12], -0.24, [0.15, 0.14], 0.05);
    for x in [-0.1_f32, 0.1] {
        mesh.paint(Material::Hull);
        mesh.pod([x, -0.06], [-0.21, -0.07], [0.075, 0.3]);
        // Its team's color along each pod's back, where the Directorate's one band
        // would be hidden under the pods.
        mesh.paint(Material::Trim);
        mesh.prism(&ellipse([x, -0.08], [0.052, 0.24], 16), [-0.082, -0.068], [1.0, 0.9]);
        mesh.paint(Material::Metal);
        for dx in [-0.03_f32, 0.03] {
            mesh.launcher_mouth([x + dx, 0.215, -0.15], 0.018);
        }
    }
}

/// The Directorate's commander, still the one unit never to be missed: one broad sealed
/// egg across both shoulders with no head, its shoulders lenses in the team's color, a
/// black-glass array face over a glowing core, and its arms flowing out of the shoulders,
/// the build emitter on the left where the shared commander's is (`COMMANDER_TOOL_TIP`).
pub fn commander(mesh: &mut MeshBuilder) {
    // Nothing joins its arms to it: a tall sealed egg, and its shoulders, its gun and its
    // emitter all hanging in the air about it, over the ring it stands in (`commander_legs`).
    mesh.paint(Material::Hull);
    mesh.pod([0.0, 0.0], [-0.12, 0.48], [0.21, 0.18]);
    mesh.paint(Material::Panel);
    mesh.prism(&ellipse([0.0, 0.0], [0.21, 0.18], 20), [0.04, 0.06], [0.998, 0.998]);
    mesh.paint(Material::Trim);
    mesh.prism(&ellipse([0.0, 0.0], [0.21, 0.18], 20), [0.13, 0.2], [1.02, 1.0]);
    // Its face, one black lens with an eye of light in it.
    mesh.paint(Material::Glass);
    mesh.prism(&ellipse([0.0, 0.045], [0.13, 0.14], 16), [0.23, 0.38], [1.0, 0.72]);
    mesh.paint(Material::Glow);
    mesh.ball([0.0, 0.165, 0.29], 0.032, 8, 4);
    // And a black crown, the pupil of the eye it makes from above.
    mesh.paint(Material::Glass);
    mesh.prism(&ellipse([0.0, 0.0], [0.21, 0.18], 20), [0.375, 0.485], [0.79, 0.4]);
    for side in [-1.0_f32, 1.0] {
        mesh.paint(Material::Trim);
        mesh.lens([0.37 * side, -0.02], 0.17, [0.11, 0.17], 0.09);
        mesh.paint(Material::Glow);
        mesh.prism(&ellipse([0.37 * side, -0.02], [0.08, 0.13], 12), [0.145, 0.17], [0.8, 1.0]);
    }
    // Its left hand, out to the build emitter.
    mesh.paint(Material::Hull);
    mesh.body(-0.37, &[[-0.1, 0.02, 0.02, 0.05], [0.02, 0.062, 0.055, 0.05], [0.24, 0.045, 0.045, 0.05]], 8);
    mesh.paint(Material::Panel);
    mesh.body(-0.37, &[[0.24, 0.05, 0.05, 0.05], [0.3, 0.04, 0.04, 0.05]], 8);
    mesh.paint(Material::Glow);
    mesh.moving(motion::PULSE, [-0.37, 0.34, 0.05], |mesh| mesh.body(-0.37, &[[0.3, 0.03, 0.03, 0.05], [0.36, 0.012, 0.012, 0.05]], 8));
    // Its gun on the right.
    mesh.paint(Material::Hull);
    mesh.body(0.37, &[[-0.16, 0.02, 0.02, 0.05], [0.0, 0.07, 0.062, 0.05], [0.22, 0.05, 0.05, 0.05]], 8);
    mesh.survey_gun([0.37, 0.2, 0.05], 0.5, 0.032, &[0.3, 0.38]);
}

pub fn commander_legs(mesh: &mut MeshBuilder) {
    // Three pillars down from a broad ring in the team's color, with the body carried in the
    // middle of it: a circle from above, where the Garrison's commander is a bar and the
    // Breakers' a cross.
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, 0.0], [-0.17, -0.1], [0.13, 0.17], 14);
    mesh.paint(Material::Hull);
    mesh.frustum([0.0, 0.0], [-0.27, -0.17], [0.04, 0.13], 14);
    mesh.paint(Material::Glow);
    mesh.frustum([0.0, 0.0], [-0.3, -0.27], [0.012, 0.035], 8);
    mesh.survey_orbit([0.3, 0.375], [-0.06, 0.0], 18, Material::Trim);
    mesh.survey_orbit([0.28, 0.3], [-0.045, -0.015], 18, Material::Glow);
    for [x, y] in [[-0.29_f32, 0.19_f32], [0.29, 0.19], [0.0, -0.345]] {
        // A spoke in to the hub, and a gold cap where the leg meets the ring.
        mesh.paint(Material::Hull);
        mesh.beam([x * 0.3, y * 0.3, -0.12], [x * 0.95, y * 0.95, -0.035], 0.03, 0.02);
        mesh.paint(Material::Panel);
        mesh.lens([x, y], -0.005, [0.075, 0.075], 0.045);
        mesh.survey_pillar([x, y, -0.02], [x * 1.38, y * 1.17], 0.066);
    }
}

/// Slender where the commander is broad: a tall narrow egg, a ring collar in the team's
/// color round its shoulders, a black-glass array disc on a thin mast over its back, a
/// thin tool arm on its left (`FIELD_RIG_TOOL_TIP`), and a thin gun on its right.
pub fn field_rig(mesh: &mut MeshBuilder) {
    // A surveyor's instrument on its tripod: a slim spindle in the middle of a hoop standing on
    // edge, where the commander's ring lies flat. Its gun and its tool ride the hoop's sides.
    mesh.paint(Material::Hull);
    mesh.pod([0.0, 0.0], [-0.03, 0.36], [0.115, 0.125]);
    mesh.paint(Material::Trim);
    mesh.prism(&ellipse([0.0, 0.0], [0.115, 0.125], 16), [0.1, 0.15], [1.03, 1.02]);
    mesh.paint(Material::Glass);
    mesh.prism(&ellipse([0.0, 0.035], [0.075, 0.1], 14), [0.19, 0.28], [1.0, 0.75]);
    mesh.paint(Material::Glow);
    mesh.ball([0.0, 0.125, 0.23], 0.022, 8, 4);
    mesh.paint(Material::Glass);
    mesh.prism(&ellipse([0.0, 0.0], [0.115, 0.125], 16), [0.29, 0.365], [0.79, 0.4]);
    mesh.survey_hoop([0.285, 0.335], 0.14, [-0.03, 0.06], 20, Material::Trim);
    mesh.survey_hoop([0.268, 0.285], 0.14, [0.0, 0.03], 20, Material::Glow);
    // An array at the crown of the hoop.
    mesh.paint(Material::Hull);
    mesh.lens([0.0, 0.015], 0.465, [0.085, 0.08], 0.03);
    // The tool on the left of it, reaching forward.
    mesh.paint(Material::Hull);
    mesh.body(-0.31, &[[-0.12, 0.02, 0.02, 0.14], [0.0, 0.055, 0.055, 0.14], [0.26, 0.026, 0.026, 0.14]], 8);
    mesh.paint(Material::Glow);
    mesh.moving(motion::PULSE, [-0.31, 0.33, 0.14], |mesh| mesh.body(-0.31, &[[0.26, 0.032, 0.032, 0.14], [0.38, 0.01, 0.01, 0.14]], 8));
    // The gun on the right.
    mesh.paint(Material::Hull);
    mesh.body(0.31, &[[-0.12, 0.02, 0.02, 0.14], [0.0, 0.058, 0.058, 0.14], [0.18, 0.04, 0.04, 0.14]], 8);
    mesh.survey_gun([0.31, 0.16, 0.14], 0.5, 0.024, &[0.3]);
}

pub fn field_rig_legs(mesh: &mut MeshBuilder) {
    // The tripod: three straight legs splayed from one head, a gold collar at its top.
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, 0.0], [-0.11, -0.03], [0.06, 0.09], 12);
    mesh.paint(Material::Panel);
    mesh.frustum([0.0, 0.0], [-0.05, -0.02], [0.1, 0.1], 14);
    for [x, y] in [[-0.35_f32, 0.24_f32], [0.35, 0.24], [0.0, -0.42]] {
        mesh.survey_pillar([x * 0.17, y * 0.17, -0.06], [x, y], 0.032);
    }
}

pub fn heavy_tank(mesh: &mut MeshBuilder) {
    // A broad low lens, the laser flowing out of its front, an array face beside it.
    mesh.paint(Material::Hull);
    mesh.lens([0.0, -0.08], -0.07, [0.25, 0.27], 0.2);
    mesh.paint(Material::Panel);
    mesh.prism(&ellipse([0.0, -0.08], [0.25, 0.27], 20), [-0.035, -0.02], [0.985, 0.98]);
    mesh.paint(Material::Glass);
    mesh.block([0.07, 0.13, -0.02], [0.17, 0.165, 0.06]);
    mesh.paint(Material::Hull);
    mesh.body(-0.02, &[[0.1, 0.08, 0.06, 0.04], [0.24, 0.05, 0.045, 0.045]], 10);
    mesh.survey_laser([-0.02, 0.2, 0.045], 0.5, 0.036, &[0.27, 0.33, 0.39]);
    mesh.detail(|mesh| {
        // A crown in two steps under a cap of black glass, eyes about its shoulders, and a pod of the
        // coils' coolant either side of the laser.
        mesh.paint(Material::Panel);
        mesh.frustum([0.0, -0.1], [0.095, 0.128], [0.115, 0.105], 20);
        mesh.paint(Material::Hull);
        mesh.frustum([0.0, -0.1], [0.12, 0.146], [0.095, 0.085], 20);
        mesh.paint(Material::Glass);
        mesh.lens([0.0, -0.1], 0.144, [0.07, 0.07], 0.03);
        eyes(mesh, &[[-0.15, 0.04, 0.065], [-0.19, -0.1, 0.06], [0.19, -0.1, 0.06]], 0.024);
        mesh.paint(Material::Hull);
        for x in [-0.115_f32, 0.075] {
            mesh.body(x, &[[0.08, 0.012, 0.012, 0.03], [0.11, 0.028, 0.028, 0.03], [0.21, 0.028, 0.028, 0.03], [0.24, 0.012, 0.012, 0.03]], 10);
        }
    });
}

pub fn engineer(mesh: &mut MeshBuilder) {
    mesh.survey_engineer_arms(1);
}

pub fn engineer_t2(mesh: &mut MeshBuilder) {
    mesh.survey_engineer_arms(2);
}

pub fn engineer_t3(mesh: &mut MeshBuilder) {
    mesh.survey_engineer_arms(3);
}

/// A light gun on a small lens.
pub fn pintle_gun(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Hull);
    mesh.lens([0.0, -0.02], 0.0, [0.19, 0.2], 0.24);
    mesh.paint(Material::Trim);
    mesh.frustum([0.0, -0.02], [0.03, 0.08], [0.192, 0.19], 16);
    mesh.survey_gun([0.0, 0.05, 0.12], 0.49, 0.042, &[0.24, 0.31]);
}
