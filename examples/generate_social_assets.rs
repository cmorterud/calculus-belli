//! Generates the website's icon (512x512). The link preview picture beside it is drawn by
//! `scripts/launch_art.py`.
//!
//! Run with:
//! `cargo run --release --example generate_social_assets [-- <portraits.png>]`
//!
//! It draws the unit from `assets/portraits.png`, or from a sheet of the same unit drawn larger
//! (`--example portrait_sheet -- --tile 384 --only <units> --out <portraits.png>`), which is
//! sharp at the size they are here. `scripts/site_media.sh card` does both.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::BufWriter;
use std::path::{Path, PathBuf};

use egui::epaint::{ClippedPrimitive, Primitive};
use egui::{Align2, Color32, FontId, Pos2, Rect, Stroke, TextureId, Vec2};

const THUMB_SIZE: usize = 512;

/// A simple RGBA image buffer with drawing and blending primitives.
#[derive(Clone)]
struct Image {
    width: usize,
    height: usize,
    pixels: Vec<[u8; 4]>,
}

impl Image {
    fn new(width: usize, height: usize, fill: [u8; 4]) -> Self {
        Self {
            width,
            height,
            pixels: vec![fill; width * height],
        }
    }

    fn from_png(path: &Path) -> Result<Self, Box<dyn std::error::Error>> {
        let file = File::open(path)?;
        let mut decoder = png::Decoder::new(file);
        // The map pictures are 256 colors.
        decoder.set_transformations(png::Transformations::EXPAND);
        let mut reader = decoder.read_info()?;
        let mut buf = vec![0; reader.output_buffer_size()];
        let info = reader.next_frame(&mut buf)?;
        let w = info.width as usize;
        let h = info.height as usize;
        let pixels = match info.color_type {
            png::ColorType::Rgba => buf[..w * h * 4]
                .as_chunks::<4>()
                .0
                .to_vec(),
            png::ColorType::Rgb => buf[..w * h * 3]
                .as_chunks::<3>()
                .0
                .iter()
                .map(|c| [c[0], c[1], c[2], 255])
                .collect(),
            _ => return Err("unsupported PNG color type".into()),
        };
        Ok(Self {
            width: w,
            height: h,
            pixels,
        })
    }

    fn write_png(&self, path: &Path) -> Result<(), Box<dyn std::error::Error>> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let file = File::create(path)?;
        let mut encoder = png::Encoder::new(BufWriter::new(file), self.width as u32, self.height as u32);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_compression(png::Compression::Best);
        let mut writer = encoder.write_header()?;
        let mut data = Vec::with_capacity(self.width * self.height * 4);
        for p in &self.pixels {
            data.extend_from_slice(p);
        }
        writer.write_image_data(&data)?;
        Ok(())
    }

    #[inline(always)]
    fn get_pixel(&self, x: usize, y: usize) -> [u8; 4] {
        if x < self.width && y < self.height {
            self.pixels[y * self.width + x]
        } else {
            [0, 0, 0, 0]
        }
    }

    #[inline(always)]
    fn blend_pixel(&mut self, x: isize, y: isize, src: [u8; 4]) {
        if x < 0 || y < 0 || x as usize >= self.width || y as usize >= self.height {
            return;
        }
        let sa = f32::from(src[3]) / 255.0;
        if sa <= 0.0 {
            return;
        }
        let idx = y as usize * self.width + x as usize;
        let dst = &mut self.pixels[idx];
        let da = f32::from(dst[3]) / 255.0;
        let out_a = sa + da * (1.0 - sa);
        if out_a <= 0.0 {
            return;
        }
        for c in 0..3 {
            let sc = f32::from(src[c]);
            let dc = f32::from(dst[c]);
            let out_c = (sc * sa + dc * da * (1.0 - sa)) / out_a;
            dst[c] = out_c.clamp(0.0, 255.0) as u8;
        }
        dst[3] = (out_a * 255.0).clamp(0.0, 255.0) as u8;
    }

    #[inline(always)]
    fn blend_additive(&mut self, x: isize, y: isize, src: [u8; 4], intensity: f32) {
        if x < 0 || y < 0 || x as usize >= self.width || y as usize >= self.height {
            return;
        }
        let a = (f32::from(src[3]) / 255.0) * intensity;
        if a <= 0.0 {
            return;
        }
        let idx = y as usize * self.width + x as usize;
        let dst = &mut self.pixels[idx];
        for c in 0..3 {
            let add = f32::from(src[c]) * a;
            dst[c] = (f32::from(dst[c]) + add).clamp(0.0, 255.0) as u8;
        }
    }

    /// Crop a region of the image.
    fn crop(&self, x0: usize, y0: usize, w: usize, h: usize) -> Self {
        let mut cropped = Self::new(w, h, [0, 0, 0, 0]);
        for y in 0..h {
            for x in 0..w {
                cropped.pixels[y * w + x] = self.get_pixel(x0 + x, y0 + y);
            }
        }
        cropped
    }

    /// Draw another image scaled with bilinear filtering and alpha blending.
    fn draw_sprite(&mut self, sprite: &Image, dest_x: isize, dest_y: isize, dest_w: usize, dest_h: usize, tint: [f32; 4]) {
        let scale_x = sprite.width as f32 / dest_w as f32;
        let scale_y = sprite.height as f32 / dest_h as f32;

        for dy in 0..dest_h {
            let py = dest_y + dy as isize;
            if py < 0 || py as usize >= self.height {
                continue;
            }
            let sy = (dy as f32 + 0.5) * scale_y - 0.5;
            let sy0 = (sy.floor() as isize).clamp(0, sprite.height as isize - 1) as usize;
            let sy1 = (sy0 + 1).min(sprite.height - 1);
            let fy = (sy - sy.floor()).clamp(0.0, 1.0);

            for dx in 0..dest_w {
                let px = dest_x + dx as isize;
                if px < 0 || px as usize >= self.width {
                    continue;
                }
                let sx = (dx as f32 + 0.5) * scale_x - 0.5;
                let sx0 = (sx.floor() as isize).clamp(0, sprite.width as isize - 1) as usize;
                let sx1 = (sx0 + 1).min(sprite.width - 1);
                let fx = (sx - sx.floor()).clamp(0.0, 1.0);

                let p00 = sprite.pixels[sy0 * sprite.width + sx0];
                let p10 = sprite.pixels[sy0 * sprite.width + sx1];
                let p01 = sprite.pixels[sy1 * sprite.width + sx0];
                let p11 = sprite.pixels[sy1 * sprite.width + sx1];

                let mut sample = [0u8; 4];
                for c in 0..4 {
                    let top = f32::from(p00[c]) * (1.0 - fx) + f32::from(p10[c]) * fx;
                    let btm = f32::from(p01[c]) * (1.0 - fx) + f32::from(p11[c]) * fx;
                    let val = (top * (1.0 - fy) + btm * fy) * tint[c];
                    sample[c] = val.clamp(0.0, 255.0) as u8;
                }
                self.blend_pixel(px, py, sample);
            }
        }
    }

    /// Draw a line segment with anti-aliasing.
    fn draw_line(&mut self, p0: (f32, f32), p1: (f32, f32), width: f32, color: [u8; 4]) {
        let (x0, y0) = p0;
        let (x1, y1) = p1;
        let dx = x1 - x0;
        let dy = y1 - y0;
        let dist = dx.hypot(dy);
        if dist < 0.001 {
            return;
        }
        let step = 0.5;
        let steps = (dist / step).ceil() as usize;
        let half_w = width * 0.5;
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let cx = x0 + dx * t;
            let cy = y0 + dy * t;
            let rad = half_w.ceil() as isize;
            for oy in -rad..=rad {
                for ox in -rad..=rad {
                    let d = (ox as f32).hypot(oy as f32);
                    if d <= half_w {
                        let alpha = ((half_w + 0.5 - d).clamp(0.0, 1.0) * f32::from(color[3])) as u8;
                        self.blend_pixel(cx as isize + ox, cy as isize + oy, [color[0], color[1], color[2], alpha]);
                    }
                }
            }
        }
    }

    /// Draw a circle outline with glow.
    fn draw_circle_outline(&mut self, cx: f32, cy: f32, radius: f32, thickness: f32, color: [u8; 4]) {
        let r_max = radius + thickness * 0.5;
        let min_x = (cx - r_max - 1.0).max(0.0) as isize;
        let max_x = (cx + r_max + 1.0).min(self.width as f32) as isize;
        let min_y = (cy - r_max - 1.0).max(0.0) as isize;
        let max_y = (cy + r_max + 1.0).min(self.height as f32) as isize;

        for y in min_y..max_y {
            for x in min_x..max_x {
                let d = ((x as f32 + 0.5) - cx).hypot((y as f32 + 0.5) - cy);
                let edge = (d - radius).abs();
                if edge <= thickness * 0.5 + 0.75 {
                    let coverage = (thickness * 0.5 + 0.75 - edge).clamp(0.0, 1.0);
                    let a = (f32::from(color[3]) * coverage) as u8;
                    self.blend_pixel(x, y, [color[0], color[1], color[2], a]);
                }
            }
        }
    }
}

/// A texture for sampling egui font atlas.
struct Texture {
    width: usize,
    height: usize,
    texels: Vec<[f32; 4]>,
}

impl Texture {
    fn sample(&self, u: f32, v: f32) -> [f32; 4] {
        let x = ((u * self.width as f32) as usize).min(self.width - 1);
        let y = ((v * self.height as f32) as usize).min(self.height - 1);
        self.texels[y * self.width + x]
    }
}

/// Rasterize egui primitives onto the Image buffer using standard premultiplied alpha over blending.
fn rasterize_egui(image: &mut Image, primitives: Vec<ClippedPrimitive>, font_img: &egui::ColorImage, scale: f32) {
    let font_texels: Vec<[f32; 4]> = font_img
        .pixels()
        .iter()
        .map(|c| [c.r(), c.g(), c.b(), c.a()].map(|v| f32::from(v) / 255.0))
        .collect();
    let texture = Texture {
        width: font_img.width(),
        height: font_img.height(),
        texels: font_texels,
    };

    for ClippedPrimitive { clip_rect, primitive } in primitives {
        let Primitive::Mesh(mesh) = primitive else { continue };
        if mesh.texture_id != TextureId::default() {
            continue;
        }
        let clip = Rect::from_min_max(clip_rect.min * scale, clip_rect.max * scale);
        for triangle in mesh.indices.as_chunks::<3>().0 {
            let [a, b, c] = [triangle[0], triangle[1], triangle[2]].map(|idx| &mesh.vertices[idx as usize]);
            let (pa, pb, pc) = (a.pos.to_vec2() * scale, b.pos.to_vec2() * scale, c.pos.to_vec2() * scale);
            let area = (pb - pa).x * (pc - pa).y - (pb - pa).y * (pc - pa).x;
            if area.abs() < 1e-6 {
                continue;
            }
            let min_x = pa.x.min(pb.x).min(pc.x).max(clip.min.x).max(0.0).floor() as usize;
            let max_x = (pa.x.max(pb.x).max(pc.x).min(clip.max.x).ceil() as usize).min(image.width);
            let min_y = pa.y.min(pb.y).min(pc.y).max(clip.min.y).max(0.0).floor() as usize;
            let max_y = (pa.y.max(pb.y).max(pc.y).min(clip.max.y).ceil() as usize).min(image.height);

            for y in min_y..max_y {
                for x in min_x..max_x {
                    let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                    let w0 = ((pb - p).x * (pc - p).y - (pb - p).y * (pc - p).x) / area;
                    let w1 = ((pc - p).x * (pa - p).y - (pc - p).y * (pa - p).x) / area;
                    let w2 = 1.0 - w0 - w1;
                    if w0 < -1e-4 || w1 < -1e-4 || w2 < -1e-4 {
                        continue;
                    }
                    let uv = a.uv.to_vec2() * w0 + b.uv.to_vec2() * w1 + c.uv.to_vec2() * w2;
                    let texel = texture.sample(uv.x, uv.y);
                    let color = [0, 1, 2, 3].map(|ch| {
                        let vertex = f32::from(a.color[ch]) * w0 + f32::from(b.color[ch]) * w1 + f32::from(c.color[ch]) * w2;
                        (vertex / 255.0) * texel[ch]
                    });
                    if color[3] <= 0.0 {
                        continue;
                    }

                    let idx = y * image.width + x;
                    for ch in 0..3 {
                        let cur = f32::from(image.pixels[idx][ch]) / 255.0;
                        let blended = color[ch] + cur * (1.0 - color[3]);
                        image.pixels[idx][ch] = (blended.clamp(0.0, 1.0) * 255.0).round() as u8;
                    }
                    image.pixels[idx][3] = 255;
                }
            }
        }
    }
}

/// Unit atlas helper.
struct UnitAtlas {
    sheet: Image,
    names: BTreeMap<String, usize>,
    tile_size: usize,
    columns: usize,
}

impl UnitAtlas {
    /// A sheet of portraits, with its index beside it (`examples/portrait_sheet.rs`).
    fn load(path: &Path) -> Result<Self, Box<dyn std::error::Error>> {
        let sheet = Image::from_png(path)?;
        let text = std::fs::read_to_string(path.with_extension("txt"))?;
        let mut lines = text.lines();
        let header = lines.next().ok_or("missing header")?;
        let mut parts = header.split_whitespace();
        let tile_size = parts.next().ok_or("missing tile size")?.parse()?;
        let columns = parts.next().ok_or("missing columns")?.parse()?;
        let mut names = BTreeMap::new();
        for (idx, line) in lines.enumerate() {
            let key = line.trim();
            if !key.is_empty() {
                names.insert(key.to_string(), idx);
            }
        }
        Ok(Self {
            sheet,
            names,
            tile_size,
            columns,
        })
    }

    fn sprite(&self, key: &str) -> Option<Image> {
        let idx = *self.names.get(key)?;
        let col = idx % self.columns;
        let row = idx / self.columns;
        let x0 = col * self.tile_size;
        let y0 = row * self.tile_size;
        Some(self.sheet.crop(x0, y0, self.tile_size, self.tile_size))
    }
}

/// Generate the 512x512 thumbnail app icon.
fn generate_thumbnail(atlas: &UnitAtlas, output_path: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let mut img = Image::new(THUMB_SIZE, THUMB_SIZE, [8, 10, 16, 255]);
    let w = THUMB_SIZE;
    let h = THUMB_SIZE;
    let cx = (w as f32) * 0.5;
    let cy = (h as f32) * 0.44;

    // 1. Dark radial tactical background
    let max_radius = ((w as f32).powi(2) + (h as f32).powi(2)).sqrt() * 0.55;
    for y in 0..h {
        for x in 0..w {
            let dist = ((x as f32 - cx).powi(2) + (y as f32 - cy).powi(2)).sqrt();
            let t = (dist / max_radius).clamp(0.0, 1.0);
            let r = (24.0 * (1.0 - t) + 6.0 * t) as u8;
            let g = (32.0 * (1.0 - t) + 8.0 * t) as u8;
            let b = (56.0 * (1.0 - t) + 14.0 * t) as u8;
            img.pixels[y * w + x] = [r, g, b, 255];
        }
    }

    // 2. Tactical grid & radar rings
    for radius in [75.0, 135.0, 195.0, 225.0] {
        img.draw_circle_outline(cx, cy, radius, 1.5, [45, 95, 190, 120]);
    }
    // Crosshairs
    img.draw_line((cx - 230.0, cy), (cx + 230.0, cy), 1.2, [45, 95, 190, 100]);
    img.draw_line((cx, cy - 230.0), (cx, cy + 230.0), 1.2, [45, 95, 190, 100]);

    // Diagonal radar hash marks
    let diag = 210.0 * std::f32::consts::FRAC_1_SQRT_2;
    img.draw_line((cx - diag, cy - diag), (cx - diag + 16.0, cy - diag + 16.0), 2.0, [60, 140, 255, 160]);
    img.draw_line((cx + diag, cy - diag), (cx + diag - 16.0, cy - diag + 16.0), 2.0, [60, 140, 255, 160]);
    img.draw_line((cx - diag, cy + diag), (cx - diag + 16.0, cy + diag - 16.0), 2.0, [60, 140, 255, 160]);
    img.draw_line((cx + diag, cy + diag), (cx + diag - 16.0, cy + diag - 16.0), 2.0, [60, 140, 255, 160]);

    // 3. Prominent Heroic Command Rig Mech
    if let Some(commander) = atlas.sprite("command_rig") {
        let cmd_size = 320;
        let cmd_x = (cx - (cmd_size as f32) * 0.5) as isize;
        let cmd_y = (cy - (cmd_size as f32) * 0.5 - 10.0) as isize;

        img.draw_sprite(&commander, cmd_x + 8, cmd_y + 12, cmd_size, cmd_size, [0.0, 0.0, 0.0, 0.65]);
        img.draw_sprite(&commander, cmd_x, cmd_y, cmd_size, cmd_size, [1.1, 1.1, 1.15, 1.0]);

        img.draw_circle_outline(cx, cy - 10.0, 168.0, 2.2, [60, 160, 255, 180]);

        // Glowing visor slit on commander
        let vx = (cmd_x as f32 + 88.0) as isize;
        let vy = (cmd_y as f32 + 172.0) as isize;
        for oy in -4..=4 {
            for ox in -4..=4 {
                img.blend_additive(vx + ox, vy + oy, [0, 240, 255, 255], 0.9);
                img.blend_additive(vx + ox + 4, vy + oy + 30, [0, 240, 255, 255], 0.9);
            }
        }
    }

    // 4. Outer border with chamfered/rounded corners
    let border_pad = 16.0;
    let border_col = [60, 140, 255, 230];
    let chamfer = 24.0;
    let b_min = border_pad;
    let b_max = w as f32 - border_pad;

    img.draw_line((b_min + chamfer, b_min), (b_max - chamfer, b_min), 3.0, border_col);
    img.draw_line((b_max, b_min + chamfer), (b_max, b_max - chamfer), 3.0, border_col);
    img.draw_line((b_max - chamfer, b_max), (b_min + chamfer, b_max), 3.0, border_col);
    img.draw_line((b_min, b_max - chamfer), (b_min, b_min + chamfer), 3.0, border_col);
    img.draw_line((b_min, b_min + chamfer), (b_min + chamfer, b_min), 3.0, border_col);
    img.draw_line((b_max - chamfer, b_min), (b_max, b_min + chamfer), 3.0, border_col);
    img.draw_line((b_max, b_max - chamfer), (b_max - chamfer, b_max), 3.0, border_col);
    img.draw_line((b_min + chamfer, b_max), (b_min, b_max - chamfer), 3.0, border_col);

    // 5. Bottom Emblem Title Plate via egui
    let ctx = egui::Context::default();
    sim_engine::ui::install_fonts(&ctx);
    ctx.set_pixels_per_point(1.0);

    let screen_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(THUMB_SIZE as f32, THUMB_SIZE as f32));
    let raw_input = egui::RawInput {
        screen_rect: Some(screen_rect),
        ..egui::RawInput::default()
    };

    let draw_ui = |root: &mut egui::Ui| {
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(Color32::TRANSPARENT)).show(root, |ui| {
            let painter = ui.painter();
            let font_bold = |size: f32| FontId::new(size, sim_engine::hud::strong_family());

            let plate_rect = Rect::from_min_size(Pos2::new(48.0, 404.0), Vec2::new(w as f32 - 96.0, 72.0));
            painter.rect(
                plate_rect,
                8.0_f32,
                Color32::from_rgba_premultiplied(14, 20, 36, 250),
                Stroke::new(2.0_f32, Color32::from_rgb(70, 150, 255)),
                egui::StrokeKind::Middle,
            );

            // Title: the game's name (data/site.toml), in capitals
            painter.text(
                Pos2::new(cx, 428.0),
                Align2::CENTER_CENTER,
                sim_engine::site::site().name.to_uppercase(),
                font_bold(32.0),
                Color32::from_rgb(255, 255, 255),
            );

            // Sub-tag: "PLANETARY RTS"
            painter.text(
                Pos2::new(cx, 455.0),
                Align2::CENTER_CENTER,
                sim_engine::site::site().motto.to_uppercase(),
                font_bold(12.0),
                Color32::from_rgb(90, 180, 255),
            );
        });
    };

    ctx.run_ui(raw_input.clone(), draw_ui).drop_without_applying_deltas();
    let mut output = ctx.run_ui(raw_input, draw_ui);
    output.textures_delta.clear();
    let font_image = ctx.fonts(|fonts| fonts.image());
    let primitives = ctx.tessellate(output.shapes, output.pixels_per_point);
    rasterize_egui(&mut img, primitives, &font_image, output.pixels_per_point);

    img.write_png(output_path)?;
    println!("Generated thumbnail: {} ({}x{})", output_path.display(), THUMB_SIZE, THUMB_SIZE);
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let assets_dir = manifest_dir.join("assets");
    let web_assets_dir = assets_dir.join("web");

    let thumb_out = web_assets_dir.join("thumbnail.png");

    let atlas = UnitAtlas::load(&std::env::args().nth(1).map_or_else(|| assets_dir.join("portraits.png"), PathBuf::from))?;
    generate_thumbnail(&atlas, &thumb_out)?;
    Ok(())
}
