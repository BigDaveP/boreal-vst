//! FORGE: three-channel American high-gain amp.
//!
//! ```text
//!       +-------------------------------- 4x oversampled --------------------------------+
//! x --> | preamp ch 1 \                                                   +---- 8x ---+  | --> y
//!       | preamp ch 2  > 10 ms crossfade --> tone stack --> 5-band EQ --> | power amp |  |
//!       | preamp ch 3 /  on channel change                                +-----------+  |
//!       +--------------------------------------------------------------------------------+
//! ```
//!
//! Each channel has its own preamp (tube stages with the filters between
//! them) and its own GAIN, BASS, MID, TREBLE, PRESENCE and MASTER. The tone
//! stack, the graphic EQ and the power amp are shared; their knobs follow
//! the selected channel and ramp over 20 ms. Outside a channel change only
//! the selected preamp runs; the one faded in starts from a cleared state.
//!
//! Channel voices:
//! - 1, clean: two stages, a bright cap across the gain pot (treble lift
//!   that fades as the gain goes up). Its output is kept lower than the
//!   other channels' so that even at full gain it does not drive the power
//!   amp much harder than they do (with no treble roll-off between its
//!   stages, a hotter drive makes the power amp clip bright, square edges
//!   that alias).
//! - 2, crunch: three stages.
//! - 3, lead: four stages, a tight high-pass (-3 dB at 120 Hz, 12 dB/oct)
//!   before the second stage, treble roll-offs between the later stages.
//!
//! The gain pot sits after the first stage. On channels 1 and 2 it is
//! dB-linear (30 and 40 dB of range). Channel 3 has an audio taper: its
//! attenuation, in dB, is 62 times the square of the knob's distance from
//! GAIN 10 (0..1). Most of the range sits on the lower half of the knob:
//! GAIN 0, 2, 5, 7 and 10 are -62, -40, -15.5, -5.6 and 0 dB. So, as on a
//! modern high-gain amp, the upper part of the knob saturates whatever the
//! picking strength (at GAIN 7, a low E picked soft, -30 dBFS, and hard,
//! -12 dBFS, come out within half a dB; about 1.3 dB at GAIN 6), while
//! GAIN 0 to 2 stay light crunch.
//!
//! Every stage inverts, as a triode does, so cascaded stages clip
//! alternately on either half-wave; the preamp output polarity is then
//! made the same on every channel, so the crossfade never cancels.
//!
//! The graphic EQ (peaks, Q 1.4, at [`FORGE_GEQ_HZ`]) sits after the tone
//! stack, as on the hardware. Turning it off ramps its bands to 0 dB, then
//! bypasses it.
//!
//! Oversampling: everything from the preamp to the power amp runs in one
//! 4x minimum-phase oversampler. Decimating between the preamp and the
//! power amp would fold the preamp's content near the base-rate Nyquist
//! (which the half-band transition lets through) back below it, where the
//! clipping power amp would mix it down into the audio band. With a single
//! decimation after the last nonlinearity, such folds stay above 20 kHz.
//! The power amp alone runs at 8x, inside an extra 2x oversampler: driven
//! hard (MASTER and PRESENCE up), its clipping is close to a hard clip,
//! whose slowly decaying harmonics still fold at 4x.
//! The phase inverter (before the power amp) and the output transformer
//! (after it) each roll off with two real poles (16 and 20 kHz).
//! `latency()` is the group delay at 1 kHz of these fixed parts: the two
//! oversamplers and those two roll-offs (7 samples at 44.1 and 48 kHz).

use crate::Mono;
use crate::amp::balance::Balance;
use crate::amp::output::{Halves, Output, flush};
use crate::amp::power::Biquad64;
use crate::amp::{PowerVoice, ToneStack, ToneStackValues, TubeStage};
use crate::oversample::Oversampler;
use crate::util::{OnePole, Smoother, db_to_gain};

/// Centre frequencies of the graphic EQ bands, Hz.
pub const FORGE_GEQ_HZ: [f32; 5] = [80.0, 240.0, 750.0, 2200.0, 6600.0];
/// Graphic EQ band range, dB (each way).
pub const FORGE_GEQ_RANGE_DB: f32 = 12.0;
const GEQ_Q: f32 = 1.4;
pub(super) const OVERSAMPLING: usize = 4;
/// Extra oversampling around the power amp alone (8x in all).
pub(super) const POWER_OS: usize = 2;
pub(super) const FADE_MS: f32 = 10.0;
pub(super) const SMOOTH_MS: f32 = 20.0;
/// Gain from the EQ into the power amp (phase inverter / driver).
const POWER_DRIVE_DB: f32 = -6.0;
/// Level of the effects loop over the preamp's, dB: around -12 dBFS peak.
const SEND_DB: f32 = -11.0;
/// Once flat, the EQ keeps running this long (its states ring out) before
/// it is bypassed, ms.
const GEQ_TAIL_MS: f32 = 100.0;
/// Output transformer bandwidth: two real poles at this frequency (-3 dB
/// at 12.9 kHz, no overshoot). It also keeps a saturated power stage's
/// edges from ringing in the decimation filter (a hot input stays within
/// about +3.5 dBFS).
pub(super) const XFMR_HZ: f32 = 20_000.0;
/// Phase inverter / driver bandwidth, before the power amp: two real poles
/// at this frequency. Keeps the preamp's ultrasonic content (harmonics and
/// their folds, up to the oversampled Nyquist) out of the power stage, whose
/// clipping would otherwise mix it down into the audio band (measured with
/// the power amp at 4x: a 3 kHz probe on channel 2 at full gain and master
/// 10 went from -61 dB of aliasing to -77 dB).
pub(super) const PI_HZ: f32 = 16_000.0;
/// Fed to the one-pole filters so their states settle at a normal float
/// instead of decaying into denormals on silence.
const ANTI_DENORMAL: f32 = 1e-20;

#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ForgeChannelSettings {
    /// 0..10 each.
    pub gain: f32,
    pub bass: f32,
    pub mid: f32,
    pub treble: f32,
    pub presence: f32,
    pub master: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ForgeSettings {
    /// 1..=3.
    pub channel: u8,
    pub ch: [ForgeChannelSettings; 3],
    pub geq_on: bool,
    /// -12..+12 dB, at [`FORGE_GEQ_HZ`].
    pub geq_db: [f32; 5],
    /// 0..10, shared by the channels.
    pub resonance: f32,
}

impl Default for ForgeSettings {
    fn default() -> Self {
        let c = |gain, bass, mid, treble, presence, master| ForgeChannelSettings {
            gain,
            bass,
            mid,
            treble,
            presence,
            master,
        };
        Self {
            channel: 3,
            ch: [
                c(4.0, 5.0, 5.0, 6.0, 5.0, 8.0),
                c(6.0, 5.0, 6.0, 6.0, 5.0, 5.0),
                c(7.0, 6.0, 4.0, 6.0, 6.0, 5.0),
            ],
            geq_on: false,
            geq_db: [3.0, 0.0, -4.0, 0.0, 3.0],
            resonance: 5.0,
        }
    }
}

// ------------------------------------------------------------------ voices

/// One tube stage of a channel and what follows it.
#[derive(Clone, Copy, Debug)]
struct StageVoice {
    bias: f32,
    drive_db: f32,
    /// Treble roll-off after the stage (plate / Miller capacitance), Hz; 0 = none.
    lp_hz: f32,
    /// Fixed attenuation after the stage (plate load divider), dB.
    out_db: f32,
}

#[derive(Clone, Copy, Debug)]
struct Voice {
    stages: &'static [StageVoice],
    /// The gain pot sits after the first stage: GAIN 10 is 0 dB, GAIN 0
    /// is `-gain_range_db`.
    gain_range_db: f32,
    /// Pot taper: at knob position `k` (GAIN / 10) the pot attenuates by
    /// `gain_range_db * (1 - k)^gain_taper` dB. 1 is dB-linear; 2 is an
    /// audio taper that spends most of its range on the lower half of the
    /// knob and little on the upper half.
    gain_taper: i32,
    /// Treble lift of the bright cap at GAIN 0, dB (fades to 0 at GAIN 10).
    bright_db: f32,
    bright_hz: f32,
    /// High-pass before the second stage, -3 dB point in Hz; 0 = none.
    tight_hz: f32,
    /// Preamp output level, dB.
    out_db: f32,
}

const fn st(bias: f32, drive_db: f32, lp_hz: f32, out_db: f32) -> StageVoice {
    StageVoice {
        bias,
        drive_db,
        lp_hz,
        out_db,
    }
}

const VOICES: [Voice; 3] = [
    // 1: clean, bright.
    Voice {
        stages: &[st(0.5, -6.0, 0.0, 0.0), st(0.5, 24.0, 12_000.0, 0.0)],
        gain_range_db: 30.0,
        gain_taper: 1,
        bright_db: 6.0,
        bright_hz: 1_500.0,
        tight_hz: 0.0,
        out_db: 15.0,
    },
    // 2: crunch.
    Voice {
        stages: &[
            st(0.5, 6.0, 0.0, 0.0),
            st(0.6, 24.0, 9_000.0, -12.0),
            st(0.4, 20.0, 8_000.0, 0.0),
        ],
        gain_range_db: 40.0,
        gain_taper: 1,
        bright_db: 0.0,
        bright_hz: 1_500.0,
        tight_hz: 0.0,
        out_db: 6.0,
    },
    // 3: lead, high gain. The second stage's drive sets how hot GAIN 10
    // is; the taper sets where on the knob the channel saturates. Its output sits 2 dB below channel 2's: saturated
    // over the whole note rather than on the attack alone, it is denser.
    Voice {
        stages: &[
            st(0.5, 0.0, 0.0, 0.0),
            st(0.6, 32.0, 7_000.0, -12.0),
            st(0.5, 24.0, 6_500.0, -12.0),
            st(0.4, 20.0, 6_000.0, 0.0),
        ],
        gain_range_db: 62.0,
        gain_taper: 2,
        bright_db: 0.0,
        bright_hz: 1_500.0,
        tight_hz: 120.0,
        out_db: 4.0,
    },
];

/// Two identical one-pole high-passes are -3 dB together where each is
/// -1.5 dB: at 1.554 times their cutoff.
const TWO_POLE_3DB_RATIO: f32 = 1.554;

const MAX_STAGES: usize = 4;

/// One channel's preamp, running at the oversampled rate.
#[derive(Clone, Debug)]
struct Preamp {
    voice: Voice,
    tubes: [TubeStage; MAX_STAGES],
    lps: [OnePole; MAX_STAGES],
    stage_out: [f32; MAX_STAGES],
    tight: [OnePole; 2],
    bright: OnePole,
    /// Gain pot (linear) and bright-cap lift (linear, extra), smoothed.
    pot: Smoother,
    bright_amt: Smoother,
    targets: (f32, f32),
    out_gain: f32,
}

impl Preamp {
    fn new(voice: Voice) -> Self {
        let tubes = std::array::from_fn(|i| {
            let s = voice
                .stages
                .get(i)
                .copied()
                .unwrap_or(st(0.5, 0.0, 0.0, 0.0));
            TubeStage::new(s.bias, s.drive_db)
        });
        let stage_out = std::array::from_fn(|i| {
            voice
                .stages
                .get(i)
                .map(|s| db_to_gain(s.out_db))
                .unwrap_or(1.0)
        });
        // Odd stage counts invert: flip back so every channel is in phase.
        let sign = if voice.stages.len() % 2 == 1 {
            -1.0
        } else {
            1.0
        };
        let mut p = Self {
            voice,
            tubes,
            lps: [OnePole::default(); MAX_STAGES],
            stage_out,
            tight: [OnePole::default(); 2],
            bright: OnePole::default(),
            pot: Smoother::new(SMOOTH_MS),
            bright_amt: Smoother::new(SMOOTH_MS),
            targets: (1.0, 0.0),
            out_gain: sign * db_to_gain(voice.out_db),
        };
        p.set_gain(5.0);
        p.prepare(192_000.0);
        p
    }

    fn prepare(&mut self, rate: f32) {
        for (i, s) in self.voice.stages.iter().enumerate() {
            self.tubes[i].prepare(rate);
            if s.lp_hz > 0.0 {
                self.lps[i].set(s.lp_hz, rate);
            }
        }
        for hp in &mut self.tight {
            hp.set(self.voice.tight_hz / TWO_POLE_3DB_RATIO, rate);
        }
        self.bright.set(self.voice.bright_hz, rate);
        self.pot.prepare(rate);
        self.bright_amt.prepare(rate);
        self.reset();
    }

    /// Clears the state and snaps the knobs to their targets.
    fn reset(&mut self) {
        for t in &mut self.tubes {
            t.reset();
        }
        for f in self
            .lps
            .iter_mut()
            .chain(&mut self.tight)
            .chain(std::iter::once(&mut self.bright))
        {
            f.reset();
        }
        self.pot.snap(self.targets.0);
        self.bright_amt.snap(self.targets.1);
    }

    fn set_gain(&mut self, gain: f32) {
        let k = gain.clamp(0.0, 10.0) / 10.0;
        let pot = db_to_gain(-self.voice.gain_range_db * (1.0 - k).powi(self.voice.gain_taper));
        let bright = (db_to_gain(self.voice.bright_db) - 1.0) * (1.0 - k);
        self.targets = (pot, bright);
        self.pot.set_target(pot);
        self.bright_amt.set_target(bright);
    }

    /// Runs the preamp over an oversampled block, in place. Stage by
    /// stage over the whole block rather than sample by sample: each
    /// stage's costly curve does not feed its own recursion, so the CPU can
    /// overlap it across samples. Same result either way.
    fn process(&mut self, buf: &mut [f32]) {
        let voice = self.voice;
        let tube = &mut self.tubes[0];
        let g = self.stage_out[0];
        for v in buf.iter_mut() {
            *v = -tube.tick(*v) * g;
        }
        if voice.tight_hz > 0.0 {
            let [hp0, hp1] = &mut self.tight;
            for v in buf.iter_mut() {
                *v = hp1.highpass(hp0.highpass(*v + ANTI_DENORMAL));
            }
        }
        if voice.bright_db > 0.0 {
            for v in buf.iter_mut() {
                let u = *v * self.pot.next();
                *v = u + self.bright_amt.next() * self.bright.highpass(u + ANTI_DENORMAL);
            }
        } else {
            for v in buf.iter_mut() {
                *v *= self.pot.next();
            }
        }
        for (i, s) in voice.stages.iter().enumerate().skip(1) {
            let (tube, lp, g) = (&mut self.tubes[i], &mut self.lps[i], self.stage_out[i]);
            if s.lp_hz > 0.0 {
                for v in buf.iter_mut() {
                    *v = lp.lowpass(ANTI_DENORMAL - tube.tick(*v)) * g;
                }
            } else {
                for v in buf.iter_mut() {
                    *v = -tube.tick(*v) * g;
                }
            }
        }
        for v in buf.iter_mut() {
            *v *= self.out_gain;
        }
    }
}

/// Which preamp(s) run, and the crossfade between two of them.
#[derive(Clone, Copy, Debug)]
struct Fade {
    /// Channel index (0..3) heard when not fading, or fading in.
    to: usize,
    /// Channel index fading out (meaningful while fading).
    from: usize,
    /// Samples of the fade done, out of `len`; `done == len`: not fading.
    done: u32,
    len: u32,
    /// Channel asked for by the last `set`.
    want: usize,
}

impl Fade {
    fn fading(&self) -> bool {
        self.done < self.len
    }

    /// Ends any fade on `want`.
    fn settle(&mut self) {
        self.to = self.want;
        self.from = self.want;
        self.done = self.len;
    }

    /// Starts fading towards `want` if needed. If the wanted channel is
    /// the one fading out, the fade reverses; a third channel waits for
    /// the running fade to end.
    fn update(&mut self, pre: &mut [Preamp; 3], balance: &mut Balance<3>) {
        if self.fading() {
            if self.want == self.from {
                std::mem::swap(&mut self.from, &mut self.to);
                self.done = self.len - self.done;
            }
        } else if self.want != self.to {
            self.from = self.to;
            self.to = self.want;
            self.done = 0;
            pre[self.to].reset();
            balance.start();
        }
    }

    /// Runs the active preamp over `buf`, or both while fading (`scratch`
    /// holds the second one's copy of the input).
    fn process(
        &mut self,
        pre: &mut [Preamp; 3],
        balance: &mut Balance<3>,
        buf: &mut [f32],
        scratch: &mut [f32],
    ) {
        let mut start = 0;
        while start < buf.len() {
            if !self.fading() {
                pre[self.to].process(&mut buf[start..]);
                balance.alone(self.to, &mut buf[start..]);
                return;
            }
            let n = ((self.len - self.done) as usize).min(buf.len() - start);
            let (out, other) = (&mut buf[start..start + n], &mut scratch[..n]);
            other.copy_from_slice(out);
            pre[self.from].process(out);
            pre[self.to].process(other);
            balance.both(self.from, self.to, out, other);
            let inv = 1.0 / self.len as f32;
            for (k, (a, b)) in out.iter_mut().zip(other.iter()).enumerate() {
                let pos = (self.done as usize + k) as f32 * inv;
                *a += (*b - *a) * pos;
            }
            self.done += n as u32;
            start += n;
            if !self.fading() {
                self.update(pre, balance);
            }
        }
    }
}

/// Graphic EQ: five peaking biquads (`f64`, they run at the oversampled
/// rate) whose gains ramp over 20 ms.
#[derive(Clone, Debug)]
struct Geq {
    rate: f32,
    bands: [Biquad64; 5],
    gains: [Smoother; 5],
    targets: [f32; 5],
    current: [f32; 5],
    /// Samples left before the bypass; 0 = bypassed.
    tail: u32,
    tail_len: u32,
}

impl Geq {
    fn new() -> Self {
        Self {
            rate: 48_000.0,
            bands: [Biquad64::default(); 5],
            gains: [Smoother::new(SMOOTH_MS); 5],
            targets: [0.0; 5],
            current: [f32::NAN; 5],
            tail: 0,
            tail_len: 0,
        }
    }

    fn set(&mut self, on: bool, db: &[f32; 5]) {
        for ((t, s), &d) in self.targets.iter_mut().zip(&mut self.gains).zip(db) {
            *t = if on {
                d.clamp(-FORGE_GEQ_RANGE_DB, FORGE_GEQ_RANGE_DB)
            } else {
                0.0
            };
            s.set_target(*t);
        }
        if self.targets != [0.0; 5] {
            self.tail = self.tail_len;
        }
    }

    fn prepare(&mut self, rate: f32) {
        self.rate = rate;
        self.tail_len = (GEQ_TAIL_MS * 0.001 * rate) as u32;
        for (s, &t) in self.gains.iter_mut().zip(&self.targets) {
            s.prepare(rate);
            s.snap(t);
        }
        self.current = [f32::NAN; 5];
        for i in 0..5 {
            self.update_band(i, self.targets[i]);
        }
        self.reset();
    }

    fn reset(&mut self) {
        for b in &mut self.bands {
            b.reset();
        }
        self.tail = if self.targets == [0.0; 5] {
            0
        } else {
            self.tail_len
        };
    }

    fn update_band(&mut self, i: usize, db: f32) {
        if db != self.current[i] {
            self.current[i] = db;
            self.bands[i].peak(
                self.rate as f64,
                FORGE_GEQ_HZ[i] as f64,
                GEQ_Q as f64,
                db as f64,
            );
        }
    }

    #[inline]
    fn tick(&mut self, x: f32) -> f32 {
        if self.tail == 0 {
            return x;
        }
        let mut y = x as f64;
        let mut flat = true;
        for i in 0..5 {
            let g = self.gains[i].next();
            self.update_band(i, g);
            y = self.bands[i].tick(y);
            flat &= g == 0.0;
        }
        if flat && self.targets == [0.0; 5] {
            self.tail -= 1;
            if self.tail == 0 {
                for b in &mut self.bands {
                    b.reset();
                }
            }
        } else {
            self.tail = self.tail_len;
        }
        y as f32
    }
}

/// Everything up to the graphic EQ, at the oversampled rate.
struct Preamps {
    ch: [Preamp; 3],
    fade: Fade,
    balance: Balance<3>,
    /// The second preamp's block during a fade (oversampled `max_block`).
    scratch: Vec<f32>,
    tone: ToneStack,
    geq: Geq,
}

impl Preamps {
    fn process(&mut self, hi: &mut [f32]) {
        self.fade
            .process(&mut self.ch, &mut self.balance, hi, &mut self.scratch);
        for v in hi.iter_mut() {
            *v = self.geq.tick(self.tone.tick(*v));
        }
    }
}

pub struct Forge {
    pre: Preamps,
    os: Oversampler,
    /// The power amps: the left one, or the only one, then the right.
    outputs: [Output; 2],
    latency: usize,
    loop_latency: usize,
}

/// Group delay, in samples at `rate`, of the TPT one-pole low-pass at `fc`
/// for a tone at `hz`. That filter is `g (1 + z^-1) / ((1 + g) + (g - 1) z^-1)`
/// with `g = tan(pi fc / rate)`: half a sample from the numerator, minus
/// the denominator's group delay.
pub(super) fn one_pole_group_delay(fc: f32, hz: f32, rate: f32) -> f64 {
    let g = (std::f64::consts::PI * (fc.min(0.45 * rate) / rate) as f64).tan();
    let (a0, a1) = (1.0 + g, g - 1.0);
    let c = (2.0 * std::f64::consts::PI * hz as f64 / rate as f64).cos();
    // Group delay of a0 + a1 z^-1.
    let den = (a1 * a1 + a0 * a1 * c) / (a0 * a0 + a1 * a1 + 2.0 * a0 * a1 * c);
    0.5 - den
}

/// Latency of an amp with this output stage inside its oversampler, and what
/// running that stage apart, in an oversampler of its own, adds to it: the
/// group delay at 1 kHz of the oversamplers and of the output stage's
/// roll-offs, in samples at the base rate. `rate` is the oversampled one.
pub(super) fn fixed_latency(os: &Oversampler, output: &Output, rate: f32) -> (usize, usize) {
    let whole = os.group_delay() + output.group_delay(rate);
    let apart = whole + os.group_delay();
    let whole = whole.round() as usize;
    (whole, apart.round() as usize - whole)
}

fn channel_index(c: u8) -> usize {
    c.clamp(1, 3) as usize - 1
}

impl Forge {
    pub fn new() -> Self {
        let mut f = Self {
            pre: Preamps {
                ch: VOICES.map(Preamp::new),
                fade: Fade {
                    to: 2,
                    from: 2,
                    done: 1,
                    len: 1,
                    want: 2,
                },
                balance: Balance::new(),
                scratch: Vec::new(),
                tone: ToneStack::new(ToneStackValues::AMERICAN),
                geq: Geq::new(),
            },
            os: Oversampler::new(OVERSAMPLING),
            outputs: std::array::from_fn(|_| {
                Output::new(PowerVoice::FORGE, POWER_DRIVE_DB, SEND_DB)
            }),
            latency: 0,
            loop_latency: 0,
        };
        f.set(&ForgeSettings::default());
        f.prepare(48_000.0, 0);
        f
    }

    /// Once per block. Knobs ramp over 20 ms; a channel change crossfades
    /// over 10 ms. Before `prepare`, everything snaps there instead.
    pub fn set(&mut self, s: &ForgeSettings) {
        let pre = &mut self.pre;
        for (p, c) in pre.ch.iter_mut().zip(&s.ch) {
            p.set_gain(c.gain);
        }
        let want = channel_index(s.channel);
        let c = &s.ch[want];
        pre.tone.set(c.bass, c.mid, c.treble);
        for o in &mut self.outputs {
            o.set(c.presence, s.resonance, c.master);
        }
        pre.balance.set(s.ch.map(|c| c.master), want);
        pre.geq.set(s.geq_on, &s.geq_db);
        pre.fade.want = want;
        pre.fade.update(&mut pre.ch, &mut pre.balance);
    }

    /// Samples whose power-amp feedback solve did not converge, since
    /// construction (a diagnostic for tests; should stay 0).
    pub fn power_solver_failures(&self) -> u64 {
        self.outputs.iter().map(Output::solver_failures).sum()
    }
}

impl Default for Forge {
    fn default() -> Self {
        Self::new()
    }
}

impl Mono for Forge {
    fn prepare(&mut self, sample_rate: f32, max_block: usize) {
        let rate = sample_rate * OVERSAMPLING as f32;
        let pre = &mut self.pre;
        for p in &mut pre.ch {
            p.prepare(rate);
        }
        pre.balance.prepare(rate);
        pre.fade.len = (FADE_MS * 0.001 * rate).round() as u32;
        pre.scratch = vec![0.0; max_block * OVERSAMPLING];
        pre.tone.prepare(rate);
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
        for p in &mut pre.ch {
            p.reset();
        }
        // No fade after a reset: straight to the wanted channel.
        pre.fade.settle();
        pre.tone.reset();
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

impl Halves for Forge {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_pole_group_delay_matches_phase_slope() {
        for (fc, rate) in [
            (20_000.0f32, 176_400.0f32),
            (20_000.0, 768_000.0),
            (5_000.0, 48_000.0),
        ] {
            let g = (std::f64::consts::PI * (fc / rate) as f64).tan();
            let phase = |hz: f64| {
                let w = 2.0 * std::f64::consts::PI * hz / rate as f64;
                // H = g (1 + e^-jw) / ((1 + g) + (g - 1) e^-jw)
                let (nr, ni) = (1.0 + w.cos(), -w.sin());
                let (dr, di) = (1.0 + g + (g - 1.0) * w.cos(), -(g - 1.0) * w.sin());
                ni.atan2(nr) - di.atan2(dr)
            };
            let w_per_hz = 2.0 * std::f64::consts::PI / rate as f64;
            let slope = -(phase(1_000.5) - phase(999.5)) / w_per_hz;
            let gd = one_pole_group_delay(fc, 1_000.0, rate);
            assert!(
                (gd - slope).abs() < 1e-6,
                "fc {fc} rate {rate}: {gd} vs {slope}"
            );
        }
    }
}
