//! The measurements of the study of pedals made of blocks:
//! `cargo run --release -p boreal-blocks --example study`.

use boreal_blocks::{BlockPedal, Pedal};
use boreal_dsp::Mono;
use boreal_dsp::ember::{Ember, EmberSettings};
use boreal_dsp::testkit::{noise, peak_db, process_in_blocks, rms_db, sine};
use std::time::Instant;

const SR: f32 = 48_000.0;
const NAMES: [&str; 9] = [
    "press", "howl", "delve", "ember", "anvil", "burr", "tide", "orbit", "wake",
];

fn root() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn load(name: &str) -> Pedal {
    let file = root().join("pedals").join(name).join("pedal.json");
    Pedal::parse(&std::fs::read_to_string(file).unwrap()).unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// The seven dry notes of the repository, each brought to -12 dBFS.
fn guitar() -> Vec<f32> {
    let mut out = Vec::new();
    for note in ["E2", "A2", "D3", "G3", "B3", "E4", "C5"] {
        let path = root().join(format!("assets/di/notes/{note}.wav"));
        let mut r = hound::WavReader::open(path).unwrap();
        let spec = r.spec();
        assert_eq!(spec.sample_format, hound::SampleFormat::Int);
        let full = (1i64 << (spec.bits_per_sample - 1)) as f32;
        let x: Vec<f32> = r
            .samples::<i32>()
            .step_by(spec.channels as usize)
            .take(SR as usize * 3 / 2)
            .map(|v| v.unwrap() as f32 / full)
            .collect();
        let g = 10f32.powf((-12.0 - peak_db(&x)) / 20.0);
        out.extend(x.iter().map(|v| v * g));
    }
    out
}

fn residue(a: &[f32], b: &[f32]) -> f32 {
    let d: Vec<f32> = a.iter().zip(b).map(|(a, b)| a - b).collect();
    rms_db(&d) - rms_db(a)
}

/// Processing time over audio time, %, best of `rounds`.
fn load_percent(p: &mut impl Mono, block: usize, rounds: usize) -> f64 {
    let x = noise(3, -12.0, SR as usize);
    let mut best = f64::MAX;
    for _ in 0..rounds {
        let mut y = x.clone();
        let t = Instant::now();
        for c in y.chunks_mut(block) {
            p.process(c);
        }
        best = best.min(t.elapsed().as_secs_f64());
        std::hint::black_box(&y);
    }
    best * 100.0
}

fn main() {
    let guitar = guitar();
    println!("EMBER in blocks against EMBER, knobs still (difference, dB under the sound)");
    let ember = load("ember");
    let mut worst = f32::MIN;
    for (drive, tone, level) in [
        (0.0, 5.0, 5.0),
        (2.0, 3.0, 7.0),
        (5.0, 5.0, 5.0),
        (7.5, 8.0, 4.0),
        (10.0, 0.0, 10.0),
        (10.0, 10.0, 5.0),
    ] {
        let mut a = Ember::new();
        a.set(&EmberSettings { drive, tone, level });
        a.prepare(SR, 64);
        let mut b = BlockPedal::new(&ember);
        for (i, v) in [drive, tone, level].into_iter().enumerate() {
            b.set(i, v);
        }
        b.prepare(SR, 64);
        assert_eq!(a.latency(), b.latency());
        let r = residue(
            &process_in_blocks(&mut a, &guitar, 64),
            &process_in_blocks(&mut b, &guitar, 64),
        );
        worst = worst.max(r);
        println!("  drive {drive:4} tone {tone:4} level {level:4}: {r:7.1}");
    }
    println!(
        "  worst {worst:.1}, latency {} samples",
        BlockPedal::new(&ember).latency()
    );

    println!("The same while DRIVE goes from 2 to 9 and back, one step every 10 ms");
    let mut a = Ember::new();
    let mut b = BlockPedal::new(&ember);
    a.prepare(SR, 480);
    b.prepare(SR, 480);
    let (mut ya, mut yb) = (guitar.clone(), guitar.clone());
    for (i, (ca, cb)) in ya.chunks_mut(480).zip(yb.chunks_mut(480)).enumerate() {
        let drive = 5.5 - 3.5 * (i as f32 * 0.05).cos();
        a.set(&EmberSettings {
            drive,
            ..Default::default()
        });
        b.set(0, drive);
        a.process(ca);
        b.process(cb);
    }
    println!("  {:.1} dB", residue(&ya, &yb));

    println!("Load at 48 kHz, % of one core (blocks of 64, then of 32), and the file's cost");
    let mut e = Ember::new();
    e.prepare(SR, 64);
    println!(
        "  EMBER, original  {:5.2} {:5.2}",
        load_percent(&mut e, 64, 12),
        load_percent(&mut e, 32, 12)
    );
    let mut total = 0.0;
    for name in NAMES {
        let pedal = load(name);
        let mut p = BlockPedal::new(&pedal);
        p.prepare(SR, 64);
        let (a, b) = (load_percent(&mut p, 64, 12), load_percent(&mut p, 32, 12));
        let mut p = BlockPedal::new(&pedal);
        p.prepare(SR, 64);
        let y = process_in_blocks(&mut p, &guitar, 64);
        // Aliasing: 5 kHz sine; what is not one of its harmonics.
        let mut p = BlockPedal::new(&pedal);
        p.prepare(SR, 64);
        let quiet = process_in_blocks(&mut p, &sine(SR, 1_000.0, -12.0, 0.5), 64);
        println!(
            "  {name:6} {a:5.2} {b:5.2}  cost {:5.1}  latency {}  level {:+5.1} dB  peak {:5.1}  dc {:+.4}  1 kHz {:+.1}",
            pedal.cost(),
            p.latency(),
            rms_db(&y) - rms_db(&guitar),
            peak_db(&y),
            y.iter().sum::<f32>() / y.len() as f32,
            rms_db(&quiet) + 15.01,
        );
        total += a;
    }
    println!("  the nine together {total:.2}");
}
