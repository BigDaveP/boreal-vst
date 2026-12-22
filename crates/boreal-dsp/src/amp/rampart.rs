//! RAMPART: two-channel American high-gain amp, tight lows, forward mids.
//!
//! ```text
//!       +------------------------------ 4x oversampled ------------------------------+
//! x --> | rhythm (4 stages) \ 10 ms                            +------ 8x ------+    | --> y
//!       | lead   (6 stages) / crossfade --> tone stack ------> | POST, power amp |   |
//!       +----------------------------------------------------------------------------+
//! ```
//!
//! What sets it apart from FORGE:
//! - the lows are lowered by a shelf, not removed, before the first stage
//!   that saturates: palm mutes stay short without thinning out;
//! - a cold-biased stage in the middle of the lead channel, whose one-sided
//!   clipping gives the grain;
//! - six stages that each clip a little rather than four that clip a lot;
//! - a tone stack with a shallow mid dip ([`ToneStackValues::RAMPART`]);
//! - a firm supply (little sag) and a cold power stage.
//!
//! LOW, MID, HIGH, RESONANCE and PRESENCE are shared by the channels; each
//! has its own PRE and POST. CRUNCH adds gain to the rhythm channel, BRIGHT
//! a treble lift that fades as RHYTHM PRE goes up.
//!
//! Oversampling, the roll-offs around the power amp and so the latency are
//! FORGE's.

use crate::Mono;
use crate::amp::balance::Balance;
use crate::amp::forge::{FADE_MS, OVERSAMPLING, SMOOTH_MS, fixed_latency};
use crate::amp::output::{Halves, Output, flush};
use crate::amp::{Cascade, PowerVoice, Stage, ToneStack, ToneStackValues};
use crate::oversample::Oversampler;
use crate::util::{OnePole, Smoother, db_to_gain};

const ANTI_DENORMAL: f32 = 1e-20;

const fn st(shelf_hz: f32, shelf_db: f32, drive_db: f32, bias: f32, lp_hz: f32) -> Stage {
    Stage {
        shelf_hz,
        shelf_db,
        drive_db,
        bias,
        lp_hz,
    }
}

const RHYTHM: [Stage; 4] = [
    st(0.0, 0.0, 0.0, 0.4, 0.0),
    st(120.0, -10.0, 26.0, 0.5, 10_000.0),
    st(0.0, 0.0, 10.0, 0.5, 9_000.0),
    st(0.0, 0.0, 4.0, 0.3, 8_000.0),
];
const LEAD: [Stage; 6] = [
    st(0.0, 0.0, 0.0, 0.4, 0.0),
    st(220.0, -20.0, 28.0, 0.5, 12_000.0),
    st(0.0, 0.0, 10.0, -0.9, 12_000.0),
    st(0.0, 0.0, 14.0, 0.5, 11_000.0),
    st(0.0, 0.0, 8.0, 0.3, 11_000.0),
    st(0.0, 0.0, 2.0, 0.3, 10_000.0),
];
/// Range of the PRE knobs, dB: `range * (1 - knob / 10)^2` of attenuation,
/// an audio taper.
const RHYTHM_RANGE_DB: f32 = 50.0;
const LEAD_RANGE_DB: f32 = 80.0;
/// Gain CRUNCH adds: off, the channel keeps this much in reserve.
const CRUNCH_DB: f32 = 12.0;
const BRIGHT_DB: f32 = 6.0;
const BRIGHT_HZ: f32 = 1_800.0;
/// Level into the power amp, per channel (rhythm, lead), dB.
const OUT_DB: [f32; 2] = [-4.0, -4.0];
/// Level of the effects loop over the preamp's, dB: around -12 dBFS peak.
const SEND_DB: f32 = -6.0;

const POWER: PowerVoice = PowerVoice {
    loop_gain: 4.0,
    presence_hz: 3_000.0,
    resonance_hz: 90.0,
    sag_db: 1.5,
    sag_knee: 0.5,
    crossover: 0.2,
};

/// Knobs 0..10.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct RampartSettings {
    /// Lead channel; rhythm when false.
    pub lead: bool,
    pub rhythm_pre: f32,
    pub rhythm_post: f32,
    pub crunch: bool,
    pub bright: bool,
    pub lead_pre: f32,
    pub lead_post: f32,
    pub low: f32,
    pub mid: f32,
    pub high: f32,
    pub resonance: f32,
    pub presence: f32,
}

impl Default for RampartSettings {
    fn default() -> Self {
        Self {
            lead: true,
            rhythm_pre: 6.0,
            rhythm_post: 5.0,
            crunch: true,
            bright: false,
            lead_pre: 6.0,
            lead_post: 5.0,
            low: 5.0,
            mid: 5.0,
            high: 5.0,
            resonance: 5.0,
            presence: 5.0,
        }
    }
}

/// One channel: its stages and its PRE knob.
struct Channel {
    cascade: Cascade,
    /// PRE and the bright cap's extra treble, linear: targets, then ramps.
    targets: [f32; 2],
    pot: Smoother,
    lift: Smoother,
    bright: OnePole,
    out: f32,
}

impl Channel {
    fn new(stages: &[Stage], out_db: f32) -> Self {
        Self {
            cascade: Cascade::new(stages),
            targets: [1.0, 0.0],
            pot: Smoother::new(SMOOTH_MS),
            lift: Smoother::new(SMOOTH_MS),
            bright: OnePole::default(),
            out: db_to_gain(out_db),
        }
    }

    fn set(&mut self, pot_db: f32, lift: f32) {
        self.targets = [db_to_gain(pot_db), lift];
        self.pot.set_target(self.targets[0]);
        self.lift.set_target(self.targets[1]);
    }

    fn prepare(&mut self, rate: f32) {
        self.cascade.prepare(rate);
        self.pot.prepare(rate);
        self.lift.prepare(rate);
        self.bright.set(BRIGHT_HZ, rate);
        self.reset();
    }

    /// Clears the state and snaps the knobs to their targets.
    fn reset(&mut self) {
        self.cascade.reset();
        self.bright.reset();
        self.pot.snap(self.targets[0]);
        self.lift.snap(self.targets[1]);
    }

    fn process(&mut self, buf: &mut [f32]) {
        let Self {
            cascade,
            pot,
            lift,
            bright,
            out,
            ..
        } = self;
        cascade.process(buf, |buf| {
            for v in buf.iter_mut() {
                let u = *v * pot.next();
                *v = u + lift.next() * bright.highpass(u + ANTI_DENORMAL);
            }
        });
        for v in buf.iter_mut() {
            *v *= *out;
        }
    }
}

/// Everything up to the tone stack, at the oversampled rate.
struct Preamps {
    /// Rhythm, lead.
    channels: [Channel; 2],
    lead: bool,
    /// Share of the lead channel, and the samples left in the crossfade.
    mix: Smoother,
    fading: usize,
    fade_len: usize,
    balance: Balance<2>,
    scratch: Vec<f32>,
    tone: ToneStack,
}

impl Preamps {
    fn process(&mut self, hi: &mut [f32]) {
        // Both channels for what is left of a crossfade, then one.
        let (both, alone) = hi.split_at_mut(self.fading.min(hi.len()));
        self.fading -= both.len();
        if !both.is_empty() {
            let other = &mut self.scratch[..both.len()];
            other.copy_from_slice(both);
            let [rhythm, lead] = &mut self.channels;
            rhythm.process(both);
            lead.process(other);
            self.balance.both(0, 1, both, other);
            for (r, l) in both.iter_mut().zip(other) {
                *r += (*l - *r) * self.mix.next();
            }
        }
        if !alone.is_empty() {
            self.channels[self.lead as usize].process(alone);
            self.balance.alone(self.lead as usize, alone);
        }
        for v in hi.iter_mut() {
            *v = self.tone.tick(*v);
        }
    }
}

pub struct Rampart {
    pre: Preamps,
    os: Oversampler,
    /// The power amps: the left one, or the only one, then the right.
    outputs: [Output; 2],
    latency: usize,
    loop_latency: usize,
}

impl Rampart {
    pub fn new() -> Self {
        let mut r = Self {
            pre: Preamps {
                channels: [
                    Channel::new(&RHYTHM, OUT_DB[0]),
                    Channel::new(&LEAD, OUT_DB[1]),
                ],
                lead: true,
                mix: Smoother::new(FADE_MS),
                fading: 0,
                fade_len: 0,
                balance: Balance::new(),
                scratch: Vec::new(),
                tone: ToneStack::new(ToneStackValues::RAMPART),
            },
            os: Oversampler::new(OVERSAMPLING),
            outputs: std::array::from_fn(|_| Output::new(POWER, 0.0, SEND_DB)),
            latency: 0,
            loop_latency: 0,
        };
        r.set(&RampartSettings::default());
        r.prepare(48_000.0, 0);
        r
    }

    /// Once per block. Knobs ramp over 20 ms; a channel change crossfades
    /// over 10 ms. Before `prepare`, everything snaps there instead.
    pub fn set(&mut self, s: &RampartSettings) {
        let taper = |range: f32, knob: f32| {
            let left = 1.0 - knob.clamp(0.0, 10.0) / 10.0;
            (-range * left * left, left)
        };
        let (pre, left) = taper(RHYTHM_RANGE_DB, s.rhythm_pre);
        let pre = if s.crunch { pre } else { pre - CRUNCH_DB };
        let lift = if s.bright {
            (db_to_gain(BRIGHT_DB) - 1.0) * left
        } else {
            0.0
        };
        let p = &mut self.pre;
        p.channels[0].set(pre, lift);
        p.channels[1].set(taper(LEAD_RANGE_DB, s.lead_pre).0, 0.0);
        p.tone.set(s.low, s.mid, s.high);
        let post = if s.lead { s.lead_post } else { s.rhythm_post };
        for o in &mut self.outputs {
            o.set(s.presence, s.resonance, post);
        }
        p.balance.set([s.rhythm_post, s.lead_post], s.lead as usize);
        if s.lead != p.lead {
            if p.fading == 0 {
                // The channel coming in was at rest.
                p.channels[s.lead as usize].reset();
            }
            p.lead = s.lead;
            p.mix.set_target(s.lead as u8 as f32);
            p.fading = p.fade_len;
            p.balance.start();
        }
    }

    /// Samples whose power-amp loop did not converge (should stay 0).
    pub fn power_solver_failures(&self) -> u64 {
        self.outputs.iter().map(Output::solver_failures).sum()
    }
}

impl Default for Rampart {
    fn default() -> Self {
        Self::new()
    }
}

impl Mono for Rampart {
    fn prepare(&mut self, sample_rate: f32, max_block: usize) {
        let rate = sample_rate * OVERSAMPLING as f32;
        let pre = &mut self.pre;
        pre.channels.iter_mut().for_each(|c| c.prepare(rate));
        pre.mix.prepare(rate);
        pre.balance.prepare(rate);
        pre.fade_len = (FADE_MS * 0.001 * rate).round() as usize;
        pre.scratch = vec![0.0; max_block * OVERSAMPLING];
        pre.tone.prepare(rate);
        self.os.prepare(sample_rate, max_block);
        for o in &mut self.outputs {
            o.prepare(sample_rate, max_block);
        }
        (self.latency, self.loop_latency) = fixed_latency(&self.os, &self.outputs[0], rate);
        self.reset();
    }

    fn reset(&mut self) {
        let pre = &mut self.pre;
        pre.channels.iter_mut().for_each(Channel::reset);
        pre.mix.snap(pre.lead as u8 as f32);
        pre.fading = 0;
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
        // Each stage runs over the whole oversampled block in turn.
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

impl Halves for Rampart {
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
