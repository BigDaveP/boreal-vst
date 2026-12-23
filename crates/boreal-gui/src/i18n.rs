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
    /// The settings panel's calibration: its title, its ladder and mark,
    /// and what its display shows.
    Calibration,
    LiveInput,
    Calibrated,
    CalibratedPeak,
    MeasuredPeak,
    /// The settings panel's rows.
    GuitarInput,
    InputLeft,
    InputRight,
    InputSum,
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
    /// The board and its browser.
    AddPedal,
    InLoop,
    AfterMic,
    AllPedals,
    Favorites,
    SearchPedal,
    SortBite,
    SortCategory,
    SortName,
    With,
    Without,
    KeepPedal,
    RemovePedal,
    PickPedal,
    NoFavorite,
    NoMatch,
    Close,
    Results,
    /// L'atelier on the board and in the browser.
    Workshop,
    MyPedals,
    OpenInWorkshop,
    BoardFull,
    NothingMade,
}

impl Text {
    /// Every key, once.
    pub const ALL: &'static [Text] = &[
        Text::Settings,
        Text::Language,
        Text::Calibration,
        Text::LiveInput,
        Text::Calibrated,
        Text::CalibratedPeak,
        Text::MeasuredPeak,
        Text::GuitarInput,
        Text::InputLeft,
        Text::InputRight,
        Text::InputSum,
        Text::ReferenceA,
        Text::VuReference,
        Text::WindowSize,
        Text::Measure,
        Text::PlayHard,
        Text::Apply,
        Text::Cancel,
        Text::NoClearSignal,
        Text::CouldNotSave,
        Text::AddPedal,
        Text::InLoop,
        Text::AfterMic,
        Text::AllPedals,
        Text::Favorites,
        Text::SearchPedal,
        Text::SortBite,
        Text::SortCategory,
        Text::SortName,
        Text::With,
        Text::Without,
        Text::KeepPedal,
        Text::RemovePedal,
        Text::PickPedal,
        Text::NoFavorite,
        Text::NoMatch,
        Text::Close,
        Text::Results,
        Text::Workshop,
        Text::MyPedals,
        Text::OpenInWorkshop,
        Text::BoardFull,
        Text::NothingMade,
    ];
}

/// The settings panel's language row, in both languages whatever the
/// interface language, so that a player who cannot read it finds it.
pub const LANGUAGE_ROW: &str = "Langue / Language";

/// The steppers' buttons (reference A, 0 VU), as assistive technology names
/// them after their row: a true minus sign.
pub const STEP_DOWN: &str = "\u{2212}";
pub const STEP_UP: &str = "+";

/// The units beside the steppers' displays.
pub const HERTZ: &str = "Hz";
pub const DBFS: &str = "dBFS";

/// What the live tuner shows without a note, the same in both languages.
pub const VFD_NO_NOTE: &str = "--";

/// What the display shows for 1.5 s after a PITCH click on the tuner (rule
/// R40): the reference A in whole hertz, `A4 441HZ`, the same in both
/// languages.
pub fn vfd_a4(hz: u32) -> String {
    format!("A4 {hz}HZ")
}

/// A number on a display, which has a plain hyphen for its minus sign and
/// a dot in every language: `-12.0`. Never `-0`.
pub fn vfd_number(v: f32, decimals: usize) -> String {
    number(v, decimals, Lang::En).replace('\u{2212}', "-")
}

/// A level of the ladder's scale: `−12`.
pub fn scale_mark(db: i8) -> String {
    number(f32::from(db), 0, Lang::En)
}

/// The measure's button while it runs: the whole seconds left.
pub fn seconds_left(s: u32, lang: Lang) -> String {
    match lang {
        Lang::Fr => format!("Encore {s} s"),
        Lang::En => format!("{s} s left"),
    }
}

/// What the host set, and Boréal's latency:
/// `48 kHz · bloc 64 (1,3 ms) · latence Boréal 0,4 ms`.
pub fn host_line(sample_rate: f32, block: u32, latency: u32, lang: Lang) -> String {
    let ms = |samples: u32| number(samples as f32 * 1000.0 / sample_rate, 1, lang);
    // To 10 Hz, without trailing zeros: 48, 44.1, 22.05.
    let khz = (f64::from(sample_rate) / 10.0).round() / 100.0;
    let (block_ms, latency_ms) = (ms(block), ms(latency));
    match lang {
        Lang::Fr => {
            let khz = khz.to_string().replace('.', ",");
            format!("{khz} kHz · bloc {block} ({block_ms} ms) · latence Boréal {latency_ms} ms")
        }
        Lang::En => {
            format!("{khz} kHz · block {block} ({block_ms} ms) · Boréal latency {latency_ms} ms")
        }
    }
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
    format!("{} {DBFS}", number(v, decimals, lang))
}

/// A frequency in whole hertz: `440 Hz`.
pub fn hz(v: u32) -> String {
    format!("{v} {HERTZ}")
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
        (Text::AddPedal, Fr) => "Ajouter une pédale",
        (Text::AddPedal, En) => "Add a pedal",
        (Text::InLoop, Fr) => "Boucle de l’ampli",
        (Text::InLoop, En) => "Amp’s loop",
        (Text::AfterMic, Fr) => "Après le micro",
        (Text::AfterMic, En) => "After the mic",
        (Text::AllPedals, Fr) => "Toutes",
        (Text::AllPedals, En) => "All",
        (Text::Favorites, Fr) => "Favorites",
        (Text::Favorites, En) => "Favorites",
        (Text::SearchPedal, Fr) => "Chercher une pédale",
        (Text::SearchPedal, En) => "Search pedals",
        (Text::SortBite, Fr) => "Du doux au féroce",
        (Text::SortBite, En) => "Gentle to fierce",
        (Text::SortCategory, Fr) => "Par catégorie",
        (Text::SortCategory, En) => "By category",
        (Text::SortName, Fr) => "Par nom",
        (Text::SortName, En) => "By name",
        (Text::With, Fr) => "Avec",
        (Text::With, En) => "With",
        (Text::Without, Fr) => "Sans",
        (Text::Without, En) => "Without",
        (Text::KeepPedal, Fr) => "Garder sur le pédalier",
        (Text::KeepPedal, En) => "Keep on the board",
        (Text::RemovePedal, Fr) => "Retirer du pédalier",
        (Text::RemovePedal, En) => "Take off the board",
        (Text::PickPedal, Fr) => "Choisis une pédale pour l’entendre dans ta chaîne.",
        (Text::PickPedal, En) => "Pick a pedal to hear it in your chain.",
        (Text::NoFavorite, Fr) => "Touche l’étoile d’une pédale pour la retrouver ici.",
        (Text::NoFavorite, En) => "Star a pedal to find it here.",
        (Text::NoMatch, Fr) => "Aucune pédale ne correspond.",
        (Text::NoMatch, En) => "No pedal matches.",
        (Text::Close, Fr) => "Fermer",
        (Text::Close, En) => "Close",
        (Text::Results, Fr) => "Résultats",
        (Text::Results, En) => "Results",
        (Text::Workshop, Fr | En) => "L’atelier",
        (Text::MyPedals, Fr) => "Mes pédales",
        (Text::MyPedals, En) => "My pedals",
        (Text::OpenInWorkshop, Fr) => "Ouvrir dans L’atelier",
        (Text::OpenInWorkshop, En) => "Open in L’atelier",
        (Text::BoardFull, Fr) => {
            "Huit pédales de L’atelier jouent déjà. Retires-en une pour entendre celle-ci."
        }
        (Text::BoardFull, En) => {
            "Eight pedals from L’atelier already play. Take one off to hear this one."
        }
        (Text::NothingMade, Fr) => "Les pédales que tu fais dans L’atelier arrivent ici.",
        (Text::NothingMade, En) => "The pedals you make in L’atelier come here.",
        (Text::Settings, Fr) => "Réglages",
        (Text::Settings, En) => "Settings",
        (Text::Language, Fr) => "Langue",
        (Text::Language, En) => "Language",
        (Text::Calibration, Fr) => "Calibration de l’entrée",
        (Text::Calibration, En) => "Input calibration",
        (Text::LiveInput, Fr) => "Entrée en direct",
        (Text::LiveInput, En) => "Live input",
        (Text::Calibrated, Fr) => "calibrée",
        (Text::Calibrated, En) => "calibrated",
        (Text::CalibratedPeak, Fr) => "Crête calibrée, dBFS",
        (Text::CalibratedPeak, En) => "Calibrated peak, dBFS",
        (Text::MeasuredPeak, Fr) => "Crête mesurée, dBFS",
        (Text::MeasuredPeak, En) => "Measured peak, dBFS",
        (Text::GuitarInput, Fr) => "Entrée guitare",
        (Text::GuitarInput, En) => "Guitar input",
        (Text::InputLeft, Fr) => "Gauche",
        (Text::InputLeft, En) => "Left",
        (Text::InputRight, Fr) => "Droite",
        (Text::InputRight, En) => "Right",
        (Text::InputSum, Fr) => "Somme",
        (Text::InputSum, En) => "Sum",
        (Text::ReferenceA, Fr) => "La de référence",
        (Text::ReferenceA, En) => "Reference A",
        (Text::VuReference, Fr) => "0 VU correspond à",
        (Text::VuReference, En) => "0 VU equals",
        (Text::WindowSize, Fr) => "Taille de la fenêtre",
        (Text::WindowSize, En) => "Window size",
        (Text::Measure, Fr) => "Mesurer 5 s",
        (Text::Measure, En) => "Measure 5 s",
        (Text::PlayHard, Fr) => "Joue ton passage le plus fort pendant la mesure.",
        (Text::PlayHard, En) => "Play your loudest passage during the measurement.",
        (Text::Apply, Fr) => "Appliquer",
        (Text::Apply, En) => "Apply",
        (Text::Cancel, Fr) => "Annuler",
        (Text::Cancel, En) => "Cancel",
        (Text::NoClearSignal, Fr) => "Aucun signal clair",
        (Text::NoClearSignal, En) => "No clear signal",
        (Text::CouldNotSave, Fr) => "Impossible d'enregistrer\u{a0}:",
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
        // The displays: a hyphen and a dot.
        assert_eq!(vfd_number(-12.0, 1), "-12.0");
        assert_eq!(vfd_number(-0.04, 1), "0.0");
        assert_eq!(vfd_number(-18.0, 0), "-18");
        assert_eq!(scale_mark(-48), "\u{2212}48");
        assert_eq!(scale_mark(0), "0");
        assert_eq!(seconds_left(3, Lang::Fr), "Encore 3 s");
        assert_eq!(seconds_left(3, Lang::En), "3 s left");
        assert_eq!(percent(75, Lang::Fr), "75\u{a0}%");
        assert_eq!(percent(150, Lang::En), "150%");
        assert_eq!(
            could_not_save("denied", Lang::Fr),
            "Impossible d'enregistrer\u{a0}: denied"
        );
        assert_eq!(could_not_save("denied", Lang::En), "Could not save: denied");
    }
}
