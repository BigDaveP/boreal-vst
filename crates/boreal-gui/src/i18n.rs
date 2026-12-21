//! Interface text in French and English (rule R31). Every string the
//! window shows comes from here: [`tr`] for the translated ones, constants
//! for the few that hardware would show the same in both languages.
//! Parameter names seen by the host stay English and are not here.

use std::path::{Path, PathBuf};

/// Interface language.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Lang {
    Fr,
    En,
}

impl Lang {
    /// The code stored in `settings.toml` and `install.toml`.
    pub fn code(self) -> &'static str {
        match self {
            Lang::Fr => "fr",
            Lang::En => "en",
        }
    }

    /// `"fr"` or `"en"`; any other code is `None`.
    pub fn from_code(code: &str) -> Option<Lang> {
        match code {
            "fr" => Some(Lang::Fr),
            "en" => Some(Lang::En),
            _ => None,
        }
    }

    /// Both languages, in the order the settings panel offers them.
    pub const ALL: [Lang; 2] = [Lang::Fr, Lang::En];

    /// The language's own name, the same whatever the interface language:
    /// a player who cannot read the current one still finds theirs.
    pub fn name(self) -> &'static str {
        match self {
            Lang::Fr => "Français",
            Lang::En => "English",
        }
    }
}

/// Keys of the interface text. Later steps add theirs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Text {
    /// The settings panel's title.
    Settings,
    /// The language, in a single language.
    Language,
    /// The settings panel's rows.
    Calibration,
    ReferenceA,
    VuReference,
    WindowSize,
    /// The calibration wizard.
    Measure,
    PlayHard,
    Apply,
    Cancel,
    NoClearSignal,
    /// Before a save error, which follows it.
    CouldNotSave,
}

impl Text {
    /// Every key, once.
    pub const ALL: &'static [Text] = &[
        Text::Settings,
        Text::Language,
        Text::Calibration,
        Text::ReferenceA,
        Text::VuReference,
        Text::WindowSize,
        Text::Measure,
        Text::PlayHard,
        Text::Apply,
        Text::Cancel,
        Text::NoClearSignal,
        Text::CouldNotSave,
    ];
}

/// The settings panel's language row, in both languages whatever the
/// interface language, so that a player who cannot read it finds it.
pub const LANGUAGE_ROW: &str = "Langue / Language";

/// The steppers' buttons (reference A, 0 VU): a true minus sign.
pub const STEP_DOWN: &str = "\u{2212}";
pub const STEP_UP: &str = "+";

/// What the top bar's display shows until presets exist (rule R32): the
/// name of the initial patch, as hardware shows it, the same in both
/// languages.
pub const VFD_INIT: &str = "INIT";

/// What the display shows for 1.5 s after a PITCH click on the tuner (rule
/// R40): the reference A in whole hertz, `A4 441HZ`, the same in both
/// languages.
pub fn vfd_a4(hz: u32) -> String {
    format!("A4 {hz}HZ")
}

/// A save error: `CouldNotSave` then the system's message.
pub fn could_not_save(error: &str, lang: Lang) -> String {
    format!("{} {error}", tr(Text::CouldNotSave, lang))
}

/// `v` with `decimals` decimals: a true minus sign, and a decimal comma in
/// French. Never `−0`.
fn number(v: f32, decimals: usize, lang: Lang) -> String {
    let text = format!("{v:.decimals$}");
    let text = match text.strip_prefix('-') {
        Some(abs) if abs.bytes().any(|b| b.is_ascii_digit() && b != b'0') => {
            format!("\u{2212}{abs}")
        }
        Some(abs) => abs.to_owned(),
        None => text,
    };
    match lang {
        Lang::Fr => text.replace('.', ","),
        Lang::En => text,
    }
}

/// A level: `−12,0 dBFS` in French, `−12.0 dBFS` in English.
pub fn dbfs(v: f32, decimals: usize, lang: Lang) -> String {
    format!("{} dBFS", number(v, decimals, lang))
}

/// A frequency in whole hertz: `440 Hz`.
pub fn hz(v: u32) -> String {
    format!("{v} Hz")
}

/// A percentage: `125 %` in French (no-break space), `125%` in English.
pub fn percent(p: u32, lang: Lang) -> String {
    match lang {
        Lang::Fr => format!("{p}\u{a0}%"),
        Lang::En => format!("{p}%"),
    }
}

/// The text for `t` in `lang`. An exhaustive `match`: a key without both
/// translations does not compile.
pub fn tr(t: Text, lang: Lang) -> &'static str {
    use Lang::{En, Fr};
    match (t, lang) {
        (Text::Settings, Fr) => "Réglages",
        (Text::Settings, En) => "Settings",
        (Text::Language, Fr) => "Langue",
        (Text::Language, En) => "Language",
        (Text::Calibration, Fr) => "Calibration",
        (Text::Calibration, En) => "Calibration",
        (Text::ReferenceA, Fr) => "La de référence",
        (Text::ReferenceA, En) => "Reference A",
        (Text::VuReference, Fr | En) => "0 VU",
        (Text::WindowSize, Fr) => "Taille de la fenêtre",
        (Text::WindowSize, En) => "Window size",
        (Text::Measure, Fr) => "Mesurer 5 s",
        (Text::Measure, En) => "Measure 5 s",
        (Text::PlayHard, Fr) => "Joue fort pendant 5 secondes",
        (Text::PlayHard, En) => "Play hard for 5 seconds",
        (Text::Apply, Fr) => "Appliquer",
        (Text::Apply, En) => "Apply",
        (Text::Cancel, Fr) => "Annuler",
        (Text::Cancel, En) => "Cancel",
        (Text::NoClearSignal, Fr) => "Aucun signal clair",
        (Text::NoClearSignal, En) => "No clear signal",
        (Text::CouldNotSave, Fr) => "Impossible d'enregistrer :",
        (Text::CouldNotSave, En) => "Could not save:",
    }
}

/// The interface language: the user's choice in the plugin settings;
/// otherwise the one the Windows installer wrote to `install_file`
/// (`language = "fr"` or `"en"`, any other value ignored); otherwise French
/// if the system locale is French; otherwise English.
pub fn resolve_lang(user: Option<Lang>, install_file: &Path, system_locale: Option<&str>) -> Lang {
    user.or_else(|| installer_lang(install_file))
        .or_else(|| system_locale.and_then(locale_lang))
        .unwrap_or(Lang::En)
}

/// The language when the settings have none: the installer's, otherwise
/// the system's (rule R31).
pub fn default_lang() -> Lang {
    let locale = sys_locale::get_locale();
    resolve_lang(None, &install_file(), locale.as_deref())
}

/// Where the Windows installer writes its choice:
/// `C:\ProgramData\Boreal\install.toml`. Elsewhere, no file.
fn install_file() -> PathBuf {
    #[cfg(windows)]
    if let Some(dir) = std::env::var_os("ProgramData") {
        return PathBuf::from(dir).join("Boreal").join("install.toml");
    }
    PathBuf::new()
}

/// The language written by the installer, if the file holds a known one.
fn installer_lang(path: &Path) -> Option<Lang> {
    #[derive(serde::Deserialize)]
    struct Install {
        language: Option<String>,
    }
    let text = std::fs::read_to_string(path).ok()?;
    let install: Install = toml::from_str(&text).ok()?;
    Lang::from_code(install.language?.trim())
}

/// French for any locale whose language subtag is `fr` (`fr`, `fr-CA`,
/// `fr_BE`…); nothing otherwise.
fn locale_lang(locale: &str) -> Option<Lang> {
    let language = locale.split(['-', '_', '.', '@']).next()?;
    language.eq_ignore_ascii_case("fr").then_some(Lang::Fr)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_in_each_language() {
        assert_eq!(dbfs(-9.5, 1, Lang::Fr), "\u{2212}9,5 dBFS");
        assert_eq!(dbfs(-9.5, 1, Lang::En), "\u{2212}9.5 dBFS");
        assert_eq!(dbfs(-18.0, 0, Lang::Fr), "\u{2212}18 dBFS");
        // Never a minus zero.
        assert_eq!(dbfs(-0.04, 1, Lang::Fr), "0,0 dBFS");
        assert_eq!(dbfs(-0.0, 0, Lang::En), "0 dBFS");
        assert_eq!(dbfs(0.0, 1, Lang::En), "0.0 dBFS");
        assert_eq!(hz(441), "441 Hz");
        assert_eq!(percent(75, Lang::Fr), "75\u{a0}%");
        assert_eq!(percent(150, Lang::En), "150%");
        assert_eq!(
            could_not_save("denied", Lang::Fr),
            "Impossible d'enregistrer : denied"
        );
        assert_eq!(could_not_save("denied", Lang::En), "Could not save: denied");
    }
}
