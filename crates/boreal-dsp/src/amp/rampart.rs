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
use crate::amp::forge::{
    FADE_MS, OVERSAMPLING, PI_HZ, POWER_OS, SMOOTH_MS, XFMR_HZ, fixed_latency,
};
use crate::amp::{Cascade, PowerAmp, PowerVoice, Stage, ToneStack, ToneStackValues};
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

pub struct Rampart {
    /// Rhythm, lead.
    channels: [Channel; 2],
    lead: bool,
    /// Share of the lead channel, and the samples left in the crossfade.
    mix: Smoother,
    fading: usize,
    balance: Balance<2>,
    fade_len: usize,
    scratch: Vec<f32>,
    os: Oversampler,
    tone: ToneStack,
    power: PowerAmp,
    power_os: Oversampler,
    pi_lp: [OnePole; 2],
    xfmr: [OnePole; 2],
    latency: usize,
}

impl Rampart {
    pub fn new() -> Self {
        let mut r = Self {
            channels: [
                Channel::new(&RHYTHM, OUT_DB[0]),
                Channel::new(&LEAD, OUT_DB[1]),
            ],
            lead: true,
            mix: Smoother::new(FADE_MS),
            fading: 0,
            balance: Balance::new(),
            fade_len: 0,
            scratch: Vec::new(),
            os: Oversampler::new(OVERSAMPLING),
            tone: ToneStack::new(ToneStackValues::RAMPART),
            power: PowerAmp::with_voice(POWER),
            power_os: Oversampler::new(POWER_OS),
            pi_lp: [OnePole::default(); 2],
            xfmr: [OnePole::default(); 2],
            latency: 0,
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
        self.channels[0].set(pre, lift);
        self.channels[1].set(taper(LEAD_RANGE_DB, s.lead_pre).0, 0.0);
        self.tone.set(s.low, s.mid, s.high);
        let post = if s.lead { s.lead_post } else { s.rhythm_post };
        self.power.set(s.presence, s.resonance, post);
        self.balance
            .set([s.rhythm_post, s.lead_post], s.lead as usize);
        if s.lead != self.lead {
            if self.fading == 0 {
                // The channel coming in was at rest.
                self.channels[s.lead as usize].reset();
            }
            self.lead = s.lead;
            self.mix.set_target(s.lead as u8 as f32);
            self.fading = self.fade_len;
            self.balance.start();
        }
    }

    /// Samples whose power-amp loop did not converge (should stay 0).
    pub fn power_solver_failures(&self) -> u64 {
        self.power.solver_failures()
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
        self.channels.iter_mut().for_each(|c| c.prepare(rate));
        self.mix.prepare(rate);
        self.balance.prepare(rate);
        self.fade_len = (FADE_MS * 0.001 * rate).round() as usize;
        self.scratch = vec![0.0; max_block * OVERSAMPLING];
        self.os.prepare(sample_rate, max_block);
        self.tone.prepare(rate);
        self.power.prepare(rate * POWER_OS as f32);
        self.power_os.prepare(rate, max_block * OVERSAMPLING);
        self.pi_lp.iter_mut().for_each(|f| f.set(PI_HZ, rate));
        self.xfmr.iter_mut().for_each(|f| f.set(XFMR_HZ, rate));
        self.latency = fixed_latency(&self.os, &self.power_os, rate);
        self.reset();
    }

    fn reset(&mut self) {
        self.channels.iter_mut().for_each(Channel::reset);
        self.mix.snap(self.lead as u8 as f32);
        self.fading = 0;
        self.os.reset();
        self.tone.reset();
        self.power.reset();
        self.power_os.reset();
        for f in self.pi_lp.iter_mut().chain(&mut self.xfmr) {
            f.reset();
        }
    }

    fn process(&mut self, buf: &mut [f32]) {
        let Self {
            channels,
            lead,
            mix,
            fading,
            balance,
            scratch,
            os,
            tone,
            power,
            power_os,
            pi_lp: [pi0, pi1],
            xfmr: [tr0, tr1],
            ..
        } = self;
        os.process(buf, |hi| {
            // Both channels for what is left of a crossfade, then one.
            let (both, alone) = hi.split_at_mut((*fading).min(hi.len()));
            *fading -= both.len();
            if !both.is_empty() {
                let other = &mut scratch[..both.len()];
                other.copy_from_slice(both);
                let [rhythm, lead] = channels;
                rhythm.process(both);
                lead.process(other);
                balance.both(0, 1, both, other);
                for (r, l) in both.iter_mut().zip(other) {
                    *r += (*l - *r) * mix.next();
                }
            }
            if !alone.is_empty() {
                channels[*lead as usize].process(alone);
                balance.alone(*lead as usize, alone);
            }
            for v in hi.iter_mut() {
                *v = pi1.lowpass(pi0.lowpass(tone.tick(*v) + ANTI_DENORMAL));
            }
            power_os.process(hi, |hh| {
                for v in hh.iter_mut() {
                    *v = power.tick(*v);
                }
            });
            for v in hi.iter_mut() {
                *v = tr1.lowpass(tr0.lowpass(*v + ANTI_DENORMAL));
            }
        });
        for x in buf.iter_mut() {
            if x.abs() < 1e-18 {
                *x = 0.0;
            }
        }
    }

    fn latency(&self) -> usize {
        self.latency
    }
}
