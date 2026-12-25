//! A control of an amp, smoothed over 20 ms.

use super::forge::SMOOTH_MS;
use crate::util::Smoother;

/// A knob or a switch, smoothed; it snaps to its target on reset.
#[derive(Clone, Copy, Debug)]
pub(super) struct Ramp {
    target: f32,
    now: Smoother,
}

impl Ramp {
    pub fn new() -> Self {
        Self {
            target: 0.0,
            now: Smoother::new(SMOOTH_MS),
        }
    }

    pub fn set(&mut self, v: f32) {
        self.target = v;
        self.now.set_target(v);
    }

    pub fn prepare(&mut self, rate: f32) {
        self.now.prepare(rate);
    }

    pub fn reset(&mut self) {
        self.now.snap(self.target);
    }

    #[inline]
    pub fn next(&mut self) -> f32 {
        self.now.next()
    }
}
