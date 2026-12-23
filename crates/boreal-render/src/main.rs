//! `boreal-render`: runs the plugin's signal chain ([`Chain`]) offline.
//!
//! ```text
//! boreal-render render --input <di.wav> --settings <x.toml> --output <out.wav> [--rate <hz>] [--block <n>] [--cal <dbfs>]
//! boreal-render tune --input <wav>
//! boreal-render bench --block <n> --seconds <s> [--rate <hz>]
//! boreal-render render-all --out <dir> [--root <dir>]
//! ```
//!
//! Input WAVs are read on channel 0 (where the plugin reads the guitar),
//! 8 to 32-bit integer or 32-bit float. Renders are 24-bit stereo WAVs.

use boreal_dsp::calibration::CAL_RANGE_DBFS;
use boreal_dsp::chain::{Chain, ChainSettings};
use boreal_dsp::tuner::{Tuner, nearest_note};
use rubato::audioadapter_buffers::direct::InterleavedSlice;
use rubato::{Fft, FixedSync, Resampler};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

const USAGE: &str = "\
usage:
  boreal-render render --input <di.wav> --settings <x.toml> --output <out.wav> [--rate <hz>] [--block <n>] [--cal <dbfs>]
      Renders a DI file through the chain to a 24-bit stereo WAV, at the
      input's rate or, with --rate, after resampling the input to <hz>.
      --cal overrides the settings' cal_dbfs (-40..0).
  boreal-render tune --input <wav>
      Prints the tuner's reading every half second.
  boreal-render bench --block <n> --seconds <s> [--rate <hz>]
      Times the chain (metal.toml) on filtered noise; prints the processing
      time divided by the audio duration, and the same for the slowest block.
  boreal-render render-all --out <dir> [--root <dir>]
      Renders every WAV of assets/di/riffs (if present) and assets/di/notes
      with every file of crates/boreal-render/settings, to
      <dir>/<input>__<settings>.wav. Each input is calibrated to its own
      sample peak (cal_dbfs = the file's peak, overriding the settings), so
      its loudest note sits at the -12 dBFS reference. <root> is the
      repository root; by default the one this binary was built from.";

/// Host block size when `--block` is not given.
const DEFAULT_BLOCK: usize = 64;
/// Largest accepted `--block` (the plugin's range is 16..=2048).
const MAX_BLOCK: usize = 65_536;
/// Accepted `--rate` range.
const RATE_RANGE: (u32, u32) = (8_000, 384_000);
/// Tuner report interval.
const TUNE_STEP_SECS: f64 = 0.5;
/// Reference A4 for the tuner's note names.
const A4_HZ: f32 = 440.0;
/// The bench's settings, built in so it runs from any directory.
const BENCH_SETTINGS: &str = include_str!("../settings/metal.toml");
/// Untimed audio processed before the bench's measurement starts.
const BENCH_WARMUP_SECS: f64 = 0.5;
/// Peak of the bench's noise: the calibrated reference level.
const BENCH_PEAK_DBFS: f32 = -12.0;
/// Full scale of a 24-bit sample.
const FULL_SCALE_24: f32 = 8_388_608.0;

type Result<T> = std::result::Result<T, String>;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some((cmd, rest)) = args.split_first() else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    let result = match cmd.as_str() {
        "render" => cmd_render(rest),
        "tune" => cmd_tune(rest),
        "bench" => cmd_bench(rest),
        "render-all" => cmd_render_all(rest),
        "-h" | "--help" | "help" => {
            println!("{USAGE}");
            Ok(())
        }
        other => Err(format!("unknown command `{other}`\n\n{USAGE}")),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("boreal-render: {e}");
            ExitCode::FAILURE
        }
    }
}

// ---------------------------------------------------------------- arguments

/// `--name value` pairs; only the names in `allowed`, each at most once.
struct Opts(HashMap<String, String>);

impl Opts {
    fn parse(args: &[String], allowed: &[&str]) -> Result<Opts> {
        let mut map = HashMap::new();
        let mut it = args.iter();
        while let Some(a) = it.next() {
            let name = a
                .strip_prefix("--")
                .filter(|n| allowed.contains(n))
                .ok_or_else(|| format!("unexpected argument `{a}`\n\n{USAGE}"))?;
            let value = it.next().ok_or_else(|| format!("--{name} needs a value"))?;
            if map.insert(name.to_string(), value.clone()).is_some() {
                return Err(format!("--{name} given twice"));
            }
        }
        Ok(Opts(map))
    }

    fn get(&self, name: &str) -> Option<&str> {
        self.0.get(name).map(String::as_str)
    }

    fn required(&self, name: &str) -> Result<&str> {
        self.get(name)
            .ok_or_else(|| format!("missing --{name}\n\n{USAGE}"))
    }

    /// A number within `range` (inclusive), or `default` when absent.
    fn number<T>(&self, name: &str, default: Option<T>, range: (T, T)) -> Result<T>
    where
        T: std::str::FromStr + PartialOrd + Copy + std::fmt::Display,
    {
        let value = match self.get(name) {
            None => default.ok_or_else(|| format!("missing --{name}\n\n{USAGE}"))?,
            Some(s) => s
                .parse::<T>()
                .map_err(|_| format!("--{name}: `{s}` is not a number"))?,
        };
        // Written so that a NaN fails too.
        if value >= range.0 && value <= range.1 {
            Ok(value)
        } else {
            Err(format!(
                "--{name}: {value} is outside {}..={}",
                range.0, range.1
            ))
        }
    }
}

// --------------------------------------------------------------- audio files

/// Channel 0 of a WAV file, as floats, and its sample rate.
fn read_wav(path: &Path) -> Result<(Vec<f32>, u32)> {
    let err = |e: hound::Error| format!("{}: {e}", path.display());
    let reader = hound::WavReader::open(path).map_err(err)?;
    let spec = reader.spec();
    let channels = spec.channels.max(1) as usize;
    let samples: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Int => {
            let scale = 1.0 / (1u64 << (spec.bits_per_sample.clamp(1, 32) - 1)) as f64;
            reader
                .into_samples::<i32>()
                .step_by(channels)
                .map(|s| s.map(|v| (v as f64 * scale) as f32))
                .collect::<std::result::Result<_, _>>()
        }
        hound::SampleFormat::Float => reader
            .into_samples::<f32>()
            .step_by(channels)
            .collect::<std::result::Result<_, _>>(),
    }
    .map_err(err)?;
    if spec.sample_rate == 0 {
        return Err(format!("{}: sample rate 0", path.display()));
    }
    Ok((samples, spec.sample_rate))
}

/// Writes the two sides to a 24-bit WAV, clipped to full scale.
fn write_stereo_wav(path: &Path, rate: u32, l: &[f32], r: &[f32]) -> Result<()> {
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: rate,
        bits_per_sample: 24,
        sample_format: hound::SampleFormat::Int,
    };
    let err = |e: hound::Error| format!("{}: {e}", path.display());
    let mut w = hound::WavWriter::create(path, spec).map_err(err)?;
    for v in l.iter().zip(r).flat_map(|(&l, &r)| [l, r]) {
        let q = (v * FULL_SCALE_24)
            .round()
            .clamp(-FULL_SCALE_24, FULL_SCALE_24 - 1.0) as i32;
        w.write_sample(q).map_err(err)?;
    }
    w.finalize().map_err(err)
}

/// `x` resampled from `from` to `to` Hz (rubato's synchronous FFT
/// resampler over the whole clip, start delay trimmed).
fn resample(x: &[f32], from: u32, to: u32) -> Result<Vec<f32>> {
    if from == to || x.is_empty() {
        return Ok(x.to_vec());
    }
    let mut r = Fft::<f32>::new(from as usize, to as usize, 1024, 1, FixedSync::Input)
        .map_err(|e| format!("resampler {from} -> {to} Hz: {e}"))?;
    let input = InterleavedSlice::new(x, 1, x.len()).map_err(|e| format!("resampler: {e}"))?;
    let out = r
        .process_all(&input, x.len(), None)
        .map_err(|e| format!("resampling {from} -> {to} Hz: {e}"))?;
    Ok(out.take_data())
}

fn peak_dbfs(x: &[f32]) -> f32 {
    let peak = x.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    20.0 * peak.max(1e-10).log10()
}

fn rms_dbfs(x: &[f32]) -> f32 {
    let sum: f64 = x.iter().map(|&v| v as f64 * v as f64).sum();
    let rms = (sum / x.len().max(1) as f64).sqrt();
    20.0 * rms.max(1e-10).log10() as f32
}

fn load_settings(path: &Path) -> Result<ChainSettings> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}

// ------------------------------------------------------------------- render

/// Runs `input` through a chain with `settings` at `rate`, in blocks of
/// `block` samples as a host would. The output, left and right, has the input's length and is
/// aligned with it: the chain's latency is compensated.
fn render_signal(
    input: &[f32],
    rate: u32,
    block: usize,
    settings: &ChainSettings,
) -> (Vec<f32>, Vec<f32>) {
    let mut chain = Chain::new();
    // Settings before `prepare`, so the render starts on them without a ramp.
    chain.set(settings);
    chain.prepare(rate as f32, block);
    let latency = chain.latency();
    let total = input.len() + latency;
    let mut padded = input.to_vec();
    padded.resize(total, 0.0);
    let mut out_l = vec![0.0; total];
    let mut out_r = vec![0.0; total];
    for ((x, l), r) in padded
        .chunks(block)
        .zip(out_l.chunks_mut(block))
        .zip(out_r.chunks_mut(block))
    {
        chain.process(x, l, r);
    }
    out_l.drain(..latency);
    out_r.drain(..latency);
    (out_l, out_r)
}

/// Where a render's input calibration (`cal_dbfs`) comes from.
#[derive(Clone, Copy)]
enum Cal {
    /// The settings file's value.
    Settings,
    /// This value, dBFS.
    Fixed(f32),
    /// The input file's sample peak, as the calibration assistant would
    /// measure it: the file's loudest note becomes the -12 dBFS reference.
    FilePeak,
}

/// What a render did: the calibration used and the output's levels, dBFS.
struct Rendered {
    cal_dbfs: f32,
    peak_dbfs: f32,
    rms_dbfs: f32,
}

/// Renders one file.
fn render_file(
    input: &Path,
    settings: &ChainSettings,
    cal: Cal,
    output: &Path,
    rate: Option<u32>,
    block: usize,
) -> Result<Rendered> {
    let (x, file_rate) = read_wav(input)?;
    let mut settings = *settings;
    settings.cal_dbfs = match cal {
        Cal::Settings => settings.cal_dbfs,
        Cal::Fixed(db) => db,
        Cal::FilePeak => peak_dbfs(&x).clamp(CAL_RANGE_DBFS.0, CAL_RANGE_DBFS.1),
    };
    let rate = rate.unwrap_or(file_rate);
    let x = resample(&x, file_rate, rate)?;
    let (y, right) = render_signal(&x, rate, block, &settings);
    write_stereo_wav(output, rate, &y, &right)?;
    Ok(Rendered {
        cal_dbfs: settings.cal_dbfs,
        peak_dbfs: peak_dbfs(&y),
        rms_dbfs: rms_dbfs(&y),
    })
}

fn report_line(output: &Path, r: &Rendered) -> String {
    let clipped = if r.peak_dbfs >= 0.0 { "  CLIPPED" } else { "" };
    // No "-0.0" for a file normalised to full scale.
    let cal = if r.cal_dbfs.abs() < 0.05 {
        0.0
    } else {
        r.cal_dbfs
    };
    format!(
        "{} cal={cal:.1}dBFS peak={:.1}dBFS rms={:.1}dBFS{clipped}",
        output.display(),
        r.peak_dbfs,
        r.rms_dbfs
    )
}

fn cmd_render(args: &[String]) -> Result<()> {
    let o = Opts::parse(
        args,
        &["input", "settings", "output", "rate", "block", "cal"],
    )?;
    let input = Path::new(o.required("input")?);
    let settings = load_settings(Path::new(o.required("settings")?))?;
    let output = Path::new(o.required("output")?);
    let rate = match o.get("rate") {
        Some(_) => Some(o.number("rate", None, RATE_RANGE)?),
        None => None,
    };
    let block = o.number("block", Some(DEFAULT_BLOCK), (1, MAX_BLOCK))?;
    let cal = match o.get("cal") {
        Some(_) => Cal::Fixed(o.number("cal", None, CAL_RANGE_DBFS)?),
        None => Cal::Settings,
    };
    let rendered = render_file(input, &settings, cal, output, rate, block)?;
    println!("{}", report_line(output, &rendered));
    Ok(())
}

// --------------------------------------------------------------- render-all

/// The repository root this binary was built from.
fn built_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

/// The `.wav` (or `.toml`) files of `dir`, sorted by name.
fn files_with_ext(dir: &Path, ext: &str) -> Result<Vec<PathBuf>> {
    let entries = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let mut files = Vec::new();
    for entry in entries {
        let path = entry.map_err(|e| format!("{}: {e}", dir.display()))?.path();
        let matches = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case(ext));
        if matches && path.is_file() {
            files.push(path);
        }
    }
    files.sort();
    Ok(files)
}

fn stem(path: &Path) -> String {
    path.file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn cmd_render_all(args: &[String]) -> Result<()> {
    let o = Opts::parse(args, &["out", "root"])?;
    let out_dir = Path::new(o.required("out")?);
    let root = o.get("root").map(PathBuf::from).unwrap_or_else(built_root);

    let settings_dir = root.join("crates").join("boreal-render").join("settings");
    let settings: Vec<(String, ChainSettings)> = files_with_ext(&settings_dir, "toml")?
        .iter()
        .map(|p| Ok((stem(p), load_settings(p)?)))
        .collect::<Result<_>>()?;
    if settings.is_empty() {
        return Err(format!("no settings in {}", settings_dir.display()));
    }

    // Riffs are optional; the single notes are always there.
    let di = root.join("assets").join("di");
    let riffs = di.join("riffs");
    let mut inputs = if riffs.is_dir() {
        files_with_ext(&riffs, "wav")?
    } else {
        Vec::new()
    };
    inputs.extend(files_with_ext(&di.join("notes"), "wav")?);
    if inputs.is_empty() {
        return Err(format!("no WAV files in {}", di.display()));
    }

    std::fs::create_dir_all(out_dir).map_err(|e| format!("{}: {e}", out_dir.display()))?;
    for input in &inputs {
        for (name, s) in &settings {
            let output = out_dir.join(format!("{}__{name}.wav", stem(input)));
            let rendered = render_file(input, s, Cal::FilePeak, &output, None, DEFAULT_BLOCK)?;
            println!("{}", report_line(&output, &rendered));
        }
    }
    Ok(())
}

// --------------------------------------------------------------------- tune

fn cmd_tune(args: &[String]) -> Result<()> {
    let o = Opts::parse(args, &["input"])?;
    let (x, rate) = read_wav(Path::new(o.required("input")?))?;
    let mut tuner = Tuner::new(rate as f32);
    let step = ((TUNE_STEP_SECS * rate as f64).round() as usize).max(1);
    // One line per complete half second.
    for (i, chunk) in x.chunks_exact(step).enumerate() {
        tuner.push(chunk);
        let t = ((i + 1) * step) as f64 / rate as f64;
        match tuner
            .reading()
            .and_then(|r| Some((r, nearest_note(r.freq_hz, A4_HZ)?)))
        {
            Some((r, n)) => println!(
                "t={t:.2}s {}{} {:+.1}c {:.2}Hz",
                n.name, n.octave, n.cents, r.freq_hz
            ),
            None => println!("t={t:.2}s -"),
        }
    }
    Ok(())
}

// -------------------------------------------------------------------- bench

/// Filtered noise: white noise through a one-pole low-pass at about 2 kHz
/// (a guitar's energy sits below it), at `BENCH_PEAK_DBFS` peak.
fn bench_noise(len: usize, rate: u32) -> Vec<f32> {
    let mut state: u32 = 0x9E37_79B9;
    let coef = (-2.0 * std::f32::consts::PI * 2000.0 / rate as f32).exp();
    let mut lp = 0.0f32;
    let mut x: Vec<f32> = (0..len)
        .map(|_| {
            // xorshift32
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            let white = state as f32 / u32::MAX as f32 * 2.0 - 1.0;
            lp = white + coef * (lp - white);
            lp
        })
        .collect();
    let peak = x.iter().fold(0.0f32, |m, v| m.max(v.abs())).max(1e-12);
    let gain = 10f32.powf(BENCH_PEAK_DBFS / 20.0) / peak;
    x.iter_mut().for_each(|v| *v *= gain);
    x
}

fn cmd_bench(args: &[String]) -> Result<()> {
    let o = Opts::parse(args, &["block", "seconds", "rate"])?;
    let block = o.number("block", None, (1, MAX_BLOCK))?;
    let seconds: f64 = o.number("seconds", None, (1e-3, 3600.0))?;
    let rate = o.number("rate", Some(48_000), RATE_RANGE)?;
    let settings: ChainSettings =
        toml::from_str(BENCH_SETTINGS).map_err(|e| format!("metal.toml: {e}"))?;

    let blocks = ((seconds * rate as f64 / block as f64).ceil() as usize).max(1);
    let warmup = (BENCH_WARMUP_SECS * rate as f64 / block as f64).ceil() as usize;
    let x = bench_noise((warmup + blocks) * block, rate);
    let mut l = vec![0.0; block];
    let mut r = vec![0.0; block];

    let mut chain = Chain::new();
    chain.set(&settings);
    chain.prepare(rate as f32, block);
    let mut chunks = x.chunks_exact(block);
    for chunk in chunks.by_ref().take(warmup) {
        chain.process(chunk, &mut l, &mut r);
    }
    let mut total = Duration::ZERO;
    let mut worst = Duration::ZERO;
    for chunk in chunks {
        let start = Instant::now();
        chain.process(chunk, &mut l, &mut r);
        let dt = start.elapsed();
        std::hint::black_box((&l, &r));
        total += dt;
        worst = worst.max(dt);
    }

    let block_secs = block as f64 / rate as f64;
    let cpu_ratio = total.as_secs_f64() / (blocks as f64 * block_secs);
    let worst_ratio = worst.as_secs_f64() / block_secs;
    println!("block={block} rate={rate} cpu_ratio={cpu_ratio:.3}");
    println!("worst_block_ratio={worst_ratio:.3}");
    Ok(())
}
