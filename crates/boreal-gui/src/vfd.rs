//! The top bar's dot-matrix display (VFD): a 5 × 7 font transcribed from
//! the art scripts' table (`gear2.FONT`, checked by `tests/vfd.rs`) and its
//! lit dots with their glow.

use crate::assets::Vfd;
use egui::{
    Color32, ColorImage, Mesh, Painter, Pos2, Rect, Shape, TextureHandle, Vec2, pos2, vec2,
};

/// Dots per character, down and across.
pub const ROWS: usize = 7;
pub const COLS: usize = 5;

/// The dots of `c`, top row first; bit 4 is the leftmost column. Lower case
/// is shown upper case. `None` for a character the display does not have.
pub fn glyph(c: char) -> Option<&'static [u8; ROWS]> {
    let mut upper = c.to_uppercase();
    let c = match (upper.next(), upper.next()) {
        (Some(u), None) => u,
        _ => c,
    };
    Some(match c {
        'A' => &[
            0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001,
        ],
        'B' => &[
            0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110,
        ],
        'C' => &[
            0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110,
        ],
        'D' => &[
            0b11100, 0b10010, 0b10001, 0b10001, 0b10001, 0b10010, 0b11100,
        ],
        'E' => &[
            0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111,
        ],
        'F' => &[
            0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000,
        ],
        'G' => &[
            0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01111,
        ],
        'H' => &[
            0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001,
        ],
        'I' => &[
            0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
        ],
        'J' => &[
            0b00111, 0b00010, 0b00010, 0b00010, 0b00010, 0b10010, 0b01100,
        ],
        'K' => &[
            0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001,
        ],
        'L' => &[
            0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111,
        ],
        'M' => &[
            0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001,
        ],
        'N' => &[
            0b10001, 0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001,
        ],
        'O' => &[
            0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
        ],
        'P' => &[
            0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000,
        ],
        'Q' => &[
            0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101,
        ],
        'R' => &[
            0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001,
        ],
        'S' => &[
            0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110,
        ],
        'T' => &[
            0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100,
        ],
        'U' => &[
            0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
        ],
        'V' => &[
            0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100,
        ],
        'W' => &[
            0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b10101, 0b01010,
        ],
        'X' => &[
            0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001,
        ],
        'Y' => &[
            0b10001, 0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100,
        ],
        'Z' => &[
            0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111,
        ],
        '0' => &[
            0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110,
        ],
        '1' => &[
            0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
        ],
        '2' => &[
            0b01110, 0b10001, 0b00001, 0b00010, 0b00100, 0b01000, 0b11111,
        ],
        '3' => &[
            0b11111, 0b00010, 0b00100, 0b00010, 0b00001, 0b10001, 0b01110,
        ],
        '4' => &[
            0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010,
        ],
        '5' => &[
            0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110,
        ],
        '6' => &[
            0b00110, 0b01000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110,
        ],
        '7' => &[
            0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000,
        ],
        '8' => &[
            0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110,
        ],
        '9' => &[
            0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100,
        ],
        ' ' => &[
            0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000,
        ],
        '.' => &[
            0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b01100, 0b01100,
        ],
        '-' => &[
            0b00000, 0b00000, 0b00000, 0b11111, 0b00000, 0b00000, 0b00000,
        ],
        '/' => &[
            0b00000, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b00000,
        ],
        '+' => &[
            0b00000, 0b00100, 0b00100, 0b11111, 0b00100, 0b00100, 0b00000,
        ],
        '\'' => &[
            0b01100, 0b00100, 0b01000, 0b00000, 0b00000, 0b00000, 0b00000,
        ],
        '#' => &[
            0b01010, 0b01010, 0b11111, 0b01010, 0b11111, 0b01010, 0b01010,
        ],
        ':' => &[
            0b00000, 0b01100, 0b01100, 0b00000, 0b01100, 0b01100, 0b00000,
        ],
        'É' => &[
            0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111,
        ],
        _ => return None,
    })
}

const BLANK: [u8; ROWS] = [0; ROWS];

/// Each character's dots, blank for one the display does not have.
fn glyphs(text: &str) -> impl Iterator<Item = &'static [u8; ROWS]> + '_ {
    text.chars().map(|c| glyph(c).unwrap_or(&BLANK))
}

/// Number of dots `text` lights.
pub fn lit_dots(text: &str) -> usize {
    glyphs(text)
        .flatten()
        .map(|row| row.count_ones() as usize)
        .sum()
}

/// Side of the glow image, logical pixels: one dot and three standard
/// deviations of blur around it.
pub fn glow_side(vfd: &Vfd) -> f32 {
    (vfd.dot + 6.0 * vfd.glow_blur).ceil()
}

/// The glow of one lit dot: the dot blurred by a Gaussian of standard
/// deviation `glow_blur`, in the display's colour, [`glow_side`] logical
/// pixels square at `scale` pixels per logical pixel. Laid under each lit
/// dot, as the art's `feGaussianBlur` + `feMerge` does.
pub fn glow_image(vfd: &Vfd, scale: u8) -> ColorImage {
    let s = f32::from(scale);
    let n = (glow_side(vfd) * s).round() as usize;
    let sigma = vfd.glow_blur * s;
    let half_dot = vfd.dot * s / 2.0;
    // Coverage of [−d/2, d/2] blurred, along one axis, at pixel centre `x`.
    let along = |x: f32| {
        let k = 1.0 / (sigma * std::f32::consts::SQRT_2);
        0.5 * (erf((x + half_dot) * k) - erf((x - half_dot) * k))
    };
    let profile: Vec<f32> = (0..n)
        .map(|i| along(i as f32 + 0.5 - n as f32 / 2.0))
        .collect();
    let [r, g, b, _] = vfd.color.to_array();
    let pixels = profile
        .iter()
        .flat_map(|&py| profile.iter().map(move |&px| px * py))
        .map(|a| Color32::from_rgba_unmultiplied(r, g, b, (a * 255.0).round() as u8))
        .collect();
    ColorImage::new([n, n], pixels)
}

/// Abramowitz and Stegun 7.1.26 (error below 1.5e-7).
fn erf(x: f32) -> f32 {
    let t = 1.0 / (1.0 + 0.327_591_1 * x.abs());
    let poly = t
        * (0.254_829_6
            + t * (-0.284_496_74 + t * (1.421_413_7 + t * (-1.453_152_1 + t * 1.061_405_4))));
    let y = 1.0 - poly * (-x * x).exp();
    if x < 0.0 { -y } else { y }
}

/// Dots narrower than this many pixels are antialiased ([`cover`]): snapped
/// to whole pixels ([`snap`]), some rows would touch and a `1` read `i`.
const SNAPPED_DOT_PX: f32 = 2.0;

/// `dot` on whole pixels, the same size wherever it is. egui rounds each
/// edge on its own, which makes some dots a pixel larger: they touch the
/// next ones, and a `#` is a blot at 100 %. The size is rounded down: up, a
/// dot of 2.75 px every 3.5 px (125 %) would touch every other neighbour.
fn snap(dot: Rect, ppp: f32) -> Rect {
    let min = (dot.min.to_vec2() * ppp).round() / ppp;
    // The margin is for a whole size just short of it (2.2 × 2.5 px).
    let size = (dot.size() * ppp + Vec2::splat(1e-3)).floor() / ppp;
    Rect::from_min_size(min.to_pos2(), size)
}

/// `dot` in `mesh`, each pixel it touches filled by the share it covers.
fn cover(mesh: &mut Mesh, dot: Rect, color: Color32, ppp: f32) {
    let (min, max) = (dot.min.to_vec2() * ppp, dot.max.to_vec2() * ppp);
    // Along one axis: the pixels from `a` to `b`, and the share of each.
    let span = |a: f32, b: f32| {
        let pixels = a.floor() as i32..b.ceil() as i32;
        pixels.map(move |p| (p as f32, b.min(p as f32 + 1.0) - a.max(p as f32)))
    };
    for (y, sy) in span(min.y, max.y) {
        for (x, sx) in span(min.x, max.x) {
            let pixel = Rect::from_min_size(pos2(x, y) / ppp, Vec2::splat(1.0 / ppp));
            mesh.add_colored_rect(pixel, color.gamma_multiply(sx * sy));
        }
    }
}

/// Draws `text` on the display laid out by `vfd`, whose object has its top
/// left corner at `at`: unlit dots faint, lit dots with `glow` under them.
pub fn draw(painter: &Painter, at: Pos2, vfd: &Vfd, glow: Option<&TextureHandle>, text: &str) {
    let pitch = vfd.dot + vfd.gap;
    let origin = at + vec2(vfd.origin[0], vfd.origin[1]);
    let dim = vfd.color.gamma_multiply(vfd.dim);
    let ppp = painter.pixels_per_point();
    let fill = |dots: &[Rect], color: Color32| {
        if vfd.dot * ppp >= SNAPPED_DOT_PX {
            for &dot in dots {
                painter.rect_filled(snap(dot, ppp), 0.0, color);
            }
        } else {
            let mut mesh = Mesh::default();
            for &dot in dots {
                cover(&mut mesh, dot, color, ppp);
            }
            painter.add(Shape::mesh(mesh));
        }
    };
    let mut lit = Vec::with_capacity(lit_dots(text));
    let mut unlit = Vec::new();
    for (i, rows) in glyphs(text).enumerate() {
        for (r, bits) in rows.iter().enumerate() {
            for c in 0..COLS {
                let min = origin + vec2(i as f32 * vfd.cell_w + c as f32 * pitch, r as f32 * pitch);
                let dot = Rect::from_min_size(min, vec2(vfd.dot, vfd.dot));
                if bits >> (COLS - 1 - c) & 1 == 1 {
                    lit.push(dot);
                } else {
                    unlit.push(dot);
                }
            }
        }
    }
    fill(&unlit, dim);
    if let Some(glow) = glow {
        let side = glow_side(vfd);
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        for dot in &lit {
            let rect = Rect::from_center_size(dot.center(), vec2(side, side));
            painter.image(glow.id(), rect, uv, Color32::WHITE);
        }
    }
    fill(&lit, vfd.color);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn erf_matches_known_values() {
        for (x, want) in [
            (0.0, 0.0),
            (0.5, 0.520_499_9),
            (1.0, 0.842_700_8),
            (2.0, 0.995_322_3),
        ] {
            assert!((erf(x) - want).abs() < 1e-6, "erf({x})");
            assert!((erf(-x) + want).abs() < 1e-6, "erf(-{x})");
        }
    }

    /// A small dot between pixels: the shares of its pixels add up to its
    /// area, and the pixels are whole.
    #[test]
    fn small_dots_are_antialiased() {
        for ppp in [0.75, 1.0] {
            let dot = Rect::from_min_size(pos2(10.3, 20.9), Vec2::splat(1.5));
            let mut mesh = Mesh::default();
            cover(&mut mesh, dot, Color32::WHITE, ppp);
            let mut area = 0.0;
            for corners in mesh.vertices.chunks(4) {
                area += f32::from(corners[0].color.a()) / 255.0;
                for v in corners {
                    let px = v.pos.to_vec2() * ppp;
                    assert!((px - px.round()).length() < 1e-3, "{px:?}");
                }
            }
            let want = (1.5 * ppp).powi(2);
            assert!((area - want).abs() < 0.03, "{area} at {ppp}, not {want}");
        }
    }

    #[test]
    fn glow_is_a_centred_blurred_dot() {
        let vfd = &crate::assets::Manifest::embedded().objects["topbar"]
            .vfd
            .clone()
            .unwrap();
        let img = glow_image(vfd, 2);
        let n = img.width();
        assert_eq!(n, (glow_side(vfd) * 2.0) as usize);
        let alpha = |x: usize, y: usize| img.pixels[y * n + x].a();
        // Brightest at the centre, symmetric, fading out at the edges.
        let c = n / 2;
        let max = img.pixels.iter().map(|p| p.a()).max().unwrap();
        assert!(max > 0 && alpha(c, c) == max);
        assert_eq!(alpha(c - 3, c), alpha(n - 1 - (c - 3), c));
        assert_eq!(alpha(0, 0), 0);
    }
}
