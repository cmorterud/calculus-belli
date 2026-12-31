//! Models made in Blender (`tools/blender`), read from the files its `export` writes.
//!
//! A file holds flat, convex faces rather than triangles, so that a modeled shape goes through all
//! that a built one does: its hard edges are found and rounded off, its corners shaded, and its
//! middle and far models made (`MeshSet::build`). Little-endian, in this order:
//!
//! * How many corners, parts and muzzles there are, a `u16` each.
//! * The corners: three `i16`, 32,000 to half the shape's box.
//! * Each part: its `motion` bits, moved down past the material's eight; which corner is its pivot; and
//!   how many faces it has, a `u16` each. Then its faces: what each is made of and how many corners it has,
//!   a byte each, and which, a `u16` each, wound to face outwards.
//! * Each muzzle: which corner it is at, and which it is raised about, a `u16` each, its bore, an `f32`,
//!   and which weapon's it is, a byte.

use super::*;

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> [u8; N] {
        let (taken, rest) = self.0.split_first_chunk::<N>().expect("a whole model file");
        self.0 = rest;
        *taken
    }

    fn count(&mut self) -> usize {
        usize::from(u16::from_le_bytes(self.take()))
    }
}

/// Draws the model in `file` with `mesh`.
pub(super) fn draw(mesh: &mut MeshBuilder, file: &[u8]) {
    let mut read = Reader(file);
    let (corners, parts, muzzles) = (read.count(), read.count(), read.count());
    let corners: Vec<Vec3> = (0..corners)
        .map(|_| Vec3::from_array(std::array::from_fn(|_| f32::from(i16::from_le_bytes(read.take())) / 64_000.0)))
        .collect();
    for _ in 0..parts {
        let flags = (read.count() as u32) << 8;
        let pivot = corners[read.count()];
        let first = mesh.vertices.len();
        // Fine parts are left whole, as `MeshBuilder::detail` leaves them.
        let subdivide = mesh.subdivide;
        mesh.subdivide &= flags & motion::DETAIL == 0;
        mesh.moving(flags & !motion::DETAIL, pivot.to_array(), |mesh| {
            for _ in 0..read.count() {
                let [material, sides] = read.take();
                mesh.paint(material_of(u32::from(material)));
                let face: Vec<Vec3> = (0..sides).map(|_| corners[read.count()]).collect();
                // `MeshBuilder::face` turns a face away from its part's middle, and a cut-out part has
                // none that is behind all of its faces: give it a point behind this one.
                let normal: Vec3 = (0..face.len()).map(|side| face[side].cross(face[(side + 1) % face.len()])).sum();
                let middle = face.iter().copied().sum::<Vec3>() / face.len() as f32;
                mesh.face(&face, middle - normal.normalize_or_zero());
            }
        });
        mesh.subdivide = subdivide;
        for vertex in &mut mesh.vertices[first..] {
            vertex.material |= flags & motion::DETAIL;
        }
    }
    for _ in 0..muzzles {
        let (at, hinge) = (corners[read.count()], corners[read.count()]);
        mesh.muzzles.push(Muzzle { at: at.to_array(), hinge: hinge.to_array(), bore: f32::from_le_bytes(read.take()), weapon: read.take::<1>()[0] });
    }
}

/// A model file, as built in, or as it is now in the folder `CALCULUS_MODELS` names, so that a model
/// can be looked at in the game as it is made, without building the game again.
pub(super) fn file(name: &str, built_in: &'static [u8]) -> std::borrow::Cow<'static, [u8]> {
    let newer = if cfg!(target_arch = "wasm32") { None } else { std::env::var_os("CALCULUS_MODELS").and_then(|folder| std::fs::read(std::path::Path::new(&folder).join(name)).ok()) };
    newer.map_or(std::borrow::Cow::Borrowed(built_in), std::borrow::Cow::Owned)
}

/// The model `$name` in assets/models, built in.
macro_rules! model {
    ($name:literal) => {
        modeled::file($name, include_bytes!(concat!("../../assets/models/", $name)))
    };
}
pub(super) use model;
