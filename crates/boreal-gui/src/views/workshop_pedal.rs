//! A pedal of L'atelier seen from the front: a painted box with what its
//! maker printed on it, bare metal with strips of label while it is in
//! progress, or one of Boréal's drawings. As the website draws it
//! (`components/atelier/Front.tsx`).

use super::Scene;
use crate::app::PRINTED;
use crate::board::Guest;
use crate::widgets::{Knob, Switch, is_on};
use boreal_atelier::{Face, Made, Paint, RAW, Stroke as Mark};
use egui::text::{LayoutJob, TextFormat};
use egui::{Color32, FontFamily, FontId, Galley, Id, Pos2, Rect, Shape, Stroke, pos2, vec2};
use std::sync::Arc;

/// The frame of the drawings.
const W: f32 = 440.0;
/// A knob in it: its middle, then its radius.
type Spot = [f32; 3];
/// Where the knobs of a box go, by how many it has.
const SPOTS: [&[Spot]; 5] = [
    &[],
    &[[220.0, 176.0, 72.0]],
    &[[122.0, 170.0, 58.0], [318.0, 170.0, 58.0]],
    &[
        [118.0, 142.0, 50.0],
        [322.0, 142.0, 50.0],
        [220.0, 250.0, 38.0],
    ],
    &[
        [118.0, 126.0, 42.0],
        [322.0, 126.0, 42.0],
        [118.0, 268.0, 42.0],
        [322.0, 268.0, 42.0],
    ],
];
/// The picture of a knob goes past the knob, for its shadow.
const REACH: f32 = 1.284;
/// The lamp, then the footswitch.
const LAMP: Spot = [220.0, 566.0, 18.3];
const FOOT: [f32; 4] = [140.0, 592.0, 160.0, 160.0];
/// The top left corner of the maker's line.
const MARK: Pos2 = pos2(40.0, 330.0);

/// One of Boréal's drawings, as `tools/atelier/faces.py` of the website
/// measures them.
struct Drawn {
    knobs: &'static [(&'static str, Spot)],
    light: bool,
    lamp: Spot,
    switch: [f32; 4],
}

fn drawn(name: &str) -> Option<&'static Drawn> {
    static EMBER: Drawn = Drawn {
        knobs: &[
            ("drive", [112.0, 142.0, 50.0]),
            ("level", [328.0, 142.0, 50.0]),
            ("tone", [220.0, 222.0, 36.0]),
        ],
        light: false,
        lamp: [220.0, 92.0, 18.3],
        switch: [40.0, 436.0, 360.0, 316.0],
    };
    static ANVIL: Drawn = Drawn {
        knobs: &[
            ("level", [118.0, 132.0, 46.0]),
            ("gain", [322.0, 132.0, 46.0]),
            ("low", [118.0, 290.0, 46.0]),
            ("high", [322.0, 290.0, 46.0]),
        ],
        light: false,
        lamp: LAMP,
        switch: FOOT,
    };
    static BURR: Drawn = Drawn {
        knobs: &[
            ("fuzz", [122.0, 146.0, 58.0]),
            ("level", [318.0, 146.0, 58.0]),
            ("tone", [220.0, 278.0, 36.0]),
        ],
        light: true,
        lamp: LAMP,
        switch: FOOT,
    };
    static WHORL: Drawn = Drawn {
        knobs: &[
            ("rate", [220.0, 172.0, 72.0]),
            ("depth", [84.0, 372.0, 38.0]),
            ("feedback", [356.0, 372.0, 38.0]),
        ],
        light: false,
        lamp: LAMP,
        switch: FOOT,
    };
    static WAKE: Drawn = Drawn {
        knobs: &[
            ("rate", [55.0, 158.0, 34.0]),
            ("depth", [165.0, 158.0, 34.0]),
            ("regen", [275.0, 158.0, 34.0]),
            ("mix", [385.0, 158.0, 34.0]),
        ],
        light: true,
        lamp: [220.0, 236.0, 17.3],
        switch: [4.0, 272.0, 432.0, 500.0],
    };
    Some(match name {
        "ember" => &EMBER,
        "anvil" => &ANVIL,
        "burr" => &BURR,
        "whorl" => &WHORL,
        "wake" => &WAKE,
        _ => return None,
    })
}

/// The box of a face; a drawing this version does not have is bare metal.
fn case(face: &Face) -> Result<(&'static str, &'static Drawn), (&'static Paint, Option<&Mark>)> {
    match face {
        Face::Drawing(name) => match (boreal_atelier::parts::DRAWN_FACES)
            .iter()
            .find_map(|n| Some((*n, drawn(n).filter(|_| n == name)?)))
        {
            Some(found) => Ok(found),
            None => Err((&boreal_atelier::PAINTS[0], None)),
        },
        Face::Case { paint, mark } => Err((paint, mark.as_ref())),
    }
}

/// The knobs of the front of `made`, in the frame of the drawing. One that
/// a drawing has no room for is not shown.
fn spots(made: &Made) -> Vec<Option<Spot>> {
    let box_ = SPOTS[made.knobs.len().min(4)];
    let of = |(i, k): (usize, &boreal_atelier::Control)| match case(&made.face) {
        Ok((_, d)) => d.knobs.iter().find(|(id, _)| *id == k.id).map(|(_, s)| *s),
        Err(_) => box_.get(i).copied(),
    };
    made.knobs.iter().enumerate().map(of).collect()
}

/// How the pedal stands.
pub struct Stands<'a> {
    pub made: &'a Made,
    /// Each knob of the front, 0 to 10.
    pub values: Vec<f32>,
    pub on: bool,
}

impl<'a> Stands<'a> {
    /// As its parameters have it.
    pub fn seated(scene: &Scene, guest: &'a Guest) -> Self {
        let mut stands = Self::kept(guest);
        for (v, param) in stands.values.iter_mut().zip(guest.knob_params()) {
            *v = 10.0 * scene.bridge.normalized(param);
        }
        stands.on = is_on(scene.bridge.normalized(guest.switch_param()));
        stands
    }

    /// As the workshop keeps it, off.
    pub fn kept(guest: &'a Guest) -> Self {
        Self {
            made: &guest.made,
            values: (0..guest.made.knobs.len())
                .map(|i| guest.value(i) as f32)
                .collect(),
            on: false,
        }
    }
}

/// `text` in letters `size` high, `space` between them, in the box's face.
fn letters(scene: &Scene, text: &str, size: f32, space: f32, ink: Color32) -> Arc<Galley> {
    let format = TextFormat {
        font_id: FontId::new(size, FontFamily::Name(PRINTED.into())),
        extra_letter_spacing: space * size,
        color: ink,
        ..TextFormat::default()
    };
    let job = LayoutJob::single_section(text.to_owned(), format);
    scene.painter.layout_job(job)
}

/// `text` at most `size` high and `room` wide.
fn fit(scene: &Scene, text: &str, size: f32, room: f32, space: f32, ink: Color32) -> Arc<Galley> {
    let whole = letters(scene, text, size, space, ink);
    if whole.size().x <= room {
        return whole;
    }
    letters(scene, text, size * room / whole.size().x, space, ink)
}

/// `galley` centred on `x`, its letters standing on `y`.
fn print(scene: &Scene, at: Pos2, galley: Arc<Galley>) {
    let line = galley.rows.first();
    let foot = line.and_then(|r| Some(r.pos.y + r.glyphs.first()?.pos.y));
    let min = at - vec2(galley.size().x / 2.0, foot.unwrap_or(0.0));
    scene.painter.galley(min, galley, Color32::WHITE);
}

/// A strip of label around `at`.
fn tape(scene: &Scene, at: Pos2, galley: Arc<Galley>, size: f32) {
    let (p, one) = (scene.painter, size / 17.0);
    let strip = Rect::from_center_size(at, vec2(galley.size().x + size * 1.1, size * 1.62));
    p.rect_filled(
        strip.translate(vec2(0.0, 1.5 * one)),
        1.5 * one,
        Color32::from_black_alpha(102),
    );
    p.rect_filled(strip, 1.5 * one, Color32::from_rgb(0x17, 0x3a, 0x4d));
    let shine = Rect::from_min_size(strip.min, vec2(strip.width(), strip.height() * 0.16));
    p.rect_filled(shine, 1.5 * one, Color32::from_white_alpha(28));
    print(scene, at + vec2(0.0, size * 0.35), galley);
}

/// The front over `rect`, on screen; `zoom` is that of its shadow.
pub fn paint(scene: &Scene, stands: &Stands, rect: Rect) {
    let made = stands.made;
    let one = rect.width() / W;
    let at = |x: f32, y: f32| rect.min + vec2(x, y) * one;
    let art = &scene.assets.art;
    let white = Color32::WHITE;
    let min = rect.min - scene.origin.to_vec2();
    let shadow = scene.object_at("ember", min, rect.width() / crate::layout::PEDAL.x);
    shadow.shadow();
    let spots = spots(made);
    let (light, cap, lamp, picture) = match case(&made.face) {
        Ok((name, d)) => {
            art.paint(scene.painter, name, rect, white);
            (d.light, None, d.lamp, name)
        }
        Err((paint, mark)) => {
            let name = format!("case_{}", paint.image);
            art.paint(scene.painter, &name, rect, white);
            print_box(scene, made, paint, mark, &spots, rect);
            let cap = if paint.cream {
                "turn_cream"
            } else {
                "turn_black"
            };
            (!paint.cream, Some(cap), LAMP, "case")
        }
    };
    if stands.on {
        let [x, y, r] = lamp;
        let over = Rect::from_center_size(at(x, y), vec2(2.0 * r, 2.0 * r) * one);
        art.paint(scene.painter, &format!("{picture}_lamp"), over, white);
    }
    for (spot, v) in spots.iter().zip(&stands.values) {
        let Some([x, y, r]) = *spot else { continue };
        let (c, r) = (at(x, y), r * one);
        if let Some(cap) = cap {
            let over = Rect::from_center_size(c, vec2(2.0, 2.0) * r * REACH);
            art.paint(scene.painter, cap, over, white);
        }
        let ink = if light {
            Color32::from_rgb(0xf2, 0xf3, 0xf4)
        } else {
            Color32::from_rgb(0x16, 0x19, 0x1d)
        };
        let (sin, cos) = (-150.0 + 30.0 * v.clamp(0.0, 10.0)).to_radians().sin_cos();
        let way = vec2(sin, -cos) * r;
        let (tip, foot, wide) = (c + way * 0.84, c + way * 0.29, 0.22 * r);
        let p = scene.painter;
        p.line_segment([foot, tip], Stroke::new(wide, ink));
        if wide > 1.5 {
            p.circle_filled(tip, wide / 2.0, ink);
            p.circle_filled(foot, wide / 2.0, ink);
        }
    }
}

/// What the maker printed on the box.
fn print_box(
    scene: &Scene,
    made: &Made,
    paint: &Paint,
    mark: Option<&Mark>,
    spots: &[Option<Spot>],
    rect: Rect,
) {
    let one = rect.width() / W;
    let at = |x: f32, y: f32| rect.min + vec2(x, y) * one;
    let raw = paint.hex == RAW;
    let ink = match (raw, paint.cream) {
        (true, _) => Color32::from_rgb(0xf3, 0xf7, 0xf8),
        (_, true) => Color32::from_rgb(0xf4, 0xef, 0xe6),
        _ => Color32::from_rgb(0x14, 0x18, 0x1b),
    };
    // Letters too small to read are only noise.
    if 17.0 * one >= 3.0 {
        for (i, (k, spot)) in made.knobs.iter().zip(spots).enumerate() {
            let Some([x, y, r]) = *spot else { continue };
            // The third of three is between the two others.
            let room = if i == 2 && spots.len() == 3 {
                92.0
            } else {
                140.0
            };
            let (size, space) = if raw { (15.6, 0.1) } else { (17.0, 0.04) };
            let words = fit(scene, &k.label[0], size * one, room * one, space, ink);
            if raw {
                tape(scene, at(x, y - r - 26.0), words, size * one);
            } else {
                print(scene, at(x, y - r - 22.0), words);
            }
        }
    }
    let name = made.name.as_str();
    if raw {
        let words = fit(scene, name, 40.0 * one, 330.0 * one, 0.12, ink);
        tape(scene, at(220.0, 452.0), words, 40.0 * one);
        return;
    }
    if let Some(mark) = mark {
        paint_mark(scene, mark, at(MARK.x, MARK.y), one, ink);
    }
    let words = fit(scene, name, 80.0 * one, 372.0 * one, 0.02, ink);
    print(scene, at(220.0, 482.0), words);
    if 15.0 * one >= 3.0 {
        let kinds = boreal_atelier::parts::KINDS;
        let kind = kinds.iter().find(|(k, _)| *k == made.category);
        let kind = kind.map_or("", |(_, name)| name[1]).to_uppercase();
        print(
            scene,
            at(220.0, 518.0),
            letters(scene, &kind, 15.0 * one, 0.2, ink),
        );
    }
}

fn paint_mark(scene: &Scene, mark: &Mark, min: Pos2, one: f32, ink: Color32) {
    let stroke = Stroke::new(mark.width * one, ink);
    for line in &mark.lines {
        let points: Vec<Pos2> = line.iter().map(|[x, y]| min + vec2(*x, *y) * one).collect();
        for end in [points.first(), points.last()].into_iter().flatten() {
            scene.painter.circle_filled(*end, stroke.width / 2.0, ink);
        }
        scene.painter.add(Shape::line(points, stroke));
    }
}

/// The footswitch and the knobs of a pedal on its seat work, with those of
/// `rect`, on screen. Run it before [`paint`]. Returns the knob touched.
pub fn play(scene: &Scene, guest: &Guest, rect: Rect) -> Option<usize> {
    let one = rect.width() / W;
    let foot = match case(&guest.made.face) {
        Ok((_, d)) => d.switch,
        Err(_) => FOOT,
    };
    let [x, y, w, h] = foot.map(|v| v * one);
    let foot = Rect::from_min_size(rect.min + vec2(x, y), vec2(w, h));
    Switch {
        id: Id::unique(("workshop switch", guest.seat)),
        param: guest.switch_param(),
        rect: foot,
    }
    .show(scene.ui, scene.bridge);
    let mut held = None;
    let params = guest.knob_params();
    for (i, (spot, param)) in spots(&guest.made).iter().zip(params).enumerate() {
        let Some([x, y, r]) = *spot else { continue };
        let c = rect.min + vec2(x, y) * one;
        let id = Id::unique(("workshop knob", guest.seat, i));
        let rect = Rect::from_center_size(c, vec2(2.0, 2.0) * r * one);
        Knob { id, param, rect }.show(scene.ui, scene.bridge);
        let touched = scene.ui.ctx().read_response(id);
        if touched.is_some_and(|r| r.hovered() || r.dragged()) {
            held = Some(i);
        }
    }
    held
}

/// A ring around the knob `i`: it moves what is being looked at.
pub fn ring(scene: &Scene, made: &Made, i: usize, rect: Rect) {
    let one = rect.width() / W;
    if let Some(Some([x, y, r])) = spots(made).get(i) {
        let c = rect.min + vec2(*x, *y) * one;
        let line = Stroke::new(2.0, super::settings::EMBER_500);
        scene.painter.circle_stroke(c, r * one + 4.0, line);
    }
}
