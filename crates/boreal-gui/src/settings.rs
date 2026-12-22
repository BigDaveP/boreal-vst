//! Global user settings, stored outside presets in
//! `<config dir>/Boreal/settings.toml` (`%APPDATA%\Boreal\settings.toml`
//! on Windows). They describe the machine and the player, not the sound: a
//! preset never overwrites them (spec §5.1).
//!
//! Every instance of the plugin, in every host, shares the file. A save
//! writes the settings its player changed over what the file holds by then
//! ([`UserSettings::save_changes`]); an editor that opens reads the file
//! again ([`UserSettings::reload`]). A change whose save failed gives way to
//! what another instance saved since ([`Unsaved`]).

use crate::WINDOW_SIZE;
use crate::i18n::Lang;
use crate::tuner_logic::{Meter, TunerMode, TunerOutput};
use boreal_dsp::calibration::{CAL_RANGE_DBFS, REFERENCE_PEAK_DBFS};
use boreal_dsp::tuner::A4_RANGE_HZ;
use serde::{Deserialize, Serialize};
use std::ffi::OsString;
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

/// The layout of the file written here. Older ones (no `version`: 1) kept a
/// tuner mode the player may never have chosen (rule R47).
const FILE_VERSION: i64 = 2;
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

/// Room for the host's title bar, and what it puts above the plugin,
/// logical pixels.
const HOST_TITLE_BAR: f32 = 80.0;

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

    /// The scale of a window that opens before its player has chosen one, on
    /// a screen whose `work_area` (without the taskbar) is this wide and
    /// high, logical pixels: 100 %, or 75 % if that would not fit under the
    /// host's title bar. 100 % if the screen is not known.
    pub fn for_screen(work_area: Option<(f32, f32)>) -> UiScale {
        let (needs_w, needs_h) = (WINDOW_SIZE.0 as f32, WINDOW_SIZE.1 as f32 + HOST_TITLE_BAR);
        match work_area {
            Some((w, h)) if w > 0.0 && h > 0.0 && (w < needs_w || h < needs_h) => UiScale::P75,
            _ => UiScale::P100,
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
    /// The window scale chosen in the plugin; `None` leaves it to the screen
    /// ([`UiScale::for_screen`]).
    pub ui_scale: Option<UiScale>,
    /// The language chosen in the plugin; `None` defers to the installer's
    /// choice, then to the system (see [`crate::i18n::resolve_lang`]).
    pub language: Option<Lang>,
    /// The TN-1's mode, an index in [`TunerMode::ALL`] that
    /// [`TunerMode::from_index`] accepts (rules R41 and R46).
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
            ui_scale: None,
            language: None,
            tuner_mode: TunerMode::DEFAULT_INDEX,
            tuner_meter: Meter::Cent,
            tuner_output: TunerOutput::Output,
            input_channel: InputChannel::Left,
        }
    }
}

/// One setting the player changed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Change {
    Calibration(f32),
    A4(f32),
    VuRef(f32),
    Scale(UiScale),
    Language(Lang),
    TunerMode(u8),
    TunerMeter(Meter),
    TunerOutput(TunerOutput),
    InputChannel(InputChannel),
}

impl Change {
    pub fn apply(self, s: &mut UserSettings) {
        match self {
            Change::Calibration(v) => s.cal_dbfs = v,
            Change::A4(v) => s.a4_hz = v,
            Change::VuRef(v) => s.vu_ref_dbfs = v,
            Change::Scale(v) => s.ui_scale = Some(v),
            Change::Language(v) => s.language = Some(v),
            Change::TunerMode(v) => s.tuner_mode = v,
            Change::TunerMeter(v) => s.tuner_meter = v,
            Change::TunerOutput(v) => s.tuner_output = v,
            Change::InputChannel(v) => s.input_channel = v,
        }
    }

    /// Gives `to` the value `from` has for the setting this changes.
    fn copy(self, from: &UserSettings, to: &mut UserSettings) {
        match self {
            Change::Calibration(_) => to.cal_dbfs = from.cal_dbfs,
            Change::A4(_) => to.a4_hz = from.a4_hz,
            Change::VuRef(_) => to.vu_ref_dbfs = from.vu_ref_dbfs,
            Change::Scale(_) => to.ui_scale = from.ui_scale,
            Change::Language(_) => to.language = from.language,
            Change::TunerMode(_) => to.tuner_mode = from.tuner_mode,
            Change::TunerMeter(_) => to.tuner_meter = from.tuner_meter,
            Change::TunerOutput(_) => to.tuner_output = from.tuner_output,
            Change::InputChannel(_) => to.input_channel = from.input_channel,
        }
    }
}

/// A change that no save has written yet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Unsaved {
    pub change: Change,
    /// What the file held when it was first read since the change (the
    /// defaults if there was none); `None` as long as it has not been. If it
    /// holds another value for the setting later, that value is newer.
    held: Option<UserSettings>,
}

impl From<Change> for Unsaved {
    fn from(change: Change) -> Self {
        Unsaved { change, held: None }
    }
}

/// The file's layout. A value of the wrong type rejects the whole file; an
/// unknown language, scale, tuner mode, tuner display, tuner output or input
/// channel only counts as an entry that is not there.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct File {
    version: Option<i64>,
    cal_dbfs: Option<f32>,
    a4_hz: Option<f32>,
    vu_ref_dbfs: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    ui_scale: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    language: Option<String>,
    tuner_mode: Option<i64>,
    tuner_meter: Option<String>,
    tuner_output: Option<String>,
    input_channel: Option<String>,
}

impl From<&UserSettings> for File {
    fn from(s: &UserSettings) -> Self {
        File {
            version: Some(FILE_VERSION),
            cal_dbfs: Some(s.cal_dbfs),
            a4_hz: Some(s.a4_hz),
            vu_ref_dbfs: Some(s.vu_ref_dbfs),
            ui_scale: s.ui_scale.map(|scale| i64::from(scale.percent())),
            language: s.language.map(|l| l.code().to_owned()),
            tuner_mode: Some(i64::from(s.tuner_mode)),
            tuner_meter: Some(s.tuner_meter.code().to_owned()),
            tuner_output: Some(s.tuner_output.code().to_owned()),
            input_channel: Some(s.input_channel.code().to_owned()),
        }
    }
}

/// `v` within `range`, or `base` if there is none or it is not finite.
fn bounded(v: Option<f32>, (min, max): (f32, f32), base: f32) -> f32 {
    v.filter(|v| v.is_finite())
        .map_or(base, |v| v.clamp(min, max))
}

impl File {
    /// Its values, brought into range; those of `base` where it has none. A
    /// tuner mode from before [`FILE_VERSION`] counts as the default one
    /// (rule R47).
    fn over(&self, base: &UserSettings) -> UserSettings {
        let old = self.version.is_none_or(|v| v < FILE_VERSION);
        UserSettings {
            cal_dbfs: bounded(self.cal_dbfs, CAL_RANGE_DBFS, base.cal_dbfs),
            a4_hz: bounded(self.a4_hz, A4_RANGE_HZ, base.a4_hz),
            vu_ref_dbfs: bounded(self.vu_ref_dbfs, VU_REF_RANGE_DBFS, base.vu_ref_dbfs),
            ui_scale: self
                .ui_scale
                .and_then(UiScale::from_percent)
                .or(base.ui_scale),
            language: self
                .language
                .as_deref()
                .and_then(Lang::from_code)
                .or(base.language),
            tuner_mode: self
                .tuner_mode
                .map(|i| {
                    if old {
                        i64::from(TunerMode::DEFAULT_INDEX)
                    } else {
                        i
                    }
                })
                .and_then(|i| u8::try_from(i).ok())
                .filter(|&i| TunerMode::from_index(i).is_some())
                .unwrap_or(base.tuner_mode),
            tuner_meter: self
                .tuner_meter
                .as_deref()
                .and_then(Meter::from_code)
                .unwrap_or(base.tuner_meter),
            tuner_output: self
                .tuner_output
                .as_deref()
                .and_then(TunerOutput::from_code)
                .unwrap_or(base.tuner_output),
            input_channel: self
                .input_channel
                .as_deref()
                .and_then(InputChannel::from_code)
                .unwrap_or(base.input_channel),
        }
    }

    /// Reads `path`. `None`: there is no file, or it is not a settings file.
    /// An error: it could not be read, so what it holds is not known.
    fn read(path: &Path) -> io::Result<Option<File>> {
        match retry(READ_TRIES, path, || std::fs::read_to_string(path)) {
            Ok(text) => Ok(toml::from_str(&text).ok()),
            Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::InvalidData) => Ok(None),
            Err(e) => Err(e),
        }
    }
}

impl UserSettings {
    /// Reads `path`. Never panics: a missing or unreadable file gives the
    /// defaults, an out-of-range value is brought into range.
    pub fn load_from(path: &Path) -> UserSettings {
        Self::default().reload_from(path)
    }

    /// Reads the file again, as [`reload_from`](Self::reload_from), but for
    /// the `unsaved` changes: they stay in force, except those the file has
    /// a newer value for, which are dropped.
    pub fn reload(&mut self, unsaved: &mut Vec<Unsaved>, path: &Path) {
        let _one = one_at_a_time();
        if let Ok(file) = File::read(path) {
            self.drop_outdated(file.as_ref(), unsaved);
            if let Some(file) = file {
                *self = file.over(self);
            }
        }
        for u in unsaved {
            u.change.apply(self);
        }
    }

    /// Drops the `unsaved` changes that `file` has a newer value for, which
    /// these settings take. Without a file, or with a damaged one, there is
    /// none.
    fn drop_outdated(&mut self, file: Option<&File>, unsaved: &mut Vec<Unsaved>) {
        let holds = file.map_or_else(Self::default, |file| file.over(&Self::default()));
        unsaved.retain_mut(|u| {
            let held = *u.held.get_or_insert(holds);
            let mut now = held;
            u.change.copy(&holds, &mut now);
            let newer = file.is_some() && now != held;
            if newer {
                u.change.copy(&holds, self);
            }
            !newer
        });
    }

    /// These settings with what the file at `path` holds by now: another
    /// instance of the plugin may have written it. What the file does not
    /// hold, all of it if the file is missing, damaged or unreadable, stays.
    pub fn reload_from(&self, path: &Path) -> UserSettings {
        let _one = one_at_a_time();
        match File::read(path) {
            Ok(Some(file)) => file.over(self),
            _ => *self,
        }
    }

    /// Parses the text of a settings file; `None` if it is not valid.
    pub fn load_from_str(text: &str) -> Option<UserSettings> {
        let file = toml::from_str::<File>(text).ok()?;
        Some(file.over(&Self::default()))
    }

    /// Writes the `unsaved` changes, and them only, over what the file holds
    /// by now; those it has a newer value for are dropped instead, and these
    /// settings take that value. These settings, which have the changes, are
    /// what is written when there is no file or it is damaged, and stand for
    /// what it lacks. A file that is there and cannot be read is left alone:
    /// an error. After an error, pass `unsaved` again to retry.
    pub fn save_changes(&mut self, unsaved: &mut Vec<Unsaved>, path: &Path) -> io::Result<()> {
        let _one = one_at_a_time();
        let file = File::read(path)?;
        self.drop_outdated(file.as_ref(), unsaved);
        let mut settings = file.map_or(*self, |file| file.over(self));
        for u in &*unsaved {
            u.change.apply(&mut settings);
        }
        settings.save_to(path)?;
        unsaved.clear();
        Ok(())
    }

    /// Writes all the settings to `path` atomically: the text goes to a
    /// temporary file beside it, is flushed to disk, then replaces `path` in one rename,
    /// so a reader sees the old file or the new one, never half of one. The
    /// folder must exist. On failure the temporary file is removed.
    pub fn save_to(&self, path: &Path) -> io::Result<()> {
        let text = toml::to_string(&File::from(self)).map_err(io::Error::other)?;
        write_atomically(path, text.as_bytes())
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

/// `bytes` to `path`, as [`UserSettings::save_to`] says.
pub(crate) fn write_atomically(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let tmp = temp_path(path);
    let result = write_synced(&tmp, bytes).and_then(|()| replace_file(&tmp, path));
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

/// Reading the file, changing it and writing it back is one step for the
/// instances of this process.
static SAVING: Mutex<()> = Mutex::new(());

pub(crate) fn one_at_a_time() -> MutexGuard<'static, ()> {
    SAVING.lock().unwrap_or_else(|e| e.into_inner())
}

/// `settings.toml` → `settings.toml.<id>.tmp`, in the same folder (a rename
/// only replaces atomically within one file system). Another process, or the
/// plugin's other format in this one, which has a [`SAVING`] of its own,
/// writes to another name.
pub(crate) fn temp_path(path: &Path) -> PathBuf {
    let mut name: OsString = path.as_os_str().to_owned();
    let module = &raw const SAVING as usize;
    name.push(format!(".{:x}-{module:x}.tmp", std::process::id()));
    PathBuf::from(name)
}

/// How many times a refused replace is tried, and the pause between tries
/// (about 200 ms at most).
const REPLACE_TRIES: u32 = 100;
const REPLACE_PAUSE: Duration = Duration::from_millis(2);
/// The same for a refused read (about 20 ms at most).
const READ_TRIES: u32 = 10;

/// `rename`, tried again a few times when it is refused: on Windows a reader
/// (an antivirus scan, the search indexer, our own reader) holding the
/// destination open makes the replace fail for a moment.
fn replace_file(from: &Path, to: &Path) -> io::Result<()> {
    retry(REPLACE_TRIES, to, || std::fs::rename(from, to))
}

/// Runs `op`, on the file `path`, up to `tries` times, as long as it is
/// refused for what may be a moment. A file that is read-only, or a folder
/// in its place, stays refused: no waiting then, the interface's thread is
/// the one that waits. (A folder that cannot be written in refuses the
/// temporary file, which is not tried again.)
fn retry<T>(tries: u32, path: &Path, mut op: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    let mut tried = 1;
    loop {
        match op() {
            Err(e) if in_use(&e) && tried < tries && !refused_for_good(path) => {
                tried += 1;
                std::thread::sleep(REPLACE_PAUSE);
            }
            other => return other,
        }
    }
}

/// Another program may have the file open.
fn in_use(e: &io::Error) -> bool {
    const ERROR_SHARING_VIOLATION: i32 = 32;
    e.kind() == ErrorKind::PermissionDenied
        || cfg!(windows) && e.raw_os_error() == Some(ERROR_SHARING_VIOLATION)
}

fn refused_for_good(path: &Path) -> bool {
    std::fs::metadata(path).is_ok_and(|m| m.is_dir() || m.permissions().readonly())
}

fn write_synced(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = std::fs::File::create(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How many times an operation always refused on `path` is tried.
    fn tries(path: &Path) -> u32 {
        let mut n = 0;
        let refused = retry::<()>(5, path, || {
            n += 1;
            Err(ErrorKind::PermissionDenied.into())
        });
        assert_eq!(refused.unwrap_err().kind(), ErrorKind::PermissionDenied);
        n
    }

    /// A refusal that will not go away (a read-only file, a folder where the
    /// file goes) is final; one that may only last a moment is not.
    #[test]
    fn only_a_passing_refusal_is_tried_again() {
        let dir = std::env::temp_dir().join(format!("boreal-gui-retry-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.toml");
        assert_eq!(tries(&path), 5, "no file");
        std::fs::write(&path, "").unwrap();
        assert_eq!(tries(&path), 5, "a file in use");

        let writable = std::fs::metadata(&path).unwrap().permissions();
        let mut read_only = writable.clone();
        read_only.set_readonly(true);
        std::fs::set_permissions(&path, read_only).unwrap();
        assert_eq!(tries(&path), 1, "a read-only file");
        std::fs::set_permissions(&path, writable).unwrap();
        assert_eq!(tries(&dir), 1, "a folder");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
