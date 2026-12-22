//! The signal chain (spec §5.1), mono in, the same signal on both outputs:
//!
//! ```text
//! input -> calibration -+-> CLAMP pre -> EMBER -> FORGE -> cabinet -> CLAMP post -> trim, volume -> L, R
//!                       |       |                                        ^
//!                       |       +------- the clean guitar's level -------+
//!                       +-> tuner (always listens; mutes the output while on)
//! ```
//!
//! CLAMP listens to the clean guitar and acts twice: on the guitar, and on
//! the amplified sound, where the amplified noise is. It switches itself on
//! and off.
//!
//! EMBER's on/off crossfades over 5 ms between its output and its dry
//! input. Bypassed, it keeps running, so switching it back on fades in a
//! processor that already has the input's history, and its dry path is
//! delayed by its own latency: `latency()` never changes with the
//! switches, only with the sample rate.
//!
//! The tuner analyses every block, on or off (rule R45). Turning it on mutes
//! the output with a 5 ms fade, unless `tuner_thru` lets the sound through
//! (the tuner pedal's BYPASS output, rule R42).
//!
//! Two RMS meters feed the VU needles: the input after calibration, and the
//! left output after the volume and the tuner mute.

use crate::Mono;
use crate::amp::{Forge, ForgeSettings};
use crate::cab::{Cab, CabSettings};
use crate::calibration::{REFERENCE_PEAK_DBFS, calibration_gain};
use crate::clamp::{Clamp, ClampSettings};
use crate::ember::{Ember, EmberSettings};
use crate::meter::RmsMeter;
use crate::tuner::{Reading, Tuner};
use crate::util::{Smoother, db_to_gain};

/// Output volume range, dB.
pub const OUT_RANGE_DB: (f32, f32) = (-60.0, 12.0);
/// Ramp of the calibration and volume gains (the house parameter ramp).
const SMOOTH_MS: f32 = 20.0;
/// Pedal bypass and tuner mute fades.
const FADE_MS: f32 = 5.0;
/// Fixed output trim, applied with the volume (gain staging, ruling R19).
/// The DI notes at the -12 dBFS reference peak came out of the default
/// chain (FORGE channel 3, cabinet on, which adds about 8 dB at 1 kHz) at
/// -4.1 to +0.2 dBFS peak without it: clipping. With it, -10.1 to -5.8.
pub const OUTPUT_TRIM_DB: f32 = -6.0;

#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ChainSettings {
    /// Input calibration: the sound card's level for a hard pick, dBFS
    /// (-40..0; brought to the -12 dBFS reference).
    pub cal_dbfs: f32,
    pub tuner_on: bool,
    /// While the tuner is on, the output is heard instead of muted. Absent
    /// from older settings files: `false`.
    #[cfg_attr(feature = "serde", serde(default))]
    pub tuner_thru: bool,
    pub clamp_on: bool,
    pub clamp: ClampSettings,
    pub ember_on: bool,
    pub ember: EmberSettings,
    pub forge: ForgeSettings,
    pub cab: CabSettings,
    /// Output volume, -60..+12 dB.
    pub out_db: f32,
}

impl Default for ChainSettings {
    fn default() -> Self {
        Self {
            cal_dbfs: REFERENCE_PEAK_DBFS,
            tuner_on: false,
            tuner_thru: false,
            clamp_on: false,
            clamp: ClampSettings::default(),
            ember_on: false,
            ember: EmberSettings::default(),
            forge: ForgeSettings::default(),
            cab: CabSettings::default(),
            out_db: 0.0,
        }
    }
}

/// Fixed delay, in place; length 0 passes through.
struct Delay {
    line: Vec<f32>,
    pos: usize,
}

impl Delay {
    fn new(len: usize) -> Self {
        Self {
            line: vec![0.0; len],
            pos: 0,
        }
    }

    fn reset(&mut self) {
        self.line.fill(0.0);
        self.pos = 0;
    }

    fn process(&mut self, buf: &mut [f32]) {
        let len = self.line.len();
        if len == 0 {
            return;
        }
        for x in buf.iter_mut() {
            *x = std::mem::replace(&mut self.line[self.pos], *x);
            self.pos += 1;
            if self.pos == len {
                self.pos = 0;
            }
        }
    }
}

/// A pedal's on/off: a 5 ms crossfade with its dry input, the dry input
/// delayed by the pedal's latency.
struct Bypass {
    mix: Smoother,
    dry_delay: Delay,
}

impl Bypass {
    fn new() -> Self {
        Self {
            mix: Smoother::new(FADE_MS),
            dry_delay: Delay::new(0),
        }
    }

    fn target(on: bool) -> f32 {
        if on { 1.0 } else { 0.0 }
    }

    fn prepare(&mut self, sample_rate: f32, latency: usize, on: bool) {
        self.mix.prepare(sample_rate);
        self.mix.snap(Self::target(on));
        self.dry_delay = Delay::new(latency);
    }

    fn set(&mut self, on: bool) {
        self.mix.set_target(Self::target(on));
    }

    /// Runs `pedal` over `buf` and mixes it with the delayed dry signal
    /// (`dry` is scratch space as long as `buf`).
    fn process(&mut self, pedal: &mut impl Mono, buf: &mut [f32], dry: &mut [f32]) {
        dry.copy_from_slice(buf);
        pedal.process(buf);
        self.dry_delay.process(dry);
        for (y, &x) in buf.iter_mut().zip(dry.iter()) {
            let m = self.mix.next();
            // m = 0 gives exactly the dry signal, m = 1 exactly the pedal.
            *y = x + m * (*y - x);
        }
    }
}

pub struct Chain {
    max_block: usize,
    settings: ChainSettings,
    cal: Smoother,
    tuner: Tuner,
    clamp: Clamp,
    ember: Ember,
    ember_bypass: Bypass,
    forge: Forge,
    cab: Cab,
    volume: Smoother,
    /// 1 when the tuner is off, 0 when it mutes the output.
    mute: Smoother,
    in_meter: RmsMeter,
    out_meter: RmsMeter,
    /// Working buffer and the bypass's dry copy, `max_block` long.
    buf: Vec<f32>,
    dry: Vec<f32>,
}

fn cal_gain(cal_dbfs: f32) -> f32 {
    calibration_gain(if cal_dbfs.is_finite() {
        cal_dbfs
    } else {
        REFERENCE_PEAK_DBFS
    })
}

fn volume_gain(out_db: f32) -> f32 {
    let db = if out_db.is_finite() {
        out_db.clamp(OUT_RANGE_DB.0, OUT_RANGE_DB.1)
    } else {
        0.0
    };
    db_to_gain(db + OUTPUT_TRIM_DB)
}

/// 0 while the tuner mutes the output, else 1.
fn mute_target(s: &ChainSettings) -> f32 {
    if s.tuner_on && !s.tuner_thru {
        0.0
    } else {
        1.0
    }
}

impl Chain {
    pub fn new() -> Self {
        let mut c = Self {
            max_block: 0,
            settings: ChainSettings::default(),
            cal: Smoother::new(SMOOTH_MS),
            tuner: Tuner::new(48_000.0),
            clamp: Clamp::new(),
            ember: Ember::new(),
            ember_bypass: Bypass::new(),
            forge: Forge::new(),
            cab: Cab::new(),
            volume: Smoother::new(SMOOTH_MS),
            mute: Smoother::new(FADE_MS),
            in_meter: RmsMeter::new(),
            out_meter: RmsMeter::new(),
            buf: Vec::new(),
            dry: Vec::new(),
        };
        c.prepare(48_000.0, 64);
        c
    }

    /// Off the audio thread: allocates everything for `sr` and blocks of up
    /// to `max_block` (longer blocks are split). The current settings are
    /// applied without a ramp.
    pub fn prepare(&mut self, sr: f32, max_block: usize) {
        let max_block = max_block.max(1);
        self.max_block = max_block;
        let s = self.settings;
        // Each processor gets the settings before `prepare`, which snaps
        // its smoothing to them: a fresh activation does not ramp.
        self.ember.set(&s.ember);
        self.ember.prepare(sr, max_block);
        self.forge.set(&s.forge);
        self.forge.prepare(sr, max_block);
        self.cab.set(&s.cab);
        self.cab.prepare(sr, max_block);
        self.clamp.set(s.clamp_on, &s.clamp);
        // The path from `pre` to `post`. The cabinet reports no latency: its
        // IR peaks within 0.2 ms, and CLAMP opens that much ahead of it.
        self.clamp.prepare(sr, max_block, self.latency());
        self.ember_bypass
            .prepare(sr, self.ember.latency(), s.ember_on);
        self.tuner = Tuner::new(sr);
        self.in_meter.prepare(sr);
        self.out_meter.prepare(sr);
        for (sm, v) in [
            (&mut self.cal, cal_gain(s.cal_dbfs)),
            (&mut self.volume, volume_gain(s.out_db)),
            (&mut self.mute, mute_target(&s)),
        ] {
            sm.prepare(sr);
            sm.snap(v);
        }
        self.buf = vec![0.0; max_block];
        self.dry = vec![0.0; max_block];
    }

    /// Once per block. Knobs ramp over 20 ms, switches fade over 5 ms.
    pub fn set(&mut self, s: &ChainSettings) {
        self.settings = *s;
        self.cal.set_target(cal_gain(s.cal_dbfs));
        self.clamp.set(s.clamp_on, &s.clamp);
        self.ember.set(&s.ember);
        self.ember_bypass.set(s.ember_on);
        self.forge.set(&s.forge);
        self.cab.set(&s.cab);
        self.volume.set_target(volume_gain(s.out_db));
        self.mute.set_target(mute_target(s));
    }

    /// Clears the internal state (no allocation); settings jump to their targets.
    pub fn reset(&mut self) {
        self.tuner.reset();
        self.in_meter.reset();
        self.out_meter.reset();
        self.clamp.reset();
        self.ember.reset();
        self.forge.reset();
        self.cab.reset();
        self.ember_bypass.dry_delay.reset();
        let s = self.settings;
        self.ember_bypass.mix.snap(Bypass::target(s.ember_on));
        self.cal.snap(cal_gain(s.cal_dbfs));
        self.volume.snap(volume_gain(s.out_db));
        self.mute.snap(mute_target(&s));
    }

    /// Audio thread. Processes `input` into both outputs; any length (the
    /// three slices should be the same length; only the shortest is used).
    pub fn process(&mut self, input: &[f32], out_l: &mut [f32], out_r: &mut [f32]) {
        let n = input.len().min(out_l.len()).min(out_r.len());
        let mut start = 0;
        while start < n {
            let end = (start + self.max_block).min(n);
            self.process_chunk(
                &input[start..end],
                &mut out_l[start..end],
                &mut out_r[start..end],
            );
            start = end;
        }
    }

    fn process_chunk(&mut self, input: &[f32], out_l: &mut [f32], out_r: &mut [f32]) {
        let n = input.len();
        let buf = &mut self.buf[..n];
        let dry = &mut self.dry[..n];
        for (b, &x) in buf.iter_mut().zip(input) {
            let x = if x.is_finite() { x } else { 0.0 };
            *b = x * self.cal.next();
        }
        self.in_meter.push(buf);
        self.tuner.push(buf);
        self.clamp.pre(buf);
        self.ember_bypass.process(&mut self.ember, buf, dry);
        self.forge.process(buf);
        self.cab.process(buf);
        self.clamp.post(buf);
        for ((&x, l), r) in buf.iter().zip(out_l.iter_mut()).zip(out_r.iter_mut()) {
            let y = x * self.volume.next() * self.mute.next();
            let y = if y.abs() < 1e-18 { 0.0 } else { y };
            *l = y;
            *r = y;
        }
        self.out_meter.push(out_l);
    }

    /// Added latency in samples at the `prepare` rate: EMBER's and FORGE's
    /// oversamplers. Constant for a given rate, whatever the switches.
    pub fn latency(&self) -> usize {
        self.ember.latency() + self.forge.latency() + self.cab.latency()
    }

    /// The tuner's latest reading, on or off; `None` while it hears no clear
    /// pitch.
    pub fn tuner(&self) -> Option<Reading> {
        self.tuner.reading()
    }

    /// RMS levels, linear: (input after calibration, left output after the
    /// volume and the tuner mute). 300 ms average; 0 after `reset`.
    pub fn levels(&self) -> (f32, f32) {
        (self.in_meter.rms(), self.out_meter.rms())
    }
}

impl Default for Chain {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// CLAMP's second stage waits for the sound to come through the amp: by
    /// the path's latency, at every rate the host may move to.
    #[test]
    fn clamp_is_told_the_path_latency() {
        let mut c = Chain::new();
        let mut seen = Vec::new();
        for sr in [44_100.0, 192_000.0, 48_000.0, 96_000.0] {
            c.prepare(sr, 64);
            assert_eq!(c.clamp.path_latency(), c.latency(), "sr {sr}");
            seen.push(c.latency());
        }
        assert_eq!(seen, [11, 16, 11, 13]);
    }
}
