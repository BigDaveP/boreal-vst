//! The workshop's pictures: boxes, knobs, parts. A box takes any size on
//! the board, on a shelf and in the workshop, so each picture is reduced to
//! the very pixels it covers, once, and stays sharp.

use egui::epaint::{Mesh, Shape};
use egui::{
    Color32, ColorImage, Painter, Pos2, Rect, TextureHandle, TextureOptions, Vec2, pos2, vec2,
};
use std::cell::RefCell;
use std::collections::HashMap;
use std::io::Cursor;
use std::sync::Arc;

macro_rules! pictures {
    ($($name:literal),* $(,)?) => {
        &[$((
            $name,
            include_bytes!(concat!("../assets/atelier/", $name, ".webp")).as_slice(),
        )),*]
    };
}

static PICTURES: &[(&str, &[u8])] = pictures![
    "anvil",
    "anvil_lamp",
    "blend",
    "burr",
    "burr_lamp",
    "case_airelle",
    "case_canneberge",
    "case_ecorce",
    "case_glace",
    "case_lac",
    "case_lamp",
    "case_lichen",
    "case_lueur",
    "case_neige",
    "case_nuit",
    "case_raw",
    "case_sapin",
    "delay",
    "diodes",
    "drift",
    "ember",
    "ember_lamp",
    "envelope",
    "filter",
    "gain",
    "lamps",
    "lfo",
    "lowpass",
    "mix",
    "octave",
    "phaser",
    "pitch",
    "reverb",
    "screw",
    "tone",
    "transistor",
    "trimmer",
    "tube",
    "turn_black",
    "turn_cream",
    "wake",
    "wake_lamp",
    "whorl",
    "whorl_lamp",
];

/// Sizes kept at once: past this, they are all made again.
const MOST: usize = 400;

/// The pictures drawn so far, for one egui context.
#[derive(Default)]
pub struct Art {
    whole: RefCell<HashMap<&'static str, Arc<ColorImage>>>,
    sized: RefCell<HashMap<(&'static str, [usize; 2]), TextureHandle>>,
}

fn decode(bytes: &[u8]) -> Result<ColorImage, image_webp::DecodingError> {
    let mut webp = image_webp::WebPDecoder::new(Cursor::new(bytes))?;
    let (w, h) = webp.dimensions();
    let size = [w as usize, h as usize];
    let mut pixels = vec![0; size[0] * size[1] * if webp.has_alpha() { 4 } else { 3 }];
    webp.read_image(&mut pixels)?;
    Ok(if webp.has_alpha() {
        ColorImage::from_rgba_unmultiplied(size, &pixels)
    } else {
        ColorImage::from_rgb(size, &pixels)
    })
}

/// How much of each of `from` pixels goes in each of `to`.
fn shares(from: usize, to: usize) -> Vec<Vec<(usize, f32)>> {
    let step = from as f32 / to as f32;
    (0..to)
        .map(|i| {
            let (a, b) = (i as f32 * step, (i + 1) as f32 * step);
            (a as usize..(b.ceil() as usize).min(from))
                .map(|k| {
                    let part = b.min(k as f32 + 1.0) - a.max(k as f32);
                    (k, part.max(0.0) / step)
                })
                .collect()
        })
        .collect()
}

/// `src` reduced to `size`, each pixel the mean of those it covers.
fn reduce(src: &ColorImage, size: [usize; 2]) -> ColorImage {
    let (xs, ys) = (shares(src.width(), size[0]), shares(src.height(), size[1]));
    let mut rows = vec![[0.0_f32; 4]; size[0] * src.height()];
    for (y, row) in rows.chunks_exact_mut(size[0]).enumerate() {
        let line = &src.pixels[y * src.width()..][..src.width()];
        for (out, share) in row.iter_mut().zip(&xs) {
            for &(k, part) in share {
                for (o, c) in out.iter_mut().zip(line[k].to_array()) {
                    *o += f32::from(c) * part;
                }
            }
        }
    }
    let mut pixels = Vec::with_capacity(size[0] * size[1]);
    for share in &ys {
        for x in 0..size[0] {
            let mut sum = [0.5_f32; 4];
            for &(k, part) in share {
                for (s, c) in sum.iter_mut().zip(rows[k * size[0] + x]) {
                    *s += c * part;
                }
            }
            let [r, g, b, a] = sum.map(|v| v as u8);
            pixels.push(Color32::from_rgba_premultiplied(r, g, b, a));
        }
    }
    ColorImage::new(size, pixels)
}

impl Art {
    fn whole(&self, name: &str) -> Option<(&'static str, Arc<ColorImage>)> {
        let (name, bytes) = *PICTURES.iter().find(|(n, _)| *n == name)?;
        let mut whole = self.whole.borrow_mut();
        if let Some(image) = whole.get(name) {
            return Some((name, image.clone()));
        }
        // The tests decode every one of them.
        let image = Arc::new(decode(bytes).ok()?);
        whole.insert(name, image.clone());
        Some((name, image))
    }

    /// Width over height; 1 for a picture that is not there.
    pub fn ratio(&self, name: &str) -> f32 {
        self.whole(name)
            .map_or(1.0, |(_, i)| i.width() as f32 / i.height() as f32)
    }

    fn texture(&self, painter: &Painter, name: &str, size: Vec2) -> Option<egui::TextureId> {
        let (name, whole) = self.whole(name)?;
        let px = size * painter.pixels_per_point();
        let side = |px: f32, most: usize| (px.round() as usize).clamp(1, most);
        let size = [side(px.x, whole.width()), side(px.y, whole.height())];
        let mut sized = self.sized.borrow_mut();
        if sized.len() >= MOST {
            sized.clear();
        }
        let texture = sized.entry((name, size)).or_insert_with(|| {
            let image = if size == whole.size {
                (*whole).clone()
            } else {
                reduce(&whole, size)
            };
            painter
                .ctx()
                .load_texture(name, image, TextureOptions::LINEAR)
        });
        Some(texture.id())
    }

    /// The picture `name` over `rect`, on screen, multiplied by `tint`.
    pub fn paint(&self, painter: &Painter, name: &str, rect: Rect, tint: Color32) {
        let Some(id) = self.texture(painter, name, rect.size()) else {
            debug_assert!(false, "no picture {name:?}");
            return;
        };
        // On whole pixels, or they blur.
        let scale = painter.pixels_per_point();
        let min = (rect.min.to_vec2() * scale).round() / scale;
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        painter.image(
            id,
            Rect::from_min_size(min.to_pos2(), rect.size()),
            uv,
            tint,
        );
    }

    /// The square picture `name`, `side` wide around `center`, turned by
    /// `angle` in radians.
    pub fn paint_turned(
        &self,
        painter: &Painter,
        name: &str,
        center: Pos2,
        side: f32,
        angle: f32,
        tint: Color32,
    ) {
        let Some(id) = self.texture(painter, name, Vec2::splat(side)) else {
            debug_assert!(false, "no picture {name:?}");
            return;
        };
        let mut mesh = Mesh::with_texture(id);
        let rect = Rect::from_center_size(center, vec2(side, side));
        mesh.add_rect_with_uv(rect, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), tint);
        mesh.rotate(egui::emath::Rot2::from_angle(angle), center);
        painter.add(Shape::mesh(mesh));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use boreal_atelier::{PAINTS, parts};

    #[test]
    fn every_picture_is_there() {
        let art = Art::default();
        for (name, _) in PICTURES {
            assert!(art.whole(name).is_some(), "{name}");
        }
        for paint in PAINTS {
            let name = format!("case_{}", paint.image);
            assert!((art.ratio(&name) - 440.0 / 778.0).abs() < 0.005, "{name}");
        }
        for drawing in parts::DRAWN_FACES {
            for name in [drawing.to_owned(), format!("{drawing}_lamp")] {
                assert!(art.whole(&name).is_some(), "{name}");
            }
        }
    }

    #[test]
    fn a_smaller_picture_keeps_its_light() {
        let (a, b) = (Color32::from_gray(40), Color32::from_gray(80));
        let src = ColorImage::new([4, 2], vec![a, b, a, b, a, b, a, b]);
        let small = reduce(&src, [2, 1]);
        assert_eq!(small.pixels, [Color32::from_gray(60); 2]);
        let odd = reduce(&src, [3, 2]);
        let sum: u32 = odd.pixels.iter().map(|p| u32::from(p.r())).sum();
        assert!((sum as i32 - 360).abs() <= 6, "{sum}");
    }
}
