//! The Breakers' Union's models, and the parts of its look: prongs, trusses, claws and rams
//! about a slot down the middle.

use super::builder::MeshBuilder;
use super::*;

pub(super) mod aircraft;
pub(super) mod land;
pub(super) mod ships;
pub(super) mod structures;

impl MeshBuilder {
    /// One prong of a Breakers' vehicle, from `inner` to `outer` out on its `side` and along
    /// `y`: a track, or a gunmetal runner if not `tracked`, under a raked hull whose outer edge
    /// runs back from a point at the inside front, a plate of the team's color on its top, and a
    /// line of drive light down the side that faces the gap.
    pub(super) fn breakers_prong(&mut self, side: f32, [inner, outer]: [f32; 2], [back, front]: [f32; 2], top: f32, tracked: bool) {
        let (wide, long) = (outer - inner, front - back);
        self.paint(Material::Metal);
        self.motion = if tracked { motion::TREAD } else { 0 };
        self.half(side, &[[inner + wide * 0.12, back + long * 0.04], [outer - wide * 0.1, back + long * 0.02], [outer - wide * 0.1, front - long * 0.2], [inner + wide * 0.3, front - long * 0.07], [inner + wide * 0.12, front - long * 0.07]], [-0.5, -0.33], [0.97, 1.0]);
        self.motion = 0;
        self.paint(Material::Hull);
        self.half(side, &[[inner, back + long * 0.02], [outer - wide * 0.3, back], [outer, back + long * 0.13], [outer - wide * 0.07, front - long * 0.27], [inner + wide * 0.22, front], [inner, front]], [-0.35, top], [1.0, 0.86]);
        self.paint(Material::Trim);
        self.half(side, &[[inner + wide * 0.4, back + long * 0.13], [outer - wide * 0.22, back + long * 0.16], [outer - wide * 0.27, front - long * 0.34], [inner + wide * 0.4, front - long * 0.2]], [top - 0.01, top + 0.016], [1.0, 0.94]);
        self.paint(Material::Glow);
        let at = inner * side;
        self.beam([at, back + long * 0.46, top - 0.06], [at, front - long * 0.1, top - 0.06], 0.012, 0.018);
    }

    /// One tracked or floating side of a Breakers' tank, from `inner` to `outer` out and along `y`,
    /// up to `top`: a slab with a blunt, raked front, so that the bow between the two leads
    /// (`breakers_bow`) and the hull never reads as a pair of claws (Cody, 2026-12-30).
    pub(super) fn breakers_pod(&mut self, side: f32, [inner, outer]: [f32; 2], [back, front]: [f32; 2], top: f32, tracked: bool) {
        let (wide, long) = (outer - inner, front - back);
        self.paint(Material::Metal);
        self.motion = if tracked { motion::TREAD } else { 0 };
        self.half(side, &[[inner + wide * 0.12, back + long * 0.04], [outer - wide * 0.08, back + long * 0.02], [outer - wide * 0.08, front - long * 0.05], [inner + wide * 0.12, front - long * 0.02]], [-0.5, -0.33], [0.97, 1.0]);
        self.motion = 0;
        self.paint(Material::Hull);
        self.half(side, &[[inner, back + long * 0.02], [outer - wide * 0.3, back], [outer, back + long * 0.13], [outer, front - long * 0.12], [outer - wide * 0.3, front], [inner, front]], [-0.35, top], [1.0, 0.88]);
        self.paint(Material::Trim);
        self.half(side, &[[inner + wide * 0.42, back + long * 0.13], [outer - wide * 0.2, back + long * 0.17], [outer - wide * 0.2, front - long * 0.2], [inner + wide * 0.42, front - long * 0.12]], [top - 0.01, top + 0.016], [1.0, 0.94]);
    }

    /// The bow that closes a Breakers' hull between its sides: two plates pressed together, `half`
    /// out either way, from `root` forward to a blunt nose at `front`, sloping up to `top`, with
    /// the drive's light in the thin seam between them.
    pub(super) fn breakers_bow(&mut self, half: f32, [root, front]: [f32; 2], [low, top]: [f32; 2]) {
        let shoulder = front - (front - root) * 0.42;
        self.paint(Material::Glow);
        self.block([-0.014, root, low + 0.03], [0.014, front - 0.05, top - 0.012]);
        self.halves(|mesh, side| {
            mesh.paint(Material::Hull);
            let plate = |x: f32, y: f32, z: f32| Vec3::new(x * side, y, z);
            // The nose slopes from its foot up to the deck.
            mesh.cuboid(
                [plate(0.012, root, low), plate(half, root, low), plate(half * 0.84, front, low + (top - low) * 0.3), plate(0.012, front, low + (top - low) * 0.3)],
                [plate(0.012, root, top), plate(half, root, top), plate(half * 0.96, shoulder, top), plate(0.012, shoulder, top)],
            );
            mesh.half(side, &[[0.012, root], [half, root], [half * 0.84, front], [0.012, front]], [low, low + (top - low) * 0.3], [0.94, 1.0]);
        });
    }

    /// One crescent of a Breakers' round hull, on its `side`: from `inner` to `outer` out at its
    /// middle and `half` long either way, bending in to its ends, with a plate of the team's color.
    pub(super) fn breakers_crescent(&mut self, side: f32, [inner, outer]: [f32; 2], half: f32, z: [f32; 2]) {
        let wide = outer - inner;
        let tip = inner * 0.35;
        for end in [-1.0_f32, 1.0] {
            // Raked, as everything of theirs is: the front ends run out to points.
            let reach = if end > 0.0 { half } else { half * 0.94 };
            self.paint(Material::Hull);
            self.half(side, &[[inner, half * 0.3 * end], [outer, half * 0.34 * end], [tip + wide * 0.75, reach * end], [tip, reach * 0.98 * end], [tip + wide * 0.1, half * 0.72 * end]], z, [1.0, 0.92]);
        }
        self.half(side, &[[inner, -half * 0.32], [outer, -half * 0.36], [outer, half * 0.36], [inner, half * 0.32]], z, [1.0, 0.92]);
        self.paint(Material::Trim);
        self.half(side, &[[inner + wide * 0.3, -half * 0.42], [outer - wide * 0.16, -half * 0.36], [outer - wide * 0.16, half * 0.36], [inner + wide * 0.3, half * 0.42]], [z[1] - 0.01, z[1] + 0.018], [1.0, 0.95]);
        self.paint(Material::Glow);
        self.beam([inner * side, -half * 0.28, z[1] - 0.05], [inner * side, half * 0.28, z[1] - 0.05], 0.012, 0.018);
    }

    /// Two trusses crossing the gap between a Breakers' vehicle's prongs, `half` either way,
    /// from `y[0]` to `y[1]` at height `z`, open to the ground below.
    pub(super) fn breakers_truss(&mut self, half: f32, y: [f32; 2], z: f32, thick: f32) {
        self.paint(Material::Metal);
        self.beam([-half, y[0], z], [half, y[1], z], thick, thick * 1.3);
        self.beam([half, y[0], z], [-half, y[1], z], thick, thick * 1.3);
    }

    /// A Breakers' drive core: a lit drum along Y at `x` and height `z`, held in gunmetal ribs.
    pub(super) fn breakers_core(&mut self, [x, z]: [f32; 2], [back, front]: [f32; 2], radius: f32, ribs: usize) {
        let long = front - back;
        self.paint(Material::Glow);
        self.body(x, &[[back, radius * 0.55, radius * 0.55, z], [back + long * 0.1, radius, radius, z], [front - long * 0.1, radius, radius, z], [front, radius * 0.55, radius * 0.55, z]], 8);
        self.paint(Material::Metal);
        let (rib, rim) = (long * 0.05, radius * 1.18);
        for index in 0..ribs {
            let at = back + long * (index as f32 + 0.75) / (ribs as f32 + 0.5);
            self.body(x, &[[at - rib, rim, rim, z], [at + rib, rim, rim, z]], 8);
        }
    }

    /// A Breakers' gun, where the other factions' are tubes: two rails from `from` to `to`,
    /// `apart` either side of the line between, `thick` through, with the charge lit between
    /// them and two yokes under them. It is raised about `from`.
    pub(super) fn breakers_rails(&mut self, from: [f32; 3], to: [f32; 3], apart: f32, thick: f32) {
        let x = from[0];
        let along = |t: f32| [x, from[1] + (to[1] - from[1]) * t, from[2] + (to[2] - from[2]) * t];
        self.moving(motion::RECOIL, from, |mesh| {
            mesh.paint(Material::Hull);
            for side in [-1.0_f32, 1.0] {
                let beside = |[_, y, z]: [f32; 3]| [x + apart * side, y, z];
                mesh.beam(beside(from), beside(to), thick, thick * 1.35);
            }
            mesh.paint(Material::Glow);
            mesh.beam(from, along(0.88), (apart - thick) * 0.7, thick * 0.5);
            mesh.paint(Material::Metal);
            for t in [0.24_f32, 0.56] {
                let [_, y, z] = along(t);
                let across = apart + thick * 1.35;
                mesh.beam([x - across, y, z - thick * 0.7], [x + across, y, z - thick * 0.7], thick * 0.7, thick * 0.9);
            }
        });
        self.flash(to, apart);
    }

    /// The two cheeks of a Breakers' turret about its core, out to `half` and along `y`, from
    /// `z[0]` to `z[1]`, each with a plate of the team's color.
    pub(super) fn breakers_cheeks(&mut self, inner: f32, half: f32, [back, front]: [f32; 2], z: [f32; 2]) {
        let (wide, long) = (half - inner, front - back);
        self.halves(|mesh, side| {
            mesh.paint(Material::Hull);
            mesh.half(side, &[[inner, back + long * 0.07], [inner + wide * 0.62, back], [half, back + long * 0.27], [half - wide * 0.25, front - long * 0.25], [inner, front]], z, [1.0, 0.82]);
            mesh.paint(Material::Trim);
            mesh.half(side, &[[inner + wide * 0.18, back + long * 0.17], [inner + wide * 0.6, back + long * 0.13], [half - wide * 0.24, back + long * 0.31], [half - wide * 0.4, front - long * 0.34], [inner + wide * 0.18, front - long * 0.22]], [z[1] - 0.005, z[1] + 0.012], [1.0, 0.94]);
        });
    }

    /// The Breakers' `engineer_arms`: the same arms, folding about the same joints with their
    /// tools in the same place, each forked into two bars, on two cheeks in the team's color.
    pub(super) fn breakers_engineer_arms(&mut self, arms: usize) {
        let xs: Vec<f32> = (0..arms).map(|index| (index as f32 - (arms as f32 - 1.0) * 0.5) * ENGINEER_ARM_SPACING).collect();
        let half = xs.last().copied().unwrap_or(0.0);
        let [shoulder_y, shoulder_z] = ENGINEER_SHOULDER;
        let [elbow_y, elbow_z] = ENGINEER_ELBOW;
        let [tip_y, tip_z] = ENGINEER_TOOL_TIP;
        self.paint(Material::Metal);
        self.frustum([0.0, -0.12], [-0.21, -0.1], [0.2 + half * 0.4, 0.17 + half * 0.4], 10);
        self.beam([-half - 0.09, shoulder_y, shoulder_z], [half + 0.09, shoulder_y, shoulder_z], 0.035, 0.035);
        self.halves(|mesh, side| {
            let inner = half + 0.065;
            mesh.paint(Material::Hull);
            mesh.half(side, &[[inner, -0.32], [inner + 0.08, -0.34], [inner + 0.15, -0.2], [inner + 0.11, 0.02], [inner, 0.08]], [-0.14, 0.08], [1.0, 0.85]);
            mesh.paint(Material::Trim);
            mesh.half(side, &[[inner + 0.02, -0.27], [inner + 0.075, -0.285], [inner + 0.12, -0.19], [inner + 0.09, -0.03], [inner + 0.02, 0.02]], [0.07, 0.095], [1.0, 0.95]);
        });
        for &x in &xs {
            let elbow = [x, elbow_y, elbow_z];
            self.moving(motion::ARM, [x, shoulder_y, shoulder_z], |mesh| {
                mesh.paint(Material::Hull);
                mesh.halves(|mesh, side| mesh.beam([x + 0.032 * side, shoulder_y, shoulder_z], [x + 0.032 * side, elbow_y, elbow_z], 0.014, 0.045));
                mesh.paint(Material::Metal);
                mesh.beam([x - 0.05, elbow_y, elbow_z], [x + 0.05, elbow_y, elbow_z], 0.035, 0.035);
            });
            self.moving(motion::FOREARM, elbow, |mesh| {
                mesh.paint(Material::Hull);
                mesh.halves(|mesh, side| mesh.beam([x + 0.026 * side, elbow_y, elbow_z], [x + 0.026 * side, tip_y - 0.02, 0.3], 0.013, 0.036));
                mesh.paint(Material::Metal);
                mesh.frustum([x, tip_y], [0.3, 0.36], [0.045, 0.045], 6);
            });
            self.paint(Material::Glow);
            self.moving(motion::PULSE | motion::FOREARM, elbow, |mesh| mesh.frustum([x, tip_y], [tip_z, 0.3], [0.026, 0.056], 6));
        }
    }

    /// A Breakers' ship: one hull split at the bow like a tuning fork (never floats at its
    /// sides), its drive line lit in the slot. `stern` and `half` are its half widths at the
    /// stern and amidships, `split` how far forward the hull runs before it parts, `slot` half
    /// the gap, and `shoulder` where each prong's side turns in towards its point. The deck is at
    /// -0.2, and -0.16 on the prongs, as on every ship (`hull`).
    pub(super) fn breakers_hull(&mut self, [stern, half]: [f32; 2], split: f32, slot: f32, [shoulder_x, shoulder_y]: [f32; 2]) {
        self.paint(Material::Metal);
        self.prism(&[[-stern * 0.8, -0.47], [stern * 0.8, -0.47], [half * 0.86, -0.32], [half * 0.86, split], [-half * 0.86, split], [-half * 0.86, -0.32]], [-0.5, -0.38], [0.75, 1.0]);
        self.paint(Material::Hull);
        self.prism(&[[-stern, -0.5], [stern, -0.5], [half, -0.37], [half, split], [-half, split], [-half, -0.37]], [-0.4, -0.2], [0.86, 1.0]);
        // Well back into the hull, so that no gap shows along the side where the two meet.
        let (back, root) = (split - 0.02, split - 0.09);
        self.halves(|mesh, side| {
            mesh.paint(Material::Metal);
            mesh.half(side, &[[slot, root], [half * 0.86, root], [half * 0.86, back], [shoulder_x * 0.86, shoulder_y], [slot + 0.008, 0.47], [slot, 0.47]], [-0.5, -0.37], [0.85, 1.0]);
            mesh.paint(Material::Hull);
            mesh.half(side, &[[slot, root], [half, root], [half, back], [shoulder_x, shoulder_y], [slot + 0.012, 0.5], [slot, 0.5]], [-0.39, -0.16], [0.9, 1.0]);
            mesh.paint(Material::Trim);
            mesh.half(side, &[[stern * 0.8, -0.46], [stern * 0.98, -0.47], [half * 1.03, -0.36], [half * 1.03, back], [half * 0.76, back]], [-0.215, -0.188], [1.0, 1.0]);
            mesh.half(side, &[[half * 0.76, back], [half * 1.03, back], [shoulder_x * 1.03, shoulder_y], [slot + 0.02, 0.455], [slot + 0.02, 0.4]], [-0.175, -0.148], [1.0, 1.0]);
        });
        self.paint(Material::Glow);
        self.block([-slot, split - 0.005, -0.32], [slot, 0.45, -0.205]);
        self.paint(Material::Metal);
        for along in [0.35_f32, 0.8] {
            let y = split + (0.5 - split) * along;
            self.beam([-slot * 1.4, y, -0.19], [slot * 1.4, y, -0.19], 0.012, 0.014);
        }
    }

    /// A Breakers' tower in two halves leaning apart, from `inner` to `outer` out, along `y`, and
    /// from `z[0]` up to `z[1]`, each capped in the team's color.
    pub(super) fn breakers_tower(&mut self, [inner, outer]: [f32; 2], [back, front]: [f32; 2], z: [f32; 2]) {
        let (wide, long) = (outer - inner, front - back);
        let outline = [[inner, back + long * 0.1], [inner + wide * 0.7, back], [outer, back + long * 0.45], [inner + wide * 0.65, back + long * 0.82], [inner, front]];
        let middle = outline.iter().fold([0.0_f32; 2], |sum, point| [sum[0] + point[0] * 0.2, sum[1] + point[1] * 0.2]);
        let cap = outline.map(|[x, y]| [middle[0] + (x - middle[0]) * 0.62, middle[1] + (y - middle[1]) * 0.62]);
        self.halves(|mesh, side| {
            mesh.paint(Material::Hull);
            mesh.half(side, &outline, z, [1.0, 0.78]);
            mesh.paint(Material::Trim);
            mesh.half(side, &cap, [z[1] - 0.004, z[1] + 0.012], [1.0, 0.94]);
        });
    }

    /// A Breakers' mast: two legs `half` apart at `foot` leaning together to a point `height`
    /// up, with a yard across it.
    pub(super) fn breakers_mast(&mut self, half: f32, [y, foot]: [f32; 2], height: f32, thick: f32) {
        self.paint(Material::Metal);
        let across = foot + (height - foot) * 0.62;
        self.halves(|mesh, side| mesh.beam([half * side, y, foot], [0.0, y - (height - foot) * 0.12, height], thick, thick));
        let yard = half * 1.15;
        let y = y - (height - foot) * 0.075;
        self.beam([-yard, y, across], [yard, y, across], thick * 0.9, thick * 0.9);
    }

    /// The two halves of a Breakers' gun house about guns out to `inner`, `radius` across on a
    /// gunmetal ring, from `z[0]` to `z[1]`.
    pub(super) fn breakers_gun_house(&mut self, inner: f32, radius: f32, z: [f32; 2]) {
        self.paint(Material::Metal);
        self.frustum([0.0, 0.0], [z[0], z[0] + (z[1] - z[0]) * 0.3], [radius * 0.8, radius * 0.72], 8);
        self.breakers_cheeks(inner, radius, [-radius * 1.05, radius * 0.85], [z[0] + (z[1] - z[0]) * 0.2, z[1]]);
    }

    /// One boom of a Breakers' aircraft, on its `side`: a blade from `inner` to `outer` out and
    /// along `y`, broadest aft, that runs forward to a point at the inside, with the team's
    /// color along its back, a lit drive at its stern, and drive light down the side that faces
    /// the gap.
    pub(super) fn breakers_boom(&mut self, side: f32, [inner, outer]: [f32; 2], [back, front]: [f32; 2], [low, high]: [f32; 2]) {
        let (wide, long, middle) = (outer - inner, front - back, (low + high) * 0.5);
        let outline = [[inner, back + long * 0.05], [inner + wide * 0.65, back + long * 0.02], [outer, back + long * 0.2], [inner + wide * 0.7, back + long * 0.68], [inner + wide * 0.12, front], [inner, front]];
        self.paint(Material::Hull);
        self.half(side, &outline, [low, middle], [0.82, 1.0]);
        self.half(side, &outline, [middle, high], [1.0, 0.8]);
        self.paint(Material::Trim);
        self.half(side, &[[inner + wide * 0.2, back + long * 0.17], [inner + wide * 0.62, back + long * 0.15], [inner + wide * 0.72, back + long * 0.3], [inner + wide * 0.5, back + long * 0.62], [inner + wide * 0.2, back + long * 0.74]], [high - 0.004, high + 0.008], [1.0, 0.95]);
        self.paint(Material::Glow);
        let nozzle = (inner + wide * 0.34) * side;
        let bore = [wide * 0.17, (high - low) * 0.22];
        self.beam([nozzle, back + long * 0.018, middle], [nozzle, back + long * 0.08, middle], bore[0], bore[1]);
        self.beam([inner * side, back + long * 0.5, middle], [inner * side, back + long * 0.92, middle], 0.007, (high - low) * 0.16);
    }

    /// A pair of fins leaning out from `x` either side, from `y` at their feet at height `z` up
    /// by `rise`, raked back.
    pub(super) fn breakers_fins(&mut self, x: f32, [back, front]: [f32; 2], z: f32, rise: f32) {
        self.paint(Material::Hull);
        self.halves(|mesh, side| {
            let fin = |thick: f32| {
                let (foot, tip) = (x * side + thick, (x + rise * 0.45) * side + thick);
                [Vec3::new(foot, back, z), Vec3::new(foot, front, z), Vec3::new(tip, back + (front - back) * 0.35, z + rise), Vec3::new(tip, (back - (front - back) * 0.3).max(-0.5), z + rise)]
            };
            mesh.cuboid(fin(-0.007), fin(0.007));
        });
    }

    /// A Breakers' open rotor at `at`, `radius` across and at height `z`: no duct, a lit hub and
    /// three raked blades in the team's color, which turn.
    pub(super) fn breakers_rotor(&mut self, [x, y]: [f32; 2], radius: f32, z: f32) {
        self.moving(motion::SPIN, [x, y, 0.0], |mesh| {
            mesh.paint(Material::Metal);
            mesh.frustum([x, y], [z - 0.06, z], [radius * 0.24, radius * 0.2], 6);
            mesh.paint(Material::Glow);
            mesh.frustum([x, y], [z, z + 0.022], [radius * 0.17, radius * 0.1], 6);
            mesh.paint(Material::Trim);
            for blade in 0..3 {
                let angle = blade as f32 / 3.0 * std::f32::consts::TAU;
                let at = |angle: f32, out: f32| [x + angle.cos() * out, y + angle.sin() * out, z - 0.012];
                mesh.beam(at(angle, radius * 0.16), at(angle + 0.32, radius * 0.96), radius * 0.13, 0.006);
            }
        });
    }

    /// A bomb or a torpedo slung at `at`, `long` and `radius` through, with a team-colored nose.
    pub(super) fn breakers_store(&mut self, [x, y, z]: [f32; 3], long: f32, radius: f32) {
        self.paint(Material::Metal);
        self.body(x, &[[y - long * 0.5, radius * 0.3, radius * 0.3, z], [y - long * 0.4, radius, radius, z], [y + long * 0.3, radius, radius, z]], 6);
        self.paint(Material::Trim);
        self.body(x, &[[y + long * 0.3, radius, radius, z], [y + long * 0.5, radius * 0.2, radius * 0.2, z]], 6);
    }

    /// A Breakers' transport: two rails the length of it with open cross frames between, that
    /// its load hangs from, a cockpit parted across their front ends, and an open rotor of
    /// `radius` outside each at every one of `rotors` along it.
    pub(super) fn breakers_transport(&mut self, rotors: &[f32], radius: f32) {
        let out = 0.49 - radius;
        self.halves(|mesh, side| {
            mesh.paint(Material::Hull);
            let rail = [[0.09, -0.46], [0.14, -0.49], [0.17, -0.4], [0.165, 0.3], [0.09, 0.3]];
            mesh.half(side, &rail, [-0.08, 0.08], [0.9, 0.9]);
            mesh.half(side, &[[0.02, 0.27], [0.165, 0.27], [0.15, 0.37], [0.07, 0.49], [0.02, 0.49]], [-0.1, 0.0], [0.85, 1.0]);
            mesh.half(side, &[[0.02, 0.27], [0.165, 0.27], [0.15, 0.37], [0.07, 0.49], [0.02, 0.49]], [0.0, 0.08], [1.0, 0.75]);
            mesh.paint(Material::Trim);
            mesh.half(side, &[[0.1, -0.42], [0.14, -0.43], [0.158, -0.36], [0.155, 0.24], [0.1, 0.24]], [0.076, 0.092], [1.0, 0.98]);
            mesh.paint(Material::Glass);
            mesh.half(side, &[[0.035, 0.36], [0.12, 0.35], [0.075, 0.44], [0.035, 0.45]], [0.074, 0.088], [1.0, 0.85]);
            mesh.paint(Material::Glow);
            mesh.beam([0.13 * side, -0.488, 0.0], [0.13 * side, -0.45, 0.0], 0.015, 0.03);
            mesh.beam([0.092 * side, -0.38, -0.05], [0.092 * side, 0.26, -0.05], 0.008, 0.016);
            for &y in rotors {
                mesh.paint(Material::Metal);
                mesh.beam([0.15 * side, y - 0.05, 0.03], [out * side, y, 0.05], 0.02, 0.018);
                mesh.beam([0.15 * side, y + 0.05, 0.03], [out * side, y, 0.05], 0.02, 0.018);
                mesh.breakers_rotor([out * side, y], radius, 0.13);
            }
        });
        self.breakers_core([0.0, 0.05], [-0.4, 0.3], 0.035, 5);
        self.paint(Material::Metal);
        for y in [-0.4_f32, -0.2, 0.0, 0.2] {
            self.beam([-0.13, y, 0.03], [0.13, y, 0.03], 0.014, 0.022);
        }
    }

    /// The footing most Breakers' structures stand on: two raked half plates `wide` and `long`
    /// from the middle, held `gap` either side of a gunmetal keel with a line of drive light
    /// down it, each half with a plate of the team's color along its outer edge.
    pub(super) fn breakers_pad(&mut self, gap: f32, [wide, long]: [f32; 2], z: [f32; 2]) {
        let tall = z[1] - z[0];
        self.paint(Material::Metal);
        self.block([-gap - 0.02, -long * 0.9, z[0]], [gap + 0.02, long * 0.92, z[0] + tall * 0.4]);
        self.paint(Material::Glow);
        self.block([-gap * 0.45, -long * 0.86, z[0] + tall * 0.4], [gap * 0.45, long * 0.88, z[0] + tall * 0.6]);
        self.halves(|mesh, side| {
            mesh.paint(Material::Hull);
            mesh.half(side, &[[gap, -long], [wide * 0.72, -long], [wide, -long * 0.64], [wide, long * 0.3], [wide * 0.56, long], [gap, long]], z, [1.0, 0.95]);
            mesh.paint(Material::Trim);
            mesh.half(side, &[[wide * 0.64, -long * 0.82], [wide * 0.88, -long * 0.58], [wide * 0.88, long * 0.24], [wide * 0.64, long * 0.62]], [z[1] - 0.005, z[1] + 0.016], [1.0, 0.95]);
        });
    }

    /// A Breakers' claw: an armored arm from `foot` out to `elbow`, a fork of two slim rails from
    /// there to `tip`, under a plate of the team's color, and a light between their points, lit
    /// while the structure works if it is a `tool`.
    pub(super) fn breakers_claw(&mut self, foot: [f32; 3], elbow: [f32; 3], tip: [f32; 3], thick: f32, tool: bool) {
        let (from, to) = (Vec3::from(elbow), Vec3::from(tip));
        let across = (to - from).cross(Vec3::Z).normalize_or_zero();
        let up = across.cross(to - from).normalize_or_zero();
        self.paint(Material::Hull);
        self.beam(foot, elbow, thick, thick * 0.9);
        for side in [-1.0_f32, 1.0] {
            // The rails close in towards their points.
            self.beam((from + across * side * thick * 0.85).to_array(), (to + across * side * thick * 0.6).to_array(), thick * 0.3, thick * 0.5);
        }
        self.paint(Material::Trim);
        let lid = up * thick * 0.6;
        self.beam((from - (to - from) * 0.1 + lid).to_array(), (from + (to - from) * 0.66 + lid).to_array(), thick * 0.95, thick * 0.26);
        self.paint(Material::Glow);
        let half = thick * 0.42;
        let light = |mesh: &mut Self| mesh.beam((from + (to - from) * 0.7).to_array(), (to + (to - from).normalize_or_zero() * thick * 0.3).to_array(), half, half);
        if tool {
            self.moving(self.motion | motion::PULSE, self.pivot.to_array(), light);
        } else {
            light(self);
        }
    }

    /// A drive core stood on end, from `z[0]` up to `z[1]`: a lit column held in gunmetal rings,
    /// round if it is a great one and eight-sided if not, which costs a third of the triangles.
    pub(super) fn breakers_column(&mut self, [x, y]: [f32; 2], z: [f32; 2], radius: f32, rings: usize) {
        let tall = z[1] - z[0];
        let disc = |mesh: &mut Self, z: [f32; 2], wide: [f32; 2]| {
            if radius > 0.12 {
                mesh.frustum([x, y], z, wide, 10);
            } else {
                let outline: Vec<[f32; 2]> = (0..8).map(|index| (0.39 + index as f32 * std::f32::consts::FRAC_PI_4).sin_cos()).map(|(sin, cos)| [x + cos * wide[0], y + sin * wide[0]]).collect();
                mesh.prism(&outline, z, [1.0, wide[1] / wide[0]]);
            }
        };
        self.paint(Material::Glow);
        disc(self, [z[0], z[1] - tall * 0.08], [radius, radius * 0.9]);
        disc(self, [z[1] - tall * 0.08, z[1]], [radius * 0.9, radius * 0.5]);
        self.paint(Material::Metal);
        if radius > 0.15 {
            // The greatest core's crown is shuttered down to an eye in the team's color, or from
            // above it is all light.
            self.paint(Material::Trim);
            let crown = z[1] - tall * 0.08;
            self.frustum([x, y], [crown - 0.005, z[1] - tall * 0.012], [radius * 1.05, radius * 0.72], 10);
            self.paint(Material::Metal);
        }
        for index in 0..rings {
            let at = z[0] + tall * (index as f32 + 0.4) / rings as f32;
            disc(self, [at, at + tall * 0.05], [radius * 1.2, radius * 1.2]);
        }
    }

    /// A drive core laid along X, from `x[0]` to `x[1]` at `y` and `z`, in gunmetal clamps.
    pub(super) fn breakers_conduit(&mut self, x: [f32; 2], [y, z]: [f32; 2], radius: f32, clamps: usize) {
        self.paint(Material::Glow);
        self.beam([x[0], y, z], [x[1], y, z], radius, radius);
        self.paint(Material::Metal);
        let long = x[1] - x[0];
        for index in 0..clamps {
            let at = x[0] + long * (index as f32 + 0.5) / clamps as f32;
            self.block([at - 0.014, y - radius * 1.4, z - radius * 1.5], [at + 0.014, y + radius * 1.4, z + radius * 1.5]);
        }
    }

    /// One long bank of a Breakers' factory, on its `side` of the bay: a wedge along `x` that
    /// leans away from the bay, and falls from `top[0]` at the back to `top[1]` at the front, with
    /// a plate of the team's color down its back.
    pub(super) fn breakers_bank(&mut self, side: f32, x: [f32; 2], [inner, outer]: [f32; 2], foot: f32, top: [f32; 2]) {
        let lean = (outer - inner) * 0.34;
        let quad = |x: [f32; 2], y: [f32; 2], z: [f32; 2]| [Vec3::new(x[0], y[0] * side, z[0]), Vec3::new(x[1], y[0] * side, z[1]), Vec3::new(x[1], y[1] * side, z[1]), Vec3::new(x[0], y[1] * side, z[0])];
        self.paint(Material::Hull);
        self.cuboid(quad(x, [inner, outer], [foot, foot]), quad([x[0] + 0.02, x[1] - 0.05], [inner + lean, outer], top));
        let (long, wide) = (x[1] - x[0], outer - inner - lean);
        let (from, to) = (x[0] + 0.02 + long * 0.07, x[1] - 0.05 - long * 0.06);
        let height = |at: f32, lift: f32| top[0] + (top[1] - top[0]) * (at - x[0] - 0.02) / (long - 0.07) + lift;
        let plate = |lift: f32| quad([from, to], [inner + lean + wide * 0.18, outer - wide * 0.14], [height(from, lift), height(to, lift)]);
        self.paint(Material::Trim);
        self.cuboid(plate(-0.01), plate(0.016));
    }

    /// The floor of a Breakers' land factory: two decks either side of a lit channel, with a pair
    /// of ramps down from each open end, east and west.
    pub(super) fn breakers_floor(&mut self) {
        self.paint(Material::Metal);
        self.block([-0.42, -0.06, -0.5], [0.42, 0.06, -0.455]);
        self.paint(Material::Glow);
        self.moving(motion::PULSE, [0.0; 3], |mesh| mesh.block([-0.4, -0.018, -0.455], [0.4, 0.018, -0.445]));
        for side in [-1.0_f32, 1.0] {
            self.paint(Material::Hull);
            self.flank(side, &[[-0.42, 0.05], [0.42, 0.05], [0.42, 0.44], [0.36, 0.5], [-0.42, 0.5]], [-0.5, -0.44], [1.0, 1.0]);
            for end in [-1.0_f32, 1.0] {
                let (inner, outer) = (0.42 * end, 0.5 * end);
                let foot = |z: [f32; 2]| [Vec3::new(inner, 0.06 * side, z[0]), Vec3::new(outer, 0.1 * side, z[1]), Vec3::new(outer, 0.29 * side, z[1]), Vec3::new(inner, 0.34 * side, z[0])];
                self.cuboid(foot([-0.5, -0.5]), foot([-0.44, -0.492]));
            }
            self.paint(Material::Glow);
            self.moving(motion::PULSE, [0.0; 3], |mesh| mesh.block([-0.4, 0.335 * side - 0.009, -0.44], [0.4, 0.335 * side + 0.009, -0.43]));
        }
    }

    /// The deck of a Breakers' air factory: two raked half decks with the launch line lit between
    /// them, and the round pad that aircraft are built on across it.
    pub(super) fn breakers_air_deck(&mut self) {
        self.paint(Material::Metal);
        self.block([-0.05, -0.48, -0.5], [0.05, 0.48, -0.465]);
        self.paint(Material::Glow);
        self.block([-0.016, -0.47, -0.465], [0.016, 0.47, -0.455]);
        self.halves(|mesh, side| {
            mesh.paint(Material::Hull);
            mesh.half(side, &[[0.035, -0.5], [0.3, -0.5], [0.5, -0.3], [0.5, 0.18], [0.3, 0.5], [0.035, 0.5]], [-0.5, -0.44], [1.0, 0.98]);
            mesh.paint(Material::Trim);
            mesh.half(side, &[[0.35, -0.37], [0.465, -0.26], [0.465, 0.15], [0.35, 0.33]], [-0.445, -0.42], [1.0, 0.96]);
        });
        self.paint(Material::Metal);
        self.frustum([0.0, 0.0], [-0.44, -0.43], [0.31, 0.31], 20);
        self.paint(Material::Glow);
        self.moving(motion::PULSE, [0.0; 3], |mesh| {
            mesh.block([-0.012, -0.29, -0.43], [0.012, 0.29, -0.424]);
            for step in 0..10 {
                let angle = (step as f32 + 0.5) / 10.0 * std::f32::consts::TAU;
                let (x, y) = (angle.cos() * 0.33, angle.sin() * 0.33);
                mesh.block([x - 0.013, y - 0.013, -0.44], [x + 0.013, y + 0.013, -0.42]);
            }
        });
    }

    /// The two halves of a Breakers' hangar along a deck's north edge, up to `top`, with a drive
    /// core lying in the open between them.
    pub(super) fn breakers_hangar(&mut self, reach: f32, top: f32) {
        self.breakers_core([0.0, -0.39 + (top + 0.44) * 0.3], [0.35, 0.5], (top + 0.44) * 0.2 + 0.015, 2);
        self.halves(|mesh, side| {
            mesh.paint(Material::Hull);
            mesh.half(side, &[[0.07, 0.36], [reach, 0.38], [reach * 0.86, 0.5], [0.07, 0.5]], [-0.44, top], [1.0, 0.86]);
            mesh.paint(Material::Trim);
            mesh.half(side, &[[0.11, 0.395], [reach * 0.86, 0.41], [reach * 0.78, 0.475], [0.11, 0.475]], [top - 0.005, top + 0.014], [1.0, 0.95]);
        });
    }

    /// A Breakers' dock's two piers, north and south, raked at their seaward ends, with the slip
    /// open between them from end to end and a line of drive light along each edge of it.
    pub(super) fn breakers_piers(&mut self) {
        for side in [-1.0_f32, 1.0] {
            self.paint(Material::Hull);
            self.flank(side, &[[-0.5, 0.34], [0.36, 0.34], [0.5, 0.42], [0.5, 0.5], [-0.42, 0.5], [-0.5, 0.46]], [-0.5, -0.32], [0.98, 1.0]);
            self.paint(Material::Trim);
            self.flank(side, &[[-0.45, 0.455], [0.44, 0.445], [0.46, 0.485], [-0.4, 0.485]], [-0.325, -0.305], [1.0, 1.0]);
            self.paint(Material::Glow);
            self.moving(motion::PULSE, [0.0; 3], |mesh| mesh.block([-0.46, 0.352 * side - 0.009, -0.32], [0.34, 0.352 * side + 0.009, -0.31]));
        }
    }

    /// Anti-air guns of the Breakers', standing at `foot`: two raised guns with the core between
    /// their cheeks, an H from above, as every faction's are.
    pub(super) fn breakers_anti_air(&mut self, foot: f32) {
        self.paint(Material::Metal);
        self.frustum([0.0, -0.03], [foot, foot + 0.05], [0.17, 0.15], 8);
        self.breakers_core([0.0, foot + 0.13], [-0.18, 0.1], 0.06, 2);
        self.halves(|mesh, side| {
            mesh.paint(Material::Hull);
            mesh.half(side, &[[0.075, -0.2], [0.15, -0.22], [0.23, -0.08], [0.19, 0.06], [0.075, 0.1]], [foot + 0.03, foot + 0.22], [1.0, 0.85]);
            mesh.paint(Material::Trim);
            mesh.half(side, &[[0.09, -0.16], [0.145, -0.17], [0.2, -0.07], [0.17, 0.02], [0.09, 0.05]], [foot + 0.215, foot + 0.235], [1.0, 0.95]);
            mesh.breakers_rails([0.15 * side, -0.1, foot + 0.2], [0.15 * side, 0.35, foot + 0.46], 0.034, 0.016);
        });
    }

    /// Anti-air missiles of the Breakers', standing at `foot`: two boxes of two, tilted up over
    /// the core.
    pub(super) fn breakers_sam(&mut self, foot: f32) {
        self.paint(Material::Metal);
        self.frustum([0.0, -0.04], [foot, foot + 0.08], [0.16, 0.13], 8);
        self.breakers_core([0.0, foot + 0.16], [-0.2, 0.12], 0.05, 2);
        let (back, front) = (Vec3::new(0.0, -0.22, foot + 0.13), Vec3::new(0.0, 0.2, foot + 0.36));
        let along = (front - back).normalize();
        let up = Vec3::X.cross(along).normalize();
        self.halves(|mesh, side| {
            let out = |at: Vec3, x: f32| (at + Vec3::X * x * side).to_array();
            mesh.paint(Material::Hull);
            mesh.beam(out(back, 0.175), out(front, 0.175), 0.11, 0.065);
            mesh.paint(Material::Trim);
            mesh.beam(out(back + along * 0.05 + up * 0.066, 0.175), out(front - along * 0.08 + up * 0.066, 0.175), 0.085, 0.01);
            for x in [0.12_f32, 0.23] {
                mesh.paint(Material::Metal);
                mesh.beam(out(front, x), out(front + along * 0.015, x), 0.045, 0.045);
                mesh.paint(Material::Glow);
                mesh.beam(out(front + along * 0.015, x), out(front + along * 0.04, x), 0.026, 0.026);
                mesh.launcher_mouth(out(front + along * 0.04, x), 0.04);
            }
        });
    }

    /// A Breakers' torpedo launcher's turret, low on the water: a tube each side of every one of
    /// `pods`, given for the right half, in the two halves of its house.
    pub(super) fn breakers_torpedo_turret(&mut self, radius: f32, pods: &[f32]) {
        self.breakers_gun_house(0.045, radius, [-0.05, 0.1]);
        self.breakers_core([0.0, 0.08], [-radius * 0.95, radius * 0.4], 0.034, 3);
        self.halves(|mesh, side| {
            for &x in pods {
                let x = x * side;
                mesh.paint(Material::Metal);
                mesh.moving(motion::RECOIL, [x, 0.0, 0.14], |mesh| mesh.body(x, &[[-0.16, 0.045, 0.045, 0.14], [0.44, 0.045, 0.045, 0.14]], 8));
                mesh.paint(Material::Glow);
                mesh.block([x - 0.026, 0.44, 0.114], [x + 0.026, 0.452, 0.166]);
                mesh.paint(Material::Hull);
                mesh.block([x - 0.06, -0.12, 0.08], [x + 0.06, 0.1, 0.2]);
            }
        });
    }

    /// A drive core laid along Y at `x` and `z`, from `y[0]` to `y[1]`, bare but for two clamps.
    pub(super) fn breakers_conduit_along(&mut self, [x, z]: [f32; 2], y: [f32; 2], radius: f32) {
        self.breakers_core([x, z], y, radius, 3);
    }

    /// The foot of a Breakers' extractor: two crescents up to `top` clamped about a bore of
    /// `radius`, lit from below, with its spindle turning in it.
    pub(super) fn breakers_bore(&mut self, top: f32, radius: f32) {
        self.halves(|mesh, side| mesh.breakers_crescent(side, [0.24, 0.48], 0.49, [-0.5, top]));
        self.paint(Material::Metal);
        self.frustum([0.0, 0.0], [-0.5, -0.4], [radius * 1.35, radius * 1.15], 10);
        self.paint(Material::Glow);
        self.frustum([0.0, 0.0], [-0.4, -0.37], [radius, radius * 0.9], 10);
        self.moving(motion::SPIN, [0.0; 3], |mesh| {
            mesh.paint(Material::Metal);
            mesh.frustum([0.0, 0.0], [-0.37, 0.06], [0.05, 0.035], 6);
            for (across, along) in [(0.13_f32, 0.03_f32), (0.03, 0.13)] {
                mesh.block([-across, -along, -0.3], [across, along, -0.24]);
            }
        });
    }

    /// Rams that lean in over a bore from its two halves, a pair at each of `along`, from
    /// `foot`, how far out and how high, up to a head at `top`.
    pub(super) fn breakers_rams(&mut self, along: &[f32], foot: [f32; 2], top: f32, thick: f32) {
        self.halves(|mesh, side| {
            for &y in along {
                let at = |t: f32| [(foot[0] + (0.06 - foot[0]) * t) * side, y + (y * 0.25 - y) * t, foot[1] + (top - foot[1]) * t];
                mesh.paint(Material::Hull);
                mesh.beam(at(0.0), at(0.55), thick * 1.5, thick * 1.4);
                mesh.paint(Material::Metal);
                mesh.beam(at(0.5), at(1.0), thick * 0.8, thick * 0.8);
            }
        });
        self.paint(Material::Trim);
        self.frustum([0.0, 0.0], [top - 0.06, top + 0.03], [0.12, 0.09], 8);
    }

    /// The split ring a Breakers' defense stands in: a crescent each side, from `reach[0]` to
    /// `reach[1]` out and up to `top`, about a gunmetal pedestal for the gun.
    pub(super) fn breakers_ring(&mut self, reach: [f32; 2], top: f32) {
        self.halves(|mesh, side| mesh.breakers_crescent(side, reach, 0.48, [-0.5, top]));
        self.paint(Material::Metal);
        self.frustum([0.0, 0.0], [-0.5, -0.3], [0.27, 0.23], 10);
        self.frustum([0.0, 0.0], [-0.3, -0.05], [0.2, 0.17], 10);
    }

    /// Four stakes driven in about a defense's ring, leaning out from it, `thick` through.
    pub(super) fn breakers_stakes(&mut self, thick: f32) {
        self.halves(|mesh, side| {
            for y in [-1.0_f32, 1.0] {
                mesh.paint(Material::Hull);
                mesh.beam([0.42 * side, 0.4 * y, -0.46], [0.3 * side, 0.29 * y, -0.08], thick, thick);
                mesh.paint(Material::Glow);
                mesh.beam([0.303 * side, 0.293 * y, -0.09], [0.292 * side, 0.283 * y, -0.055], thick * 0.6, thick * 0.6);
            }
        });
    }

    /// A Breakers' shield generator: a ball of shield light of `radius`, bare, in the grip of a pair
    /// of claws at each of `along`.
    pub(super) fn breakers_shield(&mut self, radius: f32, along: &[f32]) {
        self.breakers_pad(0.06, [0.49, 0.49], [-0.5, -0.36]);
        self.paint(Material::Metal);
        self.frustum([0.0, 0.0], [-0.42, 0.0], [0.2, 0.1], 10);
        self.paint(Material::Glow);
        self.ball([0.0, 0.0, 0.14], radius, 14, 7);
        self.halves(|mesh, side| {
            for &y in along {
                mesh.paint(Material::Hull);
                mesh.beam([0.32 * side, y, -0.4], [0.4 * side, y + 0.01, 0.08], 0.05, 0.045);
                mesh.paint(Material::Trim);
                mesh.beam([0.4 * side, y + 0.01, 0.04], [0.13 * side, y * 0.4 + 0.02, 0.46], 0.05, 0.03);
            }
        });
    }

    /// The legs of a Breakers' mast, a fore and an aft one each side, leaning together from `foot`,
    /// how far out and along, to a head at `top`.
    pub(super) fn breakers_legs_of_mast(&mut self, foot: [f32; 2], top: f32, thick: f32) {
        self.paint(Material::Metal);
        self.halves(|mesh, side| {
            for y in [-1.0_f32, 1.0] {
                mesh.beam([foot[0] * side, foot[1] * y, -0.44], [0.03 * side, 0.02 * y, top], thick, thick);
            }
        });
        for t in [0.35_f32, 0.65] {
            let (x, z) = (foot[0] * (1.0 - t) + 0.03 * t, -0.44 + (top + 0.44) * t);
            self.beam([-x, 0.0, z], [x, 0.0, z], thick * 0.8, thick * 0.8);
        }
        self.frustum([0.0, 0.0], [top - 0.04, top + 0.03], [0.05, 0.04], 8);
    }

    /// A Breakers' dish, from `z[0]` to `z[1]`: two raked blades parted down the middle, with a
    /// line of light in the gap, facing along Y, or along X if `turned`.
    pub(super) fn breakers_dish(&mut self, z: [f32; 2], turned: bool) {
        let at = |x: f32, y: f32, z: f32| if turned { Vec3::new(-y, x, z) } else { Vec3::new(x, y, z) };
        let tall = z[1] - z[0];
        self.halves(|mesh, side| {
            let quad = |y: f32| [at(0.035 * side, y, z[0]), at(0.36 * side, y + 0.08, z[0] + tall * 0.3), at(0.45 * side, y + 0.12, z[1]), at(0.035 * side, y + 0.05, z[0] + tall * 0.72)];
            mesh.paint(Material::Trim);
            mesh.cuboid(quad(-0.05), quad(-0.015));
        });
        self.paint(Material::Glow);
        self.beam(at(0.0, -0.03, z[0]).to_array(), at(0.0, 0.01, z[0] + tall * 0.66).to_array(), 0.014, 0.014);
    }

    /// A sonar's mast at `at`, from `z[0]` up to `z[1]`, with `rings` of light that pulse on it and
    /// a team-colored head.
    pub(super) fn breakers_ping(&mut self, [x, y]: [f32; 2], z: [f32; 2], radius: f32, rings: usize) {
        self.paint(Material::Metal);
        self.frustum([x, y], [z[0], z[1]], [0.05, 0.03], 6);
        self.paint(Material::Glow);
        self.moving(motion::PULSE, [0.0; 3], |mesh| {
            for index in 0..rings {
                let at = z[1] - 0.18 - index as f32 * 0.13;
                mesh.frustum([x, y], [at, at + 0.035], [radius, radius], 10);
            }
        });
        self.halves(|mesh, side| {
            mesh.paint(Material::Trim);
            mesh.beam([x + 0.02 * side, y, z[1] - 0.05], [x + 0.09 * side, y + 0.02, z[1] + 0.06], 0.03, 0.02);
        });
    }

    /// Four legs splayed to the corners, as the Breakers' rigs stand on: from `hip` out and up to
    /// `knee`, each as `[x, y, z]` at one corner, and down to a forked foot at `foot`, `thick`
    /// through. The shins step in pairs across the corners (`motion::TROT`), while the knees keep
    /// their places under the body.
    pub(super) fn breakers_four_legs(&mut self, hip: [f32; 3], knee: [f32; 3], foot: [f32; 2], thick: f32) {
        self.halves(|mesh, side| {
            for end in [-1.0_f32, 1.0] {
                let corner = |[x, y, z]: [f32; 3]| [x * side, y * end, z];
                let (hip, knee) = (corner(hip), corner(knee));
                let sole = corner([foot[0], foot[1], -0.47]);
                let along = |t: f32| std::array::from_fn::<f32, 3, _>(|axis| knee[axis] + (sole[axis] - knee[axis]) * t);
                mesh.paint(Material::Hull);
                mesh.beam(hip, std::array::from_fn(|axis| hip[axis] + (knee[axis] - hip[axis]) * 0.86), thick, thick * 1.2);
                mesh.paint(Material::Glow);
                // The joint's pin, lit at both ends.
                let across = Vec3::new(-knee[1], knee[0], 0.0).normalize_or_zero() * thick * 1.45;
                mesh.beam((Vec3::from(knee) - across).to_array(), (Vec3::from(knee) + across).to_array(), thick * 0.55, thick * 0.55);
                mesh.paint(Material::Metal);
                mesh.ball(knee, thick * 1.2, 8, 4);
                mesh.moving(motion::SWING | motion::TROT, knee, |mesh| {
                    mesh.paint(Material::Hull);
                    mesh.beam(along(0.1), along(0.62), thick * 1.15, thick * 1.05);
                    mesh.paint(Material::Metal);
                    mesh.beam(along(0.55), sole, thick * 0.7, thick * 0.7);
                    mesh.paint(Material::Hull);
                    for toe in [-1.0_f32, 1.0] {
                        let [x, y, z] = sole;
                        mesh.beam([x - side * thick * 0.4 + toe * thick * 0.5, y - end * thick * 0.4, z - 0.005], [x + side * thick * 0.5 + toe * thick * 0.8, y + end * thick * 1.4, z - 0.01], thick * 0.5, 0.015);
                    }
                });
            }
        });
    }

    /// A Breakers' walker's legs, `hip` either side at height `top`: bent back at the knee as a
    /// bird's are, by `back`, with a lit knee and a foot forked into two toes, swinging as it walks.
    pub(super) fn breakers_legs(&mut self, hip: f32, thick: f32, back: f32, top: f32) {
        self.paint(Material::Metal);
        self.beam([-hip, 0.0, top], [hip, 0.0, top], 0.045, 0.03);
        self.halves(|mesh, side| {
            let (x, foot) = (hip * side, hip * 1.12 * side);
            let knee = [foot, -back, (top - 0.47) * 0.5 + 0.02];
            mesh.moving(motion::SWING, [x, 0.0, top], |mesh| {
                mesh.paint(Material::Hull);
                mesh.beam([x, 0.03, top], knee, thick * 1.2, thick * 1.45);
                mesh.paint(Material::Metal);
                mesh.beam(knee, [foot, 0.02, -0.46], thick * 0.75, thick * 0.8);
                mesh.paint(Material::Glow);
                mesh.beam([foot - thick * 1.35, knee[1], knee[2]], [foot + thick * 1.35, knee[1], knee[2]], thick * 0.5, thick * 0.5);
                mesh.paint(Material::Hull);
                for toe in [-1.0_f32, 1.0] {
                    mesh.beam([foot + toe * thick * 0.55, -0.05, -0.48], [foot + toe * thick * 1.7, 0.2, -0.485], thick * 0.6, 0.015);
                }
            });
        });
    }

    /// The Breakers' tactical missile defense mount, placed and sized as the Garrison's
    /// (`missile_defense_mount`): two raked blades on a column, leaning in on a lit core, with the
    /// gun's two rails running out between them.
    pub(super) fn breakers_missile_defense(&mut self, foot: [f32; 3], width: f32) {
        let [x, y, z] = foot;
        let at = |across: f32, along: f32, height: f32| Vec3::new(x + across * width, y + along * width, z + height * width);
        self.paint(Material::Metal);
        self.frustum([x, y], [z, z + 0.25 * width], [0.4 * width, 0.3 * width], 8);
        self.frustum([x, y], [z + 0.25 * width, z + 0.75 * width], [0.17 * width, 0.2 * width], 8);
        self.halves(|mesh, side| {
            // A blade: long at its foot, raked forward and drawn in to its head.
            let slice = |inner: f32, outer: f32, back: f32, front: f32, height: f32| [at(inner * side, back, height), at(outer * side, back, height), at(outer * side, front, height), at(inner * side, front, height)];
            mesh.paint(Material::Hull);
            mesh.cuboid(slice(0.2, 0.42, -0.34, 0.28, 0.6), slice(0.17, 0.36, -0.22, 0.34, 1.2));
            mesh.cuboid(slice(0.17, 0.36, -0.22, 0.34, 1.2), slice(0.13, 0.24, 0.0, 0.34, 1.53));
            mesh.paint(Material::Trim);
            mesh.cuboid(slice(0.4, 0.45, -0.24, 0.2, 0.72), slice(0.34, 0.4, -0.12, 0.24, 1.16));
            mesh.cuboid(slice(0.12, 0.25, 0.02, 0.35, 1.51), slice(0.12, 0.22, 0.06, 0.33, 1.61));
            mesh.paint(Material::Metal);
            mesh.beam(at(0.1 * side, 0.1, 1.05).to_array(), at(0.1 * side, 0.9, 1.05).to_array(), 0.04 * width, 0.07 * width);
        });
        self.paint(Material::Glow);
        self.ball(at(0.0, -0.02, 1.05).to_array(), 0.17 * width, 10, 5);
        self.beam(at(0.0, 0.1, 1.05).to_array(), at(0.0, 0.78, 1.05).to_array(), 0.035 * width, 0.035 * width);
    }
}
