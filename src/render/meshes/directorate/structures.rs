//! Its buildings and defenses.

use super::super::*;

/// The Directorate's factories: whatever they make takes shape inside rings of light.
pub fn factory(mesh: &mut MeshBuilder) {
    mesh.survey_plinth([0.48, 0.46], -0.44);
    mesh.survey_gate(0.0, 0.44, -0.44, 0.78, 0.07);
    mesh.survey_station([-0.19, 0.37], -0.44, 0.07, 0.14);
}

pub fn factory_t2(mesh: &mut MeshBuilder) {
    mesh.survey_plinth([0.49, 0.47], -0.44);
    for x in [-0.14_f32, 0.14] {
        mesh.survey_gate(x, 0.44, -0.44, 0.8, 0.06);
    }
    mesh.survey_mast(0.42, -0.44, 0.42, 0.05);
    for x in [-0.23_f32, 0.23] {
        mesh.survey_station([x, -0.37], -0.44, 0.06, 0.13);
    }
}

pub fn factory_t3(mesh: &mut MeshBuilder) {
    mesh.survey_plinth([0.49, 0.48], -0.44);
    for (x, rise) in [(-0.21_f32, 0.7), (0.0, 0.88), (0.21, 0.7)] {
        mesh.survey_gate(x, 0.45, -0.44, rise, 0.055);
    }
}

pub fn factory_t2_support(mesh: &mut MeshBuilder) {
    mesh.survey_plinth([0.48, 0.46], -0.44);
    mesh.survey_gate(0.12, 0.42, -0.44, 0.62, 0.06);
    mesh.survey_station([-0.17, 0.33], -0.44, 0.12, 0.3);
}

pub fn factory_t3_support(mesh: &mut MeshBuilder) {
    mesh.survey_plinth([0.49, 0.47], -0.44);
    for x in [-0.14_f32, 0.14] {
        mesh.survey_gate(x, 0.42, -0.44, 0.68, 0.055);
    }
    for (x, y) in [(-0.2_f32, -0.34_f32), (0.2, 0.34)] {
        mesh.survey_station([x, y], -0.44, 0.09, 0.24);
    }
}

pub fn air_factory(mesh: &mut MeshBuilder) {
    mesh.survey_plinth([0.48, 0.48], -0.43);
    mesh.survey_lift_ring(0.34, 0.05, -0.43, true);
    mesh.survey_station([0.36, -0.36], -0.43, 0.07, 0.2);
}

pub fn air_factory_t2(mesh: &mut MeshBuilder) {
    mesh.survey_plinth([0.49, 0.49], -0.43);
    mesh.survey_lift_ring(0.34, 0.0, -0.43, true);
    mesh.survey_lift_ring(0.24, 0.22, -0.43, false);
    mesh.paint(Material::Hull);
    mesh.lens([0.0, 0.43], -0.43, [0.22, 0.07], 0.22);
}

pub fn air_factory_t3(mesh: &mut MeshBuilder) {
    mesh.survey_plinth([0.49, 0.49], -0.43);
    mesh.survey_lift_ring(0.36, -0.05, -0.43, true);
    mesh.survey_lift_ring(0.27, 0.16, -0.43, false);
    mesh.survey_lift_ring(0.18, 0.34, -0.43, false);
    mesh.survey_mast(-0.44, -0.43, 0.48, 0.05);
}

pub fn air_factory_t2_support(mesh: &mut MeshBuilder) {
    mesh.survey_plinth([0.48, 0.48], -0.43);
    mesh.survey_lift_ring(0.32, -0.12, -0.43, true);
    mesh.survey_station([-0.38, 0.0], -0.43, 0.09, 0.26);
}

pub fn air_factory_t3_support(mesh: &mut MeshBuilder) {
    mesh.survey_plinth([0.49, 0.49], -0.43);
    mesh.survey_lift_ring(0.32, -0.05, -0.43, true);
    for x in [-0.38_f32, 0.38] {
        for y in [-0.38_f32, 0.38] {
            mesh.survey_station([x, y], -0.43, 0.07, 0.2);
        }
    }
}

pub fn naval_factory(mesh: &mut MeshBuilder) {
    mesh.survey_dock_arms();
    mesh.survey_gate(0.0, 0.43, -0.36, 0.7, 0.07);
}

pub fn naval_factory_t2(mesh: &mut MeshBuilder) {
    mesh.survey_dock_arms();
    for x in [-0.22_f32, 0.22] {
        mesh.survey_gate(x, 0.43, -0.36, 0.74, 0.06);
    }
    mesh.survey_mast(0.41, -0.32, 0.45, 0.05);
}

pub fn naval_factory_t3(mesh: &mut MeshBuilder) {
    mesh.survey_dock_arms();
    for (x, rise) in [(-0.3_f32, 0.62), (0.0, 0.8), (0.3, 0.62)] {
        mesh.survey_gate(x, 0.43, -0.36, rise, 0.055);
    }
}

pub fn naval_factory_t2_support(mesh: &mut MeshBuilder) {
    mesh.survey_dock_arms();
    mesh.survey_gate(0.15, 0.43, -0.36, 0.6, 0.06);
    mesh.survey_station([-0.3, 0.41], -0.32, 0.08, 0.22);
}

pub fn naval_factory_t3_support(mesh: &mut MeshBuilder) {
    mesh.survey_dock_arms();
    for x in [-0.12_f32, 0.12] {
        mesh.survey_gate(x, 0.43, -0.36, 0.64, 0.055);
    }
    for x in [-0.38_f32, 0.38] {
        mesh.survey_station([x, x.signum() * 0.405], -0.32, 0.06, 0.18);
    }
}

pub fn raise_ring(mesh: &mut MeshBuilder) {
    const SEGMENTS: usize = 20;
    let at = |index: usize, radius: f32, z: f32| {
        let angle = index as f32 / SEGMENTS as f32 * std::f32::consts::TAU;
        Vec3::new(angle.cos() * radius, angle.sin() * radius, z)
    };
    mesh.paint(Material::Glow);
    for index in 0..SEGMENTS {
        let next = (index + 1) % SEGMENTS;
        let corners = |z: f32| [at(index, 0.45, z), at(next, 0.45, z), at(next, 0.49, z), at(index, 0.49, z)];
        mesh.cuboid(corners(-0.5), corners(0.5));
    }
    mesh.moving(motion::SPIN, [0.0; 3], |mesh| {
        for step in 0..4 {
            let angle = (step as f32 + 0.5) / 4.0 * std::f32::consts::TAU;
            let (x, y) = (angle.cos() * 0.47, angle.sin() * 0.47);
            mesh.paint(Material::Hull);
            mesh.block([x - 0.03, y - 0.03, -0.5], [x + 0.03, y + 0.03, 0.5]);
        }
    });
}

pub fn extractor(mesh: &mut MeshBuilder) {
    mesh.survey_extractor(0);
}

pub fn extractor_t2(mesh: &mut MeshBuilder) {
    mesh.survey_extractor(1);
}

pub fn extractor_t3(mesh: &mut MeshBuilder) {
    mesh.survey_extractor(2);
}

pub fn generator(mesh: &mut MeshBuilder) {
    mesh.survey_generator(0);
}

pub fn generator_t2(mesh: &mut MeshBuilder) {
    mesh.survey_generator(1);
}

pub fn generator_t3(mesh: &mut MeshBuilder) {
    mesh.survey_generator(2);
}

/// Fabricators: matter made from light, squeezed between two ceramic shells.
pub fn fabricator(mesh: &mut MeshBuilder) {
    mesh.survey_disc(0.46, -0.36);
    mesh.paint(Material::Hull);
    mesh.pod([0.0, 0.0], [-0.36, -0.1], [0.33, 0.33]);
    mesh.paint(Material::Glow);
    mesh.moving(motion::PULSE, [0.0; 3], |mesh| mesh.frustum([0.0, 0.0], [-0.14, 0.1], [0.27, 0.27], 20));
    mesh.paint(Material::Hull);
    for step in 0..6 {
        let angle = (step as f32 + 0.5) / 6.0 * std::f32::consts::TAU;
        let (x, y) = (angle.cos() * 0.29, angle.sin() * 0.29);
        mesh.beam([x, y, -0.2], [x, y, 0.12], 0.022, 0.022);
    }
    mesh.lens([0.0, 0.0], 0.08, [0.34, 0.34], 0.26);
    mesh.paint(Material::Trim);
    mesh.frustum([0.0, 0.0], [0.27, 0.36], [0.24, 0.14], 16);
    mesh.paint(Material::Panel);
    mesh.frustum([0.0, 0.0], [0.08, 0.11], [0.35, 0.35], 20);
}

pub fn fabricator_t3(mesh: &mut MeshBuilder) {
    mesh.survey_disc(0.48, -0.38);
    mesh.paint(Material::Hull);
    mesh.pod([0.0, 0.0], [-0.38, -0.16], [0.32, 0.32]);
    mesh.paint(Material::Glow);
    mesh.moving(motion::PULSE, [0.0; 3], |mesh| {
        for z in [-0.2_f32, 0.06] {
            mesh.frustum([0.0, 0.0], [z, z + 0.16], [0.25, 0.25], 20);
        }
    });
    mesh.paint(Material::Hull);
    mesh.prism(&ellipse([0.0, 0.0], [0.31, 0.31], 20), [-0.05, 0.07], [1.0, 1.0]);
    mesh.lens([0.0, 0.0], 0.21, [0.32, 0.32], 0.24);
    mesh.paint(Material::Trim);
    mesh.frustum([0.0, 0.0], [0.38, 0.47], [0.23, 0.12], 16);
    mesh.frustum([0.0, 0.0], [-0.01, 0.03], [0.316, 0.316], 20);
    // Four gold-nosed fins hold the shells in line.
    for step in 0..4 {
        let angle = (step as f32 + 0.5) / 4.0 * std::f32::consts::TAU;
        let (x, y) = (angle.cos(), angle.sin());
        mesh.paint(Material::Hull);
        mesh.beam([x * 0.42, y * 0.42, -0.4], [x * 0.38, y * 0.38, 0.1], 0.035, 0.035);
        mesh.beam([x * 0.38, y * 0.38, 0.08], [x * 0.27, y * 0.27, 0.28], 0.032, 0.032);
        mesh.paint(Material::Panel);
        mesh.beam([x * 0.42, y * 0.42, -0.06], [x * 0.41, y * 0.41, 0.03], 0.045, 0.045);
    }
}

/// One tall flue drawn in at the waist over the vent, in a lit collar, with three gold heat pipes.
pub fn geothermal_plant(mesh: &mut MeshBuilder) {
    mesh.survey_disc(0.48, -0.34);
    mesh.survey_ring([0.0, 0.0], [-0.34, -0.24], 0.27, 0.36, 14, true);
    mesh.paint(Material::Hull);
    for pair in [[-0.34_f32, 0.25_f32], [-0.12, 0.17], [0.12, 0.14], [0.36, 0.17]].windows(2) {
        mesh.frustum([0.0, 0.0], [pair[0][0], pair[1][0]], [pair[0][1], pair[1][1]], 16);
    }
    mesh.paint(Material::Trim);
    mesh.frustum([0.0, 0.0], [0.36, 0.46], [0.18, 0.2], 16);
    mesh.paint(Material::Glow);
    mesh.frustum([0.0, 0.0], [0.46, 0.47], [0.14, 0.14], 14);
    for step in 0..3 {
        let angle = (step as f32 / 3.0 + 0.08) * std::f32::consts::TAU;
        let (x, y) = (angle.cos(), angle.sin());
        mesh.paint(Material::Panel);
        mesh.beam([x * 0.41, y * 0.41, -0.36], [x * 0.38, y * 0.38, -0.04], 0.03, 0.03);
        mesh.beam([x * 0.39, y * 0.39, -0.05], [x * 0.14, y * 0.14, 0.08], 0.028, 0.028);
        mesh.paint(Material::Hull);
        mesh.ball([x * 0.385, y * 0.385, -0.04], 0.05, 8, 4);
    }
}

/// Three sealed capsules of materiel, one taller than the others.
pub fn storage(mesh: &mut MeshBuilder) {
    mesh.survey_disc(0.48, -0.38);
    for (step, top) in [(0, 0.4_f32), (1, 0.18), (2, 0.18)] {
        let angle = (step as f32 / 3.0 + 0.25) * std::f32::consts::TAU;
        mesh.survey_capsule([angle.cos() * 0.235, angle.sin() * 0.235], [-0.38, top], 0.19);
    }
    mesh.detail(|mesh| {
        // Gold hoops about each capsule, a black-glass gauge down each, and pipes joining their feet.
        for (step, top) in [(0, 0.4_f32), (1, 0.18), (2, 0.18)] {
            let (sin, cos) = ((step as f32 / 3.0 + 0.25) * std::f32::consts::TAU).sin_cos();
            let center = [cos * 0.235, sin * 0.235];
            mesh.paint(Material::Panel);
            for share in [0.16_f32, 0.42] {
                let z = -0.38 + (top + 0.38) * share;
                mesh.frustum(center, [z, z + 0.022], [0.196, 0.196], 16);
            }
            mesh.paint(Material::Glass);
            mesh.rod([center[0] + cos * 0.188, center[1] + sin * 0.188, -0.32], [center[0] + cos * 0.188, center[1] + sin * 0.188, -0.38 + (top + 0.38) * 0.55], 0.02);
        }
    });
}

/// A ring of lit cells about a gold spine, under one ceramic crown.
pub fn energy_storage(mesh: &mut MeshBuilder) {
    mesh.survey_disc(0.48, -0.38);
    mesh.paint(Material::Panel);
    mesh.frustum([0.0, 0.0], [-0.38, 0.28], [0.12, 0.1], 10);
    for step in 0..6 {
        let angle = step as f32 / 6.0 * std::f32::consts::TAU;
        let center = [angle.cos() * 0.29, angle.sin() * 0.29];
        mesh.paint(Material::Hull);
        mesh.frustum(center, [-0.38, -0.28], [0.12, 0.11], 7);
        mesh.paint(Material::Glow);
        mesh.frustum(center, [-0.28, 0.1], [0.085, 0.085], 7);
        mesh.paint(Material::Hull);
        mesh.frustum(center, [0.1, 0.2], [0.11, 0.085], 7);
    }
    mesh.paint(Material::Trim);
    mesh.lens([0.0, 0.0], 0.22, [0.22, 0.22], 0.14);
}

/// Defenses stand on floating discs, taller and wider with each tier.
pub fn point_defense_base(mesh: &mut MeshBuilder) {
    mesh.survey_disc(0.43, -0.26);
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, 0.0], [-0.26, -0.08], [0.2, 0.17], 12);
}

/// The T2's: a deep drum of ceramic in two tiers, a line of light between them and four pods about it.
pub fn point_defense_base_t2(mesh: &mut MeshBuilder) {
    mesh.survey_disc(0.49, -0.2);
    mesh.paint(Material::Glow);
    mesh.frustum([0.0, 0.0], [-0.2, -0.16], [0.43, 0.43], 20);
    mesh.paint(Material::Hull);
    mesh.frustum([0.0, 0.0], [-0.16, 0.1], [0.47, 0.44], 20);
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, 0.0], [0.1, 0.16], [0.38, 0.36], 16);
    for step in 0..4 {
        let angle = (step as f32 + 0.5) / 4.0 * std::f32::consts::TAU;
        let center = [angle.cos() * 0.42, angle.sin() * 0.42];
        mesh.paint(Material::Hull);
        mesh.lens_of(center, -0.48, [0.08, 0.08], 0.62, 12);
        mesh.paint(Material::Trim);
        mesh.frustum(center, [0.09, 0.16], [0.055, 0.03], 8);
    }
}

/// The T3's: a tower as tall as its plot is wide, three tiers of ceramic with light between them, a
/// level ring floating about its waist.
pub fn heavy_defense_base(mesh: &mut MeshBuilder) {
    mesh.survey_disc(0.49, -0.24);
    mesh.paint(Material::Glow);
    mesh.frustum([0.0, 0.0], [-0.24, -0.2], [0.42, 0.42], 20);
    mesh.paint(Material::Hull);
    mesh.frustum([0.0, 0.0], [-0.2, 0.2], [0.45, 0.41], 20);
    mesh.survey_ring([0.0, 0.0], [0.0, 0.07], 0.44, 0.5, 20, true);
    mesh.paint(Material::Panel);
    mesh.frustum([0.0, 0.0], [0.2, 0.24], [0.43, 0.43], 20);
    mesh.paint(Material::Hull);
    mesh.frustum([0.0, 0.0], [0.24, 0.38], [0.47, 0.43], 20);
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, 0.0], [0.38, 0.44], [0.35, 0.33], 16);
    // Six ribs hold the ring off the tower.
    mesh.paint(Material::Panel);
    for step in 0..6 {
        let (sin, cos) = ((step as f32 + 0.5) / 6.0 * std::f32::consts::TAU).sin_cos();
        mesh.beam([cos * 0.4, sin * 0.4, 0.035], [cos * 0.46, sin * 0.46, 0.035], 0.022, 0.02);
    }
}

pub fn point_defense(mesh: &mut MeshBuilder) {
    mesh.survey_gun_house(-0.08, 0.24, 0.34);
    mesh.survey_gun([0.0, 0.12, 0.05], 0.48, 0.042, &[0.26, 0.33]);
}

/// The T2's guns: two, collared, out of a dome nearly as wide as its plot. It is squeezed into its box
/// (`T2_POINT_DEFENSE_REACH`).
pub fn point_defense_t2(mesh: &mut MeshBuilder) {
    mesh.survey_gun_house(0.14, 0.45, 0.56);
    for x in [-0.17_f32, 0.17] {
        mesh.survey_gun([x, 0.22, 0.34], 0.83, 0.062, &[0.46, 0.54, 0.62]);
    }
}

/// The T3's: one great gun as thick as a tank through three focusing hoops, out of the widest dome,
/// under a level halo. It is squeezed into its box (`HEAVY_POINT_DEFENSE_REACH`).
pub fn heavy_point_defense(mesh: &mut MeshBuilder) {
    mesh.survey_gun_house(0.42, 0.46, 0.62);
    mesh.survey_gun([0.0, 0.26, 0.68], 1.09, 0.12, &[0.44]);
    for (y, reach) in [(0.52_f32, 0.34_f32), (0.68, 0.305), (0.84, 0.27)] {
        mesh.survey_hoop([reach - 0.055, reach], 0.68, [y, y + 0.05], 14, Material::Hull);
        mesh.survey_hoop([reach - 0.075, reach - 0.055], 0.68, [y + 0.008, y + 0.042], 14, Material::Glow);
    }
    // The cradle the hoops stand in, either side of the gun.
    mesh.paint(Material::Panel);
    for x in [-1.0_f32, 1.0] {
        mesh.beam([x * 0.335, 0.2, 0.68], [x * 0.255, 0.87, 0.68], 0.022, 0.03);
    }
    mesh.survey_orbit([0.3, 0.38], [1.12, 1.16], 16, Material::Hull);
    mesh.survey_orbit([0.27, 0.3], [1.125, 1.155], 16, Material::Glow);
    mesh.paint(Material::Panel);
    for step in 0..3 {
        let (sin, cos) = ((step as f32 / 3.0 + 0.25) * std::f32::consts::TAU).sin_cos();
        mesh.beam([cos * 0.33, sin * 0.33, 0.8], [cos * 0.33, sin * 0.33, 1.13], 0.018, 0.018);
    }
}

pub fn torpedo_launcher(mesh: &mut MeshBuilder) {
    mesh.survey_torpedo_turret(0.27, &[0.0]);
}

pub fn torpedo_launcher_t2(mesh: &mut MeshBuilder) {
    mesh.survey_torpedo_turret(0.36, &[-0.18, 0.18]);
    mesh.survey_mast(-0.16, 0.1, 0.46, 0.06);
}

pub fn anti_air_mount(mesh: &mut MeshBuilder) {
    mesh.survey_disc(0.4, -0.34);
    mesh.paint(Material::Hull);
    mesh.frustum([0.0, 0.0], [-0.34, -0.1], [0.2, 0.12], 14);
    mesh.paint(Material::Panel);
    mesh.frustum([0.0, 0.0], [-0.34, -0.31], [0.215, 0.215], 14);
}

/// A tracking array leaning back between two long rail guns.
pub fn anti_air_gun(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Hull);
    mesh.lens([0.0, -0.04], -0.12, [0.2, 0.22], 0.24);
    mesh.survey_array(0.13, [0.0, 0.06], [0.07, 0.34]);
    for x in [-0.2_f32, 0.2] {
        mesh.paint(Material::Hull);
        mesh.ball([x, -0.08, 0.0], 0.065, 8, 4);
        mesh.survey_raised_gun([x, -0.1, 0.0], [x, 0.38, 0.42], 0.03, &[0.3, 0.45, 0.6]);
    }
}

pub fn flak_pit(mesh: &mut MeshBuilder) {
    mesh.survey_disc(0.48, -0.4);
    mesh.survey_ring([0.0, 0.0], [-0.4, -0.22], 0.35, 0.45, 18, true);
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, 0.0], [-0.4, -0.08], [0.24, 0.18], 12);
}

/// Four short guns side by side in a broad lens, before a wide array.
pub fn flak_gun(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Hull);
    mesh.lens([0.0, -0.02], -0.1, [0.31, 0.29], 0.28);
    mesh.paint(Material::Panel);
    mesh.prism(&ellipse([0.0, -0.02], [0.31, 0.29], 20), [-0.07, -0.04], [1.01, 1.01]);
    for x in [-0.165_f32, -0.055, 0.055, 0.165] {
        mesh.survey_raised_gun([x, 0.02, 0.08], [x, 0.31, 0.38], 0.03, &[0.45, 0.65]);
    }
    mesh.survey_array(0.22, [-0.16, 0.14], [-0.24, 0.4]);
}

pub fn sam_outriggers(mesh: &mut MeshBuilder) {
    mesh.survey_disc(0.3, -0.32);
    mesh.paint(Material::Hull);
    mesh.frustum([0.0, 0.0], [-0.32, -0.06], [0.2, 0.13], 14);
    // Three arched legs out to flat feet.
    for step in 0..3 {
        let angle = (step as f32 / 3.0 + 0.25) * std::f32::consts::TAU;
        let (x, y) = (angle.cos(), angle.sin());
        mesh.paint(Material::Hull);
        mesh.beam([x * 0.14, y * 0.14, -0.2], [x * 0.33, y * 0.33, -0.22], 0.05, 0.04);
        mesh.beam([x * 0.32, y * 0.32, -0.21], [x * 0.41, y * 0.41, -0.46], 0.042, 0.036);
        mesh.paint(Material::Trim);
        mesh.beam([x * 0.17, y * 0.17, -0.152], [x * 0.32, y * 0.32, -0.172], 0.04, 0.012);
        mesh.paint(Material::Metal);
        mesh.frustum([x * 0.41, y * 0.41], [-0.5, -0.46], [0.085, 0.06], 12);
    }
}

/// Four round tubes raised together through two gold bands, with a black-glass seeker between.
pub fn sam_launcher(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Hull);
    mesh.lens([0.0, -0.06], -0.1, [0.2, 0.2], 0.2);
    let height = |y: f32| 0.13 + (y + 0.26) * 0.6;
    for x in [-0.27_f32, -0.09, 0.09, 0.27] {
        mesh.paint(Material::Hull);
        mesh.body(x, &[[-0.3, 0.05, 0.05, height(-0.3)], [-0.27, 0.075, 0.075, height(-0.27)], [0.22, 0.075, 0.075, height(0.22)]], 10);
        mesh.paint(Material::Trim);
        mesh.body(x, &[[-0.2, 0.08, 0.08, height(-0.2)], [-0.06, 0.08, 0.08, height(-0.06)]], 10);
        mesh.paint(Material::Glow);
        mesh.body(x, &[[0.22, 0.055, 0.055, height(0.22)], [0.27, 0.012, 0.012, height(0.27)]], 8);
        mesh.launcher_mouth([x, 0.27, height(0.27)], 0.05);
    }
    mesh.paint(Material::Panel);
    for y in [0.02_f32, 0.14] {
        mesh.beam([-0.35, y, height(y)], [0.35, y, height(y)], 0.018, 0.05);
    }
}

/// The T2 artillery's mount: round tiers, and a level ring of light held up round the gun's cradle.
pub fn artillery_pad(mesh: &mut MeshBuilder) {
    mesh.survey_disc(0.48, -0.36);
    mesh.paint(Material::Panel);
    mesh.frustum([0.0, 0.0], [-0.36, -0.33], [0.4, 0.4], 18);
    mesh.paint(Material::Hull);
    mesh.frustum([0.0, 0.0], [-0.33, -0.12], [0.34, 0.24], 16);
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, 0.0], [-0.12, 0.04], [0.2, 0.18], 14);
    for step in 0..4 {
        let angle = (step as f32 + 0.5) / 4.0 * std::f32::consts::TAU;
        let at = |reach: f32, z: f32| [angle.cos() * reach, angle.sin() * reach, z];
        mesh.beam(at(0.4, -0.36), at(0.43, -0.06), 0.03, 0.03);
    }
    mesh.survey_ring([0.0, 0.0], [-0.08, 0.0], 0.36, 0.49, 24, true);
}

/// Artillery: one great ceramic egg over its mount's ring, laid along the thick, collared barrel
/// that it raises and kicks back with, where a point defense is an upright dome. It is squeezed
/// into its box (`T2_ARTILLERY_REACH`).
pub fn artillery_gun(mesh: &mut MeshBuilder) {
    let (from, to) = ([0.0, -0.05, 0.36], [0.0, 1.15, 0.66]);
    let at = |t: f32| [0.0, from[1] + (to[1] - from[1]) * t, from[2] + (to[2] - from[2]) * t];
    // The egg's middle line runs on along the barrel's.
    let ring = |t: f32, radius: f32| [at(t)[1], radius, radius, at(t)[2]];
    mesh.moving(motion::RECOIL, from, |mesh| {
        mesh.paint(Material::Trim);
        mesh.body(0.0, &[ring(-0.54, 0.1), ring(-0.47, 0.22), ring(-0.36, 0.32), ring(-0.22, 0.39)], 16);
        mesh.paint(Material::Hull);
        mesh.body(0.0, &[ring(-0.22, 0.39), ring(0.0, 0.42), ring(0.12, 0.4)], 16);
        mesh.paint(Material::Panel);
        mesh.body(0.0, &[ring(0.11, 0.415), ring(0.16, 0.405)], 16);
        mesh.paint(Material::Hull);
        mesh.body(0.0, &[ring(0.15, 0.39), ring(0.28, 0.32), ring(0.38, 0.22), ring(0.43, 0.15)], 16);
        mesh.paint(Material::Metal);
        mesh.tube(at(0.36), to, 0.1);
        for along in [0.48_f32, 0.6, 0.72] {
            mesh.tube(at(along), at(along + 0.05), 0.16);
        }
        mesh.paint(Material::Hull);
        mesh.tube(at(0.86), to, 0.145);
        mesh.paint(Material::Glass);
        mesh.tube(at(0.95), at(1.005), 0.095);
    });
    mesh.flash(to, 0.18);
}

pub fn artillery_emplacement(mesh: &mut MeshBuilder) {
    mesh.survey_disc(0.49, -0.43);
    mesh.survey_ring([0.0, 0.0], [-0.43, -0.35], 0.36, 0.46, 24, true);
    mesh.paint(Material::Glass);
    mesh.frustum([0.0, 0.0], [-0.43, -0.42], [0.33, 0.33], 20);
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, 0.0], [-0.42, -0.4], [0.27, 0.25], 20);
    for step in 0..4 {
        let angle = (step as f32 + 0.5) / 4.0 * std::f32::consts::TAU;
        mesh.survey_station([angle.cos() * 0.41, angle.sin() * 0.41], -0.36, 0.055, 0.13);
    }
}

pub fn artillery_gun_t3(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Hull);
    mesh.lens([0.0, -0.18], -0.44, [0.22, 0.28], 0.2);
    mesh.paint(Material::Trim);
    mesh.frustum([0.0, -0.26], [-0.3, -0.232], [0.15, 0.08], 16);
    mesh.paint(Material::Panel);
    mesh.prism(&ellipse([0.0, -0.18], [0.22, 0.28], 20), [-0.425, -0.408], [1.01, 1.01]);
    for x in [-0.1_f32, 0.1] {
        mesh.paint(Material::Hull);
        mesh.beam([x, -0.1, -0.33], [x, 0.12, -0.29], 0.026, 0.026);
    }
    mesh.survey_raised_gun([0.0, -0.14, -0.314], [0.0, 0.478, -0.226], 0.034, &[0.26, 0.36, 0.46, 0.56, 0.66]);
}

/// The Isochrone's works: three round terraces, each edged with a line of light, under a halo as
/// wide as they are that floats on eight leaning ribs, with a gold node over each of them.
pub fn isochrone_rings(mesh: &mut MeshBuilder) {
    mesh.survey_disc(0.47, -0.39);
    for (radius, z) in [(0.375_f32, [-0.39_f32, -0.27_f32]), (0.31, [-0.27, -0.15])] {
        let outline = ellipse([0.0, 0.0], [radius, radius], 18);
        mesh.paint(Material::Hull);
        mesh.prism(&outline, [z[0], z[1] - 0.016], [1.06, 1.0]);
        mesh.paint(Material::Glow);
        mesh.prism(&outline, [z[1] - 0.016, z[1] - 0.004], [1.012, 1.012]);
        mesh.paint(Material::Hull);
        mesh.prism(&outline, [z[1] - 0.004, z[1]], [1.0, 0.98]);
    }
    // The turntable the gun floats over.
    mesh.paint(Material::Glass);
    mesh.frustum([0.0, 0.0], [-0.15, -0.14], [0.29, 0.29], 16);
    mesh.survey_orbit([0.2, 0.225], [-0.14, -0.128], 16, Material::Glow);
    // The halo: a ceramic ring with the team's color round its outside and light round its inside.
    mesh.survey_orbit([0.43, 0.492], [0.03, 0.075], 24, Material::Hull);
    mesh.survey_orbit([0.418, 0.43], [0.04, 0.065], 24, Material::Glow);
    mesh.survey_orbit([0.442, 0.488], [0.075, 0.083], 24, Material::Trim);
    for step in 0..8 {
        let (sin, cos) = ((step as f32 + 0.5) / 8.0 * std::f32::consts::TAU).sin_cos();
        let at = |out: f32, z: f32| [cos * out, sin * out, z];
        mesh.paint(Material::Hull);
        mesh.tube(at(0.43, -0.42), at(0.485, -0.2), 0.026);
        mesh.tube(at(0.485, -0.21), at(0.462, 0.04), 0.02);
        mesh.paint(Material::Panel);
        let node = [cos * 0.455, sin * 0.455];
        mesh.frustum(node, [0.075, 0.1], [0.04, 0.038], 8);
        mesh.frustum(node, [0.1, 0.118], [0.038, 0.02], 8);
    }
    // Rings of light gathering over the terraces while it is powered.
    mesh.survey_pulses([0.0, 0.0], &[[-0.33, 0.425], [-0.21, 0.35]], 0.012);
    mesh.detail(|mesh| {
        // Lamps round the outside of the halo.
        for step in 0..16 {
            let (sin, cos) = ((step as f32 + 0.5) / 16.0 * std::f32::consts::TAU).sin_cos();
            mesh.paint(Material::Glow);
            mesh.block([cos * 0.491 - 0.008, sin * 0.491 - 0.008, 0.044], [cos * 0.491 + 0.008, sin * 0.491 + 0.008, 0.06]);
        }
    });
}

/// The Isochrone's gun: a slender barrel out of a sealed dome, run through five great rings, each
/// lit round its inside and narrower than the last, that charge each volley.
pub fn isochrone_gun(mesh: &mut MeshBuilder) {
    // A gun is drawn longer and taller than it is wide (`UnitLook::gun_reach`), so what is to come
    // out round is an ellipse here, wide by this much.
    const STRETCH: f32 = 1.4;
    let middle = [0.0, -0.03];
    let mut band = |material: Material, half: f32, z: [f32; 2], top: f32| {
        mesh.paint(material);
        mesh.prism(&ellipse(middle, [half, half / STRETCH], 20), z, [1.0, top]);
    };
    band(Material::Panel, 0.27, [-0.315, -0.295], 0.97);
    band(Material::Hull, 0.255, [-0.295, -0.235], 0.93);
    band(Material::Trim, 0.237, [-0.235, -0.2], 0.92);
    // The dome is one black eye, ringed with light, with a gold iris that looks straight up.
    band(Material::Glow, 0.208, [-0.2, -0.193], 1.0);
    mesh.paint(Material::Glass);
    mesh.lens(middle, -0.2, [0.198, 0.198 / STRETCH], 0.13);
    mesh.paint(Material::Panel);
    mesh.lens_of(middle, -0.078, [0.07, 0.07 / STRETCH], 0.017, 12);
    mesh.paint(Material::Glow);
    mesh.lens_of(middle, -0.066, [0.04, 0.04 / STRETCH], 0.014, 10);
    let slope = 0.2;
    let height = |y: f32| -0.18 + (y + 0.04) * slope;
    let pivot = [0.0, -0.04, -0.18];
    mesh.moving(motion::RECOIL, pivot, |mesh| {
        mesh.paint(Material::Metal);
        mesh.tube([0.0, -0.04, height(-0.04)], [0.0, 0.49, height(0.49)], 0.03);
        mesh.paint(Material::Hull);
        mesh.tube([0.0, 0.0, height(0.0)], [0.0, 0.17, height(0.17)], 0.048);
        // The rings stand square to the barrel.
        let mut ring = |y: f32, reach: [f32; 2], long: f32, material: Material| {
            let lean = |out: f32, at: f32| Vec3::new(0.0, y + at - out * slope, height(y) + at * slope + out);
            mesh.circled(18, material, |cos, sin| {
                [[reach[0], -long], [reach[1], -long], [reach[1], long], [reach[0], long]].map(|[out, at]| {
                    let point = lean(sin * out, at);
                    Vec3::new(cos * out * STRETCH, point.y, point.z)
                })
            });
        };
        for (index, y) in [0.115_f32, 0.2, 0.285, 0.37, 0.455].into_iter().enumerate() {
            let outer = 0.15 - index as f32 * 0.018;
            ring(y, [outer - 0.022, outer], 0.013, Material::Hull);
            ring(y, [outer - 0.03, outer - 0.022], 0.009, Material::Glow);
        }
        // Two gold spars, one either side, hold the rings to the barrel.
        mesh.paint(Material::Panel);
        for x in [-1.0_f32, 1.0] {
            mesh.beam([x * 0.19, 0.1, height(0.1)], [x * 0.095, 0.47, height(0.47)], 0.009, 0.008);
            for y in [0.115_f32, 0.285, 0.455] {
                let out = (0.15 - (y - 0.115) / 0.085 * 0.018) * STRETCH - 0.03;
                mesh.beam([x * 0.03, y, height(y)], [x * out, y, height(y)], 0.007, 0.007);
            }
        }
        mesh.paint(Material::Glow);
        mesh.tube([0.0, 0.482, height(0.482)], [0.0, 0.494, height(0.494)], 0.024);
    });
    mesh.flash([0.0, 0.5, height(0.5)], 0.11);
}

/// Shields: a stack of light rings that gathers to a point, as its mobile shield's does.
pub fn shield_generator(mesh: &mut MeshBuilder) {
    mesh.survey_disc(0.46, -0.3);
    mesh.paint(Material::Hull);
    mesh.lens([0.0, 0.0], -0.3, [0.3, 0.3], 0.18);
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, 0.0], [-0.14, 0.36], [0.055, 0.035], 10);
    mesh.survey_pulses([0.0, 0.0], &[[-0.05, 0.36], [0.07, 0.3], [0.19, 0.22], [0.3, 0.13]], 0.045);
    mesh.paint(Material::Trim);
    mesh.ball([0.0, 0.0, 0.41], 0.07, 10, 5);
}

pub fn shield_generator_t3(mesh: &mut MeshBuilder) {
    mesh.survey_disc(0.49, -0.34);
    mesh.paint(Material::Hull);
    mesh.lens([0.0, 0.0], -0.34, [0.36, 0.36], 0.18);
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, 0.0], [-0.18, 0.36], [0.07, 0.04], 10);
    mesh.survey_pulses([0.0, 0.0], &[[-0.1, 0.33], [0.0, 0.31], [0.1, 0.27], [0.2, 0.21], [0.3, 0.13]], 0.045);
    mesh.paint(Material::Trim);
    mesh.ball([0.0, 0.0, 0.41], 0.075, 10, 5);
    // Four ceramic ribs rise round the field, a gold emitter at the head of each.
    for step in 0..4 {
        let angle = (step as f32 + 0.5) / 4.0 * std::f32::consts::TAU;
        let (x, y) = (angle.cos(), angle.sin());
        mesh.paint(Material::Hull);
        mesh.beam([x * 0.42, y * 0.42, -0.36], [x * 0.45, y * 0.45, -0.02], 0.036, 0.036);
        mesh.beam([x * 0.45, y * 0.45, -0.04], [x * 0.37, y * 0.37, 0.24], 0.032, 0.032);
        mesh.paint(Material::Panel);
        mesh.ball([x * 0.36, y * 0.36, 0.26], 0.045, 8, 4);
    }
}

/// One sealed capsule raised in a cradle, its nose open on the missile.
pub fn missile_launcher(mesh: &mut MeshBuilder) {
    mesh.survey_disc(0.48, -0.36);
    let height = |y: f32| 0.02 + y * 0.78;
    mesh.paint(Material::Hull);
    mesh.lens([0.0, -0.08], -0.36, [0.27, 0.3], 0.2);
    for x in [-0.2_f32, 0.2] {
        mesh.beam([x, 0.1, -0.36], [x, 0.04, 0.06], 0.035, 0.06);
    }
    mesh.body(0.0, &[[-0.34, 0.08, 0.08, height(-0.34)], [-0.28, 0.15, 0.15, height(-0.28)], [0.26, 0.15, 0.15, height(0.26)], [0.32, 0.12, 0.12, height(0.32)]], 14);
    mesh.paint(Material::Trim);
    mesh.body(0.0, &[[-0.18, 0.157, 0.157, height(-0.18)], [-0.02, 0.157, 0.157, height(-0.02)]], 14);
    mesh.paint(Material::Panel);
    mesh.body(0.0, &[[0.15, 0.157, 0.157, height(0.15)], [0.18, 0.157, 0.157, height(0.18)]], 14);
    mesh.paint(Material::Metal);
    mesh.body(0.0, &[[0.32, 0.095, 0.095, height(0.32)], [0.335, 0.095, 0.095, height(0.335)]], 12);
    mesh.paint(Material::Glow);
    mesh.body(0.0, &[[0.335, 0.06, 0.06, height(0.335)], [0.4, 0.01, 0.01, height(0.4)]], 10);
    mesh.launcher_mouth([0.0, 0.4, height(0.4)], 0.1);
}

/// The fleet's mount, large, on a floating disc.
pub fn missile_defense(mesh: &mut MeshBuilder) {
    mesh.survey_disc(0.46, -0.32);
    mesh.paint(Material::Panel);
    mesh.frustum([0.0, 0.0], [-0.32, -0.25], [0.3, 0.26], 16);
    mesh.survey_missile_defense([0.0, 0.0, -0.25], 0.46);
}

/// The strategic silo: a sealed drum, whose round lid parts down the middle over the shaft.
pub fn nuke_silo(mesh: &mut MeshBuilder) {
    let round = |radius: f32| ellipse([0.0, 0.0], [radius, radius], 24);
    mesh.paint(Material::Glow);
    mesh.prism(&round(0.49), [-0.5, -0.46], [0.88, 0.94]);
    mesh.paint(Material::Hull);
    mesh.prism(&round(0.49), [-0.46, 0.0], [0.96, 1.0]);
    mesh.prism(&round(0.49), [0.0, 0.1], [1.0, 0.93]);
    mesh.paint(Material::Trim);
    mesh.prism(&round(0.49), [-0.14, -0.02], [1.008, 1.008]);
    // A gold rim round the mouth, with lights in it.
    mesh.survey_ring([0.0, 0.0], [0.1, 0.125], 0.24, 0.29, 24, false);
    mesh.paint(Material::Panel);
    mesh.frustum([0.0, 0.0], [0.1, 0.104], [0.42, 0.42], 24);
    // The shaft's mouth, dark, seen once the leaves are apart.
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, 0.0], [0.104, 0.108], [0.235, 0.235], 20);
    mesh.paint(Material::Glow);
    for step in 0..4 {
        let angle = (step as f32 + 0.5) / 4.0 * std::f32::consts::TAU;
        let (x, y) = (angle.cos() * 0.36, angle.sin() * 0.36);
        mesh.frustum([x, y], [0.1, 0.13], [0.025, 0.02], 8);
    }
    mesh.halves(|mesh, side| {
        // Half a disc, its flat edge on the seam.
        let half_disc = |radius: f32, from: f32| -> Vec<[f32; 2]> {
            (0..=10)
                .map(|step| (step as f32 / 10.0 - 0.5) * std::f32::consts::PI)
                .map(|angle| [(angle.cos() * radius).max(from), angle.sin() * radius])
                .collect()
        };
        mesh.moving(motion::DOOR, [side * 0.22, 0.0, 0.0], |mesh| {
            mesh.paint(Material::Trim);
            mesh.half(side, &half_disc(0.225, 0.0), [0.11, 0.165], [1.0, 0.94]);
            mesh.paint(Material::Hull);
            mesh.half(side, &half_disc(0.15, 0.02), [0.165, 0.185], [1.0, 0.94]);
            mesh.paint(Material::Glow);
            mesh.block([(side * 0.002).min(side * 0.014), -0.18, 0.165], [(side * 0.002).max(side * 0.014), 0.18, 0.172]);
        });
    });
}

/// Four capped tubes round a lit shaft, held in one floating ring.
pub fn strategic_interceptor_silo(mesh: &mut MeshBuilder) {
    mesh.survey_disc(0.49, -0.28);
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, 0.0], [-0.28, 0.1], [0.11, 0.09], 12);
    mesh.paint(Material::Glow);
    mesh.frustum([0.0, 0.0], [0.1, 0.18], [0.08, 0.05], 12);
    for step in 0..4 {
        let angle = (step as f32 + 0.5) / 4.0 * std::f32::consts::TAU;
        mesh.survey_capsule([angle.cos() * 0.275, angle.sin() * 0.275], [-0.28, 0.44], 0.13);
    }
    mesh.survey_ring([0.0, 0.0], [0.0, 0.05], 0.38, 0.45, 16, true);
}

/// Sensors: arrays of black glass that turn on slender masts.
pub fn radar(mesh: &mut MeshBuilder) {
    mesh.survey_disc(0.38, -0.4);
    mesh.paint(Material::Hull);
    mesh.lens([0.0, 0.0], -0.4, [0.22, 0.22], 0.16);
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, 0.0], [-0.26, 0.24], [0.035, 0.022], 8);
    mesh.moving(motion::SPIN, [0.0; 3], |mesh| {
        mesh.survey_array(0.4, [-0.05, 0.2], [0.09, 0.44]);
        mesh.paint(Material::Panel);
        mesh.ball([0.0, -0.05, 0.2], 0.05, 8, 4);
    });
}

pub fn radar_t2(mesh: &mut MeshBuilder) {
    mesh.survey_disc(0.42, -0.4);
    mesh.paint(Material::Hull);
    mesh.lens([0.0, 0.0], -0.4, [0.26, 0.26], 0.18);
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, 0.0], [-0.24, 0.3], [0.045, 0.025], 8);
    mesh.moving(motion::SPIN, [0.0; 3], |mesh| {
        mesh.survey_array(0.44, [-0.06, 0.2], [0.08, 0.45]);
        mesh.survey_array(0.28, [0.05, -0.08], [-0.07, 0.12]);
        mesh.survey_ring([0.0, 0.0], [0.15, 0.175], 0.12, 0.19, 12, true);
    });
}

/// The deep scan array: a lit eye hung in two crossed hoops, as a gyroscope is.
pub fn deep_scan(mesh: &mut MeshBuilder) {
    mesh.survey_disc(0.47, -0.38);
    mesh.paint(Material::Hull);
    mesh.lens([0.0, 0.0], -0.38, [0.3, 0.3], 0.14);
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, 0.0], [-0.26, -0.04], [0.06, 0.04], 10);
    mesh.paint(Material::Glow);
    mesh.moving(motion::PULSE, [0.0; 3], |mesh| mesh.ball([0.0, 0.0, 0.08], 0.16, 14, 7));
    mesh.moving(motion::SPIN, [0.0; 3], |mesh| {
        mesh.survey_hoop([0.35, 0.4], 0.08, [-0.045, 0.045], 24, Material::Hull);
        mesh.survey_hoop([0.4, 0.408], 0.08, [-0.03, 0.03], 24, Material::Trim);
    });
    mesh.survey_ring([0.0, 0.0], [0.06, 0.1], 0.24, 0.31, 20, false);
    mesh.paint(Material::Trim);
    mesh.prism(&ellipse([0.0, 0.0], [0.17, 0.17], 14), [0.225, 0.245], [0.55, 0.3]);
}

/// Sonar: rings of light down a mast on a round float, more floats and masts with each tier.
pub fn sonar(mesh: &mut MeshBuilder) {
    mesh.survey_disc(0.4, -0.3);
    mesh.paint(Material::Hull);
    mesh.lens([0.0, 0.0], -0.3, [0.25, 0.25], 0.14);
    mesh.survey_sonar_mast([0.0, 0.0], [-0.2, 0.42], 0.15, 2);
}

pub fn sonar_t2(mesh: &mut MeshBuilder) {
    mesh.survey_disc(0.27, -0.28);
    mesh.survey_sonar_floats(3, 0.39, 0.1);
    mesh.survey_ring([0.0, 0.0], [-0.33, -0.29], 0.33, 0.39, 20, false);
    mesh.survey_sonar_mast([0.0, 0.0], [-0.28, 0.44], 0.15, 3);
}

pub fn sonar_t3(mesh: &mut MeshBuilder) {
    mesh.survey_disc(0.32, -0.3);
    mesh.survey_sonar_floats(4, 0.41, 0.085);
    mesh.survey_ring([0.0, 0.0], [-0.35, -0.31], 0.37, 0.43, 16, false);
    mesh.paint(Material::Hull);
    mesh.lens_of([0.0, 0.0], -0.3, [0.13, 0.2], 0.2, 14);
    for x in [-0.18_f32, 0.18] {
        mesh.survey_sonar_mast([x, 0.0], [-0.3, 0.4], 0.11, 2);
    }
}

/// The stealth field: a dome of black glass between ceramic ribs, with no light but its foot's.
pub fn stealth_generator(mesh: &mut MeshBuilder) {
    mesh.survey_disc(0.46, -0.38);
    mesh.paint(Material::Glass);
    let outline = ellipse([0.0, 0.0], [0.33, 0.33], 20);
    for pair in [[-0.38_f32, 1.0_f32], [-0.08, 0.98], [0.12, 0.84], [0.28, 0.56], [0.36, 0.26]].windows(2) {
        mesh.prism(&outline, [pair[0][0], pair[1][0]], [pair[0][1], pair[1][1]]);
    }
    for step in 0..5 {
        let angle = (step as f32 / 5.0 + 0.05) * std::f32::consts::TAU;
        let (x, y) = (angle.cos(), angle.sin());
        mesh.paint(Material::Hull);
        for pair in [[0.37_f32, -0.4_f32], [0.355, -0.06], [0.29, 0.16], [0.17, 0.32], [0.05, 0.4]].windows(2) {
            mesh.beam([x * pair[0][0], y * pair[0][0], pair[0][1]], [x * pair[1][0], y * pair[1][0], pair[1][1]], 0.028, 0.028);
        }
    }
    mesh.paint(Material::Trim);
    mesh.lens([0.0, 0.0], 0.36, [0.12, 0.12], 0.1);
    mesh.paint(Material::Panel);
    mesh.frustum([0.0, 0.0], [-0.38, -0.34], [0.36, 0.35], 20);
}

/// A wall: a smooth ceramic block that runs on into the next, with the team's band along it and a
/// round boss at each joint.
pub fn wall(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Hull);
    mesh.block([-0.5, -0.5, -0.5], [0.5, 0.5, 0.0]);
    mesh.paint(Material::Trim);
    mesh.block([-0.5, -0.5, 0.0], [0.5, 0.5, 0.07]);
    mesh.paint(Material::Hull);
    for pair in [[0.07_f32, 0.5_f32], [0.2, 0.47], [0.27, 0.36]].windows(2) {
        let square = |half: f32, z: f32| [Vec3::new(-half, -half, z), Vec3::new(half, -half, z), Vec3::new(half, half, z), Vec3::new(-half, half, z)];
        mesh.cuboid(square(pair[0][1], pair[0][0]), square(pair[1][1], pair[1][0]));
    }
    mesh.paint(Material::Trim);
    mesh.lens([0.0, 0.0], 0.27, [0.26, 0.26], 0.12);
}

/// The airfield: four round pads of black glass about a beacon.
pub fn airfield(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Hull);
    mesh.prism(&ellipse([0.0, 0.0], [0.3, 0.3], 20), [-0.5, -0.31], [0.96, 1.0]);
    for (x, y) in [(-0.25_f32, -0.25_f32), (0.25, -0.25), (-0.25, 0.25), (0.25, 0.25)] {
        let pad = ellipse([x, y], [0.243, 0.243], 16);
        mesh.paint(Material::Glow);
        mesh.prism(&pad, [-0.5, -0.46], [0.86, 0.92]);
        mesh.paint(Material::Hull);
        mesh.prism(&pad, [-0.46, -0.27], [0.95, 1.0]);
        mesh.paint(Material::Trim);
        mesh.frustum([x, y], [-0.27, -0.25], [0.225, 0.22], 20);
        mesh.paint(Material::Glass);
        mesh.frustum([x, y], [-0.25, -0.24], [0.165, 0.165], 20);
        mesh.paint(Material::Panel);
        mesh.block([x - 0.012, y - 0.1, -0.24], [x + 0.012, y + 0.1, -0.236]);
        mesh.block([x - 0.1, y - 0.012, -0.24], [x + 0.1, y + 0.012, -0.236]);
    }
    mesh.paint(Material::Hull);
    mesh.lens_of([0.0, 0.0], -0.31, [0.13, 0.13], 0.16, 14);
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, 0.0], [-0.17, 0.32], [0.028, 0.02], 8);
    mesh.survey_ring([0.0, 0.0], [0.16, 0.2], 0.06, 0.12, 12, false);
    mesh.paint(Material::Glow);
    mesh.ball([0.0, 0.0, 0.38], 0.08, 8, 4);
}

/// The Field Rig's yard: a rig takes shape in a well of light, inside three rings held on pylons.
pub fn rig_yard(mesh: &mut MeshBuilder) {
    mesh.survey_plinth([0.49, 0.49], -0.38);
    mesh.paint(Material::Glow);
    mesh.moving(motion::PULSE, [0.0; 3], |mesh| mesh.frustum([0.0, 0.0], [-0.37, -0.06], [0.2, 0.12], 16));
    mesh.survey_lift_ring(0.4, 0.02, -0.38, true);
    mesh.survey_lift_ring(0.31, 0.22, -0.38, false);
    mesh.survey_lift_ring(0.22, 0.4, -0.38, false);
    // Three ribs carry the upper rings, banded in the team's color.
    for step in 0..3 {
        let angle = (step as f32 / 3.0 + 0.08) * std::f32::consts::TAU;
        let (x, y) = (angle.cos(), angle.sin());
        mesh.paint(Material::Trim);
        mesh.beam([x * 0.39, y * 0.39, 0.04], [x * 0.3, y * 0.3, 0.24], 0.035, 0.03);
        mesh.beam([x * 0.3, y * 0.3, 0.24], [x * 0.21, y * 0.21, 0.42], 0.032, 0.028);
    }
}
