//! Writes units' models as .obj files, for drawing them in another program, such as Blender
//! (`tools/blender/key_art.py`):
//!
//! `cargo run --release --example unit_obj -- <output folder> [--faction <key>] <key> [<key>...]`
//!
//! Each is as the game draws it standing still on level ground, in world units, facing +Y, with a material for
//! each kind of paint, named as in `Material`.
use std::fmt::Write;

use sim_engine::math::fp::{fp_int, Fp, Vec2Fp};
use sim_engine::player_colors::Palette;
use sim_engine::render::instances::{build_unit_instances, unit_looks, InstanceBatches, Motion};
use sim_engine::render::meshes::{motion, MeshSet, Shape};
use sim_engine::sim::blueprints::FactionId;
use sim_engine::sim::components::Team;
use sim_engine::sim::config::{SimConfig, TerrainStyle};
use sim_engine::sim::world::SimWorld;

const MAP: i32 = 6_400;
const MATERIALS: [&str; 7] = ["trim", "hull", "metal", "glow", "panel", "glass", "glow"];

fn main() {
    let mut arguments = std::env::args().skip(1);
    let folder = std::path::PathBuf::from(arguments.next().expect("an output folder"));
    std::fs::create_dir_all(&folder).expect("the output folder");
    let mut world = SimWorld::new(SimConfig { map_units: MAP, terrain: TerrainStyle::Flat, ..SimConfig::default() }, 1);
    let blueprints = world.blueprints.clone();
    let (mut faction, mut keys) = (FactionId::GARRISON, Vec::new());
    while let Some(argument) = arguments.next() {
        if argument == "--faction" {
            let key = arguments.next().expect("a faction");
            faction = blueprints.find_faction(&key).unwrap_or_else(|| panic!("no faction {key}"));
        } else {
            keys.push(argument);
        }
    }
    let (set, looks) = (MeshSet::build(), unit_looks(&blueprints));
    for (index, key) in keys.iter().enumerate() {
        let unit = blueprints.iter().find(|unit| unit.key == *key).unwrap_or_else(|| panic!("no unit {key}"));
        world.spawn_mobile(unit.id, Team::Blue, Vec2Fp::new(fp_int(300 + 300 * index as i32), fp_int(MAP / 2)));
        let mut view = world.snapshot().units.into_iter().find(|view| view.blueprint == unit.id.0).expect("the unit");
        view.facing = [0, Fp::ONE.to_bits()];
        (view.aim, view.extra_aims, view.faction) = (view.facing, Default::default(), faction);
        let raw = |value: i32| f64::from(value) / 4096.0;
        let mut instances = InstanceBatches::default();
        let units = std::slice::from_ref(&view);
        build_unit_instances(units, units, 1.0, [raw(view.x), raw(view.y), raw(view.z)], &[], &looks, &[], &Palette::default(), &mut Motion::new(), &mut instances);
        let (mut out, mut written) = (String::new(), 0);
        for shape in Shape::ALL {
            let range = &set.ranges[shape as usize];
            for instance in instances.shape(shape) {
                let matrix = glam::Mat4::from_cols_array_2d(&instance.model_matrix);
                for triangle in set.indices[range.start as usize..range.end as usize].as_chunks::<3>().0 {
                    let corners = triangle.map(|index| set.vertices[index as usize]);
                    if corners[0].material & motion::FLASH != 0 {
                        continue;
                    }
                    for corner in corners {
                        let at = matrix.transform_point3(corner.position.into());
                        writeln!(out, "v {:.4} {:.4} {:.4}", at.x, at.y, at.z).expect("a string");
                    }
                    let paint = MATERIALS[(corners[0].material & motion::MATERIAL_MASK) as usize];
                    writeln!(out, "usemtl {paint}\nf {} {} {}", written * 3 + 1, written * 3 + 2, written * 3 + 3).expect("a string");
                    written += 1;
                }
            }
        }
        std::fs::write(folder.join(format!("{key}.obj")), out).expect("the model");
        println!("{key}: {written} triangles");
    }
}
