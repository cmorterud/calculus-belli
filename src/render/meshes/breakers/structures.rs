//! Its buildings and defenses.

use super::super::*;

/// The Breakers' Union's structures (`Shape::breakers_shape`): as its units are, two halves
/// held apart round a lit drive core, raked forward. Land factories are two wedges along an
/// open bay, falling from back to front, with forked cranes leaning in over it.
pub fn factory(mesh: &mut MeshBuilder) {
    mesh.breakers_floor();
    mesh.apron_bands(0.32);
    mesh.between_aprons(|mesh| {
        for side in [-1.0_f32, 1.0] {
            mesh.breakers_bank(side, [-0.46, 0.46], [0.36, 0.5], -0.44, [0.0, -0.3]);
            mesh.breakers_conduit([-0.42, 0.3], [0.372 * side, -0.3], 0.018, 5);
            mesh.breakers_claw([-0.24, 0.43 * side, -0.12], [-0.12, 0.38 * side, 0.26], [0.04, 0.12 * side, 0.2], 0.042, true);
        }
    });
}

/// Taller, with a second pair of cranes that runs the length of the bay and back.
pub fn factory_t2(mesh: &mut MeshBuilder) {
    mesh.breakers_floor();
    mesh.apron_bands(0.32);
    mesh.between_aprons(|mesh| {
        for side in [-1.0_f32, 1.0] {
            mesh.breakers_bank(side, [-0.47, 0.47], [0.35, 0.5], -0.44, [0.18, -0.2]);
            mesh.breakers_conduit([-0.42, 0.34], [0.366 * side, -0.24], 0.022, 6);
            mesh.breakers_claw([-0.4, 0.435 * side, 0.1], [-0.3, 0.4 * side, 0.42], [-0.12, 0.13 * side, 0.36], 0.046, true);
            mesh.paint(Material::Metal);
            mesh.beam([-0.3, 0.37 * side, 0.08], [0.42, 0.37 * side, -0.08], 0.018, 0.022);
            mesh.beam([0.38, 0.4 * side, -0.24], [0.38, 0.37 * side, -0.07], 0.02, 0.02);
            mesh.moving(motion::SLIDE, [FACTORY_T2_CRANE_RUN, 0.0, 0.0], |mesh| {
                mesh.paint(Material::Hull);
                mesh.bevel([-0.2, 0.37 * side - 0.045, 0.02], [-0.08, 0.37 * side + 0.045, 0.14], 0.025);
                mesh.breakers_claw([-0.14, 0.37 * side, 0.1], [-0.09, 0.34 * side, 0.32], [0.02, 0.12 * side, 0.24], 0.036, true);
            });
        }
    });
}

/// The tallest: a pair of horns over the back, and two pairs of cranes that pass each other.
pub fn factory_t3(mesh: &mut MeshBuilder) {
    mesh.breakers_floor();
    mesh.apron_bands(0.32);
    mesh.between_aprons(|mesh| {
        mesh.paint(Material::Panel);
        for side in [-1.0_f32, 1.0] {
            mesh.block([-0.34, (0.07 * side).min(0.29 * side), -0.44], [0.34, (0.07 * side).max(0.29 * side), -0.436]);
        }
        for side in [-1.0_f32, 1.0] {
            mesh.breakers_bank(side, [-0.49, 0.1], [0.34, 0.5], -0.44, [0.3, 0.02]);
            mesh.breakers_bank(side, [0.06, 0.49], [0.36, 0.5], -0.44, [0.02, -0.2]);
            mesh.breakers_conduit([-0.44, 0.38], [0.358 * side, -0.2], 0.026, 7);
            mesh.breakers_column([-0.39, 0.43 * side], [0.22, 0.42], 0.03, 2);
            mesh.breakers_claw([-0.32, 0.43 * side, 0.16], [-0.24, 0.4 * side, 0.44], [0.0, 0.19 * side, 0.43], 0.048, false);
            mesh.paint(Material::Metal);
            mesh.beam([-0.2, 0.37 * side, 0.1], [0.44, 0.37 * side, -0.02], 0.02, 0.024);
            mesh.beam([0.4, 0.41 * side, -0.24], [0.4, 0.37 * side, -0.01], 0.022, 0.022);
            let x = 0.04 - 0.12 * side;
            mesh.moving(motion::SLIDE, [side * FACTORY_T3_HOIST_RUN, 0.0, 0.0], |mesh| {
                mesh.paint(Material::Hull);
                mesh.bevel([x - 0.06, 0.37 * side - 0.05, 0.02], [x + 0.06, 0.37 * side + 0.05, 0.16], 0.025);
                mesh.breakers_claw([x, 0.37 * side, 0.12], [x + 0.04, 0.32 * side, 0.32], [x + 0.12, 0.1 * side, 0.2], 0.04, true);
            });
        }
    });
}

/// The support factories build as well but lead nothing: low banks and folded tools.
pub fn factory_t2_support(mesh: &mut MeshBuilder) {
    mesh.breakers_floor();
    mesh.apron_bands(0.32);
    mesh.between_aprons(|mesh| {
        for side in [-1.0_f32, 1.0] {
            mesh.breakers_bank(side, [-0.46, 0.46], [0.36, 0.5], -0.44, [-0.18, -0.32]);
            mesh.breakers_claw([-0.3, 0.44 * side, -0.24], [-0.26, 0.38 * side, 0.04], [-0.14, 0.14 * side, -0.04], 0.038, true);
            mesh.breakers_claw([0.18, 0.44 * side, -0.3], [0.2, 0.38 * side, -0.02], [0.12, 0.14 * side, -0.08], 0.034, true);
        }
    });
}

pub fn factory_t3_support(mesh: &mut MeshBuilder) {
    mesh.breakers_floor();
    mesh.apron_bands(0.32);
    mesh.between_aprons(|mesh| {
        for side in [-1.0_f32, 1.0] {
            mesh.breakers_bank(side, [-0.48, -0.02], [0.35, 0.5], -0.44, [0.0, -0.18]);
            mesh.breakers_bank(side, [0.02, 0.48], [0.35, 0.5], -0.44, [-0.04, -0.26]);
            mesh.breakers_conduit([-0.42, 0.36], [0.366 * side, -0.26], 0.02, 5);
            for (foot, tip, high) in [(-0.38_f32, -0.2_f32, 0.24_f32), (-0.1, 0.02, 0.16), (0.2, 0.22, 0.08)] {
                mesh.breakers_claw([foot, 0.44 * side, high - 0.36], [foot + 0.05, 0.38 * side, high], [tip, 0.13 * side, high - 0.1], 0.036, true);
            }
        }
    });
}

/// Air factories: a pad across a lit launch line, in the grip of claws that rise from both
/// half decks, more and taller with each tier.
pub fn air_factory(mesh: &mut MeshBuilder) {
    mesh.breakers_air_deck();
    mesh.breakers_hangar(0.3, -0.2);
    mesh.halves(|mesh, side| {
        mesh.breakers_claw([0.39 * side, -0.14, -0.44], [0.43 * side, -0.06, -0.04], [0.35 * side, 0.1, 0.24], 0.04, true);
    });
}

pub fn air_factory_t2(mesh: &mut MeshBuilder) {
    mesh.breakers_air_deck();
    mesh.breakers_hangar(0.33, -0.08);
    mesh.halves(|mesh, side| {
        for (y, high) in [(-0.3_f32, 0.24_f32), (0.02, 0.4)] {
            mesh.breakers_claw([0.39 * side, y, -0.44], [0.43 * side, y + 0.08, high - 0.28], [0.35 * side, y + 0.22, high], 0.042, true);
        }
    });
}

pub fn air_factory_t3(mesh: &mut MeshBuilder) {
    mesh.breakers_air_deck();
    mesh.breakers_hangar(0.36, 0.06);
    mesh.halves(|mesh, side| {
        for (y, high) in [(-0.4_f32, 0.12_f32), (-0.18, 0.3), (0.04, 0.48)] {
            let foot = if y < -0.3 { 0.34 } else { 0.385 };
            mesh.breakers_claw([foot * side, y, -0.44], [(foot + 0.04) * side, y + 0.07, high - 0.28], [0.35 * side, y + 0.2, high], 0.042, true);
        }
        mesh.breakers_column([0.2 * side, 0.44], [0.05, 0.22], 0.035, 1);
    });
    mesh.breakers_mast(0.08, [0.45, 0.05], 0.48, 0.014);
}

pub fn air_factory_t2_support(mesh: &mut MeshBuilder) {
    mesh.breakers_air_deck();
    mesh.breakers_hangar(0.28, -0.26);
    mesh.halves(|mesh, side| {
        mesh.breakers_claw([0.42 * side, -0.04, -0.44], [0.4 * side, 0.0, -0.18], [0.22 * side, 0.05, -0.22], 0.038, true);
    });
}

pub fn air_factory_t3_support(mesh: &mut MeshBuilder) {
    mesh.breakers_air_deck();
    mesh.breakers_hangar(0.38, -0.18);
    mesh.halves(|mesh, side| {
        for y in [-0.24_f32, 0.1] {
            mesh.breakers_claw([0.42 * side, y, -0.44], [0.41 * side, y + 0.04, -0.06], [0.21 * side, y + 0.1, -0.12], 0.056, true);
        }
    });
}

/// Docks: a wedge at the back of each pier, and claws over the slip.
pub fn naval_factory(mesh: &mut MeshBuilder) {
    mesh.breakers_piers();
    for side in [-1.0_f32, 1.0] {
        mesh.breakers_bank(side, [-0.46, -0.08], [0.375, 0.49], -0.32, [-0.04, -0.24]);
        mesh.breakers_claw([-0.02, 0.43 * side, -0.32], [0.08, 0.42 * side, 0.14], [0.2, 0.14 * side, 0.22], 0.042, true);
    }
}

pub fn naval_factory_t2(mesh: &mut MeshBuilder) {
    mesh.breakers_piers();
    for side in [-1.0_f32, 1.0] {
        mesh.breakers_bank(side, [-0.47, 0.08], [0.375, 0.49], -0.32, [0.12, -0.2]);
        mesh.breakers_claw([-0.32, 0.44 * side, -0.02], [-0.24, 0.42 * side, 0.34], [-0.08, 0.14 * side, 0.4], 0.044, true);
        mesh.breakers_claw([0.16, 0.43 * side, -0.32], [0.24, 0.42 * side, 0.18], [0.36, 0.14 * side, 0.26], 0.042, true);
    }
}

pub fn naval_factory_t3(mesh: &mut MeshBuilder) {
    mesh.breakers_piers();
    for side in [-1.0_f32, 1.0] {
        mesh.breakers_bank(side, [-0.49, -0.02], [0.37, 0.5], -0.32, [0.26, -0.02]);
        mesh.breakers_bank(side, [-0.04, 0.36], [0.385, 0.5], -0.32, [-0.06, -0.24]);
        mesh.breakers_conduit([-0.42, 0.24], [0.382 * side, -0.16], 0.022, 6);
        mesh.breakers_column([-0.43, 0.45 * side], [0.18, 0.4], 0.028, 2);
        for (foot, high) in [(-0.34_f32, 0.46_f32), (-0.06, 0.39), (0.22, 0.32)] {
            mesh.breakers_claw([foot, 0.44 * side, high - 0.52], [foot + 0.07, 0.42 * side, high - 0.06], [foot + 0.2, 0.15 * side, high], 0.042, true);
        }
    }
}

pub fn naval_factory_t2_support(mesh: &mut MeshBuilder) {
    mesh.breakers_piers();
    for side in [-1.0_f32, 1.0] {
        mesh.breakers_bank(side, [-0.4, 0.0], [0.385, 0.49], -0.32, [-0.16, -0.26]);
        mesh.breakers_claw([0.1 * side, 0.44 * side, -0.32], [0.14 * side, 0.41 * side, -0.02], [0.2 * side, 0.18 * side, -0.06], 0.038, true);
    }
}

pub fn naval_factory_t3_support(mesh: &mut MeshBuilder) {
    mesh.breakers_piers();
    for side in [-1.0_f32, 1.0] {
        mesh.breakers_bank(side, [-0.46, 0.06], [0.375, 0.49], -0.32, [-0.06, -0.24]);
        mesh.breakers_conduit([-0.42, 0.24], [0.388 * side, -0.24], 0.018, 5);
        for foot in [-0.28_f32, 0.2] {
            mesh.breakers_claw([foot, 0.44 * side, -0.32], [foot + 0.04, 0.41 * side, 0.1], [foot + 0.12, 0.17 * side, 0.06], 0.04, true);
        }
    }
}

/// The Field Rig's yard: four claws closed over the core it is built on.
pub fn rig_yard(mesh: &mut MeshBuilder) {
    mesh.breakers_pad(0.07, [0.49, 0.49], [-0.5, -0.36]);
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, 0.0], [-0.42, -0.3], [0.26, 0.22], 12);
    mesh.paint(Material::Glow);
    mesh.moving(motion::PULSE, [0.0; 3], |mesh| mesh.frustum([0.0, 0.0], [-0.3, -0.08], [0.18, 0.13], 12));
    mesh.halves(|mesh, side| {
        for y in [-0.3_f32, 0.2] {
            mesh.breakers_claw([0.35 * side, y, -0.38], [0.41 * side, y + 0.02, 0.14], [0.1 * side, y * 0.3 + 0.03, 0.44], 0.055, true);
        }
    });
}

/// Extractors: two crescents clamped round a bore, with rams leaning in over a spindle that
/// turns, all their light low in the hole. More rams and more machinery with each tier.
pub fn extractor(mesh: &mut MeshBuilder) {
    mesh.breakers_bore(-0.3, 0.17);
    mesh.breakers_rams(&[0.0], [0.33, -0.32], 0.12, 0.034);
}

pub fn extractor_t2(mesh: &mut MeshBuilder) {
    mesh.breakers_bore(-0.24, 0.18);
    mesh.breakers_rams(&[-0.22, 0.22], [0.33, -0.26], 0.23, 0.036);
}

pub fn extractor_t3(mesh: &mut MeshBuilder) {
    mesh.breakers_bore(-0.14, 0.2);
    mesh.breakers_rams(&[-0.28, 0.0, 0.28], [0.35, -0.16], 0.36, 0.036);
    mesh.halves(|mesh, side| {
        mesh.paint(Material::Hull);
        mesh.half(side, &[[0.02, -0.19], [0.11, -0.19], [0.2, 0.0], [0.11, 0.18], [0.02, 0.23]], [0.32, 0.42], [1.0, 0.85]);
        mesh.paint(Material::Trim);
        mesh.half(side, &[[0.03, -0.16], [0.1, -0.16], [0.175, 0.0], [0.1, 0.15], [0.03, 0.19]], [0.415, 0.435], [1.0, 0.95]);
    });
}

/// Generators: a core stood on end, its crown lit high over the two halves that hold it.
pub fn generator(mesh: &mut MeshBuilder) {
    mesh.breakers_pad(0.05, [0.48, 0.47], [-0.5, -0.4]);
    mesh.breakers_column([0.0, 0.0], [-0.44, 0.47], 0.13, 4);
    mesh.breakers_tower([0.16, 0.42], [-0.32, 0.32], [-0.4, 0.2]);
}

pub fn generator_t2(mesh: &mut MeshBuilder) {
    mesh.breakers_pad(0.05, [0.49, 0.49], [-0.5, -0.4]);
    for (y, top) in [(-0.24_f32, 0.48_f32), (0.2, 0.36)] {
        mesh.breakers_column([0.0, y], [-0.44, top], 0.13, 4);
    }
    mesh.breakers_tower([0.16, 0.44], [-0.46, 0.02], [-0.4, 0.28]);
    mesh.breakers_tower([0.16, 0.42], [0.0, 0.44], [-0.4, 0.14]);
}

pub fn generator_t3(mesh: &mut MeshBuilder) {
    mesh.breakers_pad(0.06, [0.49, 0.49], [-0.5, -0.4]);
    mesh.breakers_column([0.0, 0.0], [-0.42, 0.49], 0.19, 4);
    mesh.breakers_tower([0.24, 0.47], [-0.4, 0.4], [-0.4, 0.3]);
    for y in [-0.36_f32, 0.36] {
        mesh.breakers_column([0.0, y], [-0.42, 0.06], 0.075, 2);
        mesh.breakers_truss(0.3, [y * 0.7, y * 0.7], 0.12, 0.018);
    }
    mesh.halves(|mesh, side| {
        mesh.breakers_claw([0.33 * side, -0.12, 0.26], [0.3 * side, -0.05, 0.42], [0.22 * side, 0.02, 0.44], 0.04, false);
    });
}

/// Two leaning stacks over a vent held open between two half plates.
pub fn geothermal_plant(mesh: &mut MeshBuilder) {
    mesh.breakers_pad(0.05, [0.49, 0.47], [-0.5, -0.38]);
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, 0.0], [-0.42, -0.2], [0.24, 0.17], 10);
    mesh.paint(Material::Glow);
    mesh.frustum([0.0, 0.0], [-0.2, -0.18], [0.14, 0.13], 10);
    mesh.halves(|mesh, side| {
        mesh.paint(Material::Hull);
        mesh.half(side, &[[0.2, -0.26], [0.36, -0.2], [0.4, 0.02], [0.32, 0.18], [0.2, 0.22]], [-0.38, 0.02], [1.0, 0.7]);
        mesh.paint(Material::Metal);
        mesh.frustum([0.29 * side, -0.02], [0.0, 0.5], [0.075, 0.06], 8);
        mesh.paint(Material::Trim);
        mesh.frustum([0.29 * side, -0.02], [0.32, 0.41], [0.09, 0.09], 8);
        mesh.paint(Material::Metal);
        mesh.beam([0.26 * side, 0.02, 0.2], [0.08 * side, 0.02, -0.22], 0.022, 0.022);
    });
}

/// Fabricators: a great core lying down, in clamps, where a generator's stands.
pub fn fabricator(mesh: &mut MeshBuilder) {
    mesh.breakers_pad(0.06, [0.48, 0.47], [-0.5, -0.38]);
    mesh.breakers_core([0.0, 0.02], [-0.42, 0.44], 0.2, 4);
    mesh.halves(|mesh, side| {
        mesh.paint(Material::Hull);
        mesh.half(side, &[[0.2, -0.36], [0.36, -0.38], [0.42, -0.08], [0.34, 0.24], [0.2, 0.36]], [-0.38, 0.12], [1.0, 0.86]);
        mesh.paint(Material::Trim);
        mesh.half(side, &[[0.23, -0.31], [0.34, -0.32], [0.39, -0.08], [0.32, 0.18], [0.23, 0.28]], [0.115, 0.14], [1.0, 0.95]);
    });
}

pub fn fabricator_t3(mesh: &mut MeshBuilder) {
    mesh.breakers_pad(0.06, [0.49, 0.49], [-0.5, -0.4]);
    mesh.breakers_core([0.0, 0.06], [-0.46, 0.48], 0.24, 6);
    mesh.halves(|mesh, side| {
        mesh.paint(Material::Hull);
        mesh.half(side, &[[0.24, -0.42], [0.4, -0.42], [0.47, -0.1], [0.4, 0.28], [0.24, 0.44]], [-0.4, 0.1], [1.0, 0.88]);
        mesh.paint(Material::Trim);
        mesh.half(side, &[[0.27, -0.36], [0.39, -0.36], [0.44, -0.1], [0.38, 0.22], [0.27, 0.36]], [0.095, 0.12], [1.0, 0.95]);
        for y in [-0.26_f32, 0.16] {
            mesh.breakers_claw([0.36 * side, y, 0.06], [0.37 * side, y + 0.03, 0.32], [0.1 * side, y + 0.08, 0.44], 0.06, false);
        }
        mesh.breakers_conduit_along([0.44 * side, 0.0], [-0.26, 0.2], 0.022);
    });
}

/// Racks of metal, stacked higher aft, in two rows.
pub fn storage(mesh: &mut MeshBuilder) {
    mesh.breakers_pad(0.05, [0.49, 0.48], [-0.5, -0.4]);
    mesh.halves(|mesh, side| {
        for (y, top) in [(-0.32_f32, 0.42_f32), (-0.02, 0.2), (0.27, -0.02)] {
            mesh.paint(Material::Hull);
            mesh.half(side, &[[0.08, y - 0.12], [0.36, y - 0.12], [0.41, y], [0.34, y + 0.12], [0.08, y + 0.12]], [-0.4, top - 0.06], [1.0, 0.94]);
            mesh.paint(Material::Metal);
            mesh.half(side, &[[0.075, y - 0.1], [0.4, y - 0.1], [0.42, y], [0.38, y + 0.1], [0.075, y + 0.1]], [-0.2, -0.14], [1.0, 1.0]);
            mesh.paint(Material::Trim);
            mesh.half(side, &[[0.11, y - 0.09], [0.33, y - 0.09], [0.37, y], [0.31, y + 0.09], [0.11, y + 0.09]], [top - 0.065, top], [1.0, 0.8]);
        }
    });
}

/// Two rows of lit cells under a pair of raked bars.
pub fn energy_storage(mesh: &mut MeshBuilder) {
    mesh.breakers_pad(0.05, [0.49, 0.48], [-0.5, -0.4]);
    mesh.halves(|mesh, side| {
        for (y, top) in [(-0.3_f32, 0.28_f32), (-0.02, 0.16), (0.26, 0.04)] {
            mesh.breakers_column([0.22 * side, y], [-0.42, top], 0.095, 3);
        }
        mesh.paint(Material::Hull);
        mesh.beam([0.36 * side, -0.42, 0.14], [0.36 * side, 0.4, -0.14], 0.03, 0.1);
        mesh.paint(Material::Trim);
        mesh.beam([0.22 * side, -0.44, 0.36], [0.22 * side, 0.4, 0.05], 0.05, 0.022);
    });
}

/// Defenses: a gun between the two halves of a split ring.
pub fn point_defense_base(mesh: &mut MeshBuilder) {
    mesh.breakers_ring([0.27, 0.47], -0.28);
}

/// The T2's: two deep crescents braced in on the pedestal, and a stake driven in at each corner.
pub fn point_defense_base_t2(mesh: &mut MeshBuilder) {
    mesh.halves(|mesh, side| mesh.breakers_crescent(side, [0.16, 0.49], 0.49, [-0.5, 0.02]));
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, 0.0], [-0.5, 0.1], [0.34, 0.28], 10);
    mesh.breakers_stakes(0.055);
}

/// The T3's: a tower as tall as its plot is wide, split down the middle on a lit core.
pub fn heavy_defense_base(mesh: &mut MeshBuilder) {
    mesh.breakers_pad(0.07, [0.49, 0.49], [-0.5, -0.36]);
    mesh.halves(|mesh, side| {
        mesh.paint(Material::Hull);
        mesh.half(side, &[[0.09, -0.46], [0.32, -0.46], [0.47, -0.2], [0.47, 0.16], [0.28, 0.46], [0.09, 0.46]], [-0.38, 0.34], [1.0, 0.86]);
        // A raked buttress up each outer face, and the team's color along the tower's lip.
        mesh.beam([0.42 * side, -0.24, -0.38], [0.385 * side, 0.08, 0.3], 0.07, 0.05);
        mesh.paint(Material::Trim);
        mesh.half(side, &[[0.15, -0.38], [0.29, -0.38], [0.41, -0.17], [0.41, 0.13], [0.26, 0.36], [0.15, 0.36]], [0.335, 0.37], [1.0, 0.95]);
    });
    mesh.breakers_core([0.0, 0.08], [-0.44, 0.44], 0.1, 5);
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, 0.0], [0.2, 0.44], [0.3, 0.3], 10);
}

pub fn point_defense(mesh: &mut MeshBuilder) {
    mesh.breakers_gun_house(0.075, 0.26, [-0.08, 0.2]);
    mesh.breakers_core([0.0, 0.13], [-0.26, 0.04], 0.06, 2);
    mesh.breakers_rails([0.0, -0.02, 0.16], [0.0, 0.48, 0.16], 0.052, 0.024);
}

/// The T2's: a pair of rails each side, between two broad cheeks about a core. It is squeezed into its
/// box (`T2_POINT_DEFENSE_REACH`).
pub fn point_defense_t2(mesh: &mut MeshBuilder) {
    mesh.breakers_gun_house(0.22, 0.49, [0.08, 0.6]);
    mesh.breakers_core([0.0, 0.47], [-0.44, 0.12], 0.13, 4);
    mesh.halves(|mesh, side| {
        mesh.breakers_rails([0.125 * side, 0.0, 0.33], [0.125 * side, 0.83, 0.33], 0.07, 0.034);
        // The team's color along the outer rail, and down the outside of each cheek.
        mesh.paint(Material::Trim);
        mesh.moving(motion::RECOIL, [0.125 * side, 0.0, 0.33], |mesh| mesh.beam([0.195 * side, 0.2, 0.383], [0.195 * side, 0.81, 0.383], 0.036, 0.008));
        mesh.beam([0.455 * side, -0.28, 0.42], [0.455 * side, -0.02, 0.42], 0.03, 0.06);
    });
}

/// The T3's: four heavy rails, a pair over a pair, between two great cheeks that rake up behind them over
/// a core as long as the house. It is squeezed into its box (`HEAVY_POINT_DEFENSE_REACH`).
pub fn heavy_point_defense(mesh: &mut MeshBuilder) {
    mesh.breakers_gun_house(0.2, 0.49, [0.42, 0.94]);
    mesh.breakers_core([0.0, 0.98], [-0.56, 0.12], 0.14, 5);
    for (rise, thick) in [(0.58_f32, 0.056_f32), (0.79, 0.046)] {
        mesh.breakers_rails([0.0, 0.05, rise], [0.0, 1.08, rise], 0.125, thick);
    }
    mesh.halves(|mesh, side| {
        // Plates that tie the upper rail to the lower, and a blade up the back of each cheek.
        mesh.paint(Material::Metal);
        mesh.beam([0.18 * side, 0.1, 0.68], [0.18 * side, 0.74, 0.68], 0.022, 0.12);
        mesh.paint(Material::Hull);
        mesh.beam([0.37 * side, -0.08, 0.86], [0.27 * side, -0.52, 1.3], 0.05, 0.11);
        mesh.paint(Material::Trim);
        mesh.beam([0.37 * side, -0.02, 0.95], [0.272 * side, -0.44, 1.35], 0.034, 0.03);
    });
}

pub fn torpedo_launcher(mesh: &mut MeshBuilder) {
    mesh.breakers_torpedo_turret(0.3, &[0.12]);
}

pub fn torpedo_launcher_t2(mesh: &mut MeshBuilder) {
    mesh.breakers_torpedo_turret(0.42, &[0.12, 0.25]);
    mesh.breakers_mast(0.05, [-0.14, 0.1], 0.46, 0.012);
}

pub fn anti_air_mount(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, 0.0], [-0.5, -0.08], [0.17, 0.14], 8);
    mesh.halves(|mesh, side| {
        for y in [-0.3_f32, 0.3] {
            mesh.paint(Material::Metal);
            mesh.beam([0.1 * side, y * 0.3, -0.18], [0.36 * side, y, -0.42], 0.035, 0.035);
        }
        mesh.paint(Material::Hull);
        mesh.half(side, &[[0.3, -0.42], [0.4, -0.42], [0.47, -0.16], [0.47, 0.16], [0.3, 0.46]], [-0.5, -0.38], [1.0, 0.92]);
        mesh.paint(Material::Trim);
        mesh.half(side, &[[0.335, -0.33], [0.39, -0.33], [0.435, -0.14], [0.435, 0.12], [0.335, 0.31]], [-0.385, -0.365], [1.0, 0.95]);
    });
}

pub fn anti_air_gun(mesh: &mut MeshBuilder) {
    mesh.breakers_anti_air(-0.1);
}

pub fn flak_pit(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Panel);
    mesh.frustum([0.0, 0.0], [-0.5, -0.45], [0.44, 0.43], 8);
    mesh.breakers_ring([0.3, 0.48], -0.2);
}

pub fn flak_gun(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, 0.0], [-0.1, 0.0], [0.24, 0.2], 10);
    mesh.breakers_core([0.0, 0.12], [-0.24, 0.12], 0.07, 3);
    mesh.breakers_cheeks(0.09, 0.32, [-0.28, 0.2], [-0.02, 0.2]);
    mesh.halves(|mesh, side| {
        for x in [0.13_f32, 0.23] {
            mesh.breakers_rails([x * side, -0.02, 0.2], [x * side, 0.28, 0.46], 0.034, 0.016);
        }
    });
}

pub fn sam_outriggers(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, 0.0], [-0.5, -0.08], [0.2, 0.16], 8);
    mesh.halves(|mesh, side| {
        for y in [-1.0_f32, 1.0] {
            mesh.paint(Material::Hull);
            mesh.beam([0.12 * side, 0.1 * y, -0.24], [0.4 * side, 0.38 * y, -0.44], 0.06, 0.05);
            mesh.paint(Material::Trim);
            mesh.beam([0.2 * side, 0.18 * y, -0.24], [0.4 * side, 0.38 * y, -0.38], 0.046, 0.02);
            mesh.paint(Material::Metal);
            mesh.block([0.4 * side - 0.08, 0.38 * y - 0.08, -0.5], [0.4 * side + 0.08, 0.38 * y + 0.08, -0.45]);
        }
    });
}

pub fn sam_launcher(mesh: &mut MeshBuilder) {
    mesh.breakers_sam(-0.1);
}

/// The T2 artillery's mount: a split pad filling its plot, its two halves braced in on the turntable.
pub fn artillery_pad(mesh: &mut MeshBuilder) {
    mesh.breakers_pad(0.08, [0.48, 0.49], [-0.5, -0.34]);
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, 0.0], [-0.4, -0.06], [0.34, 0.28], 10);
    mesh.halves(|mesh, side| {
        mesh.paint(Material::Metal);
        for y in [-0.4_f32, 0.36] {
            mesh.beam([0.4 * side, y, -0.38], [0.24 * side, y * 0.5, -0.1], 0.05, 0.05);
        }
    });
}

/// Artillery: two rails twice as long as the plot they stand on, between two tall cheeks about a lit
/// core. It is squeezed into its box (`T2_ARTILLERY_REACH`).
pub fn artillery_gun(mesh: &mut MeshBuilder) {
    mesh.breakers_cheeks(0.21, 0.5, [-0.62, 0.42], [-0.07, 0.62]);
    mesh.breakers_core([0.0, 0.14], [-0.68, 0.0], 0.15, 4);
    let (from, to) = ([0.0, -0.25, 0.36], [0.0, 1.15, 0.68]);
    mesh.breakers_rails(from, to, 0.125, 0.055);
    // The team's color along the top of each rail, since the cheeks hide the pad's.
    mesh.moving(motion::RECOIL, from, |mesh| {
        mesh.paint(Material::Trim);
        for side in [-1.0_f32, 1.0] {
            let at = |t: f32| [0.125 * side, from[1] + (to[1] - from[1]) * t, from[2] + (to[2] - from[2]) * t + 0.078];
            mesh.beam(at(0.42), at(0.94), 0.042, 0.01);
        }
    });
}

pub fn artillery_emplacement(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Panel);
    mesh.frustum([0.0, 0.0], [-0.5, -0.46], [0.44, 0.43], 10);
    mesh.halves(|mesh, side| mesh.breakers_crescent(side, [0.32, 0.49], 0.49, [-0.5, -0.34]));
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, 0.0], [-0.46, -0.4], [0.29, 0.27], 16);
    mesh.halves(|mesh, side| {
        for y in [-0.24_f32, 0.24] {
            mesh.breakers_column([0.405 * side, y], [-0.36, -0.24], 0.032, 1);
        }
    });
}

pub fn artillery_gun_t3(mesh: &mut MeshBuilder) {
    mesh.breakers_cheeks(0.085, 0.27, [-0.44, 0.06], [-0.44, -0.27]);
    mesh.breakers_core([0.0, -0.33], [-0.47, -0.1], 0.055, 5);
    mesh.breakers_rails([0.0, -0.18, -0.31], [0.0, 0.478, -0.226], 0.056, 0.024);
    mesh.halves(|mesh, side| {
        mesh.paint(Material::Metal);
        mesh.beam([0.12 * side, -0.2, -0.28], [0.075 * side, 0.2, -0.27], 0.016, 0.014);
    });
}

/// The Riveter's works: two halves of a foundry, each a cliff of plate stepping up to the gun, held
/// apart by a trench with a drive core laid along it, and four tall drive columns at the corners.
pub fn riveter_works(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Metal);
    mesh.block([-0.08, -0.49, -0.5], [0.08, 0.49, -0.44]);
    mesh.breakers_conduit_along([0.0, -0.4], [-0.48, 0.48], 0.032);
    mesh.halves(|mesh, side| {
        mesh.paint(Material::Panel);
        mesh.half(side, &[[0.05, -0.49], [0.4, -0.49], [0.49, -0.36], [0.49, 0.36], [0.4, 0.49], [0.05, 0.49]], [-0.5, -0.43], [1.0, 0.98]);
        mesh.paint(Material::Hull);
        mesh.half(side, &[[0.07, -0.42], [0.36, -0.46], [0.47, -0.3], [0.47, 0.24], [0.36, 0.44], [0.07, 0.36]], [-0.43, -0.27], [1.0, 0.9]);
        mesh.half(side, &[[0.075, -0.34], [0.3, -0.36], [0.38, -0.24], [0.38, 0.2], [0.3, 0.34], [0.075, 0.3]], [-0.27, -0.14], [1.0, 0.9]);
        // The team's color on each step, swept forward.
        mesh.paint(Material::Trim);
        mesh.half(side, &[[0.29, -0.4], [0.33, -0.41], [0.425, -0.27], [0.425, 0.21], [0.33, 0.39], [0.29, 0.38]], [-0.272, -0.258], [1.0, 1.0]);
        mesh.half(side, &[[0.07, -0.43], [0.363, -0.47], [0.478, -0.305], [0.478, 0.245], [0.363, 0.45], [0.07, 0.37]], [-0.43, -0.405], [1.0, 1.0]);
        // Lit vents down its outer face.
        for y in [-0.2_f32, -0.07, 0.06] {
            mesh.paint(Material::Metal);
            mesh.block([side * 0.452 - 0.024, y - 0.044, -0.4], [side * 0.452 + 0.024, y + 0.044, -0.3]);
            mesh.paint(Material::Glow);
            mesh.block([side * 0.475 - 0.005, y - 0.03, -0.385], [side * 0.475 + 0.005, y + 0.03, -0.315]);
        }
        for y in [-0.4_f32, 0.38] {
            mesh.breakers_column([0.405 * side, y], [-0.43, 0.16], 0.048, 5);
        }
    });
    // The turntable, split by the trench's light.
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, 0.0], [-0.14, -0.1], [0.3, 0.285], 20);
    mesh.paint(Material::Trim);
    mesh.frustum([0.0, 0.0], [-0.14, -0.112], [0.325, 0.315], 20);
    mesh.paint(Material::Glow);
    mesh.block([-0.016, -0.33, -0.16], [0.016, 0.31, -0.098]);
    mesh.detail(|mesh| {
        mesh.halves(|mesh, side| {
            // Cables from the columns to the turntable, and struts across the trench.
            mesh.paint(Material::Metal);
            for y in [-0.4_f32, 0.38] {
                mesh.rod([0.38 * side, y, 0.02], [0.24 * side, y * 0.5, -0.12], 0.008);
                mesh.rod([0.4 * side, y * 0.94, -0.1], [0.27 * side, y * 0.4, -0.13], 0.008);
            }
        });
        mesh.paint(Material::Metal);
        for y in [-0.44_f32, -0.33, -0.22, 0.22, 0.33, 0.44] {
            mesh.block([-0.09, y - 0.012, -0.36], [0.09, y + 0.012, -0.34]);
        }
    });
}

/// The Riveter's gun: two rails side by side, each a slot of light between two bars, clamped into
/// one from breech to muzzle, over a drive core between two great cheeks swept back to fins.
pub fn riveter_gun(mesh: &mut MeshBuilder) {
    mesh.breakers_cheeks(0.2, 0.37, [-0.36, 0.12], [-0.33, -0.12]);
    mesh.breakers_core([0.0, -0.22], [-0.4, -0.12], 0.075, 7);
    mesh.halves(|mesh, side| {
        // Two swept fins stand off each cheek's back.
        for (x, rise) in [(0.25_f32, 0.24_f32), (0.32, 0.17)] {
            let at = |out: f32, y: f32, z: f32| Vec3::new(side * out, y, z);
            mesh.paint(Material::Trim);
            mesh.cuboid([at(x - 0.018, -0.33, -0.14), at(x + 0.018, -0.33, -0.14), at(x + 0.018, -0.1, -0.14), at(x - 0.018, -0.1, -0.14)], [at(x - 0.008, -0.4, -0.14 + rise), at(x + 0.008, -0.4, -0.14 + rise), at(x + 0.008, -0.31, -0.14 + rise), at(x - 0.008, -0.31, -0.14 + rise)]);
            mesh.paint(Material::Glow);
            mesh.cuboid([at(x - 0.02, -0.115, -0.13), at(x + 0.02, -0.115, -0.13), at(x + 0.02, -0.095, -0.13), at(x - 0.02, -0.095, -0.13)], [at(x - 0.009, -0.32, -0.15 + rise), at(x + 0.009, -0.32, -0.15 + rise), at(x + 0.009, -0.303, -0.15 + rise), at(x - 0.009, -0.303, -0.15 + rise)]);
        }
    });
    const BARREL: f32 = 0.112;
    let height = |y: f32| -0.17 + (y + 0.06) * 0.17;
    for x in [-BARREL, BARREL] {
        mesh.breakers_rails([x, -0.06, height(-0.06)], [x, 0.485, height(0.485)], 0.05, 0.027);
    }
    mesh.moving(motion::RECOIL, [0.0, -0.06, height(-0.06)], |mesh| {
        // The clamps that make the two one, the last closing the muzzle.
        for (y, long) in [(0.02_f32, 0.05_f32), (0.165, 0.042), (0.31, 0.042), (0.44, 0.048)] {
            mesh.paint(Material::Metal);
            mesh.beam([0.0, y, height(y)], [0.0, y + long, height(y + long)], 0.19, 0.05);
            // The team's color over each rail, so that the two still count as two.
            mesh.paint(Material::Trim);
            for x in [-BARREL, BARREL] {
                mesh.beam([x, y + 0.006, height(y + 0.006) + 0.05], [x, y + long - 0.006, height(y + long - 0.006) + 0.05], 0.075, 0.007);
            }
        }
        // The breech both are loaded from, two blocks about a seam of the core's light.
        mesh.paint(Material::Hull);
        for x in [-0.1_f32, 0.1] {
            mesh.beam([x, -0.13, height(-0.13)], [x, 0.03, height(0.03)], 0.088, 0.075);
        }
        mesh.paint(Material::Trim);
        for x in [-0.1_f32, 0.1] {
            mesh.beam([x, -0.127, height(-0.127) + 0.075], [x, 0.027, height(0.027) + 0.075], 0.078, 0.005);
        }
        mesh.paint(Material::Glow);
        mesh.beam([0.0, -0.12, height(-0.12)], [0.0, 0.02, height(0.02)], 0.014, 0.07);
        mesh.paint(Material::Metal);
        mesh.beam([0.0, -0.075, height(-0.075)], [0.0, -0.035, height(-0.035)], 0.192, 0.082);
    });
}

/// Shields: a bare ball of shield light in the grip of claws.
pub fn shield_generator(mesh: &mut MeshBuilder) {
    mesh.breakers_shield(0.19, &[-0.24, 0.16]);
}

pub fn shield_generator_t3(mesh: &mut MeshBuilder) {
    mesh.breakers_shield(0.24, &[-0.34, -0.06, 0.22]);
    for y in [-0.42_f32, 0.42] {
        mesh.breakers_column([0.0, y], [-0.44, -0.18], 0.05, 2);
    }
}

/// A missile on its rails, raised between two half boxes.
pub fn missile_launcher(mesh: &mut MeshBuilder) {
    mesh.breakers_pad(0.06, [0.48, 0.48], [-0.5, -0.36]);
    let at = |x: f32, along: f32, up: f32| [x, -0.32 + along * 0.72, -0.2 + along * 0.52 + up];
    mesh.halves(|mesh, side| {
        mesh.paint(Material::Hull);
        mesh.beam(at(0.16 * side, 0.0, 0.0), at(0.16 * side, 0.92, 0.0), 0.055, 0.1);
        mesh.paint(Material::Trim);
        mesh.beam(at(0.16 * side, 0.08, 0.115), at(0.16 * side, 0.8, 0.115), 0.04, 0.014);
        mesh.paint(Material::Metal);
        mesh.beam([0.16 * side, 0.2, -0.38], at(0.16 * side, 0.7, 0.0), 0.028, 0.028);
    });
    mesh.paint(Material::Metal);
    mesh.beam(at(0.0, 0.06, 0.02), at(0.0, 0.78, 0.02), 0.052, 0.052);
    mesh.paint(Material::Glow);
    mesh.beam(at(0.0, 0.78, 0.02), at(0.0, 0.94, 0.02), 0.034, 0.034);
    mesh.launcher_mouth(at(0.0, 0.95, 0.02), 0.1);
}

/// The fleet's mount, large, on a split ring.
pub fn missile_defense(mesh: &mut MeshBuilder) {
    mesh.breakers_ring([0.3, 0.48], -0.3);
    mesh.breakers_missile_defense([0.0, 0.0, -0.25], 0.46);
}

/// The strategic silo: two halves of one block, whose doors part over the shaft.
pub fn nuke_silo(mesh: &mut MeshBuilder) {
    mesh.halves(|mesh, side| {
        mesh.paint(Material::Hull);
        mesh.half(side, &[[0.0, -0.49], [0.34, -0.49], [0.49, -0.3], [0.49, 0.2], [0.34, 0.49], [0.0, 0.49]], [-0.5, 0.1], [1.0, 0.94]);
        mesh.paint(Material::Trim);
        mesh.half(side, &[[0.26, -0.42], [0.33, -0.42], [0.435, -0.27], [0.435, 0.16], [0.32, 0.4], [0.26, 0.4]], [0.095, 0.125], [1.0, 0.96]);
        for y in [-0.34_f32, 0.2] {
            mesh.breakers_claw([0.38 * side, y, 0.08], [0.44 * side, y + 0.05, 0.3], [0.36 * side, y + 0.14, 0.46], 0.04, false);
        }
    });
    // The shaft's mouth, dark, seen once the leaves are apart.
    mesh.paint(Material::Metal);
    mesh.block([-0.2, -0.2, 0.1], [0.2, 0.2, 0.102]);
    mesh.paint(Material::Glow);
    for y in [-0.27_f32, 0.25] {
        mesh.block([-0.18, y, 0.095], [0.18, y + 0.02, 0.115]);
    }
    mesh.halves(|mesh, side| {
        mesh.moving(motion::DOOR, [side * 0.22, 0.0, 0.0], |mesh| {
            mesh.paint(Material::Hull);
            mesh.half(side, &[[0.0, -0.21], [0.15, -0.21], [0.21, -0.12], [0.21, 0.12], [0.15, 0.21], [0.0, 0.21]], [0.104, 0.16], [1.0, 1.0]);
            mesh.paint(Material::Glow);
            mesh.block([(side * 0.004).min(side * 0.02), -0.17, 0.16], [(side * 0.004).max(side * 0.02), 0.17, 0.168]);
        });
    });
}

pub fn strategic_interceptor_silo(mesh: &mut MeshBuilder) {
    mesh.breakers_pad(0.06, [0.49, 0.49], [-0.5, -0.3]);
    mesh.halves(|mesh, side| {
        for (y, top) in [(-0.23_f32, 0.44_f32), (0.17, 0.3)] {
            let lean = |t: f32| [(0.2 + 0.06 * t) * side, y + 0.03 * t, -0.34 + (top + 0.3) * t];
            mesh.paint(Material::Hull);
            mesh.beam(lean(0.0), lean(0.86), 0.12, 0.12);
            mesh.paint(Material::Trim);
            mesh.beam(lean(0.86), lean(0.96), 0.13, 0.13);
            mesh.paint(Material::Glow);
            mesh.beam(lean(0.96), lean(1.0), 0.07, 0.07);
        }
    });
    mesh.breakers_column([0.0, 0.0], [-0.42, 0.1], 0.06, 3);
}

/// Sensors: a forked mast under a dish parted down the middle, which turns.
pub fn radar(mesh: &mut MeshBuilder) {
    mesh.breakers_pad(0.05, [0.4, 0.42], [-0.5, -0.42]);
    mesh.breakers_column([0.0, 0.0], [-0.44, -0.2], 0.05, 2);
    mesh.breakers_legs_of_mast([0.24, 0.1], 0.22, 0.02);
    mesh.moving(motion::SPIN, [0.0; 3], |mesh| mesh.breakers_dish([0.18, 0.48], false));
}

pub fn radar_t2(mesh: &mut MeshBuilder) {
    mesh.breakers_pad(0.05, [0.44, 0.46], [-0.5, -0.42]);
    mesh.breakers_column([0.0, 0.0], [-0.44, 0.0], 0.055, 4);
    mesh.breakers_legs_of_mast([0.28, 0.22], 0.2, 0.02);
    mesh.moving(motion::SPIN, [0.0; 3], |mesh| {
        mesh.breakers_dish([0.12, 0.34], false);
        mesh.breakers_dish([0.24, 0.5], true);
    });
}

/// The deep scan array: a lit eye between two pairs of great horns.
pub fn deep_scan(mesh: &mut MeshBuilder) {
    mesh.breakers_pad(0.06, [0.47, 0.47], [-0.5, -0.4]);
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, 0.0], [-0.42, 0.0], [0.16, 0.08], 8);
    mesh.paint(Material::Glow);
    mesh.ball([0.0, 0.0, 0.14], 0.17, 12, 6);
    mesh.halves(|mesh, side| {
        for y in [-0.2_f32, 0.14] {
            mesh.paint(Material::Hull);
            mesh.beam([0.24 * side, y, -0.42], [0.42 * side, y, -0.02], 0.045, 0.04);
            mesh.paint(Material::Trim);
            mesh.beam([0.42 * side, y, -0.04], [0.36 * side, y + 0.03, 0.26], 0.05, 0.035);
            mesh.beam([0.36 * side, y + 0.03, 0.24], [0.16 * side, y + 0.08, 0.46], 0.045, 0.03);
        }
    });
}

/// Sonar: a mast of pulsing rings between two crescent floats.
pub fn sonar(mesh: &mut MeshBuilder) {
    mesh.halves(|mesh, side| mesh.breakers_crescent(side, [0.14, 0.38], 0.42, [-0.5, -0.28]));
    mesh.breakers_truss(0.2, [-0.12, 0.12], -0.36, 0.02);
    mesh.breakers_ping([0.0, 0.0], [-0.4, 0.38], 0.11, 2);
}

pub fn sonar_t2(mesh: &mut MeshBuilder) {
    mesh.halves(|mesh, side| {
        mesh.breakers_crescent(side, [0.12, 0.34], 0.36, [-0.5, -0.3]);
        mesh.paint(Material::Hull);
        mesh.half(side, &[[0.42, -0.36], [0.48, -0.3], [0.49, 0.04], [0.42, 0.36]], [-0.5, -0.34], [1.0, 0.92]);
        mesh.paint(Material::Metal);
        mesh.beam([0.3 * side, -0.1, -0.33], [0.45 * side, -0.16, -0.37], 0.02, 0.018);
        mesh.beam([0.3 * side, 0.1, -0.33], [0.45 * side, 0.12, -0.37], 0.02, 0.018);
    });
    mesh.breakers_truss(0.2, [-0.14, 0.14], -0.38, 0.02);
    mesh.breakers_ping([0.0, 0.0], [-0.42, 0.42], 0.1, 3);
}

pub fn sonar_t3(mesh: &mut MeshBuilder) {
    mesh.halves(|mesh, side| {
        mesh.breakers_crescent(side, [0.16, 0.44], 0.48, [-0.5, -0.32]);
        mesh.paint(Material::Metal);
        mesh.beam([0.4 * side, 0.0, -0.34], [0.47 * side, 0.02, -0.46], 0.02, 0.02);
    });
    mesh.breakers_truss(0.24, [-0.3, 0.3], -0.38, 0.022);
    mesh.breakers_column([0.0, 0.0], [-0.44, -0.24], 0.07, 2);
    for (y, top) in [(-0.22_f32, 0.42_f32), (0.22, 0.26)] {
        mesh.breakers_ping([0.0, y], [-0.42, top], 0.085, 3);
    }
}

/// The stealth field: two tall shells all but shut on their core.
pub fn stealth_generator(mesh: &mut MeshBuilder) {
    mesh.breakers_pad(0.05, [0.45, 0.46], [-0.5, -0.42]);
    mesh.breakers_column([0.0, 0.0], [-0.44, 0.3], 0.05, 5);
    mesh.halves(|mesh, side| {
        mesh.paint(Material::Hull);
        mesh.half(side, &[[0.045, -0.38], [0.2, -0.34], [0.34, 0.0], [0.2, 0.34], [0.045, 0.38]], [-0.42, 0.44], [1.0, 0.34]);
        mesh.paint(Material::Trim);
        mesh.half(side, &[[0.12, -0.3], [0.24, -0.24], [0.36, 0.0], [0.24, 0.24], [0.12, 0.3]], [-0.2, -0.13], [1.0, 0.96]);
        mesh.half(side, &[[0.1, -0.17], [0.18, -0.14], [0.25, 0.0], [0.18, 0.14], [0.1, 0.17]], [0.13, 0.19], [1.0, 0.94]);
    });
}

/// A wall of two leaning slabs with a dark seam between them, which run on into the next.
pub fn wall(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Hull);
    mesh.block([-0.5, -0.5, -0.5], [0.5, 0.5, 0.1]);
    for (x, y) in [(-1.0_f32, -1.0_f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        let corner = |from: f32, to: f32, z: f32| [Vec3::new(from * x, from * y, z), Vec3::new(to * x, from * y, z), Vec3::new(to * x, to * y, z), Vec3::new(from * x, to * y, z)];
        mesh.paint(Material::Hull);
        mesh.cuboid(corner(0.06, 0.5, 0.1), corner(0.14, 0.5, 0.4));
        mesh.paint(Material::Trim);
        mesh.cuboid(corner(0.18, 0.47, 0.395), corner(0.18, 0.47, 0.44));
    }
    mesh.paint(Material::Metal);
    mesh.block([-0.5, -0.05, 0.1], [0.5, 0.05, 0.16]);
    mesh.block([-0.05, -0.5, 0.1], [0.05, 0.5, 0.16]);
}

/// The airfield: four landing pads on two half decks, round a forked beacon.
pub fn airfield(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Metal);
    mesh.block([-0.05, -0.48, -0.5], [0.05, 0.48, -0.36]);
    mesh.paint(Material::Glow);
    mesh.block([-0.014, -0.46, -0.36], [0.014, 0.46, -0.34]);
    mesh.halves(|mesh, side| {
        mesh.paint(Material::Hull);
        mesh.half(side, &[[0.03, -0.5], [0.4, -0.5], [0.5, -0.38], [0.5, 0.36], [0.38, 0.5], [0.03, 0.5]], [-0.5, -0.3], [1.0, 0.98]);
        for y in [-0.25_f32, 0.25] {
            mesh.paint(Material::Trim);
            mesh.frustum([0.25 * side, y], [-0.3, -0.26], [0.2, 0.2], 12);
            mesh.paint(Material::Metal);
            mesh.frustum([0.25 * side, y], [-0.26, -0.24], [0.15, 0.15], 12);
            mesh.paint(Material::Glow);
            mesh.block([0.25 * side - 0.09, y - 0.008, -0.24], [0.25 * side + 0.09, y + 0.008, -0.236]);
        }
    });
    mesh.breakers_mast(0.07, [0.03, -0.34], 0.36, 0.022);
    mesh.paint(Material::Glow);
    mesh.ball([0.0, -0.055, 0.42], 0.06, 8, 4);
}
