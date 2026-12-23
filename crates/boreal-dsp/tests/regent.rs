//! REGENT: the criteria of the three-amps spec, §4.2 and §7.3.

use boreal_dsp::Mono;
use boreal_dsp::amp::{Forge, GEQ_HZ, Regent, RegentSettings};
use boreal_dsp::cab::Cab;
use boreal_dsp::cab::ir::Ir;
use boreal_dsp::testkit::*;

#[global_allocator]
static A: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

const RATES: [f32; 4] = [44_100.0, 48_000.0, 96_000.0, 192_000.0];
const REF_DBFS: f32 = -12.0;

fn make(sr: f32, s: RegentSettings) -> Regent {
    let mut r = Regent::new();
    r.set(&s);
    r.prepare(sr, 2048);
    r
}

fn forge(sr: f32) -> Forge {
    let mut f = Forge::new();
    f.prepare(sr, 2048);
    f
}

fn channel(lead: bool) -> RegentSettings {
    RegentSettings {
        lead,
        ..RegentSettings::default()
    }
}

/// Every knob at `v`, every switch on, the sliders along with the knobs.
fn all_knobs(lead: bool, v: f32) -> RegentSettings {
    RegentSettings {
        lead,
        volume: v,
        treble: v,
        bass: v,
        middle: v,
        master: v,
        lead_drive: v,
        lead_master: v,
        presence: v,
        bright: true,
        shift: true,
        deep: true,
        geq_on: true,
        geq_db: [(v - 5.0) * 2.4; 5],
    }
}

/// How much louder a hard pick comes out than a soft one, dB.
fn touch(sr: f32, s: RegentSettings) -> f32 {
    let level = |dbfs: f32| {
        let y = process_in_blocks(&mut make(sr, s), &sine(sr, 82.4, dbfs, 0.6), 64);
        rms_db(&y[(0.3 * sr) as usize..])
    };
    level(REF_DBFS) - level(-30.0)
}

/// Lows against mids, dB.
fn lows_to_mids(y: &[f32], sr: f32) -> f32 {
    rms_db(&lows(y, sr, 90.0)) - rms_db(&band(y, sr, 150.0, 2_000.0))
}

fn play(s: RegentSettings, x: &[f32]) -> Vec<f32> {
    process_in_blocks(&mut make(48_000.0, s), x, 64)
}

#[test]
fn regent_lead_drive_spans_crunch_to_saturation() {
    for sr in RATES {
        let at = |lead_drive| {
            touch(
                sr,
                RegentSettings {
                    lead_drive,
                    ..channel(true)
                },
            )
        };
        let t: Vec<f32> = (1..=5).map(|k| at(2.0 * k as f32)).collect();
        println!("sr {sr}: {t:?}");
        assert!(t[0] > 6.0, "LEAD DRIVE 2: {t:?}");
        assert!(at(7.0).abs() < 1.0);
        for w in t.windows(2) {
            assert!(w[1] < w[0] + 0.5, "not falling: {t:?}");
        }
    }
}

/// The rhythm mode answers to the pick all along VOLUME, and only starts to
/// give in at 10.
#[test]
fn regent_rhythm_stays_open() {
    let at = |volume| {
        touch(
            48_000.0,
            RegentSettings {
                volume,
                ..channel(false)
            },
        )
    };
    let t = [5.0, 7.0, 10.0].map(at);
    println!("{t:?}");
    assert!(t[0] > 16.0 && t[2] > 6.0, "{t:?}");
    assert!(t[0] > t[1] && t[1] > t[2] && t[2] < t[0] - 2.0, "{t:?}");
}

#[test]
fn regent_aliasing() {
    for sr in RATES {
        for lead in [false, true] {
            for (name, s) in [
                ("defaults", channel(lead)),
                ("everything at 10", all_knobs(lead, 10.0)),
            ] {
                let f0 = aliasing_probe_hz(sr, 3_000.0, 1.0);
                let x = sine(sr, f0, REF_DBFS, 1.25);
                let y = process_in_blocks(&mut make(sr, s), &x, 64);
                let a = aliasing_db(&y[(0.25 * sr) as usize..], sr, f0);
                println!("sr {sr} lead {lead}, {name}: {a:.1} dB");
                assert!(a < -60.0, "sr {sr} lead {lead}, {name}: {a} dB");
            }
        }
    }
}

/// The tone stack is before the gain. TREBLE drives the lead stages; BASS
/// up high makes the low notes flabby, as the real circuit does.
#[test]
fn regent_tone_knobs_drive_the_gain() {
    let sr = 48_000.0;
    // How far a hard note at 1 kHz still stands out from a soft one.
    let left = |treble| {
        let s = RegentSettings {
            treble,
            lead_drive: 3.0,
            ..channel(true)
        };
        let level = |dbfs| rms_db(&play(s, &sine(sr, 1_000.0, dbfs, 0.6))[14_400..]);
        level(REF_DBFS) - level(-30.0)
    };
    let (down, up) = (left(3.0), left(9.0));
    assert!(up < down - 2.0, "TREBLE 3: {down} dB, 9: {up} dB");

    let note = pluck(sr, 73.4, REF_DBFS, 12.0, 0.8);
    let with = |bass| {
        let s = RegentSettings {
            bass,
            ..channel(true)
        };
        lows_to_mids(&play(s, &note), sr)
    };
    let (tight, flabby) = (with(2.0), with(8.0));
    assert!(flabby > tight + 1.0, "BASS 2: {tight} dB, 8: {flabby} dB");
}

/// DEEP adds lows in both modes; SHIFT lifts the lead mode's upper mids and
/// leaves the rhythm mode alone; BRIGHT fades out as VOLUME reaches 10.
#[test]
fn regent_switches_do_what_they_say() {
    let sr = 48_000.0;
    let x = pluck(sr, 110.0, REF_DBFS, 8.0, 0.8);
    for lead in [false, true] {
        let s = channel(lead);
        let deep = RegentSettings { deep: true, ..s };
        let more = lows_to_mids(&play(deep, &x), sr) - lows_to_mids(&play(s, &x), sr);
        assert!(more > 1.0, "DEEP, lead {lead}: {more} dB");
    }
    let shift = |lead| RegentSettings {
        shift: true,
        ..channel(lead)
    };
    assert_eq!(play(shift(false), &x), play(channel(false), &x));
    let bite = |y: &[f32]| rms_db(&band(y, sr, 1_500.0, 6_000.0)) - rms_db(y);
    let more = bite(&play(shift(true), &x)) - bite(&play(channel(true), &x));
    assert!(more > 1.0, "SHIFT: {more} dB");

    let volume = |volume, bright| RegentSettings {
        volume,
        bright,
        ..channel(false)
    };
    let more = |v| bite(&play(volume(v, true), &x)) - bite(&play(volume(v, false), &x));
    assert!(more(3.0) > 3.0, "BRIGHT at 3: {} dB", more(3.0));
    assert_eq!(play(volume(10.0, true), &x), play(volume(10.0, false), &x));
}

/// The sliders move the sound where they say, after the saturation.
#[test]
fn regent_eq_bands_are_where_they_say() {
    let sr = 48_000.0;
    // Quiet and clean: the power amp and the stages stay linear.
    let clean = RegentSettings {
        volume: 3.0,
        master: 2.0,
        geq_on: false,
        ..channel(false)
    };
    for (i, hz) in GEQ_HZ.into_iter().enumerate() {
        let x = sine(sr, hz, -50.0, 0.8);
        let level = |s| rms_db(&play(s, &x)[24_000..]);
        let mut geq_db = [0.0; 5];
        geq_db[i] = 6.0;
        let on = RegentSettings {
            geq_on: true,
            geq_db,
            ..clean
        };
        let lift = level(on) - level(clean);
        assert!((lift - 6.0).abs() < 0.5, "{hz} Hz: {lift} dB");
    }
}

/// Same loudness as FORGE by default, through the cabinet (spec §5.3).
#[test]
fn regent_default_level_matches_forge() {
    let sr = 48_000.0;
    let mut mean = [0.0f32; 3];
    let notes = ["E2", "A2", "D3", "G3"];
    for note in notes {
        let path = format!(
            "{}/../../assets/di/notes/{note}.wav",
            env!("CARGO_MANIFEST_DIR")
        );
        let ir = Ir::from_wav_bytes(&std::fs::read(path).unwrap()).unwrap();
        // The notes peak at 0 dBFS.
        let x: Vec<f32> = ir.samples.iter().map(|v| v * 0.251_19).collect();
        let level = |mut y: Vec<f32>| {
            let mut c = Cab::new();
            c.prepare(sr, 64);
            y = process_in_blocks(&mut c, &y, 64);
            rms_db(&y) / notes.len() as f32
        };
        mean[0] += level(process_in_blocks(&mut forge(sr), &x, 64));
        mean[1] += level(process_in_blocks(&mut make(sr, channel(false)), &x, 64));
        mean[2] += level(process_in_blocks(&mut make(sr, channel(true)), &x, 64));
    }
    println!("FORGE, rhythm, lead: {mean:?}");
    assert!((mean[1] - mean[0]).abs() < 1.0, "{mean:?}");
    assert!((mean[2] - mean[0]).abs() < 1.0, "{mean:?}");
}

#[test]
fn regent_changes_do_not_click() {
    for sr in [44_100.0, 96_000.0] {
        let x = sine(sr, 220.0, REF_DBFS, 1.0);
        let at = (0.5 * sr) as usize / 64 * 64;
        let lead = channel(true);
        let rhythm = channel(false);
        // One knob at a time.
        let knobs = [
            RegentSettings {
                volume: 4.0,
                ..lead
            },
            RegentSettings {
                treble: 9.0,
                ..lead
            },
            RegentSettings { bass: 6.0, ..lead },
            RegentSettings {
                middle: 9.0,
                ..lead
            },
            RegentSettings {
                master: 6.0,
                ..lead
            },
            RegentSettings {
                lead_drive: 3.0,
                ..lead
            },
            RegentSettings {
                lead_master: 7.0,
                ..lead
            },
            RegentSettings {
                presence: 9.0,
                ..lead
            },
            RegentSettings {
                bright: true,
                ..lead
            },
            RegentSettings {
                shift: true,
                ..lead
            },
            RegentSettings { deep: true, ..lead },
            RegentSettings {
                geq_on: false,
                ..lead
            },
            RegentSettings {
                geq_db: [-6.0; 5],
                ..lead
            },
        ];
        // The modes at different volumes.
        let loud = |s| RegentSettings {
            lead_master: 8.0,
            ..s
        };
        let pairs = [
            (lead, rhythm),
            (rhythm, lead),
            (loud(lead), loud(rhythm)),
            (loud(rhythm), loud(lead)),
        ];
        let cases = pairs.into_iter().chain(knobs.map(|k| (lead, k)));
        for (from, to) in cases {
            let mut r = make(sr, from);
            let mut y = x.clone();
            for (i, b) in y.chunks_mut(64).enumerate() {
                if i * 64 == at {
                    r.set(&to);
                }
                r.process(b);
            }
            assert_no_click(&y, at, sr);
        }
    }
}

/// Back and forth inside one crossfade ends on the channel asked for.
#[test]
fn regent_settles_on_the_last_channel_asked_for() {
    let sr = 48_000.0;
    let x = sine(sr, 220.0, REF_DBFS, 1.0);
    let mut r = make(sr, channel(true));
    let mut y = x.clone();
    for (i, b) in y.chunks_mut(64).enumerate() {
        r.set(&channel(!(i == 300 || i == 302)));
        r.process(b);
    }
    let want = process_in_blocks(&mut make(sr, channel(true)), &x, 64);
    let d = rms_db(&y[40_000..]) - rms_db(&want[40_000..]);
    assert!(d.abs() < 0.05, "{d} dB");
}

#[test]
fn regent_is_clean_and_bounded() {
    for sr in RATES {
        let n = (0.3 * sr) as usize;
        for x in [
            noise(3, 0.0, n),
            silence(n),
            impulse(n),
            sine(sr, 60.0, 0.0, 0.3),
        ] {
            for lead in [false, true] {
                for v in [0.0, 5.0, 10.0] {
                    let mut r = make(sr, all_knobs(lead, v));
                    let y = process_in_blocks(&mut r, &x, 64);
                    assert_clean(&y);
                    assert!(peak_db(&y) < 6.0, "sr {sr}: {} dBFS", peak_db(&y));
                    assert_eq!(r.power_solver_failures(), 0);
                }
            }
        }
    }
}

#[test]
fn regent_block_invariance() {
    let sr = 48_000.0;
    let x = noise(5, REF_DBFS, 48_000);
    for lead in [false, true] {
        let a = process_in_blocks(&mut make(sr, channel(lead)), &x, 16);
        let b = process_in_blocks(&mut make(sr, channel(lead)), &x, 2048);
        assert_eq!(a, b);
    }
}

#[test]
fn regent_no_alloc() {
    let mut r = make(48_000.0, channel(true));
    let mut x = noise(1, REF_DBFS, 4_096);
    run_no_alloc(|| {
        for (i, b) in x.chunks_mut(64).enumerate() {
            r.set(&channel(i % 20 < 10));
            r.process(b);
        }
        r.reset();
    });
}

/// Changing amps must not move the guitar in time.
#[test]
fn regent_latency_is_forge_s() {
    for sr in RATES {
        assert_eq!(make(sr, channel(true)).latency(), forge(sr).latency());
    }
}
