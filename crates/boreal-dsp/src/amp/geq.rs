//! The five-slider graphic EQ of FORGE and REGENT, after the preamp.

use super::forge::SMOOTH_MS;
use super::power::Biquad64;
use crate::util::Smoother;

/// Centre frequencies of the bands, Hz.
pub const GEQ_HZ: [f32; 5] = [80.0, 240.0, 750.0, 2200.0, 6600.0];
/// Band range, dB (each way).
pub const GEQ_RANGE_DB: f32 = 12.0;
const Q: f32 = 1.4;
/// Once flat, the EQ keeps running this long (its states ring out) before
/// it is bypassed, ms.
const TAIL_MS: f32 = 100.0;

/// Graphic EQ: five peaking biquads (`f64`, they run at the oversampled
/// rate) whose gains ramp over 20 ms.
#[derive(Clone, Debug)]
pub(super) struct Geq {
    rate: f32,
    bands: [Biquad64; 5],
    gains: [Smoother; 5],
    targets: [f32; 5],
    current: [f32; 5],
    /// Samples left before the bypass; 0 = bypassed.
    tail: u32,
    tail_len: u32,
}

impl Geq {
    pub fn new() -> Self {
        Self {
            rate: 48_000.0,
            bands: [Biquad64::default(); 5],
            gains: [Smoother::new(SMOOTH_MS); 5],
            targets: [0.0; 5],
            current: [f32::NAN; 5],
            tail: 0,
            tail_len: 0,
        }
    }

    pub fn set(&mut self, on: bool, db: &[f32; 5]) {
        for ((t, s), &d) in self.targets.iter_mut().zip(&mut self.gains).zip(db) {
            *t = if on {
                d.clamp(-GEQ_RANGE_DB, GEQ_RANGE_DB)
            } else {
                0.0
            };
            s.set_target(*t);
        }
        if self.targets != [0.0; 5] {
            self.tail = self.tail_len;
        }
    }

    pub fn prepare(&mut self, rate: f32) {
        self.rate = rate;
        self.tail_len = (TAIL_MS * 0.001 * rate) as u32;
        for (s, &t) in self.gains.iter_mut().zip(&self.targets) {
            s.prepare(rate);
            s.snap(t);
        }
        self.current = [f32::NAN; 5];
        for i in 0..5 {
            self.update_band(i, self.targets[i]);
        }
        self.reset();
    }

    pub fn reset(&mut self) {
        for b in &mut self.bands {
            b.reset();
        }
        self.tail = if self.targets == [0.0; 5] {
            0
        } else {
            self.tail_len
        };
    }

    fn update_band(&mut self, i: usize, db: f32) {
        if db != self.current[i] {
            self.current[i] = db;
            self.bands[i].peak(self.rate as f64, GEQ_HZ[i] as f64, Q as f64, db as f64);
        }
    }

    #[inline]
    pub fn tick(&mut self, x: f32) -> f32 {
        if self.tail == 0 {
            return x;
        }
        let mut y = x as f64;
        let mut flat = true;
        for i in 0..5 {
            let g = self.gains[i].next();
            self.update_band(i, g);
            y = self.bands[i].tick(y);
            flat &= g == 0.0;
        }
        if flat && self.targets == [0.0; 5] {
            self.tail -= 1;
            if self.tail == 0 {
                for b in &mut self.bands {
                    b.reset();
                }
            }
        } else {
            self.tail = self.tail_len;
        }
        y as f32
    }
}
