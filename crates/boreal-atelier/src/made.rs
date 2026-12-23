//! A pedal file, read once: what a window shows of it and what the engine
//! plays.

use crate::parts;
use boreal_blocks::{Error, Pedal};
use serde_json::{Value as Json, json};

/// A box's paint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Paint {
    pub hex: &'static str,
    /// Its picture is `case_<image>`.
    pub image: &'static str,
    pub name: crate::Both,
    /// What is printed on it is cream, and so are its knobs.
    pub cream: bool,
}

const fn paint(hex: &'static str, image: &'static str, name: crate::Both, cream: bool) -> Paint {
    Paint {
        hex,
        image,
        name,
        cream,
    }
}

/// Bare metal: what a pedal wears before it is painted.
pub const RAW: &str = "#b4babf";

/// The website has the same list (`components/atelier/paints.ts`).
pub const PAINTS: [Paint; 11] = [
    paint(RAW, "raw", ["Métal nu", "Bare metal"], false),
    paint("#e2ddd0", "neige", ["Neige", "Snow"], false),
    paint("#a9c4d4", "glace", ["Glace", "Ice"], false),
    paint("#93a78c", "lichen", ["Lichen", "Lichen"], false),
    paint("#2b938c", "lueur", ["Lueur", "Glow"], true),
    paint("#24506b", "lac", ["Lac", "Lake"], true),
    paint("#2c4a3b", "sapin", ["Sapin", "Fir"], true),
    paint("#4c4a80", "airelle", ["Airelle", "Bilberry"], true),
    paint("#8e2c38", "canneberge", ["Canneberge", "Cranberry"], true),
    paint("#5b4639", "ecorce", ["Écorce", "Bark"], true),
    paint("#24272b", "nuit", ["Nuit", "Night"], true),
];

/// The line on a box, as points; it is drawn in a frame of 360 by 80.
#[derive(Clone, Debug, PartialEq)]
pub struct Stroke {
    pub lines: Vec<Vec<[f32; 2]>>,
    pub width: f32,
}

impl Stroke {
    /// Reads what the website's pen writes: `M`, `L` and `Q`, absolute.
    fn read(path: &str, width: f32) -> Option<Self> {
        const MOST: usize = 4096;
        let spaced: String = path
            .chars()
            .take(MOST * 8)
            .flat_map(|c| match c {
                'M' | 'L' | 'Q' => vec![' ', c, ' '],
                ',' => vec![' '],
                c => vec![c],
            })
            .collect();
        let mut words = spaced.split_whitespace().peekable();
        let mut lines: Vec<Vec<[f32; 2]>> = Vec::new();
        let mut kind = 'M';
        while let Some(word) = words.peek() {
            if let "M" | "L" | "Q" = *word {
                kind = word.chars().next()?;
                words.next();
            }
            let mut point = || -> Option<[f32; 2]> {
                let mut n = || {
                    let v: f32 = words.next()?.parse().ok()?;
                    v.is_finite().then(|| v.clamp(-100.0, 500.0))
                };
                Some([n()?, n()?])
            };
            match kind {
                'M' => {
                    lines.push(vec![point()?]);
                    kind = 'L';
                }
                'L' => lines.last_mut()?.push(point()?),
                _ => {
                    let (c, b) = (point()?, point()?);
                    let line = lines.last_mut()?;
                    let a = *line.last()?;
                    for i in 1..=4 {
                        let t = i as f32 / 4.0;
                        let at = |k: usize| {
                            let u = 1.0 - t;
                            u * u * a[k] + 2.0 * u * t * c[k] + t * t * b[k]
                        };
                        line.push([at(0), at(1)]);
                    }
                }
            }
            if lines.iter().map(Vec::len).sum::<usize>() > MOST {
                return None;
            }
        }
        (!lines.is_empty()).then_some(Self { lines, width })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Face {
    /// One of Boréal's drawings, by its name.
    Drawing(String),
    /// A box with its paint, and a line on it.
    Case {
        paint: &'static Paint,
        mark: Option<Stroke>,
    },
}

/// A knob of the front, or a screw inside.
#[derive(Clone, Debug, PartialEq)]
pub struct Control {
    pub id: String,
    /// French then English; the same for a knob.
    pub label: [String; 2],
    pub default: f64,
}

/// A pedal that plays: its file, and what was read in it.
#[derive(Debug)]
pub struct Made {
    json: Json,
    pub name: String,
    pub category: String,
    pub about: [String; 2],
    pub knobs: Vec<Control>,
    pub trims: Vec<Control>,
    pub face: Face,
    sound: Pedal,
}

impl PartialEq for Made {
    fn eq(&self, other: &Self) -> bool {
        self.json == other.json
    }
}

/// The first letters of a text of the file.
fn words(j: Option<&Json>, most: usize) -> Option<String> {
    let text = j?.as_str()?;
    Some(
        text.chars()
            .filter(|c| !c.is_control())
            .take(most)
            .collect(),
    )
}

/// A text of the file in both languages; one alone is used for both.
fn both(j: Option<&Json>, most: usize) -> Option<[String; 2]> {
    let j = j?;
    if j.is_string() {
        let t = words(Some(j), most)?;
        return Some([t.clone(), t]);
    }
    let (fr, en) = (words(j.get("fr"), most), words(j.get("en"), most));
    let one = fr.clone().or(en.clone())?;
    Some([fr.unwrap_or(one.clone()), en.unwrap_or(one)])
}

impl Made {
    /// Reads and checks a pedal file. The engine has the last word.
    pub fn read(json: Json) -> Result<Self, Error> {
        let sound = Pedal::parse(&json.to_string())?;
        let list = |j: Option<&Json>, most: usize| -> Vec<Control> {
            let all = j.and_then(Json::as_array).into_iter().flatten();
            all.filter_map(|k| {
                let id = k.get("id")?.as_str()?.to_owned();
                Some(Control {
                    label: both(k.get("label"), most).unwrap_or([id.clone(), id.clone()]),
                    default: k.get("default").and_then(Json::as_f64).unwrap_or(5.0),
                    id,
                })
            })
            .collect()
        };
        let category = words(json.get("category"), 24).unwrap_or_default();
        Ok(Self {
            name: words(json.get("name"), 16)
                .filter(|n| !n.trim().is_empty())
                .unwrap_or_else(|| "?".to_owned()),
            about: both(json.get("about"), 240).unwrap_or_default(),
            knobs: list(json.get("knobs"), 9),
            trims: list(json.pointer("/sound/trims"), 24),
            face: face(json.get("face")),
            category,
            sound,
            json,
        })
    }

    pub fn json(&self) -> &Json {
        &self.json
    }

    /// The pedal goes after the amp.
    pub fn after(&self) -> bool {
        match self.json.get("place").and_then(Json::as_str) {
            Some(place) => place == "after",
            None => parts::goes_after(&self.category),
        }
    }

    /// Its knobs, then its screws: the engine's order.
    pub fn controls(&self) -> impl Iterator<Item = &Control> {
        self.knobs.iter().chain(&self.trims)
    }

    /// What the engine plays, with the parts `muted` letting the sound
    /// through.
    pub fn heard(&self, muted: &[String]) -> Pedal {
        if muted.is_empty() {
            return self.sound.clone();
        }
        let mut file = json!({ "knobs": self.json["knobs"], "sound": self.json["sound"] });
        let circuit = file
            .pointer_mut("/sound/circuit")
            .and_then(Json::as_array_mut);
        for b in circuit.into_iter().flatten() {
            if !muted.iter().any(|m| b["id"] == m.as_str()) {
                continue;
            }
            let mut through = json!({ "id": b["id"], "block": "gain" });
            if let Some(from) = b.get("in") {
                through["in"] = from.clone();
            }
            *b = through;
        }
        // A part of two sounds cannot be muted: the file is played whole.
        Pedal::parse(&file.to_string()).unwrap_or_else(|_| self.sound.clone())
    }
}

fn face(j: Option<&Json>) -> Face {
    if let Some(name) = j.and_then(|f| f.get("drawing")?.as_str()) {
        return Face::Drawing(name.to_owned());
    }
    let hex = j.and_then(|f| f.get("paint")?.as_str()).unwrap_or(RAW);
    let mark = j.and_then(|f| {
        let mark = f.get("mark")?;
        let width = mark.get("stroke").and_then(Json::as_f64).unwrap_or(6.0);
        Stroke::read(mark.get("path")?.as_str()?, width.clamp(1.0, 20.0) as f32)
    });
    Face::Case {
        paint: PAINTS.iter().find(|p| p.hex == hex).unwrap_or(&PAINTS[0]),
        mark,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Made {
        Made::read(serde_json::from_str(text).unwrap()).unwrap()
    }

    #[test]
    fn a_pedal_of_boreal_is_read() {
        let ember = read(include_str!("../../../pedals/ember/pedal.json"));
        assert_eq!(ember.name, "EMBER");
        assert!(!ember.after());
        assert_eq!(ember.face, Face::Drawing("ember".to_owned()));
        assert_eq!(ember.controls().count(), 6);
        assert_eq!(ember.trims[2].label, ["Pile faible", "Weak battery"]);
        assert!(read(include_str!("../../../pedals/whorl/pedal.json")).after());
    }

    /// What somebody else wrote can be anything: it is shown, never trusted.
    #[test]
    fn a_strange_file_has_a_face() {
        let sound = r#""sound":{"version":1,"circuit":[{"id":"a","block":"gain"}]}"#;
        let bare = read(&format!("{{{sound}}}"));
        assert_eq!((bare.name.as_str(), bare.after()), ("?", false));
        let Face::Case { paint, mark: None } = bare.face else {
            panic!("a bare box");
        };
        assert_eq!(paint.hex, RAW);
        let long = "X".repeat(5000);
        let odd = read(&format!(
            r##"{{"name":"{long}","category":"reverb","face":{{"paint":"#24506b","mark":{{"path":"M0 0Q10 10 20 0 L1e99 0"}}}},{sound}}}"##
        ));
        assert_eq!(odd.name.len(), 16);
        assert!(odd.after(), "by its kind");
        let Face::Case { paint, mark } = &odd.face else {
            panic!("a box");
        };
        assert_eq!(
            (paint.image, mark),
            ("lac", &None),
            "no line that is not one"
        );
        assert!(Made::read(json!({ "name": "NOTHING" })).is_err());
    }

    #[test]
    fn a_line_is_read_as_the_pen_writes_it() {
        let line = Stroke::read("M10 20Q20 20 30 40L50 60", 6.0).unwrap();
        assert_eq!(line.lines.len(), 1);
        assert_eq!(line.lines[0].len(), 6);
        assert_eq!(line.lines[0][4], [30.0, 40.0]);
        assert_eq!(line.lines[0][5], [50.0, 60.0]);
        for bad in ["", "L1 2", "M1", "Mx y", "Z"] {
            assert_eq!(Stroke::read(bad, 6.0), None, "{bad}");
        }
    }

    #[test]
    fn a_muted_part_lets_the_sound_through() {
        let ember = read(include_str!("../../../pedals/ember/pedal.json"));
        assert!(ember.heard(&[]).oversampled().is_some());
        let clean = ember.heard(&["clip".to_owned()]);
        assert!(clean.oversampled().is_none(), "no saturation left");
        assert_eq!(clean.circuit.len(), ember.heard(&[]).circuit.len());
    }
}
