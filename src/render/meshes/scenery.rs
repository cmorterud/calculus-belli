//! What is no unit or building: trees and rocks, shots, smoke and fire, wrecks, and markers.

use super::*;

pub fn cube(mesh: &mut MeshBuilder) {
    mesh.block([-0.5; 3], [0.5; 3]);
}

pub fn footing(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Panel);
    mesh.block([-0.5, -0.5, -0.5], [0.5, 0.5, 0.5]);
}

pub fn apron(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Panel);
    mesh.block([-0.5, -0.5, -0.5], [0.5, 0.5, 0.1]);
    // The team's marks at the corners.
    mesh.paint(Material::Trim);
    for (x, y) in [(-1.0_f32, -1.0_f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let (corner_x, corner_y) = (0.47 * x, 0.47 * y);
        mesh.block([corner_x.min(corner_x - 0.16 * x), corner_y.min(corner_y - 0.04 * y), 0.1], [corner_x.max(corner_x - 0.16 * x), corner_y.max(corner_y - 0.04 * y), 0.5]);
        mesh.block([corner_x.min(corner_x - 0.04 * x), corner_y.min(corner_y - 0.16 * y), 0.1], [corner_x.max(corner_x - 0.04 * x), corner_y.max(corner_y - 0.16 * y), 0.5]);
    }
}

/// A tracer: a glowing slug along x, the way it flies, brightest at its nose.
/// A round's white-hot streak along x: drawn stretched out along its flight.
pub fn shell(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Glow);
    mesh.ball([0.0; 3], 0.5, 8, 4);
}

/// A round: a dark metal body along x, stepping in to its nose, with its base aglow.
pub fn round(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Metal);
    mesh.beam([-0.38, 0.0, 0.0], [0.2, 0.0, 0.0], 0.5, 0.5);
    mesh.beam([0.2, 0.0, 0.0], [0.38, 0.0, 0.0], 0.36, 0.36);
    mesh.beam([0.38, 0.0, 0.0], [0.5, 0.0, 0.0], 0.18, 0.18);
    mesh.paint(Material::Glow);
    mesh.beam([-0.5, 0.0, 0.0], [-0.38, 0.0, 0.0], 0.42, 0.42);
}

pub fn missile(mesh: &mut MeshBuilder) {
    mesh.beam([0.0, -0.5, 0.0], [0.0, 0.3, 0.0], 0.12, 0.12);
    mesh.beam([0.0, 0.3, 0.0], [0.0, 0.5, 0.0], 0.06, 0.06);
    mesh.block([-0.3, -0.5, -0.04], [0.3, -0.3, 0.04]);
    mesh.block([-0.04, -0.5, -0.3], [0.04, -0.3, 0.3]);
}

/// A ring of light about x, touching the sides of its box.
pub fn light_ring(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Glow);
    torus(mesh, [0.0; 3], Vec3::X, 0.45, 0.05, [20, 10]);
}

/// A ring about `axis` at `center`, `radius` to the middle of its tube, `tube` thick, in
/// `sides[0]` lengths of `sides[1]` faces.
fn torus(mesh: &mut MeshBuilder, center: [f32; 3], axis: Vec3, radius: f32, tube: f32, sides: [usize; 2]) {
    let across = axis.any_orthonormal_vector();
    let up = axis.cross(across);
    let middle = |index: usize| {
        let (sin, cos) = (index as f32 / sides[0] as f32 * std::f32::consts::TAU).sin_cos();
        (Vec3::from(center) + (across * cos + up * sin) * radius, across * cos + up * sin)
    };
    let at = |index: usize, side: usize| {
        let (point, out) = middle(index);
        let (sin, cos) = (side as f32 / sides[1] as f32 * std::f32::consts::TAU).sin_cos();
        point + (out * cos + axis * sin) * tube
    };
    mesh.round = true;
    for index in 0..sides[0] {
        for side in 0..sides[1] {
            let (next, over) = (index + 1, side + 1);
            let inside = (middle(index).0 + middle(next).0) * 0.5;
            mesh.face(&[at(index, side), at(next, side), at(next, over), at(index, over)], inside);
        }
    }
    mesh.round = false;
}

/// A smooth pod along y, banded, its tail a ring held on four struts where a Garrison missile has fins.
pub fn survey_missile(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Hull);
    mesh.body(0.0, &[[-0.46, 0.09, 0.09, 0.0], [-0.3, 0.16, 0.16, 0.0], [0.1, 0.19, 0.19, 0.0], [0.34, 0.14, 0.14, 0.0], [0.46, 0.07, 0.07, 0.0], [0.5, 0.0, 0.0, 0.0]], 8);
    mesh.paint(Material::Trim);
    mesh.body(0.0, &[[0.06, 0.2, 0.2, 0.0], [0.16, 0.195, 0.195, 0.0]], 8);
    mesh.paint(Material::Hull);
    torus(mesh, [0.0, -0.4, 0.0], Vec3::Y, 0.42, 0.06, [14, 5]);
    for [x, z] in [[1.0_f32, 0.0_f32], [0.0, 1.0]] {
        mesh.beam([x * -0.42, -0.4, z * -0.42], [x * 0.42, -0.4, z * 0.42], 0.025, 0.05);
    }
}

/// Two darts along y with a slot of light down the middle, braced across it at both ends.
pub fn breakers_missile(mesh: &mut MeshBuilder) {
    for side in [-1.0_f32, 1.0] {
        let x = side * 0.27;
        mesh.paint(Material::Hull);
        mesh.beam([x, -0.5, 0.0], [x, 0.22, 0.0], 0.11, 0.13);
        mesh.beam([x, 0.22, 0.0], [x * 0.86, 0.48, 0.0], 0.05, 0.06);
        mesh.paint(Material::Trim);
        mesh.block([x - 0.12, -0.12, -0.14], [x + 0.12, 0.02, 0.14]);
        mesh.paint(Material::Hull);
        mesh.block([side * 0.36 - 0.04, -0.5, -0.03], [side * 0.46 + 0.04, -0.22, 0.03]);
    }
    mesh.paint(Material::Metal);
    mesh.block([-0.27, -0.4, -0.04], [0.27, -0.3, 0.04]);
    mesh.block([-0.27, 0.08, -0.04], [0.27, 0.16, 0.04]);
    mesh.paint(Material::Glow);
    mesh.block([-0.05, -0.46, -0.05], [0.05, 0.12, 0.05]);
}

/// A pearl of light in a dark band, level.
pub fn survey_round(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Glow);
    mesh.ball([0.0; 3], 0.4, 8, 5);
    mesh.paint(Material::Hull);
    torus(mesh, [0.0; 3], Vec3::Z, 0.44, 0.06, [14, 5]);
}

/// Two dark slugs side by side along x, each stepping in to its nose, their bases aglow.
pub fn breakers_round(mesh: &mut MeshBuilder) {
    for side in [-1.0_f32, 1.0] {
        let y = side * 0.3;
        mesh.paint(Material::Metal);
        mesh.beam([-0.38, y, 0.0], [0.24, y, 0.0], 0.17, 0.24);
        mesh.beam([0.24, y, 0.0], [0.48, y * 0.85, 0.0], 0.08, 0.1);
        mesh.paint(Material::Glow);
        mesh.beam([-0.5, y, 0.0], [-0.38, y, 0.0], 0.14, 0.2);
    }
}

/// A broken pile: a few tilted slabs.
pub fn wreck(mesh: &mut MeshBuilder) {
    mesh.block([-0.5, -0.5, -0.5], [0.5, 0.5, -0.25]);
    mesh.beam([-0.4, -0.35, -0.2], [0.35, -0.1, 0.3], 0.14, 0.1);
    mesh.beam([0.25, 0.35, -0.2], [-0.2, 0.05, 0.15], 0.12, 0.09);
}

/// Scenery: bark and dead wood are painted as the body (the instance's hull color),
/// leaves in its own color, so that each tree can be tinted apart.
pub fn tree(mesh: &mut MeshBuilder) {
    mesh.moving(motion::SWAY, [0.0, 0.0, -0.5], |mesh| {
        mesh.paint(Material::Hull);
        mesh.frustum([0.0, 0.0], [-0.5, -0.24], [0.08, 0.06], 6);
        mesh.paint(Material::Trim);
        mesh.frustum([0.0, 0.0], [-0.36, 0.0], [0.5, 0.14], 8);
        mesh.frustum([0.0, 0.0], [-0.12, 0.24], [0.42, 0.1], 8);
        mesh.frustum([0.0, 0.0], [0.1, 0.5], [0.32, 0.0], 7);
    });
}

pub fn broadleaf(mesh: &mut MeshBuilder) {
    mesh.moving(motion::SWAY, [0.0, 0.0, -0.5], |mesh| {
        mesh.paint(Material::Hull);
        mesh.frustum([0.0, 0.0], [-0.5, -0.05], [0.09, 0.06], 6);
        mesh.beam([0.0, 0.0, -0.18], [0.17, 0.08, 0.02], 0.035, 0.035);
        mesh.beam([0.0, 0.0, -0.14], [-0.15, -0.07, 0.04], 0.03, 0.03);
        mesh.paint(Material::Trim);
        mesh.ball([0.0, 0.0, 0.12], 0.33, 8, 4);
        mesh.ball([0.17, 0.09, 0.02], 0.25, 7, 4);
        mesh.ball([-0.16, -0.07, 0.05], 0.26, 7, 4);
        mesh.ball([0.03, -0.18, 0.24], 0.22, 7, 4);
    });
}

pub fn palm(mesh: &mut MeshBuilder) {
    mesh.moving(motion::SWAY, [0.0, 0.0, -0.5], |mesh| {
        mesh.paint(Material::Hull);
        // A trunk curving up and over in four rings, narrowing as it goes.
        let trunk = [[0.0, 0.0, -0.46], [0.03, 0.0, -0.22], [0.08, 0.0, 0.02], [0.14, 0.0, 0.22]];
        for (index, pair) in trunk.windows(2).enumerate() {
            let half = 0.05 - index as f32 * 0.008;
            mesh.beam(pair[0], pair[1], half, half);
        }
        let crown = [0.14, 0.0, 0.24];
        mesh.ball(crown, 0.06, 6, 3);
        mesh.paint(Material::Trim);
        for index in 0..7 {
            let angle = 0.4 + index as f32 / 7.0 * std::f32::consts::TAU;
            let (x, y) = (angle.cos(), angle.sin());
            let mid = [crown[0] + x * 0.2, crown[1] + y * 0.2, crown[2] + 0.06];
            let tip = [crown[0] * 0.5 + x * 0.36, y * 0.42, crown[2] - 0.12];
            mesh.beam(crown, mid, 0.05, 0.012);
            mesh.beam(mid, tip, 0.04, 0.01);
        }
    });
}

pub fn shrub(mesh: &mut MeshBuilder) {
    mesh.moving(motion::SWAY, [0.0, 0.0, -0.5], |mesh| {
        mesh.ball([0.0, 0.0, -0.08], 0.4, 8, 4);
        mesh.ball([0.22, 0.14, -0.02], 0.27, 7, 3);
        mesh.ball([-0.22, 0.1, -0.06], 0.27, 7, 3);
        mesh.ball([0.02, -0.22, 0.02], 0.26, 7, 3);
    });
}

pub fn bush(mesh: &mut MeshBuilder) {
    mesh.moving(motion::SWAY, [0.0, 0.0, -0.5], |mesh| {
        mesh.mound([0.03, 0.05], 0.34, 0.92);
        mesh.mound([-0.24, -0.1], 0.25, 0.66);
        mesh.mound([0.2, -0.22], 0.26, 0.55);
    });
}

pub fn snag(mesh: &mut MeshBuilder) {
    mesh.moving(motion::SWAY, [0.0, 0.0, -0.5], |mesh| {
        mesh.paint(Material::Hull);
        mesh.frustum([0.0, 0.0], [-0.5, 0.32], [0.12, 0.05], 6);
        mesh.frustum([0.0, 0.0], [0.32, 0.42], [0.05, 0.0], 5);
        mesh.beam([0.0, 0.0, -0.05], [0.3, 0.06, 0.22], 0.03, 0.03);
        mesh.beam([0.0, 0.0, 0.08], [-0.26, -0.1, 0.3], 0.026, 0.026);
        mesh.beam([0.0, 0.0, 0.2], [0.06, 0.22, 0.38], 0.02, 0.02);
    });
}

pub fn boulder(mesh: &mut MeshBuilder) {
    let outline = [[-0.5, 0.0], [-0.32, -0.4], [0.08, -0.5], [0.44, -0.24], [0.5, 0.18], [0.2, 0.48], [-0.28, 0.42]];
    mesh.paint(Material::Hull);
    mesh.prism(&outline, [-0.5, -0.2], [0.78, 1.0]);
    mesh.prism(&outline, [-0.2, 0.16], [1.0, 0.8]);
    mesh.paint(Material::Trim);
    mesh.prism(&outline, [0.16, 0.5], [0.8, 0.36]);
}

pub fn grass_tuft(mesh: &mut MeshBuilder) {
    mesh.moving(motion::SWAY, [0.0, 0.0, -0.5], |mesh| {
        // Blades of uneven length fanning out every which way from one clump.
        for index in 0..7 {
            let angle = 0.5 + index as f32 * 2.4;
            let (x, y) = (angle.cos(), angle.sin());
            let reach = 0.22 + 0.07 * (index % 4) as f32;
            mesh.beam([x * 0.03, y * 0.03, -0.47], [x * reach, y * reach, 0.44 - 0.12 * (index % 3) as f32], 0.05, 0.012);
        }
    });
}

pub fn flower(mesh: &mut MeshBuilder) {
    mesh.moving(motion::SWAY, [0.0, 0.0, -0.5], |mesh| {
        let heads = [[0.18, 0.05, 0.36], [-0.12, 0.16, 0.3], [-0.06, -0.2, 0.4]];
        for head in heads {
            mesh.beam([0.0, 0.0, -0.47], head, 0.03, 0.03);
        }
        mesh.paint(Material::Hull);
        for head in heads {
            mesh.ball(head, 0.07, 5, 2);
        }
    });
}

pub fn pebble(mesh: &mut MeshBuilder) {
    let outline = [[-0.5, -0.1], [-0.2, -0.45], [0.3, -0.35], [0.5, 0.1], [0.15, 0.48], [-0.35, 0.35]];
    mesh.prism(&outline, [-0.5, 0.1], [0.85, 1.0]);
    mesh.prism(&outline, [0.1, 0.5], [1.0, 0.4]);
}

pub fn reed(mesh: &mut MeshBuilder) {
    mesh.moving(motion::SWAY, [0.0, 0.0, -0.5], |mesh| {
        let tops = [[0.12, 0.04, 0.44], [-0.1, 0.12, 0.38], [0.02, -0.14, 0.47], [-0.16, -0.06, 0.3]];
        for top in tops {
            mesh.beam([top[0] * 0.3, top[1] * 0.3, -0.47], top, 0.025, 0.025);
        }
        mesh.paint(Material::Hull);
        for top in tops.iter().take(2) {
            mesh.beam([top[0] * 0.95, top[1] * 0.95, top[2] - 0.16], [top[0], top[1], top[2] - 0.02], 0.045, 0.045);
        }
    });
}

pub fn pod_petal(mesh: &mut MeshBuilder) {
    // A side of a square pod narrowing to its nose: the plate's outer face runs from
    // its foot along y = -0.5 up and in to y = -0.17 under the cap, and it is this
    // thick inward. Its four sides meet edge to edge.
    let (foot, top, thick) = (0.5_f32, 0.17_f32, 0.07_f32);
    let plate = |mesh: &mut MeshBuilder, z: [f32; 2], inset: f32| {
        let at = |z: f32| foot + (top - foot) * (z + 0.5);
        let (low, high) = (at(z[0]) - inset, at(z[1]) - inset);
        let outer = [Vec3::new(-low, -low, z[0]), Vec3::new(low, -low, z[0]), Vec3::new(high, -high, z[1]), Vec3::new(-high, -high, z[1])];
        let inner = outer.map(|corner| corner + Vec3::new(0.0, thick, 0.0));
        mesh.cuboid([outer[0], outer[1], inner[1], inner[0]], [outer[3], outer[2], inner[2], inner[3]]);
    };
    // The scorched heat shield at its foot, the armor, the team's band, and armor again.
    mesh.paint(Material::Metal);
    plate(mesh, [-0.5, -0.36], 0.0);
    mesh.paint(Material::Hull);
    plate(mesh, [-0.36, 0.02], 0.0);
    mesh.paint(Material::Trim);
    plate(mesh, [0.02, 0.16], 0.0);
    mesh.paint(Material::Hull);
    plate(mesh, [0.16, 0.42], 0.0);
    // A rib up the middle, and the hinge's knuckles along the foot.
    mesh.paint(Material::Panel);
    mesh.beam([0.0, -0.45, -0.4], [0.0, -0.19, 0.36], 0.05, 0.025);
    mesh.paint(Material::Metal);
    for x in [-0.3_f32, 0.3] {
        mesh.beam([x - 0.06, -0.46, -0.46], [x + 0.06, -0.46, -0.46], 0.035, 0.035);
    }
    // The latch at its top, reaching in under the cap to lock onto the other three.
    mesh.block([-0.05, -0.16, 0.36], [0.05, 0.05, 0.42]);
}

pub fn pod_cap(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Hull);
    let square = |half: f32, z: f32| [Vec3::new(-half, -half, z), Vec3::new(half, -half, z), Vec3::new(half, half, z), Vec3::new(-half, half, z)];
    mesh.cuboid(square(0.5, -0.5), square(0.36, 0.05));
    mesh.paint(Material::Metal);
    mesh.frustum([0.0, 0.0], [0.05, 0.3], [0.2, 0.16], 8);
    mesh.paint(Material::Glow);
    mesh.ball([0.0, 0.0, 0.36], 0.1, 8, 4);
}

pub fn gull(mesh: &mut MeshBuilder) {
    // Nose forward along y, wings out along x, from a slim body up to the elbow and then
    // down and back to the tip: the gull's bent wing, seen from above and from the side.
    mesh.paint(Material::Hull);
    mesh.beam([0.0, -0.3, 0.0], [0.0, 0.22, 0.0], 0.05, 0.045);
    mesh.beam([0.0, -0.3, 0.0], [0.0, -0.42, 0.01], 0.04, 0.012);
    for side in [-1.0_f32, 1.0] {
        // A span of wing at `at`, its leading and trailing edges `chord` apart.
        let edge = |at: [f32; 3], chord: f32| {
            let at = Vec3::from(at);
            [at + Vec3::new(0.0, chord * 0.5, 0.0), at - Vec3::new(0.0, chord * 0.5, 0.0)]
        };
        let wing = |mesh: &mut MeshBuilder, root: [Vec3; 2], tip: [Vec3; 2]| {
            let bottom = [root[1], tip[1], tip[0], root[0]];
            mesh.cuboid(bottom, bottom.map(|corner| corner + Vec3::Z * 0.012));
        };
        let root = edge([side * 0.03, 0.05, 0.0], 0.2);
        let elbow = edge([side * 0.22, 0.04, 0.07], 0.17);
        let near = edge([side * 0.4, -0.06, 0.03], 0.11);
        let tip = edge([side * 0.5, -0.12, 0.01], 0.06);
        mesh.paint(Material::Hull);
        wing(mesh, root, elbow);
        wing(mesh, elbow, near);
        mesh.paint(Material::Trim);
        wing(mesh, near, tip);
    }
}

pub fn slab(mesh: &mut MeshBuilder) {
    let outline = [[-0.5, -0.2], [-0.25, -0.46], [0.2, -0.4], [0.5, -0.05], [0.36, 0.38], [-0.1, 0.46], [-0.44, 0.22]];
    mesh.paint(Material::Hull);
    mesh.prism(&outline, [-0.5, 0.5], [1.0, 0.62]);
}

/// Rocks from irregular outlines, in bands that meet at an angle, so that they are faceted
/// like broken stone rather than turned like a nut.
pub fn rock(mesh: &mut MeshBuilder) {
    let outline = [[-0.5, -0.12], [-0.18, -0.5], [0.3, -0.38], [0.5, 0.1], [0.12, 0.5], [-0.38, 0.34]];
    mesh.paint(Material::Hull);
    mesh.prism(&outline, [-0.5, 0.08], [0.9, 1.0]);
    // The top, where moss grows or the sun bleaches it: the instance's own color.
    mesh.paint(Material::Trim);
    mesh.prism(&outline, [0.08, 0.5], [1.0, 0.3]);
}

pub fn scaffold(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Metal);
    const EDGE: f32 = 0.47;
    const POST: f32 = 0.03;
    for (x, y) in [(-EDGE, -EDGE), (EDGE, -EDGE), (EDGE, EDGE), (-EDGE, EDGE)] {
        mesh.block([x - POST, y - POST, -0.5], [x + POST, y + POST, 0.5]);
    }
    for z in [-0.12_f32, 0.26] {
        mesh.block([-EDGE, -EDGE - 0.015, z - 0.015], [EDGE, -EDGE + 0.015, z + 0.015]);
        mesh.block([-EDGE, EDGE - 0.015, z - 0.015], [EDGE, EDGE + 0.015, z + 0.015]);
        mesh.block([-EDGE - 0.015, -EDGE, z - 0.015], [-EDGE + 0.015, EDGE, z + 0.015]);
        mesh.block([EDGE - 0.015, -EDGE, z - 0.015], [EDGE + 0.015, EDGE, z + 0.015]);
    }
    // Team-colored caps on the posts, and a brace across each side.
    mesh.paint(Material::Trim);
    for (x, y) in [(-EDGE, -EDGE), (EDGE, -EDGE), (EDGE, EDGE), (-EDGE, EDGE)] {
        mesh.block([x - 0.03, y - 0.03, 0.44], [x + 0.03, y + 0.03, 0.5]);
    }
    mesh.paint(Material::Metal);
    mesh.beam([-EDGE + 0.02, -EDGE, -0.48], [EDGE - 0.02, -EDGE, 0.26], 0.012, 0.012);
    mesh.beam([EDGE - 0.02, EDGE, -0.48], [-EDGE + 0.02, EDGE, 0.26], 0.012, 0.012);
}

pub fn fireball(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Fire);
    mesh.ball([0.0; 3], 0.5, 14, 9);
}

pub fn flare(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Glow);
    mesh.ball([0.0; 3], 0.5, 10, 6);
}

/// One flat square, which the shader turns to face the eye.
pub fn streak(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Glow);
    mesh.face(&[Vec3::new(-0.5, -0.5, 0.0), Vec3::new(0.5, -0.5, 0.0), Vec3::new(0.5, 0.5, 0.0), Vec3::new(-0.5, 0.5, 0.0)], Vec3::new(0.0, 0.0, -1.0));
}

pub fn smoke(mesh: &mut MeshBuilder) {
    mesh.ball([-0.15, -0.12, -0.1], 0.3, 7, 5);
    mesh.ball([0.18, -0.05, -0.05], 0.3, 7, 5);
    mesh.ball([0.0, 0.17, 0.12], 0.32, 7, 5);
}

pub fn wake(mesh: &mut MeshBuilder) {
    const SEGMENTS: usize = 12;
    const INNER: f32 = 0.3;
    let at = |index: usize, radius: f32, z: f32| {
        let angle = 0.2 + index as f32 / SEGMENTS as f32 * std::f32::consts::TAU;
        Vec3::new(angle.cos() * radius, angle.sin() * radius, z)
    };
    for index in 0..SEGMENTS {
        let next = (index + 1) % SEGMENTS;
        let corners = |z: f32| [at(index, INNER, z), at(next, INNER, z), at(next, 0.5, z), at(index, 0.5, z)];
        mesh.cuboid(corners(-0.5), corners(0.5));
    }
}

/// A grid, so that it can bend over the ground it lies on.
pub fn scar(mesh: &mut MeshBuilder) {
    const SQUARES: usize = 6;
    let at = |index: usize| index as f32 / SQUARES as f32 - 0.5;
    for y in 0..SQUARES {
        for x in 0..SQUARES {
            let corners = [Vec3::new(at(x), at(y), 0.0), Vec3::new(at(x + 1), at(y), 0.0), Vec3::new(at(x + 1), at(y + 1), 0.0), Vec3::new(at(x), at(y + 1), 0.0)];
            mesh.face(&corners, Vec3::new(0.0, 0.0, -1.0));
        }
    }
}

/// Rings from the rim at the bottom of the box up to a point at the top, with no base,
/// so that it can be drawn over whatever it covers.
pub fn dome(mesh: &mut MeshBuilder) {
    const SIDES: usize = 32;
    const RINGS: usize = 10;
    let at = |ring: usize, side: usize| {
        let up = ring as f32 / RINGS as f32 * std::f32::consts::FRAC_PI_2;
        let around = 0.1 + side as f32 / SIDES as f32 * std::f32::consts::TAU;
        Vec3::new(0.5 * up.cos() * around.cos(), 0.5 * up.cos() * around.sin(), -0.5 + up.sin())
    };
    let center = Vec3::new(0.0, 0.0, -0.5);
    for ring in 0..RINGS {
        for side in 0..SIDES {
            let next = (side + 1) % SIDES;
            if ring + 1 == RINGS {
                mesh.face(&[at(ring, side), at(ring, next), Vec3::new(0.0, 0.0, 0.5)], center);
            } else {
                mesh.face(&[at(ring, side), at(ring, next), at(ring + 1, next), at(ring + 1, side)], center);
            }
        }
    }
}

/// A white-hot core, and four tongues of flame about it, all leaning out along +Y.
pub fn muzzle_flash(mesh: &mut MeshBuilder) {
    // One smooth tongue of flame, fattest just past the muzzle.
    mesh.paint(Material::Fire);
    mesh.round = true;
    mesh.body(0.0, &[[-0.5, 0.06, 0.06, 0.0], [-0.42, 0.26, 0.26, 0.0], [-0.24, 0.36, 0.36, 0.0], [0.0, 0.25, 0.25, 0.0], [0.26, 0.12, 0.12, 0.0], [0.5, 0.0, 0.0, 0.0]], 8);
    mesh.round = false;
}

pub fn beam(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Glow);
    mesh.beam([-0.5, 0.0, 0.0], [0.5, 0.0, 0.0], 0.5, 0.5);
}

pub fn cable(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Hull);
    mesh.block([-0.5, -0.5, -0.5], [0.5, 0.5, 0.2]);
    mesh.paint(Material::Glow);
    mesh.block([-0.5, -0.2, 0.2], [0.5, 0.2, 0.5]);
}

pub fn junction_box(mesh: &mut MeshBuilder) {
    mesh.paint(Material::Hull);
    mesh.bevel([-0.46, -0.5, -0.5], [0.46, 0.5, 0.2], 0.12);
    // A team-colored band where the cable plugs in, either side.
    mesh.paint(Material::Trim);
    mesh.block([-0.5, -0.2, -0.3], [0.5, 0.2, 0.0]);
    mesh.paint(Material::Glow);
    mesh.frustum([0.0, 0.0], [0.2, 0.5], [0.22, 0.16], 8);
}

pub fn selection_ring(mesh: &mut MeshBuilder) {
    const SEGMENTS: usize = 24;
    const INNER: f32 = 0.42;
    let at = |index: usize, radius: f32, z: f32| {
        let angle = 0.13 + index as f32 / SEGMENTS as f32 * std::f32::consts::TAU;
        Vec3::new(angle.cos() * radius, angle.sin() * radius, z)
    };
    for index in 0..SEGMENTS {
        let next = (index + 1) % SEGMENTS;
        let corners = |z: f32| [at(index, INNER, z), at(next, INNER, z), at(next, 0.5, z), at(index, 0.5, z)];
        mesh.cuboid(corners(-0.5), corners(0.5));
    }
}

pub fn halo(mesh: &mut MeshBuilder) {
    // A flat ring of light, and a short tick on its rim in the team's color, all of which
    // turn about the middle.
    const SEGMENTS: usize = 16;
    const INNER: f32 = 0.43;
    let at = |index: usize, radius: f32, z: f32| {
        let angle = index as f32 / SEGMENTS as f32 * std::f32::consts::TAU;
        Vec3::new(angle.cos() * radius, angle.sin() * radius, z)
    };
    mesh.moving(motion::SPIN, [0.0; 3], |mesh| {
        mesh.paint(Material::Glow);
        for index in 0..SEGMENTS {
            let next = (index + 1) % SEGMENTS;
            let corners = |z: f32| [at(index, INNER, z), at(next, INNER, z), at(next, 0.5, z), at(index, 0.5, z)];
            mesh.cuboid(corners(-0.3), corners(0.3));
        }
        mesh.paint(Material::Trim);
        mesh.block([-0.035, 0.38, -0.5], [0.035, 0.5, 0.5]);
    });
}

pub fn selection_box(mesh: &mut MeshBuilder) {
    const THICKNESS: f32 = 0.05;
    let edge = 0.5 - THICKNESS;
    mesh.block([-0.5, -0.5, -0.5], [0.5, -edge, 0.5]);
    mesh.block([-0.5, edge, -0.5], [0.5, 0.5, 0.5]);
    mesh.block([-0.5, -edge, -0.5], [-edge, edge, 0.5]);
    mesh.block([edge, -edge, -0.5], [0.5, edge, 0.5]);
}
