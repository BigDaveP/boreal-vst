//! A preamp described by data: a list of tube stages, played in order.
//!
//! ```text
//! x --> stage 1 --> gain pot --> stage 2 --> ... --> stage n --> y
//!
//! stage:  --> low shelf --> tube (bias, drive) --> treble roll-off -->
//! ```
//!
//! The low shelf is the resistor with a small capacitor across it found
//! between two stages of high-gain amps: it lowers the lows by a fixed
//! amount before they are clipped, where a plain high-pass removes them.
//!
//! A negative `bias` is a cold-biased stage: one half-wave is cut off well
//! before the other reaches its limit.
//!
//! Every stage inverts, as a triode does; the output is flipped back when
//! their number is odd, so every cascade is in phase with its input.

use crate::amp::TubeStage;
use crate::util::{OnePole, db_to_gain};

/// Keeps the one-pole filters' states out of denormals on silence.
const ANTI_DENORMAL: f32 = 1e-20;

/// One tube stage, with the filters before and after it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stage {
    /// Low shelf before the tube: corner, Hz (0: none), and depth, dB (<= 0).
    pub shelf_hz: f32,
    pub shelf_db: f32,
    /// Small-signal gain and operating point: see [`TubeStage`].
    pub drive_db: f32,
    pub bias: f32,
    /// Treble roll-off after the tube, Hz; 0: none.
    pub lp_hz: f32,
}

/// A [`Stage`] on one line, for the tables of the amps.
pub(super) const fn st(
    shelf_hz: f32,
    shelf_db: f32,
    drive_db: f32,
    bias: f32,
    lp_hz: f32,
) -> Stage {
    Stage {
        shelf_hz,
        shelf_db,
        drive_db,
        bias,
        lp_hz,
    }
}

#[derive(Clone, Debug)]
struct Unit {
    stage: Stage,
    shelf: OnePole,
    floor: f32,
    tube: TubeStage,
    lp: OnePole,
}

impl Unit {
    fn process(&mut self, buf: &mut [f32]) {
        if self.stage.shelf_hz > 0.0 {
            for v in buf.iter_mut() {
                let high = self.shelf.highpass(*v + ANTI_DENORMAL);
                *v = high + (*v - high) * self.floor;
            }
        }
        for v in buf.iter_mut() {
            *v = -self.tube.tick(*v);
        }
        if self.stage.lp_hz > 0.0 {
            for v in buf.iter_mut() {
                *v = self.lp.lowpass(*v + ANTI_DENORMAL);
            }
        }
    }
}

/// Meant to run at an oversampled rate, like [`TubeStage`].
#[derive(Clone, Debug)]
pub struct Cascade {
    units: Vec<Unit>,
}

impl Cascade {
    /// Off the audio thread.
    pub fn new(stages: &[Stage]) -> Self {
        let mut c = Self {
            units: stages
                .iter()
                .map(|&stage| Unit {
                    stage,
                    shelf: OnePole::default(),
                    floor: db_to_gain(stage.shelf_db.min(0.0)),
                    tube: TubeStage::new(stage.bias, stage.drive_db),
                    lp: OnePole::default(),
                })
                .collect(),
        };
        c.prepare(192_000.0);
        c
    }

    /// Off the audio thread. `rate` is the rate `process` runs at.
    pub fn prepare(&mut self, rate: f32) {
        for u in &mut self.units {
            if u.stage.shelf_hz > 0.0 {
                u.shelf.set(u.stage.shelf_hz, rate);
            }
            if u.stage.lp_hz > 0.0 {
                u.lp.set(u.stage.lp_hz, rate);
            }
            u.tube.prepare(rate);
        }
        self.reset();
    }

    pub fn reset(&mut self) {
        for u in &mut self.units {
            u.shelf.reset();
            u.tube.reset();
            u.lp.reset();
        }
    }

    /// In place. `pot` runs over the buffer between the first stage and the
    /// second one: the gain knob, and what hangs on it. Stage by stage over
    /// the block, as FORGE does, so the CPU can overlap a stage's samples.
    pub fn process(&mut self, buf: &mut [f32], pot: impl FnOnce(&mut [f32])) {
        let odd = self.units.len() % 2 == 1;
        if let Some((first, rest)) = self.units.split_first_mut() {
            first.process(buf);
            pot(buf);
            for u in rest {
                u.process(buf);
            }
        }
        if odd {
            for v in buf.iter_mut() {
                *v = -*v;
            }
        }
    }
}
