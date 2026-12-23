//! Cabinet: impulse-response loading, zero-latency convolution, and the
//! [`Cab`] processor with its embedded default IR (a 4x12 of 12-inch guitar
//! speakers, dynamic mic; see `ASSETS.md` for its source and licence).

pub mod convolver;
pub mod ir;
pub mod mic;

pub use convolver::Convolver;
pub use ir::{Ir, IrError};
pub use mic::MicSettings;

use crate::Mono;
use crate::util::{Smoother, db_to_gain};

/// The default cabinet IR, embedded in the binary.
const DEFAULT_IR_WAV: &[u8] =
    include_bytes!("../../../../assets/ir/4x12-v30/4x12-v30-dyn-even.wav");

/// LEVEL range, in dB.
pub const LEVEL_MIN_DB: f32 = -24.0;
pub const LEVEL_MAX_DB: f32 = 12.0;
/// LEVEL smoothing (the house parameter ramp).
const LEVEL_SMOOTH_MS: f32 = 20.0;
/// Crossfade between the cabinet and the dry signal when `on` changes.
const BYPASS_FADE_MS: f32 = 5.0;
/// Dry copy kept on the stack while the convolver works in place.
const CHUNK: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct CabSettings {
    /// Cabinet in the signal path; off passes the input through unchanged.
    pub on: bool,
    /// Output level of the cabinet, -24..+12 dB (not applied when off).
    pub level_db: f32,
    /// Place of the microphone in front of the cabinet. Settings saved before
    /// it could move read as the recorded place.
    #[cfg_attr(feature = "serde", serde(default))]
    pub mic: MicSettings,
}

impl Default for CabSettings {
    fn default() -> Self {
        Self {
            on: true,
            level_db: 0.0,
            mic: MicSettings::default(),
        }
    }
}

/// Cabinet simulation: convolution with the current IR (the embedded 4x12
/// by default, or a user IR), microphone placement, output level, and a bypass that
/// crossfades over 5 ms.
///
/// The convolver keeps running while the cabinet is off, so switching it
/// back on fades in a convolution that already has the input's history.
pub struct Cab {
    sr: f32,
    max_block: usize,
    settings: CabSettings,
    /// The IR at its own sample rate; prepared again on every `prepare`.
    ir: Ir,
    conv: Convolver,
    mic: mic::Mic,
    level: Smoother,
    /// Amount of cabinet in the output: 1 on, 0 off.
    mix: Smoother,
}

impl Cab {
    pub fn new() -> Self {
        let ir = Ir::from_wav_bytes(DEFAULT_IR_WAV).expect("embedded default IR is a valid WAV");
        let mut c = Self {
            sr: 48_000.0,
            max_block: 0,
            settings: CabSettings::default(),
            ir,
            conv: Convolver::new(&[], 0),
            mic: mic::Mic::new(),
            level: Smoother::new(LEVEL_SMOOTH_MS),
            mix: Smoother::new(BYPASS_FADE_MS),
        };
        c.prepare(48_000.0, 0);
        c
    }

    pub fn set(&mut self, s: &CabSettings) {
        self.settings = *s;
        self.mic.set(&s.mic);
        self.level.set_target(Self::level_gain(s.level_db));
        self.mix.set_target(Self::mix_target(s.on));
    }

    /// Replaces the IR with `ir`, sampled at the rate of the last
    /// [`prepare`](Mono::prepare) (it is resampled when that rate changes).
    /// Off the audio thread only: it allocates. Until the audio-thread swap
    /// arrives (with its crossfade), call it between `prepare` and `process`.
    /// Non-finite samples read as 0; an empty or silent IR is ignored and the
    /// current IR is kept.
    pub fn load_user_ir(&mut self, ir: Vec<f32>) {
        let mut samples = ir;
        samples
            .iter_mut()
            .filter(|v| !v.is_finite())
            .for_each(|v| *v = 0.0);
        if samples.iter().all(|&v| v == 0.0) {
            return;
        }
        self.ir = Ir {
            samples,
            sample_rate: self.sr,
        };
        self.conv = Convolver::new(&self.ir.prepared(self.sr), self.max_block);
    }

    fn level_gain(level_db: f32) -> f32 {
        let db = if level_db.is_finite() {
            level_db.clamp(LEVEL_MIN_DB, LEVEL_MAX_DB)
        } else {
            0.0
        };
        db_to_gain(db)
    }

    fn mix_target(on: bool) -> f32 {
        if on { 1.0 } else { 0.0 }
    }
}

impl Default for Cab {
    fn default() -> Self {
        Self::new()
    }
}

impl Mono for Cab {
    fn prepare(&mut self, sample_rate: f32, max_block: usize) {
        self.sr = sample_rate;
        self.max_block = max_block;
        self.conv = Convolver::new(&self.ir.prepared(sample_rate), max_block);
        self.level.prepare(sample_rate);
        self.mix.prepare(sample_rate);
        let s = self.settings;
        self.mic.prepare(sample_rate, &s.mic);
        self.level.snap(Self::level_gain(s.level_db));
        self.mix.snap(Self::mix_target(s.on));
    }

    fn reset(&mut self) {
        self.conv.reset();
        self.mic.reset();
    }

    fn process(&mut self, buf: &mut [f32]) {
        let mut dry = [0.0f32; CHUNK];
        for chunk in buf.chunks_mut(CHUNK) {
            let dry = &mut dry[..chunk.len()];
            dry.copy_from_slice(chunk);
            self.conv.process(chunk);
            self.mic.process(chunk);
            for (y, &x) in chunk.iter_mut().zip(dry.iter()) {
                let g = self.level.next();
                let m = self.mix.next();
                // m = 0 gives exactly `x`: the bypass is bit-transparent.
                *y = x + m * (g * *y - x);
            }
        }
    }
}
