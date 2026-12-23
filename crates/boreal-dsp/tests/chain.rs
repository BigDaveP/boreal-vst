use boreal_dsp::amp::{AmpModel, ForgeChannelSettings};
use boreal_dsp::board::{BoardOrder, Pedal};
use boreal_dsp::chain::{Chain, ChainSettings};
use boreal_dsp::testkit::*;
use boreal_dsp::util::{OnePole, db_to_gain};

#[global_allocator]
static A: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

const RATES: [f32; 4] = [44_100.0, 48_000.0, 96_000.0, 192_000.0];

/// A chain with `s` applied before `prepare` (so nothing ramps at the start).
fn make(sr: f32, s: &ChainSettings, max_block: usize) -> Chain {
    let mut c = Chain::new();
    c.set(s);
    c.prepare(sr, max_block);
    c
}

/// Runs `c` over `x` in blocks whose sizes cycle through `blocks`; returns (L, R).
fn run(c: &mut Chain, x: &[f32], blocks: &[usize]) -> (Vec<f32>, Vec<f32>) {
    let mut l = vec![0.0; x.len()];
    let mut r = vec![0.0; x.len()];
    let mut start = 0;
    for &b in blocks.iter().cycle() {
        if start >= x.len() {
            break;
        }
        let end = (start + b).min(x.len());
        c.process(&x[start..end], &mut l[start..end], &mut r[start..end]);
        start = end;
    }
    (l, r)
}

fn max_settings() -> ChainSettings {
    let mut s = ChainSettings {
        cal_dbfs: -40.0, // the most input gain (+28 dB)
        tuner_on: false,
        clamp_on: true,
        ember_on: true,
        out_db: 12.0,
        ..ChainSettings::default()
    };
    s.clamp.thresh_db = -20.0;
    s.clamp.decay_ms = 500.0;
    s.ember.drive = 10.0;
    s.ember.tone = 10.0;
    s.ember.level = 10.0;
    s.forge.channel = 3;
    s.forge.ch = [ForgeChannelSettings {
        gain: 10.0,
        bass: 10.0,
        mid: 10.0,
        treble: 10.0,
        presence: 10.0,
        master: 10.0,
    }; 3];
    s.forge.geq_on = true;
    s.forge.geq_db = [12.0; 5];
    s.forge.resonance = 10.0;
    s.cab.on = true;
    s.cab.level_db = 12.0;
    s
}

/// Noise through a two-pole low-pass at about 2 kHz: guitar-like spectrum.
fn filtered_noise(seed: u64, sr: f32, secs: f32) -> Vec<f32> {
    let mut x = noise(seed, -6.0, (sr * secs) as usize);
    let a = (-2.0 * std::f32::consts::PI * 2000.0 / sr).exp();
    let (mut s1, mut s2) = (0.0f32, 0.0f32);
    for v in x.iter_mut() {
        s1 += (1.0 - a) * (*v - s1);
        s2 += (1.0 - a) * (s1 - s2);
        *v = s2;
    }
    x
}

fn max_diff(a: &[f32], b: &[f32]) -> f32 {
    assert_eq!(a.len(), b.len());
    a.iter()
        .zip(b)
        .map(|(x, y)| (x - y).abs())
        .fold(0.0, f32::max)
}

#[test]
fn chain_default_settings() {
    let s = ChainSettings::default();
    assert_eq!(s.cal_dbfs, -12.0);
    assert_eq!(s.out_db, 0.0);
    assert!(!s.tuner_on);
    assert_eq!(s.forge, boreal_dsp::amp::ForgeSettings::default());
    assert_eq!(s.cab, boreal_dsp::cab::CabSettings::default());
    assert_eq!(s.clamp, boreal_dsp::clamp::ClampSettings::default());
    assert_eq!(s.ember, boreal_dsp::ember::EmberSettings::default());
}

#[test]
fn chain_clean_all_rates() {
    for sr in RATES {
        let n = (0.5 * sr) as usize;
        let signals = [
            ("noise", noise(3, 0.0, n)),
            ("silence", silence(n)),
            ("impulse", impulse(n)),
            ("sine", sine(sr, 1000.0, 0.0, 0.5)),
        ];
        for (sname, s) in [
            ("default", ChainSettings::default()),
            ("max", max_settings()),
        ] {
            for (name, x) in &signals {
                let mut c = make(sr, &s, 512);
                let (l, r) = run(&mut c, x, &[512]);
                assert_clean(&l);
                assert_clean(&r);
                assert_eq!(l, r, "sr {sr} {sname} {name}: L and R differ");
            }
        }
    }
}

#[test]
fn chain_block_invariance() {
    let sr = 48_000.0;
    let x = filtered_noise(7, sr, 10.0);
    let split = 4 * 48_000 + 123;
    let run_blocks = |block: usize| {
        let mut c = make(sr, &ChainSettings::default(), 2048);
        let (mut l, mut r) = run(&mut c, &x[..split], &[block]);
        // Parameter changes mid-stream, at the same sample in both runs.
        let mut s = ChainSettings {
            clamp_on: true,
            ember_on: true,
            out_db: -6.0,
            ..ChainSettings::default()
        };
        s.forge.channel = 2;
        s.forge.geq_on = true;
        c.set(&s);
        let (l2, r2) = run(&mut c, &x[split..], &[block]);
        l.extend(l2);
        r.extend(r2);
        (l, r)
    };
    let (a_l, a_r) = run_blocks(16);
    let (b_l, b_r) = run_blocks(2048);
    assert_clean(&a_l);
    assert!(rms_db(&a_l) > -40.0, "no output");
    let worst = max_diff(&a_l, &b_l).max(max_diff(&a_r, &b_r));
    println!("block invariance: worst difference {worst:e}");
    assert!(worst <= 1e-6, "blocks of 16 vs 2048 differ by {worst:e}");
}

#[test]
fn chain_odd_and_oversized_blocks() {
    let sr = 48_000.0;
    let x = filtered_noise(11, sr, 2.0);
    let s = ChainSettings {
        clamp_on: true,
        ember_on: true,
        ..ChainSettings::default()
    };
    let mut c = make(sr, &s, 64);
    let (ref_l, ref_r) = run(&mut c, &x, &[64]);
    let mut c = make(sr, &s, 64);
    let (l, r) = run(&mut c, &x, &[0, 1, 17, 4096]);
    assert_clean(&l);
    assert!(rms_db(&l) > -40.0, "no output");
    let worst = max_diff(&l, &ref_l).max(max_diff(&r, &ref_r));
    println!("odd and oversized blocks: worst difference {worst:e}");
    assert!(
        worst <= 1e-6,
        "blocks 0/1/17/4096 vs 64 differ by {worst:e}"
    );
}

#[test]
fn chain_survives_sample_rate_change() {
    let s = ChainSettings::default();
    let mut c = make(48_000.0, &s, 512);
    let mut levels = Vec::new();
    for sr in [48_000.0, 96_000.0] {
        c.prepare(sr, 512);
        let x = sine(sr, 220.0, -12.0, 1.5);
        let (l, r) = run(&mut c, &x, &[512]);
        assert_clean(&l);
        assert_clean(&r);
        let from = (0.5 * sr) as usize;
        levels.push(rms_db(&l[from..]));
    }
    println!(
        "220 Hz RMS through the chain: 48 kHz {} dB, 96 kHz {} dB",
        levels[0], levels[1]
    );
    assert!(
        (levels[0] - levels[1]).abs() <= 1.0,
        "RMS 48 kHz {} dB vs 96 kHz {} dB",
        levels[0],
        levels[1]
    );
}

#[test]
fn chain_hot_input_is_finite() {
    for sr in RATES {
        let n = (0.5 * sr) as usize;
        let sig = sine(sr, 110.0, 12.0, 0.5);
        let hot: Vec<f32> = noise(5, 12.0, n)
            .iter()
            .zip(&sig)
            .map(|(a, b)| 0.5 * (a + b))
            .collect();
        for x in [sig, hot] {
            for cal in [-40.0, 0.0] {
                let s = ChainSettings {
                    cal_dbfs: cal,
                    ..max_settings()
                };
                let mut c = make(sr, &s, 256);
                let (l, r) = run(&mut c, &x, &[256]);
                assert_clean(&l);
                assert_clean(&r);
                println!("sr {sr} cal {cal}: output peak {} dBFS", peak_db(&l));
            }
        }
    }
}

#[test]
fn chain_latency_budget() {
    for sr in RATES {
        let mut s = ChainSettings::default();
        s.cab.on = false;
        s.clamp_on = false;
        s.ember_on = false;
        s.forge.channel = 1;
        s.forge.ch[0].gain = 1.0;
        let mut c = make(sr, &s, 256);
        let lat = c.latency();
        assert!(
            lat as f32 <= 0.001 * sr,
            "sr {sr}: latency {lat} samples > 1 ms"
        );
        // The declared latency does not depend on the switches.
        for (clamp_on, ember_on, cab_on, tuner_on) in [
            (true, true, true, false),
            (false, true, false, true),
            (true, false, true, false),
        ] {
            let mut t = s;
            t.clamp_on = clamp_on;
            t.ember_on = ember_on;
            t.cab.on = cab_on;
            t.tuner_on = tuner_on;
            c.set(&t);
            assert_eq!(c.latency(), lat, "sr {sr}: latency changed with {t:?}");
            assert_eq!(make(sr, &t, 256).latency(), lat);
        }
        c.set(&s);
        c.reset();
        // latency() matches the lag of the input/output cross-correlation peak.
        let n = sr as usize;
        let x = noise(21, -24.0, n);
        let (y, _) = run(&mut c, &x, &[256]);
        let from = (0.1 * sr) as usize;
        let max_lag = (0.002 * sr) as usize;
        let (mut best, mut best_lag) = (f64::MIN, 0);
        for lag in 0..max_lag {
            let cc: f64 = (from..n - max_lag)
                .map(|i| x[i] as f64 * y[i + lag] as f64)
                .sum();
            if cc > best {
                (best, best_lag) = (cc, lag);
            }
        }
        println!("sr {sr}: latency() {lat}, cross-correlation peak at {best_lag}");
        assert!(
            (best_lag as i64 - lat as i64).abs() <= 1,
            "sr {sr}: latency() {lat}, cross-correlation peak at {best_lag}"
        );
    }
}

const CLAMP_RATES: [f32; 3] = [44_100.0, 48_000.0, 96_000.0];

/// A high-gain sound: the overdrive pushed hard into channel 3.
fn high_gain(clamp_on: bool, thresh_db: f32) -> ChainSettings {
    let mut s = ChainSettings {
        clamp_on,
        ember_on: true,
        ..ChainSettings::default()
    };
    s.clamp.thresh_db = thresh_db;
    s.clamp.decay_ms = 188.0;
    s.ember.drive = 7.7;
    s.ember.tone = 8.1;
    s.ember.level = 8.4;
    s.forge.channel = 3;
    s.forge.ch[2].gain = 6.9;
    s
}

/// A plucked-string stand-in: a sawtooth through a low-pass at 800 Hz, at
/// `rms` dBFS.
fn string(sr: f32, hz: f32, rms: f32, secs: f32) -> Vec<f32> {
    let n = (secs * sr) as usize;
    let mut lp = OnePole::default();
    lp.set(800.0, sr);
    let mut x: Vec<f32> = (0..n)
        .map(|i| lp.lowpass(2.0 * (i as f32 * hz / sr + 0.5).fract() - 1.0))
        .collect();
    let g = db_to_gain(rms - rms_db(&x));
    x.iter_mut().for_each(|v| *v *= g);
    x
}

/// A held dark note, at `rms` dBFS, as a dry electric guitar gives: 40
/// partials at 1/k^2 (2.5 to 6 kHz is about 45 dB under the total), a little
/// sharp of the harmonics as a stiff string's are, and out of step with each
/// other.
fn dark_note(sr: f32, hz: f32, rms: f32, secs: f32) -> Vec<f32> {
    use std::f64::consts::TAU;
    let n = (secs * sr) as usize;
    let phases = noise(1, 0.0, 40);
    let mut x = vec![0.0f32; n];
    for (k, &phase) in phases.iter().enumerate() {
        let kf = (k + 1) as f64;
        let step = TAU * hz as f64 * kf * (1.0 + 1e-4 * kf * kf).sqrt() / sr as f64;
        for (i, v) in x.iter_mut().enumerate() {
            *v += ((step * i as f64 + TAU * phase as f64).sin() / (kf * kf)) as f32;
        }
    }
    let g = db_to_gain(rms - rms_db(&x));
    x.iter_mut().for_each(|v| *v *= g);
    x
}

/// `x` plus white noise at `rms` dBFS.
fn with_noise(x: &[f32], seed: u64, rms: f32) -> Vec<f32> {
    // Uniform noise: its RMS is 4.77 dB under its peak.
    let hiss = noise(seed, rms + 4.7712, x.len());
    x.iter().zip(&hiss).map(|(a, b)| a + b).collect()
}

/// Mean power, in dB, of the windows of `w` samples that `keep` picks by
/// their index.
fn windows_db(x: &[f32], w: usize, keep: impl Fn(usize) -> bool) -> f32 {
    let kept: Vec<f32> = x
        .chunks_exact(w)
        .enumerate()
        .filter(|(i, _)| keep(*i))
        .flat_map(|(_, c)| c.iter().copied())
        .collect();
    assert!(!kept.is_empty());
    rms_db(&kept)
}

/// A muted riff through a high-gain amp: the stops come out as loud as the
/// notes, and CLAMP turns them down without touching the notes. Each stop is
/// measured once the listener's hold and DECAY's fall are over.
#[test]
fn chain_clamp_cuts_noise_while_playing() {
    // On a 10 ms grid: 240 ms bursts, then stops of `stop` windows, measured
    // from the window `from` on.
    let burst = 24;
    for (decay_ms, stop, from) in [(188.0, 16, 12), (60.0, 8, 6)] {
        for sr in CLAMP_RATES {
            let w = (0.010 * sr) as usize;
            let mut x = Vec::new();
            for k in 0..8 {
                let hz = [73.4, 98.0][k % 2];
                x.extend(&string(sr, hz, -18.0, 1.0)[..burst * w]);
                x.extend(&string(sr, hz, -52.0, 1.0)[..stop * w]);
            }
            let x = with_noise(&x, 41, -90.0);
            let highs_of = |clamp_on: bool, thresh: f32| {
                let mut s = high_gain(clamp_on, thresh);
                s.clamp.decay_ms = decay_ms;
                let mut c = make(sr, &s, 64);
                let lat = c.latency();
                let (y, _) = run(&mut c, &x, &[64]);
                // On the input's grid; the first burst only warms the amp up.
                let y = &highs(&y, sr, 1800.0)[lat..];
                let period = burst + stop;
                (
                    windows_db(y, w, |i| i >= period && i % period < burst),
                    windows_db(y, w, |i| i >= period && i % period >= burst + from),
                )
            };
            let (off_play, off_stop) = highs_of(false, -42.0);
            for (thresh, want) in [(-42.0, 6.0), (-36.0, 12.0)] {
                let (play, stop) = highs_of(true, thresh);
                let deeper = (play - stop) - (off_play - off_stop);
                let moved = play - off_play;
                let case = format!("sr {sr}, DECAY {decay_ms}, THRESH {thresh}");
                println!("{case}: stops {deeper:.1} dB deeper, notes move {moved:.2} dB");
                assert!(deeper >= want, "{case}: stops only {deeper} dB deeper");
                assert!(moved.abs() <= 0.5, "{case}: notes move {moved} dB");
            }
        }
    }
}

/// A hissing guitar into the same amp, a dark note: once it has died down to
/// THRESH the gate takes the hiss under it down; 6 dB higher it leaves the
/// sound alone, hiss included.
#[test]
fn chain_clamp_tames_a_noisy_guitar() {
    for sr in CLAMP_RATES {
        let thresh = -50.0;
        let play = |x: &[f32], on: bool| run(&mut make(sr, &high_gain(on, thresh), 64), x, &[64]).0;
        let from = (0.5 * sr) as usize;
        let highs_db = |y: &[f32]| rms_db(&band(y, sr, 1800.0, 8000.0)[from..]);

        let clean = dark_note(sr, 110.0, thresh, 1.5);
        let dark = rms_db(&band(&clean, sr, 2500.0, 6000.0)) - rms_db(&clean);
        assert!(
            (-50.0..-42.0).contains(&dark),
            "sr {sr}: {dark} dB of highs"
        );
        let hissing = with_noise(&clean, 43, -62.0);
        let (off, on) = (
            highs_db(&play(&hissing, false)),
            highs_db(&play(&hissing, true)),
        );
        let excess = off - highs_db(&play(&clean, false));
        println!(
            "sr {sr}: hiss adds {excess:.1} dB of highs, CLAMP takes {:.1} off",
            off - on
        );
        assert!(excess >= 5.0, "sr {sr}: hiss only adds {excess} dB");
        assert!(off - on >= 6.0, "sr {sr}: only {} dB less highs", off - on);

        let loud = with_noise(&dark_note(sr, 110.0, thresh + 7.0, 1.5), 43, -62.0);
        let same = play(&loud, true) == play(&loud, false);
        assert!(same, "sr {sr}: changed 7 dB over THRESH");

        let hiss = with_noise(&silence((1.5 * sr) as usize), 43, -62.0);
        let less = highs_db(&play(&hiss, false)) - highs_db(&play(&hiss, true));
        println!("sr {sr}: no note, 12 dB under THRESH, {less:.1} dB less hiss");
        assert!(less >= 25.0, "sr {sr}: only {less} dB less hiss");
    }
}

/// THRESH low, as the saved projects have it: a loud string sounds exactly
/// as it does without CLAMP.
#[test]
fn chain_author_threshold_is_unchanged_when_loud() {
    for sr in CLAMP_RATES {
        let mut x = Vec::new();
        for k in 0..4 {
            x.extend(string(sr, [73.4, 98.0][k % 2], -18.0, 0.24));
        }
        let x = with_noise(&x, 47, -90.0);
        let (on, _) = run(&mut make(sr, &high_gain(true, -61.0), 64), &x, &[64]);
        let (off, _) = run(&mut make(sr, &high_gain(false, -61.0), 64), &x, &[64]);
        let from = (0.2 * sr) as usize;
        assert!(rms_db(&off[from..]) > -40.0, "no output");
        let first_ok = (0..x.len())
            .rfind(|&i| on[i] != off[i])
            .map_or(0, |i| i + 1);
        println!(
            "sr {sr}: identical from {:.0} ms",
            1000.0 * first_ok as f32 / sr
        );
        assert_eq!(on[from..], off[from..], "sr {sr}");
    }
}

/// 1200 * log2(a / b).
fn cents(a: f32, b: f32) -> f32 {
    1200.0 * (a as f64 / b as f64).log2() as f32
}

#[test]
fn chain_tuner_mutes() {
    for sr in [44_100.0, 48_000.0, 96_000.0] {
        let x = sine(sr, 110.0, -12.0, 2.0);
        let on_at = (0.5 * sr) as usize;
        // Tuner off, then switched on at 0.5 s.
        let mut c = make(sr, &ChainSettings::default(), 128);
        assert!(c.tuner().is_none());
        let (l1, _) = run(&mut c, &x[..on_at], &[128]);
        assert!(
            peak_db(&l1[on_at / 2..]) > -40.0,
            "sr {sr}: no sound before the tuner"
        );
        c.set(&ChainSettings {
            tuner_on: true,
            ..ChainSettings::default()
        });
        let (l2, r2) = run(&mut c, &x[on_at..], &[128]);
        let after = (0.010 * sr) as usize;
        assert!(peak_db(&l2[after..]) <= -120.0, "sr {sr}: L not muted");
        assert!(peak_db(&r2[after..]) <= -120.0, "sr {sr}: R not muted");
        let r = c.tuner().expect("tuner reading");
        let err = cents(r.freq_hz, 110.0);
        println!("sr {sr}: tuner {} Hz ({err} cents)", r.freq_hz);
        assert!(err.abs() <= 1.0, "sr {sr}: tuner reads {} Hz", r.freq_hz);
        // Switched off: the sound comes back and the tuner keeps reading.
        c.set(&ChainSettings::default());
        let (l3, _) = run(&mut c, &x[..on_at], &[128]);
        assert!(
            peak_db(&l3[on_at / 2..]) > -40.0,
            "sr {sr}: no sound after the tuner"
        );
        assert!(c.tuner().is_some());

        // Tuner on from the start: muted from the first sample.
        let s = ChainSettings {
            tuner_on: true,
            ..ChainSettings::default()
        };
        let mut c = make(sr, &s, 128);
        let (l, _) = run(&mut c, &x, &[128]);
        assert!(peak_db(&l) <= -120.0, "sr {sr}: not muted from the start");
        let r = c.tuner().expect("tuner reading");
        assert!(
            cents(r.freq_hz, 110.0).abs() <= 1.0,
            "sr {sr}: tuner reads {} Hz",
            r.freq_hz
        );
    }
}

/// The tuner closed still listens (rule R45), and leaves the sound alone.
#[test]
fn chain_tuner_listens_while_closed() {
    for sr in [44_100.0, 48_000.0] {
        let x = sine(sr, 73.416, -20.0, 1.0);
        let mut closed = make(sr, &ChainSettings::default(), 128);
        let (l, r) = run(&mut closed, &x, &[128]);
        let reading = closed.tuner().expect("tuner reading");
        let err = cents(reading.freq_hz, 73.416);
        assert!(err.abs() <= 1.0, "sr {sr}: {} Hz", reading.freq_hz);
        // Sample for sample what is heard with the tuner open and passing
        // the sound through: nothing is cut, closed.
        let thru = ChainSettings {
            tuner_on: true,
            tuner_thru: true,
            ..ChainSettings::default()
        };
        let (want_l, want_r) = run(&mut make(sr, &thru, 128), &x, &[128]);
        assert!(peak_db(&want_l) > -40.0, "sr {sr}: silent");
        assert_eq!((l, r), (want_l, want_r), "sr {sr}");
    }
}

/// Opening the tuner on a note that is already read does not forget it.
#[test]
fn chain_tuner_keeps_its_reading_when_opened() {
    let sr = 48_000.0;
    let x = sine(sr, 73.416, -20.0, 1.0);
    let mut c = make(sr, &ChainSettings::default(), 128);
    run(&mut c, &x, &[128]);
    let before = c.tuner();
    assert!(before.is_some());
    c.set(&ChainSettings {
        tuner_on: true,
        ..ChainSettings::default()
    });
    assert_eq!(c.tuner(), before);
}

/// The tuner on with `tuner_thru` (its BYPASS output, rule R42): it still
/// reads, and the output is the chain's own, sample for sample.
#[test]
fn chain_tuner_thru_is_heard() {
    let sr = 48_000.0;
    let x = sine(sr, 110.0, -12.0, 1.0);
    let mut off = make(sr, &ChainSettings::default(), 128);
    let (want_l, want_r) = run(&mut off, &x, &[128]);
    assert!(peak_db(&want_l) > -40.0);
    let thru = ChainSettings {
        tuner_on: true,
        tuner_thru: true,
        ..ChainSettings::default()
    };
    let mut c = make(sr, &thru, 128);
    let (l, r) = run(&mut c, &x, &[128]);
    assert_eq!((l, r), (want_l, want_r));
    let reading = c.tuner().expect("tuner reading");
    assert!(
        cents(reading.freq_hz, 110.0).abs() <= 1.0,
        "{}",
        reading.freq_hz
    );
    // Through, then muted: the 5 ms fade.
    c.set(&ChainSettings {
        tuner_thru: false,
        ..thru
    });
    let (l, _) = run(&mut c, &x[..(0.1 * sr) as usize], &[128]);
    assert!(peak_db(&l[(0.010 * sr) as usize..]) <= -120.0);
    // Off, `tuner_thru` changes nothing.
    let mut c = make(
        sr,
        &ChainSettings {
            tuner_thru: true,
            ..ChainSettings::default()
        },
        128,
    );
    let (l, _) = run(&mut c, &x, &[128]);
    assert_eq!(
        l,
        run(&mut make(sr, &ChainSettings::default(), 128), &x, &[128]).0
    );
}

#[test]
fn chain_no_click_on_bypass() {
    let sr = 48_000.0;
    // A -30 dBFS sine: CLAMP (threshold -20 dB) closes on it and EMBER
    // clips it, so each switch really changes the signal. FORGE on its clean
    // channel at low gain keeps the chain nearly linear, so a step at the
    // switch is not hidden by the amp's own clipping. Checked with and
    // without the cabinet. 1 kHz, as for the cabinet's own bypass test: at
    // low frequencies the slope of any 5 ms linear crossfade between two
    // different signals is already more than the 10 % margin of
    // `assert_no_click` over the sine's own steps (with no fade at all, the
    // check fails here by a factor of 2 to 3 for either switch).
    let x = sine(sr, 1000.0, -30.0, 1.5);
    let block = 64;
    let (on_at, off_at) = (24_000, 48_000); // multiples of the block size
    type Toggle = fn(&mut ChainSettings, bool);
    let toggles: [(&str, Toggle); 2] = [
        ("ember_on", |s, v| s.ember_on = v),
        ("clamp_on", |s, v| s.clamp_on = v),
    ];
    for cab_on in [false, true] {
        for (name, toggle) in toggles {
            let mut s = ChainSettings::default();
            s.clamp.thresh_db = -20.0;
            s.forge.channel = 1;
            s.forge.ch[0].gain = 1.0;
            s.cab.on = cab_on;
            let mut c = make(sr, &s, block);
            let (mut l, _) = run(&mut c, &x[..on_at], &[block]);
            toggle(&mut s, true);
            c.set(&s);
            l.extend(run(&mut c, &x[on_at..off_at], &[block]).0);
            toggle(&mut s, false);
            c.set(&s);
            l.extend(run(&mut c, &x[off_at..], &[block]).0);
            assert_clean(&l);
            // The switch changes the output (the check is not vacuous). The
            // two windows are 500 periods apart, so they are in phase.
            let w = (0.1 * sr) as usize;
            let (off, on) = (&l[on_at - w..on_at], &l[off_at - w..off_at]);
            let diff: Vec<f32> = off.iter().zip(on).map(|(a, b)| a - b).collect();
            let change = rms_db(&diff) - rms_db(off);
            println!("cab {cab_on}, {name}: change {change:.1} dB");
            assert!(
                change > -10.0,
                "cab {cab_on}, {name}: the switch changes nothing"
            );
            assert_no_click(&l, on_at, sr);
            assert_no_click(&l, off_at, sr);
        }
    }
}

#[test]
fn chain_process_no_alloc() {
    let sr = 48_000.0;
    let mut c = make(sr, &ChainSettings::default(), 256);
    let x = filtered_noise(3, sr, 1.0);
    let mut l = vec![0.0; x.len()];
    let mut r = vec![0.0; x.len()];
    let mut on = ChainSettings {
        clamp_on: true,
        ember_on: true,
        tuner_on: true,
        out_db: -3.0,
        ..ChainSettings::default()
    };
    on.forge.channel = 1;
    on.forge.geq_on = true;
    on.cab.on = false;
    run_no_alloc(|| {
        let mut start = 0;
        for (k, b) in [256usize, 17, 0, 1, 1000, 64].iter().cycle().enumerate() {
            if start >= x.len() {
                break;
            }
            if k % 7 == 3 {
                c.set(&on);
            } else if k % 7 == 6 {
                c.set(&ChainSettings::default());
            }
            let end = (start + b).min(x.len());
            c.process(&x[start..end], &mut l[start..end], &mut r[start..end]);
            start = end;
        }
        c.reset();
        let _ = c.tuner();
        let _ = c.levels();
    });
    assert_clean(&l);
}

/// The DI notes of `assets/di/notes`, each brought to the -12 dBFS
/// reference peak (what calibration does): (name, sample rate, samples).
fn di_notes() -> Vec<(String, f32, Vec<f32>)> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/di/notes");
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("wav")))
        .collect();
    files.sort();
    assert!(!files.is_empty(), "no WAV in {}", dir.display());
    files
        .iter()
        .map(|path| {
            let mut reader = hound::WavReader::open(path).unwrap();
            let spec = reader.spec();
            let ch = spec.channels as usize;
            let samples: Vec<f32> = match spec.sample_format {
                hound::SampleFormat::Float => reader.samples::<f32>().map(Result::unwrap).collect(),
                hound::SampleFormat::Int => {
                    let scale = 1.0 / (1i64 << (spec.bits_per_sample - 1)) as f32;
                    reader
                        .samples::<i32>()
                        .map(|s| s.unwrap() as f32 * scale)
                        .collect()
                }
            };
            let mut x: Vec<f32> = samples.chunks(ch).map(|f| f[0]).collect();
            let g = 10f32.powf((-12.0 - peak_db(&x)) / 20.0);
            x.iter_mut().for_each(|v| *v *= g);
            let name = path.file_stem().unwrap().to_string_lossy().to_string();
            (name, spec.sample_rate as f32, x)
        })
        .collect()
}

/// Output peak range (quietest, loudest) of the DI notes through `s`, dBFS.
fn note_peaks(s: &ChainSettings, verbose: bool) -> (f32, f32) {
    let (mut loudest, mut quietest) = (f32::MIN, f32::MAX);
    for (name, sr, x) in di_notes() {
        let mut c = make(sr, s, 512);
        let (l, _) = run(&mut c, &x, &[512]);
        assert_clean(&l);
        let p = peak_db(&l);
        if verbose {
            println!(
                "{name} ({sr} Hz): input peak {:.1} dBFS, output peak {p:.1} dBFS, RMS {:.1} dB",
                peak_db(&x),
                rms_db(&l)
            );
        }
        loudest = loudest.max(p);
        quietest = quietest.min(p);
    }
    (quietest, loudest)
}

/// Gain staging (ruling R19): the real DI notes, brought to the -12 dBFS
/// reference peak, through the default chain. The output peak must stay
/// between -30 and 0 dBFS.
#[test]
fn chain_default_gain_staging() {
    let (quietest, loudest) = note_peaks(&ChainSettings::default(), true);
    println!("default output peak: {quietest:.1} to {loudest:.1} dBFS");
    assert!(
        loudest <= 0.0 && quietest >= -30.0,
        "default output peak {quietest} to {loudest} dBFS"
    );
}

/// Level report (not a gate): `cargo test --release --test chain -- --ignored --nocapture`.
#[test]
#[ignore]
fn chain_level_report() {
    let d = ChainSettings::default();
    let mut cases: Vec<(String, ChainSettings)> = Vec::new();
    for ch in 1..=3u8 {
        for ember_on in [false, true] {
            for cab_on in [true, false] {
                let mut s = d;
                s.forge.channel = ch;
                s.ember_on = ember_on;
                s.cab.on = cab_on;
                cases.push((format!("ch {ch} ember {ember_on} cab {cab_on}"), s));
            }
        }
        let mut s = d;
        s.forge.channel = ch;
        s.forge.ch[ch as usize - 1].gain = 10.0;
        s.forge.ch[ch as usize - 1].master = 10.0;
        cases.push((format!("ch {ch} gain 10 master 10"), s));
    }
    for (name, s) in cases {
        let (q, l) = note_peaks(&s, false);
        println!("{name}: output peak {q:.1} to {l:.1} dBFS");
    }
}

fn level_db(v: f32) -> f32 {
    20.0 * v.max(1e-30).log10()
}

#[test]
fn chain_levels_follow_signal() {
    for sr in RATES {
        // The reference: a -12 dBFS peak sine with the calibration at -12
        // (unity gain), i.e. -15 dB RMS at the input.
        let x = sine(sr, 220.0, -12.0, 2.0);
        let mut c = make(sr, &ChainSettings::default(), 256);
        assert_eq!(c.levels(), (0.0, 0.0), "sr {sr}: levels before any signal");
        let (l, _) = run(&mut c, &x, &[256]);
        let (input, output) = c.levels();
        println!(
            "sr {sr}: input {:.2} dB, output {:.2} dB RMS",
            level_db(input),
            level_db(output)
        );
        assert!(
            (level_db(input) + 15.0).abs() <= 0.2,
            "sr {sr}: input level {} dB",
            level_db(input)
        );
        // The output level is the left output's RMS.
        let tail = &l[(1.0 * sr) as usize..];
        assert!(
            (level_db(output) - rms_db(tail)).abs() <= 0.3,
            "sr {sr}: output level {} dB, output RMS {} dB",
            level_db(output),
            rms_db(tail)
        );

        // The input level is taken after the calibration gain.
        let s = ChainSettings {
            cal_dbfs: -24.0, // +12 dB
            ..ChainSettings::default()
        };
        let mut c = make(sr, &s, 256);
        run(&mut c, &x, &[256]);
        let input = level_db(c.levels().0);
        assert!(
            (input + 3.0).abs() <= 0.2,
            "sr {sr}: calibrated input {input} dB"
        );

        // The output level is taken after the volume.
        let quiet = ChainSettings {
            out_db: -20.0,
            ..ChainSettings::default()
        };
        let mut q = make(sr, &quiet, 256);
        run(&mut q, &x, &[256]);
        let drop = level_db(q.levels().1) - level_db(output);
        assert!(
            (drop + 20.0).abs() <= 0.2,
            "sr {sr}: volume -20 dB moves the output level {drop} dB"
        );

        // Tuner open: the output is muted, and so is its level; the input
        // level still follows the signal.
        let tuner = ChainSettings {
            tuner_on: true,
            ..ChainSettings::default()
        };
        let mut c = make(sr, &tuner, 256);
        run(&mut c, &x[..(0.1 * sr) as usize], &[256]);
        let (input, output) = c.levels();
        assert!(
            level_db(output) < -80.0,
            "sr {sr}: tuner open, output level {} dB",
            level_db(output)
        );
        assert!(
            level_db(input) > -25.0,
            "sr {sr}: tuner open, input level {} dB",
            level_db(input)
        );

        // Block sizes do not change the levels; `reset` clears them.
        let mut a = make(sr, &ChainSettings::default(), 4096);
        run(&mut a, &x, &[1, 17, 4096, 300]);
        let (ai, ao) = a.levels();
        let mut b = make(sr, &ChainSettings::default(), 4096);
        run(&mut b, &x, &[4096]);
        let (bi, bo) = b.levels();
        assert!(
            (ai - bi).abs() <= 1e-6 * bi && (ao - bo).abs() <= 1e-6 * bo,
            "sr {sr}: block sizes change the levels"
        );
        a.reset();
        assert_eq!(a.levels(), (0.0, 0.0), "sr {sr}: levels after reset");
    }
}

// ------------------------------------------------------- the board's order

use Pedal::{Chorus, Clamp, Ember, Flanger, Phaser};

/// Everything on, in the given order.
fn on_board(before: &[Pedal], after: &[Pedal]) -> ChainSettings {
    ChainSettings {
        clamp_on: true,
        ember_on: true,
        chorus_on: true,
        phaser_on: true,
        flanger_on: true,
        board: BoardOrder::new(before, after),
        ..Default::default()
    }
}

fn play_64(sr: f32, s: &ChainSettings, x: &[f32]) -> (Vec<f32>, Vec<f32>) {
    run(&mut make(sr, s, 64), x, &[64])
}

#[test]
fn board_order_is_heard() {
    let sr = 48_000.0;
    let x = filtered_noise(3, sr, 1.0);
    let base = play_64(sr, &on_board(&[Clamp, Ember, Phaser], &[]), &x);
    let swapped = play_64(sr, &on_board(&[Clamp, Phaser, Ember], &[]), &x);
    let after = play_64(sr, &on_board(&[Clamp, Ember], &[Phaser]), &x);
    assert!(max_diff(&base.0, &swapped.0) > 0.01);
    assert!(max_diff(&base.0, &after.0) > 0.01);
}

#[test]
fn board_is_stereo_only_after_the_cabinet() {
    let sr = 48_000.0;
    let x = filtered_noise(4, sr, 2.0);
    for p in [Chorus, Phaser, Flanger] {
        let (l, r) = play_64(sr, &on_board(&[Clamp, Ember, p], &[]), &x);
        assert_eq!(l, r, "{p:?} before the amp");
        let (l, r) = play_64(sr, &on_board(&[Clamp, Ember], &[p]), &x);
        let side: Vec<f32> = l.iter().zip(&r).map(|(l, r)| l - r).collect();
        let side = rms_db(&side[48_000..]) - rms_db(&l[48_000..]);
        assert!(side > -20.0, "{p:?} after the cabinet: side at {side} dB");
    }
}

/// The board `s` with its pedals after the amp in the effects loop, or not.
fn looped(s: &ChainSettings, fx_loop: bool) -> ChainSettings {
    ChainSettings { fx_loop, ..*s }
}

/// Without a pedal to hear in it, the loop is not there, to the bit.
#[test]
fn loop_is_silent_when_empty() {
    for sr in RATES {
        let x = filtered_noise(11, sr, 0.4);
        for after in [&[][..], &[Clamp]] {
            let s = on_board(&[Ember], after);
            let a = play_64(sr, &looped(&s, true), &x);
            assert_eq!(a, play_64(sr, &looped(&s, false), &x), "sr {sr} {after:?}");
        }
    }
}

/// With its pedals switched off, going through the loop sounds like not
/// going through it: same level, same timing, both sides alike.
#[test]
fn loop_changes_nothing_by_itself() {
    for sr in RATES {
        for model in [AmpModel::Forge, AmpModel::Rampart] {
            let mut s = on_board(&[Clamp, Ember], &[Chorus]);
            (s.model, s.clamp_on, s.chorus_on) = (model, false, false);
            s.forge.channel = 1;
            let from = (0.3 * sr) as usize;
            for hz in [110.0, 440.0, 2_000.0] {
                let x = sine(sr, hz, -18.0, 0.8);
                let (l, r) = play_64(sr, &looped(&s, true), &x);
                let (want, _) = play_64(sr, &looped(&s, false), &x);
                assert_eq!(l, r, "sr {sr} {model:?}");
                let off = rms_db(&l[from..]) - rms_db(&want[from..]);
                assert!(off.abs() < 0.5, "sr {sr} {model:?} {hz} Hz: {off} dB");
                let diff: Vec<f32> = l.iter().zip(&want).map(|(a, b)| a - b).collect();
                let diff = rms_db(&diff[from..]) - rms_db(&want[from..]);
                println!("sr {sr} {model:?} {hz} Hz: level {off:.2} dB, difference {diff:.1} dB");
            }
        }
    }
}

/// The chorus before the power amp is not the chorus after the microphone,
/// and it is stereo in both places.
#[test]
fn loop_is_heard() {
    let sr = 48_000.0;
    let x = filtered_noise(12, sr, 1.5);
    let s = on_board(&[Clamp, Ember], &[Chorus]);
    let (l, r) = play_64(sr, &looped(&s, true), &x);
    let (m, _) = play_64(sr, &looped(&s, false), &x);
    assert!(max_diff(&l, &m) > 0.01);
    assert!(max_diff(&l, &r) > 0.01);
}

/// Back in the loop, nothing is left of what it last played.
#[test]
fn loop_leaves_no_old_sound() {
    let sr = 48_000.0;
    let s = on_board(&[], &[Chorus]);
    let mut c = make(sr, &looped(&s, true), 64);
    run(&mut c, &filtered_noise(13, sr, 0.5), &[64]);
    c.set(&looped(&s, false));
    run(&mut c, &silence(24_000), &[64]);
    c.set(&looped(&s, true));
    let (l, r) = run(&mut c, &silence(24_000), &[64]);
    for y in [&l, &r] {
        assert!(peak_db(&y[..]) < -80.0, "{} dB", peak_db(y));
    }
}

/// A pedal off the board is the same as a pedal switched off.
#[test]
fn board_absent_is_off() {
    let sr = 48_000.0;
    let x = filtered_noise(5, sr, 0.5);
    // In the loop, only the way through it is heard.
    let mut off = looped(&on_board(&[Clamp, Ember], &[Chorus]), false);
    (off.clamp_on, off.ember_on, off.chorus_on) = (false, false, false);
    assert_eq!(play_64(sr, &on_board(&[], &[]), &x), play_64(sr, &off, &x));
}

#[test]
fn board_never_moves_the_latency() {
    for sr in [44_100.0, 48_000.0, 96_000.0, 192_000.0] {
        let want = make(sr, &ChainSettings::default(), 64).latency();
        for (b, a) in [
            (&[][..], &[][..]),
            (&[Ember, Chorus], &[Clamp]),
            (&[Clamp], &[Ember, Flanger]),
        ] {
            assert_eq!(make(sr, &on_board(b, a), 64).latency(), want);
        }
    }
}

fn shuffle() -> [ChainSettings; 6] {
    [
        on_board(&[Clamp, Ember], &[]),
        on_board(&[Ember, Clamp], &[Chorus]),
        on_board(&[Clamp, Phaser], &[Chorus, Ember]),
        on_board(&[], &[Flanger, Chorus]),
        on_board(&[Flanger, Ember, Clamp], &[Phaser]),
        looped(&on_board(&[Flanger, Ember, Clamp], &[Phaser]), false),
    ]
}

/// Goes through `shuffle` while playing, a new order every `step` samples.
fn play_orders(max_block: usize, chunk: usize, step: usize, x: &[f32]) -> (Vec<f32>, Vec<f32>) {
    let orders = shuffle();
    let mut c = make(48_000.0, &orders[0], max_block);
    let (mut l, mut r) = (vec![0.0; x.len()], vec![0.0; x.len()]);
    let mut at = 0;
    while at < x.len() {
        if at % step == 0 {
            c.set(&orders[(at / step) % orders.len()]);
        }
        let end = (at + chunk).min(x.len()).min((at / step + 1) * step);
        c.process(&x[at..end], &mut l[at..end], &mut r[at..end]);
        at = end;
    }
    (l, r)
}

/// Also with orders that come faster than the 24 ms each one takes.
#[test]
fn board_change_does_not_depend_on_blocks() {
    let x = filtered_noise(6, 48_000.0, 1.0);
    for step in [6_000, 480] {
        let a = play_orders(512, 512, step, &x);
        let b = play_orders(64, 37, step, &x);
        assert!(max_diff(&a.0, &b.0) < 1e-6 && max_diff(&a.1, &b.1) < 1e-6);
    }
}

/// The output fades to nothing, stays there and comes back: no step that the
/// sound itself does not make.
#[test]
fn board_change_does_not_click() {
    let sr = 48_000.0;
    let x = sine(sr, 110.0, -26.0, 1.5);
    let step = 12_000;
    let orders = shuffle();
    let steepest = |(l, r): &(Vec<f32>, Vec<f32>)| {
        [l, r]
            .iter()
            .flat_map(|y| y[4_800..].windows(2))
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0, f32::max)
    };
    let alone = orders
        .iter()
        .map(|s| steepest(&play_64(sr, s, &x)))
        .fold(0.0, f32::max);
    let changing = play_orders(64, 64, step, &x);
    let got = steepest(&changing);
    assert!(got <= alone * 1.1, "slope {got} against {alone}");
    for k in 1..orders.len() {
        // 8 ms down (384 samples), then 8 ms of nothing.
        let hold = &changing.0[k * step + 385..k * step + 767];
        assert!(hold.iter().all(|y| *y == 0.0), "order {k} is taken aloud");
    }
}

#[test]
fn board_change_no_alloc() {
    let orders = shuffle();
    let mut c = make(48_000.0, &orders[0], 128);
    let x = filtered_noise(7, 48_000.0, 0.01);
    let (mut l, mut r) = (vec![0.0; x.len()], vec![0.0; x.len()]);
    run_no_alloc(|| {
        for _ in 0..4 {
            for s in &orders {
                c.set(s);
                for _ in 0..4 {
                    c.process(&x, &mut l, &mut r);
                }
            }
        }
    });
}
