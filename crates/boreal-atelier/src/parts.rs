//! What a window says of the parts of a circuit, and the span its controls
//! give to each value: narrower than what a file may hold, so that a gesture
//! stays precise.

use crate::Both;
use crate::work::Values;
use crate::work::at_values;
use serde_json::Value as Json;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Param {
    pub key: &'static str,
    pub name: Both,
    pub unit: Unit,
    pub min: f64,
    pub max: f64,
    pub default: f64,
    /// Moves by ratios.
    pub log: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    None,
    Db,
    Hz,
    Ms,
    Percent,
    Seconds,
    /// Whole ones, and tenths near 0.
    Semitones,
}

pub struct Part {
    pub block: &'static str,
    pub name: Both,
    pub says: Both,
    pub params: &'static [Param],
}

const fn p(
    key: &'static str,
    name: Both,
    unit: Unit,
    [min, max, default]: [f64; 3],
    log: bool,
) -> Param {
    Param {
        key,
        name,
        unit,
        min,
        max,
        default,
        log,
    }
}

use Unit::{Db, Hz, Ms, None as Bare, Percent, Seconds, Semitones};

/// The website has the same table (`components/atelier/pedal.ts`).
pub const PARTS: &[Part] = &[
    Part {
        block: "gain",
        name: ["Gain", "Gain"],
        says: ["Monte ou baisse le signal.", "Turns the signal up or down."],
        params: &[p(
            "db",
            ["Force", "Strength"],
            Db,
            [-40.0, 60.0, 0.0],
            false,
        )],
    },
    Part {
        block: "filter",
        name: ["Filtre", "Filter"],
        says: [
            "Choisit les fréquences qui passent.",
            "Chooses which frequencies go through.",
        ],
        params: &[
            p(
                "freq",
                ["Fréquence", "Frequency"],
                Hz,
                [20.0, 20_000.0, 1000.0],
                true,
            ),
            p(
                "q",
                ["Résonance", "Resonance"],
                Bare,
                [0.3, 8.0, 0.707],
                true,
            ),
            p("db", ["Force", "Strength"], Db, [-24.0, 24.0, 0.0], false),
        ],
    },
    Part {
        block: "clip",
        name: ["Saturation", "Saturation"],
        says: [
            "Écrase les crêtes. Dessine la courbe.",
            "Flattens the peaks. Draw the curve.",
        ],
        params: &[
            p(
                "bias",
                ["Transistor mal réglé", "Misbiased transistor"],
                Bare,
                [-2.0, 2.0, 0.0],
                false,
            ),
            p(
                "headroom",
                ["Tension de la pile", "Battery voltage"],
                Bare,
                [0.1, 2.0, 1.0],
                true,
            ),
        ],
    },
    Part {
        block: "mix",
        name: ["Mélange", "Mix"],
        says: ["Additionne deux sons.", "Adds two sounds together."],
        params: &[],
    },
    Part {
        block: "blend",
        name: ["Dosage", "Blend"],
        says: [
            "Passe d’un son à l’autre.",
            "Goes from one sound to the other.",
        ],
        params: &[p(
            "amount",
            ["Dosage", "Blend"],
            Percent,
            [0.0, 1.0, 0.5],
            false,
        )],
    },
    Part {
        block: "delay",
        name: ["Retard", "Delay"],
        says: ["Répète le son plus tard.", "Repeats the sound later."],
        params: &[
            p("ms", ["Temps", "Time"], Ms, [0.5, 1000.0, 300.0], true),
            p(
                "feedback",
                ["Répétitions", "Repeats"],
                Percent,
                [-0.9, 0.9, 0.0],
                false,
            ),
            p(
                "damp",
                ["Usure des aigus", "Worn highs"],
                Hz,
                [400.0, 20_000.0, 20_000.0],
                true,
            ),
        ],
    },
    Part {
        block: "phaser",
        name: ["Déphaseur", "Phase shifter"],
        says: [
            "Creuse le son à plusieurs endroits.",
            "Digs notches into the sound.",
        ],
        params: &[
            p(
                "freq",
                ["Centre", "Centre"],
                Hz,
                [60.0, 6000.0, 650.0],
                true,
            ),
            p(
                "feedback",
                ["Résonance", "Resonance"],
                Percent,
                [-0.9, 0.9, 0.0],
                false,
            ),
        ],
    },
    Part {
        block: "octave",
        name: ["Octave basse", "Octave down"],
        says: [
            "Ajoute la note une octave plus bas.",
            "Adds the note one octave below.",
        ],
        params: &[p(
            "track",
            ["Suivi de la note", "Note tracking"],
            Hz,
            [60.0, 1000.0, 300.0],
            true,
        )],
    },
    Part {
        block: "pitch",
        name: ["Transposeur", "Pitch shifter"],
        says: [
            "Joue plus haut ou plus bas, accords compris.",
            "Plays higher or lower, chords included.",
        ],
        params: &[p(
            "shift",
            ["Écart", "Shift"],
            Semitones,
            [-24.0, 24.0, 12.0],
            false,
        )],
    },
    Part {
        block: "reverb",
        name: ["Reverb", "Reverb"],
        says: [
            "Donne l’écho d’une salle, sans la guitare. Ajoute un dosage après.",
            "Gives the echo of a room, without the guitar. Add a blend after it.",
        ],
        params: &[
            p("decay", ["Durée", "Decay"], Seconds, [0.2, 20.0, 2.0], true),
            p(
                "size",
                ["Taille de la salle", "Room size"],
                Percent,
                [0.1, 1.0, 0.6],
                false,
            ),
            p(
                "damp",
                ["Usure des aigus", "Worn highs"],
                Hz,
                [400.0, 20_000.0, 5000.0],
                true,
            ),
            p(
                "motion",
                ["Mouvement", "Motion"],
                Percent,
                [0.0, 1.0, 0.3],
                false,
            ),
        ],
    },
    Part {
        block: "envelope",
        name: ["Suiveur", "Follower"],
        says: [
            "Fait bouger une autre pièce avec ton attaque.",
            "Moves another part with your picking.",
        ],
        params: &[
            p(
                "threshold",
                ["Seuil", "Threshold"],
                Db,
                [-70.0, 0.0, -40.0],
                false,
            ),
            p("attack", ["Montée", "Attack"], Ms, [0.1, 200.0, 5.0], true),
            p(
                "release",
                ["Descente", "Release"],
                Ms,
                [5.0, 2000.0, 100.0],
                true,
            ),
        ],
    },
    Part {
        block: "lfo",
        name: ["Oscillateur", "Oscillator"],
        says: [
            "Fait bouger une autre pièce, tout seul.",
            "Moves another part by itself.",
        ],
        params: &[
            p("rate", ["Vitesse", "Rate"], Hz, [0.05, 12.0, 1.0], true),
            p(
                "spread",
                ["Écart gauche droite", "Left-right spread"],
                Percent,
                [0.0, 0.5, 0.25],
                false,
            ),
        ],
    },
];

/// The semitones a gesture stops on: whole ones, and tenths near 0, where a
/// shift thickens the sound.
pub fn note(v: f64) -> f64 {
    if v.abs() < 0.95 {
        (10.0 * v).round() / 10.0
    } else {
        v.round()
    }
}

/// The shapes of a filter.
pub const SHAPES: [(&str, Both); 7] = [
    ("highpass", ["Coupe les graves", "Cuts the lows"]),
    ("lowpass", ["Coupe les aigus", "Cuts the highs"]),
    ("peak", ["Cloche", "Bell"]),
    ("lowshelf", ["Niveau des graves", "Level of the lows"]),
    ("highshelf", ["Niveau des aigus", "Level of the highs"]),
    ("bandpass", ["Garde une bande", "Keeps a band"]),
    ("notch", ["Creuse une bande", "Cuts a band"]),
];

/// The curves of a saturation.
pub const CURVES: [(&str, Both); 6] = [
    ("soft", ["Douce", "Soft"]),
    ("diode", ["Diodes", "Diodes"]),
    ("hard", ["Franche", "Hard"]),
    ("tube", ["Lampe", "Tube"]),
    ("fold", ["Pliée", "Folded"]),
    ("rectify", ["Redressée", "Rectified"]),
];

pub const DRAWN: Both = ["Dessinée", "Drawn"];

/// Boréal's drawings that a pedal can wear.
pub const DRAWN_FACES: [&str; 5] = ["ember", "anvil", "burr", "whorl", "wake"];

/// The kinds of pedal, by the name a file gives them.
pub const KINDS: [(&str, Both); 19] = [
    ("compressor", ["Compresseur", "Compressor"]),
    ("equalizer", ["Égaliseur", "Equalizer"]),
    ("boost", ["Boost", "Boost"]),
    ("overdrive", ["Overdrive", "Overdrive"]),
    ("distortion", ["Distorsion", "Distortion"]),
    ("fuzz", ["Fuzz", "Fuzz"]),
    ("wah", ["Wah", "Wah"]),
    ("filter", ["Filtre", "Filter"]),
    ("octaver", ["Octaver", "Octaver"]),
    ("pitch", ["Transposeur", "Pitch shifter"]),
    ("harmonizer", ["Harmoniseur", "Harmonizer"]),
    ("gate", ["Noise gate", "Noise gate"]),
    ("chorus", ["Chorus", "Chorus"]),
    ("phaser", ["Phaser", "Phaser"]),
    ("flanger", ["Flanger", "Flanger"]),
    ("tremolo", ["Trémolo", "Tremolo"]),
    ("vibrato", ["Vibrato", "Vibrato"]),
    ("delay", ["Delay", "Delay"]),
    ("reverb", ["Reverb", "Reverb"]),
];

/// Pedals of this kind go after the amp.
pub fn goes_after(kind: &str) -> bool {
    matches!(
        kind,
        "chorus" | "phaser" | "flanger" | "tremolo" | "vibrato" | "delay" | "reverb"
    )
}

/// The kind of a part of a circuit.
pub fn block(b: &Json) -> &str {
    b.get("block").and_then(Json::as_str).unwrap_or_default()
}

/// What is said of a part; one of a later version is a gain without a name.
pub fn part(b: &Json) -> &'static Part {
    let kind = block(b);
    PARTS.iter().find(|p| p.block == kind).unwrap_or(&PARTS[0])
}

pub fn shape(b: &Json) -> &str {
    b.get("shape").and_then(Json::as_str).unwrap_or("lowpass")
}

/// The shape has a strength, in decibels.
pub fn has_strength(shape: &str) -> bool {
    matches!(shape, "peak" | "lowshelf" | "highshelf")
}

/// A gentle filter: 6 dB per octave.
pub fn gentle(b: &Json) -> bool {
    match b.get("slope") {
        Some(Json::Number(n)) => n.as_f64() == Some(6.0),
        Some(Json::String(s)) => s == "6",
        _ => false,
    }
}

/// It moves other parts and is not heard.
pub fn is_control(b: &Json) -> bool {
    matches!(block(b), "lfo" | "envelope")
}

/// It takes two sounds or more.
pub fn takes_two(b: &Json) -> bool {
    matches!(block(b), "mix" | "blend")
}

pub fn name(b: &Json) -> Both {
    if block(b) == "filter" {
        let shape = shape(b);
        if let Some((_, name)) = SHAPES.iter().find(|(s, _)| *s == shape) {
            return *name;
        }
    }
    part(b).name
}

/// The values a part shows: some exist for some shapes only.
pub fn params(b: &Json) -> Vec<&'static Param> {
    let all = part(b).params.iter();
    if block(b) != "filter" {
        return all.collect();
    }
    let (strong, gentle) = (has_strength(shape(b)), gentle(b));
    all.filter(|q| match q.key {
        "db" => strong,
        "q" => !gentle,
        _ => true,
    })
    .collect()
}

/// The picture of a part.
pub fn picture(b: &Json) -> &'static str {
    match block(b) {
        "filter" => match shape(b) {
            "highpass" => "filter",
            "lowpass" => "lowpass",
            _ => "tone",
        },
        "clip" if b.get("points").is_some() => "transistor",
        "clip" => match b.get("curve").and_then(Json::as_str).unwrap_or("soft") {
            "soft" | "diode" => "diodes",
            "hard" => "lamps",
            "tube" => "tube",
            _ => "transistor",
        },
        "mix" => "mix",
        "blend" => "blend",
        "delay" => "delay",
        "phaser" => "phaser",
        "octave" => "octave",
        "pitch" => "pitch",
        "reverb" => "reverb",
        "envelope" => "envelope",
        "lfo" => "lfo",
        _ => "gain",
    }
}

/// `v` with its unit; a decimal comma in French (`lang` 0).
pub fn say(v: f64, unit: Unit, lang: usize) -> String {
    let number = |v: f64, digits: usize| {
        let mut text = format!("{v:.digits$}");
        if text
            .trim_start_matches('-')
            .chars()
            .all(|c| c == '0' || c == '.')
        {
            text = text.trim_start_matches('-').to_owned();
        }
        let text = text.replace('-', "−");
        if lang == 0 {
            text.replace('.', ",")
        } else {
            text
        }
    };
    match unit {
        Hz if v >= 1000.0 => {
            format!("{} kHz", number(v / 1000.0, usize::from(v < 9950.0)))
        }
        Hz if v < 1.0 => format!("{} Hz", number(v, 2)),
        Hz => format!("{} Hz", number(v, usize::from(v < 20.0))),
        Db => format!("{}{} dB", if v > 0.05 { "+" } else { "" }, number(v, 1)),
        Ms => format!("{} ms", number(v, usize::from(v < 20.0))),
        Percent => format!("{} %", number(v * 100.0, 0)),
        Seconds => format!("{} s", number(v, usize::from(v < 9.95))),
        Semitones => {
            let whole = (v - v.round()).abs() < 0.01;
            let word = match (lang, v.abs() < 1.95) {
                (0, true) => "demi-ton",
                (0, false) => "demi-tons",
                (_, true) => "semitone",
                (_, false) => "semitones",
            };
            let plus = if v > 0.05 { "+" } else { "" };
            format!("{plus}{} {word}", number(v, usize::from(!whole)))
        }
        Bare => number(v, 2),
    }
}

/// The one thing written under a part on the board.
pub fn gist(b: &Json, values: &Values, lang: usize) -> String {
    if block(b) == "clip" {
        if b.get("points").is_some() {
            return DRAWN[lang].to_owned();
        }
        let curve = b.get("curve").and_then(Json::as_str).unwrap_or("soft");
        let named = CURVES.iter().find(|(c, _)| *c == curve);
        return named.map_or(String::new(), |(_, n)| n[lang].to_owned());
    }
    let all = part(b).params;
    let q = if block(b) == "filter" && has_strength(shape(b)) {
        all.get(2)
    } else {
        all.first()
    };
    q.map_or(String::new(), |q| {
        let v = b.get(q.key).map_or(q.default, |n| at_values(n, values));
        say(v, q.unit, lang)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use boreal_blocks::BLOCKS;

    /// The engine's list and this one: the same parts, and no control goes
    /// where the engine would refuse.
    #[test]
    fn the_table_and_the_engine_agree() {
        assert_eq!(PARTS.len(), BLOCKS.len());
        for spec in BLOCKS {
            let part = PARTS.iter().find(|p| p.block == spec.name).unwrap();
            assert_eq!(
                spec.control,
                is_control(&serde_json::json!({ "block": spec.name }))
            );
            for q in part.params {
                let p = spec.params.iter().find(|p| p.name == q.key).unwrap();
                assert!(p.min <= q.min as f32 && q.max as f32 <= p.max, "{}", q.key);
                assert!((f64::from(p.default) - q.default).abs() < 1e-6, "{}", q.key);
            }
            for (name, choices) in spec.options {
                let ours: Vec<&str> = match *name {
                    "shape" => SHAPES.iter().map(|s| s.0).collect(),
                    "curve" => CURVES.iter().map(|s| s.0).collect(),
                    _ => continue,
                };
                assert!(choices.iter().all(|c| ours.contains(c)), "{name}");
            }
        }
    }

    #[test]
    fn numbers_read_well() {
        for (v, unit, fr, en) in [
            (0.0, Db, "0,0 dB", "0.0 dB"),
            (-0.01, Db, "0,0 dB", "0.0 dB"),
            (-6.0, Db, "−6,0 dB", "−6.0 dB"),
            (12.04, Db, "+12,0 dB", "+12.0 dB"),
            (0.05, Hz, "0,05 Hz", "0.05 Hz"),
            (720.0, Hz, "720 Hz", "720 Hz"),
            (4200.0, Hz, "4,2 kHz", "4.2 kHz"),
            (20_000.0, Hz, "20 kHz", "20 kHz"),
            (0.25, Percent, "25 %", "25 %"),
            (5.0, Ms, "5,0 ms", "5.0 ms"),
            (0.4, Seconds, "0,4 s", "0.4 s"),
            (12.0, Seconds, "12 s", "12 s"),
            (12.0, Semitones, "+12 demi-tons", "+12 semitones"),
            (-5.0, Semitones, "−5 demi-tons", "−5 semitones"),
            (0.1, Semitones, "+0,1 demi-ton", "+0.1 semitone"),
        ] {
            assert_eq!(
                (say(v, unit, 0).as_str(), say(v, unit, 1).as_str()),
                (fr, en)
            );
        }
    }
}
