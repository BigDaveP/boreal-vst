//! The cabinet, and the microphone where the player puts it. The stand and
//! the cable follow it; the distances along its body are those of
//! `tools/art/cabinet.py`.

use super::{Scene, cables};
use crate::widgets::mic::{self, Mic};
use egui::{Color32, Id, Pos2, Rect, Stroke, Vec2, pos2, vec2};

/// The microphone: its images are centred on its tip.
pub const OBJECT: &str = "mic";
const SHADOW: &str = "mic_shadow";
/// From its tip to its clip, and to where its cable leaves.
const CLIP: Vec2 = vec2(42.9, 68.7);
const TAIL: Vec2 = vec2(84.3, 134.8);
/// The covered frame around the cloth.
const EDGE: f32 = 22.0;
/// The end of the stand's arm, under the window.
const FOOT: Pos2 = pos2(482.0, 900.0);

/// The cabinet's front on screen.
fn front(scene: &Scene) -> Rect {
    let cab = scene.object("cab_a");
    let size = scene.assets.image(&cab.object.image).map(|i| i.size);
    Rect::from_min_size(cab.at, size.unwrap_or_default())
}

/// How large the microphone is drawn: larger as it comes to the player.
fn zoom(distance: f32) -> f32 {
    1.0 + 0.28 * distance
}

/// Where the microphone's cable leaves it, on screen.
pub fn mic_tail(scene: &Scene) -> Pos2 {
    let distance = scene.bridge.normalized(mic::DISTANCE);
    mic::tip(scene.bridge, front(scene)) + TAIL * zoom(distance)
}

pub fn paint(scene: &Scene) {
    let front = front(scene);
    let cloth = front.shrink(EDGE);
    scene.object("cab_a").body();
    Mic {
        id: Id::unique("mic"),
        front,
        cloth,
        grab: Rect::from_min_max(pos2(-14.0, -14.0), pos2(92.0, 142.0)),
    }
    .show(scene.ui, scene.bridge);
}

/// The microphone, over the cabinet: its shadow on the cloth, its stand,
/// then itself. Its cable is drawn before it.
pub fn paint_mic(scene: &Scene) {
    let front = front(scene);
    let tip = mic::tip(scene.bridge, front);
    let distance = scene.bridge.normalized(mic::DISTANCE);
    let k = zoom(distance);

    // Farther from the cloth, the shadow is farther from it, and fainter.
    let shadow = tip + vec2(5.0, 9.0) + vec2(30.0, 40.0) * distance;
    let on_cab = scene.painter.with_clip_rect(front);
    let dark = Color32::from_white_alpha((190.0 - 90.0 * distance) as u8);
    scene
        .assets
        .paint_centred_with(&on_cab, SHADOW, shadow, k, dark);

    let clip = tip + CLIP * k;
    let foot = scene.origin + FOOT.to_vec2();
    let line = |by: Vec2, width: f32, color| {
        let ends = [clip + by, foot + by];
        scene.painter.line_segment(ends, Stroke::new(width, color));
    };
    for (width, alpha) in [(14.0, 18), (11.0, 30), (8.0, 48)] {
        line(vec2(6.0, 8.0), width, Color32::from_black_alpha(alpha));
    }
    line(Vec2::ZERO, 7.0, Color32::from_rgb(0x0b, 0x0c, 0x0d));
    line(vec2(-1.6, -0.6), 1.8, Color32::from_rgb(0x5e, 0x64, 0x6c));
    scene
        .assets
        .paint_centred_with(scene.painter, OBJECT, tip, k, Color32::WHITE);
}

/// The microphone's cable when it leaves by the bottom of the window.
pub fn cable_out(scene: &Scene) {
    let tail = mic_tail(scene);
    let end = scene.origin + vec2(500.0, 905.0);
    let curve = [
        tail,
        tail + vec2(16.0, 26.0),
        pos2(end.x, tail.y.max(end.y - 120.0)),
        end,
    ];
    cables::cable(scene.painter, &[curve], 5.5);
}
