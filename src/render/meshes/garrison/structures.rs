//! Its buildings and defenses.

use super::super::*;

/// A starter workshop with a single jib crane at the side of its open yard.
pub fn factory(mesh: &mut MeshBuilder) {
    mesh.factory_floor();
    mesh.apron_bands(0.32);
    mesh.between_aprons(|mesh| {

        // Walls down the long sides, north and south, with the team's stripe along the top.
        for y in [-0.5_f32, 0.36] {
            mesh.paint(Material::Hull);
            mesh.bevel([-0.44, y, -0.44], [0.44, y + 0.14, -0.14], 0.03);
            mesh.paint(Material::Trim);
            mesh.block([-0.44, y, -0.14], [0.44, y + 0.14, -0.1]);
        }
        // The counterweight sits over the service wall. Its short jib reaches in from one side.
        mesh.paint(Material::Metal);
        mesh.frustum([0.14, 0.415], [-0.1, 0.18], [0.077, 0.055], 8);
        mesh.beam([0.14, 0.425, 0.08], [0.02, 0.15, 0.26], 0.023, 0.022);
        mesh.paint(Material::Trim);
        mesh.beam([0.16, 0.46, 0.20], [-0.025, 0.055, 0.28], 0.047, 0.045);
        mesh.paint(Material::Hull);
        mesh.bevel([0.065, 0.35, 0.12], [0.22, 0.495, 0.28], 0.027);
        mesh.paint(Material::Metal);
        mesh.block([-0.049, 0.041, 0.075], [0.005, 0.09, 0.26]);
        mesh.paint(Material::Glow);
        mesh.moving(motion::PULSE, [0.0; 3], |mesh| mesh.block([-0.049, 0.041, 0.045], [0.005, 0.09, 0.075]));
        // A smokestack at the west end of the north wall.
        mesh.paint(Material::Metal);
        mesh.frustum([-0.36, 0.43], [-0.1, 0.42], [0.05, 0.04], 6);
        mesh.detail(|mesh| {
            // Buttresses and doors along the walls, vents and lamps on them, a ladder up the stack, and
            // stores against the service wall.
            for (y, out) in [(-0.5_f32, -1.0_f32), (0.5, 1.0)] {
                let inner = y - out * 0.14;
                for x in [-0.3_f32, -0.1, 0.1, 0.3] {
                    mesh.paint(Material::Hull);
                    mesh.block([x - 0.025, inner.min(inner - out * 0.022), -0.44], [x + 0.025, inner.max(inner - out * 0.022), -0.16]);
                }
                mesh.paint(Material::Panel);
                for x in [-0.2_f32, 0.0, 0.2] {
                    mesh.block([x - 0.05, inner.min(inner - out * 0.008), -0.36], [x + 0.05, inner.max(inner - out * 0.008), -0.22]);
                }
                mesh.paint(Material::Metal);
                for x in [-0.25_f32, -0.17, 0.32] {
                    mesh.bevel([x - 0.03, y - out * 0.105 - 0.03, -0.1], [x + 0.03, y - out * 0.105 + 0.03, -0.055], 0.01);
                }
            }
            mesh.paint(Material::Panel);
            mesh.frustum([-0.36, 0.43], [0.34, 0.38], [0.049, 0.048], 6);
            mesh.frustum([-0.36, 0.43], [0.1, 0.13], [0.055, 0.054], 6);
            mesh.paint(Material::Metal);
            mesh.rod([-0.31, 0.43, -0.1], [-0.32, 0.43, 0.4], 0.007);
            mesh.rod([-0.3, 0.45, -0.06], [0.09, 0.45, -0.06], 0.014);
        });
    });
}

/// A pump rig over the deposit: a team-colored pad, a glowing well head, and a walking
/// beam on an A-frame that nods as it pumps.
pub fn extractor(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Hull);
    mesh.frustum([0.0, 0.0], [-0.5, -0.38], [0.5, 0.44], 6);
    mesh.paint(Material::Trim);
    mesh.frustum([0.0, 0.0], [-0.38, -0.35], [0.43, 0.41], 6);
    mesh.paint(Material::Glow);
    mesh.frustum([0.0, 0.24], [-0.35, -0.14], [0.08, 0.06], 6);
    mesh.paint(Material::Metal);
    for x in [-0.14_f32, 0.14] {
        for y in [-0.16_f32, 0.06] {
            mesh.beam([x, y, -0.35], [x * 0.15, -0.05, 0.2], 0.018, 0.018);
        }
    }
    mesh.moving(motion::SWING, [0.01, -0.05, 0.22], |mesh| {
        mesh.paint(Material::Trim);
        mesh.block([-0.05, -0.38, 0.18], [0.05, 0.28, 0.26]);
        mesh.block([-0.06, 0.22, 0.02], [0.06, 0.32, 0.28]);
        mesh.paint(Material::Metal);
        mesh.block([-0.09, -0.44, 0.04], [0.09, -0.32, 0.2]);
    });
}

/// A generator hall with a glowing window, and a cooling tower beside it, pinched at the
/// waist, with the team's band round its top.
pub fn generator(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Hull);
    mesh.bevel([-0.5, -0.5, -0.5], [0.5, 0.5, -0.42], 0.02);
    mesh.bevel([-0.46, -0.4, -0.42], [-0.06, 0.3, -0.02], 0.03);
    mesh.paint(Material::Trim);
    mesh.block([-0.47, -0.41, -0.02], [-0.05, 0.31, 0.03]);
    mesh.paint(Material::Glow);
    mesh.block([-0.4, 0.3, -0.3], [-0.12, 0.31, -0.2]);
    mesh.paint(Material::Metal);
    mesh.beam([-0.06, -0.05, -0.2], [0.04, -0.05, -0.2], 0.04, 0.04);
    mesh.paint(Material::Hull);
    mesh.frustum([0.24, 0.0], [-0.42, 0.22], [0.25, 0.16], 10);
    mesh.frustum([0.24, 0.0], [0.22, 0.46], [0.16, 0.2], 10);
    mesh.paint(Material::Trim);
    mesh.frustum([0.24, 0.0], [0.3, 0.4], [0.185, 0.205], 10);
    mesh.paint(Material::Glow);
    mesh.frustum([0.24, 0.0], [0.44, 0.47], [0.17, 0.17], 10);
    mesh.detail(|mesh| {
        // Pipes and valves between hall and tower, ribs up the hall, vents on its roof, stacks, a
        // gallery round the tower, and transformers at its foot.
        mesh.paint(Material::Hull);
        for y in [-0.36_f32, -0.16, 0.04, 0.24] {
            mesh.block([-0.485, y - 0.02, -0.42], [-0.45, y + 0.02, -0.04]);
        }
        mesh.paint(Material::Panel);
        for y in [-0.3_f32, -0.14, 0.02] {
            mesh.bevel([-0.36, y - 0.055, 0.03], [-0.16, y + 0.055, 0.07], 0.014);
        }
        mesh.paint(Material::Metal);
        for (y, z) in [(-0.2_f32, -0.3_f32), (0.1, -0.12)] {
            mesh.rod([-0.06, y, z], [0.14, y * 0.6, z], 0.024);
        }
        for x in [-0.4_f32, -0.3] {
            mesh.rod([x, 0.22, 0.02], [x, 0.22, 0.22], 0.026);
        }
        mesh.frustum([0.24, 0.0], [0.08, 0.11], [0.2, 0.2], 10);
        for (x, y) in [(0.08_f32, -0.4_f32), (0.24, -0.4), (0.4, -0.4), (0.24, 0.39)] {
            mesh.paint(Material::Hull);
            mesh.bevel([x - 0.055, y - 0.05, -0.42], [x + 0.055, y + 0.05, -0.29], 0.016);
            mesh.paint(Material::Metal);
            mesh.rod([x, y, -0.3], [x, y, -0.22], 0.016);
        }
    });
}

pub fn energy_storage(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Hull);
    mesh.bevel([-0.49, -0.47, -0.5], [0.49, 0.47, -0.36], 0.05);
    // Three insulated capacitor banks share a bus across their rear terminals.
    for x in [-0.30_f32, 0.0, 0.30] {
        mesh.paint(Material::Trim);
        mesh.bevel([x - 0.12, -0.37, -0.36], [x + 0.12, 0.35, 0.18], 0.04);
        mesh.paint(Material::Panel);
        mesh.bevel([x - 0.105, -0.35, 0.18], [x + 0.105, 0.33, 0.22], 0.025);
        mesh.paint(Material::Glow);
        mesh.block([x - 0.046, -0.27, 0.22], [x + 0.046, 0.025, 0.24]);
        mesh.paint(Material::Hull);
        mesh.frustum([x, 0.22], [0.22, 0.36], [0.055, 0.055], 8);
        mesh.frustum([x, 0.22], [0.265, 0.295], [0.082, 0.082], 8);
    }
    mesh.paint(Material::Metal);
    mesh.bevel([-0.36, 0.175, 0.36], [0.36, 0.265, 0.405], 0.014);
}

pub fn sonar(mesh: &mut MeshBuilder) {
    let float = [[-0.2, -0.36], [0.2, -0.36], [0.4, 0.0], [0.2, 0.36], [-0.2, 0.36], [-0.4, 0.0]];
    mesh.paint(Material::Hull);
    mesh.prism(&float, [-0.5, -0.3], [0.85, 1.0]);
    mesh.paint(Material::Trim);
    mesh.prism(&float, [-0.3, -0.26], [0.98, 0.9]);
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, 0.0], [-0.26, 0.32], [0.05, 0.035], 6);
    mesh.paint(Material::Glow);
    mesh.moving(motion::PULSE, [0.0; 3], |mesh| {
        for z in [-0.02_f32, 0.16] {
            mesh.frustum([0.0, 0.0], [z, z + 0.04], [0.17, 0.17], 10);
        }
    });
    mesh.paint(Material::Trim);
    mesh.ball([0.0, 0.0, 0.38], 0.09, 8, 4);
}

/// Three slab arrays about a lit core, turning slowly on a tripod.
pub fn deep_scan(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Hull);
    mesh.frustum([0.0, 0.0], [-0.5, -0.38], [0.48, 0.42], 5);
    mesh.paint(Material::Trim);
    mesh.frustum([0.0, 0.0], [-0.38, -0.34], [0.36, 0.33], 5);
    let turned = |index: usize| (index as f32 / 3.0 * std::f32::consts::TAU + 0.3).sin_cos();
    for index in 0..3 {
        let (sin, cos) = turned(index);
        mesh.paint(Material::Metal);
        mesh.beam([cos * 0.32, sin * 0.32, -0.36], [cos * 0.07, sin * 0.07, -0.06], 0.032, 0.032);
        mesh.paint(Material::Hull);
        mesh.bevel([cos * 0.32 - 0.06, sin * 0.32 - 0.06, -0.38], [cos * 0.32 + 0.06, sin * 0.32 + 0.06, -0.27], 0.02);
    }
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, 0.0], [-0.12, -0.03], [0.1, 0.16], 5);
    mesh.moving(motion::SPIN, [0.0; 3], |mesh| {
        mesh.paint(Material::Hull);
        mesh.frustum([0.0, 0.0], [-0.03, 0.04], [0.2, 0.2], 5);
        mesh.paint(Material::Glow);
        mesh.frustum([0.0, 0.0], [0.04, 0.4], [0.13, 0.09], 5);
        for index in 0..3 {
            let (sin, cos) = turned(index);
            // Each slab leans back from the core as it rises: `out` from the middle, `along` its face.
            let at = |out: f32, along: f32, z: f32| Vec3::new(cos * out - sin * along, sin * out + cos * along, z);
            let slab = |near: [f32; 2], far: [f32; 2], half: [f32; 2], z: [f32; 2]| {
                [0, 1].map(|end| [at(near[end], -half[end], z[end]), at(far[end], -half[end], z[end]), at(far[end], half[end], z[end]), at(near[end], half[end], z[end])])
            };
            mesh.paint(Material::Trim);
            let [bottom, top] = slab([0.17, 0.29], [0.215, 0.335], [0.15, 0.23], [0.02, 0.45]);
            mesh.cuboid(bottom, top);
            mesh.paint(Material::Metal);
            let [bottom, top] = slab([0.225, 0.309], [0.243, 0.327], [0.11, 0.17], [0.07, 0.37]);
            mesh.cuboid(bottom, top);
        }
        mesh.paint(Material::Metal);
        mesh.frustum([0.0, 0.0], [0.4, 0.5], [0.04, 0.012], 5);
    });
}

pub fn storage(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Hull);
    mesh.bevel([-0.49, -0.32, -0.5], [0.49, 0.32, -0.37], 0.06);
    for x in [-0.235_f32, 0.235] {
        mesh.paint(Material::Hull);
        mesh.frustum([x, 0.0], [-0.37, 0.12], [0.22, 0.22], 12);
        mesh.paint(Material::Metal);
        mesh.frustum([x, 0.0], [-0.17, -0.12], [0.23, 0.23], 12);
        mesh.paint(Material::Trim);
        mesh.frustum([x, 0.0], [0.12, 0.28], [0.23, 0.09], 12);
        mesh.paint(Material::Metal);
        mesh.frustum([x, 0.0], [0.28, 0.345], [0.065, 0.065], 8);
    }
    mesh.paint(Material::Hull);
    mesh.bevel([-0.30, -0.052, 0.34], [0.30, 0.052, 0.415], 0.02);
    mesh.detail(|mesh| {
        // Ladders and hoops up the tanks, valves and pipes at their feet, a rail along the bridge.
        for side in [-1.0_f32, 1.0] {
            let x = side * 0.235;
            mesh.paint(Material::Panel);
            for z in [-0.3_f32, 0.04] {
                mesh.frustum([x, 0.0], [z, z + 0.022], [0.226, 0.226], 12);
            }
            mesh.paint(Material::Metal);
            for out in [-0.03_f32, 0.03] {
                mesh.rod([x + out, -0.228, -0.37], [x + out, -0.228, 0.13], 0.008);
            }
            mesh.rod([x, 0.21, -0.3], [x, 0.3, -0.3], 0.03);
            mesh.paint(Material::Hull);
            mesh.bevel([x - 0.05, 0.25, -0.37], [x + 0.05, 0.31, -0.24], 0.014);
        }
        mesh.paint(Material::Metal);
        for y in [-0.05_f32, 0.05] {
            mesh.rod([-0.29, y, 0.44], [0.29, y, 0.44], 0.007);
        }
        mesh.rod([-0.235, 0.29, -0.33], [0.235, 0.29, -0.33], 0.016);
    });
}

/// A square `half` either side of the middle with its corners cut off by `cut`.
fn chamfered(half: f32, cut: f32) -> [[f32; 2]; 8] {
    let near = half - cut;
    [[-near, -half], [near, -half], [half, -near], [half, near], [near, half], [-near, half], [-half, near], [-half, -near]]
}

/// A stepped plinth with a team-colored ring, for turrets to stand on.
pub fn point_defense_base(mesh: &mut MeshBuilder) {
    mesh.defense_ring();
}

/// The T2's: a square bastion of battered walls filling its plot, a buttress capped in the team's color
/// at each corner.
pub fn point_defense_base_t2(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Hull);
    mesh.bevel([-0.5, -0.5, -0.5], [0.5, 0.5, -0.36], 0.03);
    mesh.prism(&chamfered(0.48, 0.12), [-0.36, 0.12], [1.0, 0.94]);
    mesh.paint(Material::Trim);
    mesh.prism(&chamfered(0.43, 0.14), [0.12, 0.16], [1.0, 0.96]);
    for x in [-1.0_f32, 1.0] {
        for y in [-1.0_f32, 1.0] {
            mesh.paint(Material::Hull);
            mesh.bevel([x * 0.4 - 0.095, y * 0.4 - 0.095, -0.36], [x * 0.4 + 0.095, y * 0.4 + 0.095, 0.05], 0.05);
            mesh.paint(Material::Trim);
            mesh.block([x * 0.4 - 0.045, y * 0.4 - 0.045, 0.05], [x * 0.4 + 0.045, y * 0.4 + 0.045, 0.08]);
        }
        // A barred vent in each side wall.
        mesh.paint(Material::Panel);
        mesh.block([x * 0.47 - 0.02, -0.16, -0.3], [x * 0.47 + 0.02, 0.16, -0.02]);
    }
}

/// The T3's: a keep as tall as its plot is wide, its battered walls between four corner towers, over a
/// stepped foot, with lamps in its firing slits.
pub fn heavy_defense_base(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Hull);
    mesh.bevel([-0.5, -0.5, -0.5], [0.5, 0.5, -0.34], 0.03);
    mesh.prism(&chamfered(0.46, 0.1), [-0.34, 0.3], [1.0, 0.9]);
    mesh.paint(Material::Trim);
    mesh.prism(&chamfered(0.43, 0.14), [0.3, 0.37], [1.0, 1.0]);
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, 0.0], [0.37, 0.43], [0.36, 0.34], 12);
    for x in [-1.0_f32, 1.0] {
        for y in [-1.0_f32, 1.0] {
            // A tower at each corner, stepping in as it climbs.
            mesh.paint(Material::Hull);
            mesh.bevel([x * 0.385 - 0.11, y * 0.385 - 0.11, -0.34], [x * 0.385 + 0.11, y * 0.385 + 0.11, 0.02], 0.04);
            mesh.bevel([x * 0.37 - 0.075, y * 0.37 - 0.075, 0.0], [x * 0.37 + 0.075, y * 0.37 + 0.075, 0.22], 0.04);
        }
        mesh.paint(Material::Panel);
        mesh.block([x * 0.43 - 0.03, -0.17, -0.28], [x * 0.43 + 0.03, 0.17, 0.12]);
        mesh.block([-0.17, x * 0.43 - 0.03, -0.28], [0.17, x * 0.43 + 0.03, 0.12]);
        mesh.paint(Material::Glow);
        mesh.block([x * 0.445 - 0.02, -0.12, 0.0], [x * 0.445 + 0.02, 0.12, 0.04]);
        mesh.block([-0.12, x * 0.445 - 0.02, 0.0], [0.12, x * 0.445 + 0.02, 0.04]);
    }
}

pub fn anti_air_mount(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Hull);
    mesh.frustum([0.0, 0.0], [-0.5, -0.05], [0.18, 0.14], 8);
    for (x, y) in [(-1.0_f32, -1.0_f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        mesh.paint(Material::Metal);
        mesh.beam([x * 0.1, y * 0.1, -0.2], [x * 0.4, y * 0.4, -0.45], 0.05, 0.04);
        mesh.paint(Material::Trim);
        mesh.bevel([x * 0.41 - 0.08, y * 0.41 - 0.08, -0.5], [x * 0.41 + 0.08, y * 0.41 + 0.08, -0.42], 0.02);
    }
}

pub fn flak_pit(mesh: &mut MeshBuilder) {
    // Low revetments open onto the central turntable from both ends.
    mesh.paint(Material::Panel);
    mesh.frustum([0.0, 0.0], [-0.50, -0.44], [0.46, 0.45], 8);
    for side in [-1.0_f32, 1.0] {
        let x = side * 0.36;
        mesh.paint(Material::Hull);
        mesh.bevel([x - 0.095, -0.36, -0.47], [x + 0.095, 0.36, -0.25], 0.058);
        mesh.paint(Material::Trim);
        mesh.bevel([x - 0.065, -0.27, -0.26], [x + 0.065, -0.05, -0.23], 0.018);
    }
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, 0.0], [-0.44, -0.18], [0.27, 0.17], 8);
    mesh.paint(Material::Trim);
    mesh.frustum([0.0, 0.0], [-0.18, -0.07], [0.20, 0.20], 8);
}

pub fn sam_outriggers(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Hull);
    mesh.frustum([0.0, 0.0], [-0.5, -0.05], [0.24, 0.2], 8);
    for (x, y) in [(0.0_f32, 1.0_f32), (1.0, 0.0), (0.0, -1.0), (-1.0, 0.0)] {
        // An arm out to a pad, along x or along y.
        let (across, along) = (0.09, 0.33);
        let (arm_x, arm_y) = if x == 0.0 { (across, along * 0.5) } else { (along * 0.5, across) };
        let middle = [x * (0.16 + along * 0.5), y * (0.16 + along * 0.5)];
        mesh.paint(Material::Hull);
        mesh.block([middle[0] - arm_x, middle[1] - arm_y, -0.5], [middle[0] + arm_x, middle[1] + arm_y, -0.3]);
        mesh.paint(Material::Trim);
        mesh.bevel([x * 0.4 - 0.1 - x.abs() * 0.0, y * 0.4 - 0.1, -0.5], [x * 0.4 + 0.1, y * 0.4 + 0.1, -0.24], 0.03);
    }
}

/// The T2 artillery's mount: a square bastion filling its plot, buttressed at its corners, with a
/// turntable in the team's color on top and shells stacked behind.
pub fn artillery_pad(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Hull);
    mesh.bevel([-0.48, -0.48, -0.5], [0.48, 0.48, -0.36], 0.03);
    mesh.bevel([-0.36, -0.36, -0.36], [0.36, 0.36, -0.12], 0.04);
    mesh.paint(Material::Trim);
    mesh.frustum([0.0, 0.0], [-0.12, -0.07], [0.37, 0.35], 12);
    for x in [-1.0_f32, 1.0] {
        for y in [-1.0_f32, 1.0] {
            // A buttress leaning in on each corner.
            mesh.paint(Material::Hull);
            mesh.beam([x * 0.42, y * 0.42, -0.4], [x * 0.3, y * 0.3, -0.13], 0.06, 0.05);
        }
        mesh.paint(Material::Metal);
        for y in [-0.12_f32, 0.0, 0.12] {
            mesh.frustum([x * 0.42, y], [-0.36, -0.22], [0.04, 0.03], 6);
        }
    }
}

/// The T3's gun: four heavy barrels, two over two, out of a slab-sided turret as wide as the keep it
/// stands on, with armor hung off its sides and its magazine behind. It is squeezed into its box
/// (`HEAVY_POINT_DEFENSE_REACH`).
pub fn heavy_point_defense(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Hull);
    mesh.prism(&[[-0.32, -0.46], [0.32, -0.46], [0.4, -0.3], [0.4, 0.12], [0.27, 0.4], [-0.27, 0.4], [-0.4, 0.12], [-0.4, -0.3]], [0.42, 0.96], [1.0, 0.82]);
    // Armor hung off either side, and the magazine behind.
    for x in [-1.0_f32, 1.0] {
        mesh.bevel([x * 0.43 - 0.055, -0.36, 0.44], [x * 0.43 + 0.055, 0.24, 0.84], 0.04);
    }
    mesh.bevel([-0.26, -0.62, 0.5], [0.26, -0.4, 0.82], 0.05);
    mesh.paint(Material::Trim);
    mesh.prism(&[[-0.2, -0.36], [0.2, -0.36], [0.27, -0.22], [0.27, 0.06], [0.17, 0.26], [-0.17, 0.26], [-0.27, 0.06], [-0.27, -0.22]], [0.95, 0.985], [1.0, 0.94]);
    // The mantlet the barrels run out of.
    mesh.paint(Material::Panel);
    mesh.bevel([-0.24, 0.3, 0.46], [0.24, 0.46, 0.88], 0.04);
    mesh.moving(motion::RECOIL, [0.0, 0.3, 0.67], |mesh| {
        for x in [-0.115_f32, 0.115] {
            for z in [0.575_f32, 0.775] {
                mesh.paint(Material::Hull);
                mesh.block([x - 0.085, 0.42, z - 0.08], [x + 0.085, 0.68, z + 0.08]);
                mesh.paint(Material::Metal);
                mesh.body(x, &[[0.66, 0.062, 0.062, z], [1.0, 0.056, 0.056, z]], 8);
                mesh.block([x - 0.078, 0.94, z - 0.072], [x + 0.078, 1.07, z + 0.072]);
            }
        }
    });
    mesh.flash([0.0, 1.05, 0.67], 0.17);
    // The rangefinder across its roof, a lamp at each end.
    mesh.paint(Material::Hull);
    mesh.bevel([-0.11, -0.26, 0.97], [0.11, 0.0, 1.12], 0.03);
    mesh.paint(Material::Metal);
    mesh.block([-0.34, -0.17, 1.02], [0.34, -0.09, 1.09]);
    mesh.paint(Material::Glow);
    for x in [-0.31_f32, 0.31] {
        mesh.block([x - 0.03, -0.092, 1.025], [x + 0.03, -0.078, 1.085]);
    }
    mesh.block([-0.09, 0.0, 1.03], [0.09, 0.012, 1.08]);
}

pub fn wall(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Hull);
    mesh.bevel([-0.5, -0.5, -0.5], [0.5, 0.5, 0.25], 0.04);
    mesh.paint(Material::Trim);
    mesh.block([-0.5, -0.5, 0.25], [0.5, 0.5, 0.33]);
    mesh.paint(Material::Hull);
    for x in [-0.33_f32, 0.0, 0.33] {
        mesh.block([x - 0.1, -0.5, 0.33], [x + 0.1, 0.5, 0.5]);
    }
}

pub fn point_defense(mesh: &mut MeshBuilder) {
    mesh.prism(&[[-0.2, -0.26], [0.2, -0.26], [0.26, -0.02], [0.16, 0.16], [-0.16, 0.16], [-0.26, -0.02]], [-0.05, 0.28], [1.0, 0.85]);
    mesh.paint(Material::Metal);
    mesh.moving(motion::RECOIL, [0.0, 0.12, 0.12], |mesh| mesh.body(0.0, &[[0.12, 0.048, 0.048, 0.12], [0.47, 0.04, 0.04, 0.12]], 6));
    mesh.flash([0.0, 0.46, 0.12], 0.06);
    mesh.paint(Material::Hull);
    mesh.bevel([-0.08, -0.2, 0.28], [0.08, 0.0, 0.4], 0.03);
    mesh.paint(Material::Glow);
    mesh.block([-0.06, 0.0, 0.32], [0.06, 0.012, 0.36]);
}

pub fn shield_generator(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Hull);
    mesh.frustum([0.0, 0.0], [-0.5, -0.3], [0.5, 0.42], 8);
    // A collar in the team's colors round the column's foot, where it shows from above:
    // the band up the column flares out, so only its underside faces the camera.
    mesh.paint(Material::Trim);
    mesh.frustum([0.0, 0.0], [-0.3, -0.24], [0.34, 0.3], 8);
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, 0.0], [-0.3, 0.2], [0.16, 0.12], 6);
    mesh.paint(Material::Trim);
    mesh.frustum([0.0, 0.0], [0.2, 0.35], [0.12, 0.3], 8);
    mesh.paint(Material::Glow);
    mesh.frustum([0.0, 0.0], [0.35, 0.5], [0.3, 0.1], 8);
}

/// An armored box launcher raised between two cheeks on a turntable, its ram under it, with a
/// blast wall behind and a fire control hut beside.
pub fn missile_launcher(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Hull);
    mesh.bevel([-0.5, -0.5, -0.5], [0.5, 0.5, -0.32], 0.1);
    mesh.paint(Material::Trim);
    mesh.frustum([0.0, 0.0], [-0.32, -0.27], [0.4, 0.38], 8);
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, 0.0], [-0.27, -0.2], [0.33, 0.31], 8);
    // The cheeks, cut back at the front, and the launcher's hinge through them.
    for side in [-1.0_f32, 1.0] {
        let (inner, outer) = (side * 0.2, side * 0.28);
        let (low, high) = (inner.min(outer), inner.max(outer));
        mesh.paint(Material::Hull);
        mesh.cuboid(
            [Vec3::new(low, -0.3, -0.2), Vec3::new(high, -0.3, -0.2), Vec3::new(high, 0.22, -0.2), Vec3::new(low, 0.22, -0.2)],
            [Vec3::new(low, -0.24, 0.1), Vec3::new(high, -0.24, 0.1), Vec3::new(high, -0.04, 0.1), Vec3::new(low, -0.04, 0.1)],
        );
    }
    mesh.paint(Material::Metal);
    mesh.beam([-0.3, -0.14, 0.02], [0.3, -0.14, 0.02], 0.045, 0.045);
    mesh.beam([0.0, 0.2, -0.2], [0.0, 0.14, 0.12], 0.04, 0.04);
    // The launcher: a gunmetal box, banded in the team's color, its lid armored in it too.
    mesh.paint(Material::Hull);
    mesh.beam([0.0, -0.32, -0.08], [0.0, 0.36, 0.36], 0.17, 0.11);
    mesh.paint(Material::Trim);
    mesh.beam([0.0, -0.24, 0.09], [0.0, 0.16, 0.35], 0.13, 0.02);
    mesh.beam([0.0, 0.24, 0.282], [0.0, 0.3, 0.321], 0.185, 0.125);
    mesh.launcher_mouth([0.0, 0.37, 0.37], 0.1);
    // The blast wall leans away from the exhaust.
    mesh.paint(Material::Metal);
    mesh.beam([-0.24, -0.45, -0.2], [0.24, -0.45, -0.2], 0.025, 0.12);
    mesh.paint(Material::Hull);
    mesh.bevel([0.3, 0.2, -0.32], [0.46, 0.44, -0.12], 0.03);
    mesh.paint(Material::Glow);
    mesh.block([0.33, 0.438, -0.22], [0.43, 0.446, -0.17]);
}

/// The fleet's mount, large, on an armored base of its own, with a magazine at each corner that
/// feeds it.
pub fn missile_defense(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Hull);
    mesh.bevel([-0.48, -0.48, -0.5], [0.48, 0.48, -0.4], 0.07);
    mesh.frustum([0.0, 0.0], [-0.4, -0.28], [0.36, 0.3], 8);
    mesh.paint(Material::Trim);
    mesh.frustum([0.0, 0.0], [-0.28, -0.25], [0.31, 0.28], 8);
    for (x, y) in [(-0.33_f32, -0.33_f32), (0.33, -0.33), (-0.33, 0.33), (0.33, 0.33)] {
        mesh.paint(Material::Metal);
        mesh.bevel([x - 0.1, y - 0.1, -0.4], [x + 0.1, y + 0.1, -0.22], 0.035);
        mesh.paint(Material::Trim);
        mesh.bevel([x - 0.075, y - 0.075, -0.22], [x + 0.075, y + 0.075, -0.19], 0.02);
    }
    mesh.missile_defense_mount([0.0, 0.0, -0.25], 0.46);
}

/// A launch shaft under two door leaves, which slide apart along their rails for each
/// launch and close behind the missile (2026-11-25), with warning lights at its corners
/// and a vent beside it.
pub fn nuke_silo(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Hull);
    mesh.bevel([-0.49, -0.49, -0.5], [0.49, 0.49, 0.1], 0.1);
    // Armored buttresses at its corners.
    for (x, y) in [(-0.38_f32, -0.38_f32), (0.38, -0.38), (-0.38, 0.38)] {
        mesh.bevel([x - 0.1, y - 0.1, -0.5], [x + 0.1, y + 0.1, 0.24], 0.035);
        mesh.paint(Material::Trim);
        mesh.bevel([x - 0.07, y - 0.07, 0.24], [x + 0.07, y + 0.07, 0.28], 0.025);
        mesh.paint(Material::Hull);
    }
    // A band of the team's color round its top, and the rails the leaves run on.
    mesh.paint(Material::Trim);
    mesh.bevel([-0.5, -0.5, -0.06], [0.5, 0.5, 0.06], 0.1);
    for y in [-0.25_f32, 0.21] {
        mesh.block([-0.46, y, 0.1], [0.46, y + 0.04, 0.13]);
    }
    // The shaft's mouth, dark, seen once the leaves are apart.
    mesh.paint(Material::Metal);
    mesh.block([-0.2, -0.2, 0.1], [0.2, 0.2, 0.102]);
    mesh.paint(Material::Glow);
    for (x, y) in [(-0.17_f32, -0.17_f32), (0.17, -0.17), (0.17, 0.17), (-0.17, 0.17)] {
        mesh.block([x - 0.02, y - 0.02, 0.1], [x + 0.02, y + 0.02, 0.104]);
    }
    // The leaves, each half of the mouth, sliding out over the rails.
    for side in [-1.0_f32, 1.0] {
        let (inner, outer) = (0.0_f32, side * 0.21);
        let (low, high) = (inner.min(outer), inner.max(outer));
        mesh.moving(motion::DOOR, [side * 0.22, 0.0, 0.0], |mesh| {
            mesh.paint(Material::Trim);
            mesh.block([low, -0.21, 0.1], [high, 0.21, 0.15]);
            mesh.paint(Material::Panel);
            let seam = side * 0.03;
            mesh.block([seam.min(side * 0.006), -0.17, 0.15], [seam.max(side * 0.006), 0.17, 0.16]);
        });
    }
    mesh.paint(Material::Metal);
    mesh.frustum([0.36, 0.38], [0.1, 0.36], [0.09, 0.06], 6);
}

/// A bunker of four launch cells, each a six-sided tube under an armored lid with a lit seam, about
/// a tracking mast.
pub fn strategic_interceptor_silo(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Hull);
    mesh.bevel([-0.5, -0.5, -0.5], [0.5, 0.5, -0.1], 0.14);
    mesh.paint(Material::Trim);
    mesh.bevel([-0.44, -0.44, -0.1], [0.44, 0.44, -0.05], 0.12);
    for (x, y) in [(-0.22_f32, -0.22_f32), (0.22, -0.22), (-0.22, 0.22), (0.22, 0.22)] {
        mesh.paint(Material::Hull);
        mesh.frustum([x, y], [-0.05, 0.2], [0.18, 0.155], 5);
        mesh.paint(Material::Metal);
        mesh.frustum([x, y], [0.2, 0.26], [0.13, 0.13], 5);
        // The lid is in two leaves, light showing between them.
        mesh.paint(Material::Glow);
        mesh.block([x - 0.012, y - 0.1, 0.26], [x + 0.012, y + 0.1, 0.3]);
        mesh.paint(Material::Trim);
        for side in [-1.0_f32, 1.0] {
            let (low, high) = ((side * 0.018).min(side * 0.11), (side * 0.018).max(side * 0.11));
            mesh.bevel([x + low, y - 0.11, 0.26], [x + high, y + 0.11, 0.33], 0.02);
        }
    }
    // Service trenches cross between the cells to the mast at their middle.
    mesh.paint(Material::Metal);
    mesh.block([-0.42, -0.025, -0.05], [0.42, 0.025, 0.0]);
    mesh.block([-0.025, -0.42, -0.05], [0.025, 0.42, 0.0]);
    mesh.frustum([0.0, 0.0], [-0.05, 0.42], [0.045, 0.02], 5);
    mesh.paint(Material::Glow);
    mesh.frustum([0.0, 0.0], [0.42, 0.5], [0.035, 0.012], 5);
}

/// A lattice mast over an equipment hut, with a turning antenna on top.
pub fn radar(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Hull);
    mesh.frustum([0.0, 0.0], [-0.5, -0.4], [0.42, 0.36], 6);
    mesh.paint(Material::Trim);
    mesh.bevel([-0.3, -0.32, -0.4], [-0.02, -0.06, -0.2], 0.02);
    mesh.paint(Material::Metal);
    for (x, y) in [(-1.0_f32, -1.0_f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        mesh.beam([x * 0.14, y * 0.14, -0.4], [x * 0.04, y * 0.04, 0.24], 0.014, 0.014);
    }
    for z in [-0.2_f32, 0.02] {
        let half = 0.14 - (z + 0.4) / 0.64 * 0.1;
        mesh.block([-half, -half, z], [half, half, z + 0.02]);
    }
    mesh.paint(Material::Trim);
    mesh.moving(motion::SPIN, [0.0; 3], |mesh| {
        mesh.cuboid(
            [Vec3::new(-0.42, -0.06, 0.24), Vec3::new(0.42, -0.06, 0.24), Vec3::new(0.42, 0.04, 0.24), Vec3::new(-0.42, 0.04, 0.24)],
            [Vec3::new(-0.42, 0.06, 0.5), Vec3::new(0.42, 0.06, 0.5), Vec3::new(0.42, 0.16, 0.5), Vec3::new(-0.42, 0.16, 0.5)],
        );
    });
}

/// A faceted spire of black glass gripped by four raking buttresses, with no light but at its tip.
pub fn stealth_generator(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Hull);
    mesh.bevel([-0.48, -0.48, -0.5], [0.48, 0.48, -0.36], 0.14);
    mesh.paint(Material::Trim);
    mesh.bevel([-0.36, -0.36, -0.36], [0.36, 0.36, -0.32], 0.1);
    mesh.paint(Material::Glass);
    let facets = [[-0.12_f32, -0.26_f32], [0.12, -0.26], [0.26, -0.12], [0.26, 0.12], [0.12, 0.26], [-0.12, 0.26], [-0.26, 0.12], [-0.26, -0.12]];
    mesh.prism(&facets, [-0.32, 0.02], [0.82, 1.0]);
    mesh.prism(&facets, [0.02, 0.4], [1.0, 0.34]);
    for (x, y) in [(-1.0_f32, -1.0_f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        mesh.paint(Material::Hull);
        mesh.beam([x * 0.37, y * 0.37, -0.4], [x * 0.235, y * 0.235, 0.06], 0.05, 0.05);
        mesh.beam([x * 0.235, y * 0.235, 0.04], [x * 0.08, y * 0.08, 0.38], 0.036, 0.036);
        mesh.paint(Material::Trim);
        mesh.bevel([x * 0.245 - 0.06, y * 0.245 - 0.06, 0.01], [x * 0.245 + 0.06, y * 0.245 + 0.06, 0.1], 0.02);
    }
    mesh.paint(Material::Trim);
    mesh.frustum([0.0, 0.0], [0.37, 0.43], [0.12, 0.09], 4);
    mesh.paint(Material::Glow);
    mesh.frustum([0.0, 0.0], [0.43, 0.5], [0.045, 0.01], 4);
}

/// Three steam stacks piped from a wellhead that glows in its armored collar.
pub fn geothermal_plant(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Hull);
    mesh.bevel([-0.48, -0.48, -0.5], [0.48, 0.48, -0.34], 0.15);
    mesh.paint(Material::Trim);
    mesh.bevel([-0.41, -0.41, -0.34], [0.41, 0.41, -0.29], 0.13);
    // The wellhead: light under a frame of four girders.
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, -0.02], [-0.29, -0.16], [0.17, 0.14], 5);
    mesh.paint(Material::Glow);
    mesh.moving(motion::PULSE, [0.0; 3], |mesh| mesh.frustum([0.0, -0.02], [-0.16, -0.1], [0.11, 0.08], 5));
    for (x, y) in [(-0.22_f32, -0.15_f32), (0.22, -0.15), (0.0, 0.25)] {
        mesh.paint(Material::Metal);
        mesh.beam([x * 0.3, (y + 0.02) * 0.3 - 0.02, -0.2], [x, y, -0.2], 0.03, 0.03);
        mesh.paint(Material::Hull);
        mesh.frustum([x, y], [-0.29, 0.0], [0.13, 0.09], 5);
        mesh.paint(Material::Metal);
        mesh.frustum([x, y], [0.0, 0.42], [0.075, 0.06], 8);
        mesh.paint(Material::Trim);
        mesh.frustum([x, y], [0.2, 0.28], [0.088, 0.085], 5);
        mesh.paint(Material::Hull);
        mesh.frustum([x, y], [0.42, 0.49], [0.075, 0.082], 5);
        mesh.paint(Material::Glow);
        mesh.frustum([x, y], [0.49, 0.497], [0.05, 0.05], 5);
    }
    // The turbine hall, in the corner the stacks leave.
    for side in [-1.0_f32, 1.0] {
        let x = side * 0.29;
        mesh.paint(Material::Hull);
        mesh.bevel([x - 0.09, 0.1, -0.29], [x + 0.09, 0.36, -0.12], 0.04);
        mesh.paint(Material::Metal);
        for y in [0.16_f32, 0.23, 0.3] {
            mesh.block([x - 0.06, y - 0.012, -0.12], [x + 0.06, y + 0.012, -0.1]);
        }
    }
}

pub fn fabricator(mesh: &mut MeshBuilder) {
    // A press: heavy square plates stacked with a line of light between each and the next, between
    // four buttresses.
    mesh.paint(Material::Glow);
    mesh.block([-0.4, -0.4, -0.36], [0.4, 0.4, 0.27]);
    mesh.paint(Material::Hull);
    mesh.bevel([-0.48, -0.48, -0.5], [0.48, 0.48, -0.32], 0.05);
    for z in [-0.23_f32, -0.02, 0.19] {
        mesh.bevel([-0.42, -0.42, z], [0.42, 0.42, z + 0.12], 0.02);
    }
    mesh.paint(Material::Metal);
    for (x, y) in [(-0.37_f32, -0.37_f32), (0.37, -0.37), (-0.37, 0.37), (0.37, 0.37)] {
        mesh.bevel([x - 0.08, y - 0.08, -0.34], [x + 0.08, y + 0.08, 0.38], 0.04);
    }
    // A team-colored cap over the core.
    mesh.paint(Material::Trim);
    mesh.bevel([-0.27, -0.27, 0.32], [0.27, 0.27, 0.46], 0.07);
}

/// An open fork supports the elevated flak barrel. Both cheeks turn with it.
pub fn flak_gun(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, 0.0], [-0.10, 0.005], [0.22, 0.23], 8);
    for x in [-0.205_f32, 0.205] {
        mesh.paint(Material::Trim);
        mesh.bevel([x - 0.065, -0.19, -0.02], [x + 0.065, 0.09, 0.24], 0.045);
    }
    mesh.paint(Material::Hull);
    mesh.block([-0.22, -0.08, 0.065], [0.22, 0.015, 0.145]);
    mesh.paint(Material::Metal);
    mesh.moving(motion::RECOIL, [0.0, -0.02, 0.1], |mesh| mesh.beam([0.0, -0.02, 0.1], [0.0, 0.3, 0.38], 0.095, 0.095));
    mesh.flash([0.0, 0.32, 0.4], 0.08);
}

pub fn sam_launcher(mesh: &mut MeshBuilder) {
    mesh.sam_rack([0.0, 0.0, -0.1], 1.0);
}

/// A siege gun as thick as a tank is wide, between two slabs of sloped armor taller than anything
/// else on its plot, with a counterweight behind: a thick breech jacket, a fume extractor halfway, and a
/// broad muzzle brake, all kicking back. The slot between the slabs is open, so the barrel can be
/// raised through it. It is squeezed into its box (`T2_ARTILLERY_REACH`).
pub fn artillery_gun(mesh: &mut MeshBuilder) {
    for x in [-1.0_f32, 1.0] {
        let slab = |inner: f32, outer: f32, back: f32, front: f32, z: f32| {
            let mut corners = [Vec3::new(x * inner, back, z), Vec3::new(x * outer, back, z), Vec3::new(x * outer, front, z), Vec3::new(x * inner, front, z)];
            if x < 0.0 {
                corners.reverse();
            }
            corners
        };
        mesh.paint(Material::Hull);
        mesh.cuboid(slab(0.18, 0.47, -0.5, 0.42, -0.07), slab(0.18, 0.47, -0.52, 0.36, 0.2));
        mesh.cuboid(slab(0.18, 0.47, -0.52, 0.36, 0.2), slab(0.18, 0.4, -0.42, 0.04, 0.64));
        mesh.paint(Material::Trim);
        mesh.cuboid(slab(0.21, 0.385, -0.39, 0.01, 0.64), slab(0.22, 0.375, -0.38, 0.0, 0.68));
        // The trunnion's cap, outside.
        mesh.paint(Material::Metal);
        mesh.block([(x * 0.46).min(x * 0.5), -0.22, 0.08], [(x * 0.46).max(x * 0.5), 0.06, 0.3]);
    }
    mesh.paint(Material::Hull);
    mesh.bevel([-0.32, -0.72, 0.02], [0.32, -0.46, 0.46], 0.05);
    mesh.paint(Material::Trim);
    mesh.block([-0.24, -0.66, 0.46], [0.24, -0.52, 0.49]);
    mesh.paint(Material::Metal);
    mesh.block([-0.18, -0.46, -0.07], [0.18, 0.2, 0.08]);
    let (from, to) = ([0.0, -0.15, 0.36], [0.0, 1.15, 0.68]);
    let at = |t: f32| [0.0, from[1] + (to[1] - from[1]) * t, from[2] + (to[2] - from[2]) * t];
    mesh.moving(motion::RECOIL, from, |mesh| {
        mesh.beam(from, to, 0.105, 0.105);
        mesh.beam(from, at(0.46), 0.155, 0.155);
        mesh.beam(at(0.62), at(0.72), 0.14, 0.14);
        mesh.beam(at(0.87), to, 0.19, 0.145);
        mesh.paint(Material::Glass);
        mesh.beam(at(0.95), at(1.005), 0.085, 0.085);
    });
    mesh.flash(to, 0.16);
}

/// A dock: two piers with a slip of open water between them, open at both ends, under a crane.
pub fn naval_factory(mesh: &mut MeshBuilder) {
    mesh.piers();

    // A crane on rails along the piers, its jib across the slip.
    mesh.paint(Material::Metal);
    for y in [-0.45_f32, 0.37] {
        mesh.block([-0.04, y, -0.32], [0.04, y + 0.08, 0.2]);
    }
    mesh.block([-0.05, -0.45, 0.16], [0.05, 0.45, 0.24]);
    mesh.paint(Material::Trim);
    mesh.block([-0.07, -0.07, 0.06], [0.07, 0.07, 0.16]);
    // A dock office with the team's colors on the north pier.
    mesh.paint(Material::Trim);
    mesh.bevel([-0.42, 0.36, -0.32], [-0.2, 0.48, -0.12], 0.02);
}

/// One traveling bridge on two rails, parked toward the west end of the bay.
pub fn factory_t2(mesh: &mut MeshBuilder) {
    mesh.factory_floor();
    mesh.apron_bands(0.32);
    mesh.between_aprons(|mesh| {
        mesh.bay_walls_t2();
        for y in [-0.39_f32, 0.39] {
            mesh.paint(Material::Metal);
            mesh.block([-0.43, y - 0.032, 0.05], [0.43, y + 0.032, 0.10]);
        }
        // The bridge crane runs the length of its rails and back while the factory builds.
        let run = [FACTORY_T2_CRANE_RUN, 0.0, 0.0];
        mesh.moving(motion::SLIDE, run, |mesh| {
            for y in [-0.39_f32, 0.39] {
                mesh.paint(Material::Trim);
                mesh.bevel([-0.33, y - 0.059, 0.10], [-0.07, y + 0.059, 0.22], 0.032);
                mesh.paint(Material::Hull);
                mesh.beam([-0.29, y, 0.20], [-0.22, y, 0.37], 0.038, 0.035);
                mesh.beam([-0.11, y, 0.20], [-0.18, y, 0.37], 0.038, 0.035);
            }
            mesh.paint(Material::Trim);
            mesh.bevel([-0.27, -0.46, 0.35], [-0.13, 0.46, 0.47], 0.027);
            mesh.paint(Material::Metal);
            mesh.block([-0.23, -0.43, 0.31], [-0.17, 0.43, 0.35]);
            mesh.paint(Material::Hull);
            mesh.bevel([-0.30, 0.065, 0.21], [-0.10, 0.24, 0.34], 0.028);
        });
        mesh.paint(Material::Glow);
        mesh.moving(motion::PULSE | motion::SLIDE, run, |mesh| mesh.block([-0.23, 0.12, 0.16], [-0.17, 0.18, 0.21]));
        // Two smokestacks on the north wall.
        mesh.paint(Material::Metal);
        for x in [-0.38_f32, 0.38] {
            mesh.frustum([x, 0.42], [0.05, 0.48], [0.055, 0.045], 6);
        }
    });
}

/// The headquarters yard builds in the open. Either ramp can be the exit.
pub fn factory_t3(mesh: &mut MeshBuilder) {
    mesh.factory_floor();
    mesh.apron_bands(0.32);
    mesh.between_aprons(|mesh| {
        mesh.bay_walls_t3();

        // A darker assembly bed leaves a pale concrete apron at each end. A broken
        // center stripe and two worn wheel paths read in both rollout directions.
        mesh.paint(Material::Panel);
        mesh.block([-0.35, -0.29, -0.44], [0.35, 0.29, -0.436]);
        mesh.paint(Material::Metal);
        for y in [-0.17_f32, 0.17] {
            mesh.block([-0.41, y - 0.035, -0.44], [0.41, y + 0.035, -0.432]);
        }
        mesh.paint(Material::Hull);
        for x in [-0.27_f32, -0.13, 0.02, 0.19] {
            mesh.block([x, -0.016, -0.436], [x + 0.09, 0.016, -0.43]);
        }

        // Longitudinal crane rails sit on the walls. The two hoists face inward,
        // leaving the center visible from above even with a vehicle on the bed.
        for side in [-1.0_f32, 1.0] {
            let y = side * 0.38;
            mesh.paint(Material::Metal);
            for x in [-0.29_f32, 0.29] {
                mesh.bevel([x - 0.052, y - 0.042, 0.1], [x + 0.052, y + 0.042, 0.37], 0.015);
            }
            mesh.beam([-0.29, y, 0.12], [0.0, y, 0.35], 0.021, 0.022);
            mesh.beam([0.0, y, 0.35], [0.29, y, 0.12], 0.021, 0.022);
            mesh.paint(Material::Trim);
            mesh.bevel([-0.38, y - 0.063, 0.34], [0.38, y + 0.063, 0.49], 0.032);

            // Each hoist runs along its rail over the bed and back while the factory builds,
            // the two passing each other.
            let x = side * 0.13;
            let tip = side * 0.225;
            let run = [-side * FACTORY_T3_HOIST_RUN, 0.0, 0.0];
            mesh.moving(motion::SLIDE, run, |mesh| {
                mesh.paint(Material::Hull);
                mesh.bevel([x - 0.074, tip.min(y) - 0.035, 0.35], [x + 0.074, tip.max(y) + 0.035, 0.45], 0.024);
                mesh.paint(Material::Metal);
                mesh.block([x - 0.036, tip - 0.027, 0.15], [x + 0.036, tip + 0.027, 0.35]);
            });
            mesh.paint(Material::Glow);
            mesh.moving(motion::PULSE | motion::SLIDE, run, |mesh| {
                mesh.block([x - 0.036, tip - 0.027, 0.12], [x + 0.036, tip + 0.027, 0.15]);
            });
        }
    });
}

/// An open deck with a lit round pad, where aircraft are built and lift off, a hangar
/// behind it, and a control tower.
pub fn air_factory(mesh: &mut MeshBuilder) {
    mesh.air_deck();

    // A hangar along the north edge, open towards the pad.
    mesh.paint(Material::Trim);
    mesh.arch(0.0, 0.42, [0.36, 0.5], -0.44, 0.42, 10);
    // A control tower in the south-east corner.
    mesh.paint(Material::Hull);
    mesh.frustum([0.41, -0.41], [-0.44, 0.12], [0.06, 0.05], 6);
    mesh.paint(Material::Glow);
    mesh.frustum([0.41, -0.41], [0.12, 0.22], [0.085, 0.075], 6);
    mesh.paint(Material::Metal);
    mesh.frustum([0.41, -0.41], [0.22, 0.32], [0.012, 0.01], 4);
}

/// The T2 deck: a larger hangar, and two towers joined by approach lights.
pub fn air_factory_t2(mesh: &mut MeshBuilder) {
    mesh.air_deck();

    // A larger hangar, with a lit sign over its door, and a wing down the west side.
    mesh.deck_wing(-1.0, [-0.3, 0.32], 0.3);
    mesh.paint(Material::Trim);
    mesh.arch(0.0, 0.44, [0.34, 0.5], -0.44, 0.5, 12);
    mesh.paint(Material::Glow);
    mesh.block([-0.22, 0.33, -0.12], [0.22, 0.34, -0.09]);
    mesh.paint(Material::Metal);
    mesh.bevel([-0.25, 0.325, -0.44], [0.25, 0.345, -0.13], 0.02);
    // Control towers in both southern corners, joined by a gantry of approach lights.
    for x in [-0.41_f32, 0.41] {
        mesh.paint(Material::Hull);
        mesh.frustum([x, -0.41], [-0.44, 0.2], [0.06, 0.05], 6);
        mesh.paint(Material::Glass);
        mesh.frustum([x, -0.41], [0.2, 0.3], [0.075, 0.085], 6);
        mesh.paint(Material::Trim);
        mesh.frustum([x, -0.41], [0.3, 0.34], [0.09, 0.08], 6);
    }
    mesh.paint(Material::Metal);
    mesh.block([-0.41, -0.44, 0.12], [0.41, -0.38, 0.16]);
    mesh.paint(Material::Glow);
    mesh.moving(motion::PULSE, [0.0; 3], |mesh| {
        for x in [-0.24_f32, -0.08, 0.08, 0.24] {
            mesh.block([x - 0.035, -0.435, 0.16], [x + 0.035, -0.385, 0.18]);
        }
    });
}

/// The T3 deck: a great hangar of two bays, a tall tower with a turning dish, and fuel tanks.
pub fn air_factory_t3(mesh: &mut MeshBuilder) {
    mesh.air_deck();

    // A great hangar along the north edge, divided into two bays, and a wing down each side.
    mesh.deck_wing(-1.0, [-0.3, 0.28], 0.36);
    mesh.deck_wing(1.0, [-0.3, 0.28], 0.36);
    // Separate barrel roofs leave a visible valley between the two aircraft bays.
    for x in [-0.24_f32, 0.24] {
        mesh.paint(Material::Trim);
        mesh.arch(x, 0.24, [0.27, 0.5], -0.44, 0.54, 12);
        mesh.paint(Material::Metal);
        mesh.bevel([x - 0.15, 0.25, -0.44], [x + 0.15, 0.275, -0.12], 0.025);
        mesh.paint(Material::Glow);
        mesh.block([x - 0.13, 0.255, -0.1], [x + 0.13, 0.27, -0.075]);
    }
    // A tall tower with a turning radar dish, in the south-west corner.
    mesh.paint(Material::Hull);
    mesh.frustum([-0.41, -0.41], [-0.44, 0.28], [0.07, 0.05], 6);
    mesh.paint(Material::Glow);
    mesh.frustum([-0.41, -0.41], [0.28, 0.36], [0.09, 0.08], 6);
    mesh.paint(Material::Metal);
    mesh.frustum([-0.41, -0.41], [0.36, 0.42], [0.02, 0.015], 6);
    mesh.moving(motion::SPIN, [-0.41, -0.41, 0.0], |mesh| {
        mesh.cuboid(
            [Vec3::new(-0.48, -0.43, 0.4), Vec3::new(-0.34, -0.43, 0.4), Vec3::new(-0.34, -0.4, 0.4), Vec3::new(-0.48, -0.4, 0.4)],
            [Vec3::new(-0.48, -0.39, 0.5), Vec3::new(-0.34, -0.39, 0.5), Vec3::new(-0.34, -0.36, 0.5), Vec3::new(-0.48, -0.36, 0.5)],
        );
    });
    // Fuel tanks in the south-east corner.
    mesh.paint(Material::Hull);
    for x in [0.3_f32, 0.42] {
        mesh.frustum([x, -0.42], [-0.44, -0.2], [0.05, 0.05], 8);
    }
}

pub fn generator_t2(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Hull);
    mesh.bevel([-0.5, -0.36, -0.5], [0.5, 0.36, -0.3], 0.04);
    for x in [-0.25_f32, 0.25] {
        mesh.paint(Material::Hull);
        mesh.frustum([x, 0.0], [-0.3, 0.2], [0.24, 0.13], 10);
        mesh.paint(Material::Trim);
        mesh.frustum([x, 0.0], [0.2, 0.5], [0.13, 0.18], 10);
    }
    mesh.paint(Material::Glow);
    mesh.frustum([0.0, 0.0], [-0.3, -0.05], [0.1, 0.07], 8);
}

pub fn generator_t3(mesh: &mut MeshBuilder) {
    // The dark, wide footing carries a tall reactor with four braced cooling towers.
    mesh.paint(Material::Metal);
    mesh.bevel([-0.49, -0.49, -0.5], [0.49, 0.49, -0.38], 0.09);
    mesh.bevel([-0.29, -0.29, -0.38], [0.29, 0.29, -0.23], 0.05);
    for x in [-0.33_f32, 0.33] {
        for y in [-0.33_f32, 0.33] {
            mesh.paint(Material::Hull);
            mesh.frustum([x, y], [-0.38, -0.07], [0.13, 0.085], 6);
            mesh.paint(Material::Metal);
            mesh.frustum([x, y], [-0.07, 0.12], [0.085, 0.068], 6);
            mesh.paint(Material::Glow);
            mesh.frustum([x, y], [0.12, 0.15], [0.052, 0.045], 6);
        }
    }

    // Paired vertical light slots on each face identify the core from any approach.
    mesh.paint(Material::Metal);
    mesh.bevel([-0.215, -0.215, -0.29], [0.215, 0.215, 0.30], 0.04);
    mesh.paint(Material::Glow);
    for side in [-0.215_f32, 0.215] {
        for center in [-0.085_f32, 0.085] {
            let low = center - 0.035;
            let high = center + 0.035;
            mesh.block([low, side - 0.012, -0.20], [high, side + 0.012, 0.25]);
            mesh.block([side - 0.012, low, -0.20], [side + 0.012, high, 0.25]);
        }
    }

    // Team color on the armored crown, with a small lit vent visible from overhead.
    mesh.paint(Material::Trim);
    mesh.bevel([-0.29, -0.29, 0.24], [0.29, 0.29, 0.39], 0.07);
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, 0.0], [0.39, 0.47], [0.17, 0.13], 8);
    mesh.paint(Material::Glow);
    mesh.frustum([0.0, 0.0], [0.47, 0.5], [0.085, 0.075], 8);
}

pub fn extractor_t2(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Hull);
    mesh.frustum([0.0, 0.0], [-0.5, -0.32], [0.5, 0.45], 6);
    mesh.paint(Material::Trim);
    mesh.frustum([0.0, 0.0], [-0.32, -0.24], [0.45, 0.4], 6);
    // Three exposed rams feed one wellhead. Their shoes follow the hexagonal footing.
    for index in 0..3 {
        let angle = index as f32 * std::f32::consts::TAU / 3.0;
        let (sin, cos) = angle.sin_cos();
        let at = [cos * 0.285, sin * 0.285];
        mesh.paint(Material::Trim);
        mesh.frustum(at, [-0.24, 0.02], [0.12, 0.11], 8);
        mesh.paint(Material::Metal);
        mesh.frustum(at, [0.02, 0.21], [0.058, 0.058], 8);
        mesh.paint(Material::Hull);
        mesh.frustum(at, [0.21, 0.28], [0.104, 0.095], 8);
        mesh.beam([at[0], at[1], 0.245], [cos * 0.07, sin * 0.07, 0.12], 0.037, 0.033);
    }
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, 0.0], [-0.24, 0.17], [0.13, 0.1], 8);
    mesh.paint(Material::Glow);
    mesh.frustum([0.0, 0.0], [0.17, 0.22], [0.1, 0.08], 8);
}

pub fn extractor_t3(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Hull);
    mesh.bevel([-0.48, -0.43, -0.5], [0.48, 0.43, -0.35], 0.11);
    mesh.paint(Material::Trim);
    mesh.bevel([-0.44, -0.39, -0.35], [0.44, 0.39, -0.29], 0.09);
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, 0.0], [-0.29, -0.19], [0.22, 0.2], 12);
    mesh.frustum([0.0, 0.0], [-0.19, 0.34], [0.07, 0.07], 8);
    mesh.paint(Material::Glow);
    mesh.frustum([0.0, 0.0], [-0.19, -0.13], [0.16, 0.14], 12);
    // Raked legs leave the drill string visible through the frame.
    for side in [-1.0_f32, 1.0] {
        mesh.paint(Material::Metal);
        mesh.beam([side * 0.22, -0.18, 0.08], [side * 0.22, 0.18, 0.08], 0.025, 0.025);
        for end in [-1.0_f32, 1.0] {
            mesh.paint(Material::Hull);
            mesh.beam([side * 0.32, end * 0.26, -0.29], [side * 0.15, end * 0.11, 0.35], 0.048, 0.048);
            mesh.paint(Material::Metal);
            mesh.beam([side * 0.31, end * 0.25, -0.26], [side * 0.22, 0.0, 0.08], 0.022, 0.022);
        }
    }
    mesh.paint(Material::Hull);
    mesh.bevel([-0.22, -0.16, 0.32], [0.22, 0.16, 0.41], 0.035);
    mesh.paint(Material::Trim);
    mesh.bevel([-0.21, -0.145, 0.41], [0.21, 0.145, 0.48], 0.035);
    mesh.paint(Material::Glow);
    mesh.block([-0.13, -0.035, 0.48], [0.13, 0.035, 0.49]);
}

/// A quayside jib leaves the ship visible alongside the covered workshop.
pub fn naval_factory_t2(mesh: &mut MeshBuilder) {
    mesh.piers();
    mesh.slip_roof(-1.0, 0.36, 0.2);
    mesh.paint(Material::Hull);
    mesh.frustum([0.32, -0.4], [-0.32, 0.06], [0.095, 0.07], 8);
    mesh.paint(Material::Trim);
    mesh.bevel([0.22, -0.49, 0.06], [0.42, -0.28, 0.19], 0.025);
    mesh.beam([0.32, -0.32, 0.13], [0.12, 0.13, 0.37], 0.04, 0.034);
    mesh.paint(Material::Metal);
    mesh.beam([0.32, -0.43, 0.17], [0.32, -0.37, 0.35], 0.021, 0.021);
    mesh.beam([0.32, -0.37, 0.35], [0.12, 0.13, 0.37], 0.013, 0.013);
    mesh.block([0.11, 0.12, 0.16], [0.13, 0.14, 0.37]);
    mesh.paint(Material::Trim);
    mesh.bevel([0.075, 0.09, 0.12], [0.165, 0.17, 0.17], 0.01);
    mesh.paint(Material::Glow);
    mesh.moving(motion::PULSE, [0.0; 3], |mesh| mesh.block([0.10, 0.12, 0.11], [0.14, 0.14, 0.12]));
}

/// Paired truss girders carry a transfer trolley across the T3 slip.
pub fn naval_factory_t3(mesh: &mut MeshBuilder) {
    mesh.piers();
    mesh.slip_roof(-1.0, 0.25, 0.22);
    mesh.slip_roof(1.0, 0.25, 0.22);
    for x in [-0.14_f32, 0.14] {
        mesh.paint(Material::Metal);
        for y in [-0.41_f32, 0.41] {
            mesh.bevel([x - 0.045, y - 0.045, -0.32], [x + 0.045, y + 0.045, 0.24], 0.012);
        }
        mesh.block([x - 0.035, -0.45, 0.22], [x + 0.035, 0.45, 0.26]);
        mesh.paint(Material::Trim);
        mesh.block([x - 0.04, -0.45, 0.38], [x + 0.04, 0.45, 0.42]);
        for y in [-0.42_f32, -0.14, 0.14] {
            mesh.beam([x, y, 0.39], [x, y + 0.14, 0.24], 0.018, 0.018);
            mesh.beam([x, y + 0.14, 0.24], [x, y + 0.28, 0.39], 0.018, 0.018);
        }
    }
    // Park the trolley toward the pier, clear of the hull taking shape below.
    mesh.paint(Material::Hull);
    mesh.bevel([-0.19, 0.13, 0.41], [0.19, 0.31, 0.47], 0.02);
    mesh.bevel([-0.085, 0.14, 0.24], [0.085, 0.29, 0.42], 0.018);
    mesh.paint(Material::Glass);
    mesh.block([-0.07, 0.134, 0.29], [0.07, 0.145, 0.365]);
    mesh.lit_seawalls();
    // A control tower on the north pier, by the gantry.
    mesh.paint(Material::Hull);
    mesh.frustum([0.0, 0.44], [-0.32, 0.44], [0.055, 0.045], 6);
    mesh.paint(Material::Glow);
    mesh.frustum([0.0, 0.44], [0.44, 0.5], [0.06, 0.055], 6);
}

/// A single service bench along the north side leaves the work visible from the south.
pub fn factory_t2_support(mesh: &mut MeshBuilder) {
    mesh.factory_floor();
    mesh.apron_bands(0.32);
    mesh.between_aprons(|mesh| {
        mesh.paint(Material::Hull);
        mesh.bevel([-0.45, 0.25, -0.44], [0.45, 0.49, -0.02], 0.045);
        mesh.paint(Material::Trim);
        mesh.bevel([-0.44, 0.24, -0.025], [0.44, 0.485, 0.05], 0.025);
        // A tall tool rack stands over the bench on the other side, so that its outline is not the
        // T1 factory's.
        mesh.paint(Material::Hull);
        for x in [-0.34_f32, 0.34] {
            mesh.bevel([x - 0.05, -0.47, -0.44], [x + 0.05, -0.38, 0.3], 0.015);
        }
        mesh.paint(Material::Trim);
        mesh.bevel([-0.43, -0.49, 0.28], [0.43, -0.36, 0.42], 0.025);
        // An inset tool chest faces the workpiece between the two arm pivots.
        mesh.paint(Material::Panel);
        mesh.block([-0.14, 0.24, -0.34], [0.14, 0.257, -0.10]);
        for side in [-1.0_f32, 1.0] {
            mesh.service_arm([side * 0.26, 0.36, 0.05], [-side * 0.13, -0.41]);
        }
        mesh.paint(Material::Metal);
        mesh.bevel([-0.40, -0.47, -0.44], [0.40, -0.36, -0.35], 0.024);
        mesh.paint(Material::Trim);
        for x in [-0.27_f32, 0.27] {
            mesh.bevel([x - 0.105, -0.48, -0.40], [x + 0.105, -0.35, -0.32], 0.018);
        }
    });
}

/// Four tool stations work in opposing pairs. Gaps between them break up the outer
/// silhouette and keep both the central workpiece and the two rollout ramps visible.
pub fn factory_t3_support(mesh: &mut MeshBuilder) {
    mesh.factory_floor();
    mesh.apron_bands(0.32);
    mesh.between_aprons(|mesh| {
        for x in [-0.28_f32, 0.28] {
            for side in [-1.0_f32, 1.0] {
                let y = side * 0.35;
                mesh.paint(Material::Panel);
                mesh.bevel([x - 0.17, y - 0.145, -0.44], [x + 0.17, y + 0.145, -0.30], 0.04);
                mesh.paint(Material::Hull);
                mesh.bevel([x - 0.15, y - 0.13, -0.30], [x + 0.15, y + 0.13, 0.04], 0.05);
                mesh.paint(Material::Trim);
                mesh.bevel([x - 0.145, y - 0.125, 0.035], [x + 0.145, y + 0.125, 0.12], 0.027);
                mesh.service_arm([x, y, 0.12], [-x * 0.44, -side * 0.275]);
            }
        }
    });
}

/// A low flight-line bench. Both tools and the pressure receivers are on the west edge.
pub fn air_factory_t2_support(mesh: &mut MeshBuilder) {
    mesh.air_deck();
    mesh.service_wall(-1.0);
    for y in [-0.29_f32, 0.29] {
        mesh.service_arm([-0.42, y, -0.27], [0.32, -y * 0.42]);
    }
    for y in [-0.09_f32, 0.09] {
        mesh.paint(Material::Hull);
        mesh.frustum([-0.40, y], [-0.27, -0.02], [0.084, 0.084], 10);
        mesh.paint(Material::Trim);
        mesh.frustum([-0.40, y], [-0.02, 0.04], [0.084, 0.054], 10);
    }
    // A broken guide stripe marks the open approach opposite the bench.
    mesh.paint(Material::Trim);
    for y in [-0.28_f32, 0.0, 0.28] {
        mesh.block([0.355, y - 0.11, -0.44], [0.475, y + 0.11, -0.432]);
    }
}

/// Four independent tool stations leave the sides of the central lift pad open.
pub fn air_factory_t3_support(mesh: &mut MeshBuilder) {
    mesh.air_deck();
    for side in [-1.0_f32, 1.0] {
        for end in [-1.0_f32, 1.0] {
            let at = [side * 0.36, end * 0.32];
            mesh.paint(Material::Hull);
            mesh.frustum(at, [-0.44, -0.22], [0.14, 0.12], 10);
            mesh.paint(Material::Trim);
            mesh.frustum(at, [-0.22, -0.14], [0.125, 0.115], 10);
            mesh.service_arm([at[0], at[1], -0.14], [-side * 0.19, -end * 0.15]);
        }
    }
    // Glazing on the booth faces the aircraft; its roof reads from the overhead camera.
    mesh.service_block([0.40, 0.5]);
    mesh.paint(Material::Hull);
    mesh.bevel([-0.16, 0.35, -0.27], [0.16, 0.495, 0.02], 0.025);
    mesh.paint(Material::Glass);
    mesh.block([-0.13, 0.344, -0.09], [0.13, 0.355, -0.015]);
    mesh.paint(Material::Trim);
    mesh.bevel([-0.18, 0.32, 0.015], [0.18, 0.498, 0.075], 0.021);
}

/// An outfitting shed beside the slip. The south pier stays low and open.
pub fn naval_factory_t2_support(mesh: &mut MeshBuilder) {
    mesh.piers();
    mesh.service_deck(0.34);
    mesh.paint(Material::Hull);
    mesh.bevel([-0.45, 0.28, -0.32], [0.02, 0.49, -0.06], 0.035);
    mesh.paint(Material::Trim);
    mesh.bevel([-0.46, 0.27, -0.07], [0.03, 0.495, 0.0], 0.022);
    mesh.paint(Material::Panel);
    for x in [-0.33_f32, -0.13] {
        mesh.block([x - 0.075, 0.273, -0.27], [x + 0.075, 0.286, -0.11]);
    }
    mesh.finger_pier(-0.26, -1.0, [0.2, 0.16]);
    mesh.finger_pier(0.26, 1.0, [-0.2, -0.16]);
}

/// Tall lifting towers face one another across the ship. The four corner tools reach in below them.
pub fn naval_factory_t3_support(mesh: &mut MeshBuilder) {
    mesh.piers();
    mesh.lit_seawalls();
    for side in [-1.0_f32, 1.0] {
        let y = side * 0.37;
        mesh.service_deck(if side < 0.0 { -0.42 } else { 0.34 });
        mesh.paint(Material::Panel);
        mesh.bevel([-0.20, y - 0.126, -0.32], [0.20, y + 0.126, -0.16], 0.033);
        mesh.paint(Material::Hull);
        for x in [-0.12_f32, 0.12] {
            mesh.beam([x, y, -0.16], [x * 0.61, y - side * 0.04, 0.25], 0.050, 0.045);
        }
        mesh.paint(Material::Trim);
        mesh.bevel([-0.155, y - 0.095, 0.22], [0.155, y + 0.095, 0.35], 0.038);
        // The lifting head projects over the water beside the ship.
        mesh.paint(Material::Metal);
        mesh.beam([0.0, y, 0.28], [0.0, side * 0.19, 0.24], 0.044, 0.042);
        mesh.block([-0.031, side * 0.19 - 0.03, 0.015], [0.031, side * 0.19 + 0.03, 0.24]);
    }
    for x in [-0.28_f32, 0.28] {
        for side in [-1.0_f32, 1.0] {
            mesh.finger_pier(x, side, [-x * 0.55, -side * 0.14]);
        }
    }
}

pub fn torpedo_launcher(mesh: &mut MeshBuilder) {
    mesh.torpedo_turret(0.3, 0.06, &[0.0]);
}

/// Two pods of tubes either side of a cupola with a sonar mast.
pub fn torpedo_launcher_t2(mesh: &mut MeshBuilder) {
    mesh.torpedo_turret(0.4, 0.06, &[-0.2, 0.2]);
    mesh.paint(Material::Hull);
    mesh.frustum([0.0, -0.12], [0.06, 0.22], [0.1, 0.08], 8);
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, -0.12], [0.22, 0.44], [0.022, 0.016], 6);
    mesh.paint(Material::Glow);
    mesh.block([-0.035, -0.155, 0.42], [0.035, -0.085, 0.47]);
}

pub fn radar_t2(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Hull);
    mesh.frustum([0.0, 0.0], [-0.5, -0.4], [0.44, 0.38], 6);
    mesh.paint(Material::Trim);
    mesh.bevel([-0.34, -0.32, -0.4], [-0.08, -0.06, -0.2], 0.02);
    mesh.bevel([0.08, 0.06, -0.4], [0.34, 0.32, -0.2], 0.02);
    mesh.paint(Material::Metal);
    for (x, y) in [(-1.0_f32, -1.0_f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        mesh.beam([x * 0.15, y * 0.15, -0.4], [x * 0.04, y * 0.04, 0.26], 0.014, 0.014);
    }
    for z in [-0.22_f32, -0.02, 0.16] {
        let half = 0.15 - (z + 0.4) / 0.66 * 0.11;
        mesh.block([-half, -half, z], [half, half, z + 0.02]);
    }
    // Two antennas crossing, which turn together.
    mesh.paint(Material::Trim);
    mesh.moving(motion::SPIN, [0.0; 3], |mesh| {
        mesh.cuboid(
            [Vec3::new(-0.4, -0.06, 0.26), Vec3::new(0.4, -0.06, 0.26), Vec3::new(0.4, 0.03, 0.26), Vec3::new(-0.4, 0.03, 0.26)],
            [Vec3::new(-0.4, 0.05, 0.5), Vec3::new(0.4, 0.05, 0.5), Vec3::new(0.4, 0.14, 0.5), Vec3::new(-0.4, 0.14, 0.5)],
        );
        mesh.cuboid(
            [Vec3::new(-0.06, -0.4, 0.26), Vec3::new(0.03, -0.4, 0.26), Vec3::new(0.03, 0.4, 0.26), Vec3::new(-0.06, 0.4, 0.26)],
            [Vec3::new(0.05, -0.4, 0.5), Vec3::new(0.14, -0.4, 0.5), Vec3::new(0.14, 0.4, 0.5), Vec3::new(0.05, 0.4, 0.5)],
        );
    });
}

pub fn sonar_t2(mesh: &mut MeshBuilder) {
    let float = [[-0.15, -0.27], [0.15, -0.27], [0.3, 0.0], [0.15, 0.27], [-0.15, 0.27], [-0.3, 0.0]];
    mesh.paint(Material::Hull);
    mesh.prism(&float, [-0.5, -0.3], [0.85, 1.0]);
    mesh.paint(Material::Trim);
    mesh.prism(&float, [-0.3, -0.26], [0.98, 0.9]);
    // Three outrigger pontoons on booms, each with a team-colored cap.
    for index in 0..3 {
        let angle = 0.52 + index as f32 / 3.0 * std::f32::consts::TAU;
        let (x, y) = (angle.cos() * 0.36, angle.sin() * 0.36);
        mesh.paint(Material::Metal);
        mesh.beam([angle.cos() * 0.2, angle.sin() * 0.2, -0.36], [x, y, -0.36], 0.025, 0.02);
        mesh.paint(Material::Hull);
        mesh.frustum([x, y], [-0.5, -0.32], [0.12, 0.1], 8);
        mesh.paint(Material::Trim);
        mesh.frustum([x, y], [-0.32, -0.29], [0.1, 0.09], 8);
    }
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, 0.0], [-0.26, 0.36], [0.05, 0.035], 6);
    mesh.paint(Material::Glow);
    mesh.moving(motion::PULSE, [0.0; 3], |mesh| {
        for z in [-0.06_f32, 0.08, 0.22] {
            mesh.frustum([0.0, 0.0], [z, z + 0.04], [0.15, 0.15], 10);
        }
    });
    mesh.paint(Material::Trim);
    mesh.ball([0.0, 0.0, 0.41], 0.08, 8, 4);
}

pub fn sonar_t3(mesh: &mut MeshBuilder) {
    let float = [[-0.13, -0.32], [0.13, -0.32], [0.32, -0.13], [0.32, 0.13], [0.13, 0.32], [-0.13, 0.32], [-0.32, 0.13], [-0.32, -0.13]];
    mesh.paint(Material::Hull);
    mesh.prism(&float, [-0.5, -0.3], [0.85, 1.0]);
    mesh.paint(Material::Trim);
    mesh.prism(&float, [-0.3, -0.26], [0.98, 0.9]);
    // Four outrigger pontoons on booms, each with a team-colored cap.
    for index in 0..4 {
        let angle = std::f32::consts::FRAC_PI_4 + index as f32 / 4.0 * std::f32::consts::TAU;
        let (x, y) = (angle.cos() * 0.4, angle.sin() * 0.4);
        mesh.paint(Material::Metal);
        mesh.beam([angle.cos() * 0.24, angle.sin() * 0.24, -0.36], [x, y, -0.36], 0.025, 0.02);
        mesh.paint(Material::Hull);
        mesh.frustum([x, y], [-0.5, -0.32], [0.1, 0.085], 8);
        mesh.paint(Material::Trim);
        mesh.frustum([x, y], [-0.32, -0.29], [0.085, 0.075], 8);
    }
    // Hydrophone booms between the pontoons, leaning out over the water.
    mesh.paint(Material::Metal);
    for index in 0..4 {
        let angle = index as f32 / 4.0 * std::f32::consts::TAU;
        mesh.beam([angle.cos() * 0.26, angle.sin() * 0.26, -0.27], [angle.cos() * 0.44, angle.sin() * 0.44, -0.42], 0.015, 0.012);
    }
    // Twin masts, each with its stack of pulsing rings, either side of a central dome.
    for x in [-0.15_f32, 0.15] {
        mesh.paint(Material::Metal);
        mesh.frustum([x, 0.0], [-0.26, 0.3], [0.04, 0.03], 6);
        mesh.paint(Material::Glow);
        mesh.moving(motion::PULSE, [x, 0.0, 0.0], |mesh| {
            for z in [-0.04_f32, 0.1] {
                mesh.frustum([x, 0.0], [z, z + 0.035], [0.1, 0.1], 10);
            }
        });
        mesh.paint(Material::Trim);
        mesh.ball([x, 0.0, 0.34], 0.055, 8, 4);
    }
    mesh.paint(Material::Hull);
    mesh.ball([0.0, 0.0, -0.22], 0.12, 10, 5);
}

/// The T2's gun: two thick barrels out of a broad, sloped gun house between armored cheeks. It is
/// squeezed into its box (`T2_POINT_DEFENSE_REACH`).
pub fn point_defense_t2(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Hull);
    mesh.prism(&[[-0.36, -0.46], [0.36, -0.46], [0.41, -0.1], [0.3, 0.34], [-0.3, 0.34], [-0.41, -0.1]], [0.15, 0.62], [1.0, 0.86]);
    for x in [-0.44_f32, 0.44] {
        mesh.bevel([x - 0.055, -0.34, 0.16], [x + 0.055, 0.22, 0.5], 0.03);
    }
    mesh.paint(Material::Trim);
    mesh.prism(&[[-0.24, -0.35], [0.24, -0.35], [0.28, -0.09], [0.2, 0.19], [-0.2, 0.19], [-0.28, -0.09]], [0.615, 0.645], [1.0, 0.94]);
    for x in [-0.14_f32, 0.14] {
        mesh.paint(Material::Metal);
        mesh.moving(motion::RECOIL, [x, 0.26, 0.37], |mesh| {
            mesh.body(x, &[[0.26, 0.092, 0.092, 0.37], [0.5, 0.086, 0.086, 0.37]], 8);
            mesh.body(x, &[[0.5, 0.064, 0.064, 0.37], [0.8, 0.058, 0.058, 0.37]], 8);
            mesh.block([x - 0.078, 0.72, 0.298], [x + 0.078, 0.82, 0.442]);
        });
        mesh.flash([x, 0.8, 0.37], 0.085);
    }
    mesh.paint(Material::Hull);
    mesh.bevel([-0.1, -0.26, 0.63], [0.1, -0.02, 0.76], 0.03);
    mesh.paint(Material::Glow);
    mesh.block([-0.075, -0.02, 0.675], [0.075, -0.008, 0.72]);
}

/// On its emplacement's turntable: a sloped casemate between trunnion braces, an
/// ammunition hoist behind, and a very long barrel laid low (drawn longer still by
/// `UnitLook::gun_reach`, overhanging the emplacement): a thick breech jacket, a fume
/// extractor, recoil cylinders, and a muzzle brake, all kicking back. Modeled in the bottom
/// of its box, as the look draws it over twice its emplacement's height, so that its
/// barrel is drawn as long raised as it is laid.
pub fn artillery_gun_t3(mesh: &mut MeshBuilder) {
    mesh.cuboid(
        [Vec3::new(-0.24, -0.36, -0.44), Vec3::new(0.24, -0.36, -0.44), Vec3::new(0.24, 0.06, -0.44), Vec3::new(-0.24, 0.06, -0.44)],
        [Vec3::new(-0.17, -0.3, -0.272), Vec3::new(0.17, -0.3, -0.272), Vec3::new(0.17, -0.02, -0.272), Vec3::new(-0.17, -0.02, -0.272)],
    );
    mesh.paint(Material::Hull);
    for x in [-0.27_f32, 0.27] {
        mesh.bevel([x - 0.04, -0.16, -0.44], [x + 0.04, 0.04, -0.236], 0.015);
    }
    mesh.bevel([-0.1, -0.44, -0.44], [0.1, -0.36, -0.308], 0.015);
    mesh.paint(Material::Metal);
    mesh.moving(motion::RECOIL, [0.0, -0.18, -0.32], |mesh| {
        mesh.beam([0.0, -0.18, -0.32], [0.0, 0.478, -0.226], 0.036, 0.028);
        mesh.beam([0.0, -0.18, -0.32], [0.0, 0.06, -0.286], 0.056, 0.044);
        mesh.beam([0.0, 0.22, -0.263], [0.0, 0.26, -0.257], 0.046, 0.036);
        mesh.beam([0.0, 0.418, -0.235], [0.0, 0.478, -0.226], 0.056, 0.044);
        for x in [-0.055_f32, 0.055] {
            mesh.beam([x, -0.12, -0.29], [x, 0.14, -0.253], 0.016, 0.012);
        }
    });
    mesh.flash([0.0, 0.485, -0.225], 0.07);
}

pub fn artillery_emplacement(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Hull);
    mesh.block([-0.5, -0.5, -0.5], [0.5, 0.5, -0.46]);
    // Revetments round the edge, sloping in.
    let wall = |mesh: &mut MeshBuilder, bottom: [[f32; 2]; 4], top: [[f32; 2]; 4]| {
        mesh.cuboid(bottom.map(|[x, y]| Vec3::new(x, y, -0.46)), top.map(|[x, y]| Vec3::new(x, y, -0.36)));
    };
    for side in [-1.0_f32, 1.0] {
        let (outer, inner, top_outer, top_inner) = (0.5 * side, 0.4 * side, 0.47 * side, 0.42 * side);
        wall(&mut *mesh, [[-0.5, outer], [0.5, outer], [0.5, inner], [-0.5, inner]], [[-0.47, top_outer], [0.47, top_outer], [0.47, top_inner], [-0.47, top_inner]]);
        wall(&mut *mesh, [[outer, -0.4], [inner, -0.4], [inner, 0.4], [outer, 0.4]], [[top_outer, -0.4], [top_inner, -0.4], [top_inner, 0.4], [top_outer, 0.4]]);
    }
    // Bunkers at the corners, with team-colored roofs and a light each.
    for (x, y) in [(-0.39_f32, -0.39_f32), (0.39, -0.39), (-0.39, 0.39), (0.39, 0.39)] {
        mesh.paint(Material::Hull);
        mesh.bevel([x - 0.08, y - 0.08, -0.46], [x + 0.08, y + 0.08, -0.33], 0.02);
        mesh.paint(Material::Trim);
        mesh.block([x - 0.07, y - 0.07, -0.33], [x + 0.07, y + 0.07, -0.31]);
        mesh.paint(Material::Glow);
        mesh.block([x - x.signum() * 0.09, y - 0.015, -0.4], [x - x.signum() * 0.08, y + 0.015, -0.37]);
    }
    // The turntable, in team colors, and rails bringing shells to it from the back.
    mesh.paint(Material::Trim);
    mesh.frustum([0.0, 0.0], [-0.46, -0.41], [0.32, 0.31], 16);
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, 0.0], [-0.41, -0.4], [0.27, 0.27], 16);
    for x in [-0.05_f32, 0.05] {
        mesh.block([x - 0.012, -0.4, -0.46], [x + 0.012, -0.3, -0.445]);
    }
}

/// The Bombard's fortress: a keep of plate in three steps, buttressed on every side, between four
/// square bastions as tall as a factory, each with a furnace alight behind its slits and a stack
/// at its back, and on its roof the turntable for the gun (`bombard_gun`).
pub fn bombard_keep(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Hull);
    mesh.block([-0.5, -0.5, -0.5], [0.5, 0.5, -0.45]);
    let step = |mesh: &mut MeshBuilder, half: f32, cut: f32, z: [f32; 2], lean: f32| {
        let [near, far] = [half - cut, half];
        mesh.prism(&[[-near, -far], [near, -far], [far, -near], [far, near], [near, far], [-near, far], [-far, near], [-far, -near]], z, [1.0, lean]);
    };
    step(&mut *mesh, 0.43, 0.08, [-0.45, -0.27], 0.9);
    step(&mut *mesh, 0.375, 0.09, [-0.27, -0.15], 0.93);
    // The team's color round the top of the first step, and a line of fire under the roof.
    mesh.paint(Material::Trim);
    step(&mut *mesh, 0.4, 0.076, [-0.31, -0.262], 1.0);
    mesh.paint(Material::Glow);
    step(&mut *mesh, 0.352, 0.084, [-0.15, -0.138], 1.0);
    mesh.paint(Material::Metal);
    step(&mut *mesh, 0.365, 0.088, [-0.138, -0.118], 0.97);
    // Three buttresses a side, stepping down from the roof to the ground.
    mesh.paint(Material::Hull);
    for (along, across) in [([1.0_f32, 0.0_f32], [0.0_f32, 1.0_f32]), ([0.0, 1.0], [1.0, 0.0])] {
        for side in [-1.0_f32, 1.0] {
            for at in [-0.17_f32, 0.0, 0.17] {
                let corner = |out: f32, wide: f32, z: f32| Vec3::new(along[0] * (at + wide) + across[0] * out * side, along[1] * (at + wide) + across[1] * out * side, z);
                let quad = |inner: f32, outer: f32, z: f32| [corner(inner, -0.032, z), corner(inner, 0.032, z), corner(outer, 0.032, z), corner(outer, -0.032, z)];
                mesh.cuboid(quad(0.33, 0.49, -0.45), quad(0.33, 0.385, -0.17));
            }
        }
    }
    for (x, y) in [(-0.385_f32, -0.385_f32), (0.385, -0.385), (-0.385, 0.385), (0.385, 0.385)] {
        let (out_x, out_y) = (x.signum(), y.signum());
        mesh.paint(Material::Hull);
        mesh.bevel([x - 0.112, y - 0.112, -0.45], [x + 0.112, y + 0.112, -0.2], 0.03);
        mesh.bevel([x - 0.09, y - 0.09, -0.2], [x + 0.09, y + 0.09, 0.02], 0.024);
        mesh.paint(Material::Metal);
        mesh.block([x - 0.1, y - 0.1, 0.02], [x + 0.1, y + 0.1, 0.045]);
        // An open furnace on its roof, behind a grate, between four corner blocks.
        mesh.paint(Material::Glow);
        mesh.block([x - 0.05, y - 0.05, 0.045], [x + 0.05, y + 0.05, 0.05]);
        mesh.paint(Material::Metal);
        for bar in [-0.034_f32, 0.0, 0.034] {
            mesh.block([x + bar - 0.007, y - 0.066, 0.045], [x + bar + 0.007, y + 0.066, 0.066]);
        }
        for edge in [-0.066_f32, 0.066] {
            mesh.block([x - 0.074, y + edge - 0.01, 0.045], [x + 0.074, y + edge + 0.01, 0.072]);
            mesh.block([x + edge - 0.01, y - 0.066, 0.045], [x + edge + 0.01, y + 0.066, 0.072]);
        }
        for (at_x, at_y) in [(-0.076_f32, -0.076_f32), (0.076, -0.076), (-0.076, 0.076), (0.076, 0.076)] {
            mesh.paint(Material::Hull);
            mesh.block([x + at_x - 0.03, y + at_y - 0.03, 0.045], [x + at_x + 0.03, y + at_y + 0.03, 0.115]);
            mesh.paint(Material::Trim);
            mesh.block([x + at_x - 0.028, y + at_y - 0.028, 0.115], [x + at_x + 0.028, y + at_y + 0.028, 0.121]);
        }
        // Slits with the furnace behind them, on the two faces that look out.
        mesh.paint(Material::Glow);
        for z in [-0.13_f32, -0.055] {
            mesh.block([x + out_x * 0.088 - 0.004, y - 0.055, z], [x + out_x * 0.088 + 0.004, y + 0.055, z + 0.028]);
            mesh.block([x - 0.055, y + out_y * 0.088 - 0.004, z], [x + 0.055, y + out_y * 0.088 + 0.004, z + 0.028]);
        }
        // Its stack, hot at the mouth.
        let (stack_x, stack_y) = (x + out_x * 0.07, y - out_y * 0.135);
        mesh.paint(Material::Metal);
        mesh.frustum([stack_x, stack_y], [-0.45, 0.2], [0.034, 0.024], 8);
        mesh.frustum([stack_x, stack_y], [0.16, 0.2], [0.032, 0.032], 8);
        mesh.paint(Material::Glow);
        mesh.frustum([stack_x, stack_y], [0.2, 0.206], [0.02, 0.02], 8);
    }
    // The turntable.
    mesh.paint(Material::Trim);
    mesh.frustum([0.0, 0.0], [-0.118, -0.095], [0.315, 0.31], 16);
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, 0.0], [-0.095, -0.08], [0.285, 0.28], 16);
    mesh.detail(|mesh| {
        // Bolts round the turntable, doors at the foot of the keep, lamps, and ladders up the bastions.
        mesh.paint(Material::Metal);
        for index in 0..16 {
            let (sin, cos) = (index as f32 / 16.0 * std::f32::consts::TAU).sin_cos();
            mesh.block([cos * 0.298 - 0.008, sin * 0.298 - 0.008, -0.096], [cos * 0.298 + 0.008, sin * 0.298 + 0.008, -0.086]);
        }
        for side in [-1.0_f32, 1.0] {
            for at in [-0.085_f32, 0.085] {
                mesh.paint(Material::Panel);
                mesh.block([at - 0.036, side * 0.425 - 0.01, -0.45], [at + 0.036, side * 0.425 + 0.01, -0.34]);
                mesh.block([side * 0.425 - 0.01, at - 0.036, -0.45], [side * 0.425 + 0.01, at + 0.036, -0.34]);
                mesh.paint(Material::Glow);
                mesh.block([at - 0.02, side * 0.43 - 0.01, -0.335], [at + 0.02, side * 0.43 + 0.01, -0.325]);
            }
            for x in [-0.385_f32, 0.385] {
                mesh.paint(Material::Metal);
                for rail in [-0.018_f32, 0.018] {
                    mesh.rod([x + rail, side * 0.494, -0.45], [x + rail, side * 0.479, 0.02], 0.004);
                }
            }
        }
    });
}

/// The Bombard's gun: one square barrel as thick as a house, banded and stepped down from a breech
/// like a bank vault's door, hung between two walls of plate, with four recoil cylinders about it,
/// a counterweight behind and a muzzle block at its end. Modeled low, as the other installations'
/// guns are, for the simulation to raise.
pub fn bombard_gun(mesh: &mut MeshBuilder) {
    // The walls it hangs between, each a slab leaning in, the team's color on its back.
    for side in [-1.0_f32, 1.0] {
        let at = |out: f32, y: f32, z: f32| Vec3::new(side * out, y, z);
        mesh.paint(Material::Hull);
        mesh.cuboid([at(0.15, -0.17, -0.3), at(0.27, -0.17, -0.3), at(0.27, 0.15, -0.3), at(0.15, 0.15, -0.3)], [at(0.15, -0.12, -0.04), at(0.22, -0.12, -0.04), at(0.22, 0.02, -0.04), at(0.15, 0.02, -0.04)]);
        mesh.paint(Material::Trim);
        mesh.cuboid([at(0.158, -0.11, -0.045), at(0.212, -0.11, -0.045), at(0.212, 0.01, -0.045), at(0.158, 0.01, -0.045)], [at(0.165, -0.1, -0.025), at(0.205, -0.1, -0.025), at(0.205, 0.0, -0.025), at(0.165, 0.0, -0.025)]);
        // The trunnion's boss, and a furnace slit under it.
        mesh.paint(Material::Metal);
        mesh.beam([side * 0.2, -0.05, -0.13], [side * 0.262, -0.05, -0.13], 0.042, 0.042);
        mesh.paint(Material::Glow);
        mesh.cuboid([at(0.262, -0.12, -0.245), at(0.268, -0.12, -0.245), at(0.268, 0.09, -0.245), at(0.262, 0.09, -0.245)], [at(0.255, -0.12, -0.225), at(0.262, -0.12, -0.225), at(0.262, 0.09, -0.225), at(0.255, 0.09, -0.225)]);
    }
    mesh.paint(Material::Metal);
    mesh.block([-0.2, -0.19, -0.315], [0.2, 0.17, -0.29]);
    let pivot = [0.0, -0.05, -0.13];
    // A point along the barrel, `up` over its middle.
    let along = |y: f32, up: f32| [0.0, y, -0.13 + (y + 0.05) * 0.16 + up];
    mesh.moving(motion::RECOIL, pivot, |mesh| {
        // The breech, its door, and the counterweight.
        mesh.paint(Material::Hull);
        mesh.beam(along(-0.2, 0.0), along(0.06, 0.0), 0.138, 0.09);
        mesh.paint(Material::Metal);
        mesh.beam(along(-0.235, 0.0), along(-0.2, 0.0), 0.11, 0.07);
        mesh.paint(Material::Glow);
        mesh.beam(along(-0.24, 0.0), along(-0.235, 0.0), 0.045, 0.03);
        mesh.paint(Material::Hull);
        mesh.beam(along(-0.19, 0.1), along(-0.07, 0.1), 0.115, 0.026);
        // The team's color over the breech and the counterweight, the largest plates there are.
        mesh.paint(Material::Trim);
        mesh.beam(along(-0.187, 0.127), along(-0.073, 0.127), 0.111, 0.004);
        mesh.beam(along(-0.063, 0.091), along(0.055, 0.091), 0.13, 0.004);
        // The barrel, in two steps, with a band where each begins.
        mesh.paint(Material::Metal);
        mesh.beam(along(0.06, 0.0), along(0.26, 0.0), 0.108, 0.075);
        mesh.beam(along(0.26, 0.0), along(0.45, 0.0), 0.09, 0.063);
        mesh.paint(Material::Hull);
        for (y, half) in [(0.07_f32, 0.127_f32), (0.165, 0.122), (0.25, 0.119), (0.345, 0.104)] {
            mesh.beam(along(y, 0.0), along(y + 0.026, 0.0), half, half * 0.69);
            mesh.paint(Material::Trim);
            mesh.beam(along(y + 0.003, half * 0.69), along(y + 0.023, half * 0.69), half * 0.85, 0.004);
            mesh.paint(Material::Hull);
        }
        // Heat between the bands.
        mesh.paint(Material::Glow);
        for y in [0.118_f32, 0.212] {
            mesh.beam(along(y, 0.0), along(y + 0.012, 0.0), 0.111, 0.078);
        }
        // The muzzle block, slotted, in the team's color, and the bore, black.
        mesh.paint(Material::Hull);
        mesh.beam(along(0.42, 0.0), along(0.45, 0.0), 0.132, 0.092);
        mesh.beam(along(0.466, 0.0), along(0.484, 0.0), 0.132, 0.092);
        mesh.paint(Material::Trim);
        mesh.beam(along(0.423, 0.092), along(0.447, 0.092), 0.122, 0.006);
        mesh.paint(Material::Metal);
        mesh.beam(along(0.45, 0.0), along(0.466, 0.0), 0.1, 0.07);
        mesh.paint(Material::Glass);
        mesh.beam(along(0.482, 0.0), along(0.487, 0.0), 0.084, 0.058);
        // Four recoil cylinders about it.
        mesh.paint(Material::Metal);
        for x in [-0.095_f32, 0.095] {
            for up in [-0.09_f32, 0.09] {
                let beside = |y: f32| { let [_, y, z] = along(y, up); [x, y, z] };
                mesh.tube(beside(0.03), beside(0.24), 0.02);
            }
        }
    });
    mesh.flash([0.0, 0.5, -0.042], 0.13);
    mesh.detail(|mesh| {
        // Rungs up the walls' backs, and lamps on their fronts.
        for side in [-1.0_f32, 1.0] {
            mesh.paint(Material::Metal);
            for z in [-0.26_f32, -0.22, -0.18, -0.14, -0.1] {
                mesh.block([side * 0.19 - 0.02, -0.17 + (z + 0.3) * 0.19 - 0.006, z], [side * 0.19 + 0.02, -0.165 + (z + 0.3) * 0.19, z + 0.006]);
            }
            mesh.paint(Material::Glow);
            mesh.block([side * 0.2 - 0.016, 0.118, -0.25], [side * 0.2 + 0.016, 0.132, -0.235]);
        }
    });
}

/// An eight-sided base under a broader emitter than the T2's, ringed by eight secondary
/// emitters, one at each corner.
pub fn shield_generator_t3(mesh: &mut MeshBuilder) {
    let corner = |index: usize, radius: f32| {
        let angle = (index as f32 + 0.5) * std::f32::consts::FRAC_PI_4;
        [radius * angle.cos(), radius * angle.sin()]
    };
    let eight: Vec<[f32; 2]> = (0..8).map(|index| corner(index, 0.5)).collect();
    mesh.paint(Material::Hull);
    mesh.prism(&eight, [-0.5, -0.34], [1.0, 0.92]);
    mesh.paint(Material::Trim);
    mesh.frustum([0.0, 0.0], [-0.34, -0.28], [0.4, 0.37], 8);
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, 0.0], [-0.28, 0.14], [0.2, 0.15], 6);
    mesh.paint(Material::Trim);
    mesh.frustum([0.0, 0.0], [0.14, 0.3], [0.15, 0.37], 8);
    mesh.paint(Material::Glow);
    mesh.frustum([0.0, 0.0], [0.3, 0.46], [0.37, 0.12], 8);
    for index in 0..8 {
        let [x, y] = corner(index, 0.42);
        mesh.paint(Material::Hull);
        mesh.frustum([x, y], [-0.34, -0.06], [0.05, 0.04], 5);
        mesh.paint(Material::Glow);
        mesh.ball([x, y, -0.02], 0.055, 5, 3);
    }
}

pub fn fabricator_t3(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Hull);
    mesh.bevel([-0.48, -0.48, -0.5], [0.48, 0.48, -0.4], 0.03);
    // Four cooling fins in an X.
    mesh.paint(Material::Metal);
    for (x, y) in [(-1.0_f32, -1.0_f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        mesh.beam([x * 0.16, y * 0.16, -0.12], [x * 0.42, y * 0.42, -0.12], 0.03, 0.28);
    }
    // The core, armored in square plates with a line of light between each and the next, under
    // a team-colored cap in two steps.
    mesh.paint(Material::Glow);
    mesh.block([-0.28, -0.28, -0.4], [0.28, 0.28, 0.25]);
    mesh.paint(Material::Hull);
    for z in [-0.4_f32, -0.17, 0.06] {
        mesh.bevel([-0.3, -0.3, z], [0.3, 0.3, z + 0.13], 0.02);
    }
    mesh.paint(Material::Trim);
    mesh.bevel([-0.29, -0.29, 0.27], [0.29, 0.29, 0.36], 0.05);
    mesh.bevel([-0.17, -0.17, 0.36], [0.17, 0.17, 0.46], 0.05);
}

/// Four eight-sided pads, ringed in the team's color with a cross to land on, about a control
/// tower whose glass cab leans out over them.
pub fn airfield(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Hull);
    mesh.bevel([-0.5, -0.5, -0.5], [0.5, 0.5, -0.3], 0.1);
    for (x, y) in [(-0.25_f32, -0.25_f32), (0.25, -0.25), (-0.25, 0.25), (0.25, 0.25)] {
        let at = |radius: f32| -> Vec<[f32; 2]> {
            (0..8).map(|index| (index as f32 + 0.5) * std::f32::consts::FRAC_PI_4).map(|angle| [x + angle.cos() * radius, y + angle.sin() * radius]).collect()
        };
        mesh.paint(Material::Trim);
        mesh.prism(&at(0.22), [-0.3, -0.255], [1.0, 1.0]);
        mesh.paint(Material::Metal);
        mesh.prism(&at(0.165), [-0.255, -0.245], [1.0, 1.0]);
        mesh.paint(Material::Trim);
        mesh.block([x - 0.018, y - 0.1, -0.245], [x + 0.018, y + 0.1, -0.24]);
        mesh.block([x - 0.1, y - 0.018, -0.245], [x + 0.1, y + 0.018, -0.24]);
        // A light at the pad's outer corner.
        mesh.paint(Material::Glow);
        mesh.block([x * 1.68 - 0.02, y * 1.68 - 0.02, -0.3], [x * 1.68 + 0.02, y * 1.68 + 0.02, -0.26]);
    }
    mesh.paint(Material::Hull);
    mesh.bevel([-0.085, -0.085, -0.3], [0.085, 0.085, -0.12], 0.03);
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, 0.0], [-0.12, 0.2], [0.05, 0.04], 5);
    mesh.paint(Material::Glass);
    mesh.frustum([0.0, 0.0], [0.2, 0.34], [0.07, 0.12], 8);
    mesh.paint(Material::Trim);
    mesh.frustum([0.0, 0.0], [0.34, 0.39], [0.13, 0.09], 8);
    mesh.paint(Material::Glow);
    mesh.frustum([0.0, 0.0], [0.39, 0.5], [0.018, 0.01], 5);
}

pub fn anti_air_gun(mesh: &mut MeshBuilder) {
    mesh.anti_air_gun([0.0, 0.0, -0.1], 1.0);
}

/// The Field Rig's yard: a rig takes shape over a well of light, under a square gantry in the
/// team's color carried by four raking pylons, each with a welding arm reaching in.
pub fn rig_yard(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Hull);
    mesh.bevel([-0.5, -0.5, -0.5], [0.5, 0.5, -0.38], 0.1);
    mesh.paint(Material::Metal);
    mesh.bevel([-0.32, -0.32, -0.38], [0.32, 0.32, -0.34], 0.1);
    mesh.paint(Material::Glow);
    mesh.moving(motion::PULSE, [0.0; 3], |mesh| mesh.frustum([0.0, 0.0], [-0.34, -0.05], [0.22, 0.14], 8));
    for (x, y) in [(-1.0_f32, -1.0_f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        mesh.paint(Material::Hull);
        mesh.bevel([x * 0.4 - 0.09, y * 0.4 - 0.09, -0.38], [x * 0.4 + 0.09, y * 0.4 + 0.09, -0.2], 0.03);
        mesh.beam([x * 0.4, y * 0.4, -0.22], [x * 0.33, y * 0.33, 0.34], 0.045, 0.045);
        mesh.paint(Material::Metal);
        mesh.beam([x * 0.35, y * 0.35, 0.14], [x * 0.19, y * 0.19, 0.2], 0.022, 0.022);
        mesh.beam([x * 0.19, y * 0.19, 0.2], [x * 0.14, y * 0.14, 0.05], 0.018, 0.018);
        mesh.paint(Material::Glow);
        mesh.frustum([x * 0.137, y * 0.137], [0.0, 0.05], [0.012, 0.024], 5);
        mesh.paint(Material::Hull);
        mesh.bevel([x * 0.33 - 0.075, y * 0.33 - 0.075, 0.32], [x * 0.33 + 0.075, y * 0.33 + 0.075, 0.46], 0.025);
    }
    mesh.paint(Material::Trim);
    for side in [-0.33_f32, 0.33] {
        mesh.block([-0.26, side - 0.045, 0.34], [0.26, side + 0.045, 0.43]);
        mesh.block([side - 0.045, -0.26, 0.34], [side + 0.045, 0.26, 0.43]);
    }
}
