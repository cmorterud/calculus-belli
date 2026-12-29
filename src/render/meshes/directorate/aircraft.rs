//! Its aircraft, and the turrets under and on them.

use super::super::*;

pub fn aircraft(mesh: &mut MeshBuilder) {
    mesh.survey_wing_body(&[[-0.48, 0.08, 0.035, 0.0], [-0.15, 0.1, 0.05, 0.0], [0.15, 0.07, 0.045, 0.0], [0.38, 0.035, 0.025, -0.005], [0.5, 0.005, 0.005, -0.01]], [0.06, 0.42], [-0.46, 0.12], [-0.46, -0.36], [0.018, 0.004], 0.0, &[[0.08, 0.02, 0.012, 0.04], [0.18, 0.04, 0.025, 0.045], [0.3, 0.008, 0.006, 0.03]]);
    mesh.paint(Material::Metal);
    for x in [-0.1_f32, 0.1] {
        mesh.moving(motion::RECOIL, [x, 0.06, -0.02], |mesh| mesh.beam([x, 0.06, -0.02], [x, 0.3, -0.02], 0.01, 0.01));
        mesh.flash([x, 0.31, -0.02], 0.025);
    }
}

pub fn scout(mesh: &mut MeshBuilder) {
    mesh.survey_wing_body(&[[-0.5, 0.03, 0.02, 0.02], [-0.2, 0.05, 0.04, 0.01], [0.15, 0.06, 0.045, 0.0], [0.4, 0.04, 0.03, -0.01], [0.5, 0.008, 0.008, -0.02]], [0.04, 0.5], [-0.06, 0.08], [-0.03, 0.04], [0.012, 0.005], 0.03, &[[0.16, 0.025, 0.018, 0.035], [0.3, 0.02, 0.014, 0.03]]);
    mesh.paint(Material::Glass);
    mesh.block([-0.03, -0.1, -0.05], [0.03, 0.1, -0.04]);
}

pub fn bomber(mesh: &mut MeshBuilder) {
    mesh.survey_wing_body(&[[-0.46, 0.1, 0.05, 0.02], [-0.2, 0.14, 0.09, 0.01], [0.1, 0.14, 0.11, 0.0], [0.35, 0.1, 0.08, -0.01], [0.48, 0.04, 0.03, -0.02]], [0.08, 0.48], [-0.42, 0.18], [-0.4, -0.22], [0.035, 0.008], 0.02, &[[0.28, 0.05, 0.025, 0.07], [0.37, 0.06, 0.035, 0.065], [0.45, 0.025, 0.015, 0.035]]);
    mesh.launcher_mouth([0.0, 0.05, -0.12], 0.06);
    mesh.paint(Material::Glow);
    for x in [-0.22_f32, 0.22] {
        mesh.block([x - 0.05, -0.32, 0.0], [x + 0.05, -0.3, 0.025]);
    }
}

pub fn air_superiority(mesh: &mut MeshBuilder) {
    mesh.survey_wing_body(&[[-0.48, 0.09, 0.035, 0.01], [-0.18, 0.1, 0.05, 0.01], [0.12, 0.06, 0.04, 0.0], [0.38, 0.03, 0.022, -0.01], [0.5, 0.005, 0.005, -0.015]], [0.06, 0.44], [-0.48, 0.2], [-0.48, -0.4], [0.016, 0.004], 0.0, &[[0.2, 0.018, 0.012, 0.03], [0.3, 0.032, 0.02, 0.035], [0.42, 0.005, 0.004, 0.02]]);
    mesh.paint(Material::Metal);
    for x in [-0.05_f32, 0.05] {
        mesh.moving(motion::RECOIL, [x, 0.1, -0.01], |mesh| mesh.beam([x, 0.1, -0.01], [x, 0.3, -0.012], 0.009, 0.009));
        mesh.flash([x, 0.31, -0.012], 0.022);
    }
}

pub fn fighter_bomber(mesh: &mut MeshBuilder) {
    mesh.survey_wing_body(&[[-0.46, 0.09, 0.04, 0.0], [-0.1, 0.11, 0.055, 0.0], [0.2, 0.07, 0.045, 0.0], [0.4, 0.035, 0.03, -0.01], [0.5, 0.006, 0.006, -0.015]], [0.06, 0.4], [-0.46, 0.18], [-0.44, -0.28], [0.02, 0.005], 0.0, &[[0.14, 0.03, 0.02, 0.045], [0.24, 0.04, 0.03, 0.045], [0.34, 0.02, 0.015, 0.03]]);
    mesh.paint(Material::Metal);
    for x in [-0.3_f32, -0.18, 0.18, 0.3] {
        mesh.body(x, &[[-0.24, 0.008, 0.008, -0.04], [-0.18, 0.024, 0.024, -0.04], [-0.02, 0.024, 0.024, -0.04], [0.04, 0.01, 0.01, -0.04]], 6);
    }
    mesh.launcher_mouth([0.0, -0.05, -0.07], 0.04);
    mesh.weapon = 1;
    for x in [-0.062_f32, 0.062] {
        mesh.moving(motion::RECOIL, [x, 0.2, 0.0], |mesh| mesh.beam([x, 0.16, 0.005], [x, 0.4, -0.005], 0.012, 0.012));
        mesh.flash([x, 0.415, -0.005], 0.025);
    }
}

/// The dive bomber, Plumb: a teardrop body, broad at the nose, on straight stub wings that each hold
/// a ring, which brakes its dive, and one great bomb slung under it in a gold ring.
pub fn plumb(mesh: &mut MeshBuilder) {
    mesh.survey_wing_body(&[[-0.48, 0.03, 0.025, 0.03], [-0.2, 0.07, 0.055, 0.02], [0.12, 0.12, 0.09, 0.01], [0.34, 0.1, 0.08, 0.0], [0.45, 0.04, 0.035, -0.01]], [0.06, 0.2], [-0.1, 0.18], [-0.06, 0.12], [0.03, 0.022], 0.01, &[[0.26, 0.05, 0.025, 0.065], [0.35, 0.06, 0.035, 0.055], [0.43, 0.02, 0.015, 0.03]]);
    for x in [-0.33_f32, 0.33] {
        mesh.duct_ring([x, 0.03], [0.09, 0.13], 0.165);
    }
    mesh.paint(Material::Hull);
    mesh.block([-0.13, -0.46, 0.03], [0.13, -0.38, 0.045]);
    mesh.paint(Material::Metal);
    mesh.body(0.0, &[[-0.2, 0.01, 0.01, -0.1], [-0.12, 0.05, 0.05, -0.1], [0.1, 0.055, 0.055, -0.1], [0.2, 0.02, 0.02, -0.1]], 10);
    mesh.paint(Material::Panel);
    mesh.body(0.0, &[[-0.02, 0.07, 0.07, -0.1], [0.02, 0.07, 0.07, -0.1]], 12);
    mesh.launcher_mouth([0.0, 0.0, -0.12], 0.05);
}

pub fn torpedo_bomber(mesh: &mut MeshBuilder) {
    mesh.launcher_mouth([0.0, 0.0, -0.1], 0.04);
    mesh.survey_wing_body(&[[-0.3, 0.07, 0.04, 0.03], [0.0, 0.09, 0.06, 0.02], [0.3, 0.075, 0.06, 0.01], [0.44, 0.04, 0.03, 0.0], [0.5, 0.012, 0.012, -0.005]], [0.06, 0.5], [-0.2, 0.14], [-0.1, 0.06], [0.026, 0.008], 0.03, &[[0.3, 0.04, 0.025, 0.06], [0.4, 0.045, 0.03, 0.055], [0.46, 0.018, 0.014, 0.03]]);
    mesh.paint(Material::Metal);
    mesh.body(0.0, &[[-0.42, 0.006, 0.006, -0.1], [-0.36, 0.038, 0.038, -0.1], [0.16, 0.038, 0.038, -0.1], [0.2, 0.034, 0.034, -0.1]], 6);
    mesh.paint(Material::Hull);
    mesh.body(0.0, &[[0.2, 0.034, 0.034, -0.1], [0.28, 0.008, 0.008, -0.1]], 6);
    mesh.paint(Material::Metal);
    mesh.beam([0.0, -0.06, -0.06], [0.0, -0.06, -0.02], 0.01, 0.03);
    mesh.beam([0.0, 0.12, -0.06], [0.0, 0.12, -0.02], 0.01, 0.03);
}

/// The Directorate's T4 bomber, Ecliptic: no wing to either side but one great ring of a
/// wing about it, a halo it flies in, ceramic with the team's band round its crown and
/// light round its inner lip. A long sealed body runs through the ring on four struts,
/// a gold visor forward and a gold sensor lens on its back; four engines ride the ring,
/// and under the keel a black bay lit by five lamps, one for each bomb of its stick.
pub fn ecliptic(mesh: &mut MeshBuilder) {
    const SEGMENTS: usize = 16;
    let center = [0.0_f32, -0.06];
    let (inner, outer) = (0.3_f32, 0.44_f32);
    let at = |index: usize, reach: f32, height: f32| {
        let angle = index as f32 / SEGMENTS as f32 * std::f32::consts::TAU;
        Vec3::new(center[0] + angle.cos() * reach, center[1] + angle.sin() * reach, height)
    };
    // The ring: an airfoil in section, thickest a third of the way in from its rim,
    // its crown in the team's color, light round its inner lip.
    let section: [(Material, f32, f32, f32, f32); 3] = [
        (Material::Glow, inner, inner + 0.012, -0.008, 0.008),
        (Material::Hull, inner + 0.012, inner + 0.075, -0.016, 0.026),
        (Material::Trim, inner + 0.075, outer, -0.014, 0.02),
    ];
    for (material, from, to, low, high) in section {
        mesh.paint(material);
        for index in 0..SEGMENTS {
            let next = (index + 1) % SEGMENTS;
            let ring = |height: f32| [at(index, from, height), at(next, from, height), at(next, to, height), at(index, to, height)];
            mesh.cuboid(ring(low), ring(high));
        }
    }
    // The body, sealed and long, through the ring, its nose drawn out past it.
    mesh.paint(Material::Hull);
    mesh.body(0.0, &[[-0.5, 0.012, 0.01, 0.0], [-0.42, 0.045, 0.035, 0.005], [-0.2, 0.07, 0.055, 0.012], [0.1, 0.07, 0.055, 0.012], [0.32, 0.05, 0.04, 0.005], [0.45, 0.022, 0.02, -0.004], [0.5, 0.004, 0.004, -0.008]], 8);
    // Its visor and its sensor lens, in gold foil; a black-glass band before the lens.
    mesh.paint(Material::Panel);
    mesh.body(0.0, &[[0.3, 0.03, 0.02, 0.045], [0.38, 0.035, 0.024, 0.038], [0.44, 0.016, 0.01, 0.022]], 6);
    mesh.frustum([0.0, -0.08], [0.06, 0.09], [0.045, 0.02], 10);
    mesh.paint(Material::Glass);
    mesh.block([-0.03, 0.04, 0.055], [0.03, 0.12, 0.068]);
    // Four struts from the body out to the ring, swept, ceramic with a gold spine.
    for angle in [0.62_f32, 2.52, -0.62, -2.52] {
        let foot = Vec3::new(angle.cos().signum() * 0.06, center[1] + angle.sin() * 0.05, 0.008);
        let tip = at(0, 0.0, 0.0) + Vec3::new(angle.cos() * (inner + 0.02), angle.sin() * (inner + 0.02), 0.004);
        mesh.paint(Material::Hull);
        mesh.beam(foot.into(), tip.into(), 0.024, 0.01);
        mesh.paint(Material::Panel);
        mesh.beam((foot + Vec3::new(0.0, 0.0, 0.011)).into(), (tip + Vec3::new(0.0, 0.0, 0.011)).into(), 0.006, 0.002);
    }
    // Four engines on the ring, abreast and aft, nacelles along its course, each with a
    // ring of light at its mouth and its exhaust glowing.
    for (x, y) in [(-0.34_f32, 0.06_f32), (0.34, 0.06), (-0.24, -0.27), (0.24, -0.27)] {
        let z = 0.05;
        mesh.paint(Material::Hull);
        mesh.body(x, &[[y - 0.1, 0.02, 0.018, z], [y - 0.07, 0.036, 0.03, z], [y + 0.05, 0.036, 0.03, z], [y + 0.09, 0.026, 0.022, z]], 6);
        mesh.paint(Material::Glow);
        mesh.body(x, &[[y - 0.106, 0.016, 0.014, z], [y - 0.1, 0.016, 0.014, z]], 6);
        mesh.paint(Material::Panel);
        mesh.body(x, &[[y + 0.07, 0.038, 0.032, z], [y + 0.085, 0.038, 0.032, z]], 6);
        // Its pylon down onto the ring.
        mesh.paint(Material::Hull);
        mesh.block([x - 0.008, y - 0.05, 0.015], [x + 0.008, y + 0.04, z - 0.02]);
    }
    // The bomb bay under the keel, black, lit by a lamp for each bomb of its stick.
    mesh.paint(Material::Glass);
    mesh.block([-0.035, -0.3, -0.05], [0.035, 0.2, -0.036]);
    mesh.paint(Material::Glow);
    for index in 0..5 {
        let y = -0.24 + index as f32 * 0.1;
        mesh.block([-0.012, y - 0.012, -0.054], [0.012, y + 0.012, -0.048]);
    }
    // Its bombs leave from the middle of the bay.
    mesh.launcher_mouth([0.0, -0.04, -0.06], 0.03);
}

pub fn strategic_bomber(mesh: &mut MeshBuilder) {
    mesh.survey_wing_body(&[[-0.46, 0.12, 0.05, 0.02], [-0.2, 0.15, 0.08, 0.01], [0.1, 0.12, 0.08, 0.0], [0.35, 0.07, 0.05, -0.01], [0.5, 0.01, 0.01, -0.025]], [0.08, 0.5], [-0.46, 0.25], [-0.46, -0.34], [0.04, 0.008], 0.02, &[[0.32, 0.03, 0.015, 0.045], [0.39, 0.04, 0.022, 0.04], [0.45, 0.02, 0.01, 0.02]]);
    mesh.paint(Material::Glow);
    for x in [-0.3_f32, -0.16, 0.16, 0.3] {
        mesh.block([x - 0.04, -0.44, 0.0], [x + 0.04, -0.42, 0.03]);
    }
    mesh.paint(Material::Panel);
    mesh.block([-0.04, -0.2, -0.05], [0.04, 0.16, -0.035]);
    mesh.launcher_mouth([0.0, -0.02, -0.095], 0.04);
    mesh.sealed(|mesh| mesh.dorsal_turret([0.0, -0.4, 0.075], 0.03, true, Material::Trim));
}

pub fn spy_plane(mesh: &mut MeshBuilder) {
    mesh.survey_wing_body(&[[-0.5, 0.04, 0.02, 0.0], [-0.2, 0.07, 0.035, 0.0], [0.2, 0.05, 0.03, 0.0], [0.42, 0.025, 0.018, -0.005], [0.5, 0.004, 0.004, -0.01]], [0.04, 0.34], [-0.42, 0.15], [-0.42, -0.28], [0.014, 0.005], 0.0, &[[0.24, 0.02, 0.012, 0.025], [0.32, 0.024, 0.016, 0.025], [0.38, 0.008, 0.006, 0.018]]);
    mesh.paint(Material::Glass);
    mesh.wings(0.05, 0.3, [-0.3, 0.05], [-0.38, -0.22], [0.016, 0.006], 0.0);
}

/// The gunship: a sealed egg hung in the middle of one great ring, in which its rotor turns, on
/// four ceramic struts, with no tail and no wing.
pub fn gunship(mesh: &mut MeshBuilder) {
    gunship_body(mesh, [0.15, 0.36], 0.03);
    mesh.paint(Material::Hull);
    for (x, y) in [(-1.0_f32, -1.0_f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        mesh.tube([x * 0.09, y * 0.14, -0.09], [x * 0.3, y * 0.3 + 0.03, 0.12], 0.018);
    }
    mesh.duct_ring([0.0, 0.03], [0.1, 0.16], 0.465);
    gunship_rotor(mesh, 0.03, 0.4, 0.125);
}

/// The heavy gunship: a longer egg under two rings in line, its guns on its back between them.
pub fn heavy_gunship(mesh: &mut MeshBuilder) {
    gunship_body(mesh, [0.16, 0.47], 0.0);
    for y in [-0.26_f32, 0.26] {
        mesh.paint(Material::Hull);
        for x in [-1.0_f32, 1.0] {
            mesh.tube([x * 0.09, y, -0.09], [x * 0.215, y, 0.1], 0.02);
        }
        mesh.duct_ring([0.0, y], [0.08, 0.14], 0.235);
        gunship_rotor(mesh, y, 0.2, 0.105);
    }
}

/// A gunship's body: a flattened egg about `y`, `half` either side of its middle, the team's band
/// round its waist, a gold visor over its nose, black glass down its back and light at its tail.
fn gunship_body(mesh: &mut MeshBuilder, half: [f32; 2], y: f32) {
    mesh.paint(Material::Hull);
    mesh.pod([0.0, y], [-0.27, 0.02], half);
    mesh.paint(Material::Trim);
    mesh.prism(&ellipse([0.0, y], half, 20), [-0.15, -0.09], [1.004, 0.99]);
    mesh.paint(Material::Panel);
    mesh.lens_of([0.0, y + half[1] * 0.62], -0.1, [half[0] * 0.55, half[1] * 0.24], 0.09, 12);
    mesh.paint(Material::Glow);
    mesh.body(0.0, &[[y - half[1] * 1.03, half[0] * 0.25, 0.02, -0.13], [y - half[1] * 0.9, half[0] * 0.4, 0.035, -0.13]], 10);
}

/// A gunship's rotor, `blade` long, turning in its ring at `z` on a mast.
fn gunship_rotor(mesh: &mut MeshBuilder, y: f32, blade: f32, z: f32) {
    mesh.moving(motion::SPIN, [0.0, y, 0.0], |mesh| {
        mesh.paint(Material::Metal);
        mesh.frustum([0.0, y], [-0.03, z + 0.025], [0.04, 0.032], 10);
        for index in 0..3 {
            let (sin, cos) = (0.3 + index as f32 / 3.0 * std::f32::consts::TAU).sin_cos();
            mesh.beam([cos * 0.03, y + sin * 0.03, z], [cos * blade, y + sin * blade, z], 0.02, 0.006);
        }
    });
}

/// Transports: one long sealed pod with a gold visor, slung between duct rings on a ceramic wing.
pub fn transport(mesh: &mut MeshBuilder) {
    mesh.survey_cargo_pod(0.13, [-0.47, 0.48], [-0.1, 0.13]);
    mesh.survey_rotors(0.34, &[0.0], 0.155);
}

pub fn transport_t2(mesh: &mut MeshBuilder) {
    mesh.survey_cargo_pod(0.12, [-0.48, 0.49], [-0.09, 0.13]);
    mesh.survey_rotors(0.34, &[-0.27, 0.2], 0.135);
}

/// Three pairs of rings, and its shield's stacked rings of light on its back.
pub fn transport_t3(mesh: &mut MeshBuilder) {
    mesh.survey_cargo_pod(0.18, [-0.49, 0.49], [-0.1, 0.13]);
    mesh.survey_rotors(0.36, &[-0.3, 0.0, 0.3], 0.125);
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, -0.22], [0.12, 0.22], [0.025, 0.02], 6);
    mesh.paint(Material::Glow);
    for (z, radius) in [(0.16_f32, 0.085_f32), (0.2, 0.065), (0.24, 0.04)] {
        mesh.frustum([0.0, -0.22], [z, z + 0.018], [radius, radius], 10);
    }
}

pub fn chin_turret(mesh: &mut MeshBuilder) {
    mesh.sealed(|mesh| build_shape(Shape::ChinTurret, mesh));
}

pub fn dorsal_turret(mesh: &mut MeshBuilder) {
    mesh.sealed(|mesh| build_shape(Shape::DorsalTurret, mesh));
}
