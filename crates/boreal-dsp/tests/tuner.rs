use boreal_dsp::testkit::*;
use boreal_dsp::tuner::*;
use std::f64::consts::PI;

#[global_allocator]
static A: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

const RATES: [f32; 4] = [44_100.0, 48_000.0, 96_000.0, 192_000.0];

fn cents(ratio: f32) -> f32 {
    1200.0 * (ratio as f64).log2() as f32
}

fn midi_hz(midi: i32) -> f32 {
    (440.0 * 2f64.powf((midi as f64 - 69.0) / 12.0)) as f32
}

/// Pushes `x` in blocks of 32 and returns the reading taken after every
/// 1024 samples whose time lies in `[from, to]` seconds (relative to sample 0).
fn readings_between(t: &mut Tuner, x: &[f32], sr: f32, from: f32, to: f32) -> Vec<Option<Reading>> {
    let mut out = Vec::new();
    let mut pushed = 0usize;
    let mut next_check = 1024usize;
    for c in x.chunks(32) {
        t.push(c);
        pushed += c.len();
        if pushed >= next_check {
            next_check += 1024;
            let secs = pushed as f32 / sr;
            if secs >= from && secs <= to {
                out.push(t.reading());
            }
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Synthetic plucked string: Karplus-Strong waveguide (delay line + one-pole
// loss filter + first-order allpass for stiffness dispersion + first-order
// allpass for the fractional delay), tuned so that its fundamental partial
// sits exactly on `f1`. The dispersion allpass is fitted so the partials
// follow f_k = k f1 sqrt((1 + B k^2) / (1 + B)) with B = 1e-4 (least squares
// over partials 2..=6). The fundamental is then cut by 20 dB with a peaking
// filter.
// ---------------------------------------------------------------------------

/// Phase lag (radians, >= 0) of the allpass (a + z^-1) / (1 + a z^-1) at `w`.
fn allpass_lag(a: f64, w: f64) -> f64 {
    let arg_num = (-w.sin()).atan2(a + w.cos());
    let arg_den = (-a * w.sin()).atan2(1.0 + a * w.cos());
    (arg_den - arg_num).rem_euclid(2.0 * PI)
}

/// Phase lag of the one-pole lowpass 1 / (1 - p z^-1) at `w`.
fn onepole_lag(p: f64, w: f64) -> f64 {
    (p * w.sin()).atan2(1.0 - p * w.cos())
}

fn onepole_mag(p: f64, w: f64) -> f64 {
    1.0 / (1.0 - 2.0 * p * w.cos() + p * p).sqrt()
}

struct StringModel {
    n: usize,
    eta: f64,
    a_disp: f64,
    p: f64,
    g: f64,
}

impl StringModel {
    fn lag_without_delay(&self, w: f64) -> f64 {
        allpass_lag(self.eta, w) + allpass_lag(self.a_disp, w) + onepole_lag(self.p, w)
    }

    fn total_lag(&self, w: f64) -> f64 {
        self.n as f64 * w + self.lag_without_delay(w)
    }

    /// Frequency (Hz) of partial `k`: total loop phase lag equals 2 pi k.
    fn partial(&self, k: usize, sr: f64, f1: f64) -> f64 {
        let target = 2.0 * PI * k as f64;
        let w1 = 2.0 * PI * f1 / sr;
        let (mut lo, mut hi) = (w1 * k as f64 * 0.8, (w1 * k as f64 * 1.2).min(PI));
        for _ in 0..200 {
            let mid = 0.5 * (lo + hi);
            if self.total_lag(mid) < target {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        0.5 * (lo + hi) * sr / (2.0 * PI)
    }

    fn tuned(sr: f64, f1: f64, a_disp: f64, p: f64, g: f64) -> Self {
        let w1 = 2.0 * PI * f1 / sr;
        let mut m = StringModel {
            n: 0,
            eta: 0.0,
            a_disp,
            p,
            g,
        };
        let rest = (2.0 * PI - allpass_lag(a_disp, w1) - onepole_lag(p, w1)) / w1;
        let n = (rest - 0.5).floor();
        let d = rest - n; // in [0.5, 1.5)
        m.n = n as usize;
        // The fractional-delay allpass: delay decreases with eta.
        let (mut lo, mut hi) = (-0.99, 0.99);
        for _ in 0..200 {
            let mid = 0.5 * (lo + hi);
            if allpass_lag(mid, w1) / w1 > d {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        m.eta = 0.5 * (lo + hi);
        m
    }

    fn fitted_b(&self, sr: f64, f1: f64) -> f64 {
        let (mut num, mut den) = (0.0, 0.0);
        for k in 2..=6 {
            let kf = k as f64;
            let y = (self.partial(k, sr, f1) / (kf * f1)).powi(2);
            num += (kf * kf - y) * (y - 1.0);
            den += (kf * kf - y) * (kf * kf - y);
        }
        num / den
    }
}

#[derive(Clone, Copy)]
enum Excitation {
    /// Triangle (apex at 18 % of the string) plus noise 26 dB lower.
    Pick,
    /// Classic Karplus-Strong noise burst: random partial amplitudes, so the
    /// fundamental (already cut by 20 dB) can end up 30 dB under its harmonics.
    Noise,
}

fn plucked_string(sr: f32, f1: f32, secs: f32, seed: u64) -> Vec<f32> {
    string_with(sr, f1, secs, seed, Excitation::Pick)
}

fn string_with(sr: f32, f1: f32, secs: f32, seed: u64, excitation: Excitation) -> Vec<f32> {
    let (srd, f1d) = (sr as f64, f1 as f64);
    let w1 = 2.0 * PI * f1d / srd;
    // Loss filter: T60 of 4 s at the fundamental, 0.4 s at 2 kHz.
    let (t60_lo, t60_hi) = (4.0, 0.4);
    let w_hi = 2.0 * PI * 2000.0 / srd;
    let ratio = 10f64.powf(-3.0 / f1d * (1.0 / t60_hi - 1.0 / t60_lo));
    let (mut lo, mut hi) = (0.0, 0.9999);
    for _ in 0..100 {
        let mid = 0.5 * (lo + hi);
        if onepole_mag(mid, w_hi) / onepole_mag(mid, w1) > ratio {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let p = 0.5 * (lo + hi);
    let g = 10f64.powf(-3.0 / (t60_lo * f1d)) / ((1.0 - p) * onepole_mag(p, w1));

    // Dispersion: smallest |a| (a < 0) whose fitted B reaches 1e-4.
    const B: f64 = 1e-4;
    let b_at = |a: f64| StringModel::tuned(srd, f1d, a, p, g).fitted_b(srd, f1d);
    let mut a_disp = 0.0;
    if b_at(0.0) < B {
        let mut prev = 0.0;
        let mut found = None;
        for i in 1..=400 {
            let s = 10f64.powf(-5.0 * i as f64 / 400.0); // 1 + a, from 1 down to 1e-5
            let a = s - 1.0;
            if b_at(a) >= B {
                found = Some((prev, a));
                break;
            }
            prev = a;
        }
        let (mut a_lo, mut a_hi) = found.expect("dispersion cannot reach B");
        for _ in 0..100 {
            let mid = 0.5 * (a_lo + a_hi);
            if b_at(mid) < B {
                a_lo = mid;
            } else {
                a_hi = mid;
            }
        }
        a_disp = 0.5 * (a_lo + a_hi);
    }
    let m = StringModel::tuned(srd, f1d, a_disp, p, g);
    assert!((m.partial(1, srd, f1d) / f1d - 1.0).abs() < 1e-9);
    let b_fit = m.fitted_b(srd, f1d);
    assert!(
        (b_fit / B - 1.0).abs() < 0.05 || a_disp == 0.0,
        "B = {b_fit}"
    );

    // Excitation: one period of `excitation`, zero mean, softened by a
    // one-pole lowpass at 1.5 kHz.
    let period = (srd / f1d).round() as usize;
    let apex = 0.18 * period as f64;
    let grain = noise(seed, -26.0, period);
    let mut exc: Vec<f64> = (0..period)
        .map(|i| {
            let t = i as f64;
            let tri = if t < apex {
                t / apex
            } else {
                (period as f64 - t) / (period as f64 - apex)
            };
            match excitation {
                Excitation::Pick => tri + grain[i] as f64,
                Excitation::Noise => 20.0 * grain[i] as f64,
            }
        })
        .collect();
    let mean = exc.iter().sum::<f64>() / period as f64;
    let pe = (-2.0 * PI * 1500.0 / srd).exp();
    let mut z = 0.0f64;
    for v in exc.iter_mut() {
        z = (1.0 - pe) * (*v - mean) + pe * z;
        *v = z;
    }

    let total = (sr * secs).round() as usize;
    let mut delay = vec![0.0f64; m.n.max(1)];
    let mut di = 0usize;
    let (mut fr_x1, mut fr_y1) = (0.0f64, 0.0f64);
    let (mut ds_x1, mut ds_y1) = (0.0f64, 0.0f64);
    let mut lp = 0.0f64;
    let mut out = Vec::with_capacity(total);
    for i in 0..total {
        let x = delay[di];
        let y1 = m.eta * x + fr_x1 - m.eta * fr_y1;
        fr_x1 = x;
        fr_y1 = y1;
        let y2 = m.a_disp * y1 + ds_x1 - m.a_disp * ds_y1;
        ds_x1 = y1;
        ds_y1 = y2;
        lp = m.g * (1.0 - m.p) * y2 + m.p * lp;
        let e = exc.get(i).copied().unwrap_or(0.0);
        let y = e + lp;
        delay[di] = y;
        di = (di + 1) % delay.len();
        out.push(y);
    }
    // Fundamental cut by 20 dB: RBJ peaking filter, Q 4, in f64.
    let (sw, cw) = w1.sin_cos();
    let (a, alpha) = (10f64.powf(-20.0 / 40.0), sw / (2.0 * 4.0));
    let a0 = 1.0 + alpha / a;
    let (b0, b1, b2) = (
        (1.0 + alpha * a) / a0,
        -2.0 * cw / a0,
        (1.0 - alpha * a) / a0,
    );
    let (a1, a2) = (-2.0 * cw / a0, (1.0 - alpha / a) / a0);
    let (mut z1, mut z2) = (0.0f64, 0.0f64);
    let mut out: Vec<f32> = out
        .into_iter()
        .map(|x| {
            let y = b0 * x + z1;
            z1 = b1 * x - a1 * y + z2;
            z2 = b2 * x - a2 * y;
            y as f32
        })
        .collect();
    normalize(&mut out, -12.0);
    out
}

fn normalize(x: &mut [f32], peak_dbfs: f32) {
    let peak = x.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    let g = 10f32.powf(peak_dbfs / 20.0) / peak;
    x.iter_mut().for_each(|v| *v *= g);
}

#[test]
fn nearest_note_names() {
    let n = nearest_note(440.0, 440.0).unwrap();
    assert_eq!((n.midi, n.name, n.octave), (69, "A", 4));
    assert!(n.cents.abs() < 1e-3, "{n:?}");
    let n = nearest_note(82.41, 440.0).unwrap();
    assert_eq!((n.midi, n.name, n.octave), (40, "E", 2));
    assert!(n.cents.abs() <= 0.1, "{n:?}");
    let n = nearest_note(440.0, 432.0).unwrap();
    assert_eq!((n.name, n.octave), ("A", 4));
    assert!((n.cents - 31.8).abs() <= 0.1, "{n:?}");
    // Every name, and octaves below and above.
    let names = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    for midi in 12..=108 {
        let n = nearest_note(midi_hz(midi), 440.0).unwrap();
        assert_eq!(n.midi, midi);
        assert_eq!(n.name, names[(midi % 12) as usize]);
        assert_eq!(n.octave, midi / 12 - 1);
        assert!(n.cents.abs() < 0.01);
    }
    assert_eq!(nearest_note(30.87, 440.0).unwrap().octave, 0);
    assert_eq!(A4_RANGE_HZ, (432.0, 446.0));
}

#[test]
fn nearest_note_rejects_invalid() {
    for f in [0.0, -1.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert_eq!(nearest_note(f, 440.0), None, "{f}");
    }
    // A4 outside the offered range is brought back into it.
    let n = nearest_note(440.0, 500.0).unwrap();
    assert_eq!((n.name, n.octave), ("A", 4));
    assert!((n.cents - cents(440.0 / 446.0)).abs() <= 0.01, "{n:?}");
    let n = nearest_note(440.0, 400.0).unwrap();
    assert!((n.cents - cents(440.0 / 432.0)).abs() <= 0.01, "{n:?}");
    // A4 not finite: 440 Hz.
    for a4 in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let n = nearest_note(440.0, a4).unwrap();
        assert_eq!((n.midi, n.name, n.octave), (69, "A", 4));
        assert!(n.cents.abs() < 1e-3, "A4 {a4}: {n:?}");
    }
}

#[test]
fn tuner_sine_accuracy() {
    for sr in [44_100.0, 48_000.0] {
        let mut worst = 0.0f32;
        for i in 0..40 {
            let f = 30.0 * (1300.0f32 / 30.0).powf(i as f32 / 39.0);
            let x = sine(sr, f, -18.0, 0.5);
            let mut t = Tuner::new(sr);
            for c in x.chunks(32) {
                t.push(c);
            }
            let r = t
                .reading()
                .unwrap_or_else(|| panic!("no reading, sr {sr}, {f} Hz"));
            let e = cents(r.freq_hz / f);
            worst = worst.max(e.abs());
            assert!(
                e.abs() <= 1.0,
                "sr {sr}, {f} Hz: read {} ({e} cents)",
                r.freq_hz
            );
            assert!(r.clarity >= 0.9);
        }
        println!("sine sr {sr}: worst {worst:.4} cents");
    }
}

/// Open strings of Standard, Drop C and Drop A (A1 = 55 Hz), and B0.
fn test_notes() -> Vec<i32> {
    let mut notes: Vec<i32> = vec![
        40, 45, 50, 55, 59, 64, // Standard
        36, 43, 48, 53, 57, 62, // Drop C
        33, 40, 45, 50, 54, 59, // Drop A
        23, // B0
    ];
    notes.sort();
    notes.dedup();
    notes
}

/// Every reading from 0.3 to 1.0 s after the attack must exist, name the
/// right note (no octave error) and be within one cent of the fundamental.
fn check_strings(excitation: Excitation) {
    let mut failures = Vec::new();
    for sr in RATES {
        let mut report = String::new();
        for midi in test_notes() {
            let f1 = midi_hz(midi);
            let x = string_with(sr, f1, 1.05, midi as u64, excitation);
            let mut t = Tuner::new(sr);
            let rs = readings_between(&mut t, &x, sr, 0.3, 1.0);
            assert!(rs.len() >= 10);
            let mut worst = 0.0f32;
            for r in rs {
                let Some(r) = r else {
                    failures.push(format!("sr {sr}, midi {midi}: no reading"));
                    break;
                };
                let n = nearest_note(r.freq_hz, 440.0).unwrap().midi;
                if n != midi {
                    failures.push(format!("sr {sr}, midi {midi}: read midi {n}"));
                    break;
                }
                worst = worst.max(cents(r.freq_hz / f1).abs());
            }
            if worst > 1.0 {
                failures.push(format!("sr {sr}, midi {midi}: {worst} cents"));
            }
            report += &format!(" {midi}:{worst:.2}");
        }
        println!("sr {sr}, worst cents per MIDI note:{report}");
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn tuner_plucked_string_accuracy() {
    check_strings(Excitation::Pick);
}

/// Beyond the brief: the same strings excited by a noise burst.
#[test]
fn tuner_noise_burst_string_accuracy() {
    check_strings(Excitation::Noise);
}

#[test]
fn tuner_level_gate_and_range() {
    for sr in RATES {
        for (dbfs, f, expect) in [
            (-57.0, 110.0, true),
            (-63.0, 110.0, false),
            (-18.0, 1500.0, true),
            (-18.0, 1700.0, false), // above the range, not its octave below
            (-18.0, 2000.0, false),
            (-18.0, 2600.0, false),
            (-18.0, 20.0, false),
            (0.0, 5900.0, false), // would alias near 100-400 Hz without the decimation filter
        ] {
            let mut t = Tuner::new(sr);
            t.push(&sine(sr, f, dbfs, 0.5));
            let r = t.reading();
            assert_eq!(r.is_some(), expect, "sr {sr}, {f} Hz at {dbfs} dBFS: {r:?}");
            if let Some(r) = r {
                assert!(cents(r.freq_hz / f).abs() <= 1.0, "sr {sr}, {f} Hz: {r:?}");
            }
        }
    }
}

#[test]
fn tuner_rejects_noise_and_silence() {
    for sr in RATES {
        // Silence.
        let mut t = Tuner::new(sr);
        let rs = readings_between(&mut t, &silence((sr * 2.0) as usize), sr, 0.0, 2.0);
        assert!(rs.iter().all(Option::is_none), "silence, sr {sr}");

        // White noise at -30 dBFS.
        let mut t = Tuner::new(sr);
        let x = noise(7, -30.0, (sr * 10.0) as usize);
        let rs = readings_between(&mut t, &x, sr, 0.3, 10.0);
        let none = rs.iter().filter(|r| r.is_none()).count();
        assert!(
            none as f32 >= 0.95 * rs.len() as f32,
            "noise, sr {sr}: {none} / {} None",
            rs.len()
        );
        println!("noise sr {sr}: {none} / {} None", rs.len());

        // E major chord, six strings.
        let mut chord = vec![0.0f32; (sr * 1.05) as usize];
        for (i, midi) in [40, 47, 52, 56, 59, 64].into_iter().enumerate() {
            let s = plucked_string(sr, midi_hz(midi), 1.05, 100 + i as u64);
            chord.iter_mut().zip(&s).for_each(|(c, v)| *c += v);
        }
        normalize(&mut chord, -12.0);
        let mut t = Tuner::new(sr);
        let rs = readings_between(&mut t, &chord, sr, 0.3, 1.0);
        let midis: Vec<i32> = rs
            .iter()
            .flatten()
            .map(|r| nearest_note(r.freq_hz, 440.0).unwrap().midi)
            .collect();
        assert!(
            midis.windows(2).all(|w| w[0] == w[1]),
            "chord, sr {sr}: {midis:?}"
        );
        println!(
            "chord sr {sr}: {} / {} readings, {midis:?}",
            midis.len(),
            rs.len()
        );
    }
}

#[test]
fn tuner_push_no_alloc() {
    for sr in RATES {
        let x = sine(sr, 110.0, -18.0, 10.0);
        let mut t = Tuner::new(sr);
        run_no_alloc(|| {
            for c in x.chunks(32) {
                t.push(c);
            }
            t.push(&[]);
        });
        assert!(t.reading().is_some(), "sr {sr}");
        t.reset();
        assert!(t.reading().is_none());
    }
}

#[test]
fn tuner_reset_and_odd_blocks() {
    let sr = 48_000.0;
    let x = sine(sr, 196.0, -18.0, 0.5);
    let mut t = Tuner::new(sr);
    let mut i = 0;
    for (k, len) in [0usize, 1, 17, 2048, 5000, 3].iter().cycle().enumerate() {
        if i >= x.len() || k > 10_000 {
            break;
        }
        let end = (i + len).min(x.len());
        t.push(&x[i..end]);
        i = end;
    }
    let r = t.reading().expect("reading");
    assert!(cents(r.freq_hz / 196.0).abs() <= 1.0);
    t.reset();
    assert!(t.reading().is_none());
    t.push(&x[..1000]);
    assert!(
        t.reading().is_none(),
        "no reading before a full window after reset"
    );
}

/// Parses a note name such as `E2`, `F#3` or `Bb1` into a MIDI number.
fn parse_note(stem: &str) -> Option<i32> {
    let mut chars = stem.chars();
    let letter = chars.next()?.to_ascii_uppercase();
    let base = match letter {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    let rest: String = chars.collect();
    let (acc, oct) = if let Some(r) = rest.strip_prefix('#') {
        (1, r)
    } else if let Some(r) = rest.strip_prefix('b') {
        (-1, r)
    } else {
        (0, rest.as_str())
    };
    let octave: i32 = oct.parse().ok()?;
    Some((octave + 1) * 12 + base + acc)
}

/// First channel of a WAV file, as floats: (samples, sample rate).
fn read_wav_mono(path: &std::path::Path) -> (Vec<f32>, f32) {
    let mut reader =
        hound::WavReader::open(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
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
    let x = samples.chunks(ch).map(|f| f[0]).collect();
    (x, spec.sample_rate as f32)
}

/// First sample reaching a tenth of the peak.
fn attack_index(x: &[f32]) -> usize {
    let peak = x.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    x.iter().position(|v| v.abs() >= 0.1 * peak).unwrap()
}

fn di_dir() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/di/notes")
}

#[test]
fn tuner_real_notes() {
    let dir = di_dir();
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("wav")))
        .collect();
    files.sort();
    assert!(!files.is_empty(), "no WAV in {}", dir.display());
    for path in files {
        let stem = path.file_stem().unwrap().to_string_lossy().to_string();
        let midi = parse_note(&stem).unwrap_or_else(|| panic!("bad note name {stem}"));
        let (x, sr) = read_wav_mono(&path);
        let attack = attack_index(&x);
        let mut t = Tuner::new(sr);
        t.push(&x[..attack]);
        let rs = readings_between(&mut t, &x[attack..], sr, 0.3, 1.0);
        assert!(!rs.is_empty(), "{stem}: file too short");
        let mut c = Vec::new();
        for r in rs {
            let r = r.unwrap_or_else(|| panic!("{stem}: no reading"));
            let n = nearest_note(r.freq_hz, 440.0).unwrap();
            assert_eq!(n.midi, midi, "{stem}: read {}{}", n.name, n.octave);
            c.push(cents(r.freq_hz / midi_hz(midi)));
        }
        let (lo, hi) = c
            .iter()
            .fold((f32::MAX, f32::MIN), |(l, h), &v| (l.min(v), h.max(v)));
        assert!(hi - lo <= 1.0, "{stem}: unstable reading, {lo}..{hi} cents");
    }
}

// ---------------------------------------------------------------------------
// Polyphony: an open E major chord must never read as E1, the common
// subharmonic of its notes (E2, B2, E3, G#3, B3, E4 are nearly harmonics
// 2, 3, 4, 5, 6 and 8 of E1).
// ---------------------------------------------------------------------------

const E_MAJOR: [i32; 6] = [40, 47, 52, 56, 59, 64];
/// Delay between two strings of a downstroke.
const STRUM_SECS: f32 = 0.012;
const CHORD_SECS: f32 = 1.2;

/// Additive note: harmonics at 1/k amplitude, random phases, each decaying
/// faster than the one below.
fn additive_note(sr: f32, f1: f32, secs: f32, seed: u64) -> Vec<f32> {
    let n = (sr * secs).round() as usize;
    let phases = noise(seed, 0.0, 64);
    let mut x = vec![0.0f32; n];
    for k in 1..=64usize {
        let fk = f1 as f64 * k as f64;
        if fk > 5000.0 {
            break;
        }
        let amp = 1.0 / k as f64;
        let decay = 0.5 + 0.4 * k as f64; // 1/s
        let ph = PI * phases[k - 1] as f64;
        for (i, v) in x.iter_mut().enumerate() {
            let t = i as f64 / sr as f64;
            *v += (amp * (-decay * t).exp() * (2.0 * PI * fk * t + ph).sin()) as f32;
        }
    }
    x
}

/// Cubic (Catmull-Rom) interpolation of `x` read at `step` samples per
/// output sample, `n` samples long (zero past the end of `x`).
fn resample(x: &[f32], step: f64, n: usize) -> Vec<f32> {
    let at = |i: isize| -> f32 {
        if i < 0 || i as usize >= x.len() {
            0.0
        } else {
            x[i as usize]
        }
    };
    (0..n)
        .map(|j| {
            let pos = j as f64 * step;
            let i = pos.floor() as isize;
            let t = (pos - i as f64) as f32;
            let (p0, p1, p2, p3) = (at(i - 1), at(i), at(i + 1), at(i + 2));
            p1 + 0.5
                * t
                * (p2 - p0
                    + t * (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3 + t * (3.0 * (p1 - p2) + p3 - p0)))
        })
        .collect()
}

/// A recorded DI note at `sr`, transposed by `semitones` (by resampling),
/// starting at its attack, `secs` long, at -12 dBFS peak.
fn di_note(stem: &str, semitones: i32, sr: f32, secs: f32) -> Vec<f32> {
    let (x, file_sr) = read_wav_mono(&di_dir().join(format!("{stem}.wav")));
    let mut x = x[attack_index(&x)..].to_vec();
    // Two one-pole low-passes at 5 kHz: nothing above matters to the tuner,
    // and nothing is left to fold down when the note is read faster.
    let a = (-2.0 * std::f32::consts::PI * 5000.0 / file_sr).exp();
    for _ in 0..2 {
        let mut z = 0.0f32;
        for v in x.iter_mut() {
            z = (1.0 - a) * *v + a * z;
            *v = z;
        }
    }
    let ratio = 2f64.powf(semitones as f64 / 12.0);
    let mut y = resample(
        &x,
        ratio * file_sr as f64 / sr as f64,
        (sr * secs).round() as usize,
    );
    normalize(&mut y, -12.0);
    y
}

/// Sums the notes, each delayed by `STRUM_SECS` more than the one before,
/// and brings the chord to -12 dBFS peak.
fn strum(sr: f32, notes: &[Vec<f32>]) -> Vec<f32> {
    let n = (sr * CHORD_SECS).round() as usize;
    let mut chord = vec![0.0f32; n];
    for (i, note) in notes.iter().enumerate() {
        let start = (i as f32 * STRUM_SECS * sr).round() as usize;
        for (c, v) in chord[start..].iter_mut().zip(note) {
            *c += v;
        }
    }
    normalize(&mut chord, -12.0);
    chord
}

fn e_major_chords(sr: f32) -> Vec<(&'static str, Vec<f32>)> {
    let additive: Vec<Vec<f32>> = E_MAJOR
        .iter()
        .map(|&m| additive_note(sr, midi_hz(m), CHORD_SECS, 200 + m as u64))
        .collect();
    let plucked: Vec<Vec<f32>> = E_MAJOR
        .iter()
        .map(|&m| plucked_string(sr, midi_hz(m), CHORD_SECS, 300 + m as u64))
        .collect();
    // E2, B2 (B3 an octave down), E3 (E2 an octave up), G#3 (G3 a semitone
    // up), B3, E4.
    let di: Vec<Vec<f32>> = [
        ("E2", 0),
        ("B3", -12),
        ("E2", 12),
        ("G3", 1),
        ("B3", 0),
        ("E4", 0),
    ]
    .iter()
    .map(|&(stem, st)| di_note(stem, st, sr, CHORD_SECS))
    .collect();
    vec![
        ("additive", strum(sr, &additive)),
        ("plucked", strum(sr, &plucked)),
        ("DI", strum(sr, &di)),
    ]
}

#[test]
fn tuner_chord_shows_no_note() {
    let e1 = midi_hz(28);
    let mut failures = Vec::new();
    for sr in RATES {
        for (name, chord) in e_major_chords(sr) {
            let mut t = Tuner::new(sr);
            let rs = readings_between(&mut t, &chord, sr, 0.0, CHORD_SECS);
            let read: Vec<String> = rs
                .iter()
                .map(|r| match r {
                    Some(r) => {
                        let n = nearest_note(r.freq_hz, 440.0).unwrap();
                        format!("{}{}", n.name, n.octave)
                    }
                    None => "-".into(),
                })
                .collect();
            println!("sr {sr}, {name} chord: {}", read.join(" "));
            if rs
                .iter()
                .flatten()
                .any(|r| cents(r.freq_hz / e1).abs() <= 50.0)
            {
                failures.push(format!("sr {sr}, {name} chord reads E1: {read:?}"));
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
