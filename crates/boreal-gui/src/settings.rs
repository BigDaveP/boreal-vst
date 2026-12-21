//! Global user settings, stored outside presets in
//! `<config dir>/Boreal/settings.toml` (`%APPDATA%\Boreal\settings.toml`
//! on Windows). They describe the machine and the player, not the sound: a
//! preset never overwrites them (spec §5.1).

use crate::i18n::Lang;
use crate::tuner_logic::{Meter, TunerMode, TunerOutput};
use boreal_dsp::calibration::{CAL_RANGE_DBFS, REFERENCE_PEAK_DBFS};
use boreal_dsp::tuner::A4_RANGE_HZ;
use serde::{Deserialize, Serialize};
use std::ffi::OsString;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// Default reference A, Hz.
pub const A4_DEFAULT_HZ: f32 = 440.0;
/// Level read as 0 VU on the meters, dBFS: default and range.
pub const VU_REF_DEFAULT_DBFS: f32 = -18.0;
pub const VU_REF_RANGE_DBFS: (f32, f32) = (-24.0, -6.0);

/// The 0 VU level one step (1 dB) down or up from `v`: rounded to a whole
/// dB, kept in range; the default if `v` is not a number.
pub fn step_vu_ref(v: f32, up: bool) -> f32 {
    let v = if v.is_finite() {
        v.round()
    } else {
        VU_REF_DEFAULT_DBFS
    };
    let step = if up { 1.0 } else { -1.0 };
    (v + step).clamp(VU_REF_RANGE_DBFS.0, VU_REF_RANGE_DBFS.1)
}

/// Window size steps (spec §6.4).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum UiScale {
    P75,
    #[default]
    P100,
    P125,
    P150,
}

impl UiScale {
    pub const ALL: [UiScale; 4] = [UiScale::P75, UiScale::P100, UiScale::P125, UiScale::P150];

    /// Zoom applied to the 1200 × 870 window.
    pub fn factor(self) -> f32 {
        match self {
            UiScale::P75 => 0.75,
            UiScale::P100 => 1.0,
            UiScale::P125 => 1.25,
            UiScale::P150 => 1.5,
        }
    }

    /// The step as a percentage, as stored in the file.
    pub fn percent(self) -> u32 {
        match self {
            UiScale::P75 => 75,
            UiScale::P100 => 100,
            UiScale::P125 => 125,
            UiScale::P150 => 150,
        }
    }

    /// One of the four percentages; anything else is `None`.
    pub fn from_percent(percent: i64) -> Option<UiScale> {
        UiScale::ALL
            .into_iter()
            .find(|s| i64::from(s.percent()) == percent)
    }
}

/// Which of the card's two inputs the guitar is on (rule R43). A mono
/// input is always its one channel, whatever this says.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum InputChannel {
    #[default]
    Left,
    Right,
    /// Both, (L + R)/2.
    Sum,
}

impl InputChannel {
    pub const ALL: [InputChannel; 3] = [InputChannel::Left, InputChannel::Right, InputChannel::Sum];

    /// The name stored in `settings.toml`.
    pub fn code(self) -> &'static str {
        match self {
            InputChannel::Left => "left",
            InputChannel::Right => "right",
            InputChannel::Sum => "sum",
        }
    }

    /// `"left"`, `"right"` or `"sum"`; anything else is `None`.
    pub fn from_code(code: &str) -> Option<InputChannel> {
        InputChannel::ALL.into_iter().find(|c| c.code() == code)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UserSettings {
    /// The sound card's level for a hard pick, dBFS (-40..0).
    pub cal_dbfs: f32,
    /// Reference A for the tuner, Hz (432..446).
    pub a4_hz: f32,
    /// Level read as 0 VU, dBFS (-24..-6).
    pub vu_ref_dbfs: f32,
    pub ui_scale: UiScale,
    /// The language chosen in the plugin; `None` defers to the installer's
    /// choice, then to the system (see [`crate::i18n::resolve_lang`]).
    pub language: Option<Lang>,
    /// The TN-1's mode, an index in [`TunerMode::ALL`] (0..=13; rule R41).
    pub tuner_mode: u8,
    /// The TN-1's LED display.
    pub tuner_meter: Meter,
    /// The TN-1's jack the board's cable leaves from (rule R42).
    pub tuner_output: TunerOutput,
    /// The card's input the guitar is on.
    pub input_channel: InputChannel,
}

impl Default for UserSettings {
    fn default() -> Self {
        Self {
            cal_dbfs: REFERENCE_PEAK_DBFS,
            a4_hz: A4_DEFAULT_HZ,
            vu_ref_dbfs: VU_REF_DEFAULT_DBFS,
            ui_scale: UiScale::P100,
            language: None,
            tuner_mode: TunerMode::DEFAULT_INDEX,
            tuner_meter: Meter::Cent,
            tuner_output: TunerOutput::Output,
            input_channel: InputChannel::Left,
        }
    }
}

/// The file's layout. A value of the wrong type rejects the whole file; an
/// unknown language, scale, tuner mode, tuner display, tuner output or input
/// channel only resets that entry.
#[derive(Serialize, Deserialize)]
#[serde(default)]
struct File {
    cal_dbfs: f32,
    a4_hz: f32,
    vu_ref_dbfs: f32,
    ui_scale: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    language: Option<String>,
    tuner_mode: i64,
    tuner_meter: String,
    tuner_output: String,
    input_channel: String,
}

impl Default for File {
    fn default() -> Self {
        File::from(&UserSettings::default())
    }
}

impl From<&UserSettings> for File {
    fn from(s: &UserSettings) -> Self {
        File {
            cal_dbfs: s.cal_dbfs,
            a4_hz: s.a4_hz,
            vu_ref_dbfs: s.vu_ref_dbfs,
            ui_scale: i64::from(s.ui_scale.percent()),
            language: s.language.map(|l| l.code().to_owned()),
            tuner_mode: i64::from(s.tuner_mode),
            tuner_meter: s.tuner_meter.code().to_owned(),
            tuner_output: s.tuner_output.code().to_owned(),
            input_channel: s.input_channel.code().to_owned(),
        }
    }
}

/// `v` within `range`, or `default` if it is not finite.
fn bounded(v: f32, (min, max): (f32, f32), default: f32) -> f32 {
    if v.is_finite() {
        v.clamp(min, max)
    } else {
        default
    }
}

impl From<File> for UserSettings {
    /// Brings every value into range.
    fn from(f: File) -> Self {
        UserSettings {
            cal_dbfs: bounded(f.cal_dbfs, CAL_RANGE_DBFS, REFERENCE_PEAK_DBFS),
            a4_hz: bounded(f.a4_hz, A4_RANGE_HZ, A4_DEFAULT_HZ),
            vu_ref_dbfs: bounded(f.vu_ref_dbfs, VU_REF_RANGE_DBFS, VU_REF_DEFAULT_DBFS),
            ui_scale: UiScale::from_percent(f.ui_scale).unwrap_or_default(),
            language: f.language.as_deref().and_then(Lang::from_code),
            tuner_mode: u8::try_from(f.tuner_mode)
                .ok()
                .filter(|&i| TunerMode::from_index(i).is_some())
                .unwrap_or(TunerMode::DEFAULT_INDEX),
            tuner_meter: Meter::from_code(&f.tuner_meter).unwrap_or_default(),
            tuner_output: TunerOutput::from_code(&f.tuner_output).unwrap_or_default(),
            input_channel: InputChannel::from_code(&f.input_channel).unwrap_or_default(),
        }
    }
}

impl UserSettings {
    /// Reads `path`. Never panics: a missing or unreadable file gives the
    /// defaults, an out-of-range value is brought into range.
    pub fn load_from(path: &Path) -> UserSettings {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|text| Self::load_from_str(&text))
            .unwrap_or_default()
    }

    /// Parses the text of a settings file; `None` if it is not valid.
    pub fn load_from_str(text: &str) -> Option<UserSettings> {
        toml::from_str::<File>(text).ok().map(UserSettings::from)
    }

    /// Writes the settings to `path` atomically: the text goes to
    /// `<path>.tmp`, is flushed to disk, then replaces `path` in one rename,
    /// so a reader sees the old file or the new one, never half of one. The
    /// folder must exist. On failure the temporary file is removed.
    pub fn save_to(&self, path: &Path) -> io::Result<()> {
        let text = toml::to_string(&File::from(self)).map_err(io::Error::other)?;
        let tmp = temp_path(path);
        let result = write_synced(&tmp, text.as_bytes()).and_then(|()| replace_file(&tmp, path));
        if result.is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
        result
    }

    /// `<config dir>/Boreal/settings.toml` (`%APPDATA%\Boreal\settings.toml`
    /// on Windows).
    pub fn default_path() -> Option<PathBuf> {
        dirs::config_dir().map(|d| d.join("Boreal").join("settings.toml"))
    }

    /// Loads from [`default_path`](Self::default_path), or the defaults.
    pub fn load() -> UserSettings {
        Self::default_path()
            .map(|p| Self::load_from(&p))
            .unwrap_or_default()
    }
}

/// `settings.toml` → `settings.toml.tmp`, in the same folder (a rename
/// only replaces atomically within one file system).
fn temp_path(path: &Path) -> PathBuf {
    let mut name: OsString = path.as_os_str().to_owned();
    name.push(".tmp");
    PathBuf::from(name)
}

/// How many times a refused replace is tried, and the pause between tries (about 200 ms at most).
const REPLACE_TRIES: u32 = 100;
const REPLACE_PAUSE: std::time::Duration = std::time::Duration::from_millis(2);

/// `rename`, tried again a few times when it is refused with `PermissionDenied`:
/// on Windows a reader (an antivirus scan, the search indexer, our own reader)
/// holding the destination open makes the replace fail for a moment.
fn replace_file(from: &Path, to: &Path) -> io::Result<()> {
    let mut tries = 1;
    loop {
        match std::fs::rename(from, to) {
            Err(e) if e.kind() == io::ErrorKind::PermissionDenied && tries < REPLACE_TRIES => {
                tries += 1;
                std::thread::sleep(REPLACE_PAUSE);
            }
            other => return other,
        }
    }
}

fn write_synced(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = std::fs::File::create(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}
