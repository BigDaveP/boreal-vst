//! Runs the `boreal-render` binary as a user would.

use boreal_dsp::amp::{AmpModel, RegentSettings, SovereignSettings};
use boreal_dsp::chain::ChainSettings;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const BIN: &str = env!("CARGO_BIN_EXE_boreal-render");

fn settings_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("settings")
}

/// A fresh scratch directory for one test.
fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("cli-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn sine(sr: u32, hz: f64, peak_dbfs: f64, secs: f64) -> Vec<f32> {
    let amp = 10f64.powf(peak_dbfs / 20.0);
    let n = (secs * sr as f64).round() as usize;
    (0..n)
        .map(|i| (amp * (2.0 * std::f64::consts::PI * hz * i as f64 / sr as f64).sin()) as f32)
        .collect()
}

/// Writes a mono 24-bit WAV.
fn write_wav(path: &Path, sr: u32, x: &[f32]) {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: sr,
        bits_per_sample: 24,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = hound::WavWriter::create(path, spec).unwrap();
    for &v in x {
        w.write_sample((v.clamp(-1.0, 1.0) * 8_388_607.0).round() as i32)
            .unwrap();
    }
    w.finalize().unwrap();
}

fn run(args: &[&str]) -> Output {
    let out = Command::new(BIN).args(args).output().unwrap();
    assert!(
        out.status.success(),
        "boreal-render {args:?} failed: {}\n{}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    out
}

#[test]
fn render_writes_stereo_wav() {
    let dir = scratch("render");
    let sr = 48_000;
    let input = dir.join("sine.wav");
    let output = dir.join("out.wav");
    let x = sine(sr, 220.0, -12.0, 2.0);
    write_wav(&input, sr, &x);
    let clean = settings_dir().join("clean.toml");
    run(&[
        "render",
        "--input",
        input.to_str().unwrap(),
        "--settings",
        clean.to_str().unwrap(),
        "--output",
        output.to_str().unwrap(),
    ]);

    let mut r = hound::WavReader::open(&output).unwrap();
    let spec = r.spec();
    assert_eq!(spec.channels, 2);
    assert_eq!(spec.sample_rate, sr);
    assert_eq!(spec.bits_per_sample, 24);
    assert_eq!(spec.sample_format, hound::SampleFormat::Int);
    assert_eq!(r.duration() as usize, x.len(), "frames");
    let samples: Vec<i32> = r.samples::<i32>().map(Result::unwrap).collect();
    let peak = samples.iter().map(|v| v.unsigned_abs()).max().unwrap();
    let peak_dbfs = 20.0 * (peak as f64 / 8_388_608.0).log10();
    assert!(peak_dbfs < 0.0, "peak {peak_dbfs:.2} dBFS");
    assert!(peak_dbfs > -60.0, "silent render: {peak_dbfs:.2} dBFS");
    // Same signal on both channels.
    assert!(samples.chunks(2).all(|f| f[0] == f[1]));
}

/// A settings file may put the pedals in order and, after the cabinet, in
/// stereo: both sides reach the file.
#[test]
fn render_keeps_the_two_sides() {
    let dir = scratch("render-sides");
    let (input, output) = (dir.join("sine.wav"), dir.join("out.wav"));
    write_wav(&input, 48_000, &sine(48_000, 220.0, -12.0, 1.0));
    let clean = std::fs::read_to_string(settings_dir().join("clean.toml")).unwrap();
    let settings = dir.join("chorus.toml");
    std::fs::write(
        &settings,
        format!("chorus_on = true\n{clean}\n[board]\nbefore = [\"clamp\", \"ember\"]\nafter = [\"chorus\"]\n"),
    )
    .unwrap();
    run(&[
        "render",
        "--input",
        input.to_str().unwrap(),
        "--settings",
        settings.to_str().unwrap(),
        "--output",
        output.to_str().unwrap(),
    ]);
    let mut r = hound::WavReader::open(&output).unwrap();
    let samples: Vec<i32> = r.samples::<i32>().map(Result::unwrap).collect();
    assert!(samples.chunks(2).any(|f| f[0] != f[1]));
}

#[test]
fn render_resamples_to_rate() {
    let dir = scratch("render-rate");
    let input = dir.join("sine.wav");
    let output = dir.join("out.wav");
    write_wav(&input, 48_000, &sine(48_000, 220.0, -12.0, 1.0));
    let clean = settings_dir().join("clean.toml");
    run(&[
        "render",
        "--input",
        input.to_str().unwrap(),
        "--settings",
        clean.to_str().unwrap(),
        "--output",
        output.to_str().unwrap(),
        "--rate",
        "96000",
        "--block",
        "17",
    ]);
    let r = hound::WavReader::open(&output).unwrap();
    assert_eq!(r.spec().sample_rate, 96_000);
    assert_eq!(r.spec().channels, 2);
    assert_eq!(r.duration(), 96_000);
}

/// RMS of a rendered 24-bit WAV, dBFS.
fn wav_rms_dbfs(path: &Path) -> f64 {
    let mut r = hound::WavReader::open(path).unwrap();
    let samples: Vec<f64> = r
        .samples::<i32>()
        .map(|v| v.unwrap() as f64 / 8_388_608.0)
        .collect();
    let ms = samples.iter().map(|v| v * v).sum::<f64>() / samples.len() as f64;
    10.0 * ms.log10()
}

#[test]
fn render_cal_overrides_settings() {
    let dir = scratch("render-cal");
    let input = dir.join("sine.wav");
    write_wav(&input, 48_000, &sine(48_000, 220.0, -12.0, 1.0));
    let clean = settings_dir().join("clean.toml");
    let render = |name: &str, cal: Option<&str>| -> f64 {
        let output = dir.join(name);
        let mut args = vec![
            "render",
            "--input",
            input.to_str().unwrap(),
            "--settings",
            clean.to_str().unwrap(),
            "--output",
            output.to_str().unwrap(),
        ];
        if let Some(c) = cal {
            args.extend(["--cal", c]);
        }
        run(&args);
        wav_rms_dbfs(&output)
    };
    let settings = render("settings.wav", None);
    // The settings' -12 dBFS, given explicitly: the same render.
    let same = render("same.wav", Some("-12"));
    assert!((settings - same).abs() < 1e-9, "{settings} vs {same}");
    // A card that reads a hard pick at -24 dBFS: the input is raised 12 dB.
    let louder = render("louder.wav", Some("-24"));
    // A card that reads it at 0 dBFS: the input is lowered 12 dB.
    let quieter = render("quieter.wav", Some("0"));
    assert!(louder > settings + 3.0, "{louder} vs {settings}");
    assert!(quieter < settings - 3.0, "{quieter} vs {settings}");
    // Outside -40..0: refused.
    let out = Command::new(BIN)
        .args([
            "render",
            "--input",
            input.to_str().unwrap(),
            "--settings",
            clean.to_str().unwrap(),
            "--output",
            dir.join("x.wav").to_str().unwrap(),
            "--cal",
            "6",
        ])
        .output()
        .unwrap();
    assert!(!out.status.success());
}

#[test]
fn tune_prints_note() {
    let dir = scratch("tune");
    let input = dir.join("e2.wav");
    write_wav(&input, 48_000, &sine(48_000, 82.41, -12.0, 2.0));
    let out = run(&["tune", "--input", input.to_str().unwrap()]);
    let text = String::from_utf8(out.stdout).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 4, "one line per half second:\n{text}");
    for (i, line) in lines.iter().enumerate() {
        assert!(
            line.starts_with(&format!("t={:.2}s ", 0.5 * (i + 1) as f64)),
            "{line}"
        );
    }
    let readings: Vec<&str> = lines
        .iter()
        .filter(|l| l.contains(" E2 "))
        .copied()
        .collect();
    assert!(!readings.is_empty(), "no E2:\n{text}");
    for line in readings {
        // t=1.50s E2 +0.4c 82.43Hz
        let f: Vec<&str> = line.split_whitespace().collect();
        assert_eq!(f.len(), 4, "{line}");
        let cents: f32 = f[2].strip_suffix('c').unwrap().parse().unwrap();
        assert!(cents.abs() <= 1.0, "{line}");
        assert!(f[3].ends_with("Hz"), "{line}");
    }
}

#[test]
fn tune_prints_dash_on_silence() {
    let dir = scratch("tune-silence");
    let input = dir.join("silence.wav");
    write_wav(&input, 44_100, &vec![0.0; 44_100]);
    let out = run(&["tune", "--input", input.to_str().unwrap()]);
    let text = String::from_utf8(out.stdout).unwrap();
    assert_eq!(text, "t=0.50s -\nt=1.00s -\n");
}

#[test]
fn bench_prints_ratio() {
    let out = run(&["bench", "--block", "64", "--seconds", "1"]);
    let text = String::from_utf8(out.stdout).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 2, "{text}");
    // ^block=64 rate=48000 cpu_ratio=\d+\.\d+$
    let ratio = lines[0]
        .strip_prefix("block=64 rate=48000 cpu_ratio=")
        .unwrap_or_else(|| panic!("{}", lines[0]));
    let is_decimal = |s: &str| {
        let mut parts = s.split('.');
        let digits = |p: Option<&str>| {
            p.is_some_and(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
        };
        digits(parts.next()) && digits(parts.next()) && parts.next().is_none()
    };
    assert!(is_decimal(ratio), "{}", lines[0]);
    let worst = lines[1]
        .strip_prefix("worst_block_ratio=")
        .unwrap_or_else(|| panic!("{}", lines[1]));
    assert!(is_decimal(worst), "{}", lines[1]);
}

#[test]
fn settings_files_parse() {
    let mut names = Vec::new();
    for entry in std::fs::read_dir(settings_dir()).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e == "toml") {
            let text = std::fs::read_to_string(&path).unwrap();
            let s: ChainSettings =
                toml::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            assert_eq!(s.cal_dbfs, -12.0, "{}", path.display());
            names.push(path.file_stem().unwrap().to_string_lossy().into_owned());
        }
    }
    names.sort();
    assert_eq!(
        names,
        ["clean", "crunch", "metal", "rampart", "regent", "sovereign"]
    );

    let load = |name: &str| -> ChainSettings {
        toml::from_str(&std::fs::read_to_string(settings_dir().join(name)).unwrap()).unwrap()
    };
    let clean = load("clean.toml");
    assert_eq!(clean.forge.channel, 1);
    assert!(!clean.ember_on && !clean.clamp_on);
    let crunch = load("crunch.toml");
    assert_eq!(crunch.forge.channel, 2);
    assert!(crunch.ember_on);
    assert_eq!(crunch.ember.drive, 3.0);
    let metal = load("metal.toml");
    assert_eq!(metal.forge.channel, 3);
    assert!(metal.clamp_on);
    assert_eq!(metal.clamp.thresh_db, -55.0);
    assert!(metal.ember_on);
    assert_eq!((metal.ember.drive, metal.ember.level), (0.0, 7.0));
    assert!(metal.forge.geq_on);
    let g = metal.forge.geq_db;
    assert!(g[0] > 0.0 && g[4] > 0.0 && g[2] < 0.0, "not a V: {g:?}");
    // Files from before the second amp have no `model`: they stay on FORGE.
    for s in [&clean, &crunch, &metal] {
        assert_eq!(s.model, AmpModel::Forge);
    }
    let rampart = load("rampart.toml");
    assert_eq!(rampart.model, AmpModel::Rampart);
    assert!(rampart.rampart.lead);
    let regent = load("regent.toml");
    assert_eq!(regent.model, AmpModel::Regent);
    assert_eq!(regent.regent, RegentSettings::default());
    let sovereign = load("sovereign.toml");
    assert_eq!(sovereign.model, AmpModel::Sovereign);
    assert_eq!(sovereign.sovereign, SovereignSettings::default());
}

#[test]
fn bad_arguments_fail_cleanly() {
    for args in [
        &[
            "render",
            "--input",
            "/nonexistent.wav",
            "--settings",
            "x.toml",
            "--output",
            "o.wav",
        ][..],
        &["bench", "--block", "0", "--seconds", "1"][..],
        &["frobnicate"][..],
        &[][..],
    ] {
        let out = Command::new(BIN).args(args).output().unwrap();
        assert!(!out.status.success(), "{args:?} should fail");
        assert!(!out.stderr.is_empty(), "{args:?}: no message");
    }
}
