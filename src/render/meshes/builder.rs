//! What the models are drawn with: `MeshBuilder`, its boxes, bodies, wings and turrets, and
//! the outlines they are cut from. Parts that belong to one faction's look are with its models.

use glam::Vec3;

use super::*;

/// A flat face as it was added, for finding which of its edges are hard once the whole shape
/// is there.
pub(super) struct Face {
    pub(super) first_vertex: usize,
    pub(super) corners: Vec<Vec3>,
    pub(super) normal: Vec3,
    pub(super) pivot: Vec3,
    pub(super) layout: FaceLayout,
}

/// How a face's corners became vertices.
pub(super) enum FaceLayout {
    /// Four corners, cut into so many cells across and along.
    Grid { across: usize, along: usize },
    /// Any other number of corners: a middle, then two vertices for each edge, and a triangle for
    /// each edge from this index on.
    Fan { first_index: usize },
}

#[derive(Default)]
pub(super) struct MeshBuilder {
    pub(super) vertices: Vec<MeshVertex>,
    pub(super) indices: Vec<u32>,
    /// The flat faces of the shape being built, for its edges.
    pub(super) faces: Vec<Face>,
    /// Whether the faces drawn now make up a ball, whose edges are all soft.
    pub(super) round: bool,
    /// What the parts added next are made of.
    pub(super) material: Material,
    /// How the parts added next move, and about where.
    pub(super) motion: u32,
    pub(super) pivot: Vec3,
    /// Whether large faces are cut into grids, for shapes shaded where their parts meet.
    pub(super) subdivide: bool,
    /// How far each side of a box drawn now leans in, as a share of its height (`ARMOR_SLOPE`),
    /// or zero for upright boxes.
    pub(super) slope: f32,
    /// The muzzles of the guns and launchers drawn so far, where shots leave them.
    pub(super) muzzles: Vec<Muzzle>,
    /// The pivot of the barrel drawn last, which its muzzle is raised and lowered about.
    pub(super) barrel_pivot: Option<Vec3>,
    /// Which of its unit's weapons the muzzles drawn next belong to, for a shape that carries
    /// more than one: 0 for the main one, then the extra ones in order.
    pub(super) weapon: u8,
    /// What parts painted in the team's color are made of instead, if anything: the Survey
    /// Directorate's models reuse shared parts with ceramic in place of team paint.
    pub(super) trim_as: Option<Material>,
}

impl MeshBuilder {
    pub(super) fn paint(&mut self, material: Material) {
        self.material = match (material, self.trim_as) {
            (Material::Trim, Some(instead)) => instead,
            _ => material,
        };
    }

    /// Draws `draw` with ceramic in place of the team's color (`trim_as`).
    pub(super) fn sealed(&mut self, draw: impl FnOnce(&mut Self)) {
        let before = self.trim_as.replace(Material::Hull);
        draw(self);
        self.trim_as = before;
    }

    /// Adds the parts `draw` makes as moving parts, then goes back to still ones.
    pub(super) fn moving(&mut self, motion: u32, pivot: [f32; 3], draw: impl FnOnce(&mut Self)) {
        if motion & motion::RECOIL != 0 {
            self.barrel_pivot = Some(Vec3::from(pivot));
        }
        let (before, before_pivot) = (self.motion, self.pivot);
        self.motion = motion;
        self.pivot = Vec3::from(pivot);
        draw(self);
        self.motion = before;
        self.pivot = before_pivot;
    }

    /// Draws parts at `share` of the size they are given, about `about`, for a model whose fins or
    /// barrel would leave its box at the scale the rest of it is written in.
    pub(super) fn shrunk(&mut self, share: f32, about: [f32; 3], draw: impl FnOnce(&mut Self)) {
        self.squeezed([share; 3], about, draw);
    }

    /// Draws parts at a `share` of the size they are given across, along and up, about `about`, for
    /// a model whose look stretches it back out by as much (`UnitLook::gun_reach`), so that it can
    /// be written in its true proportions.
    pub(super) fn squeezed(&mut self, share: [f32; 3], about: [f32; 3], draw: impl FnOnce(&mut Self)) {
        let (vertices, faces, muzzles) = (self.vertices.len(), self.faces.len(), self.muzzles.len());
        draw(self);
        let (about, share) = (Vec3::from(about), Vec3::from(share));
        let moved = |at: Vec3| about + (at - about) * share;
        // Squeezed one way more than another, a slope faces another way.
        let turned = |normal: Vec3| if share.x == share.y && share.y == share.z { normal } else { (normal / share).normalize_or_zero() };
        for vertex in &mut self.vertices[vertices..] {
            vertex.normal = turned(vertex.normal.into()).into();
            vertex.position = moved(vertex.position.into()).into();
            vertex.pivot = moved(vertex.pivot.into()).into();
        }
        for face in &mut self.faces[faces..] {
            face.corners.iter_mut().for_each(|corner| *corner = moved(*corner));
            face.pivot = moved(face.pivot);
            face.normal = turned(face.normal);
        }
        for muzzle in &mut self.muzzles[muzzles..] {
            muzzle.at = moved(muzzle.at.into()).into();
            muzzle.hinge = moved(muzzle.hinge.into()).into();
            muzzle.bore *= share.y;
        }
    }

    /// Draws a land factory's walls and cranes, written the whole length of its floor, in the half
    /// between its aprons (`Blueprint::apron_cells`): units drive across the rest of the floor.
    pub(super) fn between_aprons(&mut self, draw: impl FnOnce(&mut Self)) {
        self.squeezed([BETWEEN_APRONS, 1.0, 1.0], [0.0; 3], draw);
    }

    /// Two bands in the team's color across a land factory's floor, `half` out to either side of
    /// its middle, where the bay ends and each apron begins.
    pub(super) fn apron_bands(&mut self, half: f32) {
        self.paint(Material::Trim);
        for side in [-1.0_f32, 1.0] {
            self.block([0.31 * side - 0.03, -half, -0.44], [0.31 * side + 0.03, half, -0.434]);
        }
    }

    /// Adds the parts `draw` makes as fine detail, drawn only close up (`motion::DETAIL`): what a
    /// model has more of the nearer it is, and nothing that says whose it is or what it is doing.
    pub(super) fn detail(&mut self, draw: impl FnOnce(&mut Self)) {
        let first = self.vertices.len();
        let subdivide = std::mem::take(&mut self.subdivide);
        draw(self);
        self.subdivide = subdivide;
        for vertex in &mut self.vertices[first..] {
            vertex.material |= motion::DETAIL;
        }
    }

    /// Adds the parts `draw` makes `by` higher than it says, with what they turn about and any
    /// muzzle: for a gun that stands on a tall base.
    pub(super) fn raised(&mut self, by: f32, draw: impl FnOnce(&mut Self)) {
        let up = Vec3::Z * by;
        let (vertices, faces, muzzles) = (self.vertices.len(), self.faces.len(), self.muzzles.len());
        draw(self);
        for vertex in &mut self.vertices[vertices..] {
            vertex.position[2] += by;
            vertex.pivot[2] += by;
        }
        for face in &mut self.faces[faces..] {
            face.pivot += up;
            face.corners.iter_mut().for_each(|corner| *corner += up);
        }
        for muzzle in &mut self.muzzles[muzzles..] {
            muzzle.at[2] += by;
            muzzle.hinge[2] += by;
        }
    }

    /// A thin round bar, `tube`'s cheaper twin for fine detail: five sides and a cap on its far end.
    pub(super) fn rod(&mut self, from: [f32; 3], to: [f32; 3], radius: f32) {
        const SIDES: usize = 5;
        let (from, to) = (Vec3::from(from), Vec3::from(to));
        let side = (to - from).cross(Vec3::Z).normalize_or(Vec3::X);
        let up = side.cross(to - from).normalize_or_zero();
        let ring = |at: Vec3| -> [Vec3; SIDES] {
            std::array::from_fn(|index| {
                let (sin, cos) = (index as f32 / SIDES as f32 * std::f32::consts::TAU).sin_cos();
                at + (side * cos + up * sin) * radius
            })
        };
        let (start, end) = (ring(from), ring(to));
        let middle = (from + to) * 0.5;
        self.round = true;
        for index in 0..SIDES {
            let next = (index + 1) % SIDES;
            self.face(&[start[index], start[next], end[next], end[index]], middle);
        }
        self.face(&end, middle);
        self.round = false;
    }

    /// A low-poly ball, from pole to pole in `rings` bands of `sides` faces.
    pub(super) fn ball(&mut self, center: [f32; 3], radius: f32, sides: usize, rings: usize) {
        let (sides, rings) = (round_sides(sides, radius), round_sides(rings * 2, radius) / 2);
        let middle = Vec3::from(center);
        let at = |ring: usize, side: usize| {
            let up = -std::f32::consts::FRAC_PI_2 + ring as f32 / rings as f32 * std::f32::consts::PI;
            let around = 0.3 + side as f32 / sides as f32 * std::f32::consts::TAU;
            middle + Vec3::new(up.cos() * around.cos(), up.cos() * around.sin(), up.sin()) * radius
        };
        self.round = true;
        for ring in 0..rings {
            for side in 0..sides {
                let next = (side + 1) % sides;
                if ring == 0 {
                    self.face(&[at(0, 0), at(1, next), at(1, side)], middle);
                } else if ring + 1 == rings {
                    self.face(&[at(ring, side), at(ring, next), at(rings, 0)], middle);
                } else {
                    self.face(&[at(ring, side), at(ring, next), at(ring + 1, next), at(ring + 1, side)], middle);
                }
            }
        }
        self.round = false;
    }

    /// A rounded lump standing on the bottom of the shape's box, `radius` wide either way about
    /// `center` and `tall`, in eighteen triangles: nothing underneath, where it is never seen.
    pub(super) fn mound(&mut self, center: [f32; 2], radius: f32, tall: f32) {
        const SIDES: usize = 6;
        let at = |side: usize, reach: f32, up: f32| {
            let around = 0.3 + center[0] * 9.0 + side as f32 / SIDES as f32 * std::f32::consts::TAU;
            Vec3::new(center[0] + around.cos() * radius * reach, center[1] + around.sin() * radius * reach, -0.5 + tall * up)
        };
        let middle = Vec3::new(center[0], center[1], -0.5 + tall * 0.3);
        self.round = true;
        for side in 0..SIDES {
            let next = (side + 1) % SIDES;
            self.face(&[at(side, 1.0, 0.0), at(next, 1.0, 0.0), at(next, 0.74, 0.62), at(side, 0.74, 0.62)], middle);
            self.face(&[at(side, 0.74, 0.62), at(next, 0.74, 0.62), at(0, 0.0, 1.0)], middle);
        }
        self.round = false;
    }

    /// A gun's muzzle, at the tip of the barrel drawn last, `half` as wide as its flash. The
    /// flash itself, and the smoke after it, are effects drawn where the muzzle is as it fires
    /// (`render::effects`): a block of glow in the model could not follow a barrel raised to
    /// aim, nor drift off as smoke does.
    pub(super) fn flash(&mut self, at: [f32; 3], half: f32) {
        let hinge = self.barrel_pivot.map_or(at, |pivot| pivot.to_array());
        self.muzzles.push(Muzzle {
            at,
            hinge,
            bore: half,
            weapon: self.weapon,
        });
    }

    /// The mouth of a launcher or tube, which a missile or torpedo leaves from, `half` as wide
    /// as the smoke it throws out, not raised to aim.
    pub(super) fn launcher_mouth(&mut self, at: [f32; 3], half: f32) {
        self.muzzles.push(Muzzle {
            at,
            hinge: at,
            bore: half,
            weapon: self.weapon,
        });
    }

    /// Adds a flat, convex polygon facing away from `part_center`.
    pub(super) fn face(&mut self, points: &[Vec3], part_center: Vec3) {
        let face_center = points.iter().copied().sum::<Vec3>() / points.len() as f32;
        let mut normal = Vec3::ZERO;
        for index in 1..points.len() - 1 {
            normal = (points[index] - points[0]).cross(points[index + 1] - points[0]);
            if normal.length_squared() > 1e-10 {
                break;
            }
        }
        let normal = normal.normalize_or_zero();
        let flipped = normal.dot(face_center - part_center) < 0.0;
        let normal = if flipped { -normal } else { normal };
        let base = self.vertices.len() as u32;
        let vertex = |point: Vec3| MeshVertex {
            position: point.to_array(),
            normal: normal.to_array(),
            material: self.material as u32 | self.motion | (255 << motion::OPENNESS_SHIFT),
            pivot: self.pivot.to_array(),
            edge: [0; 2],
        };
        let record = |layout: FaceLayout| Face { first_vertex: base as usize, corners: points.to_vec(), normal, pivot: self.pivot, layout };
        // A large four-sided face is cut into a grid, so that the shading baked into its
        // vertices where parts meet can show across it, not only at its corners.
        if let (&[p0, p1, p2, p3], true) = (points, self.subdivide) {
            let across = ((p1 - p0).length().max((p2 - p3).length()) / SUBDIVIDE_EDGE).ceil().max(1.0) as u32;
            let along = ((p3 - p0).length().max((p2 - p1).length()) / SUBDIVIDE_EDGE).ceil().max(1.0) as u32;
            if across * along > 1 {
                if !self.round {
                    let face = record(FaceLayout::Grid { across: across as usize, along: along as usize });
                    self.faces.push(face);
                }
                for j in 0..=along {
                    let v = j as f32 / along as f32;
                    for i in 0..=across {
                        let u = i as f32 / across as f32;
                        let point = (p0 * (1.0 - u) + p1 * u) * (1.0 - v) + (p3 * (1.0 - u) + p2 * u) * v;
                        self.vertices.push(vertex(point));
                    }
                }
                let at = |i: u32, j: u32| base + j * (across + 1) + i;
                for j in 0..along {
                    for i in 0..across {
                        let (a, b, c, d) = (at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1));
                        if flipped {
                            self.indices.extend_from_slice(&[a, c, b, a, d, c]);
                        } else {
                            self.indices.extend_from_slice(&[a, b, c, a, c, d]);
                        }
                    }
                }
                return;
            }
        }
        // A face of any other shape is cut from its middle, so that each edge has a triangle to
        // itself and the shader can tell how far a point is from it.
        if points.len() != 4 && !self.round {
            let face = record(FaceLayout::Fan { first_index: self.indices.len() });
            self.faces.push(face);
            self.vertices.push(vertex(face_center));
            for (index, &point) in points.iter().enumerate() {
                let corner = self.vertices.len() as u32;
                self.vertices.push(vertex(point));
                self.vertices.push(vertex(points[(index + 1) % points.len()]));
                self.indices.extend_from_slice(&if flipped { [base, corner + 1, corner] } else { [base, corner, corner + 1] });
            }
            return;
        }
        if !self.round {
            let face = record(FaceLayout::Grid { across: 1, along: 1 });
            self.faces.push(face);
        }
        for point in points {
            self.vertices.push(vertex(*point));
        }
        for index in 1..points.len() as u32 - 1 {
            let (second, third) = if flipped { (index + 1, index) } else { (index, index + 1) };
            self.indices.extend_from_slice(&[base, base + second, base + third]);
        }
    }

    /// Works out which edges of the faces added since the last call are hard, and tells their
    /// vertices (`MeshVertex::edge`): those where two faces of one part meet at more than
    /// `SMOOTH_CREASE_DEGREES`, facing away from each other. Where faces run on into one another
    /// the surface is round, and has no edge to catch the light; nor has any of nature's, unless
    /// `machined`.
    pub(super) fn mark_edges(&mut self, machined: bool) {
        let faces = std::mem::take(&mut self.faces);
        let quantize = |point: Vec3| (point * 8192.0).round().as_ivec3().to_array();
        let key = |face: &Face, side: usize| {
            let (a, b) = (quantize(face.corners[side]), quantize(face.corners[(side + 1) % face.corners.len()]));
            (a.min(b), a.max(b), quantize(face.pivot))
        };
        let mut sides: std::collections::BTreeMap<_, Vec<usize>> = std::collections::BTreeMap::new();
        for (index, face) in faces.iter().enumerate() {
            for side in 0..face.corners.len() {
                sides.entry(key(face, side)).or_default().push(index);
            }
        }
        let crease = SMOOTH_CREASE_DEGREES.to_radians().cos();
        let middle = |face: &Face| face.corners.iter().copied().sum::<Vec3>() / face.corners.len() as f32;
        let mut plain = Vec::new();
        for (index, face) in faces.iter().enumerate() {
            let hard = |side: usize| {
                let on_edge = face.corners[side];
                machined && sides[&key(face, side)].iter().any(|&other| {
                    let other_face = &faces[other];
                    other != index && other_face.normal.dot(face.normal) < crease && (middle(other_face) - on_edge).dot(face.normal) < -1e-4
                })
            };
            let end = |side: usize, value: f32| if hard(side) { value } else { 0.0 };
            let store = |value: f32| (value * f32::from(EDGE)).round() as i16;
            match face.layout {
                // With no hard edge, or too small for one to show, as on the end of a pipe, it needs
                // no middle: two triangles fewer.
                FaceLayout::Fan { first_index } if face.corners.iter().all(|corner| corner.distance(middle(face)) < BEVEL_LEAST) || !(0..face.corners.len()).any(&hard) => plain.push((first_index, face.corners.len())),
                FaceLayout::Fan { .. } => {
                    for side in 0..face.corners.len() {
                        let edge = [store(end(side, 1.0)), 0];
                        self.vertices[face.first_vertex + 1 + side * 2].edge = edge;
                        self.vertices[face.first_vertex + 2 + side * 2].edge = edge;
                    }
                }
                FaceLayout::Grid { across, along } => {
                    let (near, right, far, left) = (end(0, -1.0), end(1, 1.0), end(2, 1.0), end(3, -1.0));
                    if across * along == 1 {
                        for (corner, edge) in [[left, near], [right, near], [right, far], [left, far]].into_iter().enumerate() {
                            self.vertices[face.first_vertex + corner].edge = edge.map(store);
                        }
                        continue;
                    }
                    for j in 0..=along {
                        for i in 0..=across {
                            let (u, v) = (i as f32 / across as f32, j as f32 / along as f32);
                            self.vertices[face.first_vertex + j * (across + 1) + i].edge = [store(left + (right - left) * u), store(near + (far - near) * v)];
                        }
                    }
                }
            }
        }
        self.drop_middles(&plain);
    }

    /// Cuts faces with a middle, by where their triangles start and how many corners they have,
    /// from their first corner instead.
    pub(super) fn drop_middles(&mut self, faces: &[(usize, usize)]) {
        let old = std::mem::take(&mut self.indices);
        let mut kept = 0;
        for &(first, corners) in faces {
            self.indices.extend_from_slice(&old[kept..first]);
            kept = first + corners * 3;
            // Each triangle is the middle and one edge, which way round depending on the face.
            for triangle in old[first + 3..kept - 3].as_chunks::<3>().0 {
                self.indices.extend_from_slice(&[old[first + 1].min(old[first + 2]), triangle[1], triangle[2]]);
            }
        }
        self.indices.extend_from_slice(&old[kept..]);
    }

    /// Adds a six-sided solid from its bottom four corners and top four corners, in the same order.
    pub(super) fn cuboid(&mut self, bottom: [Vec3; 4], top: [Vec3; 4]) {
        let center = (bottom.iter().chain(&top).copied().sum::<Vec3>()) / 8.0;
        self.face(&bottom, center);
        self.face(&top, center);
        for index in 0..4 {
            let next = (index + 1) % 4;
            self.face(&[bottom[index], bottom[next], top[next], top[index]], center);
        }
    }

    pub(super) fn block(&mut self, min: [f32; 3], max: [f32; 3]) {
        let [lean_x, lean_y] = self.slope_inset(max[0] - min[0], max[1] - min[1], max[2] - min[2]);
        let corners = |z: f32, x: f32, y: f32| {
            [
                Vec3::new(min[0] + x, min[1] + y, z),
                Vec3::new(max[0] - x, min[1] + y, z),
                Vec3::new(max[0] - x, max[1] - y, z),
                Vec3::new(min[0] + x, max[1] - y, z),
            ]
        };
        self.cuboid(corners(min[2], 0.0, 0.0), corners(max[2], lean_x, lean_y));
    }

    /// How far in the top of a box `width` across, `depth` deep, and `height` tall is drawn, either
    /// way, for the slope its sides lean at now: never more than `SLOPE_INSET_MOST` of the box.
    pub(super) fn slope_inset(&self, width: f32, depth: f32, height: f32) -> [f32; 2] {
        let lean = self.slope * height.max(0.0);
        [lean.min(width * SLOPE_INSET_MOST), lean.min(depth * SLOPE_INSET_MOST)]
    }

    /// A long box between two points, such as a gun barrel.
    pub(super) fn beam(&mut self, from: [f32; 3], to: [f32; 3], half_width: f32, half_height: f32) {
        let (from, to) = (Vec3::from(from), Vec3::from(to));
        let side = (to - from).cross(Vec3::Z).normalize_or_zero() * half_width;
        let up = side.cross(to - from).normalize_or_zero() * half_height;
        let ring = |at: Vec3| [at - side - up, at + side - up, at + side + up, at - side + up];
        self.cuboid(ring(from), ring(to));
    }

    /// A round bar from one point to another, `radius` thick: `beam`'s round twin.
    pub(super) fn tube(&mut self, from: [f32; 3], to: [f32; 3], radius: f32) {
        const SIDES: usize = 8;
        let (from, to) = (Vec3::from(from), Vec3::from(to));
        let side = (to - from).cross(Vec3::Z).normalize_or(Vec3::X);
        let up = side.cross(to - from).normalize_or_zero();
        let ring = |at: Vec3| -> [Vec3; SIDES] {
            std::array::from_fn(|index| {
                let (sin, cos) = ((index as f32 + 0.5) / SIDES as f32 * std::f32::consts::TAU).sin_cos();
                at + (side * cos + up * sin) * radius
            })
        };
        let (start, end) = (ring(from), ring(to));
        let middle = (from + to) * 0.5;
        for index in 0..SIDES {
            let next = (index + 1) % SIDES;
            self.face(&[start[index], start[next], end[next], end[index]], middle);
        }
        self.face(&start, middle);
        self.face(&end, middle);
    }

    /// A solid from a flat, convex outline, from one height to another. Each end is the outline
    /// scaled about its middle, so that a hull can be narrower at the keel than at the deck.
    pub(super) fn prism(&mut self, outline: &[[f32; 2]], z: [f32; 2], scale: [f32; 2]) {
        let middle = outline.iter().fold([0.0, 0.0], |sum, point| [sum[0] + point[0], sum[1] + point[1]]).map(|sum| sum / outline.len() as f32);
        let ring = |z: f32, scale: f32| outline.iter().map(|point| Vec3::new(middle[0] + (point[0] - middle[0]) * scale, middle[1] + (point[1] - middle[1]) * scale, z)).collect::<Vec<_>>();
        let (bottom, top) = (ring(z[0], scale[0]), ring(z[1], scale[1]));
        let part_center = Vec3::new(middle[0], middle[1], (z[0] + z[1]) * 0.5);
        self.face(&bottom, part_center);
        self.face(&top, part_center);
        for index in 0..outline.len() {
            let next = (index + 1) % outline.len();
            self.face(&[bottom[index], bottom[next], top[next], top[index]], part_center);
        }
    }

    /// A Garrison armor plate: a slab `half` either side of `x` (`across` is `[x, half]`) from `y[0]` to `y[1]` and `z[0]`
    /// to `z[1]`, its rear corners cut off by `cut` and its front drawn in to a blunt wedge over
    /// the last `nose` of its length, its sides sloping in to `top` of its size at the top: hard,
    /// flat faces and sharp edges, where the Survey Directorate's bodies round over.
    pub(super) fn armor(&mut self, across: [f32; 2], y: [f32; 2], z: [f32; 2], cut: f32, nose: f32, top: f32) {
        let [x, half] = across;
        let outline = [
            [x - half, y[0] + cut],
            [x - half + cut, y[0]],
            [x + half - cut, y[0]],
            [x + half, y[0] + cut],
            [x + half, y[1] - nose],
            [x + half * 0.55, y[1]],
            [x - half * 0.55, y[1]],
            [x - half, y[1] - nose],
        ];
        self.prism(&outline, z, [1.0, top]);
    }

    /// A box whose top edges are cut back by `cut`, so that it catches the light along them.
    pub(super) fn bevel(&mut self, min: [f32; 3], max: [f32; 3], cut: f32) {
        let lower = max[2] - cut;
        self.block(min, [max[0], max[1], lower]);
        // The cut starts where the box's sides end, leaning in if they do.
        let (width, depth) = (max[0] - min[0], max[1] - min[1]);
        let [lean_x, lean_y] = self.slope_inset(width, depth, lower - min[2]);
        let corners = |x: f32, y: f32, z: f32| {
            [
                Vec3::new(min[0] + x, min[1] + y, z),
                Vec3::new(max[0] - x, min[1] + y, z),
                Vec3::new(max[0] - x, max[1] - y, z),
                Vec3::new(min[0] + x, max[1] - y, z),
            ]
        };
        self.cuboid(corners(lean_x, lean_y, lower), corners((lean_x + cut).min(width * 0.45), (lean_y + cut).min(depth * 0.45), max[2]));
    }

    /// A half-round roof along Y, from the side walls at `half_width` up to `rise` above `z`.
    pub(super) fn arch(&mut self, center_x: f32, half_width: f32, y: [f32; 2], z: f32, rise: f32, segments: usize) {
        let at = |index: usize, y: f32| {
            let angle = index as f32 / segments as f32 * std::f32::consts::PI;
            Vec3::new(center_x + angle.cos() * half_width, y, z + angle.sin() * rise)
        };
        let part_center = Vec3::new(center_x, (y[0] + y[1]) * 0.5, z);
        for index in 0..segments {
            self.face(&[at(index, y[0]), at(index + 1, y[0]), at(index + 1, y[1]), at(index, y[1])], part_center);
        }
        for end in y {
            self.face(&(0..=segments).map(|index| at(index, end)).collect::<Vec<_>>(), part_center);
        }
    }

    /// A ship's hull from stern to bow along Y, from one side of its outline as seen from above:
    /// `[half width, y]` from the stern to the bow, which the other side mirrors. The outline is
    /// what tells one ship from another at a distance, so each ship has its own. Narrower at the
    /// keel, with a dark band at the waterline and a raised forecastle from `forecastle` forward.
    /// The deck is at -0.2, and -0.16 on the forecastle.
    pub(super) fn hull(&mut self, side: &[[f32; 2]], forecastle: f32) {
        let both_sides = |side: &[[f32; 2]]| side.iter().copied().chain(side.iter().rev().map(|&[x, y]| [-x, y])).collect::<Vec<_>>();
        let outline = both_sides(side);
        self.paint(Material::Metal);
        self.prism(&outline, [-0.5, -0.46], [0.62, 0.67]);
        self.paint(Material::Hull);
        self.prism(&outline, [-0.46, -0.2], [0.67, 1.0]);
        // The side forward of the forecastle's break, starting where it crosses the side.
        let crossing = side.windows(2).find(|pair| pair[0][1] <= forecastle && pair[1][1] > forecastle).map(|pair| {
            let along = (forecastle - pair[0][1]) / (pair[1][1] - pair[0][1]);
            [pair[0][0] + (pair[1][0] - pair[0][0]) * along, forecastle]
        });
        let fore: Vec<[f32; 2]> = crossing.into_iter().chain(side.iter().copied().filter(|point| point[1] > forecastle)).collect();
        self.prism(&both_sides(&fore), [-0.2, -0.16], [1.0, 1.0]);
        // The Garrison's hard edges: an armor belt standing proud of the side, and a deck edge
        // that overhangs it, each a sharp line of shadow from end to end (the Survey
        // Directorate's hulls round over instead, `survey_hull`).
        // Widened across only, so that neither runs past the stem or the stern. The deck edge
        // carries the team's color, a crisp line round the ship.
        let wider = |by: f32, inset: f32| outline.iter().map(|&[x, y]| [x * by, y.clamp(-0.5 + inset, 0.5 - inset)]).collect::<Vec<_>>();
        self.paint(Material::Metal);
        self.prism(&wider(0.95, 0.03), [-0.36, -0.3], [1.0, 1.0]);
        self.paint(Material::Trim);
        self.prism(&wider(1.05, 0.0), [-0.215, -0.2], [1.0, 1.0]);
    }

    /// A rounded body along Y, such as a fuselage or an engine, through cross-sections of
    /// `sides` sides, each `[y, half width, half height, height of its middle]`, centered on `x`.
    pub(super) fn body(&mut self, x: f32, stations: &[[f32; 4]], sides: usize) {
        let sides = round_sides(sides, stations.iter().map(|station| station[1].max(station[2])).fold(0.0, f32::max));
        let ring = |station: [f32; 4]| {
            (0..sides)
                .map(|index| {
                    let angle = index as f32 / sides as f32 * std::f32::consts::TAU;
                    Vec3::new(x + angle.cos() * station[1], station[0], station[3] + angle.sin() * station[2])
                })
                .collect::<Vec<_>>()
        };
        for pair in stations.windows(2) {
            let (from, to) = (ring(pair[0]), ring(pair[1]));
            let middle = Vec3::new(x, (pair[0][0] + pair[1][0]) * 0.5, (pair[0][3] + pair[1][3]) * 0.5);
            // As triangles, since neighbouring cross-sections need not be the same shape.
            for index in 0..sides {
                let next = (index + 1) % sides;
                self.face(&[from[index], from[next], to[next]], middle);
                self.face(&[from[index], to[next], to[index]], middle);
            }
        }
        for station in [stations[0], stations[stations.len() - 1]] {
            let middle = Vec3::new(x, (stations[0][0] + stations[stations.len() - 1][0]) * 0.5, station[3]);
            self.face(&ring(station), middle);
        }
    }

    /// A pair of wings, from roots `root_x` either side of the middle out to tips at `tip_x`.
    /// Each chord is `[trailing edge, leading edge]` along Y, and each wing thins from its root's
    /// half thickness to its tip's, about the height `z`.
    pub(super) fn wings(&mut self, root_x: f32, tip_x: f32, root_chord: [f32; 2], tip_chord: [f32; 2], half_thickness: [f32; 2], z: f32) {
        for side in [-1.0_f32, 1.0] {
            let (root, tip) = (root_x * side, tip_x * side);
            let corners = |up: f32| {
                [
                    Vec3::new(root, root_chord[0], z + up * half_thickness[0]),
                    Vec3::new(tip, tip_chord[0], z + up * half_thickness[1]),
                    Vec3::new(tip, tip_chord[1], z + up * half_thickness[1]),
                    Vec3::new(root, root_chord[1], z + up * half_thickness[0]),
                ]
            };
            self.cuboid(corners(-1.0), corners(1.0));
        }
    }

    /// The outer `share` of a pair of `wings` drawn with the same arguments, in the current
    /// material, a little thicker so that it wraps the wing under it: team-colored wingtips,
    /// which show from above.
    /// The shape's main wing (`Shape::main_wing`), and its tips in the given paint over the
    /// outer share of it, if any.
    pub(super) fn main_wing(&mut self, shape: Shape, tips: Option<(Material, f32)>) {
        let Wing { root_x, tip_x, root_chord, tip_chord, half_thickness, z } = shape.main_wing().expect("a fixed-wing aircraft");
        self.wings(root_x, tip_x, root_chord, tip_chord, half_thickness, z);
        if let Some((material, share)) = tips {
            let before = self.material;
            self.paint(material);
            self.wing_tips(root_x, tip_x, root_chord, tip_chord, half_thickness, z, share);
            self.paint(before);
        }
    }

    // The same arguments as `wings`, to be called with them, and the share.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn wing_tips(&mut self, root_x: f32, tip_x: f32, root_chord: [f32; 2], tip_chord: [f32; 2], half_thickness: [f32; 2], z: f32, share: f32) {
        let along = 1.0 - share;
        let lerp = |from: f32, to: f32| from + (to - from) * along;
        let inner_x = lerp(root_x, tip_x);
        let inner_chord = [lerp(root_chord[0], tip_chord[0]), lerp(root_chord[1], tip_chord[1])];
        let inner_thickness = lerp(half_thickness[0], half_thickness[1]);
        let wrap = 0.003_f32;
        let inside = |value: f32| value.clamp(-0.5, 0.5);
        self.wings(
            inner_x,
            inside(tip_x + wrap.copysign(tip_x)),
            [inside(inner_chord[0] - wrap), inside(inner_chord[1] + wrap)],
            [inside(tip_chord[0] - wrap), inside(tip_chord[1] + wrap)],
            [inner_thickness + wrap, half_thickness[1] + wrap],
            z,
        );
    }

    /// An upright fin at `x`, from its root chord at height `root_z` up to its tip chord at
    /// `tip_z`, each `[trailing edge, leading edge]` along Y.
    pub(super) fn fin(&mut self, x: f32, root_chord: [f32; 2], root_z: f32, tip_chord: [f32; 2], tip_z: f32, half_thickness: f32) {
        let corners = |chord: [f32; 2], z: f32| {
            [
                Vec3::new(x - half_thickness, chord[0], z),
                Vec3::new(x + half_thickness, chord[0], z),
                Vec3::new(x + half_thickness, chord[1], z),
                Vec3::new(x - half_thickness, chord[1], z),
            ]
        };
        self.cuboid(corners(root_chord, root_z), corners(tip_chord, tip_z));
    }

    /// A gun turret: a team-colored gun house with barrels pointing along +Y, or -Y if `aft`.
    /// Flat armor plates, a sloped face and chamfered front corners: the Garrison's hard edges,
    /// where the Survey Directorate's are lenses (`survey_turret`).
    pub(super) fn turret(&mut self, at: [f32; 2], z: [f32; 2], radius: f32, barrels: usize, length: f32, aft: bool) {
        self.paint(Material::Trim);
        let direction = if aft { -1.0 } else { 1.0 };
        let house = [[-1.0, -0.78], [1.0, -0.78], [1.0, 0.3], [0.5, 0.9], [-0.5, 0.9], [-1.0, 0.3]].map(|[x, y]: [f32; 2]| [at[0] + x * radius, at[1] + y * radius * direction]);
        let house: Vec<[f32; 2]> = if aft { house.iter().rev().copied().collect() } else { house.to_vec() };
        self.prism(&house, z, [1.0, 0.8]);
        self.barrels(at, z, radius, barrels, length, aft);
    }

    /// A turret's barrels, out of its middle at half its height, along +Y, or -Y if `aft`.
    pub(super) fn barrels(&mut self, at: [f32; 2], z: [f32; 2], radius: f32, barrels: usize, length: f32, aft: bool) {
        self.paint(Material::Metal);
        let direction = if aft { -1.0 } else { 1.0 };
        let height = (z[0] + z[1]) * 0.5;
        // Guns forward kick back and flash as they fire. Recoil runs along -Y, so guns aft keep still.
        let motion = if aft { 0 } else { motion::RECOIL };
        for index in 0..barrels {
            let x = at[0] + (index as f32 - (barrels as f32 - 1.0) * 0.5) * radius * 0.6;
            let tip = at[1] + direction * (radius + length);
            self.moving(motion, [x, at[1], height], |mesh| mesh.beam([x, at[1], height], [x, tip, height], radius * 0.14, radius * 0.14));
            if !aft {
                self.flash([x, tip, height], radius * 0.3);
            }
        }
    }

    /// The floor of a land factory's bay, ramps down from both of its open ends, east and west,
    /// and guide lights along it, lit while it builds.
    pub(super) fn factory_floor(&mut self) {
        self.paint(Material::Hull);
        self.block([-0.42, -0.5, -0.5], [0.42, 0.5, -0.44]);
        for side in [-1.0_f32, 1.0] {
            let (inner, outer) = (0.42 * side, 0.5 * side);
            let (low, high) = (inner.min(outer), inner.max(outer));
            let z = |x: f32| if (x - inner).abs() < 1e-6 { -0.44 } else { -0.495 };
            self.cuboid(
                [Vec3::new(low, -0.34, -0.5), Vec3::new(high, -0.34, -0.5), Vec3::new(high, 0.34, -0.5), Vec3::new(low, 0.34, -0.5)],
                [Vec3::new(low, -0.34, z(low)), Vec3::new(high, -0.34, z(high)), Vec3::new(high, 0.34, z(high)), Vec3::new(low, 0.34, z(low))],
            );
        }
        // Guide lights along the floor, lit while it builds.
        self.paint(Material::Glow);
        self.moving(motion::PULSE, [0.0; 3], |mesh| {
            for y in [-0.33_f32, 0.33] {
                mesh.block([-0.4, y - 0.01, -0.44], [0.4, y + 0.01, -0.43]);
            }
        });
    }

    /// The T2 bay's higher walls, with buttresses, a row of windows, and the team's stripe.
    pub(super) fn bay_walls_t2(&mut self) {
        for (y, outward) in [(-0.47_f32, -1.0_f32), (0.31, 1.0)] {
            self.paint(Material::Hull);
            self.bevel([-0.46, y, -0.44], [0.46, y + 0.16, 0.0], 0.03);
            for x in [-0.3_f32, 0.0, 0.3] {
                let face = if outward < 0.0 { y } else { y + 0.16 };
                self.bevel([x - 0.04, face.min(face + 0.03 * outward), -0.44], [x + 0.04, face.max(face + 0.03 * outward), -0.08], 0.01);
            }
            self.paint(Material::Glow);
            let inner = if outward < 0.0 { y + 0.16 } else { y };
            self.block([-0.4, inner - 0.005, -0.2], [0.4, inner + 0.005, -0.14]);
            self.paint(Material::Trim);
            self.block([-0.46, y, 0.0], [0.46, y + 0.16, 0.05]);
        }
    }

    /// The T3 bay's heavy walls, with sloped armor, inside faces lit, and the team's stripe on top.
    pub(super) fn bay_walls_t3(&mut self) {
        for (y, outward) in [(-0.5_f32, -1.0_f32), (0.32, 1.0)] {
            let (outer, inner) = if outward < 0.0 { (y, y + 0.18) } else { (y + 0.18, y) };
            let top_outer = outer - 0.07 * outward;
            self.paint(Material::Hull);
            let (low, high) = (outer.min(inner), outer.max(inner));
            let (top_low, top_high) = (top_outer.min(inner), top_outer.max(inner));
            self.cuboid(
                [Vec3::new(-0.47, low, -0.44), Vec3::new(0.47, low, -0.44), Vec3::new(0.47, high, -0.44), Vec3::new(-0.47, high, -0.44)],
                [Vec3::new(-0.47, top_low, 0.06), Vec3::new(0.47, top_low, 0.06), Vec3::new(0.47, top_high, 0.06), Vec3::new(-0.47, top_high, 0.06)],
            );
            self.paint(Material::Glow);
            self.block([-0.42, inner - 0.006, -0.3], [0.42, inner + 0.006, -0.25]);
            self.block([-0.42, inner - 0.006, -0.1], [0.42, inner + 0.006, -0.06]);
            self.paint(Material::Trim);
            self.block([-0.47, top_low, 0.06], [0.47, top_high, 0.1]);
            // And a band across the sloped armor outside.
            let face = |z: f32| outer + (top_outer - outer) * ((z + 0.44) / 0.5);
            let ring = |z: f32| {
                let (inside, outside) = (face(z) - 0.002 * outward, face(z) + 0.012 * outward);
                [Vec3::new(-0.47, inside, z), Vec3::new(0.47, inside, z), Vec3::new(0.47, outside, z), Vec3::new(-0.47, outside, z)]
            };
            self.cuboid(ring(-0.24), ring(-0.12));
        }
    }

    /// An air factory's deck, with a round pad in the middle for what it builds, ringed with
    /// lights, and lines painted across it.
    pub(super) fn air_deck(&mut self) {
        self.paint(Material::Hull);
        self.bevel([-0.5, -0.5, -0.5], [0.5, 0.5, -0.44], 0.02);
        self.paint(Material::Metal);
        self.frustum([0.0, 0.0], [-0.44, -0.43], [0.31, 0.31], 20);
        self.paint(Material::Glow);
        self.moving(motion::PULSE, [0.0; 3], |mesh| {
            for step in 0..10 {
                let angle = step as f32 / 10.0 * std::f32::consts::TAU;
                let (x, y) = (angle.cos() * 0.33, angle.sin() * 0.33);
                mesh.block([x - 0.015, y - 0.015, -0.44], [x + 0.015, y + 0.015, -0.42]);
            }
        });
        // Painted lines across the pad.
        self.paint(Material::Trim);
        self.block([-0.22, -0.02, -0.43], [0.22, 0.02, -0.425]);
    }

    /// A dock's piers down the long sides, north and south, with open water between them: a slip
    /// open at both ends, east and west, where ships are built afloat and sail out. With the
    /// team's stripe, bollards, and buoy lights at the open ends.
    pub(super) fn piers(&mut self) {
        self.paint(Material::Hull);
        for y in [-0.5_f32, 0.32] {
            self.bevel([-0.5, y, -0.5], [0.5, y + 0.18, -0.32], 0.03);
        }
        // The team's stripe along each pier's outer edge.
        self.paint(Material::Trim);
        for y in [-0.49_f32, 0.43] {
            self.block([-0.47, y, -0.33], [0.47, y + 0.06, -0.31]);
        }
        // Bollards along the piers' inner edges.
        self.paint(Material::Metal);
        for y in [-0.33_f32, 0.33] {
            for x in [-0.4_f32, -0.2, 0.0, 0.2, 0.4] {
                self.frustum([x, y], [-0.32, -0.28], [0.015, 0.015], 6);
            }
        }
        // Buoy lights at the open ends.
        self.paint(Material::Glow);
        self.moving(motion::PULSE, [0.0; 3], |mesh| {
            for x in [-0.48_f32, 0.48] {
                for y in [-0.3_f32, 0.3] {
                    mesh.block([x - 0.02, y - 0.02, -0.34], [x + 0.02, y + 0.02, -0.3]);
                }
            }
        });
    }

    /// Lights along the faces of a T3 dock's seawalls.
    pub(super) fn lit_seawalls(&mut self) {
        self.paint(Material::Glow);
        for y in [-0.325_f32, 0.325] {
            self.block([-0.48, y - 0.006, -0.38], [0.48, y + 0.006, -0.34]);
        }
    }

    /// A support factory's service arm: a team-colored housing standing on `foot`, and a jointed
    /// boom reaching `reach` out from it, across and along, with a tool at its end that glows
    /// while it builds. Support factories are built with booms slanting over the bay in place of
    /// their headquarters' straight gantries, cranes, and towers, since from the camera's height
    /// how parts lie across the ground shows far more than how high they stand.
    pub(super) fn service_arm(&mut self, foot: [f32; 3], reach: [f32; 2]) {
        let [x, y, z] = foot;
        self.paint(Material::Trim);
        self.bevel([x - 0.075, y - 0.075, z], [x + 0.075, y + 0.075, z + 0.08], 0.02);
        let shoulder = [x, y, z + 0.07];
        let elbow = [x + reach[0] * 0.4, y + reach[1] * 0.4, z + 0.22];
        let wrist = [x + reach[0], y + reach[1], z + 0.12];
        self.paint(Material::Metal);
        self.beam(shoulder, elbow, 0.045, 0.04);
        self.beam(elbow, wrist, 0.038, 0.032);
        self.paint(Material::Glow);
        self.moving(motion::PULSE, [0.0; 3], |mesh| mesh.block([wrist[0] - 0.035, wrist[1] - 0.035, wrist[2] - 0.08], [wrist[0] + 0.035, wrist[1] + 0.035, wrist[2]]));
    }

    /// A low team-colored service block across an air deck, between the two `y`, on a plinth, for
    /// service arms to stand on.
    pub(super) fn service_block(&mut self, y: [f32; 2]) {
        self.paint(Material::Hull);
        self.block([-0.45, y[0], -0.44], [0.45, y[1], -0.41]);
        self.paint(Material::Trim);
        self.bevel([-0.44, y[0], -0.41], [0.44, y[1], -0.27], 0.02);
    }

    /// A shed along an air deck's west (`side` -1) or east (1) edge, between the two `y`, under
    /// a team-colored roof. A headquarters air factory gains one with each tier, so that from
    /// above its hangars grow from a bar along one edge to an L and then a U around the pad.
    pub(super) fn deck_wing(&mut self, side: f32, y: [f32; 2], height: f32) {
        let (west, east) = if side < 0.0 { (-0.5, -0.36) } else { (0.36, 0.5) };
        let top = -0.44 + height;
        self.paint(Material::Hull);
        self.bevel([west, y[0], -0.44], [east, y[1], top], 0.03);
        self.paint(Material::Trim);
        self.block([west + 0.02, y[0] + 0.02, top], [east - 0.02, y[1] - 0.02, top + 0.015]);
        // A lit door towards the pad.
        self.paint(Material::Glow);
        let door = if side < 0.0 { east } else { west };
        self.block([door - 0.006, y[0] + 0.1, -0.42], [door + 0.006, y[1] - 0.1, -0.44 + height * 0.55]);
    }

    /// A low team-colored service wall along an air deck's west (`side` -1) or east (1) edge, on
    /// a plinth, for service arms to stand on. Support air factories have these where their
    /// headquarters have hangars and towers.
    pub(super) fn service_wall(&mut self, side: f32) {
        let (west, east) = if side < 0.0 { (-0.5, -0.34) } else { (0.34, 0.5) };
        self.paint(Material::Hull);
        self.block([west, -0.46, -0.44], [east, 0.46, -0.41]);
        self.paint(Material::Trim);
        self.bevel([west + 0.01, -0.45, -0.41], [east - 0.01, 0.45, -0.27], 0.02);
    }

    /// A roof over one end of a dock's slip, the west (`side` -1) or east (1), `depth` along it,
    /// from pier to pier on posts, with the team's bands across it. A headquarters naval factory
    /// gains one with each tier past the first: ships are finished under cover and sail out
    /// through the open end.
    pub(super) fn slip_roof(&mut self, side: f32, depth: f32, top: f32) {
        let (west, east) = if side < 0.0 { (-0.5, -0.5 + depth) } else { (0.5 - depth, 0.5) };
        self.paint(Material::Metal);
        for x in [west + 0.03, east - 0.03] {
            for y in [-0.4_f32, 0.4] {
                self.block([x - 0.025, y - 0.025, -0.32], [x + 0.025, y + 0.025, top - 0.05]);
            }
        }
        self.paint(Material::Hull);
        self.bevel([west, -0.46, top - 0.06], [east, 0.46, top], 0.03);
        self.paint(Material::Trim);
        for y in [-0.34_f32, 0.2] {
            self.block([west + 0.03, y, top], [east - 0.03, y + 0.14, top + 0.012]);
        }
    }

    /// A team-colored service deck along a dock's pier, its southern edge at `y`: the inner half
    /// of the pier's top, beside the stripe along its outer edge.
    pub(super) fn service_deck(&mut self, y: f32) {
        self.paint(Material::Trim);
        self.block([-0.47, y, -0.32], [0.47, y + 0.08, -0.3]);
    }

    /// A finger pier out into a dock's slip at `x`, from the south pier (`side` -1) or the north
    /// (1), with a service arm at its end reaching `reach`. Support naval factories have these
    /// where their headquarters have cranes and roofs: teeth along the slip, seen from above.
    pub(super) fn finger_pier(&mut self, x: f32, side: f32, reach: [f32; 2]) {
        let (south, north) = if side < 0.0 { (-0.34, -0.15) } else { (0.15, 0.34) };
        self.paint(Material::Hull);
        self.bevel([x - 0.075, south, -0.5], [x + 0.075, north, -0.34], 0.02);
        self.paint(Material::Trim);
        self.block([x - 0.05, south + 0.02, -0.34], [x + 0.05, north - 0.02, -0.328]);
        self.service_arm([x, side * 0.21, -0.34], reach);
    }

    /// A torpedo launcher's turret, low on the water: a wide team-colored drum of `radius`, and a
    /// pod of two tubes under a hood at each of `pods` across it.
    pub(super) fn torpedo_turret(&mut self, radius: f32, tube: f32, pods: &[f32]) {
        self.paint(Material::Trim);
        self.frustum([0.0, -0.04], [-0.05, 0.06], [radius, radius * 0.88], 10);
        for &x in pods {
            self.torpedo_pod(x, tube);
        }
    }

    /// Two torpedo tubes side by side about `x`, which kick back as they fire, their mouths lit,
    /// under an armored hood.
    pub(super) fn torpedo_pod(&mut self, x: f32, tube: f32) {
        let z = 0.04;
        for side in [-1.0_f32, 1.0] {
            let at = x + side * tube * 1.15;
            self.paint(Material::Metal);
            self.moving(motion::RECOIL, [at, 0.0, z], |mesh| mesh.body(at, &[[-0.14, tube, tube, z], [0.46, tube, tube, z]], 8));
            self.paint(Material::Glow);
            self.block([at - tube * 0.6, 0.46, z - tube * 0.6], [at + tube * 0.6, 0.47, z + tube * 0.6]);
        }
        let half = tube * 2.15 + 0.02;
        self.paint(Material::Hull);
        self.bevel([x - half, -0.24, z + tube], [x + half, 0.16, z + tube + 0.07], 0.02);
    }

    /// An engineer's turntable in team colors, carrying `arms` jointed arms side by side, braced
    /// together at the elbow and the wrist so that they move as one, each with a tool at its end
    /// that glows at work. An engineer's tech level is the number of its arms.
    pub(super) fn engineer_arms(&mut self, arms: usize) {
        let half = (arms as f32 - 1.0) * 0.5 * ENGINEER_ARM_SPACING;
        self.paint(Material::Trim);
        self.frustum([0.0, -0.12], [-0.12, 0.02], [0.24 + half * 0.4, 0.2 + half * 0.4], 8);
        self.engineer_tools(arms);
    }

    /// The arms on an engineer's turntable, and the collar they stand on.
    pub(super) fn engineer_tools(&mut self, arms: usize) {
        let spacing = ENGINEER_ARM_SPACING;
        let xs: Vec<f32> = (0..arms).map(|index| (index as f32 - (arms as f32 - 1.0) * 0.5) * spacing).collect();
        let half = xs.last().copied().unwrap_or(0.0);
        let [shoulder_y, shoulder_z] = ENGINEER_SHOULDER;
        let [elbow_y, elbow_z] = ENGINEER_ELBOW;
        let [tip_y, tip_z] = ENGINEER_TOOL_TIP;
        self.paint(Material::Metal);
        self.frustum([0.0, -0.12], [0.02, 0.1], [0.08 + half * 0.8, 0.07 + half * 0.8], 6);
        // Each arm folds at the shoulder and the elbow: stowed back over the hull while it drives,
        // and reached out in front while it works.
        for &x in &xs {
            let elbow = [x, elbow_y, elbow_z];
            // The arms in the hull's shade, darkest of its colors, so that they stand out against
            // the team-colored turntable and its tech level, the number of them, counts at a glance.
            self.moving(motion::ARM, [x, shoulder_y, shoulder_z], |mesh| {
                mesh.paint(Material::Panel);
                mesh.beam([x, shoulder_y, shoulder_z], elbow, 0.05, 0.05);
            });
            self.moving(motion::FOREARM, elbow, |mesh| {
                mesh.paint(Material::Panel);
                mesh.beam(elbow, [x, tip_y - 0.02, 0.3], 0.042, 0.04);
                mesh.paint(Material::Metal);
                mesh.frustum([x, tip_y], [0.3, 0.36], [0.045, 0.045], 6);
            });
            self.paint(Material::Glow);
            self.moving(motion::PULSE | motion::FOREARM, elbow, |mesh| mesh.frustum([x, tip_y], [tip_z, 0.3], [0.026, 0.056], 6));
        }
        self.paint(Material::Metal);
        self.moving(motion::ARM, [0.0, shoulder_y, shoulder_z], |mesh| mesh.block([-half - 0.05, 0.08, 0.3], [half + 0.05, 0.16, 0.42]));
        if arms > 1 {
            self.moving(motion::FOREARM, [0.0, elbow_y, elbow_z], |mesh| mesh.block([-half - 0.03, 0.33, 0.27], [half + 0.03, 0.39, 0.33]));
        }
    }

    /// A transport's ducted rotor at `at`, of `radius`: a duct, a team-colored ring over it if
    /// `ring`, and two blades crossing inside, which turn.
    pub(super) fn ducted_rotor(&mut self, at: [f32; 2], radius: f32, ring: bool) {
        let [x, y] = at;
        self.paint(Material::Metal);
        self.frustum(at, [0.0, 0.1], [radius, radius], 12);
        if ring {
            self.paint(Material::Panel);
            self.frustum(at, [0.1, 0.104], [radius * 0.83, radius * 0.83], 12);
        }
        self.paint(Material::Trim);
        let blade = radius * 0.8;
        self.moving(motion::SPIN, [x, y, 0.0], |mesh| {
            mesh.block([x - blade, y - 0.018, 0.104], [x + blade, y + 0.018, 0.118]);
            mesh.block([x - 0.018, y - blade, 0.104], [x + 0.018, y + blade, 0.118]);
        });
    }

    /// A SAM launcher's turntable and its raised rack of four missiles, side by side, standing
    /// with the middle of its foot at `foot`, at `scale` of the launcher's own. The SAM Launcher
    /// is one of these on its outriggers, and a ship with the same missiles carries the same rack.
    pub(super) fn sam_rack(&mut self, foot: [f32; 3], scale: f32) {
        let at = |x: f32, y: f32, z: f32| [foot[0] + x * scale, foot[1] + y * scale, foot[2] + (z + 0.1) * scale];
        let point = |x: f32, y: f32, z: f32| Vec3::from(at(x, y, z));
        self.paint(Material::Trim);
        self.bevel(at(-0.2, -0.26, -0.1), at(0.2, 0.08, 0.1), 0.03 * scale);
        self.cuboid(
            [point(-0.36, -0.24, 0.04), point(0.36, -0.24, 0.04), point(0.36, -0.16, 0.0), point(-0.36, -0.16, 0.0)],
            [point(-0.36, 0.2, 0.36), point(0.36, 0.2, 0.36), point(0.36, 0.28, 0.32), point(-0.36, 0.28, 0.32)],
        );
        for x in [-0.27_f32, -0.09, 0.09, 0.27] {
            let station = |y: f32, half: f32, z: f32| [foot[1] + y * scale, half * scale, half * scale, foot[2] + (z + 0.1) * scale];
            self.paint(Material::Hull);
            self.body(foot[0] + x * scale, &[station(-0.26, 0.05, 0.11), station(0.2, 0.05, 0.41)], 6);
            self.paint(Material::Glow);
            self.body(
                foot[0] + x * scale,
                &[station(0.2, 0.05, 0.41), station(0.3, 0.0, 0.475)],
                6,
            );
            self.launcher_mouth(at(x, 0.3, 0.475), 0.05 * scale);
        }
    }

    /// A small gun turret on an aircraft's back, standing on `foot`: a drum `size` across, painted
    /// `drum` to stand out from what it stands on, and two short barrels raised from it, forward
    /// or `aft`, which kick and flash as they fire. An aircraft's guns against other aircraft are
    /// one of these.
    pub(super) fn dorsal_turret(&mut self, foot: [f32; 3], size: f32, aft: bool, drum: Material) {
        let [x, y, z] = foot;
        let way = if aft { -1.0 } else { 1.0 };
        self.paint(drum);
        self.frustum([x, y], [z, z + size * 0.9], [size, size * 0.8], 6);
        self.paint(Material::Metal);
        for side in [-0.4_f32, 0.4] {
            let from = [x + side * size, y + way * size * 0.3, z + size * 0.6];
            let to = [x + side * size, y + way * size * 2.3, z + size * 1.5];
            self.moving(motion::RECOIL, from, |mesh| {
                mesh.beam(from, to, size * 0.16, size * 0.16)
            });
            // Guns facing aft, as the strategic bomber's tail guns, are only for show.
            if !aft {
                self.flash(to, size * 0.3);
            }
        }
    }

    /// The Garrison's tactical missile defense mount, standing on `foot`, its head `width` across: a
    /// collar, a column, and one armored block over a team-colored band, with a short square gun out
    /// of its face. Every faction's is a head on a column with a short gun, and the same on
    /// everything of that faction's that carries one, the land structure and each ship, so that it
    /// is known wherever it is seen; the head is the faction's own (`survey_missile_defense`,
    /// `breakers_missile_defense`). Callers on hulls drawn at different sizes pass a `width` that
    /// comes to the same size in the world (`MISSILE_DEFENSE_WIDTH`).
    pub(super) fn missile_defense_mount(&mut self, foot: [f32; 3], width: f32) {
        let [x, y, z] = foot;
        let at = |across: f32, along: f32, height: f32| [x + across * width, y + along * width, z + height * width];
        self.paint(Material::Hull);
        self.bevel(at(-0.36, -0.36, 0.0), at(0.36, 0.36, 0.25), 0.08 * width);
        self.paint(Material::Metal);
        self.block(at(-0.2, -0.2, 0.25), at(0.2, 0.2, 0.7));
        self.paint(Material::Trim);
        self.block(at(-0.42, -0.42, 0.7), at(0.42, 0.42, 0.85));
        self.paint(Material::Hull);
        self.bevel(at(-0.4, -0.4, 0.85), at(0.4, 0.4, 1.5), 0.16 * width);
        self.paint(Material::Metal);
        self.bevel(at(-0.17, 0.36, 0.92), at(0.17, 0.48, 1.26), 0.03 * width);
        self.beam(at(0.0, 0.4, 1.08), at(0.0, 0.88, 1.08), 0.08 * width, 0.08 * width);
    }

    /// The T1 anti-air gun, standing with the middle of its foot at `foot`, drawn at `scale` of
    /// the turret's own: a slim breech between two trunnion plates, with a long barrel outside
    /// each, raised to the sky. An H from above, where a point defense is a block with its gun
    /// down the middle. The anti-air turret is one of these on its mount, and ships that carry
    /// the same gun carry the same shape.
    pub(super) fn anti_air_gun(&mut self, foot: [f32; 3], scale: f32) {
        let at = |x: f32, y: f32, z: f32| [foot[0] + x * scale, foot[1] + y * scale, foot[2] + (z + 0.1) * scale];
        self.paint(Material::Trim);
        self.bevel(at(-0.1, -0.24, -0.1), at(0.1, 0.12, 0.16), 0.03 * scale);
        for x in [-0.2_f32, 0.2] {
            self.paint(Material::Trim);
            self.bevel(at(x - 0.045, -0.16, -0.1), at(x + 0.045, 0.08, 0.22), 0.02 * scale);
            self.paint(Material::Metal);
            self.moving(motion::RECOIL, at(x, -0.12, 0.08), |mesh| mesh.beam(at(x, -0.2, 0.02), at(x, 0.4, 0.44), 0.035 * scale, 0.035 * scale));
            self.flash(at(x, 0.41, 0.45), 0.045 * scale);
        }
        self.paint(Material::Hull);
        self.block(at(-0.2, -0.1, 0.02), at(0.2, -0.02, 0.08));
    }

    /// A point defense's mount: a broad skirt, a team-colored ring, and a pedestal for the gun.
    pub(super) fn defense_ring(&mut self) {
        self.paint(Material::Hull);
        self.frustum([0.0, 0.0], [-0.5, -0.32], [0.48, 0.44], 8);
        self.paint(Material::Trim);
        self.frustum([0.0, 0.0], [-0.32, -0.25], [0.42, 0.4], 8);
        self.paint(Material::Hull);
        self.frustum([0.0, 0.0], [-0.25, -0.05], [0.3, 0.24], 8);
    }

    /// Draws `draw` for each half of a Breakers' Union model, given which side it is on, -1 for
    /// the left and 1 for the right: everything the Breakers build is two halves held apart
    /// round a lit drive core (`Shape::breakers_shape`).
    pub(super) fn halves(&mut self, mut draw: impl FnMut(&mut Self, f32)) {
        for side in [-1.0_f32, 1.0] {
            draw(self, side);
        }
    }

    /// A solid from a flat, convex outline drawn for the right half, on whichever `side`.
    pub(super) fn half(&mut self, side: f32, outline: &[[f32; 2]], z: [f32; 2], scale: [f32; 2]) {
        self.prism(&outline.iter().map(|&[x, y]| [x * side, y]).collect::<Vec<_>>(), z, scale);
    }

    /// A solid from a flat, convex outline of points along X and out from the middle, on whichever
    /// `side` of the middle, south or north: a half of what the Breakers build along X, such as
    /// a factory's bay.
    pub(super) fn flank(&mut self, side: f32, outline: &[[f32; 2]], z: [f32; 2], scale: [f32; 2]) {
        self.prism(&outline.iter().map(|&[along, out]| [along, out * side]).collect::<Vec<_>>(), z, scale);
    }

    /// A Survey Directorate lens: a low dome over an ellipse `radius` across and along about
    /// `center`, from `z` up `height`, its sides rounding over into a small flat crown. Turrets
    /// and bodies are lenses, flowing out of what they stand on, where the Garrison's are drums
    /// and boxes.
    pub(super) fn lens(&mut self, center: [f32; 2], z: f32, radius: [f32; 2], height: f32) {
        self.lens_of(center, z, radius, height, 20);
    }

    /// A lens of `sides` sides: a small one, of which a model has several, needs fewer.
    pub(super) fn lens_of(&mut self, center: [f32; 2], z: f32, radius: [f32; 2], height: f32, sides: usize) {
        let outline = ellipse(center, radius, sides);
        for pair in [[0.0_f32, 1.0_f32], [0.4, 0.94], [0.72, 0.76], [1.0, 0.36]].windows(2) {
            self.prism(&outline, [z + height * pair[0][0], z + height * pair[1][0]], [pair[0][1], pair[1][1]]);
        }
    }

    /// A Survey Directorate pod: a lens on its back under a lens, an egg flattened top and
    /// bottom, for walkers' bodies, from `z[0]` to `z[1]`.
    pub(super) fn pod(&mut self, center: [f32; 2], z: [f32; 2], radius: [f32; 2]) {
        let outline = ellipse(center, radius, 20);
        let middle = z[0] + (z[1] - z[0]) * 0.4;
        let below = middle - z[0];
        for pair in [[1.0_f32, 0.4_f32], [0.55, 0.85], [0.0, 1.0]].windows(2) {
            self.prism(&outline, [middle - below * pair[0][0], middle - below * pair[1][0]], [pair[0][1], pair[1][1]]);
        }
        self.lens(center, middle, radius, z[1] - middle);
    }

    /// A Survey Directorate rotor duct: a flat ring in the team's color `radius` about `center`
    /// from `z[0]` to `z[1]`, with a lip of light inside it, so that its rotorcraft read as ring
    /// craft, and whose they are. A transport's small rings, of which it has up to six, go
    /// without the lip, which would not show.
    pub(super) fn duct_ring(&mut self, center: [f32; 2], z: [f32; 2], radius: f32) {
        let small = radius < 0.2;
        let segments = if small { 10 } else { 12 };
        let at = |index: usize, reach: f32, height: f32| {
            let angle = index as f32 / segments as f32 * std::f32::consts::TAU;
            Vec3::new(center[0] + angle.cos() * reach, center[1] + angle.sin() * reach, height)
        };
        let rings = [(Material::Trim, 0.88, 1.0), (Material::Glow, 0.85, 0.88)];
        for (material, inner, outer) in rings.into_iter().take(if small { 1 } else { 2 }) {
            self.paint(material);
            for index in 0..segments {
                let next = (index + 1) % segments;
                let ring = |height: f32| [at(index, radius * inner, height), at(next, radius * inner, height), at(next, radius * outer, height), at(index, radius * outer, height)];
                self.cuboid(ring(z[0]), ring(z[1]));
            }
        }
    }

    pub(super) fn frustum(&mut self, center: [f32; 2], z: [f32; 2], radius: [f32; 2], sides: usize) {
        let sides = round_sides(sides, radius[0].max(radius[1]));
        // The small offset keeps vertices off the axes, which dots rely on when zoomed out.
        let point = |index: usize, radius: f32, z: f32| {
            let angle = 0.3 + index as f32 / sides as f32 * std::f32::consts::TAU;
            Vec3::new(center[0] + angle.cos() * radius, center[1] + angle.sin() * radius, z)
        };
        let part_center = Vec3::new(center[0], center[1], (z[0] + z[1]) * 0.5);
        for index in 0..sides {
            let next = (index + 1) % sides;
            if radius[1] > 0.0 {
                self.face(&[point(index, radius[0], z[0]), point(next, radius[0], z[0]), point(next, radius[1], z[1]), point(index, radius[1], z[1])], part_center);
            } else {
                self.face(&[point(index, radius[0], z[0]), point(next, radius[0], z[0]), Vec3::new(center[0], center[1], z[1])], part_center);
            }
        }
        let ring = |radius: f32, z: f32| (0..sides).map(|index| point(index, radius, z)).collect::<Vec<_>>();
        if radius[0] > 0.0 {
            self.face(&ring(radius[0], z[0]), part_center);
        }
        if radius[1] > 0.0 {
            self.face(&ring(radius[1], z[1]), part_center);
        }
    }
}

/// One side of a bow, from `start` round to its tip at the front of the box, bending toward
/// `control`, as `[half width, y]` for `MeshBuilder::hull`, not including `start`.
pub(super) fn bow(start: [f32; 2], control: [f32; 2], steps: usize) -> Vec<[f32; 2]> {
    let tip = [0.015, 0.5];
    (1..=steps)
        .map(|step| {
            let along = step as f32 / steps as f32;
            let rest = 1.0 - along;
            std::array::from_fn(|axis| rest * rest * start[axis] + 2.0 * rest * along * control[axis] + along * along * tip[axis])
        })
        .collect()
}

/// A hull's side with straight sides from `stern` to `bow_start`, and a bow from there.
pub(super) fn side(stern: &[[f32; 2]], bow_start: [f32; 2], control: [f32; 2], steps: usize) -> Vec<[f32; 2]> {
    let mut side = stern.to_vec();
    side.push(bow_start);
    side.extend(bow(bow_start, control, steps));
    side
}

/// An ellipse `radius` across and along about `center`, in `sides` points.
pub(super) fn ellipse(center: [f32; 2], radius: [f32; 2], sides: usize) -> Vec<[f32; 2]> {
    (0..sides)
        .map(|index| {
            let angle = index as f32 / sides as f32 * std::f32::consts::TAU;
            [center[0] + angle.cos() * radius[0], center[1] + angle.sin() * radius[1]]
        })
        .collect()
}

/// An egg from above, `half` wide at its widest, from `y[0]` to `y[1]`, narrowing toward the
/// front by `taper` of its width, its nose still round: the Directorate artillery's plan.
pub(super) fn egg(half: f32, y: [f32; 2], taper: f32, sides: usize) -> Vec<[f32; 2]> {
    let (middle, along) = ((y[0] + y[1]) * 0.5, (y[1] - y[0]) * 0.5);
    (0..sides)
        .map(|index| {
            let angle = index as f32 / sides as f32 * std::f32::consts::TAU;
            let forward = angle.sin();
            [half * angle.cos() * (1.0 - taper * (forward + 1.0) * 0.5), middle + along * forward]
        })
        .collect()
}

/// A teardrop outline, `half` either side, round at `y[0]` and drawn to a point at `y[1]`.
pub(super) fn teardrop(half: f32, y: [f32; 2]) -> Vec<[f32; 2]> {
    let round = y[0] + half;
    let mut outline = vec![[0.0, y[1]]];
    for step in 0..=6 {
        let angle = -std::f32::consts::PI * step as f32 / 6.0;
        outline.push([angle.cos() * half, round + angle.sin() * half]);
    }
    outline
}

/// A flat outline `half` either side of the middle and from `y[0]` to `y[1]` along, with its
/// corners rounded to `corner`: the Survey Directorate's sealed slabs.
pub(super) fn rounded_outline(half: f32, y: [f32; 2], corner: f32) -> Vec<[f32; 2]> {
    let mut outline = Vec::new();
    for (cx, cy, from) in [(half - corner, y[1] - corner, 0.0_f32), (corner - half, y[1] - corner, 90.0), (corner - half, y[0] + corner, 180.0), (half - corner, y[0] + corner, 270.0)] {
        for step in 0..=4 {
            let angle = (from + step as f32 * 22.5).to_radians();
            outline.push([cx + angle.cos() * corner, cy + angle.sin() * corner]);
        }
    }
    outline
}
