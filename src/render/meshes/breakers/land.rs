//! What it drives and walks: hulls, turrets, legs, and the commander.

use super::super::*;

/// The Breakers' Union's own land models (Cody, 2026-12-22): everything is two halves
/// about a lit drive core, raked forward, with open trusses astern, and every gun is
/// a pair of rails with the charge lit between them. A vehicle's halves close on one plated bow
/// with a lit seam, never two prongs, which looked like pincers (Cody, 2026-12-30). The Garrison's are
/// solid and sharp-edged, and the Directorate's solid and round.
pub fn heavy_tank_hull(mesh: &mut MeshBuilder) {
    mesh.halves(|mesh, side| {
        mesh.breakers_pod(side, [0.17, 0.44], [-0.5, 0.42], -0.2, true);
        // A drive block on each prong's stern, lit behind.
        mesh.paint(Material::Hull);
        mesh.half(side, &[[0.25, -0.47], [0.37, -0.48], [0.42, -0.38], [0.41, -0.24], [0.33, -0.12], [0.25, -0.12]], [-0.21, -0.07], [1.0, 0.8]);
        mesh.paint(Material::Glow);
        mesh.block([0.32 * side - 0.05, -0.485, -0.18], [0.32 * side + 0.05, -0.45, -0.11]);
    });
    mesh.breakers_truss(0.2, [-0.42, -0.24], -0.27, 0.022);
    mesh.beam([-0.2, -0.2, -0.27], [0.2, -0.2, -0.27], 0.022, 0.03);
    mesh.breakers_bow(0.19, [-0.1, 0.5], [-0.42, -0.215]);
}

pub fn heavy_tank(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, -0.05], [-0.28, -0.16], [0.17, 0.15], 10);
    mesh.breakers_core([0.0, -0.05], [-0.28, 0.1], 0.075, 4);
    mesh.breakers_cheeks(0.085, 0.25, [-0.36, 0.22], [-0.17, 0.05]);
    mesh.breakers_rails([0.0, 0.0, -0.04], [0.0, 0.5, -0.04], 0.062, 0.026);
}

pub fn maul_hull(mesh: &mut MeshBuilder) {
    // Two broad sides, low and wide apart, that stop well short of the gun over them, with a
    // second plate raked back along each and a drive block hung out behind.
    mesh.halves(|mesh, side| {
        mesh.breakers_pod(side, [0.17, 0.46], [-0.44, 0.3], -0.26, true);
        mesh.paint(Material::Hull);
        mesh.half(side, &[[0.27, -0.4], [0.41, -0.5], [0.49, -0.38], [0.45, 0.02], [0.33, 0.16], [0.27, 0.06]], [-0.27, -0.16], [1.0, 0.86]);
        mesh.paint(Material::Trim);
        mesh.half(side, &[[0.31, -0.33], [0.4, -0.4], [0.44, -0.32], [0.41, -0.02], [0.34, 0.06]], [-0.165, -0.145], [1.0, 0.94]);
        mesh.paint(Material::Glow);
        mesh.block([0.36 * side - 0.05, -0.47, -0.25], [0.36 * side + 0.05, -0.43, -0.18]);
    });
    mesh.breakers_truss(0.2, [-0.38, -0.2], -0.31, 0.026);
    mesh.beam([-0.2, -0.16, -0.31], [0.2, -0.16, -0.31], 0.028, 0.036);
    mesh.breakers_bow(0.19, [-0.06, 0.38], [-0.43, -0.27]);
}

pub fn maul(mesh: &mut MeshBuilder) {
    // Less a turret than a gun on a ring: rails as long as the box, their breech out behind, a lit
    // coil under them and a small cheek either side, where the Heavy Tank's are most of it.
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, -0.08], [-0.32, -0.2], [0.2, 0.17], 10);
    mesh.breakers_core([0.0, -0.12], [-0.3, 0.12], 0.075, 5);
    mesh.breakers_cheeks(0.15, 0.27, [-0.34, 0.1], [-0.21, -0.03]);
    mesh.paint(Material::Trim);
    mesh.block([-0.14, -0.48, -0.09], [0.14, -0.34, 0.06]);
    mesh.breakers_rails([0.0, -0.36, -0.01], [0.0, 0.5, -0.01], 0.095, 0.05);
}

pub fn tank_hull(mesh: &mut MeshBuilder) {
    // Slimmer sides than the heavy tank's, closer together.
    mesh.halves(|mesh, side| mesh.breakers_pod(side, [0.12, 0.36], [-0.48, 0.36], -0.19, true));
    mesh.breakers_bow(0.14, [-0.08, 0.45], [-0.42, -0.205]);
    mesh.paint(Material::Metal);
    for y in [-0.34_f32, -0.18] {
        mesh.beam([-0.15, y, -0.27], [0.15, y, -0.27], 0.028, 0.035);
    }
}

pub fn tank(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, -0.05], [-0.28, -0.13], [0.13, 0.11], 8);
    mesh.breakers_core([0.0, -0.02], [-0.22, 0.06], 0.06, 2);
    mesh.breakers_cheeks(0.07, 0.19, [-0.27, 0.16], [-0.15, 0.06]);
    mesh.breakers_rails([0.0, 0.0, 0.0], [0.0, 0.49, 0.0], 0.046, 0.021);
}

pub fn hover_hull(mesh: &mut MeshBuilder) {
    // Two long pontoons on plates of lift light, held apart by trusses, with a swept vane
    // on each stern.
    mesh.halves(|mesh, side| {
        mesh.paint(Material::Glow);
        for y in [-0.36_f32, -0.12, 0.12] {
            mesh.half(side, &[[0.18, y - 0.08], [0.33, y - 0.1], [0.33, y + 0.06], [0.18, y + 0.08]], [-0.5, -0.47], [1.0, 1.0]);
        }
        mesh.breakers_pod(side, [0.13, 0.4], [-0.5, 0.42], -0.16, false);
        mesh.paint(Material::Hull);
        let vane = |x: f32| [Vec3::new(0.3 * side + x, -0.46, -0.17), Vec3::new(0.3 * side + x, -0.24, -0.17), Vec3::new(0.36 * side + x, -0.42, 0.02), Vec3::new(0.36 * side + x, -0.5, 0.02)];
        mesh.cuboid(vane(-0.01), vane(0.01));
    });
    mesh.breakers_truss(0.16, [-0.42, -0.26], -0.24, 0.022);
    mesh.beam([-0.16, -0.18, -0.24], [0.16, -0.18, -0.24], 0.028, 0.035);
    mesh.breakers_bow(0.15, [-0.08, 0.5], [-0.4, -0.175]);
}

pub fn artillery_hull(mesh: &mut MeshBuilder) {
    // Artillery's plan narrows to the front: two sides splayed astern, closed by one bow.
    mesh.halves(|mesh, side| {
        mesh.paint(Material::Metal);
        mesh.motion = motion::TREAD;
        mesh.half(side, &[[0.13, -0.42], [0.25, -0.44], [0.16, 0.12], [0.06, 0.17]], [-0.5, -0.36], [0.97, 1.0]);
        mesh.motion = 0;
        mesh.paint(Material::Hull);
        mesh.half(side, &[[0.11, -0.45], [0.22, -0.5], [0.28, -0.4], [0.18, 0.12], [0.05, 0.24], [0.02, 0.18]], [-0.38, -0.24], [1.0, 0.86]);
        mesh.paint(Material::Trim);
        mesh.half(side, &[[0.15, -0.36], [0.22, -0.39], [0.15, 0.06], [0.08, 0.11]], [-0.25, -0.22], [1.0, 0.94]);
        // A spade let down behind, to brace against the recoil.
        mesh.paint(Material::Metal);
        mesh.beam([0.2 * side, -0.42, -0.36], [0.27 * side, -0.465, -0.46], 0.025, 0.02);
    });
    mesh.breakers_truss(0.13, [-0.38, -0.2], -0.32, 0.018);
    mesh.breakers_bow(0.13, [-0.14, 0.26], [-0.4, -0.25]);
}

pub fn artillery(mesh: &mut MeshBuilder) {
    mesh.breakers_core([0.0, -0.13], [-0.36, -0.08], 0.055, 3);
    mesh.halves(|mesh, side| {
        mesh.paint(Material::Hull);
        mesh.half(side, &[[0.07, -0.3], [0.12, -0.32], [0.15, -0.18], [0.09, 0.02], [0.07, 0.02]], [-0.25, 0.0], [1.0, 0.8]);
        mesh.paint(Material::Trim);
        mesh.half(side, &[[0.075, -0.25], [0.105, -0.26], [0.125, -0.17], [0.085, -0.04], [0.075, -0.04]], [-0.01, 0.012], [1.0, 0.95]);
    });
    mesh.breakers_rails([0.0, -0.2, -0.06], [0.0, 0.47, 0.14], 0.045, 0.02);
}

pub fn casemate_hull(mesh: &mut MeshBuilder) {
    // The heavy artillery's: longer sides, wide apart astern, with a pair of spades each.
    mesh.halves(|mesh, side| {
        mesh.paint(Material::Metal);
        mesh.motion = motion::TREAD;
        mesh.half(side, &[[0.15, -0.44], [0.29, -0.46], [0.21, 0.2], [0.09, 0.26]], [-0.5, -0.33], [0.97, 1.0]);
        mesh.motion = 0;
        mesh.paint(Material::Hull);
        mesh.half(side, &[[0.13, -0.46], [0.27, -0.5], [0.32, -0.38], [0.23, 0.18], [0.08, 0.34], [0.05, 0.28]], [-0.35, -0.18], [1.0, 0.87]);
        mesh.paint(Material::Trim);
        mesh.half(side, &[[0.16, -0.4], [0.26, -0.43], [0.29, -0.36], [0.21, 0.14], [0.1, 0.25]], [-0.19, -0.16], [1.0, 0.94]);
        mesh.paint(Material::Metal);
        for y in [-0.42_f32, -0.32] {
            mesh.beam([0.28 * side, y, -0.3], [0.37 * side, y - 0.05, -0.47], 0.022, 0.02);
        }
    });
    mesh.breakers_truss(0.15, [-0.4, -0.22], -0.28, 0.02);
    mesh.breakers_bow(0.16, [-0.14, 0.36], [-0.4, -0.19]);
}

pub fn heavy_artillery(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, -0.1], [-0.28, -0.16], [0.15, 0.13], 8);
    mesh.breakers_core([0.0, -0.08], [-0.42, -0.04], 0.075, 4);
    mesh.breakers_cheeks(0.09, 0.21, [-0.36, 0.14], [-0.17, 0.06]);
    mesh.breakers_rails([0.0, 0.0, -0.02], [0.0, 0.48, 0.16], 0.065, 0.026);
}

pub fn wheeled_hull(mesh: &mut MeshBuilder) {
    // Anti-air's plan is round: two crescents about an open middle, on wheels.
    mesh.halves(|mesh, side| {
        mesh.paint(Material::Metal);
        mesh.motion = motion::TREAD;
        for y in [-0.25_f32, 0.0, 0.25] {
            mesh.beam([0.17 * side, y, -0.41], [0.3 * side, y, -0.41], 0.09, 0.09);
        }
        mesh.motion = 0;
        mesh.breakers_crescent(side, [0.17, 0.35], 0.42, [-0.38, -0.25]);
    });
    mesh.paint(Material::Metal);
    mesh.beam([-0.2, -0.24, -0.32], [0.2, -0.24, -0.32], 0.025, 0.03);
    mesh.frustum([0.0, -0.07], [-0.36, -0.24], [0.2, 0.15], 8);
    mesh.breakers_bow(0.19, [0.0, 0.44], [-0.4, -0.262]);
}

pub fn truck_anti_air(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, -0.07], [-0.24, -0.14], [0.11, 0.09], 8);
    mesh.breakers_core([0.0, -0.05], [-0.2, 0.06], 0.055, 2);
    mesh.halves(|mesh, side| {
        mesh.paint(Material::Hull);
        mesh.half(side, &[[0.065, -0.2], [0.12, -0.22], [0.19, -0.1], [0.16, 0.04], [0.065, 0.08]], [-0.15, 0.05], [1.0, 0.8]);
        mesh.paint(Material::Trim);
        mesh.half(side, &[[0.08, -0.15], [0.12, -0.17], [0.16, -0.09], [0.14, 0.0], [0.08, 0.03]], [0.04, 0.062], [1.0, 0.94]);
        mesh.breakers_rails([0.125 * side, -0.04, 0.05], [0.125 * side, 0.3, 0.27], 0.03, 0.014);
    });
}

pub fn flak_hull(mesh: &mut MeshBuilder) {
    // The same round plan as the T1's, broad, on tracks bent round it.
    mesh.halves(|mesh, side| {
        mesh.paint(Material::Metal);
        mesh.motion = motion::TREAD;
        mesh.half(side, &[[0.2, -0.36], [0.32, -0.36], [0.38, -0.1], [0.38, 0.12], [0.3, 0.36], [0.2, 0.36]], [-0.5, -0.32], [0.97, 1.0]);
        mesh.motion = 0;
        mesh.breakers_crescent(side, [0.18, 0.43], 0.48, [-0.35, -0.2]);
    });
    mesh.breakers_truss(0.2, [-0.34, -0.18], -0.28, 0.022);
    mesh.breakers_bow(0.21, [0.0, 0.5], [-0.42, -0.215]);
    mesh.frustum([0.0, 0.0], [-0.34, -0.2], [0.22, 0.18], 10);
}

pub fn flak_turret(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, 0.0], [-0.2, -0.09], [0.18, 0.15], 10);
    mesh.breakers_core([0.0, 0.03], [-0.24, 0.1], 0.07, 3);
    mesh.breakers_cheeks(0.085, 0.28, [-0.27, 0.19], [-0.1, 0.12]);
    // Four guns' worth of rails, a pair of pairs, raised for aircraft.
    mesh.halves(|mesh, side| {
        for x in [0.115_f32, 0.2] {
            mesh.breakers_rails([x * side, 0.0, 0.14], [x * side, 0.36, 0.34], 0.026, 0.012);
        }
    });
}

pub fn missile_truck(mesh: &mut MeshBuilder) {
    // Missiles' plan is long and slim: two runners the length of it, pressed together
    // about a lit seam, with the cab across them.
    mesh.halves(|mesh, side| {
        mesh.paint(Material::Metal);
        mesh.motion = motion::TREAD;
        for y in [-0.36_f32, -0.12, 0.12, 0.34] {
            mesh.beam([0.09 * side, y, -0.43], [0.185 * side, y, -0.43], 0.07, 0.07);
        }
        mesh.motion = 0;
        mesh.paint(Material::Hull);
        mesh.half(side, &[[0.014, -0.48], [0.14, -0.5], [0.2, -0.4], [0.19, 0.26], [0.08, 0.5], [0.014, 0.5]], [-0.4, -0.29], [1.0, 0.9]);
        mesh.half(side, &[[0.014, 0.22], [0.17, 0.22], [0.16, 0.3], [0.08, 0.45], [0.014, 0.45]], [-0.3, -0.17], [1.0, 0.75]);
        mesh.paint(Material::Trim);
        mesh.half(side, &[[0.125, -0.42], [0.17, -0.4], [0.165, 0.18], [0.125, 0.18]], [-0.3, -0.272], [1.0, 0.97]);
    });
    mesh.paint(Material::Glow);
    mesh.block([-0.016, -0.46, -0.38], [0.016, 0.46, -0.31]);
    mesh.block([-0.016, 0.22, -0.32], [0.016, 0.4, -0.19]);
}

pub fn missile_rack(mesh: &mut MeshBuilder) {
    // Two boxes of three tubes, tilted up a little to fire, either side of the core.
    let (back, front) = ([0.0, -0.4, -0.17], [0.0, 0.18, -0.07]);
    let along = (Vec3::from(front) - Vec3::from(back)).normalize();
    let up = Vec3::X.cross(along).normalize();
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, -0.1], [-0.3, -0.2], [0.09, 0.07], 8);
    mesh.breakers_core([0.0, -0.12], [-0.38, 0.06], 0.035, 4);
    mesh.halves(|mesh, side| {
        let beside = |at: [f32; 3]| [at[0] + 0.105 * side, at[1], at[2]];
        mesh.paint(Material::Hull);
        mesh.beam(beside(back), beside(front), 0.055, 0.09);
        mesh.paint(Material::Trim);
        let lid = |at: Vec3| (at + up * 0.092).to_array();
        mesh.beam(beside(lid(Vec3::from(back) + along * 0.06)), beside(lid(Vec3::from(front) - along * 0.08)), 0.042, 0.007);
        for lift in [-0.055_f32, 0.0, 0.055] {
            let cap = Vec3::from(beside(front)) + up * lift;
            mesh.paint(Material::Metal);
            mesh.beam(cap.to_array(), (cap + along * 0.02).to_array(), 0.03, 0.02);
            mesh.launcher_mouth((cap + along * 0.02).to_array(), 0.025);
        }
    });
}

pub fn shield_carrier(mesh: &mut MeshBuilder) {
    // Two broad crescents holding the emitter between them.
    mesh.halves(|mesh, side| {
        mesh.paint(Material::Metal);
        mesh.motion = motion::TREAD;
        mesh.half(side, &[[0.24, -0.38], [0.37, -0.36], [0.38, 0.28], [0.26, 0.38]], [-0.5, -0.34], [0.97, 1.0]);
        mesh.motion = 0;
        mesh.breakers_crescent(side, [0.22, 0.42], 0.48, [-0.37, -0.21]);
    });
    mesh.breakers_truss(0.25, [-0.36, -0.12], -0.3, 0.025);
    mesh.breakers_bow(0.23, [0.06, 0.5], [-0.42, -0.225]);
}

pub fn shield_emitter(mesh: &mut MeshBuilder) {
    // A bare ball of shield light in the grip of four claws, leaning in from the halves.
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, -0.04], [-0.32, -0.18], [0.22, 0.15], 10);
    mesh.paint(Material::Glow);
    mesh.moving(motion::PULSE, [0.0; 3], |mesh| mesh.ball([0.0, -0.04, 0.0], 0.19, 14, 7));
    mesh.halves(|mesh, side| {
        for (y, lean) in [(-0.21_f32, -0.12_f32), (0.13, 0.04)] {
            mesh.paint(Material::Hull);
            mesh.beam([0.2 * side, y, -0.26], [0.31 * side, y, -0.2], 0.045, 0.04);
            mesh.beam([0.3 * side, y, -0.22], [0.27 * side, y, 0.06], 0.045, 0.04);
            mesh.paint(Material::Trim);
            mesh.beam([0.285 * side, y, 0.04], [0.13 * side, lean, 0.23], 0.05, 0.028);
        }
    });
}

pub fn engineer_hull(mesh: &mut MeshBuilder) {
    // Blunt and square where the fighting hulls are raked, with its work deck between.
    mesh.halves(|mesh, side| {
        mesh.paint(Material::Metal);
        mesh.motion = motion::TREAD;
        mesh.half(side, &[[0.24, -0.44], [0.43, -0.44], [0.43, 0.32], [0.36, 0.42], [0.24, 0.42]], [-0.5, -0.31], [0.97, 1.0]);
        mesh.motion = 0;
        mesh.paint(Material::Hull);
        mesh.half(side, &[[0.21, -0.46], [0.42, -0.46], [0.47, -0.38], [0.47, 0.3], [0.38, 0.46], [0.21, 0.46]], [-0.34, -0.2], [1.0, 0.9]);
        mesh.paint(Material::Trim);
        mesh.half(side, &[[0.29, -0.36], [0.4, -0.36], [0.4, 0.26], [0.35, 0.34], [0.29, 0.34]], [-0.21, -0.185], [1.0, 0.95]);
    });
    mesh.breakers_truss(0.23, [0.14, 0.34], -0.28, 0.022);
    mesh.prism(&[[-0.22, -0.4], [0.22, -0.4], [0.22, 0.08], [-0.22, 0.08]], [-0.32, -0.21], [1.0, 0.96]);
}

pub fn combat_engineer_hull(mesh: &mut MeshBuilder) {
    // The engineer's, with a blade split down the middle on two push arms.
    mesh.halves(|mesh, side| {
        mesh.paint(Material::Metal);
        mesh.motion = motion::TREAD;
        mesh.half(side, &[[0.2, -0.48], [0.37, -0.48], [0.37, 0.26], [0.3, 0.32], [0.2, 0.32]], [-0.5, -0.31], [0.97, 1.0]);
        mesh.motion = 0;
        for x in [0.2_f32, 0.33] {
            mesh.beam([x * side, 0.22, -0.27], [x * side, 0.42, -0.38], 0.022, 0.03);
        }
        mesh.paint(Material::Hull);
        mesh.half(side, &[[0.17, -0.5], [0.33, -0.5], [0.4, -0.42], [0.39, 0.22], [0.3, 0.35], [0.17, 0.35]], [-0.34, -0.2], [1.0, 0.9]);
        mesh.half(side, &[[0.035, 0.45], [0.46, 0.38], [0.47, 0.42], [0.035, 0.5]], [-0.5, -0.31], [1.0, 1.0]);
        mesh.paint(Material::Trim);
        mesh.half(side, &[[0.035, 0.45], [0.46, 0.38], [0.47, 0.42], [0.035, 0.5]], [-0.31, -0.285], [1.0, 1.0]);
        mesh.half(side, &[[0.24, -0.42], [0.33, -0.4], [0.33, 0.0], [0.24, 0.0]], [-0.21, -0.185], [1.0, 0.95]);
    });
    mesh.paint(Material::Metal);
    mesh.prism(&[[-0.18, -0.42], [0.18, -0.42], [0.18, 0.12], [-0.18, 0.12]], [-0.32, -0.21], [1.0, 0.96]);
}

pub fn engineer(mesh: &mut MeshBuilder) {
    mesh.breakers_engineer_arms(1);
}

pub fn engineer_t2(mesh: &mut MeshBuilder) {
    mesh.breakers_engineer_arms(2);
}

pub fn engineer_t3(mesh: &mut MeshBuilder) {
    mesh.breakers_engineer_arms(3);
}

pub fn land_scout(mesh: &mut MeshBuilder) {
    // Two needles on four wheels, and a split dish on a mast that turns as it scans.
    mesh.halves(|mesh, side| {
        mesh.paint(Material::Metal);
        mesh.motion = motion::TREAD;
        for y in [-0.3_f32, 0.2] {
            mesh.beam([0.17 * side, y, -0.4], [0.27 * side, y, -0.4], 0.1, 0.1);
        }
        mesh.motion = 0;
        mesh.paint(Material::Hull);
        mesh.half(side, &[[0.05, -0.44], [0.14, -0.48], [0.2, -0.32], [0.16, 0.14], [0.07, 0.5], [0.05, 0.5]], [-0.4, -0.24], [1.0, 0.8]);
        mesh.paint(Material::Trim);
        mesh.half(side, &[[0.08, -0.36], [0.13, -0.37], [0.155, -0.26], [0.13, 0.08], [0.08, 0.22]], [-0.25, -0.225], [1.0, 0.95]);
        mesh.paint(Material::Glow);
        mesh.beam([0.05 * side, 0.12, -0.31], [0.05 * side, 0.46, -0.31], 0.01, 0.018);
    });
    mesh.paint(Material::Metal);
    for y in [-0.32_f32, -0.1, 0.08] {
        mesh.beam([-0.08, y, -0.3], [0.08, y, -0.3], 0.03, 0.035);
    }
    mesh.block([-0.09, -0.06, -0.26], [0.09, 0.1, -0.12]);
    mesh.frustum([0.0, -0.3], [-0.28, 0.2], [0.025, 0.02], 6);
    mesh.moving(motion::SPIN, [0.0, -0.3, 0.0], |mesh| {
        mesh.halves(|mesh, side| {
            mesh.paint(Material::Hull);
            mesh.cuboid(
                [Vec3::new(0.035 * side, -0.32, 0.12), Vec3::new(0.2 * side, -0.27, 0.16), Vec3::new(0.2 * side, -0.245, 0.16), Vec3::new(0.035 * side, -0.29, 0.12)],
                [Vec3::new(0.035 * side, -0.32, 0.32), Vec3::new(0.2 * side, -0.27, 0.36), Vec3::new(0.2 * side, -0.245, 0.36), Vec3::new(0.035 * side, -0.29, 0.32)],
            );
        });
        mesh.paint(Material::Glow);
        mesh.beam([0.0, -0.3, 0.15], [0.0, -0.3, 0.3], 0.014, 0.014);
    });
}

pub fn bot_legs(mesh: &mut MeshBuilder) {
    mesh.breakers_legs(0.19, 0.045, 0.17, -0.05);
}

pub fn bot(mesh: &mut MeshBuilder) {
    // Two small shoulders leaning into the run, and one gun slung between them.
    mesh.paint(Material::Metal);
    mesh.beam([-0.15, -0.12, 0.06], [0.15, -0.12, 0.06], 0.035, 0.035);
    mesh.beam([-0.15, 0.06, 0.03], [0.15, 0.06, 0.03], 0.03, 0.03);
    mesh.breakers_core([0.0, 0.08], [-0.24, 0.06], 0.07, 2);
    mesh.halves(|mesh, side| {
        mesh.paint(Material::Hull);
        mesh.half(side, &[[0.1, -0.26], [0.18, -0.32], [0.28, -0.1], [0.22, 0.12], [0.1, 0.28]], [-0.03, 0.24], [0.75, 0.85]);
        mesh.paint(Material::Trim);
        mesh.half(side, &[[0.12, -0.18], [0.18, -0.22], [0.25, -0.08], [0.2, 0.07], [0.12, 0.17]], [0.23, 0.26], [0.98, 0.9]);
    });
    mesh.breakers_rails([0.0, -0.06, 0.2], [0.0, 0.5, 0.2], 0.05, 0.022);
}

pub fn grenadier_walker(mesh: &mut MeshBuilder) {
    // A tube box on each shoulder, tipped up over the core, two tubes in each.
    mesh.paint(Material::Metal);
    mesh.beam([-0.2, -0.02, 0.02], [0.2, -0.02, 0.02], 0.05, 0.035);
    mesh.beam([-0.2, -0.14, 0.2], [0.2, -0.14, 0.2], 0.03, 0.03);
    mesh.breakers_core([0.0, 0.12], [-0.2, 0.14], 0.085, 3);
    mesh.halves(|mesh, side| {
        mesh.paint(Material::Hull);
        mesh.half(side, &[[0.14, -0.2], [0.26, -0.22], [0.34, -0.06], [0.3, 0.14], [0.14, 0.22]], [-0.05, 0.18], [0.75, 0.95]);
        mesh.moving(motion::RECOIL, [0.0, -0.1, 0.27], |mesh| {
            let (back, front) = ([0.24 * side, -0.32, 0.2], [0.24 * side, 0.1, 0.38]);
            mesh.paint(Material::Hull);
            mesh.beam(back, front, 0.125, 0.075);
            mesh.paint(Material::Trim);
            mesh.beam([back[0], back[1] + 0.0, back[2] + 0.075], [front[0], front[1] - 0.1, front[2] + 0.033], 0.1, 0.012);
            mesh.paint(Material::Metal);
            for x in [0.18_f32, 0.3] {
                mesh.body(x * side, &[[0.09, 0.048, 0.048, 0.375], [0.14, 0.048, 0.048, 0.397]], 8);
            }
        });
        for x in [0.18_f32, 0.3] {
            mesh.flash([x * side, 0.14, 0.397], 0.05);
        }
    });
}

pub fn siege_walker(mesh: &mut MeshBuilder) {
    // Two tall shoulders with one great gun of four rails over the core between them.
    mesh.paint(Material::Metal);
    mesh.beam([-0.22, 0.04, 0.0], [0.22, 0.04, 0.0], 0.06, 0.04);
    mesh.beam([-0.2, -0.24, 0.2], [0.2, -0.24, 0.2], 0.035, 0.04);
    mesh.breakers_core([0.0, 0.13], [-0.34, 0.14], 0.1, 4);
    mesh.halves(|mesh, side| {
        mesh.paint(Material::Hull);
        mesh.half(side, &[[0.14, -0.26], [0.25, -0.32], [0.38, -0.14], [0.33, 0.12], [0.14, 0.24]], [-0.06, 0.32], [0.75, 0.88]);
        mesh.paint(Material::Trim);
        mesh.half(side, &[[0.17, -0.18], [0.25, -0.23], [0.34, -0.11], [0.3, 0.07], [0.17, 0.14]], [0.31, 0.34], [0.97, 0.9]);
    });
    mesh.breakers_rails([0.0, -0.14, 0.31], [0.0, 0.5, 0.31], 0.08, 0.034);
    // A second pair of rails over the first, and a breech block across both.
    mesh.moving(motion::RECOIL, [0.0, -0.14, 0.31], |mesh| {
        mesh.paint(Material::Hull);
        mesh.halves(|mesh, side| mesh.beam([0.08 * side, -0.14, 0.43], [0.08 * side, 0.4, 0.43], 0.034, 0.03));
        mesh.paint(Material::Glow);
        mesh.beam([0.0, -0.1, 0.43], [0.0, 0.36, 0.43], 0.034, 0.018);
        mesh.paint(Material::Metal);
        mesh.bevel([-0.13, -0.26, 0.24], [0.13, -0.1, 0.48], 0.04);
        mesh.block([-0.12, 0.3, 0.26], [0.12, 0.35, 0.47]);
    });
}

pub fn heavy_walker_legs(mesh: &mut MeshBuilder) {
    mesh.breakers_legs(0.27, 0.058, 0.16, -0.05);
}

pub fn heavy_walker(mesh: &mut MeshBuilder) {
    // Two gun shoulders on an open yoke, the core hung between them.
    mesh.breakers_core([0.0, 0.12], [-0.16, 0.14], 0.12, 3);
    mesh.paint(Material::Metal);
    for z in [-0.06_f32, 0.28] {
        mesh.beam([-0.24, -0.02, z], [0.24, -0.02, z], 0.04, 0.03);
    }
    mesh.beam([-0.24, -0.17, 0.0], [0.24, -0.17, 0.24], 0.02, 0.02);
    mesh.beam([0.24, -0.17, 0.0], [-0.24, -0.17, 0.24], 0.02, 0.02);
    mesh.halves(|mesh, side| {
        mesh.paint(Material::Hull);
        mesh.half(side, &[[0.19, -0.24], [0.36, -0.3], [0.46, -0.12], [0.4, 0.1], [0.22, 0.24], [0.19, 0.24]], [-0.04, 0.3], [0.8, 0.9]);
        mesh.paint(Material::Trim);
        mesh.half(side, &[[0.24, -0.18], [0.35, -0.22], [0.42, -0.1], [0.36, 0.05], [0.24, 0.13]], [0.29, 0.32], [1.0, 0.92]);
        mesh.breakers_rails([0.31 * side, 0.02, 0.1], [0.31 * side, 0.5, 0.1], 0.05, 0.024);
    });
}

pub fn shear_legs(mesh: &mut MeshBuilder) {
    mesh.breakers_legs(0.2, 0.04, 0.24, -0.03);
}

pub fn shear(mesh: &mut MeshBuilder) {
    // The whole body is the gun: two blades that run out to a point each, with the charge
    // lit between them, on a waist narrow enough to see the core through from the side.
    mesh.breakers_core([0.0, 0.12], [-0.3, 0.02], 0.075, 3);
    mesh.paint(Material::Metal);
    mesh.beam([-0.18, -0.02, 0.0], [0.18, -0.02, 0.0], 0.04, 0.03);
    mesh.beam([-0.16, -0.22, 0.1], [0.16, -0.22, 0.1], 0.03, 0.03);
    mesh.beam([-0.13, 0.12, 0.12], [0.13, 0.12, 0.12], 0.025, 0.03);
    mesh.halves(|mesh, side| {
        // A blade, its back edge straight and its outer edge curving in to the point.
        mesh.paint(Material::Hull);
        mesh.half(side, &[[0.09, -0.28], [0.17, -0.3], [0.27, -0.06], [0.24, 0.16], [0.1, 0.5], [0.09, 0.5]], [0.05, 0.19], [0.92, 0.86]);
        mesh.paint(Material::Trim);
        mesh.half(side, &[[0.115, -0.16], [0.17, -0.18], [0.235, -0.04], [0.21, 0.13], [0.115, 0.34]], [0.18, 0.205], [1.0, 0.92]);
        // A fin swept up and back off each hip, with its drive burning behind it.
        mesh.paint(Material::Hull);
        let fin = |x: f32| [Vec3::new((x + 0.15) * side, -0.12, 0.17), Vec3::new((x + 0.17) * side, -0.3, 0.13), Vec3::new((x + 0.28) * side, -0.5, 0.38), Vec3::new((x + 0.26) * side, -0.38, 0.38)];
        mesh.cuboid(fin(0.0), fin(0.03));
        mesh.paint(Material::Metal);
        mesh.beam([0.13 * side, -0.4, 0.1], [0.13 * side, -0.24, 0.12], 0.05, 0.05);
        mesh.paint(Material::Glow);
        mesh.beam([0.13 * side, -0.415, 0.098], [0.13 * side, -0.39, 0.1], 0.034, 0.034);
    });
    mesh.breakers_rails([0.0, -0.02, 0.21], [0.0, 0.495, 0.17], 0.055, 0.022);
}

pub fn commander(mesh: &mut MeshBuilder) {
    // Low and long on four legs: two forward-swept halves over an open core, a blade standing
    // on each, and one great rail gun down the gap between them.
    mesh.breakers_core([0.0, 0.13], [-0.27, 0.16], 0.1, 3);
    mesh.paint(Material::Metal);
    mesh.beam([-0.22, -0.16, 0.05], [0.22, -0.16, 0.05], 0.05, 0.03);
    mesh.beam([-0.2, 0.06, 0.05], [0.2, 0.06, 0.05], 0.05, 0.03);
    mesh.halves(|mesh, side| {
        mesh.paint(Material::Hull);
        mesh.half(side, &[[0.1, -0.31], [0.22, -0.37], [0.32, -0.13], [0.27, 0.13], [0.1, 0.1]], [0.02, 0.22], [0.78, 1.0]);
        mesh.half(side, &[[0.09, 0.08], [0.27, 0.11], [0.2, 0.33], [0.1, 0.48], [0.07, 0.48]], [0.04, 0.17], [0.85, 0.9]);
        mesh.paint(Material::Trim);
        mesh.half(side, &[[0.12, -0.29], [0.215, -0.34], [0.305, -0.12], [0.25, 0.1], [0.12, 0.08]], [0.215, 0.24], [1.0, 0.96]);
        mesh.half(side, &[[0.11, 0.12], [0.235, 0.14], [0.18, 0.31], [0.11, 0.42]], [0.165, 0.185], [1.0, 0.94]);
        // The blades lean out and back, a V from ahead.
        let blade = [[0.13_f32, -0.32_f32], [0.18, -0.34], [0.2, -0.06], [0.15, 0.02]];
        mesh.cuboid(blade.map(|[x, y]| Vec3::new(x * side, y, 0.24)), [[0.25_f32, -0.44_f32], [0.27, -0.45], [0.275, -0.31], [0.255, -0.28]].map(|[x, y]| Vec3::new(x * side, y, 0.47)));
        // Lit along the inside of each prong, and a drive bell behind.
        mesh.paint(Material::Glow);
        mesh.beam([0.075 * side, 0.18, 0.11], [0.072 * side, 0.46, 0.11], 0.01, 0.022);
        mesh.block([0.16 * side - 0.045, -0.375, 0.06], [0.16 * side + 0.045, -0.35, 0.17]);
    });
    mesh.breakers_rails([0.0, -0.1, 0.33], [0.0, 0.5, 0.33], 0.055, 0.026);
    mesh.paint(Material::Metal);
    mesh.beam([0.0, -0.1, 0.2], [0.0, -0.1, 0.32], 0.06, 0.06);
    // Its left arm, forked, out to the build emitter.
    mesh.paint(Material::Hull);
    mesh.beam([-0.28, -0.04, 0.12], [-0.38, 0.06, 0.1], 0.035, 0.035);
    for x in [-0.42_f32, -0.34] {
        mesh.beam([x, 0.02, 0.1], [x, 0.31, 0.1], 0.02, 0.042);
    }
    mesh.paint(Material::Glow);
    mesh.moving(motion::PULSE, [-0.38, 0.36, 0.1], |mesh| mesh.body(-0.38, &[[0.12, 0.018, 0.018, 0.1], [0.3, 0.03, 0.03, 0.1], [0.4, 0.012, 0.012, 0.1]], 6));
}

pub fn commander_legs(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, 0.0], [-0.14, 0.03], [0.13, 0.17], 8);
    mesh.breakers_four_legs([0.12, 0.1, -0.05], [0.34, 0.31, 0.02], [0.4, 0.38], 0.055);
}

pub fn field_rig(mesh: &mut MeshBuilder) {
    // A small split body slung high between four stilts, where the commander is low and
    // broad: a jointed tool arm on its left, a thin gun on its right, a forked mast behind.
    mesh.breakers_core([0.0, 0.22], [-0.16, 0.12], 0.06, 2);
    mesh.paint(Material::Metal);
    mesh.beam([-0.12, 0.0, 0.17], [0.12, 0.0, 0.17], 0.04, 0.025);
    mesh.halves(|mesh, side| {
        mesh.paint(Material::Trim);
        mesh.half(side, &[[0.06, -0.19], [0.12, -0.21], [0.17, -0.02], [0.12, 0.13], [0.06, 0.2]], [0.12, 0.33], [0.8, 0.92]);
        mesh.paint(Material::Hull);
        mesh.half(side, &[[0.045, 0.1], [0.12, 0.1], [0.07, 0.27], [0.045, 0.3]], [0.15, 0.25], [0.9, 0.8]);
        mesh.paint(Material::Metal);
        mesh.beam([0.05 * side, -0.16, 0.3], [0.13 * side, -0.32, 0.475], 0.015, 0.015);
    });
    mesh.paint(Material::Hull);
    mesh.beam([-0.14, 0.0, 0.28], [-0.2, 0.17, 0.42], 0.024, 0.028);
    mesh.paint(Material::Metal);
    mesh.beam([-0.225, 0.17, 0.42], [-0.175, 0.17, 0.42], 0.034, 0.034);
    mesh.beam([-0.2, 0.17, 0.42], [-0.2, 0.36, 0.2], 0.02, 0.024);
    mesh.paint(Material::Glow);
    mesh.moving(motion::PULSE, [-0.2, 0.38, 0.17], |mesh| mesh.beam([-0.2, 0.35, 0.21], [-0.2, 0.42, 0.13], 0.024, 0.024));
    mesh.breakers_rails([0.2, -0.04, 0.24], [0.2, 0.5, 0.24], 0.034, 0.015);
    mesh.paint(Material::Hull);
    mesh.beam([0.12, 0.0, 0.2], [0.2, 0.0, 0.22], 0.03, 0.03);
}

pub fn field_rig_legs(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, 0.0], [0.04, 0.14], [0.06, 0.09], 8);
    mesh.breakers_four_legs([0.06, 0.06, 0.09], [0.27, 0.27, 0.24], [0.38, 0.38], 0.03);
}

pub fn pintle_gun(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, 0.0], [0.0, 0.1], [0.17, 0.14], 8);
    mesh.halves(|mesh, side| {
        mesh.paint(Material::Hull);
        mesh.half(side, &[[0.07, -0.16], [0.14, -0.18], [0.2, -0.02], [0.14, 0.12], [0.07, 0.16]], [0.06, 0.2], [1.0, 0.85]);
        mesh.paint(Material::Trim);
        mesh.half(side, &[[0.085, -0.12], [0.14, -0.13], [0.175, -0.02], [0.13, 0.08], [0.085, 0.11]], [0.19, 0.215], [1.0, 0.95]);
    });
    mesh.breakers_rails([0.0, -0.04, 0.12], [0.0, 0.49, 0.12], 0.05, 0.022);
}

/// A great armored hovercraft: two half hulls closed on one plated ram of a bow, on a skirt over
/// plates of light, with its drive core lit in the trench between them from the stern to the
/// bridge, which stands astride it. Four engines burn astern under two tall, swept fins.
pub fn courser(mesh: &mut MeshBuilder) {
    mesh.breakers_core([0.0, -0.17], [-0.44, 0.02], 0.085, 6);
    // The seam down the bow, lit, where the halves close.
    mesh.paint(Material::Glow);
    mesh.block([-0.012, 0.0, -0.38], [0.012, 0.46, -0.262]);
    mesh.paint(Material::Metal);
    mesh.block([-0.09, -0.46, -0.44], [0.09, 0.3, -0.26]);
    mesh.halves(|mesh, side| {
        let at = |out: f32, y: f32, z: f32| Vec3::new(side * out, y, z);
        // The plates of light it rides on, and the skirt over them.
        mesh.paint(Material::Glow);
        for y in [-0.4_f32, -0.24, -0.08, 0.08] {
            mesh.half(side, &[[0.12, y - 0.055], [0.4, y - 0.07], [0.4, y + 0.045], [0.12, y + 0.06]], [-0.5, -0.475], [1.0, 1.0]);
        }
        mesh.paint(Material::Metal);
        mesh.half(side, &[[0.02, -0.46], [0.38, -0.47], [0.455, -0.36], [0.43, 0.1], [0.2, 0.42], [0.02, 0.45]], [-0.475, -0.375], [1.0, 0.97]);
        // The hull: a broad slab a side, raked in to one bow.
        mesh.paint(Material::Hull);
        mesh.half(side, &[[0.018, -0.47], [0.4, -0.48], [0.48, -0.36], [0.45, 0.12], [0.21, 0.46], [0.018, 0.497]], [-0.385, -0.33], [0.97, 1.0]);
        mesh.half(side, &[[0.018, 0.0], [0.4, 0.0], [0.435, 0.11], [0.2, 0.44], [0.018, 0.47]], [-0.33, -0.27], [1.0, 0.9]);
        mesh.half(side, &[[0.095, -0.46], [0.38, -0.47], [0.46, -0.35], [0.435, 0.03], [0.095, 0.03]], [-0.33, -0.25], [1.0, 0.93]);
        // The ram: a thick plate folded over the nose on each side of the seam.
        mesh.cuboid([at(0.018, 0.33, -0.3), at(0.22, 0.31, -0.3), at(0.15, 0.465, -0.34), at(0.018, 0.495, -0.34)], [at(0.018, 0.3, -0.225), at(0.17, 0.28, -0.225), at(0.13, 0.36, -0.245), at(0.018, 0.38, -0.245)]);
        mesh.paint(Material::Trim);
        mesh.cuboid([at(0.05, 0.385, -0.262), at(0.115, 0.37, -0.262), at(0.108, 0.45, -0.316), at(0.05, 0.468, -0.316)], [at(0.05, 0.387, -0.238), at(0.115, 0.372, -0.238), at(0.108, 0.456, -0.302), at(0.05, 0.474, -0.302)]);
        // Plates of the team's color down the shoulders, hung over the hull's edge.
        for [from, to, out, ahead] in [[-0.34_f32, -0.2_f32, 0.468_f32, 0.462_f32], [-0.18, -0.04, 0.461, 0.454], [-0.02, 0.1, 0.453, 0.446]] {
            mesh.cuboid(
                [at(out - 0.02, from, -0.4), at(out + 0.022, from, -0.4), at(ahead + 0.022, to, -0.4), at(ahead - 0.02, to, -0.4)],
                [at(out - 0.05, from, -0.262), at(out - 0.022, from, -0.262), at(ahead - 0.022, to, -0.262), at(ahead - 0.05, to, -0.262)],
            );
        }
        mesh.cuboid([at(0.41, 0.135, -0.34), at(0.45, 0.135, -0.34), at(0.255, 0.405, -0.34), at(0.225, 0.39, -0.34)], [at(0.36, 0.13, -0.262), at(0.395, 0.13, -0.262), at(0.225, 0.37, -0.262), at(0.2, 0.355, -0.262)]);
        // The upper works along each side of the trench, stepped down fore and aft.
        mesh.paint(Material::Hull);
        mesh.half(side, &[[0.095, -0.43], [0.31, -0.45], [0.375, -0.33], [0.355, -0.06], [0.23, 0.13], [0.095, 0.13]], [-0.255, -0.165], [1.0, 0.88]);
        mesh.half(side, &[[0.1, -0.4], [0.24, -0.42], [0.285, -0.33], [0.27, -0.17], [0.1, -0.15]], [-0.17, -0.1], [1.0, 0.86]);
        mesh.paint(Material::Trim);
        mesh.half(side, &[[0.115, -0.385], [0.225, -0.4], [0.262, -0.325], [0.25, -0.175], [0.115, -0.165]], [-0.105, -0.09], [1.0, 0.95]);
        // The barbette its flank gun stands on.
        mesh.paint(Material::Metal);
        mesh.frustum([0.26 * side, -0.05], [-0.18, -0.145], [0.088, 0.078], 10);
        // The team's color across the foredeck, either side of the bow gun.
        mesh.paint(Material::Trim);
        mesh.half(side, &[[0.13, 0.15], [0.27, 0.15], [0.19, 0.27], [0.13, 0.27]], [-0.272, -0.258], [1.0, 0.96]);
        // The bridge's leg on this side, and its half of the bridge, leaning out over the bow.
        mesh.paint(Material::Hull);
        mesh.cuboid([at(0.095, -0.12, -0.17), at(0.17, -0.12, -0.17), at(0.17, 0.05, -0.17), at(0.095, 0.05, -0.17)], [at(0.05, -0.1, -0.02), at(0.11, -0.1, -0.02), at(0.1, 0.05, -0.02), at(0.05, 0.05, -0.02)]);
        mesh.half(side, &[[0.012, -0.13], [0.12, -0.13], [0.145, -0.05], [0.09, 0.08], [0.012, 0.11]], [-0.025, 0.02], [0.92, 1.0]);
        mesh.paint(Material::Glass);
        mesh.half(side, &[[0.012, -0.12], [0.112, -0.12], [0.136, -0.05], [0.084, 0.074], [0.012, 0.102]], [0.02, 0.042], [1.0, 0.97]);
        mesh.paint(Material::Hull);
        mesh.half(side, &[[0.012, -0.14], [0.12, -0.14], [0.145, -0.05], [0.09, 0.085], [0.012, 0.115]], [0.042, 0.075], [1.0, 0.72]);
        mesh.paint(Material::Trim);
        mesh.half(side, &[[0.03, -0.095], [0.085, -0.095], [0.1, -0.045], [0.065, 0.03], [0.03, 0.045]], [0.07, 0.083], [1.0, 0.94]);
        // Two great engines astern, one over the other's shoulder, burning.
        for [x, z, wide] in [[0.17_f32, -0.2_f32, 0.062_f32], [0.32, -0.27, 0.056]] {
            mesh.paint(Material::Metal);
            mesh.body(x * side, &[[-0.488, wide * 0.86, wide * 0.86, z], [-0.44, wide, wide, z], [-0.34, wide * 0.94, wide * 0.94, z]], 8);
            mesh.paint(Material::Glow);
            mesh.body(x * side, &[[-0.497, wide * 0.6, wide * 0.6, z], [-0.486, wide * 0.7, wide * 0.7, z]], 8);
        }
        // A tall fin swept back over each stern, its upper half in the team's color.
        mesh.paint(Material::Hull);
        mesh.cuboid([at(0.3, -0.2, -0.19), at(0.335, -0.2, -0.19), at(0.335, -0.42, -0.19), at(0.3, -0.42, -0.19)], [at(0.36, -0.36, 0.05), at(0.378, -0.36, 0.05), at(0.378, -0.475, 0.05), at(0.36, -0.475, 0.05)]);
        mesh.paint(Material::Trim);
        mesh.cuboid([at(0.36, -0.36, 0.05), at(0.38, -0.36, 0.05), at(0.38, -0.478, 0.05), at(0.36, -0.478, 0.05)], [at(0.4, -0.455, 0.2), at(0.41, -0.455, 0.2), at(0.41, -0.499, 0.2), at(0.4, -0.499, 0.2)]);
    });
    // Arches over the core, from side to side.
    mesh.paint(Material::Metal);
    for y in [-0.36_f32, -0.22] {
        mesh.beam([-0.12, y, -0.09], [0.12, y, -0.09], 0.016, 0.014);
    }
    // The bow gun's barbette, astride the seam.
    mesh.frustum([0.0, 0.22], [-0.28, -0.215], [0.1, 0.088], 10);
    mesh.detail(|mesh| {
        mesh.halves(|mesh, side| {
            // Vents over the engines, hatches, and conduits from the core out to the guns.
            mesh.paint(Material::Panel);
            for y in [-0.3_f32, -0.26, -0.22] {
                mesh.block([side * 0.316 - 0.024, y - 0.012, -0.168], [side * 0.316 + 0.024, y + 0.012, -0.158]);
            }
            mesh.block([side * 0.13 - 0.02, 0.06, -0.168], [side * 0.13 + 0.02, 0.1, -0.157]);
            mesh.paint(Material::Metal);
            mesh.rod([side * 0.06, -0.02, -0.12], [side * 0.2, -0.05, -0.155], 0.01);
            mesh.rod([side * 0.12, 0.13, -0.24], [side * 0.05, 0.17, -0.245], 0.009);
            // Rails along the deck, aerials on the bridge, and a rangefinder's eye at its corner.
            for y in [-0.42_f32, -0.12, 0.04] {
                mesh.rod([side * 0.4, y, -0.255], [side * 0.4, y, -0.215], 0.004);
            }
            mesh.rod([side * 0.4, -0.42, -0.216], [side * 0.4, 0.04, -0.216], 0.004);
            mesh.rod([side * 0.05, -0.1, 0.07], [side * 0.06, -0.13, 0.22], 0.004);
            mesh.bevel([side * 0.15 - 0.018, -0.07, 0.0], [side * 0.15 + 0.018, -0.02, 0.032], 0.006);
            mesh.paint(Material::Glass);
            mesh.block([side * 0.15 - 0.011, -0.02, 0.006], [side * 0.15 + 0.011, -0.015, 0.024]);
            // Lamps in the bow, and lights down the hull's side.
            mesh.paint(Material::Glow);
            mesh.block([side * 0.17 - 0.016, 0.445, -0.366], [side * 0.17 + 0.016, 0.475, -0.35]);
            for y in [-0.42_f32, 0.13] {
                mesh.block([side * 0.448 - 0.012, y - 0.02, -0.36], [side * 0.448 + 0.012, y + 0.02, -0.348]);
            }
        });
    });
}

/// One of the Courser's four guns: a squat house about a drum of a breech, and two short, wide
/// rails with a great charge between them, for a shell that bursts.
pub fn courser_gun(mesh: &mut MeshBuilder) {
    mesh.breakers_gun_house(0.056, 0.108, [0.0, 0.098]);
    mesh.paint(Material::Metal);
    mesh.body(0.0, &[[-0.085, 0.04, 0.036, 0.055], [-0.07, 0.054, 0.046, 0.055], [0.02, 0.054, 0.046, 0.055]], 10);
    mesh.paint(Material::Glow);
    mesh.body(0.0, &[[-0.095, 0.022, 0.02, 0.055], [-0.08, 0.03, 0.028, 0.055]], 8);
    let (back, muzzle) = ([0.0, 0.0, 0.058], [0.0, 0.2, 0.078]);
    let along = |t: f32, x: f32, up: f32| [x, muzzle[1] * t, back[2] + (muzzle[2] - back[2]) * t + up];
    mesh.moving(motion::RECOIL, back, |mesh| {
        for side in [-1.0_f32, 1.0] {
            mesh.paint(Material::Hull);
            mesh.beam(along(0.0, 0.04 * side, 0.0), along(0.7, 0.043 * side, 0.0), 0.014, 0.027);
            mesh.beam(along(0.66, 0.045 * side, 0.0), along(1.0, 0.049 * side, 0.0), 0.017, 0.034);
            mesh.paint(Material::Trim);
            mesh.beam(along(0.12, 0.055 * side, 0.0), along(0.58, 0.058 * side, 0.0), 0.003, 0.017);
            mesh.beam(along(0.06, 0.041 * side, 0.029), along(0.62, 0.043 * side, 0.029), 0.013, 0.003);
        }
        mesh.paint(Material::Glow);
        mesh.beam(along(0.05, 0.0, 0.0), along(0.86, 0.0, 0.0), 0.021, 0.019);
        mesh.paint(Material::Metal);
        for t in [0.3_f32, 0.62, 0.9] {
            for up in [-0.029_f32, 0.029] {
                mesh.beam(along(t, -0.054, up), along(t, 0.054, up), 0.008, 0.006);
            }
        }
    });
    mesh.flash([0.0, 0.212, 0.079], 0.05);
}

/// The Breakers' T4 bot (the design owner's ask, 2026-12-30): a chest of two tall halves raked forward,
/// parted down the front on the drive core that stands lit from its waist to its head, under a
/// split helm. Four engines and two swept fins on its back; a pauldron over each gun arm.
pub fn cleaver(mesh: &mut MeshBuilder) {
    let q = |side: f32, pts: [[f32; 3]; 4]| pts.map(|[x, y, z]| Vec3::new(x * side, y, z));
    // The waist it turns on, and the drive core standing open between its halves.
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, -0.02], [-0.09, 0.0], [0.13, 0.17], 12);
    mesh.frustum([0.0, -0.02], [0.0, 0.05], [0.17, 0.1], 12);
    mesh.paint(Material::Glow);
    mesh.frustum([0.0, -0.02], [0.05, 0.42], [0.062, 0.062], 12);
    mesh.paint(Material::Metal);
    for z in [0.09_f32, 0.17, 0.25, 0.33, 0.41] {
        mesh.frustum([0.0, -0.02], [z - 0.013, z + 0.013], [0.085, 0.085], 12);
    }
    // Yokes that hold the halves together about it.
    for [y, z] in [[-0.13_f32, 0.1_f32], [-0.15, 0.3], [0.1, 0.08]] {
        mesh.beam([-0.2, y, z], [0.2, y, z], 0.022, 0.026);
    }
    mesh.beam([-0.19, -0.17, 0.08], [0.19, -0.17, 0.32], 0.012, 0.012);
    mesh.beam([0.19, -0.17, 0.08], [-0.19, -0.17, 0.32], 0.012, 0.012);
    mesh.halves(|mesh, side| {
        // Its half of the chest: a tall slab raked forward, plated in steps.
        mesh.paint(Material::Hull);
        mesh.cuboid(q(side, [[0.1, -0.15, 0.03], [0.21, -0.17, 0.03], [0.2, 0.1, 0.03], [0.1, 0.16, 0.03]]), q(side, [[0.1, -0.2, 0.26], [0.27, -0.21, 0.26], [0.25, 0.14, 0.26], [0.1, 0.24, 0.26]]));
        mesh.cuboid(q(side, [[0.1, -0.2, 0.26], [0.27, -0.21, 0.26], [0.25, 0.14, 0.26], [0.1, 0.24, 0.26]]), q(side, [[0.1, -0.17, 0.4], [0.22, -0.18, 0.4], [0.2, 0.06, 0.4], [0.1, 0.12, 0.4]]));
        // The lit seam down the inside of each half's prow.
        mesh.paint(Material::Glow);
        mesh.beam([0.09 * side, 0.155, 0.06], [0.09 * side, 0.225, 0.25], 0.008, 0.012);
        mesh.beam([0.09 * side, 0.225, 0.27], [0.09 * side, 0.12, 0.385], 0.008, 0.012);
        // Plates of the team's color over the brow and the breast.
        mesh.paint(Material::Trim);
        mesh.cuboid(q(side, [[0.115, 0.215, 0.275], [0.225, 0.13, 0.275], [0.19, 0.065, 0.392], [0.115, 0.108, 0.392]]), q(side, [[0.115, 0.237, 0.285], [0.235, 0.15, 0.285], [0.198, 0.082, 0.406], [0.115, 0.126, 0.406]]));
        mesh.cuboid(q(side, [[0.12, -0.16, 0.398], [0.21, -0.165, 0.398], [0.19, 0.035, 0.398], [0.12, 0.08, 0.398]]), q(side, [[0.125, -0.15, 0.414], [0.2, -0.155, 0.414], [0.18, 0.025, 0.414], [0.125, 0.065, 0.414]]));
        // The head's half: a slit of glass under a raked blade.
        mesh.paint(Material::Metal);
        mesh.cuboid(q(side, [[0.015, 0.0, 0.4], [0.085, -0.02, 0.4], [0.075, 0.13, 0.4], [0.015, 0.17, 0.4]]), q(side, [[0.015, -0.01, 0.45], [0.075, -0.03, 0.45], [0.068, 0.12, 0.45], [0.015, 0.155, 0.45]]));
        mesh.paint(Material::Glow);
        mesh.beam([0.018 * side, 0.166, 0.43], [0.07 * side, 0.128, 0.43], 0.006, 0.009);
        mesh.paint(Material::Hull);
        mesh.cuboid(q(side, [[0.012, -0.05, 0.45], [0.085, -0.07, 0.45], [0.078, 0.13, 0.45], [0.012, 0.18, 0.45]]), q(side, [[0.012, -0.12, 0.5], [0.05, -0.13, 0.5], [0.045, 0.04, 0.5], [0.012, 0.07, 0.5]]));
        // The shoulder: a bearing, and a great pauldron leaning out over the gun.
        mesh.paint(Material::Metal);
        mesh.beam([0.24 * side, -0.02, 0.24], [0.37 * side, -0.02, 0.24], 0.062, 0.062);
        mesh.paint(Material::Hull);
        mesh.cuboid(q(side, [[0.27, -0.24, 0.31], [0.47, -0.2, 0.25], [0.46, 0.14, 0.25], [0.28, 0.2, 0.31]]), q(side, [[0.29, -0.2, 0.4], [0.42, -0.17, 0.355], [0.41, 0.07, 0.355], [0.3, 0.12, 0.4]]));
        mesh.paint(Material::Trim);
        mesh.cuboid(q(side, [[0.293, -0.193, 0.39], [0.417, -0.165, 0.348], [0.407, 0.065, 0.348], [0.303, 0.113, 0.39]]), q(side, [[0.3, -0.18, 0.412], [0.41, -0.153, 0.372], [0.4, 0.055, 0.372], [0.31, 0.1, 0.412]]));
        // The engines on its back, and a swept fin over each.
        mesh.paint(Material::Metal);
        for [x, z, r] in [[0.15_f32, 0.27_f32, 0.052_f32], [0.17, 0.14, 0.045]] {
            mesh.body(x * side, &[[-0.33, r * 0.85, r * 0.85, z], [-0.29, r, r, z], [-0.17, r, r, z]], 10);
            mesh.paint(Material::Glow);
            mesh.body(x * side, &[[-0.337, r * 0.55, r * 0.55, z], [-0.328, r * 0.7, r * 0.7, z]], 10);
            mesh.paint(Material::Metal);
        }
        mesh.paint(Material::Hull);
        mesh.cuboid(q(side, [[0.18, -0.18, 0.36], [0.21, -0.18, 0.36], [0.21, -0.06, 0.4], [0.18, -0.06, 0.4]]), q(side, [[0.27, -0.42, 0.6], [0.285, -0.42, 0.6], [0.285, -0.35, 0.62], [0.27, -0.35, 0.62]]));
        mesh.paint(Material::Trim);
        mesh.cuboid(q(side, [[0.235, -0.31, 0.5], [0.26, -0.31, 0.5], [0.26, -0.21, 0.53], [0.235, -0.21, 0.53]]), q(side, [[0.268, -0.425, 0.605], [0.29, -0.425, 0.605], [0.29, -0.345, 0.625], [0.268, -0.345, 0.625]]));
    });
    mesh.detail(|mesh| {
        mesh.halves(|mesh, side| {
            // Conduits from the core out to each gun, louvers down the ribs, grab rails, and lamps.
            mesh.paint(Material::Metal);
            mesh.rod([0.07 * side, -0.02, 0.33], [0.25 * side, -0.05, 0.27], 0.013);
            mesh.rod([0.07 * side, -0.05, 0.13], [0.25 * side, -0.08, 0.2], 0.011);
            mesh.rod([0.2 * side, -0.215, 0.2], [0.2 * side, -0.215, 0.36], 0.009);
            mesh.paint(Material::Panel);
            for z in [0.09_f32, 0.12, 0.15, 0.18] {
                mesh.block([side * 0.228 - 0.012, -0.12, z - 0.007], [side * 0.228 + 0.012, 0.03, z + 0.007]);
            }
            for y in [-0.12_f32, -0.09, -0.06] {
                mesh.block([side * 0.165 - 0.026, y - 0.008, 0.408], [side * 0.165 + 0.026, y + 0.008, 0.42]);
            }
            mesh.paint(Material::Glass);
            mesh.block([side * 0.16 - 0.022, 0.176, 0.17], [side * 0.16 + 0.022, 0.196, 0.195]);
            mesh.paint(Material::Glow);
            mesh.block([side * 0.455 - 0.008, 0.02, 0.27], [side * 0.455 + 0.008, 0.08, 0.284]);
            mesh.paint(Material::Metal);
            mesh.rod([side * 0.05, -0.1, 0.48], [side * 0.07, -0.17, 0.66], 0.004);
        });
    });
}

/// Its legs, bent back at the knee as every Breakers' walker's are, plated down the thigh and shin.
pub fn cleaver_legs(mesh: &mut MeshBuilder) {
    // The hips, and a great leg a side, bent back at the knee, plated down the thigh and shin.
    mesh.paint(Material::Metal);
    mesh.beam([-0.22, 0.0, -0.09], [0.22, 0.0, -0.09], 0.07, 0.05);
    mesh.paint(Material::Hull);
    mesh.bevel([-0.11, -0.11, -0.15], [0.11, 0.11, -0.05], 0.03);
    mesh.halves(|mesh, side| {
        let hip = [0.22 * side, 0.0, -0.08];
        let (knee, ankle) = ([0.31 * side, -0.13, -0.26], [0.33 * side, 0.03, -0.45]);
        mesh.moving(motion::SWING, hip, |mesh| {
            mesh.paint(Material::Metal);
            mesh.bevel([hip[0] - 0.062, -0.07, hip[2] - 0.07], [hip[0] + 0.062, 0.07, hip[2] + 0.07], 0.03);
            mesh.beam(hip, knee, 0.045, 0.05);
            mesh.beam(knee, ankle, 0.036, 0.04);
            mesh.rod([0.28 * side, -0.02, -0.14], [0.33 * side, -0.02, -0.41], 0.014);
            mesh.paint(Material::Hull);
            mesh.beam([0.235 * side, 0.035, -0.075], [0.3 * side, -0.085, -0.225], 0.07, 0.062);
            mesh.beam([0.315 * side, -0.1, -0.3], [0.33 * side, 0.01, -0.42], 0.055, 0.052);
            mesh.paint(Material::Trim);
            mesh.beam([0.315 * side, 0.03, -0.09], [0.375 * side, -0.07, -0.21], 0.01, 0.04);
            mesh.beam([0.375 * side, -0.095, -0.31], [0.388 * side, -0.02, -0.4], 0.008, 0.032);
            mesh.paint(Material::Glow);
            mesh.beam([knee[0] - 0.066, knee[1], knee[2]], [knee[0] + 0.066, knee[1], knee[2]], 0.026, 0.026);
            mesh.paint(Material::Metal);
            mesh.bevel([ankle[0] - 0.04, ankle[1] - 0.045, ankle[2] - 0.035], [ankle[0] + 0.04, ankle[1] + 0.045, ankle[2] + 0.035], 0.018);
            mesh.paint(Material::Hull);
            for toe in [-1.0_f32, 1.0] {
                mesh.beam([ankle[0] + toe * 0.03, -0.01, -0.478], [ankle[0] + toe * 0.07, 0.17, -0.487], 0.034, 0.012);
            }
            mesh.beam([ankle[0], 0.0, -0.478], [ankle[0], -0.1, -0.486], 0.03, 0.014);
        });
    });
}

/// One of its arms, about the bearing in its shoulder: a rail gun as long as its leg.
pub fn cleaver_gun(mesh: &mut MeshBuilder) {
    // The breech behind the shoulder's bearing, its charge lit at its back.
    mesh.paint(Material::Metal);
    mesh.bevel([-0.075, -0.22, -0.08], [0.075, 0.07, 0.08], 0.025);
    mesh.paint(Material::Hull);
    mesh.bevel([-0.092, -0.18, -0.06], [0.092, 0.0, 0.06], 0.025);
    // A plate of the team's color over the breech.
    mesh.paint(Material::Trim);
    mesh.bevel([-0.07, -0.165, 0.055], [0.07, -0.01, 0.072], 0.012);
    mesh.paint(Material::Glow);
    mesh.body(0.0, &[[-0.28, 0.035, 0.035, 0.0], [-0.24, 0.05, 0.05, 0.0], [-0.215, 0.05, 0.05, 0.0]], 8);
    for x in [-0.094_f32, 0.094] {
        mesh.block([x - 0.004, -0.15, -0.012], [x + 0.004, -0.03, 0.012]);
    }
    mesh.moving(motion::RECOIL, [0.0; 3], |mesh| {
        // Two rails as long as its leg, stepped down toward the muzzle, and shod there.
        mesh.paint(Material::Hull);
        for side in [-1.0_f32, 1.0] {
            mesh.beam([0.062 * side, 0.0, 0.0], [0.062 * side, 0.36, 0.0], 0.034, 0.05);
            mesh.beam([0.058 * side, 0.34, 0.0], [0.056 * side, 0.73, 0.0], 0.027, 0.038);
        }
        mesh.paint(Material::Trim);
        for side in [-1.0_f32, 1.0] {
            mesh.beam([0.099 * side, 0.1, 0.0], [0.099 * side, 0.3, 0.0], 0.005, 0.03);
            mesh.beam([0.063 * side, 0.02, 0.052], [0.063 * side, 0.35, 0.052], 0.027, 0.005);
        }
        // The charge between them, open to the muzzle.
        mesh.paint(Material::Glow);
        mesh.beam([0.0, 0.05, 0.0], [0.0, 0.7, 0.0], 0.019, 0.02);
        // Yokes over and under it, which leave the light between them to be seen from ahead.
        mesh.paint(Material::Metal);
        for (y, out, up) in [(0.12_f32, 0.104_f32, 0.054_f32), (0.24, 0.104, 0.054), (0.36, 0.1, 0.05), (0.48, 0.09, 0.043), (0.6, 0.09, 0.043), (0.71, 0.092, 0.045)] {
            for over in [-1.0_f32, 1.0] {
                mesh.beam([-out, y, up * over], [out, y, up * over], 0.017, 0.009);
                mesh.beam([out * over, y, -up], [out * over, y, up], 0.017, 0.008);
            }
        }
    });
    mesh.flash([0.0, 0.745, 0.0], 0.085);
    mesh.detail(|mesh| {
        mesh.moving(motion::RECOIL, [0.0; 3], |mesh| {
            mesh.paint(Material::Metal);
            mesh.rod([0.0, 0.0, 0.066], [0.0, 0.34, 0.066], 0.012);
            mesh.rod([0.0, 0.0, -0.066], [0.0, 0.34, -0.066], 0.012);
            mesh.paint(Material::Panel);
            for side in [-1.0_f32, 1.0] {
                for y in [0.42_f32, 0.54, 0.66] {
                    mesh.block([0.057 * side - 0.018, y - 0.02, 0.034], [0.057 * side + 0.018, y + 0.02, 0.043]);
                }
            }
        });
    });
}
