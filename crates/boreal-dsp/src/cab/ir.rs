//! Impulse responses: WAV reading, resampling, cut and normalisation.
//!
//! Everything here runs off the audio thread and may allocate.

use rubato::audioadapter_buffers::direct::InterleavedSlice;
use rubato::{Fft, FixedSync, Resampler};
use std::fmt;
use std::io::Cursor;

/// Longest IR file accepted, in seconds.
pub const MAX_FILE_SECS: f64 = 10.0;
/// Length kept by [`Ir::prepared`], in seconds.
pub const CUT_SECS: f32 = 0.170;
/// Fade-out applied at the cut, in seconds.
pub const FADE_SECS: f32 = 0.010;
/// Rate at which a prepared IR has exactly unit energy (sum of squares = 1).
/// At other rates the sum of squares is `NORM_RATE / sample_rate`: by
/// Parseval, `sum h^2 = (1/fs) * integral of |H(f)|^2 df`, so this keeps the
/// filter's response `H(f)` (and the cabinet's level) the same whatever the
/// host's sample rate. Plain unit energy at every rate would make the cab
/// `10 log10(fs / 48 kHz)` dB louder at higher rates (+3 dB at 96 kHz).
pub const NORM_RATE: f32 = 48_000.0;
/// Chunk size handed to the resampler (offline, so mostly irrelevant).
const RESAMPLE_CHUNK: usize = 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IrError {
    /// Not a readable WAV file.
    NotWav,
    /// No samples, or only silence.
    Empty,
    /// Longer than [`MAX_FILE_SECS`].
    TooLong,
}

impl fmt::Display for IrError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            IrError::NotWav => "not a readable WAV file",
            IrError::Empty => "the impulse response is empty or silent",
            IrError::TooLong => "the impulse response is longer than 10 seconds",
        })
    }
}

impl std::error::Error for IrError {}

/// A mono impulse response at its own sample rate.
#[derive(Clone, Debug, PartialEq)]
pub struct Ir {
    pub samples: Vec<f32>,
    pub sample_rate: f32,
}

impl Ir {
    /// Reads a WAV file: 8 to 32-bit integer (scaled to +-1) or 32-bit float;
    /// channel 0 only. Non-finite samples read as 0.
    pub fn from_wav_bytes(bytes: &[u8]) -> Result<Ir, IrError> {
        let reader = hound::WavReader::new(Cursor::new(bytes)).map_err(|_| IrError::NotWav)?;
        let spec = reader.spec();
        let channels = spec.channels as usize;
        if channels == 0 || spec.sample_rate == 0 {
            return Err(IrError::NotWav);
        }
        let frames = reader.duration() as usize;
        if frames == 0 {
            return Err(IrError::Empty);
        }
        if frames as f64 > MAX_FILE_SECS * spec.sample_rate as f64 {
            return Err(IrError::TooLong);
        }

        let samples: Vec<f32> = match spec.sample_format {
            hound::SampleFormat::Int => {
                let scale = 1.0 / (1u64 << (spec.bits_per_sample.clamp(1, 32) - 1)) as f64;
                reader
                    .into_samples::<i32>()
                    .step_by(channels)
                    .map(|s| s.map(|v| (v as f64 * scale) as f32))
                    .collect::<Result<_, _>>()
            }
            hound::SampleFormat::Float => reader
                .into_samples::<f32>()
                .step_by(channels)
                .map(|s| s.map(|v| if v.is_finite() { v } else { 0.0 }))
                .collect::<Result<_, _>>(),
        }
        .map_err(|_| IrError::NotWav)?;

        if samples.iter().all(|&v| v == 0.0) {
            return Err(IrError::Empty);
        }
        Ok(Ir {
            samples,
            sample_rate: spec.sample_rate as f32,
        })
    }

    /// The IR resampled to `sample_rate` (rubato's synchronous FFT resampler,
    /// whole clip, start delay trimmed), before any cut. The result is scaled
    /// by `self.sample_rate / sample_rate` so that, used as a filter, it has
    /// the same frequency response as the original (resampling as a signal
    /// would make it `ratio` times louder). Rates are rounded to whole hertz;
    /// equal rates (or an invalid one) return the samples unchanged.
    pub fn resampled(&self, sample_rate: f32) -> Vec<f32> {
        let valid = |r: f32| r.is_finite() && r >= 1.0;
        if self.samples.is_empty() || !valid(sample_rate) || !valid(self.sample_rate) {
            return self.samples.clone();
        }
        let rate_in = self.sample_rate.round() as usize;
        let rate_out = sample_rate.round() as usize;
        if rate_in == rate_out {
            return self.samples.clone();
        }
        let len = self.samples.len();
        let resampled = Fft::<f32>::new(rate_in, rate_out, RESAMPLE_CHUNK, 1, FixedSync::Input)
            .ok()
            .and_then(|mut r| {
                let input = InterleavedSlice::new(&self.samples, 1, len).ok()?;
                r.process_all(&input, len, None).ok()
            });
        match resampled {
            Some(out) => {
                let gain = rate_in as f32 / rate_out as f32;
                let mut data = out.take_data();
                data.iter_mut().for_each(|v| *v *= gain);
                data
            }
            // Unreachable for valid rates; keep the IR rather than failing.
            None => self.samples.clone(),
        }
    }

    /// The IR ready for a [`Convolver`](super::Convolver) at `sample_rate`:
    /// resampled, cut to [`CUT_SECS`] with a [`FADE_SECS`] raised-cosine
    /// fade-out (only when it is longer), and energy-normalised: the sum of
    /// squares is 1 at [`NORM_RATE`] (`NORM_RATE / sample_rate` at other
    /// rates, the same frequency response), so changing IR or sample rate
    /// does not jump in level. A silent IR stays silent.
    pub fn prepared(&self, sample_rate: f32) -> Vec<f32> {
        let mut h = self.resampled(sample_rate);
        let sr = if sample_rate.is_finite() && sample_rate >= 1.0 {
            sample_rate
        } else {
            self.sample_rate
        };

        let max_len = (CUT_SECS * sr).round() as usize;
        if h.len() > max_len {
            h.truncate(max_len);
            let fade = ((FADE_SECS * sr).round() as usize).clamp(1, max_len.max(1));
            let start = h.len() - fade.min(h.len());
            for (i, v) in h[start..].iter_mut().enumerate() {
                let t = (i + 1) as f32 / fade as f32;
                *v *= 0.5 * (1.0 + (std::f32::consts::PI * t).cos());
            }
        }

        let energy: f64 = h.iter().map(|&v| (v as f64) * (v as f64)).sum();
        if energy > 0.0 && energy.is_finite() {
            let target = NORM_RATE as f64 / sr as f64;
            let g = (target / energy).sqrt() as f32;
            h.iter_mut().for_each(|v| *v *= g);
        }
        h
    }
}
