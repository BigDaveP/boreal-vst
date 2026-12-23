//! REGENT: American two-mode amp whose tone stack comes before the gain.
//!
//! ```text
//!       +----------------------------------- 4x oversampled -----------------------------------+
//! x --> | V1 -> tone stack -> VOLUME -> V2 --+------------- rhythm -------------+               |
//!       |                                    +-> LEAD DRIVE -> V3 -> V4 -> LEAD MASTER          |
//!       |                                                                       | 10 ms fade    |
//!       |          +------ 8x ------+                                           v               |
//! y <-- | <------- |   power amp    | <--- 5-band EQ <--- DEEP <--- V5 <--- MASTER              |
//!       +--------------------------------------------------------------------------------------+
//! ```
//!
//! What sets it apart from FORGE and RAMPART:
//! - BASS, MIDDLE and TREBLE shape what saturates. At its usual settings
//!   (BASS around 2) the lows reach the gain stages far below the highs: a
//!   sharp pick attack. BASS up high goes flabby, as on the real circuit;
//!   TREBLE is a gain knob as much as a tone knob;
//! - the body comes back after the saturation, from the graphic EQ and DEEP;
//! - the lead mode adds two stages to the rhythm mode, which share
//!   everything else, VOLUME and MASTER included;
//! - MASTER sits before the last stage and the effects loop.
//!
//! BRIGHT is a cap across VOLUME: it fades as VOLUME goes up. SHIFT lifts
//! the upper mids into the lead stages, so it only acts in the lead mode.
//!
//! Oversampling, the roll-offs around the power amp and so the latency are
//! FORGE's.

use crate::Mono;
use crate::amp::forge::{FADE_MS, OVERSAMPLING, SMOOTH_MS, fixed_latency};
use crate::amp::geq::Geq;
use crate::amp::output::{Halves, Output, flush};
use crate::amp::power::master_gain;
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

/// V1, then the tone stack and VOLUME, then V2.
const FRONT: [Stage; 2] = [
    st(0.0, 0.0, 0.0, 0.4, 0.0),
    st(0.0, 0.0, 37.0, 0.4, 8_000.0),
];
/// V3 and V4, between LEAD DRIVE and LEAD MASTER.
const LEAD: [Stage; 2] = [
    st(600.0, -6.0, 16.0, 0.4, 9_000.0),
    st(0.0, 0.0, 17.0, 0.3, 9_000.0),
];
/// V5, after MASTER.
const LAST: [Stage; 1] = [st(0.0, 0.0, 6.0, 0.4, 12_000.0)];

/// Range of VOLUME and LEAD DRIVE, dB: `range * (1 - knob / 10)^3` of
/// attenuation, an audio taper.
const VOLUME_RANGE_DB: f32 = 60.0;
const DRIVE_RANGE_DB: f32 = 70.0;
/// Treble lift of BRIGHT at VOLUME 0, dB (fades to 0 at 10).
const BRIGHT_DB: f32 = 11.0;
const BRIGHT_HZ: f32 = 2_000.0;
const SHIFT_DB: f32 = 5.0;
const SHIFT_HZ: f32 = 1_500.0;
/// Lows DEEP adds after the saturation.
const DEEP_DB: f32 = 6.0;
const DEEP_HZ: f32 = 110.0;
/// Level of the lead mode over the rhythm mode, LEAD MASTER at 10, dB.
const LEAD_DB: f32 = -0.2;
/// MASTER at 10, over the power amps' masters, dB: leaves V5 room.
const MASTER_DB: f32 = -8.0;
/// Level into the power amp, dB, and of the effects loop over the preamp's:
/// around -12 dBFS peak.
const POWER_DRIVE_DB: f32 = 12.4;
const SEND_DB: f32 = 2.0;
/// The power amp's own controls, which the amp has no knob for.
const POWER_MASTER: f32 = 5.0;
const RESONANCE: f32 = 2.5;

/// A larger, softer sag than FORGE's.
const POWER: PowerVoice = PowerVoice {
    loop_gain: 3.5,
    presence_hz: 3_000.0,
    resonance_hz: 95.0,
    sag_db: 3.5,
    sag_knee: 0.35,
    crossover: 0.0,
};

/// Knobs 0..10.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct RegentSettings {
    /// Lead mode; rhythm when false.
    pub lead: bool,
    pub volume: f32,
    pub treble: f32,
    pub bass: f32,
    pub middle: f32,
    pub master: f32,
    pub lead_drive: f32,
    pub lead_master: f32,
    pub presence: f32,
    pub bright: bool,
    pub shift: bool,
    pub deep: bool,
    pub geq_on: bool,
    /// -12..+12 dB, at [`GEQ_HZ`](crate::amp::GEQ_HZ).
    pub geq_db: [f32; 5],
}

impl Default for RegentSettings {
    fn default() -> Self {
        Self {
            lead: true,
            volume: 7.0,
            treble: 7.0,
            bass: 2.0,
            middle: 4.0,
            master: 4.0,
            lead_drive: 6.5,
            lead_master: 5.0,
            presence: 5.0,
            bright: false,
            shift: false,
            deep: false,
            geq_on: true,
            geq_db: [5.0, 0.0, -5.0, 2.5, 5.0],
        }
    }
}

/// A knob or a switch, smoothed; it snaps to its target on reset.
#[derive(Clone, Copy, Debug)]
struct Ramp {
    target: f32,
    now: Smoother,
}

impl Ramp {
    fn new() -> Self {
        Self {
            target: 0.0,
            now: Smoother::new(SMOOTH_MS),
        }
    }

    fn set(&mut self, v: f32) {
        self.target = v;
        self.now.set_target(v);
    }

    fn prepare(&mut self, rate: f32) {
        self.now.prepare(rate);
    }

    fn reset(&mut self) {
        self.now.snap(self.target);
    }

    #[inline]
    fn next(&mut self) -> f32 {
        self.now.next()
    }
}

/// The two stages of the lead mode and their knobs.
struct Lead {
    drive: Ramp,
    shift: Ramp,
    shift_hp: OnePole,
    cascade: Cascade,
    master: Ramp,
}

impl Lead {
    fn prepare(&mut self, rate: f32) {
        self.drive.prepare(rate);
        self.shift.prepare(rate);
        self.shift_hp.set(SHIFT_HZ, rate);
        self.cascade.prepare(rate);
        self.master.prepare(rate);
        self.reset();
    }

    fn reset(&mut self) {
        self.drive.reset();
        self.shift.reset();
        self.shift_hp.reset();
        self.cascade.reset();
        self.master.reset();
    }

    fn process(&mut self, buf: &mut [f32]) {
        for v in buf.iter_mut() {
            let u = *v * self.drive.next();
            *v = u + self.shift.next() * self.shift_hp.highpass(u + ANTI_DENORMAL);
        }
        self.cascade.process(buf, |_| {});
        for v in buf.iter_mut() {
            *v *= self.master.next();
        }
    }
}

/// Everything up to the effects loop, at the oversampled rate.
struct Preamp {
    front: Cascade,
    tone: ToneStack,
    volume: Ramp,
    bright: Ramp,
    bright_hp: OnePole,
    lead: Lead,
    lead_on: bool,
    /// Share of the lead mode, and the samples left in the crossfade.
    mix: Smoother,
    fading: usize,
    fade_len: usize,
    scratch: Vec<f32>,
    master: Ramp,
    last: Cascade,
    deep: Ramp,
    deep_lp: OnePole,
    geq: Geq,
}

impl Preamp {
    fn process(&mut self, hi: &mut [f32]) {
        let Self {
            front,
            tone,
            volume,
            bright,
            bright_hp,
            ..
        } = self;
        front.process(hi, |buf| {
            for v in buf.iter_mut() {
                let u = tone.tick(*v) * volume.next();
                *v = u + bright.next() * bright_hp.highpass(u + ANTI_DENORMAL);
            }
        });
        // Both modes for what is left of a crossfade, then one.
        let (both, alone) = hi.split_at_mut(self.fading.min(hi.len()));
        self.fading -= both.len();
        if !both.is_empty() {
            let lead = &mut self.scratch[..both.len()];
            lead.copy_from_slice(both);
            self.lead.process(lead);
            for (r, l) in both.iter_mut().zip(lead) {
                *r += (*l - *r) * self.mix.next();
            }
        }
        if self.lead_on && !alone.is_empty() {
            self.lead.process(alone);
        }
        for v in hi.iter_mut() {
            *v *= self.master.next();
        }
        self.last.process(hi, |_| {});
        for v in hi.iter_mut() {
            let low = self.deep_lp.lowpass(*v + ANTI_DENORMAL);
            *v = self.geq.tick(*v + self.deep.next() * low);
        }
    }

    fn ramps(&mut self) -> [&mut Ramp; 4] {
        [
            &mut self.volume,
            &mut self.bright,
            &mut self.master,
            &mut self.deep,
        ]
    }
}

pub struct Regent {
    pre: Preamp,
    os: Oversampler,
    /// The power amps: the left one, or the only one, then the right.
    outputs: [Output; 2],
    latency: usize,
    loop_latency: usize,
}

impl Regent {
    pub fn new() -> Self {
        let mut r = Self {
            pre: Preamp {
                front: Cascade::new(&FRONT),
                tone: ToneStack::new(ToneStackValues::REGENT),
                volume: Ramp::new(),
                bright: Ramp::new(),
                bright_hp: OnePole::default(),
                lead: Lead {
                    drive: Ramp::new(),
                    shift: Ramp::new(),
                    shift_hp: OnePole::default(),
                    cascade: Cascade::new(&LEAD),
                    master: Ramp::new(),
                },
                lead_on: true,
                mix: Smoother::new(FADE_MS),
                fading: 0,
                fade_len: 0,
                scratch: Vec::new(),
                master: Ramp::new(),
                last: Cascade::new(&LAST),
                deep: Ramp::new(),
                deep_lp: OnePole::default(),
                geq: Geq::new(),
            },
            os: Oversampler::new(OVERSAMPLING),
            outputs: std::array::from_fn(|_| Output::new(POWER, POWER_DRIVE_DB, SEND_DB)),
            latency: 0,
            loop_latency: 0,
        };
        r.set(&RegentSettings::default());
        r.prepare(48_000.0, 0);
        r
    }

    /// Once per block. Knobs ramp over 20 ms; a mode change crossfades over
    /// 10 ms. Before `prepare`, everything snaps there instead.
    pub fn set(&mut self, s: &RegentSettings) {
        let left = |knob: f32| 1.0 - knob.clamp(0.0, 10.0) / 10.0;
        let pot = |range: f32, knob: f32| db_to_gain(-range * left(knob).powi(3));
        // Extra gain of a boost, over the sound it is added to.
        let extra = |on: bool, db: f32| if on { db_to_gain(db) - 1.0 } else { 0.0 };
        let p = &mut self.pre;
        p.tone.set(s.bass, s.middle, s.treble);
        p.volume.set(pot(VOLUME_RANGE_DB, s.volume));
        p.bright.set(extra(s.bright, BRIGHT_DB) * left(s.volume));
        p.lead.drive.set(pot(DRIVE_RANGE_DB, s.lead_drive));
        p.lead.shift.set(extra(s.shift, SHIFT_DB));
        p.lead
            .master
            .set(master_gain(s.lead_master) * db_to_gain(LEAD_DB));
        p.master.set(master_gain(s.master) * db_to_gain(MASTER_DB));
        p.deep.set(extra(s.deep, DEEP_DB));
        p.geq.set(s.geq_on, &s.geq_db);
        for o in &mut self.outputs {
            o.set(s.presence, RESONANCE, POWER_MASTER);
        }
        if s.lead != p.lead_on {
            if s.lead && p.fading == 0 {
                // The lead stages were at rest.
                p.lead.reset();
            }
            p.lead_on = s.lead;
            p.mix.set_target(s.lead as u8 as f32);
            p.fading = p.fade_len;
        }
    }

    /// Samples whose power-amp loop did not converge (should stay 0).
    pub fn power_solver_failures(&self) -> u64 {
        self.outputs.iter().map(Output::solver_failures).sum()
    }
}

impl Default for Regent {
    fn default() -> Self {
        Self::new()
    }
}

impl Mono for Regent {
    fn prepare(&mut self, sample_rate: f32, max_block: usize) {
        let rate = sample_rate * OVERSAMPLING as f32;
        let pre = &mut self.pre;
        pre.front.prepare(rate);
        pre.tone.prepare(rate);
        pre.ramps().into_iter().for_each(|r| r.prepare(rate));
        pre.bright_hp.set(BRIGHT_HZ, rate);
        pre.lead.prepare(rate);
        pre.mix.prepare(rate);
        pre.fade_len = (FADE_MS * 0.001 * rate).round() as usize;
        pre.scratch = vec![0.0; max_block * OVERSAMPLING];
        pre.last.prepare(rate);
        pre.deep_lp.set(DEEP_HZ, rate);
        pre.geq.prepare(rate);
        self.os.prepare(sample_rate, max_block);
        for o in &mut self.outputs {
            o.prepare(sample_rate, max_block);
        }
        (self.latency, self.loop_latency) = fixed_latency(&self.os, &self.outputs[0], rate);
        self.reset();
    }

    fn reset(&mut self) {
        let pre = &mut self.pre;
        pre.front.reset();
        pre.tone.reset();
        pre.ramps().into_iter().for_each(Ramp::reset);
        pre.bright_hp.reset();
        pre.lead.reset();
        pre.mix.snap(pre.lead_on as u8 as f32);
        pre.fading = 0;
        pre.last.reset();
        pre.deep_lp.reset();
        pre.geq.reset();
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

impl Halves for Regent {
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
