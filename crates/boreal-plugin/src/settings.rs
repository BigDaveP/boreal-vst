//! Global user settings (input calibration), stored outside presets in
//! `<config dir>/Boreal/settings.toml` (`%APPDATA%\Boreal\settings.toml`
//! on Windows). They describe the machine, not the sound: a preset never
//! overwrites them (spec §5.1).

use boreal_dsp::calibration::{CAL_RANGE_DBFS, REFERENCE_PEAK_DBFS};
use serde::{Deserialize, Serialize};
use std::io;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UserSettings {
    /// The sound card's level for a hard pick, dBFS (-40..0).
    pub cal_dbfs: f32,
}

impl Default for UserSettings {
    fn default() -> Self {
        Self {
            cal_dbfs: REFERENCE_PEAK_DBFS,
        }
    }
}

impl UserSettings {
    /// Reads `path`. Never panics: a missing or unreadable file gives the
    /// defaults, an out-of-range value is brought into range.
    pub fn load_from(path: &Path) -> UserSettings {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|text| toml::from_str::<UserSettings>(&text).ok())
            .map(UserSettings::sanitized)
            .unwrap_or_default()
    }

    fn sanitized(self) -> UserSettings {
        let cal_dbfs = if self.cal_dbfs.is_finite() {
            self.cal_dbfs.clamp(CAL_RANGE_DBFS.0, CAL_RANGE_DBFS.1)
        } else {
            REFERENCE_PEAK_DBFS
        };
        UserSettings { cal_dbfs }
    }

    /// Writes the settings to `path`. The folder must exist.
    pub fn save_to(&self, path: &Path) -> io::Result<()> {
        let text = toml::to_string(self).map_err(io::Error::other)?;
        std::fs::write(path, text)
    }

    /// `<config dir>/Boreal/settings.toml`.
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A fresh, empty folder under the system temp dir.
    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "boreal-settings-test-{}-{name}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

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

        // Round trip, exact.
        let path = dir.join("settings.toml");
        for v in [-12.0, -27.5, -33.3, 0.0, -40.0, -17.123_457] {
            let s = UserSettings { cal_dbfs: v };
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
}
