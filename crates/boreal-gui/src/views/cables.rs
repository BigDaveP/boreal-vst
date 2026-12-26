//! The cables, drawn from one jack to the next wherever the pedals stand:
//! a soft shadow, a dark jacket and a long highlight, as `gear2.cable` in
//! `tools/art`. The plugs are the art's (object [`OBJECT`]).

use super::{Scene, cab};
use crate::assets::Jacks;
use crate::board::Part;
use crate::layout::{Floor, Line, Spot};
use crate::widgets::{is_on, model};
use egui::epaint::CubicBezierShape;
use egui::{Color32, Painter, Pos2, Rect, Stroke, Vec2, pos2, vec2};
use std::sync::atomic::Ordering;

/// The plugs and the bare jack; its own image is the plug seen end-on, in
/// the amp's front.
pub const OBJECT: &str = "patch";
/// Parameter: the pedals after the amp are in its effects loop.
pub const LOOP: &str = "a_fx_loop";
const PLUG_LEFT: &str = "plug_l";
const PLUG_RIGHT: &str = "plug_r";
const NUT: &str = "jack_nut";

/// From a pedal's jack to where the cable leaves its plug: outwards, down.
const EXIT: Vec2 = vec2(19.5, 30.0);
/// How far a cable hangs between two pedals.
const DEPTH: f32 = 87.0;
const WIDTH: f32 = 9.75;
/// The jacks of a pedal this version does not have.
const PLAIN: Jacks = Jacks {
    input: 103.0,
    output: 103.0,
    bypass: None,
};

type Curve = [Pos2; 4];

fn stroke(painter: &Painter, curves: &[Curve], by: Vec2, width: f32, color: Color32) {
    for points in curves {
        painter.add(CubicBezierShape::from_points_stroke(
            points.map(|p| p + by),
            false,
            Color32::TRANSPARENT,
            Stroke::new(width, color),
        ));
    }
}

/// A cable `width` wide along `curves`, end to end.
pub fn cable(painter: &Painter, curves: &[Curve], width: f32) {
    let k = width / WIDTH;
    // The shadow: wider and fainter towards its edge.
    for (grow, alpha) in [(9.0, 14), (6.0, 24), (3.0, 34), (0.0, 44)] {
        let shadow = Color32::from_black_alpha(alpha);
        stroke(
            painter,
            curves,
            vec2(4.5, 9.0) * k,
            width + grow * k,
            shadow,
        );
    }
    let jacket = Color32::from_rgb(0x0c, 0x0d, 0x0f);
    stroke(painter, curves, Vec2::ZERO, width, jacket);
    let shine = Color32::from_rgb(0x3f, 0x44, 0x4b);
    stroke(painter, curves, vec2(-1.2, -2.1) * k, width * 0.35, shine);
    let glint = Color32::from_rgba_unmultiplied(0x9a, 0xa1, 0xaa, 0x59);
    stroke(painter, curves, vec2(-1.8, -3.0) * k, 1.2 * k, glint);
}

/// A cable that hangs from `a` to `b`.
fn hang(a: Pos2, b: Pos2, depth: f32) -> Curve {
    let low = a.y.max(b.y) + depth;
    [a, pos2(a.x, low), pos2(b.x, low), b]
}

fn jacks(scene: &Scene, spot: &Spot) -> Jacks {
    let object = scene
        .pedal(&spot.pedal)
        .map(|e| scene.assets.object(e.object));
    object.and_then(|o| o.jacks).unwrap_or(PLAIN)
}

/// A pedal's input jack, then the output its cable leaves from.
fn ends(scene: &Scene, spot: &Spot, zoom: f32, bypass: bool) -> [Pos2; 2] {
    let j = jacks(scene, spot);
    let out = j.bypass.filter(|_| bypass).unwrap_or(j.output);
    let (r, o) = (spot.rect, scene.origin.to_vec2());
    [
        pos2(r.left(), r.top() + j.input * zoom) + o,
        pos2(r.right(), r.top() + out * zoom) + o,
    ]
}

fn into(input: Pos2, zoom: f32) -> Pos2 {
    input + vec2(-EXIT.x, EXIT.y) * zoom
}

fn out_of(output: Pos2, zoom: f32) -> Pos2 {
    output + EXIT * zoom
}

/// What runs on the floor, under the pedals: the guitar's cable and those
/// between two pedals of a part.
pub fn on_floor(scene: &Scene, spots: &[Spot], zoom: f32, bypass: bool) {
    let width = WIDTH * zoom;
    if let Some(first) = spots.first() {
        let to = into(ends(scene, first, zoom, bypass)[0], zoom);
        let from = pos2(scene.origin.x - 30.0, to.y + 60.0 * zoom);
        let curve = [
            to,
            to + vec2(0.0, 120.0 * zoom),
            to + vec2(-90.0, 90.0) * zoom,
            from,
        ];
        cable(scene.painter, &[curve], width);
    }
    for pair in spots.windows(2) {
        if pair[0].place.part == pair[1].place.part {
            let a = out_of(ends(scene, &pair[0], zoom, bypass)[1], zoom);
            let b = into(ends(scene, &pair[1], zoom, bypass)[0], zoom);
            cable(scene.painter, &[hang(a, b, DEPTH * zoom)], width);
        }
    }
}

/// The plugs, over the pedals' sides.
pub fn plugs(scene: &Scene, spots: &[Spot], zoom: f32, bypass: bool) {
    let sprite = |name: &str, at: Pos2| {
        let white = Color32::WHITE;
        scene
            .assets
            .paint_centred_with(scene.painter, name, at, zoom, white);
    };
    for spot in spots {
        let [input, output] = ends(scene, spot, zoom, bypass);
        let j = jacks(scene, spot);
        if let Some(second) = j.bypass {
            for y in [j.output, second] {
                let at = spot.rect.right_top() + vec2(4.5, y) * zoom;
                sprite(NUT, at + scene.origin.to_vec2());
            }
        }
        sprite(PLUG_LEFT, input);
        sprite(PLUG_RIGHT, output);
    }
}

/// Whether the pedals after the amp are in its effects loop, or on the
/// microphone's cable.
fn in_loop(scene: &Scene) -> bool {
    is_on(scene.bridge.normalized(LOOP))
}

/// What runs behind the cabinet and the head: from one to the other, and
/// the effects loop, out of the back of the head, through the pedals after
/// the amp and back in.
pub fn behind(scene: &Scene, floor: &Floor) {
    let o = scene.origin;
    let speaker = [
        o + vec2(560.0, 780.0),
        o + vec2(520.0, 822.0),
        o + vec2(470.0, 800.0),
        o + vec2(440.0, 760.0),
    ];
    cable(scene.painter, &[speaker], 7.5);
    if !in_loop(scene) {
        return;
    }
    let Some([to, from]) = after(scene, floor) else {
        return;
    };
    let width = WIDTH * floor.zoom.max(0.75);
    let (send, ret) = (o + vec2(704.0, 646.0), o + vec2(1010.0, 646.0));
    let up = vec2(0.0, 160.0);
    if floor.two_rows {
        let low = o + vec2(560.0, 452.0);
        let out = [send, send - vec2(0.0, 130.0), low + vec2(100.0, 0.0), low];
        let [along, turn] = under_the_row(low, to);
        cable(scene.painter, &[out, along, turn], width);
    } else {
        cable(scene.painter, &[[send, send - up, to + up, to]], width);
    }
    cable(scene.painter, &[[from, from + up, ret - up, ret]], width);
}

/// From `low` to the left under the second row of pedals, then up to `to`,
/// beside its first one.
fn under_the_row(low: Pos2, to: Pos2) -> [Curve; 2] {
    let corner = pos2(to.x + 80.0, to.y + 112.0);
    let flat = vec2(60.0, 0.0);
    [
        [low, low - flat, corner + flat, corner],
        [corner, corner - flat, to + vec2(0.0, 80.0), to],
    ]
}

/// The cable ends of the pedals after the amp: into the first, out of the
/// last. `None` without any.
fn after(scene: &Scene, floor: &Floor) -> Option<[Pos2; 2]> {
    let bypass = scene.shared.tuner_bypass.load(Ordering::Relaxed);
    let mut spots = floor.spots.iter().filter(|s| s.place.part == Part::After);
    let first = spots.next()?;
    let last = spots.next_back().unwrap_or(first);
    let zoom = floor.zoom;
    Some([
        into(ends(scene, first, zoom, bypass)[0], zoom),
        out_of(ends(scene, last, zoom, bypass)[1], zoom),
    ])
}

/// What hangs over the stage: from the last pedal before the amp into its
/// input, and the microphone's cable: out, or through the pedals after the
/// amp when they are not in its loop.
pub fn over_stage(scene: &Scene, floor: &Floor, bypass: bool) {
    let zoom = floor.zoom;
    let width = WIDTH * zoom.max(0.75);
    let o = scene.origin.to_vec2();
    let after = after(scene, floor);
    let amp = scene.object(model::object(scene.bridge));
    let (jack, second) = amp.input();
    // Beside the head, on the way down to its input.
    let turn = pos2(o.x + 1190.0, jack.y - 130.0);
    let (down, into) = if second {
        // Under the first input, which stays free.
        (190.0, vec2(40.0, 60.0))
    } else {
        (125.0, vec2(44.0, 0.0))
    };
    let arrive = [turn, turn + vec2(2.0, down), jack + into, jack];
    let before = |s: &&Spot| s.place.part == Part::Before;
    if let Some(last) = floor.spots.iter().rfind(before) {
        let from = out_of(ends(scene, last, zoom, bypass)[1], zoom);
        if floor.two_rows {
            // Down the right side, clear of the second row.
            let side = pos2(o.x + 1186.0, from.y + 80.0);
            let down = vec2(0.0, 60.0);
            let first = [from, from + down * zoom, side - down, side];
            let second = [side, side + down, turn - down, turn];
            cable(scene.painter, &[first, second, arrive], width);
        } else {
            // Down off the pedals, over the head, then beside it.
            let reach = (turn.x - from.x).max(0.0);
            let over = pos2(from.x + 0.55 * reach, o.y + 548.0);
            let lean = vec2(0.3 * reach, 0.0);
            let down = [
                from,
                pos2(from.x, (from.y + 230.0).min(over.y)),
                over - lean,
                over,
            ];
            let drop = vec2(0.0, 110.0);
            cable(
                scene.painter,
                &[down, [over, over + lean, turn - drop, turn], arrive],
                width,
            );
        }
    }
    let patch = scene.object(OBJECT);
    scene
        .assets
        .paint_centred(scene.painter, &patch.object.image, jack);

    let Some([to, from]) = after.filter(|_| !in_loop(scene)) else {
        cab::cable_out(scene);
        return;
    };
    // From the microphone, up between the cabinet and the head.
    let tail = cab::mic_tail(scene);
    let up = pos2(o.x + 486.0, o.y + 560.0);
    let rise = vec2(0.0, 70.0);
    let leave = [tail, tail + vec2(24.0, 40.0), up + rise * 1.6, up];
    if floor.two_rows {
        let low = scene.origin + vec2(400.0, 436.0);
        let over = [up, up - rise, low + vec2(80.0, 0.0), low];
        let [along, turn] = under_the_row(low, to);
        cable(scene.painter, &[leave, over, along, turn], width);
    } else {
        let enter = [up, up - rise * 1.8, to + vec2(0.0, 170.0 * zoom), to];
        cable(scene.painter, &[leave, enter], width);
    }

    let end = pos2(o.x + 1230.0, from.y + 30.0 * zoom);
    let curve = [
        from,
        from + vec2(0.0, 100.0 * zoom),
        end + vec2(-90.0, 50.0 * zoom),
        end,
    ];
    cable(scene.painter, &[curve], width);
}

/// The browser's line: the cables behind the pedals and the amp.
pub fn on_line(scene: &Scene, line: &Line, bypass: bool) {
    let (zoom, o) = (line.zoom, scene.origin.to_vec2());
    let mut stops: Vec<[Pos2; 2]> = Vec::new();
    let under = |r: Rect| [r.left_center(), r.right_center()].map(|p| p + o);
    let mut amp = Some(under(line.amp));
    for spot in &line.spots {
        if spot.rect.left() > line.amp.left() {
            stops.extend(amp.take());
        }
        stops.push(ends(scene, spot, zoom, bypass));
    }
    stops.extend(amp);
    let width = 4.0;
    let hidden = vec2(8.0, 0.0);
    for pair in stops.windows(2) {
        let (a, b) = (pair[0][1], pair[1][0]);
        let mut curve = hang(a, b, 34.0);
        curve[0] -= hidden;
        curve[3] += hidden;
        cable(scene.painter, &[curve], width);
    }
    if let (Some(first), Some(last)) = (stops.first(), stops.last()) {
        for (from, x, out) in [(first[0], o.x - 10.0, -1.0), (last[1], o.x + 1210.0, 1.0)] {
            let end = pos2(x, from.y + 26.0);
            let curve = [
                from - hidden * out,
                from + vec2(60.0 * out, 26.0),
                end - vec2(60.0 * out, 0.0),
                end,
            ];
            cable(scene.painter, &[curve], width);
        }
    }
}
