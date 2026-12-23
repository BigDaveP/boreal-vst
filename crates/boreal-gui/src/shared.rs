//! State shared by `Arc` between the plugin, the audio thread and the
//! interface. Atomics only: the audio thread never waits on the interface
//! (spec §6.2). Values are `Relaxed`: each is a value in its own right. The
//! exceptions are the calibration's handshake: the audio thread stores
//! [`Shared::cal_state`] with `Release` after the progress and the
//! suggestion, so an `Acquire` load on the interface side sees the values
//! that go with the state; and [`Shared::cal_request`] (see there).

use crate::settings::InputChannel;
use boreal_dsp::calibration::{CalibrationMeter, REFERENCE_PEAK_DBFS};
use boreal_dsp::tuner::Reading;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, Ordering};

/// An `f32` in an [`AtomicU32`] (its bits), `Relaxed` ordering.
#[derive(Debug)]
pub struct AtomicF32(AtomicU32);

impl AtomicF32 {
    pub const fn new(v: f32) -> Self {
        Self(AtomicU32::new(v.to_bits()))
    }

    pub fn load(&self) -> f32 {
        f32::from_bits(self.0.load(Ordering::Relaxed))
    }

    pub fn store(&self, v: f32) {
        self.0.store(v.to_bits(), Ordering::Relaxed);
    }
}

/// Calibration states, in [`Shared::cal_state`].
pub const CAL_IDLE: u8 = 0;
pub const CAL_MEASURING: u8 = 1;
pub const CAL_DONE: u8 = 2;

/// What the host set the plugin up with, and the plugin's own latency.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Host {
    pub sample_rate: f32,
    pub max_block: u32,
    pub latency_samples: u32,
}

#[derive(Debug)]
pub struct Shared {
    /// How many blocks the audio thread has published (it wraps), and the
    /// samples in the last: a count that stands still is a host that has
    /// stopped calling the plugin ([`crate::live`]).
    blocks: AtomicU32,
    block_samples: AtomicU32,
    /// RMS levels, linear, published every block by the audio thread:
    /// input after calibration, output after the volume and the mute.
    pub in_rms: AtomicF32,
    pub out_rms: AtomicF32,
    /// The guitar's peak, linear, *before* calibration, falling 20 dB/s;
    /// published with the levels.
    pub in_peak: AtomicF32,
    /// The input the guitar is on, an index in [`InputChannel::ALL`]. The
    /// interface sets it from the settings ([`Shared::set_input_channel`]).
    input_channel: AtomicU8,
    /// See [`Host`]; a rate of 0.0 before the host has set the plugin up.
    sample_rate: AtomicF32,
    max_block: AtomicU32,
    latency_samples: AtomicU32,
    /// The tuner is open (and the output muted, unless `tuner_bypass`). Not
    /// saved (rule R30).
    pub tuner_open: AtomicBool,
    /// The TN-1's cable is in its BYPASS jack: the output is heard while
    /// the tuner is open (rule R42). The interface sets it from the
    /// settings.
    pub tuner_bypass: AtomicBool,
    /// The tuner's pitch, Hz; 0.0 when there is no reading.
    pub tuner_hz: AtomicF32,
    /// Input calibration, dBFS, read every block by the audio thread.
    pub cal_dbfs: AtomicF32,
    /// Interface → audio: start a 5 s measure. The audio thread clears it.
    /// The interface stores it with `Release` after moving `cal_state` to
    /// idle, and the audio thread takes it with `Acquire`, so its
    /// « measuring » always comes after that « idle ».
    pub cal_request: AtomicBool,
    /// [`CAL_IDLE`], [`CAL_MEASURING`] or [`CAL_DONE`]. The audio thread
    /// moves it to measuring and done; the interface back to idle once it
    /// has shown the result. Load it with `Acquire` before reading
    /// `cal_suggest`.
    pub cal_state: AtomicU8,
    /// Share of the measure done, 0..1.
    pub cal_progress: AtomicF32,
    /// The measured card peak, dBFS; NaN when there was no clear signal.
    pub cal_suggest: AtomicF32,
}

impl Shared {
    /// At rest, with the calibration level `cal_dbfs` (from the settings).
    pub fn new(cal_dbfs: f32) -> Self {
        Self {
            blocks: AtomicU32::new(0),
            block_samples: AtomicU32::new(0),
            in_rms: AtomicF32::new(0.0),
            out_rms: AtomicF32::new(0.0),
            in_peak: AtomicF32::new(0.0),
            input_channel: AtomicU8::new(InputChannel::Left as u8),
            sample_rate: AtomicF32::new(0.0),
            max_block: AtomicU32::new(0),
            latency_samples: AtomicU32::new(0),
            tuner_open: AtomicBool::new(false),
            tuner_bypass: AtomicBool::new(false),
            tuner_hz: AtomicF32::new(0.0),
            cal_dbfs: AtomicF32::new(cal_dbfs),
            cal_request: AtomicBool::new(false),
            cal_state: AtomicU8::new(CAL_IDLE),
            cal_progress: AtomicF32::new(0.0),
            cal_suggest: AtomicF32::new(f32::NAN),
        }
    }

    /// The input the guitar is on, read every block by the audio thread.
    pub fn input_channel(&self) -> InputChannel {
        let index = usize::from(self.input_channel.load(Ordering::Relaxed));
        InputChannel::ALL.get(index).copied().unwrap_or_default()
    }

    pub fn set_input_channel(&self, channel: InputChannel) {
        self.input_channel.store(channel as u8, Ordering::Relaxed);
    }

    /// Off the audio thread, when the host sets the plugin up.
    pub fn publish_host(&self, sample_rate: f32, max_block: u32, latency_samples: u32) {
        self.max_block.store(max_block, Ordering::Relaxed);
        self.latency_samples
            .store(latency_samples, Ordering::Relaxed);
        self.sample_rate.store(sample_rate);
    }

    /// What the host set, `None` before it has.
    pub fn host(&self) -> Option<Host> {
        let sample_rate = self.sample_rate.load();
        (sample_rate > 0.0).then(|| Host {
            sample_rate,
            max_block: self.max_block.load(Ordering::Relaxed),
            latency_samples: self.latency_samples.load(Ordering::Relaxed),
        })
    }

    /// Interface: asks for a measure, in place of the one under way or of
    /// its result. Everything stored before it, the guitar's input above
    /// all, is seen by the audio thread when it starts the measure.
    pub fn request_measure(&self) {
        // Idle first: the audio thread's « measuring » then comes after it
        // (it takes the request with `Acquire`).
        self.cal_state.store(CAL_IDLE, Ordering::Relaxed);
        self.cal_request.store(true, Ordering::Release);
    }

    /// Interface: no measure asked for, under way or done.
    pub fn cancel_measure(&self) {
        self.cal_request.store(false, Ordering::Relaxed);
        self.cal_state.store(CAL_IDLE, Ordering::Relaxed);
    }

    /// Audio thread, before it reads the guitar's input for a block: starts
    /// a measure when the interface asks (`cal_request`). An input chosen
    /// just before is then the one measured, from the first sample. Does
    /// not allocate.
    pub fn start_calibration(&self, meter: &mut CalibrationMeter) {
        if self.cal_request.swap(false, Ordering::Acquire) {
            meter.reset();
            self.cal_progress.store(0.0);
            self.cal_suggest.store(f32::NAN);
            self.cal_state.store(CAL_MEASURING, Ordering::Release);
        }
    }

    /// Audio thread, every block, with the input *before* calibration.
    /// Feeds the measure under way, publishes its progress, and at the end
    /// the suggestion (NaN when no clear signal) and [`CAL_DONE`]. Does not
    /// allocate.
    pub fn run_calibration(&self, meter: &mut CalibrationMeter, input: &[f32]) {
        if self.cal_state.load(Ordering::Relaxed) != CAL_MEASURING {
            return;
        }
        meter.push(input);
        self.cal_progress.store(meter.progress());
        if meter.done() {
            self.cal_suggest.store(meter.suggest().unwrap_or(f32::NAN));
            self.cal_state.store(CAL_DONE, Ordering::Release);
        }
    }

    /// The blocks published so far, and the length of the last, seconds (0
    /// before the host has set a sample rate).
    pub fn blocks(&self) -> (u32, f32) {
        let sample_rate = self.sample_rate.load();
        let samples = self.block_samples.load(Ordering::Relaxed);
        let secs = if sample_rate > 0.0 {
            samples as f32 / sample_rate
        } else {
            0.0
        };
        (self.blocks.load(Ordering::Relaxed), secs)
    }

    /// Audio thread, after every block, of `samples`: the RMS levels, the
    /// guitar's peak and the tuner's pitch (0 without a reading).
    pub fn publish(
        &self,
        samples: usize,
        (in_rms, out_rms): (f32, f32),
        in_peak: f32,
        tuner: Option<Reading>,
    ) {
        self.in_rms.store(in_rms);
        self.out_rms.store(out_rms);
        self.in_peak.store(in_peak);
        let hz = tuner
            .map(|r| r.freq_hz)
            .filter(|f| f.is_finite() && *f > 0.0)
            .unwrap_or(0.0);
        self.tuner_hz.store(hz);
        self.block_samples
            .store(samples.min(u32::MAX as usize) as u32, Ordering::Relaxed);
        self.blocks.fetch_add(1, Ordering::Relaxed);
    }
}

impl Default for Shared {
    fn default() -> Self {
        Self::new(REFERENCE_PEAK_DBFS)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atomic_f32_keeps_every_bit() {
        let a = AtomicF32::new(0.0);
        for v in [
            -12.0,
            0.0,
            -0.0,
            1e-30,
            f32::MAX,
            f32::INFINITY,
            f32::NEG_INFINITY,
        ] {
            a.store(v);
            assert_eq!(a.load().to_bits(), v.to_bits());
        }
        a.store(f32::NAN);
        assert!(a.load().is_nan());
    }

    #[test]
    fn shared_at_rest() {
        let s = Shared::default();
        assert_eq!(s.cal_dbfs.load(), -12.0);
        assert!(!s.tuner_open.load(Ordering::Relaxed));
        assert!(!s.tuner_bypass.load(Ordering::Relaxed));
        assert_eq!(s.tuner_hz.load(), 0.0);
        assert_eq!(s.cal_state.load(Ordering::Relaxed), CAL_IDLE);
        assert!(s.cal_suggest.load().is_nan());
        assert_eq!(Shared::new(-20.0).cal_dbfs.load(), -20.0);
    }
}
