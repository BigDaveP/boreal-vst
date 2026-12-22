//! The pedals of Boréal against the pedal standard (`docs/standard/pedales.md`).

use boreal_dsp::ember::{Ember, EmberSettings};
use boreal_dsp::modulation::{
    Chorus, ChorusSettings, Flanger, FlangerSettings, Phaser, PhaserSettings,
};
use boreal_dsp::standard::*;
use boreal_dsp::util::{Smoother, db_to_gain};
use std::f32::consts::TAU;
use std::sync::atomic::{AtomicU32, Ordering};

#[global_allocator]
static A: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

#[test]
fn ember_meets_the_standard() {
    let d = EmberSettings::default();
    assert_standard(
        &Sheet {
            name: "EMBER",
            knobs: &[("DRIVE", d.drive), ("TONE", d.tone), ("LEVEL", d.level)],
            sweeps: false,
            place: Place::Before,
            gaps: &[(
                "S8",
                "the clipper leaves an offset and no filter follows it; one would change the sound",
            )],
        },
        &|| {
            mono(Ember::new(), |p, k| {
                p.set(&EmberSettings {
                    drive: k[0],
                    tone: k[1],
                    level: k[2],
                })
            })
        },
    );
}

#[test]
fn chorus_meets_the_standard() {
    let d = ChorusSettings::default();
    assert_standard(
        &Sheet {
            name: "chorus",
            knobs: &[("RATE", d.rate), ("DEPTH", d.depth), ("MIX", d.mix)],
            sweeps: true,
            place: Place::After,
            gaps: &[],
        },
        &|| {
            stereo(Chorus::new(), |p, k| {
                p.set(&ChorusSettings {
                    rate: k[0],
                    depth: k[1],
                    mix: k[2],
                })
            })
        },
    );
}

#[test]
fn phaser_meets_the_standard() {
    let d = PhaserSettings::default();
    assert_standard(
        &Sheet {
            name: "phaser",
            knobs: &[
                ("RATE", d.rate),
                ("DEPTH", d.depth),
                ("FEEDBACK", d.feedback),
            ],
            sweeps: true,
            place: Place::After,
            gaps: &[],
        },
        &|| {
            stereo(Phaser::new(), |p, k| {
                p.set(&PhaserSettings {
                    rate: k[0],
                    depth: k[1],
                    feedback: k[2],
                })
            })
        },
    );
}

#[test]
fn flanger_meets_the_standard() {
    let d = FlangerSettings::default();
    assert_standard(
        &Sheet {
            name: "flanger",
            knobs: &[
                ("RATE", d.rate),
                ("DEPTH", d.depth),
                ("REGEN", d.regen),
                ("MIX", d.mix),
            ],
            sweeps: true,
            place: Place::After,
            gaps: &[],
        },
        &|| {
            stereo(Flanger::new(), |p, k| {
                p.set(&FlangerSettings {
                    rate: k[0],
                    depth: k[1],
                    regen: k[2],
                    mix: k[3],
                })
            })
        },
    );
}

// ------------------------------------------------- the bench can say no

/// What is wrong with the pedal; 0..10 knob: a volume from -10 to 0 dB.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Flaw {
    None,
    NaNOnLoud,
    BlockSize,
    Random,
    Allocates,
    Zipper,
    HardClip,
    Late,
    LatencyMoves,
    RateLevel,
    Offset,
    /// Not judged in a debug build.
    #[cfg(not(debug_assertions))]
    Heavy,
    Loud,
    Peaks,
    Hums,
    NeverEnds,
    OutOfPhase,
    Leans,
}

struct Bad {
    flaw: Flaw,
    sr: f32,
    gain: Smoother,
    knob: f32,
    n: usize,
    ring: f32,
}

static SEED: AtomicU32 = AtomicU32::new(1);

impl Bad {
    fn boxed(flaw: Flaw) -> Box<dyn Candidate> {
        Box::new(Self {
            flaw,
            sr: 48_000.0,
            gain: Smoother::new(20.0),
            knob: 10.0,
            n: 0,
            ring: 0.0,
        })
    }

    fn target(&self) -> f32 {
        db_to_gain(self.knob - 10.0)
    }
}

impl Candidate for Bad {
    fn prepare(&mut self, sample_rate: f32, _max_block: usize) {
        self.sr = sample_rate;
        self.gain.prepare(sample_rate);
        self.gain.snap(self.target());
        self.n = if self.flaw == Flaw::Random {
            SEED.fetch_add(1, Ordering::Relaxed) as usize
        } else {
            0
        };
    }

    fn set(&mut self, knobs: &[f32]) {
        self.knob = if knobs[0].is_nan() {
            5.0
        } else {
            knobs[0].clamp(0.0, 10.0)
        };
        self.gain.set_target(self.target());
    }

    fn process(&mut self, l: &mut [f32], r: &mut [f32]) {
        if self.flaw == Flaw::Allocates {
            std::hint::black_box(vec![0.0f32; l.len()]);
        }
        let block = l.len() as f32;
        for (l, r) in l.iter_mut().zip(r) {
            let t = self.n as f32 / self.sr;
            self.n += 1;
            let smooth = self.gain.next();
            let g = if self.flaw == Flaw::Zipper {
                self.target()
            } else {
                smooth
            };
            let x = *l;
            let y = match self.flaw {
                Flaw::NaNOnLoud if x.abs() > 0.9 => f32::NAN,
                Flaw::BlockSize => x * (1.0 + block * 1e-5),
                Flaw::Random => x + 1e-4 * (self.n as f32 * 0.37).sin() * x.abs().min(1.0),
                Flaw::HardClip => (x * 30.0).clamp(-0.1, 0.1),
                Flaw::RateLevel => x * (self.sr / 48_000.0).sqrt(),
                Flaw::Offset => x + 0.02 * x.abs().min(0.1) * 10.0,
                #[cfg(not(debug_assertions))]
                Flaw::Heavy => (0..400).fold(x, |y, k| {
                    y + 1e-9 * std::hint::black_box(x + k as f32).sin()
                }),
                Flaw::Loud => x * 6.0,
                Flaw::Peaks => x * 20.0,
                Flaw::Hums => x + 1e-3 * (TAU * 60.0 * t).sin(),
                Flaw::NeverEnds => {
                    self.ring = self.ring.max(x.abs());
                    x + 0.05 * self.ring * (TAU * 200.0 * t).sin()
                }
                _ => x,
            };
            (*l, *r) = match self.flaw {
                Flaw::OutOfPhase => (g * y, -g * y),
                Flaw::Leans => (g * y, 0.7 * g * y),
                _ => (g * y, g * y),
            };
        }
    }

    fn latency(&self) -> usize {
        match self.flaw {
            Flaw::Late => 48,
            Flaw::LatencyMoves => self.knob as usize / 5,
            _ => 0,
        }
    }
}

fn broken_rules(flaw: Flaw, place: Place) -> Vec<&'static str> {
    let report = check(
        &Sheet {
            name: "bad",
            knobs: &[("VOLUME", 10.0)],
            sweeps: false,
            place,
            gaps: &[],
        },
        &|| Bad::boxed(flaw),
    );
    println!("{flaw:?}\n{report}");
    let mut rules: Vec<_> = report.failures().map(|f| f.rule).collect();
    rules.dedup();
    rules
}

#[test]
fn a_plain_volume_passes() {
    for place in [Place::Before, Place::After] {
        assert_eq!(broken_rules(Flaw::None, place), Vec::<&str>::new());
    }
}

#[test]
fn every_rule_can_fail() {
    for (flaw, rule) in [
        (Flaw::NaNOnLoud, "S1"),
        (Flaw::BlockSize, "S2"),
        (Flaw::Random, "S2"),
        (Flaw::Allocates, "S3"),
        (Flaw::Zipper, "S4"),
        (Flaw::HardClip, "S5"),
        (Flaw::Late, "S6"),
        (Flaw::LatencyMoves, "S6"),
        (Flaw::RateLevel, "S7"),
        (Flaw::Offset, "S8"),
        #[cfg(not(debug_assertions))]
        (Flaw::Heavy, "S9"),
        (Flaw::Loud, "V1"),
        (Flaw::Peaks, "V2"),
        (Flaw::Hums, "V3"),
        (Flaw::NeverEnds, "V4"),
        (Flaw::OutOfPhase, "V5"),
        (Flaw::Leans, "V5"),
    ] {
        let broken = broken_rules(flaw, Place::After);
        assert!(
            broken.contains(&rule),
            "{flaw:?} breaks {broken:?}, not {rule}"
        );
    }
}

/// A gap that is closed must leave the list.
#[test]
fn a_closed_gap_fails() {
    let report = check(
        &Sheet {
            name: "volume",
            knobs: &[("VOLUME", 10.0)],
            sweeps: false,
            place: Place::Before,
            gaps: &[("S8", "no longer true")],
        },
        &|| Bad::boxed(Flaw::None),
    );
    assert_eq!(report.failures().count(), 1);
}
