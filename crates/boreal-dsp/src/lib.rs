//! Boréal DSP: framework-independent audio processing.

pub mod amp;
pub mod board;
pub mod cab;
pub mod calibration;
pub mod chain;
pub mod clamp;
pub mod ember;
pub mod guest;
pub mod meter;
pub mod modulation;
pub mod oversample;
pub mod presets;
pub mod tuner;
pub mod util;

#[cfg(feature = "testkit")]
pub mod standard;
#[cfg(feature = "testkit")]
pub mod testkit;

/// Contract shared by every mono processor.
pub trait Mono {
    /// Off the audio thread: allocates everything. May be called again with another sample rate.
    fn prepare(&mut self, sample_rate: f32, max_block: usize);
    /// Zeroes the internal state (no allocation).
    fn reset(&mut self);
    /// Audio thread: processes in place. `buf.len()` may be `0..=max_block`.
    fn process(&mut self, buf: &mut [f32]);
    /// Added latency, in samples at the `prepare` sample rate.
    fn latency(&self) -> usize {
        0
    }
}
