//! The Survey Directorate's models, and the parts of its look: sealed, rounded, banded in the
//! team's color.

use super::builder::MeshBuilder;
use super::*;

pub(super) mod aircraft;
pub(super) mod land;
pub(super) mod ships;
pub(super) mod structures;

/// A Survey Directorate hull's side, `half` wide, as `[half width, y]` from the stern to the
/// bow for `MeshBuilder::survey_hull`: a rounded stern, straight sides, and from `bow_start` a
/// blunt, round bow, a quarter ellipse to the front of the box, where the Garrison's are
/// sharp.
pub(super) fn survey_side(half: f32, bow_start: f32) -> Vec<[f32; 2]> {
    let corner = half * 0.6;
    let mut side: Vec<[f32; 2]> = (0..=2)
        .map(|step| {
            let angle = -std::f32::consts::FRAC_PI_2 * (1.0 - step as f32 / 2.0);
            [half - corner + corner * angle.cos(), -0.5 + corner + corner * angle.sin()]
        })
        .collect();
    for step in 0..=4 {
        let angle = std::f32::consts::FRAC_PI_2 * step as f32 / 4.0;
        side.push([(half * angle.cos()).max(0.012), bow_start + (0.5 - bow_start) * angle.sin()]);
    }
    side
}

/// How tall the one band of the team's color round a Directorate hull is, as a share of its
/// size: tall enough that whose it is reads from the camera on a white body.
pub(super) const SURVEY_BAND: f32 = 0.06;

impl MeshBuilder {
    /// A round-ish solid from one radius to another. A top radius of zero makes a cone.
    /// A Survey Directorate hull: gunmetal skirts down to the ground hiding its tracks, a sealed
    /// ceramic slab `half` either side and from `y[0]` to `y[1]` along, its corners rounded to
    /// `corner`, from `z[0]` to `z[1]`, and one band of the team's color round its waist.
    pub(super) fn survey_skirted_slab(&mut self, half: f32, y: [f32; 2], corner: f32, z: [f32; 2]) {
        // Never seen to touch the ground: a soft ring of light under the skirt, which hides
        // the tracks or wheels, and the body rounding over above it like a pebble.
        let corner = corner.max(half.min((y[1] - y[0]) * 0.5) * 0.75);
        let skirt = z[0] + (z[1] - z[0]) * 0.3;
        let band = z[0] + (z[1] - z[0]) * 0.55;
        self.paint(Material::Metal);
        self.motion = motion::TREAD;
        for side in [-1.0_f32, 1.0] {
            self.block([side * half * 0.6 - half * 0.18, y[0] + 0.06, -0.5], [side * half * 0.6 + half * 0.18, y[1] - 0.08, z[0] + 0.02]);
        }
        self.motion = 0;
        let outline = rounded_outline(half, y, corner);
        self.paint(Material::Glow);
        self.prism(&outline, [-0.5, z[0]], [0.86, 0.9]);
        self.paint(Material::Metal);
        self.prism(&outline, [z[0], skirt], [0.9, 1.0]);
        self.paint(Material::Hull);
        let inset = rounded_outline(half - 0.01, [y[0] + 0.01, y[1] - 0.01], corner);
        self.prism(&inset, [skirt, band], [1.0, 1.0]);
        self.paint(Material::Trim);
        self.prism(&rounded_outline(half - 0.005, [y[0] + 0.005, y[1] - 0.005], corner), [band, band + SURVEY_BAND], [1.0, 1.0]);
        self.paint(Material::Hull);
        let rise = z[1] - band - SURVEY_BAND;
        for pair in [[0.0_f32, 1.0_f32], [0.6, 0.95], [1.0, 0.8]].windows(2) {
            self.prism(&inset, [band + SURVEY_BAND + rise * pair[0][0], band + SURVEY_BAND + rise * pair[1][0]], [pair[0][1], pair[1][1]]);
        }
    }

    /// A Survey Directorate hull of any plan, `outline` (`half` either side, from `y[0]` to
    /// `y[1]`, for the tracks hidden under it), as `survey_skirted_slab` draws one: a glow ring
    /// and gunmetal skirt, a ceramic body with one band of the team's color round its waist,
    /// rounding over on top. Each role's plan is its own, so a role reads from above: slabs
    /// for direct fire, eggs for artillery, discs for anti-air, long ovals for missiles.
    pub(super) fn survey_skirted(&mut self, outline: &[[f32; 2]], half: f32, y: [f32; 2], z: [f32; 2]) {
        let skirt = z[0] + (z[1] - z[0]) * 0.3;
        let band = z[0] + (z[1] - z[0]) * 0.55;
        self.paint(Material::Metal);
        self.motion = motion::TREAD;
        for side in [-1.0_f32, 1.0] {
            self.block([side * half * 0.5 - half * 0.15, y[0] + 0.08, -0.5], [side * half * 0.5 + half * 0.15, y[1] - 0.1, z[0] + 0.02]);
        }
        self.motion = 0;
        self.paint(Material::Glow);
        self.prism(outline, [-0.5, z[0]], [0.86, 0.9]);
        self.paint(Material::Metal);
        self.prism(outline, [z[0], skirt], [0.9, 1.0]);
        self.paint(Material::Hull);
        self.prism(outline, [skirt, band], [0.985, 0.985]);
        self.paint(Material::Trim);
        self.prism(outline, [band, band + SURVEY_BAND], [0.995, 0.995]);
        self.paint(Material::Hull);
        let rise = z[1] - band - SURVEY_BAND;
        for pair in [[0.0_f32, 0.985_f32], [0.6, 0.94], [1.0, 0.78]].windows(2) {
            self.prism(outline, [band + SURVEY_BAND + rise * pair[0][0], band + SURVEY_BAND + rise * pair[1][0]], [pair[0][1], pair[1][1]]);
        }
    }

    /// A Survey Directorate gun from `at` forward to `tip` along Y: a thin gunmetal barrel in a
    /// shroud, ringed with collars at `collars` along Y, its muzzle capped in ceramic, kicking
    /// back as it fires.
    pub(super) fn survey_gun(&mut self, at: [f32; 3], tip: f32, radius: f32, collars: &[f32]) {
        let [x, y, z] = at;
        self.paint(Material::Metal);
        self.moving(motion::RECOIL, at, |mesh| {
            mesh.body(x, &[[y, radius * 1.25, radius * 1.25, z], [tip - 0.06, radius, radius, z]], 8);
            for &along in collars {
                mesh.body(x, &[[along, radius * 1.6, radius * 1.6, z], [along + 0.025, radius * 1.6, radius * 1.6, z]], 8);
            }
            mesh.paint(Material::Hull);
            mesh.body(x, &[[tip - 0.07, radius * 1.45, radius * 1.45, z], [tip, radius * 1.45, radius * 1.45, z]], 8);
        });
        self.flash([x, tip - 0.03, z], radius * 1.8);
    }

    /// A Survey Directorate laser from `at` forward to its lens at `tip` along Y: a sealed emitter
    /// that never kicks, ringed with lit coils at `coils` along Y, to a lens that glows and flares
    /// as it fires.
    pub(super) fn survey_laser(&mut self, at: [f32; 3], tip: f32, radius: f32, coils: &[f32]) {
        let [x, y, z] = at;
        self.paint(Material::Metal);
        self.body(x, &[[y, radius * 1.35, radius * 1.35, z], [tip - 0.05, radius, radius, z]], 8);
        self.paint(Material::Glow);
        for &along in coils {
            self.body(x, &[[along, radius * 1.65, radius * 1.65, z], [along + 0.018, radius * 1.65, radius * 1.65, z]], 8);
        }
        self.paint(Material::Hull);
        self.body(x, &[[tip - 0.07, radius * 1.6, radius * 1.6, z], [tip - 0.015, radius * 1.75, radius * 1.75, z]], 8);
        self.paint(Material::Glow);
        self.body(x, &[[tip - 0.02, radius * 1.3, radius * 1.3, z], [tip, radius * 0.7, radius * 0.7, z]], 8);
        self.flash([x, tip, z], radius * 1.8);
    }

    /// A Survey Directorate walker's legs, `hip` either side: straight ceramic pillars `thick`
    /// through, a gunmetal knee shield on each, and flat gunmetal feet `foot` across, swinging
    /// as it walks. `lean` sets how far forward the knee and ankle stand.
    pub(super) fn survey_pillar_legs(&mut self, hip: f32, thick: f32, lean: [f32; 2], foot: f32) {
        // Three legs, where the Garrison's walkers have two: one either side forward, and one
        // behind on the middle, which strides with the left. A round gunmetal hub joins them.
        self.paint(Material::Metal);
        self.lens_of([0.0, -0.03], -0.1, [hip * 0.8, 0.14], 0.08, 12);
        for [x, y] in [[-hip, 0.07], [hip, 0.07], [0.0, -0.17]] {
            let (top, knee, ankle) = ([x, y, -0.05], [x * 1.08, y + lean[0], -0.26], [x * 1.12, y + lean[1], -0.44]);
            self.moving(motion::SWING, top, |mesh| {
                mesh.paint(Material::Hull);
                // Round at the hip, drawn in to the knee and again to the ankle.
                mesh.ball(top, thick * 1.25, 8, 4);
                mesh.tube(top, knee, thick * 1.1);
                mesh.tube(knee, ankle, thick * 0.88);
                mesh.paint(Material::Metal);
                mesh.frustum([knee[0], knee[1]], [-0.29, -0.23], [thick * 1.15, thick * 1.15], 10);
                mesh.frustum([ankle[0], ankle[1]], [-0.5, -0.44], [foot, foot * 0.8], 12);
            });
        }
    }

    /// One of the three legs of a Survey Directorate rig: a round ceramic pillar from `hip` down to
    /// a flat foot at `foot`, `thick` through, with a band of light at its knee. One either side
    /// forward and one behind, which steps with the left; each leans from its hip with its foot
    /// level, as the Breakers' four do (`motion::TROT`).
    pub(super) fn survey_pillar(&mut self, hip: [f32; 3], foot: [f32; 2], thick: f32) {
        const SIDES: usize = 10;
        let sole = [foot[0], foot[1], -0.47];
        let ring = |t: f32, radius: f32| -> Vec<Vec3> {
            let at = |axis: usize| hip[axis] + (sole[axis] - hip[axis]) * t;
            (0..SIDES)
                .map(|index| {
                    let (sin, cos) = (0.3 + index as f32 / SIDES as f32 * std::f32::consts::TAU).sin_cos();
                    Vec3::new(at(0) + cos * radius, at(1) + sin * radius, at(2))
                })
                .collect()
        };
        self.moving(motion::SWING | motion::TROT, hip, |mesh| {
            // Swelling to the knee and drawn in to the ankle, all one skin.
            for (material, [from, to], [wide, narrow]) in [(Material::Hull, [0.0, 0.42], [0.8, 1.1]), (Material::Glow, [0.42, 0.47], [0.95, 0.95]), (Material::Hull, [0.47, 0.9], [1.1, 0.6]), (Material::Metal, [0.9, 1.0], [0.6, 0.7])] {
                mesh.paint(material);
                let (top, bottom) = (ring(from, thick * wide), ring(to, thick * narrow));
                let middle = top.iter().chain(&bottom).copied().sum::<Vec3>() / (SIDES * 2) as f32;
                for index in 0..SIDES {
                    let next = (index + 1) % SIDES;
                    mesh.face(&[top[index], top[next], bottom[next], bottom[index]], middle);
                }
            }
            mesh.frustum(foot, [-0.5, -0.465], [thick * 1.4, thick], 12);
        });
    }

    /// A ring lying flat about the middle, from `reach[0]` out to `reach[1]` and
    /// from `z[0]` to `z[1]`: what the commander's legs hang from.
    pub(super) fn survey_orbit(&mut self, reach: [f32; 2], z: [f32; 2], segments: usize, material: Material) {
        self.circled(segments, material, |cos, sin| [[reach[0], z[0]], [reach[1], z[0]], [reach[1], z[1]], [reach[0], z[1]]].map(|[out, up]| Vec3::new(cos * out, sin * out, up)));
    }

    /// A ring standing on edge across the shape, its middle at height `z`, from `reach[0]` out to
    /// `reach[1]` and from `y[0]` to `y[1]` along.
    pub(super) fn survey_hoop(&mut self, reach: [f32; 2], z: f32, y: [f32; 2], segments: usize, material: Material) {
        self.circled(segments, material, |cos, sin| [[reach[0], y[0]], [reach[1], y[0]], [reach[1], y[1]], [reach[0], y[1]]].map(|[out, along]| Vec3::new(cos * out, along, z + sin * out)));
    }

    /// The faces of a ring through the cross-section `section` gives at each angle's cosine and
    /// sine: only its skin, with none hidden between its segments.
    fn circled(&mut self, segments: usize, material: Material, section: impl Fn(f32, f32) -> [Vec3; 4]) {
        self.paint(material);
        let at = |index: usize| {
            let (sin, cos) = (0.3 + index as f32 / segments as f32 * std::f32::consts::TAU).sin_cos();
            section(cos, sin)
        };
        for index in 0..segments {
            let (from, to) = (at(index), at((index + 1) % segments));
            let middle = from.iter().chain(&to).copied().sum::<Vec3>() / 8.0;
            for corner in 0..4 {
                let next = (corner + 1) % 4;
                self.face(&[from[corner], from[next], to[next], to[corner]], middle);
            }
        }
    }

    /// A Survey Directorate ship's hull along `side` (`[half width, y]` from the stern to the
    /// bow, mirrored, as `hull` takes it; `survey_side` makes one), sealed in ceramic: its sides
    /// round over from a narrow keel into the deck with no hard line anywhere, and one band of
    /// the team's color along the deck edge. The deck is at -0.2, and -0.16 forward of
    /// `forecastle`, as on a shared hull, where the turrets stand.
    pub(super) fn survey_hull(&mut self, side: &[[f32; 2]], forecastle: f32) {
        let both_sides = |side: &[[f32; 2]]| side.iter().copied().chain(side.iter().rev().map(|&[x, y]| [-x, y])).collect::<Vec<_>>();
        let outline = both_sides(side);
        self.paint(Material::Metal);
        self.prism(&outline, [-0.5, -0.46], [0.5, 0.6]);
        self.paint(Material::Hull);
        for pair in [[-0.46_f32, 0.6_f32], [-0.32, 0.92], [-0.22, 1.0], [-0.2, 0.95]].windows(2) {
            self.prism(&outline, [pair[0][0], pair[1][0]], [pair[0][1], pair[1][1]]);
        }
        let crossing = side.windows(2).find(|pair| pair[0][1] <= forecastle && pair[1][1] > forecastle).map(|pair| {
            let along = (forecastle - pair[0][1]) / (pair[1][1] - pair[0][1]);
            [pair[0][0] + (pair[1][0] - pair[0][0]) * along, forecastle]
        });
        let fore: Vec<[f32; 2]> = crossing.into_iter().chain(side.iter().copied().filter(|point| point[1] > forecastle)).collect();
        if fore.len() > 1 {
            self.prism(&both_sides(&fore), [-0.2, -0.16], [0.95, 0.9]);
        }
        self.paint(Material::Trim);
        self.prism(&outline, [-0.27, -0.205], [0.985, 1.0]);
    }

    /// A Survey Directorate gun turret: a low team-colored lens, its barrels out of its face at
    /// half its height as a shared turret's are (`barrels`), with a ceramic crown and a
    /// black-glass sight. Round where the Garrison's are flat-plated gun houses.
    pub(super) fn survey_turret(&mut self, z: [f32; 2], radius: f32, barrels: usize, length: f32) {
        self.paint(Material::Hull);
        self.lens([0.0, -radius * 0.05], z[0], [radius, radius * 1.05], z[1] - z[0]);
        self.paint(Material::Trim);
        self.frustum([0.0, -radius * 0.05], [z[0] + (z[1] - z[0]) * 0.18, z[0] + (z[1] - z[0]) * 0.34], [radius * 1.004, radius * 0.99], 16);
        self.paint(Material::Glass);
        self.lens([0.0, radius * 0.35], z[0] + (z[1] - z[0]) * 0.72, [radius * 0.35, radius * 0.22], (z[1] - z[0]) * 0.3);
        self.barrels([0.0, 0.0], z, radius, barrels, length, false);
    }

    /// A Survey Directorate ship's array mast at `y` from `foot` up to `top`: a thin gunmetal
    /// mast with a black-glass array panel facing ahead and a gold bead at its head.
    pub(super) fn survey_mast(&mut self, y: f32, foot: f32, top: f32, width: f32) {
        self.paint(Material::Metal);
        self.frustum([0.0, y], [foot, top], [0.014, 0.009], 6);
        self.paint(Material::Glass);
        let panel = foot + (top - foot) * 0.55;
        self.block([-width, y - 0.012, panel], [width, y + 0.012, panel + width * 1.2]);
        self.paint(Material::Panel);
        self.ball([0.0, y, top], 0.018, 6, 3);
    }

    /// A Survey Directorate aircraft: a blended body through `body` and a wing from `wing`'s
    /// root to its tip (`[root x, tip x]`, chords and half thicknesses as `wings` takes them),
    /// with no tail, one band of the team's color along the wing's trailing edge, a gold visor
    /// through `visor`, and a glowing engine slot at the tail of the body.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn survey_wing_body(&mut self, body: &[[f32; 4]], span: [f32; 2], root_chord: [f32; 2], tip_chord: [f32; 2], thick: [f32; 2], z: f32, visor: &[[f32; 4]]) {
        self.paint(Material::Hull);
        self.body(0.0, body, 8);
        self.wings(span[0], span[1], root_chord, tip_chord, thick, z);
        self.paint(Material::Trim);
        let band = |chord: [f32; 2]| [chord[0] + 0.02, chord[0] + 0.02 + SURVEY_BAND * 1.2];
        self.wings(span[0] + 0.02, span[1] - 0.01, band(root_chord), band(tip_chord), [thick[0] * 1.15, thick[1] * 1.15], z);
        self.paint(Material::Panel);
        self.body(0.0, visor, 6);
        let tail = body[0];
        self.paint(Material::Glow);
        self.block([-tail[1] * 0.8, tail[0], tail[3] - tail[2] * 0.5], [tail[1] * 0.8, tail[0] + 0.02, tail[3] + tail[2] * 0.5]);
        self.detail(|mesh| {
            // Black glass inlaid down its spine, a smooth intake at each wing's root, and a lamp at
            // each tip.
            mesh.paint(Material::Glass);
            let spine: Vec<[f32; 4]> = body[..body.len() - 2].iter().map(|&[y, wide, tall, up]| [y, wide * 0.32, tall * 0.24, up + tall * 0.9]).collect();
            mesh.body(0.0, &spine, 6);
            let (x, front, thin) = (span[0] + 0.045, root_chord[1] - 0.05, thick[0]);
            for side in [-1.0_f32, 1.0] {
                mesh.paint(Material::Hull);
                mesh.body(side * x, &[[front - 0.24, 0.01, 0.006, z + thin], [front - 0.12, 0.026, 0.02, z + thin], [front, 0.026, 0.02, z + thin]], 8);
                mesh.paint(Material::Panel);
                mesh.body(side * x, &[[front - 0.012, 0.029, 0.023, z + thin], [front + 0.003, 0.029, 0.023, z + thin]], 8);
                mesh.paint(Material::Glow);
                let (tip, middle) = (side * (span[1] - 0.008), (tip_chord[0] + tip_chord[1]) * 0.5);
                mesh.block([tip - 0.006, middle - 0.02, z - 0.008], [tip + 0.006, middle + 0.02, z + 0.01]);
            }
        });
    }

    /// A Survey Directorate jet's wings: thin, and curving back through `stations`, each
    /// `[x, trailing edge, leading edge, half thickness]` from the root out, about the height `z`,
    /// with one band of the team's color along the trailing edge and round tips.
    pub(super) fn survey_swept_wing(&mut self, stations: &[[f32; 4]], z: f32) {
        for pair in stations.windows(2) {
            let ([root, root_back, root_front, root_thick], [tip, tip_back, tip_front, tip_thick]) = (pair[0], pair[1]);
            self.paint(Material::Hull);
            self.wings(root, tip, [root_back, root_front], [tip_back, tip_front], [root_thick, tip_thick], z);
            let band = |back: f32, front: f32| [back + (front - back) * 0.08, back + (front - back) * 0.08 + SURVEY_BAND.min((front - back) * 0.4)];
            self.paint(Material::Trim);
            self.wings(root, tip, band(root_back, root_front), band(tip_back, tip_front), [root_thick + 0.004, tip_thick + 0.003], z);
        }
        let [x, back, front, thick] = stations[stations.len() - 1];
        let (middle, half) = ((back + front) * 0.5, (front - back) * 0.5);
        self.paint(Material::Hull);
        for side in [-1.0_f32, 1.0] {
            self.prism(&ellipse([x * side, middle], [(0.5 - x).min(half), half], 12), [z - thick, z + thick], [1.0, 1.0]);
        }
    }

    /// A Survey Directorate jet engine about `[x, y, z]`, `radius` round and `long`: a smooth
    /// ceramic pod with a gold ring for a lip, black glass within it, and a lit exhaust.
    pub(super) fn survey_engine(&mut self, [x, y, z]: [f32; 3], radius: f32, long: f32) {
        const SIDES: usize = 10;
        let (back, front) = (y - long * 0.5, y + long * 0.5);
        self.paint(Material::Hull);
        self.body(x, &[[back, radius * 0.6, radius * 0.6, z], [back + long * 0.35, radius, radius, z], [front, radius * 0.95, radius * 0.95, z]], SIDES);
        self.paint(Material::Panel);
        self.body(x, &[[front - long * 0.1, radius * 1.1, radius * 1.1, z], [front, radius * 1.05, radius * 1.05, z]], SIDES);
        // Its two ends are flat discs, just clear of the pod's.
        for (material, y, reach) in [(Material::Glass, front + 0.003, radius * 0.8), (Material::Glow, back - 0.003, radius * 0.52)] {
            self.paint(material);
            let disc: [Vec3; SIDES] = std::array::from_fn(|index| {
                let (sin, cos) = (index as f32 / SIDES as f32 * std::f32::consts::TAU).sin_cos();
                Vec3::new(x + cos * reach, y, z + sin * reach)
            });
            self.face(&disc, Vec3::new(x, (back + front) * 0.5, z));
        }
    }

    /// A level halo of a wing about `center`, from `reach[0]` out to `reach[1]`: light round its
    /// inner lip, then ceramic, then the team's color round its rim.
    pub(super) fn survey_halo_wing(&mut self, center: [f32; 2], [inner, outer]: [f32; 2]) {
        const SEGMENTS: usize = 16;
        let wide = outer - inner;
        let at = |index: usize, reach: f32, height: f32| {
            let angle = index as f32 / SEGMENTS as f32 * std::f32::consts::TAU;
            Vec3::new(center[0] + angle.cos() * reach, center[1] + angle.sin() * reach, height)
        };
        for (material, from, to, low, high) in [(Material::Glow, inner, inner + wide * 0.12, -0.01, 0.014), (Material::Hull, inner + wide * 0.12, inner + wide * 0.6, -0.02, 0.03), (Material::Trim, inner + wide * 0.6, outer, -0.016, 0.024)] {
            self.paint(material);
            for index in 0..SEGMENTS {
                let next = (index + 1) % SEGMENTS;
                let ring = |height: f32| [at(index, from, height), at(next, from, height), at(next, to, height), at(index, to, height)];
                let (under, over) = (ring(low), ring(high));
                let middle = under.iter().chain(&over).copied().sum::<Vec3>() / 8.0;
                self.face(&under, middle);
                self.face(&over, middle);
                // Only the walls that show: the inner lip's, the rim's, and the step up between.
                if material != Material::Trim {
                    self.face(&[under[0], under[1], over[1], over[0]], middle);
                }
                if material != Material::Glow {
                    self.face(&[under[3], under[2], over[2], over[3]], middle);
                }
            }
        }
    }

    /// A pair of thin ceramic fins leaning out from `x` either side, from `y` at their feet at
    /// height `z` up by `rise`, raked back.
    pub(super) fn survey_fins(&mut self, x: f32, [back, front]: [f32; 2], z: f32, rise: f32) {
        self.paint(Material::Hull);
        for side in [-1.0_f32, 1.0] {
            let fin = |thick: f32| {
                let (foot, tip) = (x * side + thick, (x + rise * 0.6) * side + thick);
                [Vec3::new(foot, back, z), Vec3::new(foot, front, z), Vec3::new(tip, back + (front - back) * 0.3, z + rise), Vec3::new(tip, (back - (front - back) * 0.2).max(-0.5), z + rise)]
            };
            self.cuboid(fin(-0.005), fin(0.005));
        }
    }

    /// A Survey Directorate transport's body: a flattened ceramic pod `half` either side, from
    /// `y[0]` to `y[1]` along and `z[0]` to `z[1]` high, rounded at both ends, one band of the
    /// team's color round its waist and another over its back, a gold visor, and a lit slot aft.
    pub(super) fn survey_cargo_pod(&mut self, half: f32, y: [f32; 2], z: [f32; 2]) {
        let outline = rounded_outline(half, y, half * 0.9);
        let tall = z[1] - z[0];
        self.paint(Material::Metal);
        self.prism(&outline, [z[0], z[0] + tall * 0.12], [0.72, 0.86]);
        self.paint(Material::Hull);
        for pair in [[0.12_f32, 0.86_f32], [0.36, 1.0], [0.62, 1.0], [0.86, 0.84], [1.0, 0.58]].windows(2) {
            self.prism(&outline, [z[0] + tall * pair[0][0], z[0] + tall * pair[1][0]], [pair[0][1], pair[1][1]]);
        }
        self.paint(Material::Trim);
        self.prism(&outline, [z[0] + tall * 0.42, z[0] + tall * 0.58], [1.012, 1.012]);
        let back = y[0] + (y[1] - y[0]) * 0.16;
        self.prism(&rounded_outline(half * 0.42, [back, y[0] + (y[1] - y[0]) * 0.56], half * 0.3), [z[1] - tall * 0.02, z[1] + tall * 0.05], [1.0, 0.92]);
        self.paint(Material::Panel);
        self.lens([0.0, y[1] - half * 1.05], z[0] + tall * 0.66, [half * 0.62, half * 0.8], tall * 0.34);
        self.paint(Material::Glow);
        self.block([-half * 0.45, y[0] - 0.004, z[0] + tall * 0.2], [half * 0.45, y[0] + 0.02, z[0] + tall * 0.38]);
    }

    /// A Survey Directorate transport's rotors: a pair of duct rings `radius` across at each of
    /// `along`, `out` either side, on a ceramic spar, with two dark blades crossing in each.
    pub(super) fn survey_rotors(&mut self, out: f32, along: &[f32], radius: f32) {
        for &y in along {
            self.paint(Material::Hull);
            self.wings(0.08, out - radius * 0.8, [y - 0.05, y + 0.05], [y - 0.03, y + 0.03], [0.024, 0.016], 0.06);
            for x in [-out, out] {
                self.duct_ring([x, y], [0.04, 0.115], radius);
                self.paint(Material::Hull);
                self.frustum([x, y], [0.05, 0.11], [radius * 0.2, radius * 0.14], 8);
                self.paint(Material::Metal);
                let blade = radius * 0.84;
                self.moving(motion::SPIN, [x, y, 0.0], |mesh| {
                    mesh.block([x - blade, y - 0.014, 0.076], [x + blade, y + 0.014, 0.088]);
                    mesh.block([x - 0.014, y - blade, 0.076], [x + 0.014, y + blade, 0.088]);
                });
            }
        }
    }

    /// A Survey Directorate ship's superstructure: one teardrop, round aft and drawn to a point
    /// forward, `half` either side, from `y[0]` to `y[1]`, rising from the deck to `top` and
    /// rounding over, with a black-glass bridge band across its front and gold foil along it.
    pub(super) fn survey_teardrop(&mut self, half: f32, y: [f32; 2], top: f32) {
        let outline = teardrop(half, y);
        let rise = top + 0.2;
        self.paint(Material::Hull);
        for pair in [[0.0_f32, 1.0_f32], [0.6, 0.86], [1.0, 0.4]].windows(2) {
            self.prism(&outline, [-0.2 + rise * pair[0][0], -0.2 + rise * pair[1][0]], [pair[0][1], pair[1][1]]);
        }
        self.paint(Material::Glass);
        self.prism(&outline, [-0.2 + rise * 0.5, -0.2 + rise * 0.6], [0.93, 0.915]);
        self.paint(Material::Panel);
        self.prism(&outline, [-0.2 + rise * 0.2, -0.2 + rise * 0.25], [1.004, 1.0]);
    }

    /// A Survey Directorate factory's floor: a sealed ceramic disc `radius` across and along,
    /// floating over a ring of light, never seen to touch the ground, its top at `top`, with the
    /// team's band round its rim, a black-glass bay ringed in gold foil, and guide lights round
    /// the bay, lit while it builds.
    pub(super) fn survey_plinth(&mut self, radius: [f32; 2], top: f32) {
        let outline = ellipse([0.0, 0.0], radius, 20);
        self.paint(Material::Glow);
        self.prism(&outline, [-0.5, -0.475], [0.86, 0.94]);
        self.paint(Material::Hull);
        self.prism(&outline, [-0.475, top - 0.012], [0.96, 1.0]);
        self.prism(&outline, [top - 0.012, top], [1.0, 0.975]);
        self.paint(Material::Trim);
        self.prism(&outline, [top - 0.04, top - 0.016], [1.006, 1.006]);
        self.paint(Material::Panel);
        self.prism(&ellipse([0.0, 0.0], [radius[0] * 0.7, radius[1] * 0.7], 20), [top, top + 0.003], [1.0, 1.0]);
        self.paint(Material::Glass);
        self.prism(&ellipse([0.0, 0.0], [radius[0] * 0.64, radius[1] * 0.64], 20), [top + 0.003, top + 0.006], [1.0, 1.0]);
        self.paint(Material::Glow);
        self.moving(motion::PULSE, [0.0; 3], |mesh| {
            for step in 0..6 {
                let angle = (step as f32 + 0.5) / 6.0 * std::f32::consts::TAU;
                let (x, y) = (angle.cos() * radius[0] * 0.67, angle.sin() * radius[1] * 0.67);
                mesh.block([x - 0.012, y - 0.012, top + 0.003], [x + 0.012, y + 0.012, top + 0.012]);
            }
        });
    }

    /// A Survey Directorate ring gate: a ceramic arch standing across the bay at `x`, from the
    /// floor at `z` either side `half` out to `rise` above it, `thick` through along X, with a
    /// lip of light round its inside and a black-glass array at its crown. What the factory
    /// makes takes shape inside its rings, which are what tells its factories from the
    /// Garrison's sheds and cranes from any distance.
    pub(super) fn survey_gate(&mut self, x: f32, half: f32, z: f32, rise: f32, thick: f32) {
        const SEGMENTS: usize = 8;
        let band = half * 0.13;
        let at = |index: usize, inset: f32, along: f32| {
            let angle = index as f32 / SEGMENTS as f32 * std::f32::consts::PI;
            Vec3::new(along, angle.cos() * (half - inset), z + angle.sin() * (rise - inset))
        };
        for (material, from, to) in [(Material::Hull, 0.0, band * 0.75), (Material::Glow, band * 0.75, band)] {
            self.paint(material);
            let width = if material == Material::Glow { thick * 0.6 } else { thick };
            for index in 0..SEGMENTS {
                let side = |along: f32| [at(index, to, along), at(index + 1, to, along), at(index + 1, from, along), at(index, from, along)];
                self.cuboid(side(x - width * 0.5), side(x + width * 0.5));
            }
        }
        // Feet that flow down into the floor, and the array at its crown.
        self.paint(Material::Hull);
        for side in [-1.0_f32, 1.0] {
            let y = side * (half - band * 0.4);
            self.frustum([x, y], [z - 0.02, z + 0.05], [band * 0.95, band * 0.5], 6);
        }
        self.paint(Material::Glass);
        self.block([x - thick * 0.55, -band * 1.6, z + rise - band * 0.2], [x + thick * 0.55, band * 1.6, z + rise + 0.012]);
        self.paint(Material::Trim);
        self.block([x - thick * 0.45, -band * 1.2, z + rise + 0.012], [x + thick * 0.45, band * 1.2, z + rise + 0.03]);
    }

    /// A Survey Directorate lift ring: a flat ring of ceramic `radius` about the middle,
    /// floating at `z`, its inside lit, held up on three slender curved pylons from the floor
    /// at `floor`, over which an aircraft is made and lifts away.
    pub(super) fn survey_lift_ring(&mut self, radius: f32, z: f32, floor: f32, pylons: bool) {
        const SEGMENTS: usize = 10;
        let at = |index: usize, reach: f32, height: f32| {
            let angle = index as f32 / SEGMENTS as f32 * std::f32::consts::TAU;
            Vec3::new(angle.cos() * reach, angle.sin() * reach, height)
        };
        for (material, inner, outer) in [(Material::Hull, 0.88, 1.0), (Material::Glow, 0.85, 0.88)] {
            self.paint(material);
            for index in 0..SEGMENTS {
                let next = (index + 1) % SEGMENTS;
                let ring = |height: f32| [at(index, radius * inner, height), at(next, radius * inner, height), at(next, radius * outer, height), at(index, radius * outer, height)];
                self.cuboid(ring(z), ring(z + 0.035));
            }
        }
        if pylons {
            self.paint(Material::Hull);
            for step in 0..3 {
                let angle = (step as f32 / 3.0 + 0.08) * std::f32::consts::TAU;
                let (x, y) = (angle.cos(), angle.sin());
                let foot = [x * radius * 1.12, y * radius * 1.12, floor];
                let knee = [x * radius * 1.1, y * radius * 1.1, (floor + z) * 0.5];
                let head = [x * radius * 0.97, y * radius * 0.97, z + 0.01];
                self.beam(foot, knee, 0.022, 0.022);
                self.beam(knee, head, 0.018, 0.018);
                self.frustum([foot[0], foot[1]], [floor - 0.01, floor + 0.03], [0.05, 0.03], 10);
            }
        }
    }

    /// A Survey Directorate dock's arms: two long, low sealed ceramic hulls down the north and
    /// south sides, rounded at both ends, each with a lit waterline and the team's band, the
    /// open slip between them.
    pub(super) fn survey_dock_arms(&mut self) {
        for side in [-1.0_f32, 1.0] {
            let middle = side * 0.405;
            let outline: Vec<[f32; 2]> = rounded_outline(0.09, [-0.495, 0.495], 0.085).into_iter().map(|[across, along]| [along, middle + across]).collect();
            self.paint(Material::Glow);
            self.prism(&outline, [-0.5, -0.47], [0.9, 0.94]);
            self.paint(Material::Hull);
            self.prism(&outline, [-0.47, -0.32], [0.94, 0.85]);
            self.paint(Material::Trim);
            self.prism(&outline, [-0.4, -0.38], [0.9, 0.9]);
            self.paint(Material::Glow);
            self.moving(motion::PULSE, [0.0; 3], |mesh| {
                for x in [-0.47_f32, 0.47] {
                    mesh.block([x - 0.015, middle - 0.015, -0.33], [x + 0.015, middle + 0.015, -0.3]);
                }
            });
        }
    }

    /// A Survey Directorate lens pod standing at `center` on the floor at `z`: a gold-foiled
    /// collar under a sealed lens with a black-glass face.
    pub(super) fn survey_station(&mut self, center: [f32; 2], z: f32, radius: f32, height: f32) {
        let at = |share: f32| z + height * share;
        self.paint(Material::Panel);
        self.frustum(center, [at(0.0), at(0.25)], [radius * 0.8, radius], 8);
        self.paint(Material::Hull);
        self.frustum(center, [at(0.25), at(0.8)], [radius, radius * 0.7], 8);
        self.paint(Material::Glass);
        self.frustum(center, [at(0.8), at(1.0)], [radius * 0.7, radius * 0.2], 8);
    }

    /// A Survey Directorate flat ring: a ceramic annulus from `inner` to `outer` about `center`,
    /// from `z[0]` to `z[1]`, in `segments`, its inner edge lit if `lit`.
    pub(super) fn survey_ring(&mut self, center: [f32; 2], z: [f32; 2], inner: f32, outer: f32, segments: usize, lit: bool) {
        let at = |index: usize, reach: f32, height: f32| {
            let angle = 0.3 + index as f32 / segments as f32 * std::f32::consts::TAU;
            Vec3::new(center[0] + angle.cos() * reach, center[1] + angle.sin() * reach, height)
        };
        let lip = if lit { inner + (outer - inner) * 0.2 } else { inner };
        let parts: &[(Material, f32, f32)] = if lit { &[(Material::Hull, lip, outer), (Material::Glow, inner, lip)] } else { &[(Material::Hull, inner, outer)] };
        for &(material, from, to) in parts {
            self.paint(material);
            for index in 0..segments {
                let next = (index + 1) % segments;
                let ring = |height: f32| [at(index, from, height), at(next, from, height), at(next, to, height), at(index, to, height)];
                self.cuboid(ring(z[0]), ring(z[1]));
            }
        }
    }

    /// A Survey Directorate structure's floor: a sealed ceramic disc `radius` across about the
    /// middle, floating over a ring of light, its top at `top`, with the team's band round it.
    pub(super) fn survey_disc(&mut self, radius: f32, top: f32) {
        let outline = ellipse([0.0, 0.0], [radius, radius], 20);
        let tall = top + 0.47;
        self.paint(Material::Glow);
        self.prism(&outline, [-0.5, -0.47], [0.84, 0.92]);
        self.paint(Material::Hull);
        self.prism(&outline, [-0.47, top - 0.02], [0.96, 1.0]);
        self.prism(&outline, [top - 0.02, top], [1.0, 0.94]);
        self.paint(Material::Trim);
        self.prism(&outline, [top - tall * 0.55, top - tall * 0.55 + 0.035], [1.008, 1.008]);
    }

    /// A Survey Directorate gun house on a defense's mount: a ceramic lens `radius` across from
    /// `z` up `height`, a gold ring at its foot, its crown in the team's color, which says whose
    /// it is from above, and a black-glass sight over its gun.
    pub(super) fn survey_gun_house(&mut self, z: f32, radius: f32, height: f32) {
        self.paint(Material::Panel);
        self.frustum([0.0, 0.0], [z, z + height * 0.14], [radius * 1.03, radius * 1.03], 16);
        self.paint(Material::Hull);
        self.lens([0.0, 0.0], z, [radius, radius], height);
        self.paint(Material::Trim);
        self.frustum([0.0, -radius * 0.08], [z + height * 0.74, z + height * 1.04], [radius * 0.72, radius * 0.34], 14);
        self.paint(Material::Glass);
        self.lens([0.0, radius * 0.52], z + height * 0.56, [radius * 0.36, radius * 0.26], height * 0.34);
    }

    /// A Survey Directorate gun raised from `from` to `to`, `radius` thick: a thin gunmetal barrel
    /// ringed with a collar at each share of its length in `collars`, its muzzle capped in ceramic.
    pub(super) fn survey_raised_gun(&mut self, from: [f32; 3], to: [f32; 3], radius: f32, collars: &[f32]) {
        let (start, end) = (Vec3::from(from), Vec3::from(to));
        let at = |share: f32| (start + (end - start) * share).to_array();
        self.moving(motion::RECOIL, from, |mesh| {
            mesh.paint(Material::Metal);
            mesh.tube(from, to, radius);
            for &along in collars {
                mesh.tube(at(along), at(along + 0.05), radius * 1.55);
            }
            mesh.paint(Material::Hull);
            mesh.tube(at(0.9), to, radius * 1.4);
        });
        self.flash(to, radius * 1.8);
    }

    /// A Survey Directorate array: an oval of black glass `half` either side leaning back from
    /// `foot` (y and z) to `head`, in a ring of the team's color.
    pub(super) fn survey_array(&mut self, half: f32, foot: [f32; 2], head: [f32; 2]) {
        const SIDES: usize = 20;
        let middle = Vec3::new(0.0, (foot[0] + head[0]) * 0.5, (foot[1] + head[1]) * 0.5);
        let up = Vec3::new(0.0, head[0] - foot[0], head[1] - foot[1]) * 0.5;
        let out = up.cross(Vec3::X).normalize_or_zero();
        // The rim, and the glass let into it, standing a little proud of both its faces.
        for (material, share, thick) in [(Material::Trim, 1.0_f32, 0.012_f32), (Material::Glass, 0.84, 0.018)] {
            self.paint(material);
            let ring = |side: f32| -> [Vec3; SIDES] {
                std::array::from_fn(|index| {
                    let (sin, cos) = (index as f32 / SIDES as f32 * std::f32::consts::TAU).sin_cos();
                    middle + Vec3::X * (cos * half * share) + up * (sin * share) + out * (side * thick)
                })
            };
            let (back, front) = (ring(-1.0), ring(1.0));
            self.face(&back, middle);
            self.face(&front, middle);
            for index in 0..SIDES {
                let next = (index + 1) % SIDES;
                self.face(&[back[index], back[next], front[next], front[index]], middle);
            }
        }
        // The gold foot it stands on.
        self.paint(Material::Panel);
        self.ball([0.0, foot[0], foot[1]], half * 0.14, 8, 4);
    }

    /// A Survey Directorate capsule standing at `center` from `z[0]` to `z[1]`, `radius` across: a
    /// ceramic cylinder with a gold collar at its foot and a domed cap in the team's color.
    pub(super) fn survey_capsule(&mut self, center: [f32; 2], z: [f32; 2], radius: f32) {
        let tall = z[1] - z[0];
        self.paint(Material::Panel);
        self.frustum(center, [z[0], z[0] + tall * 0.1], [radius * 1.08, radius * 1.08], 7);
        self.paint(Material::Hull);
        self.frustum(center, [z[0] + tall * 0.1, z[1] - radius * 0.8], [radius, radius], 7);
        self.paint(Material::Trim);
        self.lens_of(center, z[1] - radius * 0.8, [radius, radius], radius * 0.8, 12);
    }

    /// Rings of light about a Survey Directorate mast at `center`, one at each height in `at` with
    /// its radius, that pulse together: a sonar's ping, and a shield's field gathering.
    pub(super) fn survey_pulses(&mut self, center: [f32; 2], at: &[[f32; 2]], thick: f32) {
        self.paint(Material::Glow);
        self.moving(motion::PULSE, [center[0], center[1], 0.0], |mesh| {
            for &[z, radius] in at {
                mesh.frustum(center, [z, z + thick], [radius, radius], if radius < 0.2 { 7 } else { 16 });
            }
        });
    }

    /// A Survey Directorate torpedo turret on a defense's mount: a low lens `radius` across with a
    /// pair of tubes about each of `pods` along X, sheathed in ceramic, their mouths lit.
    pub(super) fn survey_torpedo_turret(&mut self, radius: f32, pods: &[f32]) {
        self.paint(Material::Hull);
        self.lens([0.0, -0.04], -0.08, [radius, radius], 0.22);
        self.paint(Material::Trim);
        self.frustum([0.0, -0.08], [0.09, 0.17], [radius * 0.68, radius * 0.4], 14);
        for &pod in pods {
            for x in [pod - 0.075, pod + 0.075] {
                self.moving(motion::RECOIL, [x, 0.0, 0.04], |mesh| {
                    mesh.paint(Material::Hull);
                    mesh.body(x, &[[-0.12, 0.06, 0.06, 0.04], [0.32, 0.066, 0.066, 0.04]], 10);
                    mesh.paint(Material::Metal);
                    mesh.body(x, &[[0.32, 0.054, 0.054, 0.04], [0.45, 0.054, 0.054, 0.04]], 10);
                });
                self.paint(Material::Glow);
                self.block([x - 0.03, 0.45, 0.01], [x + 0.03, 0.46, 0.07]);
            }
            self.paint(Material::Panel);
            self.beam([pod - 0.15, 0.22, 0.04], [pod + 0.15, 0.22, 0.04], 0.02, 0.075);
        }
    }

    /// A Survey Directorate sonar's mast at `center` from `z[0]` to `z[1]`: `rings` rings of
    /// light, narrowing from `radius` as they rise, under a bead in the team's color.
    pub(super) fn survey_sonar_mast(&mut self, center: [f32; 2], z: [f32; 2], radius: f32, rings: usize) {
        let tall = z[1] - z[0];
        self.paint(Material::Metal);
        self.frustum(center, [z[0], z[1] - 0.05], [0.04, 0.025], 8);
        let at: Vec<[f32; 2]> = (0..rings).map(|ring| (ring as f32 + 1.0) / (rings as f32 + 1.0)).map(|share| [z[0] + tall * (0.2 + share * 0.65), radius * (1.15 - share * 0.5)]).collect();
        self.survey_pulses(center, &at, 0.035);
        self.paint(Material::Trim);
        self.ball([center[0], center[1], z[1] - 0.02], 0.065, 8, 4);
    }

    /// The outer floats of a Survey Directorate sonar: `count` lenses, `radius` across, in a ring
    /// `reach` out, each on a boom and capped in the team's color.
    pub(super) fn survey_sonar_floats(&mut self, count: usize, reach: f32, radius: f32) {
        for step in 0..count {
            let angle = (step as f32 + 0.5) / count as f32 * std::f32::consts::TAU;
            let (x, y) = (angle.cos() * reach, angle.sin() * reach);
            self.paint(Material::Metal);
            self.beam([x * 0.5, y * 0.5, -0.36], [x, y, -0.36], 0.018, 0.018);
            self.paint(Material::Hull);
            self.frustum([x, y], [-0.5, -0.3], [radius * 0.8, radius], 7);
            self.paint(Material::Trim);
            self.lens_of([x, y], -0.3, [radius, radius], radius * 0.7, 10);
        }
    }

    /// A Survey Directorate engineer's turntable: a ceramic lens under a gold collar, carrying
    /// `arms` round arms, each in gold foil with a ceramic ring at its elbow and one about the
    /// light at its tip. They fold and reach as every engineer's do (`engineer_tools`).
    pub(super) fn survey_engineer_arms(&mut self, arms: usize) {
        let wide = 0.24 + (arms as f32 - 1.0) * ENGINEER_ARM_SPACING * 0.2;
        self.paint(Material::Hull);
        self.lens([0.0, -0.12], -0.19, [wide, wide], 0.23);
        self.paint(Material::Trim);
        self.frustum([0.0, -0.12], [-0.09, -0.045], [wide * 1.005, wide], 18);
        let spacing = ENGINEER_ARM_SPACING;
        let half = (arms as f32 - 1.0) * 0.5 * spacing;
        let [shoulder_y, shoulder_z] = ENGINEER_SHOULDER;
        let [elbow_y, elbow_z] = ENGINEER_ELBOW;
        let [tip_y, tip_z] = ENGINEER_TOOL_TIP;
        self.paint(Material::Metal);
        self.tube([-half - 0.07, shoulder_y, shoulder_z], [half + 0.07, shoulder_y, shoulder_z], 0.05);
        for x in (0..arms).map(|index| index as f32 * spacing - half) {
            let elbow = [x, elbow_y, elbow_z];
            self.moving(motion::ARM, [x, shoulder_y, shoulder_z], |mesh| {
                mesh.paint(Material::Panel);
                mesh.tube([x, shoulder_y, shoulder_z], elbow, 0.042);
            });
            self.moving(motion::FOREARM, elbow, |mesh| {
                mesh.paint(Material::Hull);
                mesh.tube([x - 0.045, elbow_y, elbow_z], [x + 0.045, elbow_y, elbow_z], 0.056);
                mesh.paint(Material::Panel);
                mesh.tube(elbow, [x, tip_y - 0.03, 0.31], 0.034);
                mesh.survey_ring([x, tip_y], [0.29, 0.325], 0.036, 0.057, 10, false);
            });
            self.paint(Material::Glow);
            self.moving(motion::PULSE | motion::FOREARM, elbow, |mesh| mesh.frustum([x, tip_y], [tip_z, 0.3], [0.018, 0.04], 8));
        }
    }

    /// A Survey Directorate extractor of `tier` (0 to 2): a low collar floating over a ring of
    /// light, open over a glowing bore, with legs curving up to a hub over it, from which a gold
    /// spindle turns down into the deposit. Nothing about it stands tall or closed: it reads as a
    /// drill from any distance, where the generator reads as a tower.
    pub(super) fn survey_extractor(&mut self, tier: usize) {
        let collar = [0.42_f32, 0.46, 0.48][tier];
        let hub = [0.16_f32, 0.24, 0.32][tier];
        let outline = ellipse([0.0, 0.0], [collar, collar], 16);
        self.paint(Material::Glow);
        self.prism(&outline, [-0.5, -0.47], [0.84, 0.92]);
        self.survey_ring([0.0, 0.0], [-0.47, -0.32], 0.21, collar, 12, true);
        self.paint(Material::Trim);
        self.prism(&outline, [-0.41, -0.38], [1.01, 1.01]);
        self.paint(Material::Glass);
        self.frustum([0.0, 0.0], [-0.47, -0.45], [0.215, 0.215], 12);
        self.paint(Material::Glow);
        self.frustum([0.0, 0.0], [-0.45, -0.43], [0.15, 0.11], 12);
        let legs = if tier == 2 { 4 } else { 3 };
        self.paint(Material::Hull);
        for step in 0..legs {
            let angle = (step as f32 / legs as f32 + 1.0 / 12.0) * std::f32::consts::TAU;
            let (x, y) = (angle.cos(), angle.sin());
            let foot = [x * collar * 0.78, y * collar * 0.78, -0.33];
            let knee = [x * collar * 0.66, y * collar * 0.66, hub - 0.14];
            let head = [x * 0.08, y * 0.08, hub - 0.02];
            self.beam(foot, knee, 0.03, 0.026);
            self.beam(knee, head, 0.026, 0.022);
        }
        self.frustum([0.0, 0.0], [hub - 0.06, hub + 0.04], [0.1, 0.085], 10);
        self.paint(Material::Trim);
        self.frustum([0.0, 0.0], [hub + 0.04, hub + 0.075], [0.085, 0.05], 10);
        for ring in 0..tier {
            let z = -0.24 + (hub + 0.2) * (ring as f32 + 1.0) / (tier as f32 + 1.5);
            self.survey_ring([0.0, 0.0], [z, z + 0.025], 0.11, 0.2 - 0.03 * ring as f32, 10, true);
        }
        self.moving(motion::SPIN, [0.0; 3], |mesh| {
            mesh.paint(Material::Panel);
            mesh.frustum([0.0, 0.0], [-0.4, hub - 0.06], [0.025, 0.055], 8);
            for vane in 0..3 {
                let angle = vane as f32 / 3.0 * std::f32::consts::TAU;
                let (x, y) = (angle.cos(), angle.sin());
                mesh.beam([x * 0.03, y * 0.03, -0.34], [x * 0.12 - y * 0.05, y * 0.12 + x * 0.05, -0.12], 0.012, 0.028);
            }
            mesh.paint(Material::Glow);
            mesh.frustum([0.0, 0.0], [-0.44, -0.4], [0.004, 0.025], 8);
        });
    }

    /// A Survey Directorate generator of `tier` (0 to 2): a sealed disc floating over a ring of
    /// light, and on it a tall column of light caged in ceramic ribs under a glowing crown. As
    /// many floating rings as its tech level turn slowly round the column, narrowing toward the
    /// crown, each with a gold node, the nodes set round in a spiral.
    pub(super) fn survey_generator(&mut self, tier: usize) {
        let base = [0.4_f32, 0.44, 0.47][tier];
        let core = [0.13_f32, 0.12, 0.15][tier];
        let top = [0.36_f32, 0.39, 0.41][tier];
        let outline = ellipse([0.0, 0.0], [base, base], 16);
        self.paint(Material::Glow);
        self.prism(&outline, [-0.5, -0.47], [0.84, 0.92]);
        self.paint(Material::Hull);
        self.prism(&outline, [-0.47, -0.37], [0.96, 1.0]);
        self.prism(&outline, [-0.37, -0.35], [1.0, 0.9]);
        self.paint(Material::Trim);
        self.prism(&outline, [-0.43, -0.41], [1.008, 1.008]);
        self.paint(Material::Panel);
        self.frustum([0.0, 0.0], [-0.35, -0.34], [core * 2.2, core * 2.0], 12);
        self.paint(Material::Glow);
        self.frustum([0.0, 0.0], [-0.34, top], [core * 0.8, core * 0.8], 10);
        self.paint(Material::Hull);
        for rib in 0..6 {
            let angle = rib as f32 / 6.0 * std::f32::consts::TAU;
            self.frustum([angle.cos() * core, angle.sin() * core], [-0.34, top], [0.022, 0.022], 4);
        }
        self.frustum([0.0, 0.0], [top, top + 0.05], [core * 1.35, core * 1.1], 10);
        self.paint(Material::Trim);
        self.frustum([0.0, 0.0], [top - 0.035, top], [core * 1.3, core * 1.3], 10);
        self.paint(Material::Glow);
        self.frustum([0.0, 0.0], [top + 0.05, top + 0.09], [core * 1.1, core * 0.45], 10);
        let rings = [1, 2, 3][tier];
        let widest = base * [0.86_f32, 0.78, 0.68][tier];
        let narrowest = core * 2.1;
        for ring in 0..rings {
            // A ring alone hangs halfway up.
            let share = if rings == 1 { 0.5 } else { ring as f32 / (rings - 1) as f32 };
            let z = -0.24 + (top - 0.14 + 0.24) * share;
            let outer = widest + (narrowest - widest) * share;
            self.moving(motion::SPIN, [0.0; 3], |mesh| {
                mesh.survey_ring([0.0, 0.0], [z, z + 0.03], outer * 0.76, outer, 8, ring == 0);
                mesh.paint(Material::Panel);
                let angle = ring as f32 * 1.1;
                let (x, y) = (angle.cos() * outer, angle.sin() * outer);
                mesh.block([x - 0.025, y - 0.025, z - 0.01], [x + 0.025, y + 0.025, z + 0.04]);
            });
        }
    }

    /// The Survey Directorate's tactical missile defense mount, placed and sized as the Garrison's
    /// (`missile_defense_mount`): a round column to a sealed egg with a black-glass eye, held in a
    /// level ring of the team's color, with one short ringed gun.
    pub(super) fn survey_missile_defense(&mut self, foot: [f32; 3], width: f32) {
        let [x, y, z] = foot;
        let at = |height: f32| z + height * width;
        self.paint(Material::Hull);
        self.frustum([x, y], [z, at(0.2)], [0.42 * width, 0.3 * width], 10);
        self.paint(Material::Metal);
        self.frustum([x, y], [at(0.2), at(0.75)], [0.15 * width, 0.13 * width], 8);
        self.paint(Material::Hull);
        self.frustum([x, y], [at(0.68), at(0.95)], [0.16 * width, 0.32 * width], 10);
        self.lens_of([x, y], at(0.95), [0.32 * width, 0.32 * width], 0.5 * width, 10);
        self.paint(Material::Glass);
        self.lens_of([x, y + 0.13 * width], at(1.24), [0.12 * width, 0.12 * width], 0.17 * width, 6);
        let ring = |mesh: &mut Self, material: Material, reach: [f32; 2], z: [f32; 2]| {
            mesh.circled(12, material, |cos, sin| [[reach[0], z[0]], [reach[1], z[0]], [reach[1], z[1]], [reach[0], z[1]]].map(|[out, up]| Vec3::new(x + cos * out * width, y + sin * out * width, at(up))));
        };
        ring(self, Material::Trim, [0.36, 0.46], [0.86, 1.0]);
        self.paint(Material::Metal);
        self.tube([x, y + 0.2 * width, at(1.1)], [x, y + 0.85 * width, at(1.1)], 0.06 * width);
        self.tube([x, y + 0.55 * width, at(1.1)], [x, y + 0.62 * width, at(1.1)], 0.1 * width);
        self.paint(Material::Hull);
        self.tube([x, y + 0.78 * width, at(1.1)], [x, y + 0.88 * width, at(1.1)], 0.09 * width);
    }
}
