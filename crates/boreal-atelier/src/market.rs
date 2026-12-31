//! The marketplace of the website: the pedals that are out, the ones the
//! player sent and what was answered, and what a pedal becomes when it is
//! sent. The rules are the website's (`components/atelier/Publish.tsx`,
//! `internal/shop`); its server measures the pedal and has the last word.

use crate::{Made, RAW, Work};
use serde::Deserialize;
use serde_json::{Value as Json, json};
use std::sync::Arc;

/// The letters of the sentence that says how a pedal sounds.
pub const ABOUT: usize = 90;
const ABOUT_LEAST: usize = 10;
/// Someone answers in this many days at most.
const ANSWER_DAYS: u64 = 7;
/// Whose the pedals of the plugin itself are.
pub const BOREAL: &str = "Boréal";

/// A pedal that anyone can play and take.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Item {
    pub id: String,
    pub by: String,
    pub pedal: Json,
}

/// The marketplace as a window shows it.
#[derive(Clone, Debug, Default)]
pub struct Market {
    /// Grows each time the list is another one; 0 before the first.
    pub turn: u64,
    pub items: Arc<Vec<Item>>,
    pub asking: bool,
    pub trouble: Option<crate::Both>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    /// Waits for someone to listen to it.
    Sent,
    /// In the marketplace.
    Out,
    /// Refused, with a word.
    Back,
}

/// A pedal the player sent, by its last version.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Sent {
    pub id: String,
    pub state: State,
    /// A version is in the marketplace, be it an earlier one.
    #[serde(default)]
    pub out: bool,
    /// In milliseconds since 1970.
    #[serde(default)]
    pub sent: u64,
    #[serde(default)]
    pub word: String,
    pub pedal: Json,
}

impl Sent {
    /// `work` is no longer what was sent.
    pub fn differs(&self, work: &Work) -> bool {
        let there = Work {
            pedal: self.pedal.clone(),
            values: Default::default(),
            muted: Vec::new(),
        };
        let [there, here] = [&there, work].map(|w| {
            let mut sheet = for_shop(w);
            // The server writes the version that the parts ask for.
            sheet["sound"]["version"] = Json::Null;
            sheet
        });
        !same(&there, &here)
    }
}

/// A text of the server in French, then in English.
pub type Told = [String; 2];

/// A measure of the server, and what to do when it is not good.
#[derive(Clone, Debug, PartialEq)]
pub struct Verdict {
    pub good: bool,
    pub says: Told,
    pub more: Option<Told>,
}

/// Why a pedal was not taken.
#[derive(Clone, Debug, PartialEq)]
pub struct Refusal {
    pub says: Told,
    pub verdicts: Vec<Verdict>,
}

/// A pedal on its way to the marketplace.
#[derive(Clone, Debug, PartialEq)]
pub struct Sending {
    /// Its name in the player's folder.
    pub draft: String,
    /// `None` until the server answers.
    pub refused: Option<Refusal>,
}

/// What the others may do with a pedal.
pub const LICENCES: [(&str, crate::Both); 3] = [
    (
        "CC-BY-4.0",
        [
            "Chacun peut la modifier, en te nommant.",
            "Anyone can change it, and names you.",
        ],
    ),
    (
        "GPL-3.0-or-later",
        [
            "Chacun peut la modifier, si sa version reste libre.",
            "Anyone can change it, if their version stays free.",
        ],
    ),
    (
        "CC0-1.0",
        [
            "Chacun en fait ce qu’il veut.",
            "Anyone does what they want with it.",
        ],
    ),
];

/// What a copy may allow, as places in [`LICENCES`]: `from` is the licence
/// of the pedal it was copied from, `None` when that is not known.
pub fn licences(made_from_nothing: bool, from: Option<&str>) -> Vec<usize> {
    let free = made_from_nothing || from == Some("CC0-1.0");
    let allowed = |id: &str| match id {
        "GPL-3.0-or-later" => true,
        "CC-BY-4.0" => free || from == Some("CC-BY-4.0"),
        _ => free,
    };
    let all = LICENCES.iter().enumerate();
    all.filter(|(_, (id, _))| allowed(id))
        .map(|(i, _)| i)
        .collect()
}

/// What is missing before a pedal can be sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Missing {
    Name,
    Paint,
    About,
}

impl Missing {
    pub fn says(self) -> crate::Both {
        match self {
            Self::Name => [
                "Son nom : de 2 à 10 lettres ou chiffres.",
                "Its name: 2 to 10 letters or digits.",
            ],
            Self::Paint => ["Choisis une couleur.", "Pick a colour."],
            Self::About => [
                "Dis comment elle sonne, en 10 lettres au moins.",
                "Say how it sounds, in 10 letters at least.",
            ],
        }
    }
}

/// The sentence that says how it sounds.
pub fn about(work: &Work) -> &str {
    let text = work.pedal.pointer("/about/fr").and_then(Json::as_str);
    text.unwrap_or_default()
}

pub fn set_about(work: &mut Work, text: &str) {
    let text: String = text
        .chars()
        .filter(|c| !c.is_control())
        .take(ABOUT)
        .collect();
    work.pedal["about"] = json!({ "fr": text, "en": "" });
}

pub fn missing(work: &Work) -> Option<Missing> {
    let name = work.name().trim();
    let ends = |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphanumeric());
    let good = (2..=10).contains(&name.len()) && ends(name.chars().next());
    if !good || !ends(name.chars().last()) || name.contains("  ") {
        return Some(Missing::Name);
    }
    let paint = work.pedal.pointer("/face/paint").and_then(Json::as_str);
    if paint.is_none_or(|p| p == RAW) {
        return Some(Missing::Paint);
    }
    (about(work).trim().chars().count() < ABOUT_LEAST).then_some(Missing::About)
}

/// The pedal as others get it: its knobs start where they stand now, and a
/// muted part is gone.
pub fn for_shop(work: &Work) -> Json {
    let pedal = &work.pedal;
    let dial = |k: &Json| {
        let id = k["id"].as_str().unwrap_or_default();
        let v = work.values.get(id).copied();
        let v = v.or(k["default"].as_f64()).unwrap_or(5.0);
        (v * 100.0).round() / 100.0
    };
    let list = |at: &str| pedal.pointer(at).and_then(Json::as_array).into_iter();
    let knobs = list("/knobs").flatten().map(|k| {
        let label = &k["label"];
        let name = match k.get("name") {
            Some(name) => name.clone(),
            None => json!({ "fr": label, "en": label }),
        };
        json!({ "id": k["id"], "label": label, "name": name, "default": dial(k) })
    });
    let trims = (list("/sound/trims").flatten())
        .map(|t| json!({ "id": t["id"], "label": t["label"], "default": dial(t) }));
    let circuit = work.circuit().iter().map(|b| {
        if !b["id"].as_str().is_some_and(|id| work.is_muted(id)) {
            return b.clone();
        }
        let mut through = json!({ "id": b["id"], "block": "gain" });
        if let Some(input) = b.get("in") {
            through["in"] = input.clone();
        }
        through
    });
    json!({
        "name": work.name().trim(),
        "about": about(work).trim(),
        "category": work.category(),
        "licence": pedal["licence"],
        "paint": pedal.pointer("/face/paint"),
        "mark": pedal.pointer("/face/mark/path").and_then(Json::as_str).unwrap_or(""),
        "knobs": knobs.collect::<Vec<_>>(),
        "sound": {
            "version": pedal["sound"]["version"],
            "trims": trims.collect::<Vec<_>>(),
            "circuit": circuit.collect::<Vec<_>>(),
        },
    })
}

/// The same file, whichever program wrote its numbers.
fn same(a: &Json, b: &Json) -> bool {
    match (a, b) {
        (Json::Number(a), Json::Number(b)) => a.as_f64() == b.as_f64(),
        (Json::Array(a), Json::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b))
        }
        (Json::Object(a), Json::Object(b)) => {
            a.len() == b.len() && a.iter().all(|(k, a)| b.get(k).is_some_and(|b| same(a, b)))
        }
        _ => a == b,
    }
}

/// A pedal of the marketplace as the player gets it, whole.
pub fn taken(item: &Item) -> Option<Work> {
    let made = Made::read(item.pedal.clone()).ok()?;
    Some(Work::of(&made))
}

/// The day of the answer to a pedal sent at `sent`, in milliseconds since
/// 1970.
pub fn answered_by(sent: u64) -> Told {
    const MONTHS: [[&str; 2]; 12] = [
        ["janvier", "January"],
        ["février", "February"],
        ["mars", "March"],
        ["avril", "April"],
        ["mai", "May"],
        ["juin", "June"],
        ["juillet", "July"],
        ["août", "August"],
        ["septembre", "September"],
        ["octobre", "October"],
        ["novembre", "November"],
        ["décembre", "December"],
    ];
    // Days from 1 March of year 0, whose leap day comes last.
    let days = sent / 86_400_000 + ANSWER_DAYS + 719_468;
    let of_era = days % 146_097;
    let year = (of_era - of_era / 1_460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let month = (5 * of_year + 2) / 153;
    let day = of_year - (153 * month + 2) / 5 + 1;
    let [fr, en] = MONTHS[(month as usize + 2) % 12];
    let first = if day == 1 { "er" } else { "" };
    [format!("{day}{first} {fr}"), format!("{en} {day}")]
}

// What the server says -----------------------------------------------------

/// The server speaks French: its sentences in English. A star stands for
/// what changes.
const TONGUES: &[(&str, &str)] = &[
    ("Ce nom est déjà pris.", "This name is taken."),
    (
        "Trop d’envois. Reviens dans une heure.",
        "Too many pedals sent. Come back in an hour.",
    ),
    (
        "C’est beaucoup de pédales pour aujourd’hui. Reviens demain.",
        "That is a lot of pedals for today. Come back tomorrow.",
    ),
    (
        "Beaucoup de monde envoie une pédale. Réessaie dans un moment.",
        "Many people are sending a pedal. Try again in a moment.",
    ),
    (
        "Ça n’a pas marché. Réessaie dans un moment.",
        "It did not work. Try again in a moment.",
    ),
    (
        "Le serveur a mesuré autre chose que la page.",
        "To correct before you send it",
    ),
    (
        "Le moteur refuse ce circuit.",
        "The engine refuses this circuit.",
    ),
    (
        "Cette pédale n’existe plus.",
        "This pedal is no longer there.",
    ),
    (
        "Son nom : de 2 à 10 lettres ou chiffres.",
        "Its name: 2 to 10 letters or digits.",
    ),
    (
        "Son nom fait penser à une marque : « * ».",
        "Its name brings a brand to mind: “*”.",
    ),
    (
        "Comment elle sonne : de 10 à 90 lettres.",
        "How it sounds: 10 to 90 letters.",
    ),
    (
        "La phrase nomme une marque : « * ».",
        "The sentence names a brand: “*”.",
    ),
    (
        "Un bouton nomme une marque : « * ».",
        "A knob names a brand: “*”.",
    ),
    (
        "Une vis nomme une marque : « * ».",
        "A screw names a brand: “*”.",
    ),
    ("Un bouton est mal décrit.", "A knob is badly described."),
    ("Une vis est mal décrite.", "A screw is badly described."),
    ("De 1 à 4 boutons.", "1 to 4 knobs."),
    ("Ce circuit est trop gros.", "This circuit is too large."),
    (
        "On ne sait pas d’où vient cette pédale. Repars d’une copie.",
        "Nobody knows where this pedal comes from. Start again from a copy.",
    ),
    (
        "* est libre, et sa copie doit le rester.",
        "* is free, and its copy must stay so.",
    ),
    ("* n’est branché à rien.", "* is not connected to anything."),
    ("Volume en l’allumant : * dB", "Level when it is on: * dB"),
    ("Baisse-le de * dB au moins.", "Lower it by * dB at least."),
    ("Monte-le de * dB au moins.", "Raise it by * dB at least."),
    ("Crête la plus forte : * dB", "Loudest peak: * dB"),
    (
        "Resserre le bouton qui monte le plus.",
        "Shorten the travel of the loudest knob.",
    ),
    (
        "Chaque bouton et chaque vis change le son",
        "Every knob and every screw changes the sound",
    ),
    ("Ne change rien : *", "Changes nothing: *"),
    (
        "Rebranche-le ou enlève-le.",
        "Connect it again or remove it.",
    ),
    (
        "Silencieuse quand tu ne joues pas",
        "Silent when you do not play",
    ),
];

/// What the server said, in both languages; as it is when it is new.
fn told(says: &str) -> Told {
    let says: String = says.chars().filter(|c| !c.is_control()).take(400).collect();
    let english = TONGUES.iter().find_map(|(fr, en)| {
        let Some((before, after)) = fr.split_once('*') else {
            return (*fr == says).then(|| (*en).to_owned());
        };
        let what = says.strip_prefix(before)?.strip_suffix(after)?;
        let what = if after.contains("dB") {
            what.replace(',', ".")
        } else {
            what.to_owned()
        };
        Some(en.replace('*', &what))
    });
    let mut french = says;
    if french == "Le serveur a mesuré autre chose que la page." {
        // The plugin leaves the measures to it.
        french = "À corriger avant d’envoyer".to_owned();
    }
    [french.clone(), english.unwrap_or(french)]
}

impl Refusal {
    pub(crate) fn plain(says: crate::Both) -> Self {
        Self {
            says: says.map(str::to_owned),
            verdicts: Vec::new(),
        }
    }

    /// What a refusal of the server says.
    pub(crate) fn read(said: &Json) -> Option<Self> {
        let verdict = |v: &Json| {
            Some(Verdict {
                good: v["good"].as_bool()?,
                says: told(v["says"].as_str()?),
                more: v["more"].as_str().filter(|m| !m.is_empty()).map(told),
            })
        };
        let all = said["verdicts"].as_array().into_iter().flatten();
        Some(Self {
            says: told(said["says"].as_str()?),
            verdicts: all.filter_map(verdict).take(12).collect(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frost() -> Work {
        let mut work = Work::empty();
        work.set_name("FROST");
        work.set_paint("#24506b");
        set_about(&mut work, "Claire et froide comme un lac.");
        work
    }

    #[test]
    fn what_a_pedal_needs_is_asked_in_order() {
        let mut work = Work::empty();
        work.set_name("X");
        assert_eq!(missing(&work), Some(Missing::Name));
        work.set_name("FROST");
        assert_eq!(missing(&work), Some(Missing::Paint));
        work.set_paint("#24506b");
        assert_eq!(missing(&work), Some(Missing::About));
        assert_eq!(missing(&frost()), None);
    }

    #[test]
    fn a_copy_allows_what_its_source_does() {
        let ids = |nothing, from| -> Vec<&str> {
            let all = licences(nothing, from).into_iter();
            all.map(|i| LICENCES[i].0).collect()
        };
        assert_eq!(ids(true, None).len(), 3);
        assert_eq!(ids(false, Some("CC0-1.0")).len(), 3);
        assert_eq!(
            ids(false, Some("CC-BY-4.0")),
            ["CC-BY-4.0", "GPL-3.0-or-later"]
        );
        assert_eq!(ids(false, Some("GPL-3.0-or-later")), ["GPL-3.0-or-later"]);
        assert_eq!(ids(false, None), ["GPL-3.0-or-later"]);
    }

    /// The knobs start where they stand, a muted part lets the sound
    /// through, and what comes back is not a change.
    #[test]
    fn a_pedal_is_sent_as_it_is_heard() {
        let mut work = frost();
        work.values.insert("level".into(), 7.123_456);
        let part = work.circuit()[0]["id"].as_str().unwrap().to_owned();
        work.mute(&part);
        let sent = for_shop(&work);
        assert_eq!(sent["knobs"][0]["default"], 7.12);
        assert_eq!(
            sent["sound"]["circuit"][0],
            json!({ "id": part, "block": "gain" })
        );

        let mut work = frost();
        let sheet = for_shop(&work);
        let mut pedal = work.pedal.clone();
        pedal["knobs"] = sheet["knobs"].clone();
        pedal["knobs"][0]["default"] = json!(5); // as Go writes 5.0
        pedal["sound"]["version"] = json!(2); // as the server raises it
        pedal["about"]["en"] = pedal["about"]["fr"].clone();
        let there = Sent {
            id: "sam.frost".into(),
            state: State::Out,
            out: true,
            sent: 0,
            word: String::new(),
            pedal,
        };
        assert!(!there.differs(&work));
        work.set_paint("#24272b");
        assert!(there.differs(&work));
    }

    #[test]
    fn the_server_is_understood_in_english() {
        let said = json!({ "says": "Le serveur a mesuré autre chose que la page.", "verdicts": [
            { "good": false, "says": "Volume en l’allumant : +15,2 dB", "more": "Baisse-le de 3,2 dB au moins." },
            { "good": true, "says": "Silencieuse quand tu ne joues pas" },
            { "good": true, "says": "Une nouvelle mesure" },
        ] });
        let refusal = Refusal::read(&said).unwrap();
        assert_eq!(refusal.says[0], "À corriger avant d’envoyer");
        let [level, hush, new] = &refusal.verdicts[..] else {
            panic!()
        };
        assert_eq!(level.says[1], "Level when it is on: +15.2 dB");
        assert_eq!(
            level.more.as_ref().unwrap()[1],
            "Lower it by 3.2 dB at least."
        );
        assert_eq!(hush.says[1], "Silent when you do not play");
        assert_eq!(new.says[0], new.says[1]);
        assert_eq!(
            told("Son nom fait penser à une marque : « boss ».")[1],
            "Its name brings a brand to mind: “boss”."
        );
    }

    #[test]
    fn an_answer_has_its_day() {
        // 31 December 2026, then 22 and 21 February 2028.
        assert_eq!(answered_by(1_798_675_200_000), ["7 janvier", "January 7"]);
        assert_eq!(
            answered_by(1_834_790_400_000),
            ["29 février", "February 29"]
        );
        assert_eq!(answered_by(1_834_876_800_000), ["1er mars", "March 1"]);
    }
}
