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

/// Where the Ecliptic's black sun is along it, and how wide its glass is.
const SUN: [f32; 2] = [-0.07, 0.108];

/// The Ecliptic's wing, from the body out: `[x, trailing edge, leading edge, half thickness]`. It
/// runs forward along the body to the nose and curves back to a point, as a scythe does.
const SCYTHE: [[f32; 4]; 8] = [[0.03, -0.3, 0.34, 0.05], [0.09, -0.31, 0.2, 0.052], [0.16, -0.275, 0.115, 0.042], [0.24, -0.245, 0.045, 0.031], [0.32, -0.245, -0.03, 0.022], [0.395, -0.285, -0.12, 0.014], [0.455, -0.365, -0.235, 0.008], [0.495, -0.475, -0.4, 0.003]];

/// The Directorate's T4 bomber, Ecliptic: an eclipse with wings. A long black-visored spear of a
/// body swells amidships round a black sun, a dome of dark glass in a thin ring of light, and one
/// scythe of a wing sweeps off it from the nose to two points far behind, black forward of a line of
/// light. Four engines are sunk in the wing, two tall fins lean out aft over a smaller pair of
/// blades, and the sun shows through beneath, where its stick of bombs falls from. Its corona and
/// the flames of its engines are drawn over it (`ECLIPTIC_SUN`, `instances.rs`).
pub fn ecliptic(mesh: &mut MeshBuilder) {
    // Its wings, body and engines are smooth, with no lines drawn along their edges.
    mesh.round = true;
    scythe(mesh, &SCYTHE, [0.0, 1.0], 0.0, Material::Hull);
    let outer = &SCYTHE[1..];
    scythe(mesh, outer, [0.47, 1.015], 0.0035, Material::Glass);
    scythe(mesh, outer, [0.42, 0.475], 0.007, Material::Glow);
    scythe(mesh, &SCYTHE[1..], [0.03, 0.3], 0.0035, Material::Trim);
    // The body, a spear drawn out from broad shoulders.
    mesh.paint(Material::Hull);
    mesh.body(0.0, &[[-0.47, 0.012, 0.01, 0.012], [-0.38, 0.05, 0.036, 0.008], [-0.2, 0.095, 0.064, 0.0], [0.06, 0.085, 0.062, 0.0], [0.24, 0.052, 0.044, -0.004], [0.4, 0.025, 0.023, -0.012], [0.5, 0.003, 0.003, -0.018]], 8);
    // Its visor, one long blade of black glass over the nose, with a lit slit down either side.
    mesh.paint(Material::Glass);
    mesh.body(0.0, &[[0.1, 0.03, 0.02, 0.045], [0.24, 0.036, 0.022, 0.028], [0.36, 0.024, 0.016, 0.008], [0.44, 0.008, 0.006, -0.006]], 8);
    mesh.paint(Material::Glow);
    for side in [-1.0_f32, 1.0] {
        mesh.beam([side * 0.043, 0.2, 0.027], [side * 0.022, 0.4, 0.004], 0.006, 0.005);
    }
    mesh.round = false;
    // The black sun: a step of ceramic, the team's ring, then black glass with the light
    // blazing out of it, as a corona does past the moon. Beneath it
    // is only the light and the glass.
    let [y, sun] = SUN;
    let disc = |mesh: &mut MeshBuilder, material: Material, z: [f32; 2], reach: [f32; 2]| {
        mesh.paint(material);
        mesh.frustum([0.0, y], z, reach, if z[0] > 0.0 { 12 } else { 7 });
    };
    disc(mesh, Material::Hull, [0.02, 0.062], [sun + 0.085, sun + 0.06]);
    disc(mesh, Material::Trim, [0.062, 0.068], [sun + 0.058, sun + 0.052]);
    disc(mesh, Material::Glass, [0.068, 0.072], [sun + 0.036, sun + 0.034]);
    disc(mesh, Material::Glow, [0.072, 0.078], [sun + 0.015, sun + 0.013]);
    disc(mesh, Material::Glass, [0.078, 0.092], [sun, sun * 0.84]);
    disc(mesh, Material::Glass, [0.092, 0.099], [sun * 0.84, sun * 0.45]);
    disc(mesh, Material::Hull, [-0.062, -0.02], [sun + 0.06, sun + 0.085]);
    disc(mesh, Material::Glow, [-0.07, -0.062], [sun + 0.013, sun + 0.015]);
    disc(mesh, Material::Glass, [-0.09, -0.07], [sun * 0.7, sun]);
    // Its engines, sunk in the wing, their tails alight.
    mesh.round = true;
    for (x, y) in [(0.222_f32, -0.27_f32), (0.292, -0.28)] {
        for x in [-x, x] {
            let round = |reach: f32, along: f32| [y + along, reach, reach * 0.8, 0.02];
            mesh.paint(Material::Hull);
            mesh.body(x, &[round(0.022, 0.0), round(0.032, 0.09), round(0.032, 0.19), round(0.029, 0.23)], 10);
            mesh.paint(Material::Panel);
            mesh.body(x, &[round(0.0335, 0.17), round(0.0335, 0.18)], 10);
            mesh.paint(Material::Glass);
            mesh.body(x, &[round(0.025, 0.21), round(0.0245, 0.234)], 10);
            mesh.paint(Material::Glow);
            mesh.body(x, &[round(0.012, -0.03), round(0.0235, 0.012)], 10);
        }
    }
    // The tail: a second, smaller scythe, and two tall fins leaning out.
    let blades = [[0.02_f32, -0.44, -0.27, 0.016], [0.09, -0.445, -0.345, 0.011], [0.15, -0.475, -0.42, 0.007], [0.185, -0.5, -0.485, 0.003]];
    scythe(mesh, &blades, [0.0, 1.0], 0.0, Material::Hull);
    scythe(mesh, &blades, [0.45, 1.02], 0.0035, Material::Glass);
    for (material, up, chord, thick) in [(Material::Hull, [0.0_f32, 1.0_f32], [0.0_f32, 1.0_f32], 0.006_f32), (Material::Glass, [0.3, 0.84], [0.42, 0.94], 0.0085), (Material::Trim, [0.86, 1.01], [-0.03, 1.03], 0.0095)] {
        mesh.paint(material);
        for side in [-1.0_f32, 1.0] {
            // Up its height, a fin leans out, draws in, and rakes back.
            let at = |up: f32, along: f32, thick: f32| {
                let (back, front) = (-0.4 - 0.095 * up, -0.2 - 0.25 * up);
                Vec3::new((0.06 + 0.1 * up) * side + thick, back + (front - back) * along, 0.03 + 0.17 * up)
            };
            let face = |thick: f32| [at(up[0], chord[0], thick), at(up[0], chord[1], thick), at(up[1], chord[1], thick), at(up[1], chord[0], thick)];
            mesh.cuboid(face(-thick), face(thick));
        }
    }
    // A small pair of blades behind the visor.
    scythe(mesh, &[[0.02, 0.25, 0.345, 0.009], [0.085, 0.225, 0.275, 0.006], [0.12, 0.195, 0.21, 0.003]], [0.0, 1.0], 0.0, Material::Glass);
    mesh.round = false;
    mesh.launcher_mouth([0.0, y, -0.1], 0.03);
    mesh.detail(|mesh| {
        // The light's rays, and gold foil laid round the sun as a dial's marks are.
        for index in 0..12 {
            let (sin, cos) = ((index as f32 + 0.5) / 12.0 * std::f32::consts::TAU).sin_cos();
            let at = |reach: f32, z: f32| [cos * reach, y + sin * reach, z];
            mesh.paint(Material::Glow);
            mesh.beam(at(sun, 0.0725), at(sun + if index % 2 == 0 { 0.036 } else { 0.026 }, 0.0725), 0.0048, 0.002);
            mesh.paint(Material::Panel);
            mesh.beam(at(sun + 0.063, 0.06), at(sun + 0.08, 0.034), 0.004, 0.003);
        }
    });
}

/// Part of a pair of wings through `stations`, each `[x, trailing edge, leading edge, half
/// thickness]` from the root out about the height `z`: from `share[0]` to `share[1]` of the way from
/// the trailing edge to the leading one, `z` over the wing's own surface if it is laid on it. A wing
/// is thickest a third of the way back and thins to an edge either side. A share a little over 1 wraps the leading edge.
fn scythe(mesh: &mut MeshBuilder, stations: &[[f32; 4]], share: [f32; 2], proud: f32, material: Material) {
    mesh.paint(material);
    // How thick it is, as a share of its thickest, at each share of the chord.
    let thick = |at: f32| if at < 0.65 { 0.12 + 0.88 * (at / 0.65) } else { 0.12 + 0.88 * ((1.0 - at).max(0.0) / 0.35).sqrt() };
    let mut shares = vec![share[0]];
    shares.extend([0.3_f32, 0.65, 0.88].into_iter().filter(|at| (share[0] + 0.01..share[1] - 0.01).contains(at)));
    shares.push(share[1]);
    for side in [-1.0_f32, 1.0] {
        let section = |[x, back, front, half]: [f32; 4]| {
            let at = |along: f32, up: f32| Vec3::new(x * side, back + (front - back) * along, up * (half * thick(along) + proud));
            let over = shares.iter().map(|&along| at(along, 1.0));
            over.chain(shares.iter().rev().map(|&along| at(along, -0.7))).collect::<Vec<_>>()
        };
        for pair in stations.windows(2) {
            let (from, to) = (section(pair[0]), section(pair[1]));
            let middle = from.iter().chain(&to).copied().sum::<Vec3>() / (from.len() + to.len()) as f32;
            // What is laid on a wing shows only above it, and down its edges.
            let faces = if proud > 0.0 { shares.len() } else { from.len() };
            for index in 0..faces {
                let next = (index + 1) % from.len();
                mesh.face(&[from[index], from[next], to[next]], middle);
                mesh.face(&[from[index], to[next], to[index]], middle);
            }
        }
        // Its tip.
        let (tip, root) = (section(stations[stations.len() - 1]), section(stations[0]));
        mesh.face(&tip, root.iter().copied().sum::<Vec3>() / root.len() as f32);
    }
}

/// A smooth, round-bodied jet, where the Directorate's fighters are deltas: long, thin wings
/// curving back to round tips, four round engines riding on them with gold lips, and for a
/// tailplane a level halo, which its body runs into.
pub fn strategic_bomber(mesh: &mut MeshBuilder) {
    mesh.survey_swept_wing(&[[0.04, -0.09, 0.19, 0.03], [0.2, -0.115, 0.075, 0.02], [0.4, -0.19, -0.07, 0.011], [0.488, -0.245, -0.16, 0.007]], 0.0);
    mesh.paint(Material::Hull);
    mesh.body(0.0, &[[-0.47, 0.014, 0.014, 0.03], [-0.36, 0.04, 0.04, 0.02], [-0.12, 0.066, 0.064, 0.004], [0.22, 0.068, 0.066, 0.0], [0.38, 0.05, 0.046, -0.004], [0.47, 0.024, 0.022, -0.012], [0.5, 0.006, 0.006, -0.016]], 8);
    mesh.paint(Material::Panel);
    mesh.body(0.0, &[[0.3, 0.034, 0.02, 0.044], [0.38, 0.04, 0.026, 0.032], [0.45, 0.02, 0.012, 0.01]], 6);
    for (x, y) in [(0.16_f32, 0.06_f32), (0.29, -0.01)] {
        for x in [-x, x] {
            mesh.survey_engine([x, y, 0.04], 0.036, 0.23);
        }
    }
    // The halo at its tail, carried on a spar.
    mesh.survey_halo_wing([0.0, -0.365], [0.085, 0.133]);
    mesh.paint(Material::Hull);
    mesh.wings(0.02, 0.1, [-0.385, -0.345], [-0.385, -0.345], [0.012, 0.008], 0.004);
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
