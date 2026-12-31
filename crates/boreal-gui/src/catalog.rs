//! The pedals the player can choose from, by kind, and how the browser
//! sorts and searches them. A pedal is here once it has its sound.

use crate::board::{CLAMP, EMBER, Guest, RIME, TN1, WAKE, WHORL};
use crate::favorites::Favorites;
use crate::i18n::Lang;
use std::borrow::Cow;
use std::collections::BTreeSet;
use std::sync::{Mutex, PoisonError};

/// A kind of pedal, in the order of the browser's list.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Category {
    Tuner,
    NoiseGate,
    Compressor,
    Equalizer,
    Boost,
    Overdrive,
    Distortion,
    Fuzz,
    Wah,
    Filter,
    Octaver,
    Transposer,
    Harmonizer,
    Chorus,
    Phaser,
    Flanger,
    Tremolo,
    Vibrato,
    Delay,
    Reverb,
}

use Category::*;

/// Kin together, as the browser's list spaces them.
pub const GROUPS: [&[Category]; 5] = [
    &[Tuner, NoiseGate, Compressor, Equalizer],
    &[Boost, Overdrive, Distortion, Fuzz],
    &[Wah, Filter, Octaver, Transposer, Harmonizer],
    &[Chorus, Phaser, Flanger, Tremolo, Vibrato],
    &[Delay, Reverb],
];

impl Category {
    /// The kind a pedal file names; an unknown one is an overdrive, as on
    /// the website.
    pub fn of_kind(kind: &str) -> Self {
        match kind {
            "gate" => NoiseGate,
            "compressor" => Compressor,
            "equalizer" => Equalizer,
            "boost" => Boost,
            "distortion" => Distortion,
            "fuzz" => Fuzz,
            "wah" => Wah,
            "filter" => Filter,
            "octaver" => Octaver,
            "pitch" => Transposer,
            "harmonizer" => Harmonizer,
            "chorus" => Chorus,
            "phaser" => Phaser,
            "flanger" => Flanger,
            "tremolo" => Tremolo,
            "vibrato" => Vibrato,
            "delay" => Delay,
            "reverb" => Reverb,
            _ => Overdrive,
        }
    }

    pub fn name(self, lang: Lang) -> &'static str {
        let (fr, en) = match self {
            Tuner => ("Accordeur", "Tuner"),
            NoiseGate => ("Noise gate", "Noise gate"),
            Compressor => ("Compresseur", "Compressor"),
            Equalizer => ("Égaliseur", "Equalizer"),
            Boost => ("Boost", "Boost"),
            Overdrive => ("Overdrive", "Overdrive"),
            Distortion => ("Distorsion", "Distortion"),
            Fuzz => ("Fuzz", "Fuzz"),
            Wah => ("Wah", "Wah"),
            Filter => ("Filtre", "Filter"),
            Octaver => ("Octaver", "Octaver"),
            Transposer => ("Transposeur", "Pitch shifter"),
            Harmonizer => ("Harmoniseur", "Harmonizer"),
            Chorus => ("Chorus", "Chorus"),
            Phaser => ("Phaser", "Phaser"),
            Flanger => ("Flanger", "Flanger"),
            Tremolo => ("Trémolo", "Tremolo"),
            Vibrato => ("Vibrato", "Vibrato"),
            Delay => ("Delay", "Delay"),
            Reverb => ("Reverb", "Reverb"),
        };
        match lang {
            Lang::Fr => fr,
            Lang::En => en,
        }
    }
}

/// A pedal of the catalogue.
#[derive(Clone, Debug)]
pub struct Entry {
    /// Its permanent identifier, the one a project saves.
    pub id: &'static str,
    /// Its object in the manifest; for a pedal of L'atelier, the one whose
    /// shadow and jacks its box has.
    pub object: &'static str,
    /// The name on its box.
    pub name: Cow<'static, str>,
    pub category: Category,
    /// From gentle to fierce within its category, 0..=10.
    pub bite: u8,
    /// What it does to the sound, French then English.
    pub about: [Cow<'static, str>; 2],
    /// The pedal itself, when it comes from L'atelier.
    pub guest: Option<Guest>,
}

impl Entry {
    const fn new(
        id: &'static str,
        object: &'static str,
        name: &'static str,
        category: Category,
        bite: u8,
        about: [&'static str; 2],
    ) -> Self {
        Self {
            id,
            object,
            name: Cow::Borrowed(name),
            category,
            bite,
            about: [Cow::Borrowed(about[0]), Cow::Borrowed(about[1])],
            guest: None,
        }
    }

    /// The pedal `guest` of L'atelier, which a board knows as `id`.
    pub fn workshop(id: &str, guest: Guest) -> Self {
        let made = &guest.made;
        Self {
            id: intern(id),
            object: "ember",
            name: made.name.clone().into(),
            category: Category::of_kind(&made.category),
            bite: 5,
            about: made.about.clone().map(Cow::Owned),
            guest: Some(guest),
        }
    }

    pub fn about(&self, lang: Lang) -> &str {
        &self.about[usize::from(lang == Lang::En)]
    }
}

/// `id` for as long as the program runs: the window names pedals by it, and
/// there are never many.
pub fn intern(id: &str) -> &'static str {
    static KNOWN: Mutex<BTreeSet<&'static str>> = Mutex::new(BTreeSet::new());
    let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(id) = known.get(id) {
        return id;
    }
    let id: &'static str = Box::leak(id.into());
    known.insert(id);
    id
}

/// Every pedal of this version.
pub static CATALOG: &[Entry] = &[
    Entry::new(
        TN1,
        "tn1",
        "TN-1",
        Tuner,
        0,
        [
            "Toujours en tête, et la note reste affichée pendant que tu joues.",
            "Always first, and the note stays on show while you play.",
        ],
    ),
    Entry::new(
        CLAMP,
        "clamp",
        "CLAMP",
        NoiseGate,
        5,
        [
            "Coupe le souffle entre les notes, même après l’ampli.",
            "Cuts the hiss between notes, even after the amp.",
        ],
    ),
    Entry::new(
        EMBER,
        "ember",
        "EMBER",
        Overdrive,
        4,
        [
            "Resserre les graves et pousse l’ampli dans la saturation.",
            "Tightens the lows and pushes the amp into saturation.",
        ],
    ),
    Entry::new(
        RIME,
        "rime",
        "RIME",
        Chorus,
        3,
        [
            "Double la guitare et l’élargit, sans toucher aux graves.",
            "Doubles the guitar and widens it, and leaves the lows alone.",
        ],
    ),
    Entry::new(
        WHORL,
        "whorl",
        "WHORL",
        Phaser,
        4,
        [
            "Un balayage qui tourne, du lent au rapide.",
            "A sweep that turns, from slow to fast.",
        ],
    ),
    Entry::new(
        WAKE,
        "wake",
        "WAKE",
        Flanger,
        5,
        [
            "Un remous métallique qui monte et descend.",
            "A metallic whoosh that rises and falls.",
        ],
    ),
];

pub fn entry<'a>(catalog: &'a [Entry], id: &str) -> Option<&'a Entry> {
    catalog.iter().find(|e| e.id == id)
}

/// What the browser's list has chosen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Shelf {
    #[default]
    All,
    Favorites,
    /// The player's own, made in L'atelier.
    Mine,
    Of(Category),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Sort {
    /// By category, then from gentle to fierce.
    #[default]
    Bite,
    Name,
}

/// `text` in lower case and without accents.
pub(crate) fn plain(text: &str) -> String {
    let bare = |c| match c {
        'à' | 'â' | 'ä' => 'a',
        'ç' => 'c',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'î' | 'ï' => 'i',
        'ô' | 'ö' => 'o',
        'ù' | 'û' | 'ü' => 'u',
        '’' => '\'',
        c => c,
    };
    text.chars()
        .flat_map(char::to_lowercase)
        .map(bare)
        .collect()
}

/// Whether every word of `query` is somewhere in the pedal's name, kind (in
/// either language) or description.
fn matches(e: &Entry, query: &str, lang: Lang) -> bool {
    let kind = |lang| e.category.name(lang);
    let text = [&*e.name, kind(Lang::Fr), kind(Lang::En), e.about(lang)].join(" ");
    let text = plain(&text);
    plain(query).split_whitespace().all(|w| text.contains(w))
}

/// The pedals on the shelves. A search looks through all of them, whatever
/// the list has chosen.
pub fn on_shelves<'a>(
    catalog: &'a [Entry],
    shelf: Shelf,
    query: &str,
    sort: Sort,
    favorites: &Favorites,
    lang: Lang,
) -> Vec<&'a Entry> {
    let searching = !query.trim().is_empty();
    let mut found: Vec<&Entry> = catalog
        .iter()
        .filter(|e| match shelf {
            _ if searching => matches(e, query, lang),
            Shelf::All => true,
            Shelf::Favorites => favorites.holds(e.id),
            Shelf::Mine => e.guest.is_some(),
            Shelf::Of(category) => e.category == category,
        })
        .collect();
    match sort {
        Sort::Bite => found.sort_by_key(|e| (e.category, e.bite, &*e.name)),
        Sort::Name => found.sort_by_key(|e| (&*e.name, e.id)),
    }
    found
}

/// The categories that have a pedal, in groups; an empty one is left out.
pub fn groups(catalog: &[Entry]) -> Vec<Vec<Category>> {
    let has = |c: &Category| catalog.iter().any(|e| e.category == *c);
    let group = |g: &[Category]| -> Vec<Category> { g.iter().copied().filter(has).collect() };
    let groups = GROUPS.iter().map(|g| group(g));
    groups.filter(|g| !g.is_empty()).collect()
}

/// A hundred pedals in the twenty categories, none of which exists, drawn
/// as those that do (tests).
#[doc(hidden)]
pub fn hundred() -> &'static [Entry] {
    static HUNDRED: std::sync::LazyLock<Vec<Entry>> = std::sync::LazyLock::new(|| {
        let kinds: Vec<Category> = GROUPS.concat();
        let mut all = CATALOG.to_vec();
        for n in all.len()..100 {
            let name: &'static str = format!("Exemple {n:02}").leak();
            all.push(Entry::new(
                format!("x.{n:02}").leak(),
                ["clamp", "ember"][n % 2],
                name,
                kinds[n * 7 % kinds.len()],
                (n % 11) as u8,
                ["Une pédale fictive.", "A made-up pedal."],
            ));
        }
        all
    });
    &HUNDRED
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::PEDALS;

    fn names<'a>(found: &[&'a Entry]) -> Vec<&'a str> {
        found.iter().map(|e| &*e.name).collect()
    }

    fn find(query: &str, lang: Lang) -> Vec<&'static str> {
        let all = Favorites::default();
        names(&on_shelves(
            CATALOG,
            Shelf::Of(Fuzz),
            query,
            Sort::Bite,
            &all,
            lang,
        ))
    }

    /// Every pedal of the board's format is in the catalogue, once, and
    /// none the engine does not have.
    #[test]
    fn catalog_and_board_agree() {
        let mut ids: Vec<&str> = CATALOG.iter().map(|e| e.id).collect();
        let mut known = PEDALS.to_vec();
        ids.sort_unstable();
        known.sort_unstable();
        assert_eq!(ids, known);
        assert_eq!(GROUPS.concat().len(), 20);
    }

    /// A search ignores the accents, the case and the chosen category, and
    /// knows both languages' kinds.
    #[test]
    fn search_finds_what_is_meant() {
        assert_eq!(find("SOUFFLE", Lang::Fr), ["CLAMP"]);
        assert_eq!(find("tete", Lang::Fr), ["TN-1"]);
        assert_eq!(find("tuner", Lang::Fr), ["TN-1"]);
        assert_eq!(find("ampli overdrive", Lang::Fr), ["EMBER"]);
        assert_eq!(find("zzz", Lang::Fr), [""; 0]);
        assert_eq!(find("  ", Lang::Fr), [""; 0], "back to the fuzzes");
        assert_eq!(find("hiss", Lang::En), ["CLAMP"]);
    }

    #[test]
    fn a_hundred_pedals_are_sorted() {
        let none = Favorites::default();
        let of = |shelf, sort| on_shelves(hundred(), shelf, "", sort, &none, Lang::Fr);
        assert_eq!(of(Shelf::All, Sort::Bite).len(), 100);
        let fuzz = of(Shelf::Of(Fuzz), Sort::Bite);
        assert!(fuzz.len() > 1);
        assert!(fuzz.windows(2).all(|w| w[0].bite <= w[1].bite));
        let by_name = names(&of(Shelf::All, Sort::Name));
        assert!(by_name.is_sorted());
        assert_eq!(groups(hundred()).concat().len(), 20);
        assert_eq!(
            groups(CATALOG),
            [
                vec![Tuner, NoiseGate],
                vec![Overdrive],
                vec![Chorus, Phaser, Flanger]
            ],
            "no empty category"
        );
    }

    #[test]
    fn favorites_have_their_shelf() {
        let mut stars = Favorites::default();
        stars.set(EMBER, true);
        let found = on_shelves(CATALOG, Shelf::Favorites, "", Sort::Name, &stars, Lang::Fr);
        assert_eq!(names(&found), ["EMBER"]);
    }
}
