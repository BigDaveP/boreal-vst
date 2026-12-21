//! Input calibration: maps the sound-card level of a strong pick attack to the
//! internal reference level, and measures that level over 5 seconds.

use crate::util::db_to_gain;

/// After calibration, a strong pick attack peaks at this level.
pub const REFERENCE_PEAK_DBFS: f32 = -12.0;
/// Accepted range for the card's measured peak.
pub const CAL_RANGE_DBFS: (f32, f32) = (-40.0, 0.0);

/// Length of the calibration measure.
pub const MEASURE_SECS: f32 = 5.0;
const WINDOW_SECS: f32 = 0.05;
const SILENCE_FLOOR_DBFS: f32 = -60.0;

/// Linear gain that brings a card peak of `card_peak_dbfs` to the reference level.
pub fn calibration_gain(card_peak_dbfs: f32) -> f32 {
    let c = card_peak_dbfs.clamp(CAL_RANGE_DBFS.0, CAL_RANGE_DBFS.1);
    db_to_gain(REFERENCE_PEAK_DBFS - c)
}

/// Measures the playing level over 5 s of input.
pub struct CalibrationMeter {
    total: usize,
    window: usize,
    seen: usize,
    in_window: usize,
    cur_peak: f32,
    peaks: Vec<f32>,
}

impl CalibrationMeter {
    pub fn new(sample_rate: f32) -> Self {
        let total = (sample_rate * MEASURE_SECS).round().max(1.0) as usize;
        let window = ((sample_rate * WINDOW_SECS).round() as usize).max(1);
        Self {
            total,
            window,
            seen: 0,
            in_window: 0,
            cur_peak: 0.0,
            peaks: Vec::with_capacity(total.div_ceil(window)),
        }
    }

    /// Feeds input samples; anything past 5 s is ignored. Does not allocate.
    pub fn push(&mut self, x: &[f32]) {
        let take = x.len().min(self.total - self.seen);
        for &s in &x[..take] {
            self.cur_peak = self.cur_peak.max(s.abs());
            self.in_window += 1;
            self.seen += 1;
            if self.in_window == self.window || self.seen == self.total {
                // Capacity covers every window, so this never reallocates.
                self.peaks.push(self.cur_peak);
                self.cur_peak = 0.0;
                self.in_window = 0;
            }
        }
    }

    pub fn done(&self) -> bool {
        self.seen >= self.total
    }

    /// Share of the 5 s measured so far, 0..=1.
    pub fn progress(&self) -> f32 {
        (self.seen as f64 / self.total as f64) as f32
    }

    /// Restarts the measure from zero. Does not allocate (keeps the capacity).
    pub fn reset(&mut self) {
        self.seen = 0;
        self.in_window = 0;
        self.cur_peak = 0.0;
        self.peaks.clear();
    }

    /// Suggested card peak in dBFS (0.5 dB steps, within `CAL_RANGE_DBFS`).
    ///
    /// The loudest 50 ms window is discarded so one isolated click doesn't count.
    /// `None` before the measure is done, or when the level is below −60 dBFS.
    pub fn suggest(&self) -> Option<f32> {
        if !self.done() {
            return None;
        }
        let mut best = 0.0f32;
        let mut loudest = 0.0f32;
        let mut skipped = false;
        // Drop one occurrence of the maximum, keep the max of the rest.
        for &p in &self.peaks {
            loudest = loudest.max(p);
        }
        for &p in &self.peaks {
            if !skipped && p == loudest {
                skipped = true;
            } else {
                best = best.max(p);
            }
        }
        if best <= 0.0 {
            return None;
        }
        let db = 20.0 * best.log10();
        if db < SILENCE_FLOOR_DBFS {
            return None;
        }
        let rounded = (db * 2.0).round() / 2.0;
        Some(rounded.clamp(CAL_RANGE_DBFS.0, CAL_RANGE_DBFS.1))
    }
}
