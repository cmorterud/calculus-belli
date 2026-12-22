//! Its buildings and defenses.

use super::super::*;

/// The Directorate's factories: whatever they make takes shape inside rings of light.
pub fn factory(mesh: &mut MeshBuilder) {
    mesh.survey_plinth([0.48, 0.46], -0.44);
    mesh.survey_gate(0.0, 0.44, -0.44, 0.78, 0.07);
    mesh.survey_station([-0.36, 0.33], -0.44, 0.07, 0.14);
}

pub fn factory_t2(mesh: &mut MeshBuilder) {
    mesh.survey_plinth([0.49, 0.47], -0.44);
    for x in [-0.2_f32, 0.2] {
        mesh.survey_gate(x, 0.44, -0.44, 0.8, 0.06);
    }
    mesh.survey_mast(0.42, -0.44, 0.42, 0.05);
    for x in [-0.4_f32, 0.4] {
        mesh.survey_station([x, -0.3], -0.44, 0.06, 0.13);
    }
}

pub fn factory_t3(mesh: &mut MeshBuilder) {
    mesh.survey_plinth([0.49, 0.48], -0.44);
    for (x, rise) in [(-0.3_f32, 0.7), (0.0, 0.88), (0.3, 0.7)] {
        mesh.survey_gate(x, 0.45, -0.44, rise, 0.055);
    }
}

pub fn factory_t2_support(mesh: &mut MeshBuilder) {
    mesh.survey_plinth([0.48, 0.46], -0.44);
    mesh.survey_gate(0.12, 0.42, -0.44, 0.62, 0.06);
    mesh.survey_station([-0.3, 0.0], -0.44, 0.12, 0.3);
}

pub fn factory_t3_support(mesh: &mut MeshBuilder) {
    mesh.survey_plinth([0.49, 0.47], -0.44);
    for x in [-0.14_f32, 0.14] {
        mesh.survey_gate(x, 0.42, -0.44, 0.68, 0.055);
    }
    for (x, y) in [(-0.37_f32, -0.3_f32), (0.37, 0.3)] {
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
