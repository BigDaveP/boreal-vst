//! Microphone placement in front of the cabinet.
//!
//! The cabinet IR is one real recording, with the microphone at one place
//! ([`MicSettings::default`]). Any other place is that recording through two
//! gentle filters that say how the sound *differs* there; at the recorded
//! place they are the identity, bit for bit. They follow what is known of
//! close miking, and are not a measurement of this cabinet:
//!
//! - **Distance.** A directional microphone lifts the lows near a source
//!   (proximity effect): `1 + c / (2 r s)` for a cardioid at `r` from a point
//!   source. The ratio of two distances is a first-order low shelf. A speaker
//!   is not a point: `r` counts from [`SOURCE_DEPTH_CM`] behind the cloth.
//! - **Place on the cone.** The centre is bright and the edge is dark: a high
//!   shelf, weaker as the microphone moves back and hears the whole cone.
//!
//! The level at mid frequencies does not follow the distance, so that places
//! compare at equal loudness.

use std::f32::consts::PI;

use crate::util::{Smoother, db_to_gain};

/// Size of the cabinet's front, in cm.
pub const FRONT_CM: [f32; 2] = [76.0, 74.5];
/// Centres of its four speakers, in cm from the top left corner.
pub const SPEAKERS_CM: [[f32; 2]; 4] = [[22.1, 21.6], [53.9, 21.6], [22.1, 52.9], [53.9, 52.9]];
/// Radius of a 12-inch speaker's cone, in cm.
pub const CONE_CM: f32 = 13.0;
/// Farthest the microphone goes from the cloth, in cm.
pub const DISTANCE_MAX_CM: f32 = 30.0;

const SOURCE_DEPTH_CM: f32 = 6.0;
const SPEED_OF_SOUND_CM: f32 = 34_300.0;
/// Between two speakers nothing gets darker than just past the edge.
const RADIUS_MAX: f32 = 1.25;
/// From the centre of the cone to its edge, against the cloth.
const EDGE_DB: f32 = -12.0;
const TONE_HZ: f32 = 2500.0;
/// Distance over which the place on the cone loses half of its effect.
const BLEND_CM: f32 = 12.0;

const SMOOTH_MS: f32 = 30.0;
/// The filters follow a moving microphone in steps of this many samples.
const STEP: usize = 16;
/// Below this the filters have settled.
const SILENT: f32 = 1.0e-12;

#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
pub struct MicSettings {
    /// Place on the front of the cabinet: 0 at the left, 1 at the right.
    pub x: f32,
    /// 0 at the top, 1 at the bottom.
    pub y: f32,
    /// From the cloth, 0..30 cm.
    pub distance_cm: f32,
}

impl Default for MicSettings {
    /// Where the IR was recorded, as we hear it: just off the centre of the
    /// top left speaker, close to the cloth.
    fn default() -> Self {
        Self {
            x: 0.32,
            y: 0.32,
            distance_cm: 2.5,
        }
    }
}

impl MicSettings {
    /// Distance from the centre of the nearest speaker: 0 there, 1 at the
    /// edge of its cone.
    pub fn radius(&self) -> f32 {
        let at = [self.x * FRONT_CM[0], self.y * FRONT_CM[1]];
        SPEAKERS_CM
            .iter()
            .map(|c| (at[0] - c[0]).hypot(at[1] - c[1]) / CONE_CM)
            .fold(RADIUS_MAX, f32::min)
    }

    fn valid(&self) -> Self {
        let d = Self::default();
        let within = |v: f32, max: f32, or: f32| if v.is_finite() { v.clamp(0.0, max) } else { or };
        Self {
            x: within(self.x, 1.0, d.x),
            y: within(self.y, 1.0, d.y),
            distance_cm: within(self.distance_cm, DISTANCE_MAX_CM, d.distance_cm),
        }
    }
}

/// How much of the place on the cone is heard at `distance_cm`.
fn focus(distance_cm: f32) -> f32 {
    BLEND_CM / (BLEND_CM + distance_cm)
}

/// Corner of the proximity effect at `distance_cm`, in Hz.
fn proximity_hz(distance_cm: f32) -> f32 {
    SPEED_OF_SOUND_CM / (2.0 * (SOURCE_DEPTH_CM + distance_cm)) / (2.0 * PI)
}

/// First-order filter `(b0 + b1 z) / (1 + a1 z)`, transposed form.
#[derive(Clone, Copy, Default)]
struct Shelf {
    b0: f32,
    b1: f32,
    a1: f32,
    state: f32,
}

impl Shelf {
    /// `(p s + q) / (r s + t)`, by the bilinear transform.
    fn set(&mut self, p: f32, q: f32, r: f32, t: f32) {
        self.b0 = (p + q) / (r + t);
        self.b1 = (q - p) / (r + t);
        self.a1 = (t - r) / (r + t);
    }

    #[inline]
    fn tick(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.state;
        self.state = self.b1 * x - self.a1 * y;
        y
    }
}

/// The difference between the recorded place and the chosen one.
pub(super) struct Mic {
    sr: f32,
    radius: Smoother,
    distance: Smoother,
    /// Values that the filters are set for.
    at: (f32, f32),
    recorded: (f32, f32),
    low: Shelf,
    high: Shelf,
}

impl Mic {
    pub fn new() -> Self {
        let d = MicSettings::default();
        let recorded = (d.radius(), d.distance_cm);
        let mut m = Self {
            sr: 48_000.0,
            radius: Smoother::new(SMOOTH_MS),
            distance: Smoother::new(SMOOTH_MS),
            at: recorded,
            recorded,
            low: Shelf::default(),
            high: Shelf::default(),
        };
        m.prepare(48_000.0, &d);
        m
    }

    pub fn set(&mut self, s: &MicSettings) {
        let s = s.valid();
        self.radius.set_target(s.radius());
        self.distance.set_target(s.distance_cm);
    }

    pub fn prepare(&mut self, sr: f32, s: &MicSettings) {
        let s = s.valid();
        self.sr = sr;
        self.radius.prepare(sr);
        self.distance.prepare(sr);
        self.radius.snap(s.radius());
        self.distance.snap(s.distance_cm);
        self.tune((s.radius(), s.distance_cm));
        self.reset();
    }

    pub fn reset(&mut self) {
        self.low.state = 0.0;
        self.high.state = 0.0;
    }

    fn tune(&mut self, at: (f32, f32)) {
        self.at = at;
        let k = |hz: f32| (PI * hz / self.sr).tan();
        self.low.set(
            1.0,
            k(proximity_hz(at.1)),
            1.0,
            k(proximity_hz(self.recorded.1)),
        );
        let tone = |(radius, distance): (f32, f32)| (radius - 0.5) * focus(distance);
        let db = EDGE_DB / focus(0.0) * (tone(at) - tone(self.recorded));
        let g = db_to_gain(0.5 * db);
        let k = k(TONE_HZ);
        self.high.set(g, k, 1.0 / g, k);
    }

    pub fn process(&mut self, buf: &mut [f32]) {
        for chunk in buf.chunks_mut(STEP) {
            let mut at = self.at;
            for _ in 0..chunk.len() {
                at = (self.radius.next(), self.distance.next());
            }
            if at != self.at {
                self.tune(at);
            }
            if at == self.recorded
                && self.low.state.abs() < SILENT
                && self.high.state.abs() < SILENT
            {
                self.reset();
                continue;
            }
            for v in chunk {
                *v = self.high.tick(self.low.tick(*v));
            }
        }
    }
}
