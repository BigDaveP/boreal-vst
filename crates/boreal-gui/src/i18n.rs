//! Interface text in French and English (rule R31). Every string the
//! window shows comes from here: [`tr`] for the translated ones, constants
//! for the few that hardware would show the same in both languages.
//! Parameter names seen by the host stay English and are not here.

use std::path::Path;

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
}

/// Keys of the interface text. Later steps add theirs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Text {
    /// The settings panel's title.
    Settings,
    /// The language row of the settings panel.
    Language,
}

impl Text {
    /// Every key, once.
    pub const ALL: &'static [Text] = &[Text::Settings, Text::Language];
}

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

/// The text for `t` in `lang`. An exhaustive `match`: a key without both
/// translations does not compile.
pub fn tr(t: Text, lang: Lang) -> &'static str {
    use Lang::{En, Fr};
    match (t, lang) {
        (Text::Settings, Fr) => "Réglages",
        (Text::Settings, En) => "Settings",
        (Text::Language, Fr) => "Langue",
        (Text::Language, En) => "Language",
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
