//! What each kind of pedal does to the sound, in a small drawing: a wave, a
//! curve of tone or of time (`GLYPHS` in `tools/art/browser_mockup.py`).

use crate::catalog::Category;
use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, pos2, vec2};
use std::f32::consts::PI;

/// The size of a drawing.
const W: f32 = 30.0;
const H: f32 = 14.0;

type Line = Vec<Pos2>;

/// `f`: 0..1 across to -1..1 up.
fn curve(n: usize, f: impl Fn(f32) -> f32) -> Line {
    (0..=n)
        .map(|i| {
            let t = i as f32 / n as f32;
            pos2(W * t, H / 2.0 - f(t) * H / 2.0)
        })
        .collect()
}

fn bar(x: f32, height: f32) -> Line {
    let (middle, half) = (H / 2.0, height * H / 2.0);
    vec![pos2(x, middle + half), pos2(x, middle - half)]
}

fn sin(t: f32, turns: f32) -> f32 {
    (2.0 * PI * turns * t).sin()
}

/// A bump at `at`, `width` wide.
fn bump(t: f32, at: f32, width: f32) -> f32 {
    (-((t - at) / width).powi(2)).exp()
}

fn lines(category: Category) -> Vec<Line> {
    use Category::*;
    match category {
        Tuner => vec![
            vec![pos2(0.0, H), pos2(W, H)],
            vec![pos2(W / 2.0, H), pos2(W / 2.0, 0.0)],
            vec![pos2(6.0, H), pos2(6.0, 9.0)],
            vec![pos2(W - 6.0, H), pos2(W - 6.0, 9.0)],
        ],
        NoiseGate => vec![curve(90, |t| {
            if (0.25..0.75).contains(&t) {
                sin(t, 5.0)
            } else {
                0.0
            }
        })],
        Compressor => vec![vec![pos2(0.0, H), pos2(15.0, 4.0), pos2(W, 1.0)]],
        Equalizer => {
            let caps = [(3.0, 4.0), (11.0, 9.0), (19.0, 6.0), (27.0, 10.5)];
            let slider =
                |(x, y): (f32, f32)| [bar(x, 1.0), vec![pos2(x - 2.5, y), pos2(x + 2.5, y)]];
            caps.into_iter().flat_map(slider).collect()
        }
        Boost => vec![curve(60, |t| sin(t, 2.0) * (0.25 + 0.75 * t))],
        Overdrive => vec![curve(60, |t| (1.9 * sin(t, 2.0)).tanh())],
        Distortion => vec![curve(90, |t| (2.6 * sin(t, 2.0)).clamp(-0.9, 0.9))],
        Fuzz => vec![curve(160, |t| {
            let s = sin(t, 2.0);
            if s > 0.12 { 0.9 } else { -0.55 - 0.35 * s * s }
        })],
        Wah => vec![curve(60, |t| 1.9 * bump(t, 0.52, 0.13) - 0.9)],
        Filter => vec![curve(60, |t| {
            0.75 - 1.7 / (1.0 + (-(t - 0.66) * 18.0).exp())
        })],
        Octaver => vec![
            curve(60, |t| 0.9 * sin(t, 1.0)),
            curve(60, |t| 0.45 * sin(t, 2.0)),
        ],
        Transposer => vec![curve(90, |t| 0.9 * sin(t + 2.2 * t * t, 1.0))],
        Harmonizer => vec![
            curve(60, |t| 0.55 + 0.4 * sin(t, 2.0)),
            curve(60, |t| -0.55 + 0.4 * sin(t, 2.0)),
        ],
        Chorus => vec![
            curve(60, |t| 0.8 * sin(t, 1.5)),
            curve(60, |t| 0.8 * sin(t - 0.09, 1.5)),
        ],
        Phaser => vec![curve(90, |t| {
            0.8 - 1.7 * (bump(t, 0.3, 0.07) + bump(t, 0.7, 0.07))
        })],
        Flanger => vec![curve(120, |t| {
            1.9 * (PI * 4.0 * t).cos().abs().powf(0.6) - 0.95
        })],
        Tremolo => vec![curve(160, |t| sin(t, 9.0) * sin(t, 1.0).abs())],
        Vibrato => vec![curve(120, |t| {
            0.8 * (2.0 * PI * (4.0 * t + 0.35 * sin(t, 1.5))).sin()
        })],
        Delay => [
            (2.0, 1.0),
            (9.0, 0.68),
            (16.0, 0.44),
            (23.0, 0.27),
            (29.0, 0.15),
        ]
        .map(|(x, h)| bar(x, h))
        .into(),
        Reverb => [1.0, 0.55, 0.8, 0.62, 0.5, 0.52, 0.36, 0.3, 0.24, 0.16, 0.1]
            .into_iter()
            .enumerate()
            .map(|(i, h)| bar(1.0 + 2.8 * i as f32, h))
            .collect(),
    }
}

/// The drawing of `category`, its left edge's middle at `left`.
pub fn paint(painter: &Painter, category: Category, left: Pos2, color: Color32) {
    let by = left - pos2(0.0, H / 2.0);
    for line in lines(category) {
        let points = line.into_iter().map(|p| p + by).collect();
        painter.add(Shape::line(points, Stroke::new(1.5, color)));
    }
}

/// A pedal in outline: its box, its knob and its switch.
pub fn pedal(painter: &Painter, at: Pos2, color: Color32) {
    let line = Stroke::new(1.4, color);
    let edge = Rect::from_center_size(at, vec2(11.0, 16.0));
    painter.rect_stroke(edge, 2.0, line, StrokeKind::Middle);
    painter.circle_stroke(at - vec2(0.0, 3.0), 2.2, line);
    painter.circle_filled(at + vec2(0.0, 4.0), 1.3, color);
}

/// A star `r` large, filled or in outline.
pub fn star(painter: &Painter, at: Pos2, r: f32, full: bool, color: Color32) {
    let point = |i: usize| {
        let angle = PI * (i as f32 / 5.0 - 0.5);
        let r = if i.is_multiple_of(2) { r } else { r * 0.42 };
        at + r * vec2(angle.cos(), angle.sin())
    };
    let points: Vec<Pos2> = (0..10).map(point).collect();
    if full {
        // Concave: one triangle per point, round a five-sided middle.
        for tip in (0..10).step_by(2) {
            let around = [points[(tip + 9) % 10], points[tip], points[(tip + 1) % 10]];
            let triangle = Shape::convex_polygon(around.into(), color, Stroke::NONE);
            painter.add(triangle);
        }
        let middle = points.iter().skip(1).step_by(2).copied().collect();
        painter.add(Shape::convex_polygon(
            middle,
            color,
            Stroke::new(0.8, color),
        ));
    } else {
        painter.add(Shape::closed_line(points, Stroke::new(1.4, color)));
    }
}
