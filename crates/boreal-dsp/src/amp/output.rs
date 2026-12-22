//! The second half of an amp: phase inverter, power amp, transformer.
//!
//! Every amp has this one, with its own [`PowerVoice`]. It runs inside the
//! amp's 4x oversampler, right after the preamp; or, when pedals sit between
//! the two (the effects loop), inside one of its own, once per side.

use super::forge::{OVERSAMPLING, PI_HZ, POWER_OS, XFMR_HZ, one_pole_group_delay};
use super::power::{PowerAmp, PowerVoice};
use crate::oversample::Oversampler;
use crate::util::{OnePole, db_to_gain};

const ANTI_DENORMAL: f32 = 1e-20;

pub(super) struct Output {
    /// Level into the power amp, linear.
    drive: f32,
    /// Level of the effects loop over the preamp's own, linear.
    pub send: f32,
    power: PowerAmp,
    /// Extra oversampling around the power amp alone.
    power_os: Oversampler,
    /// Phase inverter and output transformer roll-offs.
    pi_lp: [OnePole; 2],
    xfmr: [OnePole; 2],
    /// Around the whole stage, when it runs apart from the preamp.
    os: Oversampler,
}

impl Output {
    pub fn new(voice: PowerVoice, drive_db: f32, send_db: f32) -> Self {
        Self {
            drive: db_to_gain(drive_db),
            send: db_to_gain(send_db),
            power: PowerAmp::with_voice(voice),
            power_os: Oversampler::new(POWER_OS),
            pi_lp: [OnePole::default(); 2],
            xfmr: [OnePole::default(); 2],
            os: Oversampler::new(OVERSAMPLING),
        }
    }

    pub fn prepare(&mut self, sample_rate: f32, max_block: usize) {
        let rate = sample_rate * OVERSAMPLING as f32;
        self.power.prepare(rate * POWER_OS as f32);
        self.power_os.prepare(rate, max_block * OVERSAMPLING);
        self.pi_lp.iter_mut().for_each(|f| f.set(PI_HZ, rate));
        self.xfmr.iter_mut().for_each(|f| f.set(XFMR_HZ, rate));
        self.os.prepare(sample_rate, max_block);
        self.reset();
    }

    pub fn reset(&mut self) {
        self.power.reset();
        self.power_os.reset();
        for f in self.pi_lp.iter_mut().chain(&mut self.xfmr) {
            f.reset();
        }
        self.os.reset();
    }

    /// Goes on from where `other`, prepared alike, is. No allocation.
    pub fn follow(&mut self, other: &Self) {
        self.power.clone_from(&other.power);
        self.power_os.copy_state(&other.power_os);
        self.pi_lp = other.pi_lp;
        self.xfmr = other.xfmr;
        self.os.copy_state(&other.os);
    }

    pub fn set(&mut self, presence: f32, resonance: f32, master: f32) {
        self.power.set(presence, resonance, master);
    }

    pub fn solver_failures(&self) -> u64 {
        self.power.solver_failures()
    }

    /// Fixed delay at 1 kHz, in samples at the base rate. `rate` is the
    /// oversampled one.
    pub fn group_delay(&self, rate: f32) -> f64 {
        let filters = 2.0
            * (one_pole_group_delay(PI_HZ, 1_000.0, rate)
                + one_pole_group_delay(XFMR_HZ, 1_000.0, rate))
            / OVERSAMPLING as f64;
        self.power_os.group_delay() / OVERSAMPLING as f64 + filters
    }

    /// At the oversampled rate, inside the amp's oversampler.
    pub fn process_inside(&mut self, hi: &mut [f32]) {
        stages(
            self.drive,
            &mut self.power,
            &mut self.power_os,
            &mut self.pi_lp,
            &mut self.xfmr,
            hi,
        );
    }

    /// At the base rate, on its own.
    pub fn process_apart(&mut self, buf: &mut [f32]) {
        let Self {
            drive,
            send,
            power,
            power_os,
            pi_lp,
            xfmr,
            os,
        } = self;
        let drive = *drive / *send;
        os.process(buf, |hi| stages(drive, power, power_os, pi_lp, xfmr, hi));
        flush(buf);
    }
}

fn stages(
    drive: f32,
    power: &mut PowerAmp,
    power_os: &mut Oversampler,
    [pi0, pi1]: &mut [OnePole; 2],
    [tr0, tr1]: &mut [OnePole; 2],
    hi: &mut [f32],
) {
    for v in hi.iter_mut() {
        *v = pi1.lowpass(pi0.lowpass(*v + ANTI_DENORMAL)) * drive;
    }
    power_os.process(hi, |hh| {
        for v in hh.iter_mut() {
            *v = power.tick(*v);
        }
    });
    for v in hi.iter_mut() {
        *v = tr1.lowpass(tr0.lowpass(*v + ANTI_DENORMAL));
    }
}

/// What is left of a sound that ended, to true silence.
pub(super) fn flush(buf: &mut [f32]) {
    for x in buf {
        if x.abs() < 1e-18 {
            *x = 0.0;
        }
    }
}

/// An amp that can be opened between its preamp and its power amp.
pub(super) trait Halves: crate::Mono {
    /// The preamp, tone stack included, alone.
    fn preamp(&mut self, buf: &mut [f32]);
    /// The power amps, left and right; [`Mono::process`](crate::Mono::process)
    /// uses the left one.
    fn outputs(&mut self) -> &mut [Output; 2];
    /// What opening the amp adds to its latency, in samples.
    fn loop_latency(&self) -> usize;
}
