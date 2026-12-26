//! SOVEREIGN: British one-channel amp with a master volume and two inputs.
//!
//! ```text
//!        +------------------------------- 4x oversampled -------------------------------+
//! I  --> | V1 -> low shelf --+ 10 ms                                                    |
//! II --> | ------ pad -------+ fade --> GAIN -> V2 (cold) -> V3 -> follower --+          |
//!        |                                                                   v          |
//!        |                                    +------ 8x ------+                        |
//! y  <-- | <--------------------------------- | MASTER, power  | <------ tone stack     |
//!        |                                    +----------------+                        |
//!        +------------------------------------------------------------------------------+
//! ```
//!
//! What sets it apart from the other amps:
//! - few stages: GAIN goes from almost clean to a medium gain, and even up
//!   high a soft pick or the guitar's volume cleans it up;
//! - V2 is biased so cold that it cuts one half-wave early: that is the bark;
//! - the bright cap across GAIN is a large one. It lets the highs around the
//!   pot, so the amp gets brighter, not duller, as GAIN comes down;
//! - a tone stack that hardly dips the mids ([`ToneStackValues::SOVEREIGN`]);
//! - a power stage with little feedback: it gives in early and softly, so
//!   MASTER is a tone knob too.
//!
//! Input II skips the first stage and its low shelf: less gain, more lows.
//!
//! Oversampling, the roll-offs around the power amp and so the latency are
//! FORGE's.

use crate::Mono;
use crate::amp::cascade::st;
use crate::amp::forge::{FADE_MS, OVERSAMPLING, fixed_latency};
use crate::amp::output::{Halves, Output, flush};
use crate::amp::ramp::Ramp;
use crate::amp::{Cascade, PowerVoice, Stage, ToneStack, ToneStackValues};
use crate::oversample::Oversampler;
use crate::util::{OnePole, Smoother, db_to_gain};

const ANTI_DENORMAL: f32 = 1e-20;

/// V1, input I only: its small cathode cap already leaves lows behind.
const FIRST: [Stage; 1] = [st(230.0, -8.0, 0.0, 0.4, 0.0)];
/// The resistor and the small cap after V1.
const SHELF_HZ: f32 = 420.0;
const SHELF_DB: f32 = -13.0;
/// V2, V3 and the follower, after GAIN.
const REST: [Stage; 3] = [
    st(0.0, 0.0, 35.0, -0.9, 11_000.0),
    st(0.0, 0.0, 14.0, 0.5, 12_000.0),
    st(0.0, 0.0, 0.0, 0.3, 0.0),
];
/// Input II against input I: the gain of the stage it skips, dB.
const LOW_INPUT_DB: f32 = -18.0;
/// Range of GAIN, dB: `range * (1 - knob / 10)^2` of attenuation, an audio
/// taper.
const GAIN_RANGE_DB: f32 = 45.0;
/// The pot and its bright cap: 1 / (2 pi 1 MOhm 1 nF), Hz.
const BRIGHT_HZ: f32 = 159.0;
/// Level into the power amp, dB, and of the effects loop over the preamp's:
/// around -12 dBFS peak.
const POWER_DRIVE_DB: f32 = -4.0;
const SEND_DB: f32 = -10.0;
/// The amp has no RESONANCE knob: a little of the speaker's own.
const RESONANCE: f32 = 3.0;

/// Little feedback, an early and deep sag.
const POWER: PowerVoice = PowerVoice {
    loop_gain: 1.4,
    presence_hz: 2_500.0,
    resonance_hz: 105.0,
    sag_db: 3.5,
    sag_knee: 0.3,
    crossover: 0.0,
};

/// Knobs 0..10.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct SovereignSettings {
    /// Input I, high gain; input II when false.
    pub high: bool,
    pub gain: f32,
    pub master: f32,
    pub bass: f32,
    pub middle: f32,
    pub treble: f32,
    pub presence: f32,
}

impl Default for SovereignSettings {
    fn default() -> Self {
        Self {
            high: true,
            gain: 7.0,
            master: 5.0,
            bass: 5.0,
            middle: 6.0,
            treble: 6.0,
            presence: 5.0,
        }
    }
}

/// Everything up to the effects loop, at the oversampled rate.
struct Preamp {
    first: Cascade,
    shelf: OnePole,
    floor: f32,
    pad: f32,
    /// Share of input I.
    high: f32,
    mix: Smoother,
    gain: Ramp,
    /// The bright cap and the GAIN it was last set for.
    bright: OnePole,
    bright_at: f32,
    rate: f32,
    rest: Cascade,
    tone: ToneStack,
    /// Input II, for the crossfade.
    scratch: Vec<f32>,
}

impl Preamp {
    fn process(&mut self, hi: &mut [f32]) {
        let direct = &mut self.scratch[..hi.len()];
        direct.copy_from_slice(hi);
        self.first.process(hi, |_| {});
        for (v, d) in hi.iter_mut().zip(direct) {
            let high = self.shelf.highpass(*v + ANTI_DENORMAL);
            let one = high + (*v - high) * self.floor;
            let two = *d * self.pad;
            let u = two + (one - two) * self.mix.next();

            // A pot with a cap from its top to its wiper: `g` in the lows,
            // towards 1 above `BRIGHT_HZ / (1 - g)`.
            let g = self.gain.next();
            if g != self.bright_at {
                self.bright_at = g;
                let hz = BRIGHT_HZ / (g * (1.0 - g)).max(1e-3);
                self.bright.set(hz, self.rate);
            }
            *v = u * g + (1.0 - g) * self.bright.highpass(u + ANTI_DENORMAL);
        }
        self.rest.process(hi, |_| {});
        for v in hi.iter_mut() {
            *v = self.tone.tick(*v);
        }
    }
}

pub struct Sovereign {
    pre: Preamp,
    os: Oversampler,
    /// The power amps: the left one, or the only one, then the right.
    outputs: [Output; 2],
    latency: usize,
    loop_latency: usize,
}

impl Sovereign {
    pub fn new() -> Self {
        let mut r = Self {
            pre: Preamp {
                first: Cascade::new(&FIRST),
                shelf: OnePole::default(),
                floor: db_to_gain(SHELF_DB),
                pad: db_to_gain(LOW_INPUT_DB),
                high: 1.0,
                mix: Smoother::new(FADE_MS),
                gain: Ramp::new(),
                bright: OnePole::default(),
                bright_at: f32::NAN,
                rate: 0.0,
                rest: Cascade::new(&REST),
                tone: ToneStack::new(ToneStackValues::SOVEREIGN),
                scratch: Vec::new(),
            },
            os: Oversampler::new(OVERSAMPLING),
            outputs: std::array::from_fn(|_| Output::new(POWER, POWER_DRIVE_DB, SEND_DB)),
            latency: 0,
            loop_latency: 0,
        };
        r.set(&SovereignSettings::default());
        r.prepare(48_000.0, 0);
        r
    }

    /// Once per block. Knobs ramp over 20 ms; a change of input crossfades
    /// over 10 ms. Before `prepare`, everything snaps there instead.
    pub fn set(&mut self, s: &SovereignSettings) {
        let left = 1.0 - s.gain.clamp(0.0, 10.0) / 10.0;
        let p = &mut self.pre;
        p.gain.set(db_to_gain(-GAIN_RANGE_DB * left.powi(2)));
        p.high = s.high as u8 as f32;
        p.mix.set_target(p.high);
        p.tone.set(s.bass, s.middle, s.treble);
        for o in &mut self.outputs {
            o.set(s.presence, RESONANCE, s.master);
        }
    }

    /// Samples whose power-amp loop did not converge (should stay 0).
    pub fn power_solver_failures(&self) -> u64 {
        self.outputs.iter().map(Output::solver_failures).sum()
    }
}

impl Default for Sovereign {
    fn default() -> Self {
        Self::new()
    }
}

impl Mono for Sovereign {
    fn prepare(&mut self, sample_rate: f32, max_block: usize) {
        let rate = sample_rate * OVERSAMPLING as f32;
        let pre = &mut self.pre;
        pre.rate = rate;
        pre.first.prepare(rate);
        pre.shelf.set(SHELF_HZ, rate);
        pre.mix.prepare(rate);
        pre.gain.prepare(rate);
        pre.bright_at = f32::NAN;
        pre.rest.prepare(rate);
        pre.tone.prepare(rate);
        pre.scratch = vec![0.0; max_block * OVERSAMPLING];
        self.os.prepare(sample_rate, max_block);
        for o in &mut self.outputs {
            o.prepare(sample_rate, max_block);
        }
        (self.latency, self.loop_latency) = fixed_latency(&self.os, &self.outputs[0], rate);
        self.reset();
    }

    fn reset(&mut self) {
        let pre = &mut self.pre;
        pre.first.reset();
        pre.shelf.reset();
        pre.mix.snap(pre.high);
        pre.gain.reset();
        pre.bright.reset();
        pre.rest.reset();
        pre.tone.reset();
        self.os.reset();
        self.outputs.iter_mut().for_each(Output::reset);
    }

    fn process(&mut self, buf: &mut [f32]) {
        let Self {
            pre, os, outputs, ..
        } = self;
        let [output, _] = outputs;
        // Does nothing before `prepare`; splits blocks longer than `max_block`.
        os.process(buf, |hi| {
            pre.process(hi);
            output.process_inside(hi);
        });
        flush(buf);
    }

    fn latency(&self) -> usize {
        self.latency
    }
}

impl Halves for Sovereign {
    fn preamp(&mut self, buf: &mut [f32]) {
        let Self {
            pre, os, outputs, ..
        } = self;
        os.process(buf, |hi| pre.process(hi));
        buf.iter_mut().for_each(|v| *v *= outputs[0].send);
        flush(buf);
    }

    fn outputs(&mut self) -> &mut [Output; 2] {
        &mut self.outputs
    }

    fn loop_latency(&self) -> usize {
        self.loop_latency
    }
}
