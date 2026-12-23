//! The sound rules of the pedal standard (`docs/standard/pedales.md`, parts 3
//! and 4), measured on any pedal (feature `testkit`).
//!
//! A pedal is anything that implements [`Candidate`]: a [`Mono`] or a
//! [`Stereo`] processor wrapped by [`mono`] or [`stereo`], whatever it is
//! made of. [`check`] measures every rule and returns a [`Report`];
//! [`assert_standard`] prints it and panics if a rule is broken.
//!
//! The calling test binary must install `assert_no_alloc::AllocDisabler` as
//! its global allocator, as for [`run_no_alloc`]. The processor load is only
//! judged in a release build.

use crate::Mono;
use crate::modulation::Stereo;
use crate::testkit::*;
use std::fmt;

/// Sample rates every pedal must work at.
pub const RATES: [f32; 4] = [44_100.0, 48_000.0, 96_000.0, 192_000.0];
/// The largest block a host is assumed to send.
const MAX_BLOCK: usize = 2048;
/// One whole turn of the slowest LFO the standard allows ([`limits::LFO_HZ`]).
const SWEEP_SECS: f32 = 1.0 / limits::LFO_HZ;

/// The limits of the standard. Each one is a rule of the document.
pub mod limits {
    /// S2: largest difference between two block sizes.
    pub const BLOCK_DIFF: f32 = 1e-6;
    /// S4: a knob turned at once from 0 to 10 may make a step this many
    /// times the largest step of the steady sound.
    pub const CLICK_RATIO: f32 = 1.1;
    /// S5: folded frequencies, relative to the fundamental, dB.
    pub const ALIASING_DB: f32 = -60.0;
    /// S6: latency, ms.
    pub const LATENCY_MS: f32 = 0.25;
    /// S7: level at another sample rate, relative to 48 kHz, dB.
    pub const RATE_DIFF_DB: f32 = 1.0;
    /// S8: offset of the output, relative to its level, dB.
    pub const OFFSET_DB: f32 = -30.0;
    /// S9: share of one core, at 48 kHz in blocks of 64, percent.
    pub const CPU_PERCENT: f32 = 1.5;
    /// V1: level with the knobs as shipped, relative to the dry sound, dB.
    /// Before the amp, a pedal may push it: the amp levels what it is sent.
    pub const DEFAULT_GAIN_BEFORE_DB: (f32, f32) = (-3.0, 12.0);
    pub const DEFAULT_GAIN_AFTER_DB: (f32, f32) = (-3.0, 3.0);
    /// V2: highest peak with any knobs, for the reference riff, dBFS. After
    /// the amp there is nothing left to hold the peaks but the sound card.
    pub const PEAK_BEFORE_DBFS: f32 = 12.0;
    pub const PEAK_AFTER_DBFS: f32 = 0.0;
    /// V3: level with no input, dBFS.
    pub const SILENCE_DBFS: f32 = -90.0;
    /// V4: the level once the guitar has stopped for [`TAIL_SECS`], dBFS.
    pub const TAIL_DBFS: f32 = -60.0;
    pub const TAIL_SECS: f32 = 30.0;
    /// Slowest LFO, Hz: the bench listens to one whole turn of it.
    pub const LFO_HZ: f32 = 0.03;
    /// V5: loss when both sides are summed, dB. Two sides with nothing in
    /// common lose 3.01; more, and they cancel each other.
    pub const MONO_LOSS_DB: f32 = 3.5;
    /// V5: difference between the two sides, dB.
    pub const SIDES_DIFF_DB: f32 = 1.0;
}

/// A pedal as the standard sees it.
pub trait Candidate {
    /// Off the audio thread: allocates everything.
    fn prepare(&mut self, sample_rate: f32, max_block: usize);
    /// The knobs, in the order of the pedal's sheet, 0..10 each.
    fn set(&mut self, knobs: &[f32]);
    /// In place. A mono pedal plays `l` and copies it to `r`.
    fn process(&mut self, l: &mut [f32], r: &mut [f32]);
    /// Added latency, in samples.
    fn latency(&self) -> usize;
}

struct MonoPedal<P, F>(P, F);

impl<P: Mono, F: Fn(&mut P, &[f32])> Candidate for MonoPedal<P, F> {
    fn prepare(&mut self, sample_rate: f32, max_block: usize) {
        self.0.prepare(sample_rate, max_block);
    }
    fn set(&mut self, knobs: &[f32]) {
        (self.1)(&mut self.0, knobs);
    }
    fn process(&mut self, l: &mut [f32], r: &mut [f32]) {
        self.0.process(l);
        r.copy_from_slice(l);
    }
    fn latency(&self) -> usize {
        self.0.latency()
    }
}

struct StereoPedal<P, F>(P, F);

impl<P: Stereo, F: Fn(&mut P, &[f32])> Candidate for StereoPedal<P, F> {
    fn prepare(&mut self, sample_rate: f32, _max_block: usize) {
        self.0.prepare(sample_rate);
    }
    fn set(&mut self, knobs: &[f32]) {
        (self.1)(&mut self.0, knobs);
    }
    fn process(&mut self, l: &mut [f32], r: &mut [f32]) {
        for (l, r) in l.iter_mut().zip(r) {
            (*l, *r) = self.0.tick(*l, *r);
        }
    }
    fn latency(&self) -> usize {
        0
    }
}

/// A [`Mono`] processor as a candidate; `set` hands it the knobs.
pub fn mono<P: Mono + 'static>(
    pedal: P,
    set: impl Fn(&mut P, &[f32]) + 'static,
) -> Box<dyn Candidate> {
    Box::new(MonoPedal(pedal, set))
}

/// A [`Stereo`] processor as a candidate; `set` hands it the knobs.
pub fn stereo<P: Stereo + 'static>(
    pedal: P,
    set: impl Fn(&mut P, &[f32]) + 'static,
) -> Box<dyn Candidate> {
    Box::new(StereoPedal(pedal, set))
}

/// What the bench has to know about a pedal.
#[derive(Clone, Copy, Debug)]
pub struct Sheet<'a> {
    pub name: &'a str,
    /// Each knob and where it is as shipped, in the order [`Candidate::set`]
    /// takes them.
    pub knobs: &'a [(&'a str, f32)],
    /// The sound moves by itself (an LFO): folded frequencies cannot be told
    /// from the sweep, so rule S5 is not measured.
    pub sweeps: bool,
    pub place: Place,
    /// Rules a pedal of Boréal is known to break, and why. They are reported
    /// as gaps, not failures; one that is met again fails, so that the list
    /// never outlives the problem. Not for a pedal that asks to come in.
    pub gaps: &'a [(&'a str, &'a str)],
}

/// Where the pedal goes when it is added to the board (rule R50).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// Before the amp, in mono.
    Before,
    /// After the cabinet, in stereo.
    After,
}

/// One rule, as measured.
#[derive(Clone, Debug)]
pub struct Finding {
    pub rule: &'static str,
    pub what: &'static str,
    pub measured: String,
    /// `None`: not judged (see `measured`).
    pub pass: Option<bool>,
}

#[derive(Clone, Debug, Default)]
pub struct Report {
    pub name: String,
    pub findings: Vec<Finding>,
}

impl Report {
    pub fn failures(&self) -> impl Iterator<Item = &Finding> {
        self.findings.iter().filter(|f| f.pass == Some(false))
    }

    pub fn passes(&self) -> bool {
        self.failures().next().is_none()
    }

    fn add(&mut self, rule: &'static str, what: &'static str, measured: String, pass: bool) {
        self.findings.push(Finding {
            rule,
            what,
            measured,
            pass: Some(pass),
        });
    }

    fn skip(&mut self, rule: &'static str, what: &'static str, why: &str) {
        self.findings.push(Finding {
            rule,
            what,
            measured: why.to_owned(),
            pass: None,
        });
    }
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "{}", self.name)?;
        for x in &self.findings {
            let mark = match x.pass {
                Some(true) => "ok  ",
                Some(false) => "FAIL",
                None => "--  ",
            };
            writeln!(f, "  {mark} {:<3} {:<34} {}", x.rule, x.what, x.measured)?;
        }
        Ok(())
    }
}

/// The reference riff: what a calibrated guitar sends, peaking at -12 dBFS
/// (`calibration::REFERENCE_PEAK_DBFS`). A palm-muted low E, an open fifth
/// that rings, then three higher notes; 3 seconds.
pub fn riff(sr: f32) -> Vec<f32> {
    let n = (3.0 * sr) as usize;
    let mut x = vec![0.0f32; n];
    // (start s, Hz, fall dB/s, seconds)
    let notes = [
        (0.00, 82.41, 60.0, 0.24),
        (0.25, 82.41, 60.0, 0.24),
        (0.50, 82.41, 60.0, 0.24),
        (0.75, 82.41, 8.0, 0.75),
        (0.75, 123.47, 8.0, 0.75),
        (1.50, 329.63, 10.0, 0.5),
        (2.00, 392.00, 10.0, 0.5),
        (2.50, 493.88, 10.0, 0.5),
    ];
    for (at, hz, fall, secs) in notes {
        let note = pluck(sr, hz, -12.0, fall, secs);
        let from = (at * sr) as usize;
        let len = note.len().min(n - from);
        // 5 ms to let go of the string.
        let out = (0.005 * sr) as usize;
        for (i, v) in note[..len].iter().enumerate() {
            let left = (len - i) as f32 / out as f32;
            x[from + i] += v * left.min(1.0);
        }
    }
    // A pickup sends no offset: whatever a pedal puts out is its own.
    let mut x = highs(&x, sr, 20.0);
    let top = x.iter().fold(1e-9f32, |m, v| m.max(v.abs()));
    let g = dbfs_to_amp(-12.0) / top;
    x.iter_mut().for_each(|v| *v *= g);
    x
}

type Make<'a> = &'a dyn Fn() -> Box<dyn Candidate>;

fn ready(make: Make, sr: f32, knobs: &[f32]) -> Box<dyn Candidate> {
    let mut p = make();
    p.set(knobs);
    p.prepare(sr, MAX_BLOCK);
    p
}

/// Plays `x` through `p` in blocks of `block`; both sides.
fn play(p: &mut dyn Candidate, x: &[f32], block: usize) -> (Vec<f32>, Vec<f32>) {
    let (mut l, mut r) = (x.to_vec(), x.to_vec());
    for (l, r) in l.chunks_mut(block).zip(r.chunks_mut(block)) {
        p.process(l, r);
    }
    (l, r)
}

fn dirty(x: &[f32]) -> bool {
    x.iter().any(|v| !v.is_finite() || v.is_subnormal())
}

/// Every knob at 0 or at 10: all the combinations up to 6 knobs, then each
/// knob alone against the rest.
fn corners(n: usize) -> Vec<Vec<f32>> {
    if n <= 6 {
        (0..1u32 << n)
            .map(|bits| {
                (0..n)
                    .map(|k| if bits >> k & 1 == 1 { 10.0 } else { 0.0 })
                    .collect()
            })
            .collect()
    } else {
        let mut all = vec![vec![0.0; n], vec![10.0; n]];
        for k in 0..n {
            for (one, rest) in [(0.0, 10.0), (10.0, 0.0)] {
                let mut v = vec![rest; n];
                v[k] = one;
                all.push(v);
            }
        }
        all
    }
}

/// Strongest component of a one-second `x` that is no multiple of a quarter of
/// `f0`, relative to the strongest that is, in dB. Unlike
/// `testkit::aliasing_db`, it holds for a pedal that takes the note away (an
/// octave up) or plays under it (one or two octaves down).
fn folded_db(x: &[f32], sr: f32, f0: f32) -> f32 {
    let n = x.len();
    let mut re: Vec<f64> = x
        .iter()
        .enumerate()
        .map(|(i, &v)| {
            let t = std::f64::consts::TAU * i as f64 / n as f64;
            let w =
                0.35875 - 0.48829 * t.cos() + 0.14128 * (2.0 * t).cos() - 0.01168 * (3.0 * t).cos();
            f64::from(v) * w
        })
        .collect();
    let fft = realfft::RealFftPlanner::<f64>::new().plan_fft_forward(n);
    let mut bins = fft.make_output_vec();
    if fft.process(&mut re, &mut bins).is_err() {
        return f32::MAX;
    }
    let bin_hz = f64::from(sr) / n as f64;
    let quarter = f64::from(f0) / 4.0 / bin_hz;
    let (mut own, mut other) = (0.0f64, 0.0f64);
    for (k, b) in bins.iter().enumerate().take((20_000.0 / bin_hz) as usize) {
        let k = k as f64;
        // The window's main lobe and first sidelobes, as in `aliasing_db`.
        if (k - (k / quarter).round() * quarter).abs() <= 6.0 {
            // Around 0 Hz is the offset, which rule S8 measures.
            if k > 6.0 {
                own = own.max(b.norm());
            }
        } else {
            other = other.max(b.norm());
        }
    }
    (20.0 * (other.max(1e-15) / own.max(1e-15)).log10()) as f32
}

/// RMS in dB, the ends of `x` fading in and out: the average of a sound that
/// sweeps, whether or not `x` holds whole turns of it.
fn faded_rms_db(x: &[f32]) -> f32 {
    let n = x.len() as f64;
    let y: Vec<f32> = x
        .iter()
        .enumerate()
        .map(|(i, &v)| v * (std::f64::consts::PI * (i as f64 + 0.5) / n).sin() as f32)
        .collect();
    rms_db(&y)
}

/// Largest difference between two samples in a row.
fn largest_step(x: &[f32]) -> f32 {
    x.windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0, f32::max)
}

/// Measures every sound rule of the standard on the pedal `make` builds.
pub fn check(sheet: &Sheet, make: Make) -> Report {
    let mut report = Report {
        name: sheet.name.to_owned(),
        ..Report::default()
    };
    let n = sheet.knobs.len();
    let shipped: Vec<f32> = sheet.knobs.iter().map(|k| k.1).collect();
    let (low, high) = (vec![0.0; n], vec![10.0; n]);
    let main = [&shipped[..], &low[..], &high[..]];
    let all = corners(n);

    // S1: nothing but numbers, whatever comes in.
    let mut bad = Vec::new();
    for sr in RATES {
        let len = (0.3 * sr) as usize;
        let signals = [
            ("noise", noise(3, -6.0, len)),
            ("silence", silence(len)),
            ("impulse", impulse(len)),
            ("full-scale sine", sine(sr, 1000.0, 0.0, 0.3)),
        ];
        let odd = [vec![f32::NAN; n], vec![f32::INFINITY; n], vec![-1e9; n]];
        let knobs = main.iter().copied().chain(odd.iter().map(Vec::as_slice));
        for k in knobs {
            for (what, x) in &signals {
                let (l, r) = play(&mut *ready(make, sr, k), x, 64);
                if dirty(&l) || dirty(&r) {
                    bad.push(format!("{what} at {sr} Hz, knobs {k:?}"));
                }
            }
        }
    }
    for k in &all {
        let (l, r) = play(&mut *ready(make, 48_000.0, k), &noise(4, -6.0, 9600), 64);
        if dirty(&l) || dirty(&r) {
            bad.push(format!("noise at 48000 Hz, knobs {k:?}"));
        }
    }
    report.add(
        "S1",
        "no NaN, infinity or denormal",
        bad.first().map_or("clean".to_owned(), |b| {
            format!("{} case(s), first: {b}", bad.len())
        }),
        bad.is_empty(),
    );

    // S2: the same sound whatever the block size, and from one run to the next.
    let x = noise(5, -12.0, 8192);
    let mut worst = 0.0f32;
    let mut same = true;
    for k in main {
        let a = play(&mut *ready(make, 48_000.0, k), &x, 16).0;
        let b = play(&mut *ready(make, 48_000.0, k), &x, MAX_BLOCK).0;
        let again = play(&mut *ready(make, 48_000.0, k), &x, 16).0;
        worst = a
            .iter()
            .zip(&b)
            .fold(worst, |m, (p, q)| m.max((p - q).abs()));
        same &= a == again;
    }
    report.add(
        "S2",
        "same sound in blocks of 16 and 2048",
        format!("largest difference {worst:.1e}"),
        worst < limits::BLOCK_DIFF,
    );
    report.add(
        "S2",
        "same sound at every run",
        if same { "identical" } else { "differs" }.to_owned(),
        same,
    );

    // S3: no memory taken or given back while playing.
    let mut p = ready(make, 48_000.0, &shipped);
    let (mut l, mut r) = (noise(9, -12.0, MAX_BLOCK), vec![0.0; MAX_BLOCK]);
    let before = assert_no_alloc::violation_count();
    assert_no_alloc::assert_no_alloc(|| {
        p.set(&high);
        p.process(&mut l, &mut r);
        p.set(&low);
        p.process(&mut l[..17], &mut r[..17]);
    });
    let allocs = assert_no_alloc::violation_count() - before;
    report.add(
        "S3",
        "no allocation while playing",
        format!("{allocs} allocation(s)"),
        allocs == 0,
    );

    // S4: a knob turned at once makes no click.
    let sr = 48_000.0;
    // The steady sound is heard over whole sweeps: a sweeping pedal is louder
    // at some moments than at others.
    let settle = (0.2 * sr) as usize;
    let x = sine(
        sr,
        220.0,
        -12.0,
        0.2 + if sheet.sweeps { SWEEP_SECS } else { 0.4 },
    );
    let steady = |knobs: &[f32]| {
        let (l, r) = play(&mut *ready(make, sr, knobs), &x, 64);
        largest_step(&l[settle..]).max(largest_step(&r[settle..]))
    };
    let at = settle + 7;
    let end = at + (0.150 * sr) as usize;
    let mut worst = (0.0f32, 0usize);
    for k in 0..n {
        let mut ends = [shipped.clone(), shipped.clone()];
        (ends[0][k], ends[1][k]) = (0.0, 10.0);
        let loudest = steady(&ends[0]).max(steady(&ends[1])).max(1e-9);
        for (from, to) in [(0, 1), (1, 0)] {
            let mut p = ready(make, sr, &ends[from]);
            let (mut l, mut r) = (x[..end].to_vec(), x[..end].to_vec());
            for (l, r) in l[..at].chunks_mut(64).zip(r[..at].chunks_mut(64)) {
                p.process(l, r);
            }
            p.set(&ends[to]);
            for (l, r) in l[at..].chunks_mut(64).zip(r[at..].chunks_mut(64)) {
                p.process(l, r);
            }
            let ratio = largest_step(&l[at - 1..]).max(largest_step(&r[at - 1..])) / loudest;
            if ratio > worst.0 {
                worst = (ratio, k);
            }
        }
    }
    report.add(
        "S4",
        "no click when a knob jumps",
        format!(
            "largest step {:.2}x the steady sound ({})",
            worst.0,
            sheet.knobs.get(worst.1).map_or("no knob", |k| k.0)
        ),
        worst.0 <= limits::CLICK_RATIO,
    );

    // S5: folded frequencies.
    if sheet.sweeps {
        report.skip("S5", "aliasing", "not measured: the sound sweeps");
    } else {
        let hz = aliasing_probe_hz(sr, 3000.0, 1.0);
        let x = sine(sr, hz, -12.0, 2.0);
        let mut worst = f32::MIN;
        for k in &all {
            let l = play(&mut *ready(make, sr, k), &x, 64).0;
            let l = &l[sr as usize..];
            // A pedal turned all the way down has nothing to compare with.
            if rms_db(l) > -80.0 {
                worst = worst.max(folded_db(l, sr, hz));
            }
        }
        report.add(
            "S5",
            "aliasing",
            format!("{worst:.1} dB"),
            worst < limits::ALIASING_DB,
        );
    }

    // S6: latency, small and the same whatever the knobs.
    let mut fixed = true;
    let mut most = 0.0f32;
    for sr in RATES {
        let at: Vec<usize> = all.iter().map(|k| ready(make, sr, k).latency()).collect();
        fixed &= at.iter().all(|&v| v == at[0]);
        most = most.max(1000.0 * at[0] as f32 / sr);
    }
    report.add(
        "S6",
        "latency",
        format!(
            "{most:.3} ms, {}",
            if fixed {
                "fixed"
            } else {
                "moves with the knobs"
            }
        ),
        fixed && most <= limits::LATENCY_MS,
    );

    // S7: the same pedal at every sample rate.
    let level = |sr: f32| rms_db(&play(&mut *ready(make, sr, &shipped[..]), &riff(sr), 64).0);
    let at_48 = level(48_000.0);
    let off = RATES
        .iter()
        .map(|&sr| level(sr) - at_48)
        .fold(0.0f32, |m, d| if d.abs() > m.abs() { d } else { m });
    report.add(
        "S7",
        "same level at every sample rate",
        format!("{off:+.2} dB at worst"),
        off.abs() <= limits::RATE_DIFF_DB,
    );

    // The reference riff with every knob at 0 or 10: S8, V2.
    let dry = riff(sr);
    let (mut dc, mut peak) = (f32::MIN, f32::MIN);
    for k in &all {
        let (l, r) = play(&mut *ready(make, sr, k), &dry, 64);
        for side in [&l, &r] {
            let mean = side.iter().map(|&v| f64::from(v)).sum::<f64>() / side.len() as f64;
            let level = rms_db(side);
            if level > -80.0 {
                dc = dc.max(20.0 * (mean.abs().max(1e-15) as f32).log10() - level);
            }
            peak = peak.max(peak_db(side));
        }
    }
    report.add(
        "S8",
        "no offset",
        format!("{dc:.1} dB of the sound"),
        dc <= limits::OFFSET_DB,
    );

    // S9: processor load.
    let ten: Vec<f32> = dry.iter().cycle().take(10 * sr as usize).copied().collect();
    let mut load = 0.0f32;
    for k in [&shipped[..], &high[..]] {
        // Second by second, the best of five passes: the others were disturbed
        // by the machine, which seldom slows the same second five times.
        let mut best = [f32::MAX; 10];
        for _ in 0..5 {
            let mut p = ready(make, sr, k);
            let (mut l, mut r) = (ten.clone(), ten.clone());
            let second = sr as usize;
            let sides = l.chunks_mut(second).zip(r.chunks_mut(second));
            for ((l, r), best) in sides.zip(&mut best) {
                let start = std::time::Instant::now();
                for (l, r) in l.chunks_mut(64).zip(r.chunks_mut(64)) {
                    p.process(l, r);
                }
                *best = best.min(start.elapsed().as_secs_f32());
            }
        }
        // Seconds of work for ten seconds of sound, in percent.
        let best = best.iter().sum::<f32>() * 10.0;
        load = load.max(best);
    }
    if cfg!(debug_assertions) {
        report.skip(
            "S9",
            "processor load",
            &format!("{load:.2} % of a core, not judged in a debug build"),
        );
    } else {
        report.add(
            "S9",
            "processor load",
            format!("{load:.2} % of a core"),
            load <= limits::CPU_PERCENT,
        );
    }

    // V1: switched on with its knobs as shipped, about as loud as without.
    let (l, r) = play(&mut *ready(make, sr, &shipped[..]), &dry, 64);
    let gain = rms_db(&l) - rms_db(&dry);
    let ((least, most), top) = match sheet.place {
        Place::Before => (limits::DEFAULT_GAIN_BEFORE_DB, limits::PEAK_BEFORE_DBFS),
        Place::After => (limits::DEFAULT_GAIN_AFTER_DB, limits::PEAK_AFTER_DBFS),
    };
    report.add(
        "V1",
        "level with the knobs as shipped",
        format!("{gain:+.1} dB"),
        (least..=most).contains(&gain),
    );
    report.add(
        "V2",
        "highest peak, any knobs",
        format!("{peak:.1} dBFS"),
        peak <= top,
    );

    // V3: silent without a guitar.
    let quiet = all
        .iter()
        .map(|k| {
            let (l, r) = play(&mut *ready(make, sr, k), &silence(2 * sr as usize), 64);
            // The first second is for a biased circuit to settle.
            rms_db(&l[sr as usize..]).max(rms_db(&r[sr as usize..]))
        })
        .fold(f32::MIN, f32::max);
    report.add(
        "V3",
        "silent without a guitar",
        format!("{quiet:.0} dBFS"),
        quiet <= limits::SILENCE_DBFS,
    );

    // V4: the sound ends once the guitar has stopped.
    let mut x = dry.clone();
    x.resize(dry.len() + ((limits::TAIL_SECS + 1.0) * sr) as usize, 0.0);
    let last = x.len() - sr as usize;
    let tail = all
        .iter()
        .map(|k| {
            let (l, r) = play(&mut *ready(make, sr, k), &x, 64);
            rms_db(&l[last..]).max(rms_db(&r[last..]))
        })
        .fold(f32::MIN, f32::max);
    report.add(
        "V4",
        "the sound ends",
        format!("{tail:.0} dBFS after {} s", limits::TAIL_SECS),
        tail <= limits::TAIL_DBFS,
    );

    // V5: a stereo pedal survives a mono sum, and leans to neither side.
    if sheet.place == Place::After {
        // Over a whole sweep. The two sides are compared on a steady sound:
        // with a riff, each note meets another part of each side's sweep.
        let len = (if sheet.sweeps { SWEEP_SECS } else { 3.0 } * sr) as usize;
        let dry: Vec<f32> = dry.iter().cycle().take(len).copied().collect();
        let steady = lows(&noise(6, -12.0, 2 * len), sr, 3_000.0);
        let (mut loss, mut lean) = (0.0f32, 0.0f32);
        for k in &all {
            let (l, r) = play(&mut *ready(make, sr, k), &dry, 64);
            let (dl, dr) = (rms_db(&l), rms_db(&r));
            if dl.max(dr) < -80.0 {
                continue;
            }
            let sum: Vec<f32> = l.iter().zip(&r).map(|(a, b)| 0.5 * (a + b)).collect();
            loss = loss.max(0.5 * (dl + dr) - rms_db(&sum));
        }
        for k in main {
            let (l, r) = play(&mut *ready(make, sr, k), &steady, 64);
            lean = lean.max((faded_rms_db(&l) - faded_rms_db(&r)).abs());
        }
        report.add(
            "V5",
            "summed to mono",
            format!("{loss:.2} dB lost"),
            loss <= limits::MONO_LOSS_DB,
        );
        report.add(
            "V5",
            "both sides as loud",
            format!("{lean:.2} dB apart"),
            lean <= limits::SIDES_DIFF_DB,
        );
    } else {
        let same = l == r;
        report.add(
            "V5",
            "mono: both sides the same",
            if same { "identical" } else { "differ" }.to_owned(),
            same,
        );
    }

    for f in &mut report.findings {
        let Some((_, why)) = sheet.gaps.iter().find(|(rule, _)| *rule == f.rule) else {
            continue;
        };
        if f.pass == Some(false) {
            f.pass = None;
            f.measured = format!("{}, known gap: {why}", f.measured);
        }
    }
    for (rule, _) in sheet.gaps {
        let open = report
            .findings
            .iter()
            .any(|f| f.rule == *rule && f.measured.contains("known gap"));
        if !open {
            let rule = report.findings.iter().find(|f| f.rule == *rule);
            let rule = rule.map_or("?", |f| f.rule);
            report.add(
                rule,
                "known gap",
                "closed: take it off the list".to_owned(),
                false,
            );
        }
    }
    report
}

/// Prints the report of [`check`] and panics if a rule is broken.
pub fn assert_standard(sheet: &Sheet, make: Make) {
    let report = check(sheet, make);
    println!("{report}");
    let broken: Vec<String> = report
        .failures()
        .map(|f| format!("{} {}: {}", f.rule, f.what, f.measured))
        .collect();
    assert!(
        broken.is_empty(),
        "{} breaks the pedal standard:\n  {}",
        sheet.name,
        broken.join("\n  ")
    );
}
