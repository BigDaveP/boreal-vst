//! The two screens of the panel: the curve of a saturation, which the
//! player draws, and what a filter does to each frequency.

use super::super::Scene;
use super::super::browser::{click, font, text};
use super::super::settings::EMBER_500;
use super::ui::{self, SIGNAL, pick, screen, tile};
use crate::app::{BG_000, MEDIUM};
use crate::atelier::Open;
use boreal_atelier::parts::{self, CURVES, SHAPES};
use boreal_atelier::{Curve, Made, Work};
use egui::{
    Align2, Color32, CursorIcon, Id, Pos2, Rect, Sense, Shape, Stroke, WidgetInfo, accesskit::Role,
    pos2, vec2,
};
use serde_json::json;
use std::sync::LazyLock;

const GRID: Color32 = Color32::from_rgb(0x16, 0x30, 0x2a);
const AXIS: Color32 = Color32::from_rgb(0x27, 0x50, 0x3f);
const CLEAN: Color32 = Color32::from_rgb(0x3c, 0x5f, 0x55);
const UNITS: Color32 = Color32::from_rgb(0x8f, 0xb5, 0xa8);

/// A saturation by its name, and the heights of its curve.
type Named = (&'static str, [f64; Curve::POINTS]);

/// The curves that have a name, without a bias.
static NAMED: LazyLock<Vec<Named>> = LazyLock::new(|| {
    let of = |(name, _): &(&'static str, boreal_atelier::Both)| {
        let mut work = Work::empty();
        work.insert_part(0, "clip", &json!({ "curve": name }));
        let made = Made::read(work.pedal).ok()?;
        let alone = crate::atelier::at_rest(&made.heard(&[]));
        let at = |k| f64::from(alone.transfer(0, Curve::x(k) as f32));
        Some((*name, std::array::from_fn(at)))
    };
    CURVES.iter().filter_map(of).collect()
});

/// The curve `name` at `x`, one of the points of the pen.
fn named(name: &str, x: f64) -> f64 {
    let k = (x + Curve::REACH) / (2.0 * Curve::REACH) * (Curve::POINTS - 1) as f64;
    let curve = NAMED.iter().find(|(n, _)| *n == name);
    curve.map_or(0.0, |(_, y)| y[(k.round() as usize).min(y.len() - 1)])
}

/// The curve of the part `i`, `wide`; how high it is with its choices.
pub fn curve(
    scene: &Scene,
    open: &mut Open,
    i: usize,
    min: Pos2,
    wide: f32,
    now: f64,
    l: usize,
) -> f32 {
    const HIGH: f32 = 196.0;
    let rect = Rect::from_min_size(min, vec2(wide, HIGH));
    let part = open.work.circuit()[i].clone();
    let id = part.get("id").and_then(|v| v.as_str()).unwrap_or_default();
    let name = part.get("curve").and_then(|v| v.as_str()).unwrap_or("soft");
    let name = (part.get("points").is_none()).then_some(name);
    let drawn = Curve::read(&part, |x| named(name.unwrap_or("soft"), x));
    screen(scene, rect);
    let p = scene
        .painter
        .with_clip_rect(scene.painter.clip_rect().intersect(rect));
    let (reach, top) = (Curve::REACH, Curve::TOP);
    let spot = |x: f64, y: f64| {
        let across = ((x + reach) / (2.0 * reach)) as f32;
        pos2(
            rect.left() + across * wide,
            rect.center().y - (y / top) as f32 * HIGH / 2.0,
        )
    };
    let line = |a: Pos2, b: Pos2, width: f32, ink| p.line_segment([a, b], Stroke::new(width, ink));
    for x in [-2.0, -1.0, 1.0, 2.0] {
        line(spot(x, -top), spot(x, top), 1.0, GRID);
    }
    for y in [-1.0, 1.0] {
        line(spot(-reach, y), spot(reach, y), 1.0, GRID);
    }
    line(spot(0.0, -top), spot(0.0, top), 1.0, AXIS);
    line(spot(-reach, 0.0), spot(reach, 0.0), 1.0, AXIS);
    line(spot(-top, -top), spot(top, top), 1.5, CLEAN);
    let probe = open.probe();
    let heard = (0..=168)
        .map(|k| {
            let x = -reach + 2.0 * reach * f64::from(k) / 168.0;
            spot(x, f64::from(probe.transfer(i, x as f32)))
        })
        .collect();
    p.add(Shape::line(heard, Stroke::new(2.5, SIGNAL)));

    let r = (scene.ui)
        .interact(rect, Id::unique(("curve", id)), Sense::click_and_drag())
        .on_hover_cursor(CursorIcon::Crosshair);
    let mut next = None;
    let pressed = r.is_pointer_button_down_on() && scene.ui.input(|i| i.pointer.primary_down());
    match r.interact_pointer_pos().filter(|_| pressed) {
        Some(at) => {
            let to = [
                (f64::from((at.x - rect.left()) / wide) * 2.0 - 1.0) * reach,
                f64::from((rect.center().y - at.y) / (HIGH / 2.0)) * top,
            ];
            if open.pen != Some(to) {
                let mut curve = drawn;
                curve.stroke(open.pen.unwrap_or(to), to, open.alike);
                open.pen = Some(to);
                next = Some(curve);
            }
        }
        None => open.pen = None,
    }
    for k in 0..Curve::POINTS {
        let c = spot(Curve::x(k), drawn.0[k]);
        let key = Id::unique(("curve point", id, k));
        let r = scene.ui.interact(
            Rect::from_center_size(c, vec2(10.0, 10.0)),
            key,
            Sense::focusable_noninteractive(),
        );
        let label = [
            format!("Point {} de la courbe", k + 1),
            format!("Point {} of the curve", k + 1),
        ];
        r.widget_info(|| WidgetInfo::slider(true, drawn.0[k], &label[l]));
        p.circle_filled(c, 4.0, Color32::from_rgb(0x0a, 0x17, 0x14));
        let ink = if r.has_focus() { EMBER_500 } else { SIGNAL };
        p.circle_stroke(c, 4.0, Stroke::new(1.5, ink));
        if r.has_focus() {
            ui::keep_arrows(scene.ui, key);
            let by = 0.05 * ui::arrows(scene.ui);
            if by != 0.0 {
                let mut curve = drawn;
                let to = [Curve::x(k), drawn.0[k] + by];
                curve.stroke(to, to, open.alike);
                next = Some(curve);
            }
        }
    }
    if let Some(curve) = next {
        open.put(&format!("{id} points"), now, |w| w.set_points(i, &curve));
    }

    let mut y = rect.bottom() + 10.0;
    for (k, (curve, label)) in CURVES.iter().enumerate() {
        let tile = tile(pos2(min.x, y), wide, 3, k, 52.0, 6.0);
        let on = name == Some(*curve);
        let key = Id::unique(("named curve", *curve));
        if pick(scene, key, tile, label[l], on, |scene, ink| {
            let c = pos2(tile.center().x, tile.top() + 18.0);
            let points = (0..Curve::POINTS).map(|k| {
                let x = Curve::x(k);
                c + vec2(
                    (x / reach) as f32 * 20.0,
                    -(named(curve, x) / top) as f32 * 12.0,
                )
            });
            let line = Shape::line(points.collect(), Stroke::new(2.0, ink));
            scene.painter.add(line);
            let at = pos2(tile.center().x, tile.bottom() - 6.0);
            text(
                scene,
                at,
                Align2::CENTER_BOTTOM,
                label[l],
                13.0,
                MEDIUM,
                ink,
            );
        }) {
            open.put(&format!("{id} curve"), now, |w| w.set_curve(i, curve));
        }
    }
    y += 2.0 * 58.0 + 2.0;
    let label = [
        "Dessiner le haut et le bas pareils",
        "Draw the top and the bottom alike",
    ][l];
    let row = Rect::from_min_size(pos2(min.x, y), vec2(wide, 28.0));
    let on = open.alike;
    let r = click(scene, row, Id::unique("alike"), || {
        WidgetInfo::selected(Role::CheckBox, true, on, label)
    });
    tick(scene, row.left_center() + vec2(9.0, 0.0), on);
    let at = row.left_center() + vec2(28.0, 0.0);
    let ink = if r.hovered() {
        super::super::browser::INK_100
    } else {
        super::super::browser::INK_200
    };
    text(scene, at, Align2::LEFT_CENTER, label, 14.0, MEDIUM, ink);
    if r.clicked() {
        open.alike = !on;
    }
    y + 28.0 - min.y
}

/// A box to tick.
fn tick(scene: &Scene, c: Pos2, on: bool) {
    let p = scene.painter;
    let rect = Rect::from_center_size(c, vec2(18.0, 18.0));
    p.rect_filled(rect, 4.0, if on { EMBER_500 } else { BG_000 });
    if on {
        let points = [vec2(-4.5, 0.0), vec2(-1.2, 3.4), vec2(4.6, -3.6)].map(|d| c + d);
        let ink = Color32::from_rgb(0x1a, 0x0d, 0x02);
        p.add(Shape::line(points.into(), Stroke::new(2.0, ink)));
    } else {
        let edge = Stroke::new(1.0, super::super::browser::LINE_CONTROL);
        p.rect_stroke(rect, 4.0, edge, egui::StrokeKind::Inside);
    }
}

const LOW: f64 = 20.0;
const HIGH_HZ: f64 = 20_000.0;
/// From the middle of the screen to its edge.
const DB: f64 = 27.0;

/// The shapes of a filter, in a frame of 28 by 20.
fn icon(shape: &str) -> &'static [(f32, f32)] {
    match shape {
        "highpass" => &[
            (2.0, 16.0),
            (6.0, 14.0),
            (9.0, 8.0),
            (13.0, 6.0),
            (26.0, 6.0),
        ],
        "lowpass" => &[
            (2.0, 6.0),
            (15.0, 6.0),
            (19.0, 8.0),
            (22.0, 14.0),
            (26.0, 16.0),
        ],
        "peak" => &[
            (2.0, 13.0),
            (7.0, 13.0),
            (10.0, 10.0),
            (12.0, 5.5),
            (14.0, 4.0),
            (16.0, 5.5),
            (18.0, 10.0),
            (21.0, 13.0),
            (26.0, 13.0),
        ],
        "lowshelf" => &[
            (2.0, 5.0),
            (8.0, 5.0),
            (12.0, 7.0),
            (14.0, 11.0),
            (18.0, 13.0),
            (26.0, 13.0),
        ],
        "highshelf" => &[
            (2.0, 13.0),
            (10.0, 13.0),
            (14.0, 11.0),
            (16.0, 7.0),
            (20.0, 5.0),
            (26.0, 5.0),
        ],
        "bandpass" => &[
            (2.0, 17.0),
            (7.0, 15.0),
            (11.0, 7.5),
            (14.0, 5.0),
            (17.0, 7.5),
            (21.0, 15.0),
            (26.0, 17.0),
        ],
        _ => &[
            (2.0, 5.0),
            (7.0, 5.0),
            (11.0, 7.5),
            (14.0, 16.0),
            (17.0, 7.5),
            (21.0, 5.0),
            (26.0, 5.0),
        ],
    }
}

/// What the filter `i` does, `wide`; how high it is with its shapes.
pub fn response(
    scene: &Scene,
    open: &mut Open,
    i: usize,
    min: Pos2,
    wide: f32,
    now: f64,
    l: usize,
) -> f32 {
    const TALL: f32 = 172.0;
    let rect = Rect::from_min_size(min, vec2(wide, TALL));
    let part = open.work.circuit()[i].clone();
    let id = part.get("id").and_then(|v| v.as_str()).unwrap_or_default();
    let shape = parts::shape(&part);
    let strong = parts::has_strength(shape);
    let hz = open.work.at(i, "freq", 1000.0).clamp(LOW, HIGH_HZ);
    let octaves = (HIGH_HZ / LOW).ln();
    screen(scene, rect);
    let p = scene
        .painter
        .with_clip_rect(scene.painter.clip_rect().intersect(rect));
    let x = |hz: f64| rect.left() + wide * ((hz / LOW).ln() / octaves) as f32;
    let y = |db: f64| rect.center().y - (db.clamp(-DB - 3.0, DB) / DB) as f32 * TALL / 2.0;
    for hz in [100.0, 1000.0, 10_000.0] {
        p.vline(x(hz), rect.y_range(), Stroke::new(1.0, GRID));
    }
    for db in [-12.0, 12.0] {
        p.hline(rect.x_range(), y(db), Stroke::new(1.0, GRID));
    }
    p.hline(rect.x_range(), y(0.0), Stroke::new(1.0, AXIS));
    let probe = open.probe();
    let heard: Vec<Pos2> = (0..=168)
        .map(|k| {
            let hz = LOW * (HIGH_HZ / LOW).powf(f64::from(k) / 168.0);
            pos2(x(hz), y(f64::from(probe.response_db(i, hz as f32))))
        })
        .collect();
    let there = f64::from(probe.response_db(i, hz as f32));
    let db = if strong {
        open.work.at(i, "db", 0.0)
    } else {
        there
    };
    let mut area = egui::epaint::Mesh::default();
    let fill = Color32::from_rgba_unmultiplied(0x5f, 0xf2, 0xc6, 31);
    for at in &heard {
        area.colored_vertex(*at, fill);
        area.colored_vertex(pos2(at.x, y(0.0)), fill);
    }
    for k in 0..heard.len() as u32 - 1 {
        area.add_triangle(2 * k, 2 * k + 1, 2 * k + 2);
        area.add_triangle(2 * k + 1, 2 * k + 2, 2 * k + 3);
    }
    p.add(Shape::mesh(area));
    p.add(Shape::line(heard, Stroke::new(2.5, SIGNAL)));
    let c = pos2(x(hz), y(db));
    p.circle_filled(c, 8.0, Color32::from_rgb(0x0a, 0x17, 0x14));
    p.circle_filled(c, 6.0, SIGNAL);
    for (hz, name) in [(100.0, "100 Hz"), (1000.0, "1 kHz"), (10_000.0, "10 kHz")] {
        let last = hz == 10_000.0;
        let at = pos2(x(hz) + if last { -5.0 } else { 5.0 }, rect.bottom() - 4.0);
        let side = if last {
            Align2::RIGHT_BOTTOM
        } else {
            Align2::LEFT_BOTTOM
        };
        p.text(at, side, name, font(12.0, MEDIUM), UNITS);
    }

    // Its sliders are for the keyboard.
    let r = (scene.ui)
        .interact(rect, Id::unique(("response", id)), Sense::drag())
        .on_hover_cursor(CursorIcon::Crosshair);
    let pressed = r.is_pointer_button_down_on() && scene.ui.input(|i| i.pointer.primary_down());
    let still = scene
        .ui
        .input(|i| i.pointer.delta() == egui::Vec2::ZERO && !i.pointer.primary_pressed());
    if let Some(at) = r.interact_pointer_pos().filter(|_| pressed && !still) {
        let t = f64::from((at.x - rect.left()) / wide).clamp(0.0, 1.0);
        let to = LOW * (HIGH_HZ / LOW).powf(t);
        let up = f64::from((rect.center().y - at.y) / (TALL / 2.0)) * DB;
        let all = parts::part(&part).params;
        open.put(&format!("{id} point"), now, |w| {
            for q in all {
                match q.key {
                    "freq" => w.slide(i, q, "freq", to),
                    "db" if strong => w.slide(i, q, "db", up),
                    _ => {}
                }
            }
        });
    }

    let y = rect.bottom() + 10.0;
    for (k, (one, label)) in SHAPES.iter().enumerate() {
        let tile = tile(pos2(min.x, y), wide, 7, k, 36.0, 4.0);
        let key = Id::unique(("shape", *one));
        if pick(scene, key, tile, label[l], *one == shape, |scene, ink| {
            let min = tile.center() - vec2(14.0, 10.0);
            ui::draw(scene, min, 1.0, &[icon(one)], Stroke::new(1.9, ink));
        }) {
            open.put(&format!("{id} shape"), now, |w| w.set_shape(i, one));
        }
    }
    y + 36.0 - min.y
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The curves of the choices are those that the engine plays.
    #[test]
    fn every_name_has_its_curve() {
        assert_eq!(NAMED.len(), CURVES.len());
        for (name, _) in CURVES {
            let curve = NAMED.iter().find(|(n, _)| *n == name).unwrap().1;
            assert!(curve[8].abs() < 1e-3, "{name} at rest");
            assert!(curve.iter().any(|y| y.abs() > 0.3), "{name}");
        }
        assert!(named("hard", 3.0) > named("hard", 0.4));
    }
}
