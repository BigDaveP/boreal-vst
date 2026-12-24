//! The generated art: the manifest (where each layer and control sits) and
//! the PNGs compiled into the plugin, decoded into egui textures at 1x or 2x.

use crate::art::Art;
use egui::{
    Color32, ColorImage, Mesh, Painter, Pos2, Rect, Shape, TextureHandle, TextureOptions, Vec2,
    pos2,
};
use serde::{Deserialize, Deserializer};
use std::collections::{BTreeMap, HashMap};
use std::io::Cursor;
use std::sync::LazyLock;

/// Texture scale for a display: the 2x images as soon as one logical pixel
/// covers more than one physical pixel (125 % and up), else the 1x.
pub fn texture_scale_for(ppp: f32) -> u8 {
    if ppp <= 1.0 { 1 } else { 2 }
}

/// Filmstrip image for a normalized value: `round(v · 127)`.
pub fn frame_for(v: f32, frames: usize) -> usize {
    let last = frames.saturating_sub(1);
    if v.is_nan() {
        return 0;
    }
    ((v.clamp(0.0, 1.0) * last as f32).round() as usize).min(last)
}

/// Largest texture side used: egui's own limit until the backend reports
/// its own, and within what every GPU supports. Wider images are cut into
/// tiles and filmstrips are laid out in a grid to stay under it.
const MAX_TEXTURE_SIDE: usize = 2048;

/// Columns of the grid a filmstrip is laid out in once decoded.
const FILMSTRIP_COLUMNS: usize = 16;

/// `assets/gen/manifest.json` (format in `tools/art/README.md`). Positions
/// are logical pixels at 100 %, relative to the window for an object and to
/// the object for everything in it.
#[derive(Debug, Clone, Deserialize)]
pub struct Manifest {
    pub scales: Vec<u8>,
    pub images: BTreeMap<String, ImageInfo>,
    pub filmstrips: BTreeMap<String, FilmstripInfo>,
    pub objects: BTreeMap<String, Object>,
}

/// Size of an image at 1x.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct ImageInfo {
    pub w: u32,
    pub h: u32,
}

/// A filmstrip: `frames` images of `cell` pixels (1x) stacked vertically.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct FilmstripInfo {
    pub cell: [u32; 2],
    pub frames: u32,
}

/// A layer of the window and what sits on it.
#[derive(Debug, Clone, Deserialize)]
pub struct Object {
    pub image: String,
    pub x: f32,
    pub y: f32,
    #[serde(default)]
    pub shadow: Option<Shadow>,
    #[serde(default)]
    pub knobs: Vec<Knob>,
    #[serde(default)]
    pub lamps: Vec<Lamp>,
    #[serde(default)]
    pub toggles: Vec<Toggle>,
    #[serde(default)]
    pub sliders: Vec<Slider>,
    #[serde(default)]
    pub hits: Vec<Hit>,
    #[serde(default)]
    pub needle: Option<NeedleSpec>,
    #[serde(default)]
    pub vfd: Option<Vfd>,
    /// The live tuner's segments, right of its note.
    #[serde(default)]
    pub strip: Option<Strip>,
    #[serde(default)]
    pub overlays: Vec<Overlay>,
    /// The tuner's modes printed on its scale, in order (`tn1_big`).
    #[serde(default)]
    pub modes: Vec<TunerModeLabel>,
    /// Images the view places itself (the settings panel's buttons, the
    /// segments of its ladder).
    #[serde(default)]
    pub sprites: Vec<String>,
    /// A pedal's side jacks, from its top.
    #[serde(default)]
    pub jacks: Option<Jacks>,
    /// The amp's input jack (`forge_a`, `rampart_a`, `regent_a`, `sovereign_a`).
    #[serde(default)]
    pub input: Option<[f32; 2]>,
}

/// Heights of a pedal's side jacks: its input on the left, its output on
/// the right, and the TN-1's second one.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct Jacks {
    #[serde(rename = "in")]
    pub input: f32,
    #[serde(rename = "out")]
    pub output: f32,
    #[serde(default)]
    pub bypass: Option<f32>,
}

impl Object {
    /// Top left corner in the window.
    pub fn origin(&self) -> Vec2 {
        Vec2::new(self.x, self.y)
    }
}

/// Drop shadow, drawn under the body at `(dx, dy)` from the object.
#[derive(Debug, Clone, Deserialize)]
pub struct Shadow {
    pub image: String,
    pub dx: f32,
    pub dy: f32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Knob {
    pub label: String,
    pub filmstrip: String,
    pub cx: f32,
    pub cy: f32,
}

/// A lamp: `on` or `off` centred on `(cx, cy)`; no `off` image means dark
/// is nothing at all.
#[derive(Debug, Clone, Deserialize)]
pub struct Lamp {
    pub name: String,
    pub on: String,
    pub off: Option<String>,
    pub cx: f32,
    pub cy: f32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Toggle {
    pub name: String,
    pub label: String,
    pub up: String,
    pub down: String,
    pub cx: f32,
    pub cy: f32,
}

/// A slider cap centred on `cx`, from `bottom` (0) to `top` (1).
#[derive(Debug, Clone, Deserialize)]
pub struct Slider {
    pub label: String,
    pub cap: String,
    pub cx: f32,
    pub bottom: f32,
    pub top: f32,
}

/// A clickable zone `[x, y, w, h]`.
#[derive(Debug, Clone, Deserialize)]
pub struct Hit {
    pub name: String,
    pub rect: [f32; 4],
    #[serde(default)]
    pub label: Option<String>,
}

/// A needle drawn live: from the pivot `(cx, cy)`, `length` long, at
/// `from_deg` for 0 and `to_deg` for 1 (0° up, clockwise), clipped to `clip`.
#[derive(Debug, Clone, Deserialize)]
pub struct NeedleSpec {
    pub cx: f32,
    pub cy: f32,
    pub length: f32,
    pub from_deg: f32,
    pub to_deg: f32,
    pub width: f32,
    #[serde(deserialize_with = "hex_color")]
    pub color: Color32,
    pub clip: [f32; 4],
}

/// The dot-matrix display: its window, the first character's top left dot,
/// dot size and spacing, character pitch, colour, opacity of unlit dots and
/// the glow's blur (standard deviation, px).
#[derive(Debug, Clone, Deserialize)]
pub struct Vfd {
    pub rect: [f32; 4],
    pub origin: [f32; 2],
    pub dot: f32,
    pub gap: f32,
    pub cell_w: f32,
    #[serde(deserialize_with = "hex_color")]
    pub color: Color32,
    pub dim: f32,
    pub glow_blur: f32,
}

/// A row of `count` segments of `w` × `h`, the first with its top left
/// corner at `(x, y)`, then one every `step`.
#[derive(Debug, Clone, Deserialize)]
pub struct Strip {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub step: f32,
    /// How many the image has room for. The view draws a fixed 15, centred
    /// on the note; its test `strip_fits_the_display` checks they agree.
    pub count: usize,
}

/// A mode printed on the tuner's scale, and the LED above it (−10 … +10).
#[derive(Debug, Clone, Deserialize)]
pub struct TunerModeLabel {
    pub label: String,
    pub led: i8,
}

/// An image laid over the live content.
#[derive(Debug, Clone, Deserialize)]
pub struct Overlay {
    pub image: String,
    pub x: f32,
    pub y: f32,
}

fn hex_color<'de, D: Deserializer<'de>>(d: D) -> Result<Color32, D::Error> {
    let s = String::deserialize(d)?;
    Color32::from_hex(&s).map_err(|_| serde::de::Error::custom(format!("bad colour {s:?}")))
}

impl Manifest {
    pub fn parse(json: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(json)
    }

    /// The manifest compiled into the plugin.
    pub fn embedded() -> &'static Manifest {
        static MANIFEST: LazyLock<Manifest> = LazyLock::new(|| {
            Manifest::parse(include_str!("../assets/gen/manifest.json"))
                .expect("assets/gen/manifest.json is checked by the tests")
        });
        &MANIFEST
    }

    /// Every image an object draws: body, shadow, knobs, lamps, toggles,
    /// slider caps, overlays and sprites.
    pub fn images_of<'a>(&'a self, object: &'a Object) -> impl Iterator<Item = &'a str> + 'a {
        let o = object;
        std::iter::once(o.image.as_str())
            .chain(o.shadow.iter().map(|s| s.image.as_str()))
            .chain(o.knobs.iter().map(|k| k.filmstrip.as_str()))
            .chain(
                o.lamps
                    .iter()
                    .flat_map(|l| std::iter::once(l.on.as_str()).chain(l.off.as_deref())),
            )
            .chain(
                o.toggles
                    .iter()
                    .flat_map(|t| [t.up.as_str(), t.down.as_str()]),
            )
            .chain(o.sliders.iter().map(|s| s.cap.as_str()))
            .chain(o.overlays.iter().map(|v| v.image.as_str()))
            .chain(o.sprites.iter().map(String::as_str))
    }
}

/// The PNGs compiled into the plugin, 1x and 2x: those of the scene and of
/// the views drawn over it (`views::all_objects`).
macro_rules! embedded {
    ($($name:literal),* $(,)?) => {
        &[$((
            $name,
            include_bytes!(concat!("../assets/gen/", $name, "@1x.png")).as_slice(),
            include_bytes!(concat!("../assets/gen/", $name, "@2x.png")).as_slice(),
        )),*]
    };
}

static EMBEDDED: &[(&str, &[u8], &[u8])] = embedded![
    "cab_a",
    "cal_marker",
    "chan_lamp_1_on",
    "chan_lamp_2_on",
    "chan_lamp_3_on",
    "chan_lamp_off",
    "clamp_body",
    "clamp_led_off",
    "clamp_led_on",
    "clamp_shadow",
    "ember_body",
    "ember_led_off",
    "ember_led_on",
    "ember_shadow",
    "floor",
    "forge_a",
    "forge_glow",
    "jack_nut",
    "jewel_ice_r7_2_off",
    "jewel_ice_r7_2_on",
    "jewel_r7_8_off",
    "jewel_r7_8_on",
    "knob_black_r15",
    "knob_chrome_r10_8",
    "knob_chrome_r14",
    "knob_chrome_r15",
    "knob_cream_r13_8",
    "knob_skirt_black_r11_59",
    "knob_skirt_black_r17_05",
    "knob_skirt_cream_r12_27",
    "knob_skirt_cream_r12_95",
    "knob_skirt_cream_r17_05",
    "knob_skirt_cream_r24_55",
    "ladder_amber",
    "ladder_green",
    "ladder_red",
    "latch_down",
    "latch_up",
    "live_tuner",
    "live_tuner_glare",
    "mic",
    "mic_shadow",
    "plug_front",
    "plug_l",
    "plug_r",
    "rampart_a",
    "rampart_lamp_off",
    "rampart_lead_on",
    "rampart_rhythm_on",
    "regent_a",
    "regent_bright_off",
    "regent_bright_on",
    "regent_deep_off",
    "regent_deep_on",
    "regent_shift_off",
    "regent_shift_on",
    "rime_body",
    "rime_led_off",
    "rime_led_on",
    "rime_shadow",
    "settings_panel",
    "settings_shadow",
    "settings_vfd_124",
    "settings_vfd_124_glare",
    "settings_vfd_96",
    "settings_vfd_96_glare",
    "slider_cap",
    "sovereign_a",
    "stage",
    "step_left",
    "step_right",
    "tn1_big",
    "tn1_big_check_on",
    "tn1_big_flat_arrow_on",
    "tn1_big_led_-10_on",
    "tn1_big_led_-1_on",
    "tn1_big_led_-2_on",
    "tn1_big_led_-3_on",
    "tn1_big_led_-4_on",
    "tn1_big_led_-5_on",
    "tn1_big_led_-6_on",
    "tn1_big_led_-7_on",
    "tn1_big_led_-8_on",
    "tn1_big_led_-9_on",
    "tn1_big_led_0_on",
    "tn1_big_led_10_on",
    "tn1_big_led_1_on",
    "tn1_big_led_2_on",
    "tn1_big_led_3_on",
    "tn1_big_led_4_on",
    "tn1_big_led_5_on",
    "tn1_big_led_6_on",
    "tn1_big_led_7_on",
    "tn1_big_led_8_on",
    "tn1_big_led_9_on",
    "tn1_big_plug_bypass_on",
    "tn1_big_plug_output_on",
    "tn1_big_seg_a_on",
    "tn1_big_seg_b_on",
    "tn1_big_seg_c_on",
    "tn1_big_seg_d_on",
    "tn1_big_seg_e_on",
    "tn1_big_seg_f_on",
    "tn1_big_seg_g_on",
    "tn1_big_shadow",
    "tn1_big_sharp_arrow_on",
    "tn1_big_sharp_on",
    "tn1_body",
    "tn1_check_on",
    "tn1_flat_arrow_on",
    "tn1_led_-10_on",
    "tn1_led_-1_on",
    "tn1_led_-2_on",
    "tn1_led_-3_on",
    "tn1_led_-4_on",
    "tn1_led_-5_on",
    "tn1_led_-6_on",
    "tn1_led_-7_on",
    "tn1_led_-8_on",
    "tn1_led_-9_on",
    "tn1_led_0_on",
    "tn1_led_10_on",
    "tn1_led_1_on",
    "tn1_led_2_on",
    "tn1_led_3_on",
    "tn1_led_4_on",
    "tn1_led_5_on",
    "tn1_led_6_on",
    "tn1_led_7_on",
    "tn1_led_8_on",
    "tn1_led_9_on",
    "tn1_seg_a_on",
    "tn1_seg_b_on",
    "tn1_seg_c_on",
    "tn1_seg_d_on",
    "tn1_seg_e_on",
    "tn1_seg_f_on",
    "tn1_seg_g_on",
    "tn1_shadow",
    "tn1_sharp_arrow_on",
    "tn1_sharp_on",
    "toggle_down",
    "toggle_small_down",
    "toggle_small_up",
    "toggle_up",
    "topbar",
    "vfd_glare",
    "vu_in",
    "vu_lip",
    "vu_out",
    "wake_body",
    "wake_led_off",
    "wake_led_on",
    "wake_shadow",
    "whorl_body",
    "whorl_led_off",
    "whorl_led_on",
    "whorl_shadow",
];

fn embedded_png(name: &str, scale: u8) -> Option<&'static [u8]> {
    EMBEDDED
        .iter()
        .find(|(n, ..)| *n == name)
        .map(|&(_, x1, x2)| if scale == 1 { x1 } else { x2 })
}

/// Decodes an 8-bit RGBA PNG.
fn decode(bytes: &[u8]) -> Result<ColorImage, String> {
    let mut reader = png::Decoder::new(Cursor::new(bytes))
        .read_info()
        .map_err(|e| e.to_string())?;
    let size = reader.output_buffer_size().ok_or("image too large")?;
    let mut buf = vec![0; size];
    let info = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
    if (info.color_type, info.bit_depth) != (png::ColorType::Rgba, png::BitDepth::Eight) {
        return Err(format!(
            "{:?} {:?}, not 8-bit RGBA",
            info.color_type, info.bit_depth
        ));
    }
    let size = [info.width as usize, info.height as usize];
    Ok(ColorImage::from_rgba_unmultiplied(
        size,
        &buf[..info.buffer_size()],
    ))
}

/// The `w × h` block of `src` at `(x, y)`, in pixels.
fn crop(src: &ColorImage, x: usize, y: usize, w: usize, h: usize) -> ColorImage {
    let mut pixels = Vec::with_capacity(w * h);
    for row in y..y + h {
        let start = row * src.width() + x;
        pixels.extend_from_slice(&src.pixels[start..start + w]);
    }
    ColorImage::new([w, h], pixels)
}

/// A static image, in tiles no wider or taller than [`MAX_TEXTURE_SIDE`].
pub struct Image {
    /// Logical size.
    pub size: Vec2,
    /// Each tile and where it sits in the image (logical pixels).
    tiles: Vec<(Rect, TextureHandle)>,
}

/// A filmstrip laid out in a grid of [`FILMSTRIP_COLUMNS`] columns.
pub struct Filmstrip {
    /// Logical size of one image.
    pub cell: Vec2,
    pub frames: usize,
    texture: TextureHandle,
}

/// The textures of the scene at one scale. They belong to the egui context
/// that loaded them: drop them when the window closes.
pub struct Assets {
    scale: u8,
    manifest: &'static Manifest,
    images: HashMap<String, Image>,
    filmstrips: HashMap<String, Filmstrip>,
    /// The glow of a lit dot, for each size of dot.
    vfd_glows: Vec<(f32, TextureHandle)>,
    /// The workshop's pictures.
    pub art: Art,
}

impl Assets {
    /// Decodes the images of the scene's objects and views
    /// (`views::all_objects`) at `scale` (1 or 2) and hands them to `ctx`.
    pub fn load(scale: u8, ctx: &egui::Context) -> Assets {
        let scale = scale.clamp(1, 2);
        let manifest = Manifest::embedded();
        let mut assets = Assets {
            scale,
            manifest,
            images: HashMap::new(),
            filmstrips: HashMap::new(),
            vfd_glows: Vec::new(),
            art: Art::default(),
        };
        for object in crate::views::all_objects() {
            let object = assets.object(object);
            for name in manifest.images_of(object) {
                assets.load_image(ctx, name);
            }
            if let Some(vfd) = &object.vfd
                && assets.vfd_glow(vfd).is_none()
            {
                let glow = crate::vfd::glow_image(vfd, scale);
                let glow = ctx.load_texture("vfd_glow", glow, TextureOptions::LINEAR);
                assets.vfd_glows.push((vfd.dot, glow));
            }
        }
        assets
    }

    fn load_image(&mut self, ctx: &egui::Context, name: &str) {
        if self.images.contains_key(name) || self.filmstrips.contains_key(name) {
            return;
        }
        let bytes = embedded_png(name, self.scale)
            .unwrap_or_else(|| panic!("{name}@{}x.png is not compiled in", self.scale));
        let png = decode(bytes).unwrap_or_else(|e| panic!("{name}@{}x.png: {e}", self.scale));
        let s = usize::from(self.scale);
        let options = TextureOptions::LINEAR;
        if let Some(info) = self.manifest.filmstrips.get(name) {
            let [cw, ch] = info.cell.map(|c| c as usize * s);
            let frames = info.frames as usize;
            let cols = FILMSTRIP_COLUMNS.min(frames);
            let rows = frames.div_ceil(cols);
            let mut grid = ColorImage::filled([cols * cw, rows * ch], Color32::TRANSPARENT);
            for k in 0..frames {
                let (gx, gy) = (k % cols * cw, k / cols * ch);
                for y in 0..ch {
                    let src = (k * ch + y) * cw;
                    let dst = (gy + y) * grid.width() + gx;
                    grid.pixels[dst..dst + cw].copy_from_slice(&png.pixels[src..src + cw]);
                }
            }
            let texture = ctx.load_texture(name, grid, options);
            let cell = Vec2::new(info.cell[0] as f32, info.cell[1] as f32);
            self.filmstrips.insert(
                name.to_owned(),
                Filmstrip {
                    cell,
                    frames,
                    texture,
                },
            );
        } else {
            let (w, h) = (png.width(), png.height());
            // Tiles a whole number of logical pixels wide and tall.
            let side = |len: usize| {
                len.div_ceil(len.div_ceil(MAX_TEXTURE_SIDE))
                    .next_multiple_of(s)
            };
            let (tw, th) = (side(w), side(h));
            let mut tiles = Vec::new();
            for y in (0..h).step_by(th) {
                for x in (0..w).step_by(tw) {
                    let (cw, ch) = (tw.min(w - x), th.min(h - y));
                    let tile = ctx.load_texture(name, crop(&png, x, y, cw, ch), options);
                    let at = |v: usize| v as f32 / s as f32;
                    let rect = Rect::from_min_size(pos2(at(x), at(y)), Vec2::new(at(cw), at(ch)));
                    tiles.push((rect, tile));
                }
            }
            let size = Vec2::new(w as f32, h as f32) / s as f32;
            self.images.insert(name.to_owned(), Image { size, tiles });
        }
    }

    /// 1 or 2.
    pub fn scale(&self) -> u8 {
        self.scale
    }

    pub fn manifest(&self) -> &'static Manifest {
        self.manifest
    }

    /// An object of the manifest. The names are the scene's own, and the
    /// tests draw every one of them.
    pub fn object(&self, name: &str) -> &'static Object {
        self.manifest
            .objects
            .get(name)
            .unwrap_or_else(|| panic!("no object {name:?} in the manifest"))
    }

    pub fn image(&self, name: &str) -> Option<&Image> {
        self.images.get(name)
    }

    pub fn filmstrip(&self, name: &str) -> Option<&Filmstrip> {
        self.filmstrips.get(name)
    }

    /// The glow of the display `vfd`: one of its lit dots blurred, centred
    /// on the dot.
    pub fn vfd_glow(&self, vfd: &Vfd) -> Option<&TextureHandle> {
        let mut glows = self.vfd_glows.iter();
        glows.find(|(dot, _)| *dot == vfd.dot).map(|(_, glow)| glow)
    }

    /// Draws image `name` with its top left corner at `min` (screen
    /// position). An unknown image draws nothing.
    pub fn paint(&self, painter: &Painter, name: &str, min: Pos2) {
        let Some(image) = self.images.get(name) else {
            debug_assert!(false, "image {name:?} not loaded");
            return;
        };
        let full = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        for (rect, texture) in &image.tiles {
            painter.image(
                texture.id(),
                rect.translate(min.to_vec2()),
                full,
                Color32::WHITE,
            );
        }
    }

    /// Draws image `name` centred on `center`.
    pub fn paint_centred(&self, painter: &Painter, name: &str, center: Pos2) {
        if let Some(image) = self.images.get(name) {
            self.paint(painter, name, center - image.size / 2.0);
        } else {
            debug_assert!(false, "image {name:?} not loaded");
        }
    }

    /// Draws image `name` centred on `center`, `zoom` times its size,
    /// multiplied by `tint`.
    pub fn paint_centred_with(
        &self,
        painter: &Painter,
        name: &str,
        center: Pos2,
        zoom: f32,
        tint: Color32,
    ) {
        let Some(image) = self.images.get(name) else {
            debug_assert!(false, "image {name:?} not loaded");
            return;
        };
        let min = center - image.size * zoom / 2.0;
        let full = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        for (rect, texture) in &image.tiles {
            let tile = Rect::from_min_size(min + rect.min.to_vec2() * zoom, rect.size() * zoom);
            painter.image(texture.id(), tile, full, tint);
        }
    }

    /// Draws image `name` over `rect`, multiplied by `tint`: its four
    /// corners, `corner` wide, at their own size, its sides and middle
    /// stretched.
    pub fn paint_stretched(
        &self,
        painter: &Painter,
        name: &str,
        rect: Rect,
        corner: f32,
        tint: Color32,
    ) {
        let Some(image) = self.images.get(name) else {
            debug_assert!(false, "image {name:?} not loaded");
            return;
        };
        let [(_, texture)] = image.tiles.as_slice() else {
            debug_assert!(false, "image {name:?} is tiled");
            return;
        };
        let xs = [
            rect.left(),
            rect.left() + corner,
            rect.right() - corner,
            rect.right(),
        ];
        let ys = [
            rect.top(),
            rect.top() + corner,
            rect.bottom() - corner,
            rect.bottom(),
        ];
        let (u, v) = (corner / image.size.x, corner / image.size.y);
        let (us, vs) = ([0.0, u, 1.0 - u, 1.0], [0.0, v, 1.0 - v, 1.0]);
        let mut mesh = Mesh::with_texture(texture.id());
        for i in 0..3 {
            for j in 0..3 {
                mesh.add_rect_with_uv(
                    Rect::from_min_max(pos2(xs[i], ys[j]), pos2(xs[i + 1], ys[j + 1])),
                    Rect::from_min_max(pos2(us[i], vs[j]), pos2(us[i + 1], vs[j + 1])),
                    tint,
                );
            }
        }
        painter.add(Shape::mesh(mesh));
    }

    /// Draws the image of filmstrip `name` for value `v` centred on
    /// `center`, `zoom` times its size.
    pub fn paint_frame(&self, painter: &Painter, name: &str, center: Pos2, v: f32, zoom: f32) {
        let Some(strip) = self.filmstrips.get(name) else {
            debug_assert!(false, "filmstrip {name:?} not loaded");
            return;
        };
        let k = frame_for(v, strip.frames);
        let cols = FILMSTRIP_COLUMNS.min(strip.frames);
        let rows = strip.frames.div_ceil(cols);
        let uv_cell = Vec2::new(1.0 / cols as f32, 1.0 / rows as f32);
        let uv_min = pos2((k % cols) as f32 * uv_cell.x, (k / cols) as f32 * uv_cell.y);
        let uv = Rect::from_min_size(uv_min, uv_cell);
        let rect = Rect::from_center_size(center, strip.cell * zoom);
        painter.image(strip.texture.id(), rect, uv, Color32::WHITE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_scene_image_is_compiled_in() {
        let manifest = Manifest::embedded();
        for name in crate::views::all_objects() {
            let object = &manifest.objects[name];
            for image in manifest.images_of(object) {
                assert!(embedded_png(image, 1).is_some(), "{image} ({name})");
                assert!(embedded_png(image, 2).is_some(), "{image} ({name})");
            }
        }
        // Nothing compiled in that the window does not draw.
        for (name, ..) in EMBEDDED {
            let used = crate::views::all_objects()
                .any(|o| manifest.images_of(&manifest.objects[o]).any(|i| i == *name));
            assert!(used, "{name} is compiled in but not drawn");
        }
        // The big TN-1 included: body, shadow, its 32 lit sprites and its
        // two plugs.
        let big = &manifest.objects[crate::views::tuner::OBJECT];
        assert_eq!(big.lamps.len(), 34);
        assert_eq!(manifest.images_of(big).count(), 36);
    }

    /// The modes printed on the TN-1's scale, one per mode, each under its
    /// own LED.
    #[test]
    fn tuner_modes_are_read() {
        let manifest = Manifest::embedded();
        let modes = &manifest.objects[crate::views::tuner::OBJECT].modes;
        assert_eq!(modes.len(), crate::tuner_logic::TunerMode::ALL.len());
        assert!(modes.windows(2).all(|w| w[0].led < w[1].led));
        assert!(modes.iter().all(|m| (-10..=10).contains(&m.led)));
        let labels: Vec<&str> = modes.iter().map(|m| m.label.as_str()).collect();
        assert_eq!(labels[3], "BASS");
        assert_eq!(labels[10], "GUITAR");
        assert_eq!(labels[13], "CHROMATIC");
    }

    #[test]
    fn filmstrip_frames() {
        assert_eq!(frame_for(0.0, 128), 0);
        assert_eq!(frame_for(1.0, 128), 127);
        assert_eq!(frame_for(0.5, 128), 64);
        assert_eq!(frame_for(-1.0, 128), 0);
        assert_eq!(frame_for(2.0, 128), 127);
        assert_eq!(frame_for(f32::NAN, 128), 0);
    }

    #[test]
    fn wide_images_are_tiled_and_strips_gridded() {
        let ctx = egui::Context::default();
        let assets = Assets::load(2, &ctx);
        // floor@2x is 2400 px wide: two tiles of 1200 px, 600 logical each.
        let floor = assets.image("floor").unwrap();
        assert_eq!(floor.size, Vec2::new(1200.0, 374.0));
        let rects: Vec<Rect> = floor.tiles.iter().map(|(r, _)| *r).collect();
        assert_eq!(
            rects,
            [
                Rect::from_min_size(pos2(0.0, 0.0), Vec2::new(600.0, 374.0)),
                Rect::from_min_size(pos2(600.0, 0.0), Vec2::new(600.0, 374.0)),
            ]
        );
        for (_, t) in floor.tiles.iter() {
            assert!(t.size().iter().all(|&s| s <= MAX_TEXTURE_SIDE));
        }
        let strip = assets.filmstrip("knob_chrome_r15").unwrap();
        assert_eq!(strip.cell, Vec2::new(44.0, 44.0));
        assert_eq!(strip.texture.size(), [16 * 88, 8 * 88]);
    }
}
