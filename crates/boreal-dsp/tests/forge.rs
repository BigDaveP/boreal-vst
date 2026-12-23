use boreal_dsp::Mono;
use boreal_dsp::amp::forge::*;
use boreal_dsp::testkit::*;

#[global_allocator]
static A: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

const RATES: [f32; 4] = [44_100.0, 48_000.0, 96_000.0, 192_000.0];
/// Reference level: a hard pick after calibration.
const REF_DBFS: f32 = -12.0;

fn make(sr: f32, s: ForgeSettings) -> Forge {
    let mut f = Forge::new();
    f.set(&s);
    f.prepare(sr, 2048);
    f
}

/// Defaults on channel `c`.
fn on_channel(c: u8) -> ForgeSettings {
    ForgeSettings {
        channel: c,
        ..ForgeSettings::default()
    }
}

/// Every knob at `v` on every channel, resonance too; GEQ on, every band at `geq`.
fn all_knobs(c: u8, v: f32, geq: f32) -> ForgeSettings {
    let k = ForgeChannelSettings {
        gain: v,
        bass: v,
        mid: v,
        treble: v,
        presence: v,
        master: v,
    };
    ForgeSettings {
        channel: c,
        ch: [k; 3],
        geq_on: true,
        geq_db: [geq; 5],
        resonance: v,
    }
}

/// Runs a 220 Hz sine at the reference level for 1 s and returns the
/// steady-state output (last 0.75 s).
fn steady_220(sr: f32, s: ForgeSettings) -> Vec<f32> {
    let mut f = make(sr, s);
    let y = process_in_blocks(&mut f, &sine(sr, 220.0, REF_DBFS, 1.0), 64);
    y[(0.25 * sr) as usize..].to_vec()
}

/// Amplitude (linear, relative to full scale) of each harmonic k * f0,
/// k = 1.., up to 20 kHz.
fn harmonics(y: &[f32], sr: f32, f0: f32) -> Vec<f32> {
    let mut out = Vec::new();
    let mut k = 1.0;
    while k * f0 < 20_000.0f32.min(0.45 * sr) {
        out.push(10f32.powf(magnitude_db_at(y, sr, k * f0) / 20.0));
        k += 1.0;
    }
    out
}

/// Total harmonic distortion (ratio): harmonics 2.. against the fundamental.
fn thd(y: &[f32], sr: f32, f0: f32) -> f32 {
    let h = harmonics(y, sr, f0);
    h[1..].iter().map(|a| a * a).sum::<f32>().sqrt() / h[0]
}

#[test]
fn forge_defaults_match_the_brief() {
    let s = ForgeSettings::default();
    assert_eq!(s.channel, 3);
    let c = |gain, bass, mid, treble, presence, master| ForgeChannelSettings {
        gain,
        bass,
        mid,
        treble,
        presence,
        master,
    };
    assert_eq!(s.ch[0], c(4.0, 5.0, 5.0, 6.0, 5.0, 8.0));
    assert_eq!(s.ch[1], c(6.0, 5.0, 6.0, 6.0, 5.0, 5.0));
    assert_eq!(s.ch[2], c(7.0, 6.0, 4.0, 6.0, 6.0, 5.0));
    assert!(!s.geq_on);
    assert_eq!(s.geq_db, [3.0, 0.0, -4.0, 0.0, 3.0]);
    assert_eq!(s.resonance, 5.0);
    assert_eq!(FORGE_GEQ_HZ, [80.0, 240.0, 750.0, 2200.0, 6600.0]);
}

#[test]
fn forge_channels_rise_in_gain() {
    for sr in RATES {
        let t: Vec<f32> = (1..=3)
            .map(|c| thd(&steady_220(sr, on_channel(c)), sr, 220.0))
            .collect();
        assert!(t[0] < t[1] && t[1] < t[2], "sr {sr}: THD {t:?}");
        let mut low = on_channel(1);
        low.ch[0].gain = 2.0;
        let t1 = thd(&steady_220(sr, low), sr, 220.0);
        assert!(t1 < 0.05, "sr {sr}: channel 1 gain 2 THD {t1}");
    }
}

#[test]
fn forge_channel_1_is_clean() {
    // Channel 1 at its defaults (gain 4) stays a clean channel.
    for sr in RATES {
        let t = thd(&steady_220(sr, on_channel(1)), sr, 220.0);
        eprintln!("sr {sr}: channel 1 default THD {:.2} %", 100.0 * t);
        assert!(t < 0.03, "sr {sr}: channel 1 default THD {t}");
    }
}

/// Runs a sine for 1 s and returns the steady-state output (last 0.75 s).
fn steady(sr: f32, s: ForgeSettings, hz: f32, dbfs: f32) -> Vec<f32> {
    let mut f = make(sr, s);
    let y = process_in_blocks(&mut f, &sine(sr, hz, dbfs, 1.0), 64);
    y[(0.25 * sr) as usize..].to_vec()
}

/// Channel 3 at `gain`, tone stack near flat (BASS 0, MID 10, TREBLE 10,
/// PRESENCE 0, RESONANCE 0), defaults otherwise.
fn ch3_flat(gain: f32) -> ForgeSettings {
    let mut s = on_channel(3);
    let k = &mut s.ch[2];
    k.gain = gain;
    k.bass = 0.0;
    k.mid = 10.0;
    k.treble = 10.0;
    k.presence = 0.0;
    s.resonance = 0.0;
    s
}

#[test]
fn forge_channel_3_is_high_gain() {
    // A modern high-gain lead channel: at the defaults (GAIN 7) it is
    // saturated over the whole picking range, and its knob still spans
    // crunch (GAIN 0) to saturation.
    for sr in RATES {
        // 1. Low E from a soft (-30 dBFS) to a hard (-12 dBFS) pick: the
        //    output level barely moves.
        let level = |dbfs: f32| rms_db(&steady(sr, on_channel(3), 82.4, dbfs));
        let (soft, hard) = (level(-30.0), level(REF_DBFS));
        eprintln!("sr {sr}: GAIN 7, -30 dBFS in: {soft:.1} dB, -12 dBFS in: {hard:.1} dB");
        assert!(
            (hard - soft).abs() <= 4.0,
            "sr {sr}: GAIN 7 output {soft} dB at -30 dBFS, {hard} dB at -12 dBFS"
        );
        // 2. Real distortion at GAIN 7, even at a moderate pick.
        let t7 = thd(&steady(sr, ch3_flat(7.0), 110.0, -24.0), sr, 110.0);
        eprintln!(
            "sr {sr}: GAIN 7, flat stack, -24 dBFS: THD {:.1} %",
            100.0 * t7
        );
        assert!(t7 >= 0.5, "sr {sr}: GAIN 7 THD {t7} at -24 dBFS");
        // 3. GAIN 0 is clearly less distorted than GAIN 7 at the reference.
        let at_ref = |gain: f32| thd(&steady(sr, ch3_flat(gain), 110.0, REF_DBFS), sr, 110.0);
        let (t0, t7) = (at_ref(0.0), at_ref(7.0));
        eprintln!(
            "sr {sr}: flat stack, -12 dBFS: THD {:.1} % at GAIN 0, {:.1} % at GAIN 7",
            100.0 * t0,
            100.0 * t7
        );
        assert!(
            t0 <= 0.5 * t7,
            "sr {sr}: THD {t0} at GAIN 0, {t7} at GAIN 7"
        );
    }
}

#[test]
fn forge_gain_knob_lives() {
    // Each of harmonics 3 to 9, relative to the fundamental, rises >= 10 dB.
    for sr in RATES {
        let rel = |gain: f32| {
            let mut s = on_channel(3);
            s.ch[2].gain = gain;
            let h = harmonics(&steady_220(sr, s), sr, 220.0);
            (2..9)
                .map(|k| 20.0 * (h[k] / h[0]).log10())
                .collect::<Vec<f32>>()
        };
        let (lo, hi) = (rel(2.0), rel(9.0));
        for k in 0..7 {
            assert!(
                hi[k] >= lo[k] + 10.0,
                "sr {sr}: H{} {} dB -> {} dB (all: {lo:?} -> {hi:?})",
                k + 3,
                lo[k],
                hi[k]
            );
        }
    }
}

#[test]
fn forge_geq_v() {
    for sr in RATES {
        let level = |on: bool| {
            let mut s = on_channel(1);
            s.ch[0].gain = 1.0;
            s.geq_on = on;
            s.geq_db = [0.0, 0.0, -12.0, 0.0, 0.0];
            let mut f = make(sr, s);
            let y = process_in_blocks(&mut f, &sine(sr, 750.0, REF_DBFS, 1.0), 64);
            magnitude_db_at(&y[(0.25 * sr) as usize..], sr, 750.0)
        };
        let (off, on) = (level(false), level(true));
        assert!(on <= off - 8.0, "sr {sr}: off {off} dB, on {on} dB");
    }
}

fn aliasing(sr: f32, s: ForgeSettings) -> (f32, f32) {
    let hz = aliasing_probe_hz(sr, 3000.0, 1.0);
    let mut f = make(sr, s);
    let y = process_in_blocks(&mut f, &sine(sr, hz, REF_DBFS, 2.0), 64);
    // Analyse a whole second so the probe stays on a bin.
    (aliasing_db(&y[sr as usize..], sr, hz), hz)
}

#[test]
fn forge_aliasing() {
    // The brief's case: channel 3, gain 10, defaults otherwise, 48 kHz.
    let mut s = on_channel(3);
    s.ch[2].gain = 10.0;
    let (a, hz) = aliasing(48_000.0, s);
    assert!(a < -60.0, "aliasing {a} dB at {hz} Hz");
}

#[test]
fn forge_aliasing_everything_at_maximum() {
    // Ruling R14: "gain maximum" includes MASTER. Every channel at gain 10
    // and master 10, presence at both ends.
    for sr in [48_000.0, 44_100.0] {
        for c in 1..=3 {
            for presence in [0.0, 10.0] {
                let mut s = on_channel(c);
                let k = &mut s.ch[c as usize - 1];
                k.gain = 10.0;
                k.master = 10.0;
                k.presence = presence;
                let (a, hz) = aliasing(sr, s);
                eprintln!("sr {sr} ch {c} presence {presence}: aliasing {a:.1} dB");
                assert!(
                    a < -60.0,
                    "sr {sr} ch {c} presence {presence}: aliasing {a} dB at {hz} Hz"
                );
            }
        }
    }
}

#[test]
fn forge_power_solver_converges() {
    // PRESENCE and RESONANCE at 0 leave the feedback flat: the loop is the
    // stiffest there. Every per-sample solve must converge.
    for sr in RATES {
        let n = (0.5 * sr) as usize;
        for c in 1..=3 {
            for (master, level) in [(10.0, -12.0), (10.0, 12.0), (5.0, 12.0)] {
                for presence in [0.0, 10.0] {
                    let mut s = on_channel(c);
                    let k = &mut s.ch[c as usize - 1];
                    k.presence = presence;
                    k.master = master;
                    s.resonance = 0.0;
                    let mut f = make(sr, s);
                    let y = process_in_blocks(&mut f, &noise(13, level, n), 64);
                    assert_clean(&y);
                    assert_eq!(
                        f.power_solver_failures(),
                        0,
                        "sr {sr} ch {c} master {master} presence {presence} input {level} dBFS"
                    );
                }
            }
        }
    }
}

/// Plays a 220 Hz sine on channel `from`, switches to `to` mid-way.
fn switch(sr: f32, from: u8, to: u8) -> (Vec<f32>, usize) {
    let mut f = make(sr, on_channel(from));
    let x = sine(sr, 220.0, REF_DBFS, 0.8);
    let change = (0.3 * sr) as usize + 7;
    let mut y = x.clone();
    for chunk in y[..change].chunks_mut(64) {
        f.process(chunk);
    }
    f.set(&on_channel(to));
    for chunk in y[change..].chunks_mut(64) {
        f.process(chunk);
    }
    (y, change)
}

#[test]
fn forge_channel_switch_no_click() {
    for sr in RATES {
        for (from, to) in [(1, 3), (3, 1), (1, 2), (2, 3)] {
            let (y, change) = switch(sr, from, to);
            assert_clean(&y);
            assert_no_click(&y, change, sr);
        }
    }
}

/// Going between a loud channel and a quiet one never plays either at the
/// other's MASTER. The margin is the tone stack letting go of a hotter
/// preamp, about 3 dB for 10 ms.
#[test]
fn forge_channel_switch_has_no_volume_burst() {
    let sr = 48_000.0;
    for (loud, quiet) in [(8.0, 3.0), (10.0, 5.0), (7.0, 0.0)] {
        for (from, to) in [(1, 3), (3, 1), (1, 2), (2, 1)] {
            let with = |channel: u8| {
                let mut s = on_channel(channel);
                s.ch.iter_mut().for_each(|c| c.master = quiet);
                s.ch[0].master = loud;
                s
            };
            let x = sine(sr, 220.0, REF_DBFS, 0.8);
            let at = 300 * 64;
            let mut f = make(sr, with(from));
            let mut y = x.clone();
            for (i, b) in y.chunks_mut(64).enumerate() {
                if i * 64 == at {
                    f.set(&with(to));
                }
                f.process(b);
            }
            let steady = peak_db(&y[at - 4_800..at]).max(peak_db(&y[at + 9_600..]));
            let during = peak_db(&y[at..at + 2_400]);
            assert!(
                during < steady + 3.5,
                "{from} to {to}, {loud}/{quiet}: {during} dB, steady {steady}"
            );
        }
    }
}

#[test]
fn forge_channel_switch_reaches_the_new_channel() {
    // After the fade, the output is the new channel alone: same steady state
    // as a FORGE started on that channel (compared on THD, 220 Hz).
    let sr = 48_000.0;
    let (y, change) = switch(sr, 1, 3);
    let tail = &y[change + (0.2 * sr) as usize..];
    let fresh = steady_220(sr, on_channel(3));
    let (a, b) = (thd(tail, sr, 220.0), thd(&fresh, sr, 220.0));
    assert!((a - b).abs() < 0.02, "switched THD {a}, fresh {b}");
    let (la, lb) = (
        magnitude_db_at(tail, sr, 220.0),
        magnitude_db_at(&fresh, sr, 220.0),
    );
    assert!((la - lb).abs() < 0.5, "switched {la} dB, fresh {lb} dB");
}

#[test]
fn forge_hot_input_stays_bounded() {
    for sr in RATES {
        let n = (0.5 * sr) as usize;
        let signals = [sine(sr, 110.0, 12.0, 0.5), noise(11, 12.0, n)];
        for c in 1..=3 {
            for x in &signals {
                // Presence and resonance at 0 (stiffest feedback loop).
                let mut flat = all_knobs(c, 10.0, 12.0);
                for ch in &mut flat.ch {
                    ch.presence = 0.0;
                }
                flat.resonance = 0.0;
                let mut f = make(sr, flat);
                let y = process_in_blocks(&mut f, x, 64);
                assert_clean(&y);
                assert!(peak_db(&y) <= 12.0, "sr {sr} ch {c}: flat feedback");
                assert_eq!(f.power_solver_failures(), 0, "sr {sr} ch {c}");

                let mut f = make(sr, all_knobs(c, 10.0, 12.0));
                let y = process_in_blocks(&mut f, x, 64);
                assert_clean(&y);
                let p = peak_db(&y);
                assert!(p <= 12.0, "sr {sr} ch {c}: all at 10, peak {p} dBFS");

                let mut s = all_knobs(c, 10.0, 12.0);
                for ch in &mut s.ch {
                    ch.master = 5.0;
                }
                let mut f = make(sr, s);
                let y = process_in_blocks(&mut f, x, 64);
                assert_clean(&y);
                let p = peak_db(&y);
                assert!(p <= 6.0, "sr {sr} ch {c}: master 5, peak {p} dBFS");
            }
        }
    }
}

#[test]
fn forge_clean() {
    for sr in RATES {
        let n = (0.3 * sr) as usize;
        let signals = [
            noise(3, -6.0, n),
            silence(n),
            impulse(n),
            sine(sr, 1000.0, 0.0, 0.3),
        ];
        for c in 1..=3 {
            let mut flat = all_knobs(c, 10.0, 12.0);
            for ch in &mut flat.ch {
                ch.presence = 0.0;
            }
            flat.resonance = 0.0;
            for s in [on_channel(c), all_knobs(c, 10.0, 12.0), flat] {
                for x in &signals {
                    let mut f = make(sr, s);
                    assert_clean(&process_in_blocks(&mut f, x, 64));
                    assert_eq!(f.power_solver_failures(), 0, "sr {sr} ch {c}");
                }
            }
        }
    }
}

/// Runs `x` in blocks of `block`, switching to `then` at sample `at`
/// (a multiple of `block`).
fn run_with_switch(
    sr: f32,
    s: ForgeSettings,
    then: ForgeSettings,
    at: usize,
    x: &[f32],
    block: usize,
) -> Vec<f32> {
    let mut f = make(sr, s);
    let mut y = x.to_vec();
    for (i, chunk) in y.chunks_mut(block).enumerate() {
        if i * block == at {
            f.set(&then);
        }
        f.process(chunk);
    }
    y
}

#[test]
fn forge_block_invariance() {
    for sr in RATES {
        let x = noise(5, -12.0, 8192);
        for c in 1..=3 {
            let mut s = on_channel(c);
            s.geq_on = true;
            // A channel change (crossfade) and knob ramps at sample 4096.
            let mut then = on_channel(c % 3 + 1);
            then.ch[0].gain = 9.0;
            then.ch[2].treble = 2.0;
            let a = run_with_switch(sr, s, then, 4096, &x, 16);
            let b = run_with_switch(sr, s, then, 4096, &x, 2048);
            let worst = a
                .iter()
                .zip(&b)
                .map(|(p, q)| (p - q).abs())
                .fold(0.0, f32::max);
            assert!(worst < 1e-6, "sr {sr} ch {c}: {worst}");
        }
    }
}

#[test]
fn forge_channel_switch_sequences() {
    // Switching again during a fade (back, or to the third channel) and
    // rapid switching stay finite and end on the last channel asked for.
    let sr = 48_000.0;
    let x = sine(sr, 220.0, REF_DBFS, 1.2);
    let block = 48; // 1 ms
    let mut f = make(sr, on_channel(1));
    let mut y = x.clone();
    let plan = [
        (100, 3),
        (104, 1),
        (106, 2),
        (108, 3),
        (300, 2),
        (303, 1),
        (304, 3),
        (305, 2),
    ];
    for (i, chunk) in y.chunks_mut(block).enumerate() {
        if let Some(&(_, c)) = plan.iter().find(|&&(at, _)| at == i) {
            f.set(&on_channel(c));
        }
        f.process(chunk);
    }
    assert_clean(&y);
    assert!(peak_db(&y) < 6.0);
    // The last request was channel 2: the tail is channel 2 alone.
    let tail = &y[(0.6 * sr) as usize..];
    let fresh = steady_220(sr, on_channel(2));
    let (a, b) = (thd(tail, sr, 220.0), thd(&fresh, sr, 220.0));
    assert!((a - b).abs() < 0.02, "THD {a} after switching, {b} fresh");
}

#[test]
fn forge_no_alloc() {
    let mut f = make(48_000.0, on_channel(1));
    let mut buf = noise(9, -12.0, 2048);
    let mut s = on_channel(1);
    run_no_alloc(|| {
        s.ch[0].gain = 8.0;
        s.geq_on = true;
        f.set(&s);
        f.process(&mut buf);
        f.process(&mut buf[..17]);
        // Channel switch: the fade runs both preamps.
        s.channel = 3;
        f.set(&s);
        f.process(&mut buf);
        s.channel = 2;
        f.set(&s);
        f.process(&mut buf[..300]);
        f.process(&mut buf);
        f.reset();
        f.process(&mut buf[..0]);
    });
}

#[test]
fn forge_latency() {
    // At most 0.5 ms at 44.1 kHz.
    let mut f = make(44_100.0, on_channel(3));
    assert!(
        f.latency() as f32 <= 0.0005 * 44_100.0,
        "latency {} samples",
        f.latency()
    );
    // latency() matches the lag of the input/output cross-correlation peak
    // (channel 1, low gain: nearly linear), within one sample. FORGE does
    // not invert, so the peak is the largest positive correlation (as in
    // the oversampler's own latency test).
    for sr in RATES {
        let mut s = on_channel(1);
        s.ch[0].gain = 1.0;
        f = make(sr, s);
        let n = sr as usize;
        let x = noise(21, -24.0, n);
        let y = process_in_blocks(&mut f, &x, 64);
        let from = (0.1 * sr) as usize;
        let (mut best, mut best_lag) = (f64::MIN, 0);
        for lag in 0..64 {
            let c: f64 = (from..n - 64)
                .map(|i| x[i] as f64 * y[i + lag] as f64)
                .sum();
            if c > best {
                (best, best_lag) = (c, lag);
            }
        }
        let l = f.latency() as i64;
        println!("sr {sr}: latency() {l}, cross-correlation peak at {best_lag}");
        assert!(
            (best_lag as i64 - l).abs() <= 1,
            "sr {sr}: latency() {l}, cross-correlation peak at {best_lag}"
        );
    }
}

/// CPU report (not a gate): `cargo test --release --test forge -- --ignored --nocapture`.
#[test]
#[ignore]
fn forge_cpu_report() {
    let sr = 48_000.0;
    let n = sr as usize;
    // A plucked-chord-like signal (three decaying partials sets) and white noise.
    let chord: Vec<f32> = (0..n)
        .map(|i| {
            let t = i as f32 / sr;
            let env = (-3.0 * (t % 0.5)).exp();
            [82.4f32, 123.5, 164.8]
                .iter()
                .map(|f| (2.0 * std::f32::consts::PI * f * t).sin())
                .sum::<f32>()
                * 0.08
                * env
        })
        .collect();
    for (name, x) in [("chord", chord), ("noise", noise(1, -12.0, n))] {
        for c in 1..=3 {
            let mut f = make(sr, on_channel(c));
            let mut y = x.clone();
            for chunk in y.chunks_mut(32) {
                f.process(chunk); // warm up
            }
            let secs = 10;
            let mut acc = 0.0;
            let t = std::time::Instant::now();
            for _ in 0..secs {
                y.copy_from_slice(&x);
                for chunk in y.chunks_mut(32) {
                    f.process(chunk);
                }
                acc += y[n / 2];
            }
            let per_sec = t.elapsed().as_secs_f64() / secs as f64;
            println!(
                "{name}, channel {c}: {:.1} ms per second of audio at 48 kHz, block 32 ({:.2} % of one core) [{acc}]",
                per_sec * 1e3,
                per_sec * 100.0,
            );
        }
    }
}
