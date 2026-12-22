//! Global user settings: defaults, bounds, atomic saving, language choice.

use boreal_gui::i18n::{Lang, Text, resolve_lang, tr};
use boreal_gui::settings::{Change, InputChannel, UiScale, Unsaved, UserSettings};
use boreal_gui::tuner_logic::{Meter, TunerOutput};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// A fresh, empty folder under the system temp dir.
fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "boreal-gui-settings-test-{}-{name}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The `.tmp` files left in `dir`.
fn temp_files(dir: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "tmp"))
        .collect()
}

fn load_text(dir: &Path, text: &str) -> UserSettings {
    let path = dir.join("settings.toml");
    std::fs::write(&path, text).unwrap();
    UserSettings::load_from(&path)
}

#[test]
fn settings_defaults() {
    let dir = temp_dir("defaults");
    let s = UserSettings::load_from(&dir.join("missing.toml"));
    assert_eq!(s.cal_dbfs, -12.0);
    assert_eq!(s.a4_hz, 440.0);
    assert_eq!(s.vu_ref_dbfs, -18.0);
    assert_eq!(s.ui_scale, None);
    assert_eq!(s.language, None);
    assert_eq!(s, UserSettings::default());

    // The 0 VU reference stays within -24..-6 dBFS.
    assert_eq!(load_text(&dir, "vu_ref_dbfs = -40\n").vu_ref_dbfs, -24.0);
    assert_eq!(load_text(&dir, "vu_ref_dbfs = 0\n").vu_ref_dbfs, -6.0);
    assert_eq!(load_text(&dir, "vu_ref_dbfs = -9.5\n").vu_ref_dbfs, -9.5);
    assert_eq!(load_text(&dir, "vu_ref_dbfs = nan\n").vu_ref_dbfs, -18.0);

    // Window scale: the four steps, anything else means "not chosen".
    for (text, want) in [
        ("ui_scale = 75\n", Some(UiScale::P75)),
        ("ui_scale = 100\n", Some(UiScale::P100)),
        ("ui_scale = 125\n", Some(UiScale::P125)),
        ("ui_scale = 150\n", Some(UiScale::P150)),
        ("ui_scale = 110\n", None),
        ("ui_scale = -3\n", None),
    ] {
        assert_eq!(load_text(&dir, text).ui_scale, want, "{text}");
    }
    assert_eq!(UiScale::P75.factor(), 0.75);
    assert_eq!(UiScale::P100.factor(), 1.0);
    assert_eq!(UiScale::P125.factor(), 1.25);
    assert_eq!(UiScale::P150.factor(), 1.5);

    // Language: "fr" or "en"; any other value means "not chosen".
    assert_eq!(
        load_text(&dir, "language = \"fr\"\n").language,
        Some(Lang::Fr)
    );
    assert_eq!(
        load_text(&dir, "language = \"en\"\n").language,
        Some(Lang::En)
    );
    let de = load_text(&dir, "language = \"de\"\ncal_dbfs = -20\n");
    assert_eq!(de.language, None);
    assert_eq!(de.cal_dbfs, -20.0, "an unknown language keeps the rest");

    let _ = std::fs::remove_dir_all(&dir);
}

/// Before a choice, the window opens at 100 % where it fits under the
/// host's title bar, else at 75 %; nothing is written of it.
#[test]
fn first_window_scale() {
    // The screen, its scale, and its height less a 48-pixel taskbar.
    for (what, area, want) in [
        ("1080p at 100 %", (1920.0, 1032.0), UiScale::P100),
        ("1080p at 125 %", (1536.0, 816.0), UiScale::P75),
        ("1080p at 150 %", (1280.0, 672.0), UiScale::P75),
        ("1366 x 768", (1366.0, 720.0), UiScale::P75),
        ("1440p at 100 %", (2560.0, 1392.0), UiScale::P100),
        ("1440p at 125 %", (2048.0, 1104.0), UiScale::P100),
        ("4K at 150 %", (2560.0, 1392.0), UiScale::P100),
        ("just high enough", (1920.0, 950.0), UiScale::P100),
        ("a pixel short", (1920.0, 949.0), UiScale::P75),
        ("just wide enough", (1200.0, 1872.0), UiScale::P100),
        ("too narrow", (1080.0, 1872.0), UiScale::P75),
    ] {
        assert_eq!(UiScale::for_screen(Some(area)), want, "{what}");
    }
    // An answer that makes no sense is no answer.
    for area in [None, Some((0.0, 0.0)), Some((f32::NAN, f32::NAN))] {
        assert_eq!(UiScale::for_screen(area), UiScale::P100, "{area:?}");
    }

    let dir = temp_dir("scale-unset");
    let path = dir.join("settings.toml");
    let text = |changes: &[Change]| {
        let mut s = UserSettings::default();
        changes.iter().for_each(|c| c.apply(&mut s));
        let mut unsaved = changes.iter().copied().map(Unsaved::from).collect();
        s.save_changes(&mut unsaved, &path).unwrap();
        std::fs::read_to_string(&path).unwrap()
    };
    assert!(!text(&[Change::A4(441.0)]).contains("ui_scale"));
    assert!(text(&[Change::Scale(UiScale::P100)]).contains("ui_scale = 100\n"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn settings_clamp_a4() {
    let dir = temp_dir("clamp-a4");
    assert_eq!(load_text(&dir, "a4_hz = 500\n").a4_hz, 446.0);
    assert_eq!(load_text(&dir, "a4_hz = 400\n").a4_hz, 432.0);
    assert_eq!(load_text(&dir, "a4_hz = 442\n").a4_hz, 442.0);
    assert_eq!(load_text(&dir, "a4_hz = nan\n").a4_hz, 440.0);
    assert_eq!(load_text(&dir, "a4_hz = inf\n").a4_hz, 440.0);

    // Wrong type: the file is rejected, every value is the default.
    let s = load_text(&dir, "a4_hz = \"abc\"\ncal_dbfs = -20\n");
    assert_eq!(s, UserSettings::default());
    assert_eq!(s.a4_hz, 440.0);

    let _ = std::fs::remove_dir_all(&dir);
}

/// Step-2 behaviour, moved with the file: the calibration level never
/// panics and never leaves its range.
#[test]
fn settings_fallbacks() {
    let dir = temp_dir("fallbacks");

    // Missing file.
    let missing = dir.join("missing.toml");
    assert_eq!(UserSettings::load_from(&missing).cal_dbfs, -12.0);

    // Corrupt file.
    let corrupt = dir.join("corrupt.toml");
    std::fs::write(&corrupt, "{{{").unwrap();
    assert_eq!(UserSettings::load_from(&corrupt).cal_dbfs, -12.0);

    // Out of range: brought into range.
    let hot = dir.join("hot.toml");
    std::fs::write(&hot, "cal_dbfs = 99\n").unwrap();
    assert_eq!(UserSettings::load_from(&hot).cal_dbfs, 0.0);
    std::fs::write(&hot, "cal_dbfs = -99.5\n").unwrap();
    assert_eq!(UserSettings::load_from(&hot).cal_dbfs, -40.0);
    std::fs::write(&hot, "cal_dbfs = nan\n").unwrap();
    assert_eq!(UserSettings::load_from(&hot).cal_dbfs, -12.0);

    // Wrong type, empty file, unknown keys.
    std::fs::write(&hot, "cal_dbfs = \"loud\"\n").unwrap();
    assert_eq!(UserSettings::load_from(&hot).cal_dbfs, -12.0);
    std::fs::write(&hot, "").unwrap();
    assert_eq!(UserSettings::load_from(&hot).cal_dbfs, -12.0);
    std::fs::write(&hot, "future_key = 1\ncal_dbfs = -20\n").unwrap();
    assert_eq!(UserSettings::load_from(&hot).cal_dbfs, -20.0);

    // A folder instead of a file.
    assert_eq!(UserSettings::load_from(&dir).cal_dbfs, -12.0);

    // Saving into a folder that does not exist fails without panicking.
    let nowhere = dir.join("no").join("such").join("settings.toml");
    assert!(UserSettings::default().save_to(&nowhere).is_err());

    // Round trip of the calibration level, exact.
    let path = dir.join("settings.toml");
    for v in [-12.0, -27.5, -33.3, 0.0, -40.0, -17.123_457] {
        let s = UserSettings {
            cal_dbfs: v,
            ..UserSettings::default()
        };
        s.save_to(&path).unwrap();
        assert_eq!(UserSettings::load_from(&path), s);
    }

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn settings_default_path() {
    if let Some(p) = UserSettings::default_path() {
        assert!(p.ends_with("Boreal/settings.toml"), "{}", p.display());
    }
}

#[test]
fn settings_roundtrip() {
    let dir = temp_dir("roundtrip");
    let path = dir.join("settings.toml");
    let cases = [
        UserSettings::default(),
        UserSettings {
            cal_dbfs: -27.5,
            a4_hz: 442.0,
            vu_ref_dbfs: -14.0,
            ui_scale: Some(UiScale::P125),
            language: Some(Lang::Fr),
            tuner_mode: 2,
            tuner_meter: Meter::Stream,
            tuner_output: TunerOutput::Bypass,
            input_channel: InputChannel::Right,
        },
        UserSettings {
            cal_dbfs: -3.123_457,
            a4_hz: 432.0,
            vu_ref_dbfs: -24.0,
            ui_scale: Some(UiScale::P75),
            language: Some(Lang::En),
            tuner_mode: 10,
            tuner_meter: Meter::Cent,
            tuner_output: TunerOutput::Output,
            input_channel: InputChannel::Left,
        },
        UserSettings {
            cal_dbfs: -40.0,
            a4_hz: 446.0,
            vu_ref_dbfs: -6.0,
            ui_scale: Some(UiScale::P150),
            language: None,
            tuner_mode: 0,
            tuner_meter: Meter::Stream,
            tuner_output: TunerOutput::Bypass,
            input_channel: InputChannel::Sum,
        },
    ];
    for s in cases {
        s.save_to(&path).unwrap();
        assert_eq!(UserSettings::load_from(&path), s);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn settings_save_is_atomic() {
    let dir = temp_dir("atomic");
    let path = dir.join("settings.toml");
    let a = UserSettings {
        cal_dbfs: -27.5,
        a4_hz: 442.0,
        vu_ref_dbfs: -14.0,
        ui_scale: Some(UiScale::P125),
        language: Some(Lang::Fr),
        tuner_mode: 4,
        tuner_meter: Meter::Stream,
        tuner_output: TunerOutput::Bypass,
        input_channel: InputChannel::Sum,
    };
    let b = UserSettings {
        cal_dbfs: -9.0,
        a4_hz: 435.0,
        vu_ref_dbfs: -20.0,
        ui_scale: Some(UiScale::P150),
        language: Some(Lang::En),
        tuner_mode: 13,
        tuner_meter: Meter::Cent,
        tuner_output: TunerOutput::Output,
        input_channel: InputChannel::Right,
    };
    a.save_to(&path).unwrap();

    // A reader polls the file while the settings are saved over and over:
    // every read it gets is one of the two complete files.
    let stop = Arc::new(AtomicBool::new(false));
    let reader = {
        let stop = stop.clone();
        let path = path.clone();
        std::thread::spawn(move || {
            let mut reads = 0usize;
            while !stop.load(Ordering::Relaxed) {
                // A read can fail while the file is replaced (Windows); a
                // read that succeeds must be whole.
                if let Ok(text) = std::fs::read_to_string(&path) {
                    let parsed = UserSettings::load_from_str(&text);
                    assert!(
                        parsed == Some(a) || parsed == Some(b),
                        "partial read: {text:?}"
                    );
                    reads += 1;
                }
            }
            reads
        })
    };
    for i in 0..300 {
        let s = if i % 2 == 0 { b } else { a };
        s.save_to(&path).unwrap();
    }
    stop.store(true, Ordering::Relaxed);
    let reads = reader.join().expect("the reader saw a partial file");
    assert!(reads > 0);

    // The last write is complete, and no temporary file is left.
    assert_eq!(UserSettings::load_from(&path), a);
    assert!(temp_files(&dir).is_empty(), "{:?}", temp_files(&dir));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Two instances that save at the same time, each its own setting: neither
/// loses the other's, and no temporary file is left.
#[test]
fn simultaneous_saves_lose_nothing() {
    let dir = temp_dir("simultaneous");
    let path = dir.join("settings.toml");
    let saver = |change: fn(u8) -> Change| {
        let path = path.clone();
        std::thread::spawn(move || {
            let mut mine = UserSettings::default();
            for i in 1..=40 {
                change(i).apply(&mut mine);
                mine.save_changes(&mut vec![change(i).into()], &path)
                    .unwrap();
            }
        })
    };
    let one = saver(|i| Change::Calibration(-f32::from(i)));
    let two = saver(|i| Change::TunerMode(i % 10));
    one.join().unwrap();
    two.join().unwrap();
    let saved = UserSettings::load_from(&path);
    assert_eq!((saved.cal_dbfs, saved.tuner_mode), (-40.0, 0));
    assert!(temp_files(&dir).is_empty(), "{:?}", temp_files(&dir));
    let _ = std::fs::remove_dir_all(&dir);
}

/// A read-only file: where the system refuses to replace it (Windows), the
/// save fails at once, which the interface's thread waits for.
#[test]
fn a_read_only_file_fails_at_once() {
    let dir = temp_dir("read-only");
    let path = dir.join("settings.toml");
    UserSettings::default().save_to(&path).unwrap();
    let writable = std::fs::metadata(&path).unwrap().permissions();
    let mut read_only = writable.clone();
    read_only.set_readonly(true);
    std::fs::set_permissions(&path, read_only).unwrap();

    let start = std::time::Instant::now();
    let saved = UserSettings::default().save_changes(&mut vec![Change::A4(441.0).into()], &path);
    let took = start.elapsed();
    if saved.is_err() {
        // The retries alone would take 200 ms.
        assert!(took.as_millis() < 150, "{took:?}");
        assert_eq!(UserSettings::load_from(&path), UserSettings::default());
        std::fs::set_permissions(&path, writable).unwrap();
    }
    assert_eq!(saved.is_err(), cfg!(windows));
    assert!(temp_files(&dir).is_empty(), "{:?}", temp_files(&dir));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn settings_save_failure_leaves_no_temp() {
    // Failure after the temporary file is written: the target is a folder,
    // so the final rename fails (also as root, also on Windows).
    let dir = temp_dir("fail-rename");
    let path = dir.join("settings.toml");
    std::fs::create_dir(&path).unwrap();
    std::fs::write(path.join("keep"), "x").unwrap();
    assert!(UserSettings::default().save_to(&path).is_err());
    assert!(temp_files(&dir).is_empty(), "{:?}", temp_files(&dir));
    let _ = std::fs::remove_dir_all(&dir);

    // Read-only folder.
    let dir = temp_dir("fail-readonly");
    let path = dir.join("settings.toml");
    let mut perms = std::fs::metadata(&dir).unwrap().permissions();
    perms.set_readonly(true);
    std::fs::set_permissions(&dir, perms.clone()).unwrap();
    // Root, and Windows (whose read-only flag on a folder does not stop
    // writes into it), can still write: there the check above stands in.
    let probe = dir.join("probe");
    let enforced = std::fs::write(&probe, "x").is_err();
    let _ = std::fs::remove_file(&probe);
    if enforced {
        assert!(UserSettings::default().save_to(&path).is_err());
        assert!(temp_files(&dir).is_empty(), "{:?}", temp_files(&dir));
        assert!(!path.exists());
    } else {
        eprintln!("read-only folder not enforced here (root or Windows); rename case covers it");
    }
    #[allow(clippy::permissions_set_readonly_false)]
    perms.set_readonly(false);
    std::fs::set_permissions(&dir, perms).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn language_resolution() {
    let dir = temp_dir("language");
    let fr = dir.join("install-fr.toml");
    std::fs::write(&fr, "language = \"fr\"\n").unwrap();
    let de = dir.join("install-de.toml");
    std::fs::write(&de, "language = \"de\"\n").unwrap();
    let en = dir.join("install-en.toml");
    std::fs::write(&en, "language = \"en\"\n").unwrap();
    let corrupt = dir.join("install-corrupt.toml");
    std::fs::write(&corrupt, "{{{").unwrap();
    let missing = dir.join("missing.toml");

    // The cases of the plan.
    assert_eq!(resolve_lang(Some(Lang::En), &fr, Some("fr-CA")), Lang::En);
    assert_eq!(resolve_lang(None, &fr, Some("en-US")), Lang::Fr);
    assert_eq!(resolve_lang(None, &missing, Some("fr-CA")), Lang::Fr);
    assert_eq!(resolve_lang(None, &de, None), Lang::En);

    // More: the user's choice wins, the installer's beats the system's.
    assert_eq!(resolve_lang(Some(Lang::Fr), &en, Some("en-US")), Lang::Fr);
    assert_eq!(resolve_lang(None, &en, Some("fr-FR")), Lang::En);
    assert_eq!(resolve_lang(None, &de, Some("fr_BE")), Lang::Fr);
    assert_eq!(resolve_lang(None, &corrupt, Some("FR")), Lang::Fr);
    assert_eq!(resolve_lang(None, &missing, Some("fy-NL")), Lang::En);
    assert_eq!(resolve_lang(None, &missing, Some("en-US")), Lang::En);
    assert_eq!(resolve_lang(None, &missing, None), Lang::En);
    assert_eq!(resolve_lang(None, &dir, None), Lang::En);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn i18n_complete() {
    assert!(!Text::ALL.is_empty());
    for &t in Text::ALL {
        for lang in [Lang::Fr, Lang::En] {
            assert!(!tr(t, lang).trim().is_empty(), "{t:?} in {lang:?}");
        }
    }
    // Every key once.
    for (i, a) in Text::ALL.iter().enumerate() {
        assert!(!Text::ALL[i + 1..].contains(a), "{a:?} twice in Text::ALL");
    }
}

/// The TN-1's mode and display (rule R41): saved by name and index; an
/// unknown value gives the default and keeps the rest of the file.
#[test]
fn settings_tuner_fields() {
    let dir = temp_dir("tuner-fields");
    let path = dir.join("settings.toml");

    let d = UserSettings::default();
    assert_eq!((d.tuner_mode, d.tuner_meter), (13, Meter::Cent));
    d.save_to(&path).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("tuner_mode = 13\n"), "{text}");
    assert!(text.contains("tuner_meter = \"cent\"\n"), "{text}");

    for (mode, meter) in [(0, Meter::Stream), (4, Meter::Cent), (13, Meter::Stream)] {
        let s = UserSettings {
            tuner_mode: mode,
            tuner_meter: meter,
            ..UserSettings::default()
        };
        s.save_to(&path).unwrap();
        assert_eq!(UserSettings::load_from(&path), s);
    }
    let stream = load_text(&dir, "tuner_meter = \"stream\"\n");
    assert_eq!(stream.tuner_meter, Meter::Stream);

    for text in [
        "version = 2\ntuner_mode = 99\ncal_dbfs = -20\n",
        "version = 2\ntuner_mode = 14\ncal_dbfs = -20\n",
        "version = 2\ntuner_mode = -1\ncal_dbfs = -20\n",
        "tuner_meter = \"x\"\ncal_dbfs = -20\n",
        "tuner_meter = \"CENT \"\ncal_dbfs = -20\n",
    ] {
        let s = load_text(&dir, text);
        assert_eq!((s.tuner_mode, s.tuner_meter), (13, Meter::Cent), "{text}");
        assert_eq!(s.cal_dbfs, -20.0, "the rest is kept: {text}");
    }

    let _ = std::fs::remove_dir_all(&dir);
}

/// The TN-1's output (rule R42): `output` or `bypass`; anything else is
/// the default, OUTPUT, and keeps the rest of the file.
#[test]
fn settings_tuner_output() {
    let dir = temp_dir("tuner-output");
    let path = dir.join("settings.toml");

    let d = UserSettings::default();
    assert_eq!(d.tuner_output, TunerOutput::Output);
    assert_eq!(TunerOutput::default(), TunerOutput::Output);
    d.save_to(&path).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("tuner_output = \"output\"\n"), "{text}");

    for output in [TunerOutput::Bypass, TunerOutput::Output] {
        let s = UserSettings {
            tuner_output: output,
            tuner_meter: Meter::Stream,
            ..UserSettings::default()
        };
        s.save_to(&path).unwrap();
        assert_eq!(UserSettings::load_from(&path), s);
    }
    let bypass = load_text(&dir, "tuner_output = \"bypass\"\n");
    assert_eq!(bypass.tuner_output, TunerOutput::Bypass);

    for text in [
        "tuner_output = \"x\"\ncal_dbfs = -20\ntuner_meter = \"stream\"\n",
        "tuner_output = \"BYPASS\"\ncal_dbfs = -20\ntuner_meter = \"stream\"\n",
    ] {
        let s = load_text(&dir, text);
        assert_eq!(s.tuner_output, TunerOutput::Output, "{text}");
        assert_eq!(s.cal_dbfs, -20.0, "the rest is kept: {text}");
        assert_eq!(s.tuner_meter, Meter::Stream, "the rest is kept: {text}");
    }

    let _ = std::fs::remove_dir_all(&dir);
}

/// The guitar's input (rule R43): `left`, `right` or `sum`; anything else
/// is the default, left, and keeps the rest of the file.
#[test]
fn settings_input_channel() {
    let dir = temp_dir("input-channel");
    let path = dir.join("settings.toml");

    let d = UserSettings::default();
    assert_eq!(d.input_channel, InputChannel::Left);
    d.save_to(&path).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("input_channel = \"left\"\n"), "{text}");

    for (channel, code) in [
        (InputChannel::Left, "left"),
        (InputChannel::Right, "right"),
        (InputChannel::Sum, "sum"),
    ] {
        let s = UserSettings {
            input_channel: channel,
            ..UserSettings::default()
        };
        s.save_to(&path).unwrap();
        assert_eq!(UserSettings::load_from(&path), s);
        let read = load_text(&dir, &format!("input_channel = \"{code}\"\n"));
        assert_eq!(read.input_channel, channel);
    }

    for text in [
        "input_channel = \"x\"\ncal_dbfs = -20\ntuner_output = \"bypass\"\n",
        "input_channel = \"RIGHT\"\ncal_dbfs = -20\ntuner_output = \"bypass\"\n",
    ] {
        let s = load_text(&dir, text);
        assert_eq!(s.input_channel, InputChannel::Left, "{text}");
        assert_eq!(s.cal_dbfs, -20.0, "the rest is kept: {text}");
        assert_eq!(s.tuner_output, TunerOutput::Bypass, "{text}");
    }

    let _ = std::fs::remove_dir_all(&dir);
}

/// A file from before `version` (rule R47): only the tuner's mode goes back
/// to the default.
const V1_FILE: &str = "tuner_mode = 8\ncal_dbfs = -10.0\na4_hz = 441.0\n\
                       ui_scale = 125\ninput_channel = \"right\"\n";

fn v1_kept(mode: u8) -> UserSettings {
    UserSettings {
        tuner_mode: mode,
        cal_dbfs: -10.0,
        a4_hz: 441.0,
        ui_scale: Some(UiScale::P125),
        input_channel: InputChannel::Right,
        ..UserSettings::default()
    }
}

#[test]
fn settings_v1_only_resets_the_mode() {
    let dir = temp_dir("v1");
    assert_eq!(load_text(&dir, V1_FILE), v1_kept(13));
    let older = format!("version = 1\n{V1_FILE}");
    assert_eq!(load_text(&dir, &older), v1_kept(13));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn settings_v2_keeps_the_mode() {
    let dir = temp_dir("v2");
    let text = format!("version = 2\n{V1_FILE}");
    assert_eq!(load_text(&dir, &text), v1_kept(8));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn settings_written_as_v2() {
    let dir = temp_dir("written-v2");
    let path = dir.join("settings.toml");
    std::fs::write(&path, V1_FILE).unwrap();
    let mut mine = UserSettings::load_from(&path);
    Change::TunerMode(8).apply(&mut mine);
    mine.save_changes(&mut vec![Change::TunerMode(8).into()], &path)
        .unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("version = 2\n"), "{text}");
    assert_eq!(UserSettings::load_from(&path), v1_kept(8));
    let _ = std::fs::remove_dir_all(&dir);
}

/// The two transposed chromatic modes are gone (rule R46).
#[test]
fn settings_transposed_modes_fall_back() {
    let dir = temp_dir("transposed");
    for mode in [11, 12] {
        let text = format!("version = 2\ntuner_mode = {mode}\ncal_dbfs = -20\n");
        let s = load_text(&dir, &text);
        assert_eq!((s.tuner_mode, s.cal_dbfs), (13, -20.0), "{mode}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
