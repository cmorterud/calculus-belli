//! Draws the landing page's map pictures (assets/web/maps/<name>.png): each map from above, 320
//! pixels a side, in the minimap's own colors (minimap::land_colors) and its climate, with
//! deposits in cyan, vents in orange, rocks grey, trees dark, the 1v1 starts blue and red, and
//! the team starts yellow. North is up, as on the minimap.
//!
//! `cargo run --release --example map_thumbnails -- assets/web/maps caldera sunken_road`
use sim_engine::minimap::land_colors;
use sim_engine::render::camera::HeightField;
use sim_engine::render::climate::Climate;
use sim_engine::sim::components::WreckKind;
use sim_engine::sim::config::TERRAIN_CELL_UNITS;
use sim_engine::sim::terrain::HEIGHT_FRAC_BITS;
use std::io::BufWriter;

const SIDE: usize = 320;

fn main() {
    let mut args = std::env::args().skip(1);
    let out = std::path::PathBuf::from(args.next().expect("the folder to write to"));
    for name in args {
        let map = sim_engine::sim::maps::bundled(&name).unwrap_or_else(|| panic!("no map {name}"));
        let samples = (map.map_units / TERRAIN_CELL_UNITS) as usize + 1;
        let heights = HeightField::new(samples, map.heights.clone(), f64::from(TERRAIN_CELL_UNITS), 1.0 / f64::from(1 << HEIGHT_FRAC_BITS));
        let colors = land_colors(&heights, map.water_level.to_num::<f64>(), &Climate::for_map(&map.name), SIDE);
        let mut pixels: Vec<[u8; 3]> = colors.iter().map(|color| [color.r(), color.g(), color.b()]).collect();
        let scale = SIDE as f64 / f64::from(map.map_units);
        // A world point's pixel: north, high y, at the top.
        let pixel = |x: f64, y: f64| ((x * scale) as i32, (SIDE as f64 - 1.0 - y * scale) as i32);
        let dot = |pixels: &mut Vec<[u8; 3]>, (px, py): (i32, i32), half: i32, color: [u8; 3]| {
            for dy in -half..=half {
                for dx in -half..=half {
                    let (x, y) = (px + dx, py + dy);
                    if (0..SIDE as i32).contains(&x) && (0..SIDE as i32).contains(&y) {
                        pixels[y as usize * SIDE + x as usize] = color;
                    }
                }
            }
        };
        let cell_center = |cell: u32| f64::from(cell as i32 * TERRAIN_CELL_UNITS + TERRAIN_CELL_UNITS / 2);
        for &(kind, at) in &map.scenery {
            let color = if kind == WreckKind::Tree { [38, 72, 34] } else { [150, 146, 136] };
            dot(&mut pixels, pixel(at.x.to_num(), at.y.to_num()), 0, color);
        }
        for &(x, y) in &map.vents {
            dot(&mut pixels, pixel(cell_center(x), cell_center(y)), 1, [255, 150, 40]);
        }
        for &(x, y) in &map.deposits {
            dot(&mut pixels, pixel(cell_center(x), cell_center(y)), 0, [90, 230, 210]);
        }
        for at in map.layouts.iter().flatten() {
            dot(&mut pixels, pixel(at.x.to_num(), at.y.to_num()), 2, [245, 215, 40]);
        }
        for (index, at) in map.starts.iter().enumerate() {
            dot(&mut pixels, pixel(at.x.to_num(), at.y.to_num()), 3, if index == 0 { [60, 120, 255] } else { [240, 70, 60] });
        }
        let path = out.join(format!("{name}.png"));
        let file = std::fs::File::create(&path).expect("the picture's file");
        let mut encoder = png::Encoder::new(BufWriter::new(file), SIDE as u32, SIDE as u32);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().expect("a PNG header");
        writer.write_image_data(&pixels.concat()).expect("the picture");
        println!("{}", path.display());
    }
}
