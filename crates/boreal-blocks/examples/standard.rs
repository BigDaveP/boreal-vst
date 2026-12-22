//! Measures pedals made of blocks against the sound rules of the pedal
//! standard, and plays each one: `cargo xtask pedal <folder>...` runs this.
//!
//! ```sh
//! cargo run --release -p boreal-blocks --example standard -- [--out <dir>] <folder>...
//! ```
//!
//! The knobs and the trims are all turned. With `--out`, `<id>.wav` holds
//! real notes through FORGE and the cabinet, without the pedal then with it,
//! at the same loudness. Exits with 3 if a rule is broken.

use boreal_blocks::{BlockPedal, Pedal};
use boreal_dsp::Mono;
use boreal_dsp::amp::{Forge, ForgeSettings};
use boreal_dsp::cab::{Cab, CabSettings};
use boreal_dsp::standard::{Candidate, Place, Sheet, check};
use boreal_dsp::testkit::{peak_db, rms_db};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

#[global_allocator]
static A: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

const SR: f32 = 48_000.0;
const BLOCK: usize = 64;
const BROKEN: u8 = 3;

/// Both sides of a pedal; before the amp, only the left one plays.
struct Sides {
    left: BlockPedal,
    right: Option<BlockPedal>,
}

impl Sides {
    fn new(pedal: &Pedal, place: Place) -> Self {
        Self {
            left: BlockPedal::new(pedal),
            right: (place == Place::After).then(|| BlockPedal::right(pedal)),
        }
    }
}

impl Candidate for Sides {
    fn prepare(&mut self, sample_rate: f32, max_block: usize) {
        for p in std::iter::once(&mut self.left).chain(&mut self.right) {
            p.prepare(sample_rate, max_block);
        }
    }

    fn set(&mut self, knobs: &[f32]) {
        for p in std::iter::once(&mut self.left).chain(&mut self.right) {
            for (i, &v) in knobs.iter().enumerate() {
                p.set(i, v);
            }
        }
    }

    fn process(&mut self, l: &mut [f32], r: &mut [f32]) {
        self.left.process(l);
        match &mut self.right {
            Some(p) => p.process(r),
            None => r.copy_from_slice(l),
        }
    }

    fn latency(&self) -> usize {
        self.left.latency()
    }
}

/// The part of the sheet that the engine does not read.
#[derive(serde::Deserialize)]
struct Fiche {
    id: String,
    name: String,
    place: String,
    sweeps: bool,
}

fn read(folder: &Path) -> Result<(Fiche, Pedal), String> {
    let file = folder.join("pedal.json");
    let text = std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
    let fiche: Fiche = serde_json::from_str(&text).map_err(|e| format!("F1  {e}"))?;
    let pedal = Pedal::parse(&text).map_err(|e| format!("F8  {e}"))?;
    Ok((fiche, pedal))
}

/// The notes of `assets/di/notes`, a phrase of 4 s that peaks at -12 dBFS.
fn phrase() -> Result<Vec<f32>, String> {
    let notes = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/di/notes");
    let mut x = vec![0.0f32; (4.0 * SR) as usize];
    // (start s, end s, note)
    for (from, to, note) in [
        (0.0, 0.3, "E2"),
        (0.3, 0.6, "E2"),
        (0.6, 1.5, "E2"),
        (1.5, 2.0, "G3"),
        (2.0, 2.5, "B3"),
        (2.5, 4.0, "E4"),
        (2.5, 4.0, "E2"),
    ] {
        let file = notes.join(format!("{note}.wav"));
        let mut wav =
            hound::WavReader::open(&file).map_err(|e| format!("{}: {e}", file.display()))?;
        let (at, len) = ((from * SR) as usize, ((to - from) * SR) as usize);
        let fade = 0.01 * SR;
        for (i, v) in wav.samples::<i32>().take(len).enumerate() {
            let v = v.map_err(|e| e.to_string())? as f32 / 8_388_608.0;
            x[at + i] += v * ((len - i) as f32 / fade).min(1.0);
        }
    }
    let g = 10f32.powf((-12.0 - peak_db(&x)) / 20.0);
    x.iter_mut().for_each(|v| *v *= g);
    Ok(x)
}

/// The phrase through the rig, with or without the pedal.
fn rig(x: &[f32], pedal: Option<&Pedal>, place: Place) -> [Vec<f32>; 2] {
    let mut sides = pedal.map(|p| Sides::new(p, place));
    let (mut forge, mut cab) = (Forge::new(), Cab::new());
    forge.set(&ForgeSettings::default());
    cab.set(&CabSettings::default());
    forge.prepare(SR, BLOCK);
    cab.prepare(SR, BLOCK);
    if let Some(s) = &mut sides {
        s.prepare(SR, BLOCK);
    }
    let (mut l, mut r) = (x.to_vec(), x.to_vec());
    for (l, r) in l.chunks_mut(BLOCK).zip(r.chunks_mut(BLOCK)) {
        if let (Some(s), Place::Before) = (&mut sides, place) {
            s.process(l, r);
        }
        forge.process(l);
        cab.process(l);
        r.copy_from_slice(l);
        if let (Some(s), Place::After) = (&mut sides, place) {
            s.process(l, r);
        }
    }
    [l, r]
}

fn play(pedal: &Pedal, place: Place, out: &Path) -> Result<(), String> {
    let x = phrase()?;
    let mut takes = [rig(&x, None, place), rig(&x, Some(pedal), place)];
    // As loud as each other, then as loud as they go under -1 dBFS.
    let level = |t: &[Vec<f32>; 2]| 0.5 * (rms_db(&t[0]) + rms_db(&t[1]));
    let mut gains = [0.0, level(&takes[0]) - level(&takes[1])];
    let peak = |t: &[Vec<f32>; 2]| peak_db(&t[0]).max(peak_db(&t[1]));
    let top = (peak(&takes[0]) + gains[0]).max(peak(&takes[1]) + gains[1]);
    gains.iter_mut().for_each(|g| *g += -1.0 - top);
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: SR as u32,
        bits_per_sample: 24,
        sample_format: hound::SampleFormat::Int,
    };
    let err = |e: hound::Error| format!("{}: {e}", out.display());
    let mut wav = hound::WavWriter::create(out, spec).map_err(err)?;
    for (take, g) in takes.iter_mut().zip(gains) {
        let g = 10f32.powf(g / 20.0);
        for (l, r) in take[0].iter().zip(&take[1]) {
            for v in [l, r] {
                wav.write_sample((v * g * 8_388_607.0) as i32)
                    .map_err(err)?;
            }
        }
        for _ in 0..(0.5 * SR) as usize * 2 {
            wav.write_sample(0i32).map_err(err)?;
        }
    }
    wav.finalize().map_err(err)
}

/// The report of one pedal, and whether it follows the standard.
fn measure(folder: &Path, out: Option<&Path>) -> Result<(String, bool), String> {
    let (fiche, pedal) = match read(folder) {
        Ok(v) => v,
        Err(e) => return Ok((format!("  {e}\n"), false)),
    };
    let place = match fiche.place.as_str() {
        "after" => Place::After,
        _ => Place::Before,
    };
    let knobs: Vec<(&str, f32)> = pedal
        .knobs
        .iter()
        .chain(&pedal.trims)
        .map(|c| (c.id.as_str(), c.default))
        .collect();
    // EMBER in blocks is EMBER to the bit, its offset included.
    let gaps: &[(&str, &str)] = if fiche.id == "ember" {
        &[("S8", "the same offset as the original EMBER")]
    } else {
        &[]
    };
    let report = check(
        &Sheet {
            name: &fiche.name,
            knobs: &knobs,
            sweeps: fiche.sweeps,
            place,
            gaps,
        },
        &|| Box::new(Sides::new(&pedal, place)),
    );
    if let Some(out) = out {
        play(&pedal, place, &out.join(format!("{}.wav", fiche.id)))?;
    }
    Ok((report.to_string(), report.passes()))
}

fn main() -> ExitCode {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let out = (args.first().map(String::as_str) == Some("--out") && args.len() > 1).then(|| {
        args.remove(0);
        PathBuf::from(args.remove(0))
    });
    if args.is_empty() {
        eprintln!("usage: standard [--out <dir>] <folder>...");
        return ExitCode::from(2);
    }
    let mut broken = false;
    for folder in &args {
        match measure(Path::new(folder), out.as_deref()) {
            Ok((report, passes)) => {
                print!("{report}");
                broken |= !passes;
            }
            Err(e) => {
                eprintln!("{folder}: {e}");
                return ExitCode::FAILURE;
            }
        }
    }
    if broken {
        ExitCode::from(BROKEN)
    } else {
        ExitCode::SUCCESS
    }
}
