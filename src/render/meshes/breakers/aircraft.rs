//! Its aircraft, and the turrets under and on them.

use super::super::*;

/// The Breakers' aircraft: two booms with open air between, the core slung in the gap.
/// A wing's angle still says what each is for, but a Breakers' fighter sweeps its wings
/// forward where the others' sweep back; bombers keep theirs straight.
pub fn aircraft(mesh: &mut MeshBuilder) {
    mesh.halves(|mesh, side| mesh.breakers_boom(side, [0.035, 0.12], [-0.46, 0.5], [-0.04, 0.035]));
    mesh.breakers_core([0.0, 0.0], [-0.34, -0.06], 0.036, 3);
    mesh.paint(Material::Metal);
    mesh.beam([-0.05, 0.06, 0.0], [0.05, 0.06, 0.0], 0.014, 0.018);
    mesh.paint(Material::Hull);
    mesh.main_wing(Shape::BreakersAircraft, Some((Material::Trim, 0.4)));
    mesh.breakers_fins(0.085, [-0.42, -0.26], 0.02, 0.2);
    mesh.halves(|mesh, side| {
        let x = 0.115 * side;
        mesh.breakers_rails([x, 0.02, -0.03], [x, 0.33, -0.03], 0.014, 0.006);
    });
}

pub fn scout(mesh: &mut MeshBuilder) {
    // Two needles far apart on one long, straight, narrow wing, with a radar disc parted
    // down the middle over them.
    mesh.halves(|mesh, side| {
        mesh.breakers_boom(side, [0.055, 0.105], [-0.5, 0.48], [-0.025, 0.025]);
        mesh.paint(Material::Metal);
        mesh.beam([0.075 * side, -0.14, 0.02], [0.085 * side, -0.18, 0.13], 0.008, 0.025);
        mesh.paint(Material::Trim);
        mesh.half(side, &[[0.014, -0.33], [0.07, -0.32], [0.14, -0.26], [0.17, -0.17], [0.14, -0.08], [0.07, -0.02], [0.014, -0.01]], [0.125, 0.15], [1.0, 0.95]);
    });
    mesh.paint(Material::Hull);
    mesh.wings(0.09, 0.5, [-0.02, 0.09], [0.03, 0.08], [0.012, 0.005], 0.0);
    mesh.breakers_core([0.0, 0.0], [-0.1, 0.14], 0.03, 2);
    mesh.paint(Material::Metal);
    for y in [-0.36_f32, -0.02, 0.08] {
        mesh.beam([-0.07, y, 0.0], [0.07, y, 0.0], 0.01, 0.01);
    }
    mesh.breakers_fins(0.08, [-0.48, -0.38], 0.01, 0.12);
}

pub fn bomber(mesh: &mut MeshBuilder) {
    // Two deep booms with its bombs racked in the open between them.
    mesh.halves(|mesh, side| {
        mesh.breakers_boom(side, [0.06, 0.185], [-0.5, 0.46], [-0.09, 0.075]);
        mesh.paint(Material::Metal);
        mesh.body(0.33 * side, &[[-0.12, 0.04, 0.034, -0.02], [0.08, 0.05, 0.044, -0.02], [0.24, 0.02, 0.03, -0.02]], 6);
        mesh.paint(Material::Glow);
        mesh.body(0.33 * side, &[[-0.17, 0.03, 0.026, -0.02], [-0.12, 0.04, 0.034, -0.02]], 6);
    });
    mesh.breakers_core([0.0, 0.02], [-0.34, -0.12], 0.055, 3);
    mesh.breakers_store([0.0, 0.08, -0.04], 0.24, 0.045);
    mesh.launcher_mouth([0.0, 0.05, -0.12], 0.06);
    mesh.paint(Material::Metal);
    for y in [-0.02_f32, 0.16] {
        mesh.beam([-0.08, y, 0.03], [0.08, y, 0.03], 0.016, 0.02);
    }
    mesh.paint(Material::Hull);
    mesh.main_wing(Shape::BreakersBomber, Some((Material::Trim, 0.25)));
    mesh.breakers_fins(0.13, [-0.46, -0.28], 0.04, 0.22);
}

pub fn air_superiority(mesh: &mut MeshBuilder) {
    // The longest blades, a fork of open air between them, and small foreplanes.
    mesh.halves(|mesh, side| {
        mesh.breakers_boom(side, [0.045, 0.14], [-0.48, 0.5], [-0.04, 0.035]);
        let x = 0.105 * side;
        mesh.breakers_rails([x, 0.08, -0.035], [x, 0.36, -0.035], 0.013, 0.006);
    });
    mesh.breakers_core([0.0, 0.0], [-0.38, -0.06], 0.044, 4);
    mesh.paint(Material::Metal);
    for y in [-0.01_f32, 0.12] {
        mesh.beam([-0.06, y, 0.0], [0.06, y, 0.0], 0.012, 0.03);
    }
    mesh.paint(Material::Hull);
    mesh.main_wing(Shape::BreakersAirSuperiority, Some((Material::Trim, 0.4)));
    mesh.wings(0.07, 0.19, [0.2, 0.29], [0.28, 0.33], [0.009, 0.004], 0.0);
    mesh.breakers_fins(0.1, [-0.44, -0.27], 0.02, 0.18);
}

pub fn fighter_bomber(mesh: &mut MeshBuilder) {
    // Between the two: wings swept forward half as far, and bombs under them.
    mesh.halves(|mesh, side| {
        mesh.breakers_boom(side, [0.045, 0.145], [-0.48, 0.48], [-0.055, 0.05]);
        for x in [0.22_f32, 0.33] {
            mesh.breakers_store([x * side, -0.06 + (x - 0.22) * 0.5, -0.055], 0.22, 0.026);
        }
    });
    mesh.launcher_mouth([0.0, -0.05, -0.07], 0.04);
    mesh.breakers_core([0.0, 0.0], [-0.36, -0.04], 0.044, 3);
    mesh.paint(Material::Metal);
    mesh.beam([-0.06, 0.1, 0.0], [0.06, 0.1, 0.0], 0.014, 0.03);
    mesh.paint(Material::Hull);
    mesh.main_wing(Shape::BreakersFighterBomber, Some((Material::Trim, 0.35)));
    mesh.breakers_fins(0.11, [-0.46, -0.28], 0.03, 0.18);
    mesh.weapon = 1;
    mesh.halves(|mesh, side| mesh.breakers_rails([0.12 * side, 0.12, 0.0], [0.12 * side, 0.4, 0.0], 0.014, 0.006));
}

pub fn adze(mesh: &mut MeshBuilder) {
    // A gun with wings: rails from its core out past its nose, between two short, deep booms set
    // wide apart, with broad wings swept forward off them.
    mesh.halves(|mesh, side| {
        mesh.breakers_boom(side, [0.1, 0.23], [-0.5, 0.3], [-0.08, 0.07]);
        mesh.paint(Material::Metal);
        mesh.beam([0.11 * side, 0.08, -0.02], [0.05 * side, 0.12, -0.03], 0.02, 0.03);
        mesh.beam([0.11 * side, -0.2, -0.02], [0.05 * side, -0.2, -0.03], 0.02, 0.03);
    });
    mesh.breakers_core([0.0, -0.01], [-0.4, -0.06], 0.07, 4);
    mesh.paint(Material::Hull);
    mesh.main_wing(Shape::BreakersAdze, Some((Material::Trim, 0.35)));
    mesh.breakers_fins(0.17, [-0.48, -0.28], 0.05, 0.16);
    mesh.breakers_rails([0.0, -0.08, -0.03], [0.0, 0.5, -0.03], 0.06, 0.026);
}

pub fn torpedo_bomber(mesh: &mut MeshBuilder) {
    // Its torpedo hangs whole in the open between two booms set wide apart.
    mesh.halves(|mesh, side| {
        mesh.breakers_boom(side, [0.11, 0.2], [-0.5, 0.42], [-0.035, 0.045]);
        mesh.paint(Material::Hull);
        mesh.beam([0.12 * side, 0.12, 0.02], [0.0, 0.17, 0.05], 0.022, 0.02);
    });
    mesh.breakers_store([0.0, -0.05, -0.06], 0.72, 0.042);
    mesh.launcher_mouth([0.0, 0.0, -0.1], 0.04);
    mesh.breakers_core([0.0, 0.035], [-0.2, 0.12], 0.034, 3);
    mesh.paint(Material::Metal);
    mesh.beam([-0.14, -0.14, 0.02], [0.14, -0.14, 0.02], 0.018, 0.014);
    mesh.paint(Material::Hull);
    mesh.main_wing(Shape::BreakersTorpedoBomber, Some((Material::Trim, 0.35)));
    mesh.breakers_fins(0.16, [-0.48, -0.36], 0.02, 0.14);
    mesh.paint(Material::Trim);
    mesh.halves(|mesh, side| mesh.half(side, &[[0.0, -0.47], [0.15, -0.49], [0.15, -0.42], [0.0, -0.4]], [0.02, 0.035], [1.0, 1.0]));
}

pub fn strategic_bomber(mesh: &mut MeshBuilder) {
    // Two jets flying as one: a whole fuselage either side, each with its own cockpit, needle nose
    // and burning tail, joined by the root of one great wing swept forward, the core lit in the
    // gap behind it and a pair of engines under each wing.
    mesh.halves(|mesh, side| {
        mesh.breakers_boom(side, [0.075, 0.185], [-0.5, 0.5], [-0.05, 0.05]);
        mesh.paint(Material::Glass);
        mesh.half(side, &[[0.085, 0.235], [0.108, 0.215], [0.108, 0.3], [0.09, 0.39], [0.085, 0.39]], [0.036, 0.06], [1.0, 0.72]);
        // An intake on each fuselage's outer flank.
        mesh.paint(Material::Metal);
        mesh.half(side, &[[0.13, -0.12], [0.2, -0.12], [0.195, 0.13], [0.135, 0.17]], [-0.05, 0.012], [0.9, 1.0]);
        for x in [0.285_f32, 0.345] {
            let y = 0.02 + (x - 0.285) * 0.5;
            mesh.paint(Material::Metal);
            mesh.beam([x * side, y - 0.15, -0.04], [x * side, y + 0.17, -0.04], 0.025, 0.025);
            mesh.paint(Material::Glow);
            mesh.beam([x * side, y - 0.175, -0.04], [x * side, y - 0.145, -0.04], 0.017, 0.016);
        }
    });
    mesh.breakers_core([0.0, 0.0], [-0.42, 0.12], 0.036, 6);
    // The wing's root between the two, over the core, and the bomb bay under it.
    mesh.paint(Material::Hull);
    mesh.wings(0.0, 0.09, [-0.2, 0.02], [-0.22, 0.04], [0.045, 0.036], 0.0);
    mesh.paint(Material::Panel);
    mesh.block([-0.05, -0.19, -0.075], [0.05, 0.02, -0.04]);
    mesh.launcher_mouth([0.0, -0.08, -0.085], 0.04);
    mesh.paint(Material::Metal);
    mesh.beam([-0.1, 0.1, -0.01], [0.1, 0.1, -0.01], 0.014, 0.02);
    mesh.paint(Material::Hull);
    mesh.main_wing(Shape::BreakersStrategicBomber, Some((Material::Trim, 0.35)));
    mesh.breakers_fins(0.13, [-0.46, -0.28], 0.03, 0.18);
    // A tailplane joins the two, with its guns against aircraft on it, facing aft.
    mesh.paint(Material::Hull);
    mesh.wings(0.0, 0.12, [-0.45, -0.37], [-0.46, -0.36], [0.02, 0.014], 0.03);
    mesh.dorsal_turret([0.0, -0.41, 0.048], 0.03, true, Material::Trim);
}

pub fn spy_plane(mesh: &mut MeshBuilder) {
    // A tuning fork: two thin blades almost touching, and little else.
    mesh.halves(|mesh, side| {
        mesh.breakers_boom(side, [0.02, 0.1], [-0.5, 0.5], [-0.025, 0.022]);
        mesh.paint(Material::Hull);
        mesh.half(side, &[[0.08, -0.4], [0.27, -0.2], [0.29, -0.06], [0.27, -0.08], [0.08, -0.22]], [-0.008, 0.008], [1.0, 1.0]);
        mesh.paint(Material::Trim);
        mesh.half(side, &[[0.2, -0.274], [0.274, -0.2], [0.292, -0.055], [0.268, -0.076], [0.2, -0.128]], [-0.011, 0.011], [1.0, 1.0]);
    });
    mesh.breakers_core([0.0, 0.0], [-0.42, -0.02], 0.024, 5);
    mesh.breakers_fins(0.07, [-0.46, -0.34], 0.01, 0.12);
}

pub fn gunship(mesh: &mut MeshBuilder) {
    // Two slabs of armor either side of its core, under a pair of open rotors.
    mesh.halves(|mesh, side| {
        mesh.paint(Material::Hull);
        let slab = [[0.045, -0.4], [0.1, -0.46], [0.15, -0.16], [0.14, 0.18], [0.07, 0.48], [0.045, 0.48]];
        mesh.half(side, &slab, [-0.24, -0.12], [0.8, 1.0]);
        mesh.half(side, &slab, [-0.12, 0.0], [1.0, 0.8]);
        mesh.paint(Material::Trim);
        mesh.half(side, &[[0.06, -0.28], [0.095, -0.3], [0.12, -0.14], [0.11, 0.12], [0.06, 0.26]], [-0.004, 0.01], [1.0, 0.95]);
        mesh.paint(Material::Metal);
        mesh.beam([0.12 * side, -0.02, -0.06], [0.3 * side, 0.02, 0.04], 0.03, 0.018);
        mesh.beam([0.12 * side, 0.06, -0.17], [0.23 * side, 0.08, -0.17], 0.02, 0.012);
        mesh.paint(Material::Hull);
        mesh.beam([0.23 * side, -0.02, -0.19], [0.23 * side, 0.17, -0.19], 0.036, 0.03);
        mesh.paint(Material::Glow);
        mesh.beam([0.085 * side, -0.445, -0.12], [0.085 * side, -0.42, -0.12], 0.02, 0.04);
        mesh.breakers_rotor([0.3 * side, 0.02], 0.195, 0.1);
    });
    mesh.breakers_core([0.0, -0.09], [-0.32, 0.2], 0.05, 4);
    mesh.paint(Material::Metal);
    mesh.block([-0.055, 0.25, -0.24], [0.055, 0.39, -0.15]);
    mesh.breakers_fins(0.09, [-0.44, -0.3], -0.02, 0.13);
}

pub fn heavy_gunship(mesh: &mut MeshBuilder) {
    // The same, broader and longer, under two pairs of rotors.
    mesh.halves(|mesh, side| {
        mesh.paint(Material::Hull);
        let slab = [[0.05, -0.44], [0.13, -0.49], [0.18, -0.2], [0.18, 0.18], [0.09, 0.49], [0.05, 0.49]];
        mesh.half(side, &slab, [-0.28, -0.14], [0.8, 1.0]);
        mesh.half(side, &slab, [-0.14, 0.0], [1.0, 0.82]);
        mesh.paint(Material::Trim);
        mesh.half(side, &[[0.07, -0.34], [0.12, -0.36], [0.15, -0.18], [0.148, 0.15], [0.07, 0.31]], [-0.004, 0.012], [1.0, 0.95]);
        for y in [-0.25_f32, 0.25] {
            mesh.paint(Material::Metal);
            mesh.beam([0.14 * side, y * 0.8, -0.07], [0.31 * side, y, 0.05], 0.03, 0.02);
            mesh.breakers_rotor([0.31 * side, y], 0.18, 0.12);
        }
        mesh.paint(Material::Hull);
        mesh.beam([0.17 * side, 0.0, -0.18], [0.26 * side, 0.02, -0.19], 0.05, 0.014);
        mesh.beam([0.27 * side, -0.12, -0.21], [0.27 * side, 0.15, -0.21], 0.036, 0.036);
        mesh.paint(Material::Glow);
        mesh.beam([0.1 * side, -0.478, -0.14], [0.1 * side, -0.44, -0.14], 0.02, 0.036);
    });
    mesh.breakers_core([0.0, -0.1], [-0.38, 0.24], 0.06, 6);
    mesh.paint(Material::Metal);
    mesh.block([-0.06, 0.23, -0.26], [0.06, 0.37, -0.16]);
    mesh.frustum([0.0, -0.02], [-0.06, 0.02], [0.075, 0.065], 8);
}

/// The Breakers' transports are open frames: two long rails with their load hung between
/// them, and open rotors outside, two for each tech level.
pub fn transport(mesh: &mut MeshBuilder) {
    mesh.breakers_transport(&[0.0], 0.16);
}

pub fn transport_t2(mesh: &mut MeshBuilder) {
    mesh.breakers_transport(&[-0.25, 0.22], 0.14);
    mesh.paint(Material::Metal);
    mesh.block([-0.1, 0.29, -0.08], [0.1, 0.39, 0.0]);
}

pub fn transport_t3(mesh: &mut MeshBuilder) {
    mesh.breakers_transport(&[-0.32, 0.0, 0.32], 0.125);
    mesh.paint(Material::Metal);
    mesh.block([-0.1, 0.31, -0.08], [0.1, 0.41, 0.0]);
    mesh.block([-0.1, 0.09, 0.07], [0.1, 0.19, 0.13]);
    // Its shield: an emitter aft, held up in two claws.
    mesh.halves(|mesh, side| {
        mesh.paint(Material::Hull);
        mesh.beam([0.1 * side, -0.22, 0.09], [0.085 * side, -0.22, 0.24], 0.012, 0.025);
    });
    mesh.paint(Material::Glow);
    mesh.ball([0.0, -0.22, 0.2], 0.06, 10, 5);
}

pub fn chin_turret(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, 0.0], [-0.08, 0.0], [0.1, 0.12], 6);
    mesh.halves(|mesh, side| {
        mesh.paint(Material::Trim);
        mesh.half(side, &[[0.06, -0.15], [0.12, -0.16], [0.18, -0.04], [0.14, 0.1], [0.06, 0.15]], [-0.34, -0.07], [0.8, 1.0]);
        mesh.breakers_rails([0.09 * side, 0.02, -0.22], [0.09 * side, 0.46, -0.22], 0.036, 0.018);
    });
    mesh.paint(Material::Glow);
    mesh.ball([0.0, 0.0, -0.19], 0.075, 8, 4);
}

pub fn dorsal_turret(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, 0.0], [0.0, 0.06], [0.2, 0.18], 8);
    mesh.halves(|mesh, side| {
        mesh.paint(Material::Hull);
        mesh.half(side, &[[0.05, -0.18], [0.13, -0.2], [0.2, -0.04], [0.15, 0.1], [0.05, 0.15]], [0.05, 0.2], [1.0, 0.82]);
        mesh.paint(Material::Trim);
        mesh.half(side, &[[0.065, -0.13], [0.12, -0.14], [0.165, -0.04], [0.13, 0.06], [0.065, 0.09]], [0.195, 0.215], [1.0, 0.95]);
        mesh.breakers_rails([0.08 * side, 0.04, 0.13], [0.08 * side, 0.46, 0.3], 0.03, 0.014);
    });
    mesh.breakers_core([0.0, 0.13], [-0.16, 0.04], 0.04, 2);
}
