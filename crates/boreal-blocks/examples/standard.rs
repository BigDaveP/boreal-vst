//! Measures pedals made of blocks against the sound rules of the pedal
//! standard, and plays each one: `cargo xtask pedal <folder>...` runs this.
//!
//! ```sh
//! cargo run --release -p boreal-blocks --example standard -- [--out <dir>] <folder>...
//! ```
//!
//! The knobs and the trims are all turned. The report ends with what the pedal
//! and each knob do to real notes, band by band: nothing there is judged. With
//! `--out`, `<id>.wav` holds the same notes through FORGE and the cabinet,
//! without the pedal then with it, at the same loudness: on the clean channel,
//! then on the lead one. Exits with 3 if a rule is broken.

use boreal_blocks::{BlockPedal, Pedal};
use boreal_dsp::Mono;
use boreal_dsp::amp::{Forge, ForgeSettings};
use boreal_dsp::cab::{Cab, CabSettings};
use boreal_dsp::standard::{Candidate, Place, Sheet, check};
use boreal_dsp::testkit::{band, peak_db, rms_db};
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
fn rig(x: &[f32], channel: u8, pedal: Option<&Pedal>, place: Place) -> [Vec<f32>; 2] {
    let mut sides = pedal.map(|p| Sides::new(p, place));
    let (mut forge, mut cab) = (Forge::new(), Cab::new());
    forge.set(&ForgeSettings {
        channel,
        ..ForgeSettings::default()
    });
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

/// Clean without the pedal, clean with it, then the same on the lead channel.
fn play(pedal: &Pedal, place: Place, out: &Path) -> Result<(), String> {
    let x = phrase()?;
    let mut takes = Vec::new();
    for channel in [1, 3] {
        for pedal in [None, Some(pedal)] {
            takes.push(rig(&x, channel, pedal, place));
        }
    }
    // As loud as each other, then as loud as they go under -1 dBFS.
    let level = |t: &[Vec<f32>; 2]| 0.5 * (rms_db(&t[0]) + rms_db(&t[1]));
    let peak = |t: &[Vec<f32>; 2]| peak_db(&t[0]).max(peak_db(&t[1]));
    let top = takes
        .iter()
        .map(|t| peak(t) - level(t))
        .fold(f32::MIN, f32::max);
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: SR as u32,
        bits_per_sample: 24,
        sample_format: hound::SampleFormat::Int,
    };
    let err = |e: hound::Error| format!("{}: {e}", out.display());
    let mut wav = hound::WavWriter::create(out, spec).map_err(err)?;
    for take in &takes {
        let g = 10f32.powf((-1.0 - top - level(take)) / 20.0);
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

/// Name of each band of a guitar, and where it stops, Hz.
const BANDS: [(&str, f32, f32); 4] = [
    ("lows", 60.0, 200.0),
    ("low mids", 200.0, 600.0),
    ("mids", 600.0, 2_000.0),
    ("highs", 2_000.0, 8_000.0),
];
/// A knob does next to nothing when the sound at 10 differs from the sound at 0
/// by less than this, dB. The bands alone would miss what a chorus does.
const NOTHING: f32 = -20.0;

/// What the pedal alone does to the phrase, by band, and what each knob
/// changes from 0 to 10 with the others as shipped. For who cannot hear it.
fn portrait(pedal: &Pedal, place: Place, knobs: &[(&str, f32)]) -> Result<String, String> {
    let x = phrase()?;
    let bands = |x: &[f32]| BANDS.map(|(_, lo, hi)| rms_db(&band(x, SR, lo, hi)));
    let with = |k: usize, v: f32| {
        let mut sides = Sides::new(pedal, place);
        let mut at: Vec<f32> = knobs.iter().map(|k| k.1).collect();
        if let Some(knob) = at.get_mut(k) {
            *knob = v;
        }
        sides.set(&at);
        sides.prepare(SR, BLOCK);
        let (mut l, mut r) = (x.clone(), x.clone());
        for (l, r) in l.chunks_mut(BLOCK).zip(r.chunks_mut(BLOCK)) {
            sides.process(l, r);
        }
        l
    };
    let line = |name: &str, from: &[f32], to: &[f32]| {
        let cells: String = bands(from)
            .iter()
            .zip(bands(to))
            .map(|(a, b)| format!("{:>+10.1}", b - a))
            .collect();
        let apart: Vec<f32> = from.iter().zip(to).map(|(a, b)| b - a).collect();
        let idle = rms_db(&apart) - rms_db(from).max(rms_db(to)) < NOTHING;
        let note = if idle { "   next to nothing" } else { "" };
        format!("  {name:<24}{cells}{note}\n")
    };
    let heads: String = BANDS.iter().map(|b| format!("{:>10}", b.0)).collect();
    let mut out = format!("  {:<24}{heads}   (dB, not judged)\n", "what it does");
    out += &line("pedal, as shipped", &x, &with(usize::MAX, 0.0));
    for (k, (name, _)) in knobs.iter().enumerate() {
        out += &line(&format!("{name}, 0 to 10"), &with(k, 0.0), &with(k, 10.0));
    }
    Ok(out)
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
    Ok((
        format!("{report}{}", portrait(&pedal, place, &knobs)?),
        report.passes(),
    ))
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
