//! The live tuner in the top bar: the note being played and how far off it
//! is, whether the TN-1 is open or not. Its box, dots and segments come
//! from the manifest ([`OBJECT`]).

use super::{Placed, Scene};
use crate::i18n::VFD_NO_NOTE;
use crate::tuner_logic::TunerReading;
use egui::{Color32, Rect, epaint::RectShape, vec2};
use std::sync::atomic::Ordering;

/// Its object in the manifest.
pub const OBJECT: &str = "live_tuner";

/// The segments either side of the centre one.
const STRIP_END: i8 = 7;
/// The deviation the last one stands for, cents.
const SCALE_CENTS: f32 = 50.0;
/// The amber ones, either side of the green; the red are beyond.
const NEAR: u8 = 2;

/// The segments' colours, those of the approved mockup…
const GREEN: Color32 = Color32::from_rgb(0x53, 0xf2, 0xa8);
const AMBER: Color32 = Color32::from_rgb(0xff, 0xb5, 0x2e);
const RED: Color32 = Color32::from_rgb(0xff, 0x4b, 0x3e);
/// …and how much of them an unlit one shows.
const UNLIT: f32 = 0.16;
/// The centre one is taller by this much, logical pixels.
const CENTRE_TALLER: f32 = 6.0;
/// The lit one's glow: its edges fade over this width, logical pixels, which
/// is about the dots' Gaussian blur (1.6 px).
const GLOW_WIDTH: f32 = 4.5;

/// What the display says: the note and its octave, `D2` or `F#3`; `--`
/// without a reading.
pub fn text(r: Option<&TunerReading>) -> String {
    r.map_or_else(
        || VFD_NO_NOTE.to_owned(),
        |r| {
            let sharp = if r.sharp { "#" } else { "" };
            format!("{}{sharp}{}", r.glyph, r.octave)
        },
    )
}

/// The segment lit for a deviation of `cents`, −7 … 7: the centre one only
/// in tune, and never otherwise.
pub fn segment(cents: f32, in_tune: bool) -> i8 {
    if in_tune || cents.is_nan() {
        return 0;
    }
    let end = f32::from(STRIP_END);
    let steps = (cents.abs() / SCALE_CENTS * end).round().clamp(1.0, end);
    steps.copysign(cents) as i8
}

/// The display with `r` on it. A click on it opens or closes the TN-1.
pub fn paint(scene: &Scene, r: Option<&TunerReading>) {
    let tuner = scene.object(OBJECT);
    if tuner.clicked("open") {
        scene.shared.tuner_open.fetch_xor(true, Ordering::Relaxed);
    }
    tuner.body();
    tuner.display(&text(r));
    paint_strip(scene, &tuner, r.map(|r| segment(r.cents, r.in_tune)));
    tuner.overlays();
}

/// The strip of segments, with the one at `lit` on. They are smoothed, not
/// snapped to whole pixels: snapped, at 100 % they would be 4 or 5 pixels
/// wide.
fn paint_strip(scene: &Scene, tuner: &Placed, lit: Option<i8>) {
    let Some(strip) = &tuner.object.strip else {
        debug_assert!(false, "{OBJECT} has no strip");
        return;
    };
    for (i, k) in (-STRIP_END..=STRIP_END).enumerate() {
        let min = tuner.at + vec2(strip.x + i as f32 * strip.step, strip.y);
        let mut rect = Rect::from_min_size(min, vec2(strip.w, strip.h));
        let color = match k.unsigned_abs() {
            0 => {
                rect = rect.expand2(vec2(0.0, CENTRE_TALLER / 2.0));
                GREEN
            }
            1..=NEAR => AMBER,
            _ => RED,
        };
        let on = lit == Some(k);
        let fill = if on {
            color
        } else {
            color.gamma_multiply(UNLIT)
        };
        let shape = RectShape::filled(rect, 1.0, fill).with_round_to_pixels(false);
        if on {
            scene.painter.add(shape.clone().with_blur_width(GLOW_WIDTH));
        }
        scene.painter.add(shape);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::Manifest;

    #[test]
    fn live_segment() {
        for (cents, in_tune, want) in [
            (0.5, true, 0),
            (-2.0, true, 0),
            (3.0, false, 1),
            (-3.0, false, -1),
            (-14.0, false, -2),
            (50.0, false, 7),
            (-49.0, false, -7),
            // A string far off (guitar and bass aim at the nearest one).
            (400.0, false, 7),
            (f32::NAN, false, 0),
        ] {
            assert_eq!(segment(cents, in_tune), want, "{cents} {in_tune}");
        }
    }

    #[test]
    fn live_text() {
        let note = |glyph, sharp, octave| TunerReading {
            glyph,
            sharp,
            octave,
            cents: 0.0,
            in_tune: true,
        };
        assert_eq!(text(Some(&note('D', false, 2))), "D2");
        assert_eq!(text(Some(&note('F', true, 3))), "F#3");
        assert_eq!(text(None), "--");
    }

    /// The manifest's strip has the segments this view draws, inside the
    /// display and clear of the longest note.
    #[test]
    fn strip_fits_the_display() {
        let tuner = &Manifest::embedded().objects[OBJECT];
        let (strip, vfd) = (tuner.strip.as_ref().unwrap(), tuner.vfd.as_ref().unwrap());
        assert_eq!(strip.count, 2 * STRIP_END as usize + 1);
        let right = strip.x + strip.step * (strip.count - 1) as f32 + strip.w;
        let [x, _, w, _] = vfd.rect;
        assert!(right < x + w, "{right}");
        assert!(vfd.origin[0] + 3.0 * vfd.cell_w <= strip.x);
    }
}
