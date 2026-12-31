//! A pedal on the bench, and every way to change it.
//!
//! A change makes the file another one; nothing here checks what the engine
//! accepts: the window reads the result with [`Made::read`] and keeps the
//! pedal it had when it is refused.

use crate::made::Made;
use crate::parts::{self, Param, Unit, note};
pub use boreal_blocks::Error;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value as Json, json};
use std::collections::BTreeMap;

/// Where every knob and screw stands, 0 to 10.
pub type Values = BTreeMap<String, f64>;

/// Knobs that a front holds, and screws inside.
pub const KNOBS: usize = 4;
pub const TRIMS: usize = 8;
/// Letters of a pedal's name, of a knob's and of a screw's.
pub const NAME: usize = 10;
pub const LABEL: usize = 9;
pub const TRIM: usize = 24;

/// The file, where its knobs stand, and the parts heard as if they were not
/// there. The website keeps its pedals in this form.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Work {
    pub pedal: Json,
    #[serde(default)]
    pub values: Values,
    #[serde(default)]
    pub muted: Vec<String>,
}

/// How a value moves as its knob turns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Taper {
    Lin,
    Exp,
    Inv,
}

impl Taper {
    pub const ALL: [Self; 3] = [Self::Lin, Self::Exp, Self::Inv];

    pub fn id(self) -> &'static str {
        match self {
            Self::Lin => "lin",
            Self::Exp => "exp",
            Self::Inv => "inv",
        }
    }

    pub fn at(self, from: f64, to: f64, t: f64) -> f64 {
        match self {
            Self::Lin => from + (to - from) * t,
            Self::Exp => from * (to / from).powf(t),
            Self::Inv => 1.0 / ((1.0 - t) / from + t / to),
        }
    }
}

/// How a value is set, when a knob or a screw takes it from one end to the
/// other.
#[derive(Clone, Debug, PartialEq)]
pub struct Bound {
    pub knob: String,
    pub from: f64,
    pub to: f64,
    pub taper: Taper,
}

impl Bound {
    pub fn read(n: &Json) -> Option<Self> {
        Some(Self {
            knob: n.get("knob")?.as_str()?.to_owned(),
            from: n.get("from")?.as_f64()?,
            to: n.get("to")?.as_f64()?,
            taper: match n.get("taper").and_then(Json::as_str) {
                Some("exp") => Taper::Exp,
                Some("inv") => Taper::Inv,
                _ => Taper::Lin,
            },
        })
    }

    fn write(&self, moved: Option<&Json>) -> Json {
        let mut n = json!({ "knob": self.knob, "from": self.from, "to": self.to });
        if self.taper != Taper::Lin {
            n["taper"] = self.taper.id().into();
        }
        if let Some(m) = moved {
            n["mod"] = m.clone();
        }
        n
    }
}

/// Five digits: more would only be noise in the file.
pub fn tidy(v: f64) -> f64 {
    digits(v, 5)
}

fn digits(v: f64, n: usize) -> f64 {
    format!("{v:.*e}", n - 1).parse().unwrap_or(v)
}

/// The value `n` of a file for these knobs.
pub(crate) fn at_values(n: &Json, values: &Values) -> f64 {
    if let Some(v) = n.as_f64() {
        return v;
    }
    if let Some(b) = Bound::read(n) {
        let t = values.get(&b.knob).copied().unwrap_or(5.0) / 10.0;
        return b.taper.at(b.from, b.to, t);
    }
    n.get("value").and_then(Json::as_f64).unwrap_or(0.0)
}

/// `n`, moved so that it is `to` now. One that follows a knob keeps its span
/// and slides.
fn slide(n: &Json, values: &Values, to: f64, min: f64, max: f64) -> Json {
    let fit = |v: f64| tidy(v.clamp(min, max));
    if let Some(mut b) = Bound::read(n) {
        let now = at_values(n, values);
        let go = |v: f64| match b.taper {
            Taper::Lin => v + to - now,
            _ => v * to / now,
        };
        (b.from, b.to) = (fit(go(b.from)), fit(go(b.to)));
        return b.write(n.get("mod"));
    }
    match n.get("mod") {
        Some(m) => json!({ "value": fit(to), "mod": m }),
        None => fit(to).into(),
    }
}

/// What can be printed on a box: capitals without accents, digits, spaces
/// and hyphens.
pub fn printed(text: &str, most: usize) -> String {
    text.chars()
        .flat_map(char::to_uppercase)
        .filter_map(|c| match c {
            'À' | 'Â' | 'Ä' | 'Á' | 'Ã' => Some('A'),
            'Ç' => Some('C'),
            'É' | 'È' | 'Ê' | 'Ë' => Some('E'),
            'Î' | 'Ï' | 'Í' => Some('I'),
            'Ô' | 'Ö' | 'Ó' | 'Õ' => Some('O'),
            'Ù' | 'Û' | 'Ü' | 'Ú' => Some('U'),
            'Ñ' => Some('N'),
            'A'..='Z' | '0'..='9' | ' ' | '-' => Some(c),
            _ => None,
        })
        .take(most)
        .collect()
}

/// What a screw's label may hold: the server refuses the rest.
pub fn written(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_alphanumeric() || " '’.+/-".contains(*c))
        .take(TRIM)
        .collect()
}

fn id(b: &Json) -> &str {
    b.get("id").and_then(Json::as_str).unwrap_or_default()
}

/// The names in `in`.
fn inputs(b: &Json) -> Option<Vec<String>> {
    match b.get("in")? {
        Json::String(s) => Some(vec![s.clone()]),
        Json::Array(a) => Some(
            a.iter()
                .filter_map(|s| Some(s.as_str()?.to_owned()))
                .collect(),
        ),
        _ => None,
    }
}

fn rename(b: &mut Json, name: impl Fn(&str) -> String) {
    let Some(from) = b.get_mut("in") else { return };
    match from {
        Json::String(s) => *s = name(s),
        Json::Array(a) => {
            for s in a {
                if let Json::String(s) = s {
                    *s = name(s);
                }
            }
        }
        _ => {}
    }
}

/// A source that means "the part just before", whichever it is.
const PREVIOUS: &str = "<";

/// The sources of every part, in the order of the circuit.
pub fn sources(circuit: &[Json]) -> Vec<Vec<String>> {
    let mut last = "input".to_owned();
    circuit
        .iter()
        .map(|b| {
            let from = inputs(b).unwrap_or_else(|| vec![last.clone()]);
            if !parts::is_control(b) {
                last = id(b).to_owned();
            }
            from
        })
        .collect()
}

fn loosen(circuit: &mut [Json]) {
    let mut last = "input".to_owned();
    for b in circuit {
        rename(b, |s| if s == last { PREVIOUS } else { s }.to_owned());
        if !parts::is_control(b) {
            last = id(b).to_owned();
        }
    }
}

/// Names the sources again: one that is no longer above becomes the part
/// just before. Then the values that follow a control part which is not
/// above any more stop moving.
fn settle(circuit: &mut [Json]) {
    let mut above = vec!["input".to_owned()];
    let mut drivers: Vec<String> = Vec::new();
    for b in circuit {
        let last = above.last().cloned().unwrap_or_default();
        rename(b, |s| {
            if above.iter().any(|a| a == s) {
                s.to_owned()
            } else {
                last.clone()
            }
        });
        let Some(o) = b.as_object_mut() else { continue };
        if o.get("in").and_then(Json::as_str) == Some(&last) {
            o.remove("in");
        }
        for v in o.values_mut() {
            still(v, |by| !drivers.iter().any(|d| d == by));
        }
        let name = id(b).to_owned();
        if parts::is_control(b) {
            drivers.push(name);
        } else {
            above.push(name);
        }
    }
}

/// Takes the movement away from `v` if it comes from a part that is `gone`.
fn still(v: &mut Json, gone: impl Fn(&str) -> bool) {
    let Some(o) = v.as_object_mut() else { return };
    let by = o.get("mod").and_then(|m| m.get("by")?.as_str());
    if !by.is_some_and(gone) {
        return;
    }
    o.remove("mod");
    if let Some(fixed) = o.get("value").cloned() {
        *v = fixed;
    }
}

impl Work {
    /// The pedal `made`, its knobs where its maker put them.
    pub fn of(made: &Made) -> Self {
        Self {
            values: made.controls().map(|c| (c.id.clone(), c.default)).collect(),
            pedal: made.json().clone(),
            muted: Vec::new(),
        }
    }

    /// A box with nothing in it but its volume.
    pub fn empty() -> Self {
        Self {
            pedal: json!({
                "id": "vide", "name": "BOITIER", "about": { "fr": "", "en": "" },
                "place": "before", "category": "overdrive",
                "face": { "enclosure": "stomp", "paint": crate::RAW },
                "knobs": [{ "id": "level", "label": "LEVEL", "name": { "fr": "Volume", "en": "Level" }, "default": 5 }],
                "sound": { "version": 1, "trims": [], "circuit": [
                    { "id": "level", "block": "gain", "db": { "knob": "level", "from": -20, "to": 20 } }
                ] }
            }),
            values: Values::from([("level".to_owned(), 5.0)]),
            muted: Vec::new(),
        }
    }

    /// A copy to work on: bare metal, under a name that is not `taken`.
    pub fn copy(&self, taken: impl Fn(&str) -> bool) -> Self {
        let mut copy = self.clone();
        copy.rename_apart(taken);
        if let Some(o) = copy.pedal.as_object_mut() {
            o.insert("about".into(), json!({ "fr": "", "en": "" }));
            o.insert(
                "face".into(),
                json!({ "enclosure": "stomp", "paint": crate::RAW }),
            );
            o.remove("author");
            o.remove("credits");
        }
        copy
    }

    /// Gives it a name that is not `taken`: its own, or with a number.
    pub fn rename_apart(&mut self, taken: impl Fn(&str) -> bool) {
        let name = self.name().to_owned();
        let bare = name.trim_end_matches(|c: char| c.is_ascii_digit());
        let bare = if bare.ends_with(' ') { bare } else { &name };
        let short: String = bare.chars().take(7).collect();
        let mut free = name.clone();
        let mut n = 2;
        while taken(&free) {
            free = format!("{} {n}", short.trim_end());
            n += 1;
        }
        if let Some(o) = self.pedal.as_object_mut() {
            o.insert("name".into(), free.into());
        }
    }

    pub fn name(&self) -> &str {
        self.pedal.get("name").and_then(Json::as_str).unwrap_or("?")
    }

    pub fn category(&self) -> &str {
        let kind = self.pedal.get("category").and_then(Json::as_str);
        kind.unwrap_or("overdrive")
    }

    pub fn circuit(&self) -> &[Json] {
        let circuit = self.pedal.pointer("/sound/circuit");
        circuit.and_then(Json::as_array).map_or(&[], Vec::as_slice)
    }

    fn circuit_mut(&mut self) -> Option<&mut Vec<Json>> {
        self.pedal.pointer_mut("/sound/circuit")?.as_array_mut()
    }

    /// The place of the part `name` in the circuit.
    pub fn find(&self, name: &str) -> Option<usize> {
        self.circuit().iter().position(|b| id(b) == name)
    }

    fn list(&self, of: &str) -> &[Json] {
        let list = self.pedal.pointer(of).and_then(Json::as_array);
        list.map_or(&[], Vec::as_slice)
    }

    /// The knobs, then the screws: their name in the file, and whether they
    /// are screws.
    pub fn controls(&self) -> impl Iterator<Item = (&str, bool)> {
        let knobs = self.list("/knobs").iter().map(|k| (id(k), false));
        knobs.chain(self.list("/sound/trims").iter().map(|k| (id(k), true)))
    }

    pub fn is_muted(&self, part: &str) -> bool {
        self.muted.iter().any(|m| m == part)
    }

    pub fn mute(&mut self, part: &str) {
        if self.is_muted(part) {
            self.muted.retain(|m| m != part);
        } else {
            self.muted.push(part.to_owned());
        }
    }

    pub fn set_name(&mut self, name: &str) {
        self.pedal["name"] = printed(name, NAME).into();
    }

    pub fn set_category(&mut self, kind: &str) {
        self.pedal["category"] = kind.into();
        let after = parts::goes_after(kind);
        self.pedal["place"] = if after { "after" } else { "before" }.into();
    }

    pub fn set_paint(&mut self, hex: &str) {
        let face = &mut self.pedal["face"];
        if face.get("paint").is_none() {
            *face = json!({ "enclosure": "stomp" });
        }
        face["paint"] = hex.into();
    }

    /// The name printed beside a knob, or beside a screw.
    pub fn set_label(&mut self, control: &str, text: &str) {
        for (list, key, text) in [
            ("/knobs", "name", printed(text, LABEL)),
            ("/sound/trims", "label", written(text)),
        ] {
            let list = self.pedal.pointer_mut(list).and_then(Json::as_array_mut);
            for k in list.into_iter().flatten().filter(|k| id(k) == control) {
                k[key] = json!({ "fr": text, "en": text });
                if key == "name" {
                    k["label"] = text.clone().into();
                }
            }
        }
    }

    /// Adds a knob to the front, or a screw inside; its name in the file.
    /// `None` when there is no room left.
    pub fn add_control(&mut self, screw: bool, name: &str) -> Option<String> {
        let (at, most, kind) = if screw {
            ("/sound/trims", TRIMS, "trim")
        } else {
            ("/knobs", KNOBS, "knob")
        };
        if self.list(at).len() >= most {
            return None;
        }
        let id = (1..)
            .map(|n| format!("{kind}_{n}"))
            .find(|id| !self.controls().any(|(c, _)| c == id))?;
        let made = if screw {
            let name = written(name);
            json!({ "id": id, "label": { "fr": name, "en": name }, "default": 5 })
        } else {
            let label = printed(name, LABEL);
            json!({ "id": id, "label": label.trim(), "name": { "fr": name, "en": name }, "default": 5 })
        };
        if screw && self.pedal.pointer(at).is_none() {
            self.pedal
                .get_mut("sound")?
                .as_object_mut()?
                .insert("trims".into(), json!([]));
        }
        self.pedal.pointer_mut(at)?.as_array_mut()?.push(made);
        self.values.insert(id.clone(), 5.0);
        Some(id)
    }

    /// Takes a knob or a screw away: what it moved stays where it was.
    pub fn drop_control(&mut self, control: &str) {
        fn walk(v: &mut Json, control: &str, values: &Values) {
            match v {
                Json::Array(a) => a.iter_mut().for_each(|v| walk(v, control, values)),
                Json::Object(o) => {
                    o.values_mut().for_each(|v| walk(v, control, values));
                    if o.get("knob").and_then(Json::as_str) != Some(control) {
                        return;
                    }
                    let now = tidy(at_values(v, values));
                    *v = match v.get("mod") {
                        Some(m) => json!({ "value": now, "mod": m }),
                        None => now.into(),
                    };
                }
                _ => {}
            }
        }
        let values = self.values.clone();
        for b in self.circuit_mut().into_iter().flatten() {
            walk(b, control, &values);
        }
        for list in ["/knobs", "/sound/trims"] {
            if let Some(list) = self.pedal.pointer_mut(list).and_then(Json::as_array_mut) {
                list.retain(|k| id(k) != control);
            }
        }
        self.values.remove(control);
    }

    // The circuit ------------------------------------------------------------

    /// Moves a part to the place `to`, counted without it.
    pub fn move_part(&mut self, from: usize, to: usize) {
        let Some(circuit) = self.circuit_mut() else {
            return;
        };
        if from >= circuit.len() {
            return;
        }
        loosen(circuit);
        let part = circuit.remove(from);
        circuit.insert(to.min(circuit.len()), part);
        settle(circuit);
    }

    /// Where a part goes to swap with the next one that is heard, before it
    /// or after it; `None` at the end.
    pub fn neighbour(&self, i: usize, later: bool) -> Option<usize> {
        let circuit = self.circuit();
        let heard = |k: &usize| !parts::is_control(&circuit[*k]);
        if later {
            (i + 1..circuit.len()).find(heard)
        } else {
            (0..i).rev().find(heard)
        }
    }

    pub fn remove_part(&mut self, i: usize) {
        let from = sources(self.circuit());
        let Some(circuit) = self.circuit_mut() else {
            return;
        };
        if i >= circuit.len() {
            return;
        }
        let before = from[i].first().cloned().unwrap_or_else(|| "input".into());
        loosen(circuit);
        let gone = id(&circuit.remove(i)).to_owned();
        for b in circuit.iter_mut() {
            rename(b, |s| if s == gone { &before } else { s }.to_owned());
        }
        settle(circuit);
        self.muted.retain(|m| *m != gone);
    }

    /// Adds a part of the kind `block` before the place `i`, with the fields
    /// `more`; its name.
    pub fn insert_part(&mut self, i: usize, block: &str, more: &Json) -> String {
        let name = (1..)
            .map(|n| format!("{block}_{n}"))
            .find(|n| self.find(n).is_none())
            .unwrap_or_default();
        let mut part = json!({ "id": name, "block": block });
        let start = match block {
            "filter" => json!({ "shape": "lowpass", "freq": 3000 }),
            "clip" => json!({ "curve": "soft" }),
            "delay" => json!({ "ms": 320, "feedback": 0.35, "damp": 5000 }),
            "mix" => json!({ "levels": [0.7, 0.7] }),
            _ => json!({}),
        };
        for more in [&start, more] {
            for (k, v) in more.as_object().into_iter().flatten() {
                part[k] = v.clone();
            }
        }
        if parts::takes_two(&part) {
            part["in"] = json!(["input", PREVIOUS]);
        }
        if let Some(circuit) = self.circuit_mut() {
            loosen(circuit);
            circuit.insert(i.min(circuit.len()), part);
            settle(circuit);
        }
        name
    }

    /// The part `i` as it is in `other`, by its name: what "as it was" does.
    pub fn restore_part(&mut self, i: usize, other: &Self) {
        let name = self.circuit().get(i).map(|b| id(b).to_owned());
        let Some(was) = name.and_then(|n| other.find(&n)) else {
            return;
        };
        let was = other.circuit()[was].clone();
        if let Some(circuit) = self.circuit_mut() {
            circuit[i] = was;
            settle(circuit);
        }
    }

    // The values -------------------------------------------------------------

    /// The value `key` of the part `i` as the file has it, or its default.
    /// `levels.1` is the second level of a mix.
    pub fn number(&self, i: usize, key: &str, default: f64) -> Json {
        let part = self.circuit().get(i);
        let found = part.and_then(|b| match key.strip_prefix("levels.") {
            Some(k) => b.get("levels")?.get(k.parse::<usize>().ok()?),
            None => b.get(key),
        });
        found.cloned().unwrap_or_else(|| default.into())
    }

    fn put_number(&mut self, i: usize, key: &str, n: Json) {
        let count = sources(self.circuit()).get(i).map_or(0, Vec::len);
        let Some(b) = self.circuit_mut().and_then(|c| c.get_mut(i)) else {
            return;
        };
        let Some(k) = key.strip_prefix("levels.") else {
            b[key] = n;
            return;
        };
        if !b.get("levels").is_some_and(Json::is_array) {
            b["levels"] = vec![json!(1); count].into();
        }
        let level = k.parse::<usize>().ok().and_then(|k| b["levels"].get_mut(k));
        if let Some(level) = level {
            *level = n;
        }
    }

    /// The value now, with the knobs where they are.
    pub fn at(&self, i: usize, key: &str, default: f64) -> f64 {
        at_values(&self.number(i, key, default), &self.values)
    }

    /// The knob that takes this value from one end to the other.
    pub fn bound(&self, i: usize, key: &str) -> Option<Bound> {
        Bound::read(&self.number(i, key, 0.0))
    }

    /// Moves the value so that it is `to` now.
    pub fn slide(&mut self, i: usize, q: &Param, key: &str, to: f64) {
        let n = slide(
            &self.number(i, key, q.default),
            &self.values,
            to,
            q.min,
            q.max,
        );
        self.put_number(i, key, n);
    }

    /// Moves one end of the span that a knob gives to the value.
    pub fn set_end(&mut self, i: usize, q: &Param, key: &str, last: bool, to: f64) {
        let was = self.number(i, key, q.default);
        let Some(mut b) = Bound::read(&was) else {
            return;
        };
        let to = tidy(to.clamp(q.min, q.max));
        // A progression by ratio cannot reach zero.
        let to = if b.taper != Taper::Lin && to * if last { b.from } else { b.to } <= 0.0 {
            return;
        } else {
            to
        };
        if last {
            b.to = to;
        } else {
            b.from = to;
        }
        self.put_number(i, key, b.write(was.get("mod")));
    }

    pub fn set_taper(&mut self, i: usize, key: &str, taper: Taper) {
        let was = self.number(i, key, 0.0);
        if let Some(mut b) = Bound::read(&was)
            && (taper == Taper::Lin || b.from * b.to > 0.0)
        {
            b.taper = taper;
            self.put_number(i, key, b.write(was.get("mod")));
        }
    }

    /// Gives the value to a knob or a screw, or fixes it where it is now. A
    /// new knob takes the value about where it was, over a span that can be
    /// heard.
    pub fn bind(&mut self, i: usize, q: &Param, key: &str, knob: Option<&str>) {
        let was = self.number(i, key, q.default);
        let moved = was.get("mod").cloned();
        let now = at_values(&was, &self.values);
        let n = match (knob, Bound::read(&was)) {
            (None, _) => match moved {
                Some(m) => json!({ "value": tidy(now), "mod": m }),
                None => tidy(now).into(),
            },
            (Some(knob), Some(b)) => Bound {
                knob: knob.to_owned(),
                ..b
            }
            .write(moved.as_ref()),
            (Some(knob), None) => {
                let t = self.values.get(knob).copied().unwrap_or(5.0) / 10.0;
                let fit = |v: f64| {
                    let v = v.clamp(q.min, q.max);
                    if q.unit == Unit::Semitones {
                        note(v)
                    } else {
                        digits(v, 3)
                    }
                };
                let (from, to, taper) = if q.log {
                    let now = now.max(q.min);
                    (now / 4f64.powf(t), now * 4f64.powf(1.0 - t), Taper::Exp)
                } else {
                    let span = (q.max - q.min) * 0.3;
                    (now - span * t, now + span * (1.0 - t), Taper::Lin)
                };
                Bound {
                    knob: knob.to_owned(),
                    from: fit(from),
                    to: fit(to),
                    taper,
                }
                .write(moved.as_ref())
            }
        };
        self.put_number(i, key, n);
    }

    fn part_mut(&mut self, i: usize) -> Option<&mut Map<String, Json>> {
        self.circuit_mut()?.get_mut(i)?.as_object_mut()
    }

    /// A text choice of the part: its slope, its stages, its wave.
    pub fn choose(&mut self, i: usize, key: &str, v: Json) {
        if let Some(b) = self.part_mut(i) {
            b.insert(key.to_owned(), v);
        }
    }

    pub fn set_shape(&mut self, i: usize, shape: &str) {
        let Some(b) = self.part_mut(i) else { return };
        b.insert("shape".into(), shape.into());
        if !matches!(shape, "lowpass" | "highpass") {
            b.remove("slope");
        }
        if parts::has_strength(shape) && !b.contains_key("db") {
            b.insert("db".into(), 6.into());
        }
    }

    pub fn set_curve(&mut self, i: usize, curve: &str) {
        if let Some(b) = self.part_mut(i) {
            b.remove("points");
            b.insert("curve".into(), curve.into());
        }
    }

    /// The curve as it was drawn.
    pub fn set_points(&mut self, i: usize, curve: &Curve) {
        let round = |v: f64| (v * 1000.0).round() / 1000.0;
        let points: Vec<Json> = (0..Curve::POINTS)
            .map(|k| json!([round(Curve::x(k)), round(curve.0[k])]))
            .collect();
        if let Some(b) = self.part_mut(i) {
            b.remove("curve");
            b.insert("points".into(), points.into());
        }
    }

    /// The knobs and screws that move the part `i`.
    pub fn knobs_of(&self, i: usize) -> Vec<String> {
        fn look(v: &Json, found: &mut Vec<String>) {
            match v {
                Json::Object(o) => {
                    if let Some(k) = o.get("knob").and_then(Json::as_str)
                        && !found.iter().any(|f| f == k)
                    {
                        found.push(k.to_owned());
                    }
                    o.values().for_each(|v| look(v, found));
                }
                Json::Array(a) => a.iter().for_each(|v| look(v, found)),
                _ => {}
            }
        }
        let mut found = Vec::new();
        if let Some(b) = self.circuit().get(i) {
            look(b, &mut found);
        }
        found
    }

    /// The control parts that move the part `i`, by their places.
    pub fn drivers_of(&self, i: usize) -> Vec<usize> {
        let fields = self.circuit().get(i).and_then(Json::as_object);
        let by = |v: &Json| {
            v.pointer("/mod/by")
                .and_then(Json::as_str)
                .map(str::to_owned)
        };
        let names = fields.into_iter().flatten().filter_map(|(_, v)| by(v));
        let mut all: Vec<usize> = names.filter_map(|n| self.find(&n)).collect();
        all.dedup();
        all
    }
}

/// The value `n` of a file, with the knobs at `values`.
pub fn number_at(n: &Json, values: &Values) -> f64 {
    at_values(n, values)
}

/// A curve as the pen draws it: the height at each of its points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Curve(pub [f64; Self::POINTS]);

impl Curve {
    pub const POINTS: usize = 17;
    /// From `-REACH` to `REACH`.
    pub const REACH: f64 = 3.0;
    pub const TOP: f64 = 1.25;

    pub fn x(k: usize) -> f64 {
        -Self::REACH + 2.0 * Self::REACH * k as f64 / (Self::POINTS - 1) as f64
    }

    /// The points of the part `b`, read on the pen's own grid; `otherwise`
    /// is the height of a curve that has a name.
    pub fn read(b: &Json, otherwise: impl Fn(f64) -> f64) -> Self {
        let points: Option<Vec<[f64; 2]>> = b.get("points").and_then(Json::as_array).map(|a| {
            let read = |p: &Json| Some([p.get(0)?.as_f64()?, p.get(1)?.as_f64()?]);
            a.iter().filter_map(read).collect()
        });
        Self(std::array::from_fn(|k| {
            let x = Self::x(k);
            let Some(points) = points.as_ref().filter(|p| !p.is_empty()) else {
                return otherwise(x);
            };
            match points.iter().position(|p| p[0] >= x) {
                None => points[points.len() - 1][1],
                Some(0) => points[0][1],
                Some(n) => {
                    let ([ax, ay], [bx, by]) = (points[n - 1], points[n]);
                    ay + (by - ay) * (x - ax) / (bx - ax).max(1e-9)
                }
            }
        }))
    }

    /// The pen goes from `a` to `b`. `both` draws the other half alike.
    pub fn stroke(&mut self, a: [f64; 2], b: [f64; 2], both: bool) {
        let last = Self::POINTS - 1;
        let near = ((b[0] + Self::REACH) / (2.0 * Self::REACH) * last as f64).round();
        for i in 0..=last {
            let x = Self::x(i);
            let inside = x >= a[0].min(b[0]) && x <= a[0].max(b[0]);
            if !inside && i as f64 != near {
                continue;
            }
            let y = if inside && a[0] != b[0] {
                a[1] + (b[1] - a[1]) * (x - a[0]) / (b[0] - a[0])
            } else {
                b[1]
            }
            .clamp(-Self::TOP, Self::TOP);
            self.0[i] = if both && i == last / 2 { 0.0 } else { y };
            if both {
                self.0[last - i] = -self.0[i];
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parts::PARTS;

    fn pedal(text: &str) -> Work {
        Work::of(&Made::read(serde_json::from_str(text).unwrap()).unwrap())
    }

    fn all() -> Vec<Work> {
        [
            include_str!("../../../pedals/ember/pedal.json"),
            include_str!("../../../pedals/anvil/pedal.json"),
            include_str!("../../../pedals/burr/pedal.json"),
            include_str!("../../../pedals/whorl/pedal.json"),
            include_str!("../../../pedals/wake/pedal.json"),
        ]
        .map(pedal)
        .into()
    }

    fn plays(w: &Work) {
        if let Err(e) = Made::read(w.pedal.clone()) {
            panic!("{e}\n{}", w.pedal["sound"]);
        }
    }

    /// With every source named as a change names it.
    fn settled(mut w: Work) -> Work {
        w.move_part(0, 0);
        w
    }

    fn param(key: &str) -> &'static Param {
        PARTS
            .iter()
            .flat_map(|p| p.params)
            .find(|p| p.key == key)
            .unwrap()
    }

    #[test]
    fn an_empty_box_plays() {
        plays(&Work::empty());
    }

    /// Whatever is moved or taken away, the engine takes what is left,
    /// unless nothing is.
    #[test]
    fn any_part_moves_and_leaves() {
        for work in all() {
            let n = work.circuit().len();
            for from in 0..n {
                for to in 0..n {
                    let mut w = work.clone();
                    w.move_part(from, to);
                    assert_eq!(w.circuit().len(), n);
                    plays(&w);
                }
                let mut w = work.clone();
                w.remove_part(from);
                plays(&w);
            }
            let once = settled(work);
            assert_eq!(settled(once.clone()), once);
        }
    }

    #[test]
    fn any_part_can_be_added_anywhere() {
        for work in all().into_iter().map(settled) {
            for part in PARTS {
                for i in 0..=work.circuit().len() {
                    let mut w = work.clone();
                    let name = w.insert_part(i, part.block, &json!({}));
                    assert_eq!(w.find(&name), Some(i));
                    plays(&w);
                    w.remove_part(i);
                    assert_eq!(w, work, "{} at {i}", part.block);
                }
            }
        }
    }

    /// A value given to a knob is where it was, and stays there when the
    /// knob is taken away.
    #[test]
    fn a_knob_takes_a_value_where_it_was() {
        for (key, now) in [("freq", 720.0), ("db", -6.0), ("ms", 40.0)] {
            let q = param(key);
            let mut w = Work::empty();
            let block = PARTS.iter().find(|p| p.params.iter().any(|x| x.key == key));
            w.insert_part(0, block.unwrap().block, &json!({ key: now }));
            let knob = w.add_control(false, "Coupure").unwrap();
            w.values.insert(knob.clone(), 3.0);
            w.bind(0, q, key, Some(&knob));
            assert!((w.at(0, key, 0.0) / now - 1.0).abs() < 0.01, "{key}");
            assert_eq!(w.knobs_of(0), std::slice::from_ref(&knob));
            plays(&w);
            let was = w.at(0, key, 0.0);
            w.slide(0, q, key, now * 1.1);
            assert!(
                (w.at(0, key, 0.0) / (now * 1.1) - 1.0).abs() < 0.01,
                "{key}"
            );
            w.slide(0, q, key, was);
            w.drop_control(&knob);
            assert!((w.at(0, key, 0.0) / was - 1.0).abs() < 0.01, "{key}");
            assert!(w.bound(0, key).is_none());
            plays(&w);
        }
    }

    #[test]
    fn a_front_has_four_knobs_and_the_inside_eight_screws() {
        let mut w = Work::empty();
        assert_eq!(
            (0..9).filter_map(|_| w.add_control(false, "Été")).count(),
            3
        );
        assert_eq!((0..9).filter_map(|_| w.add_control(true, "Été")).count(), 8);
        plays(&w);
        let made = Made::read(w.pedal.clone()).unwrap();
        assert_eq!(made.knobs[1].label[0], "ETE");
        assert_eq!(made.trims[0].label[0], "Été");
    }

    /// A progression by ratio never gets an end on the other side of zero.
    #[test]
    fn ends_and_progressions_stay_playable() {
        let mut w = Work::empty();
        let q = param("db");
        w.set_taper(0, "db", Taper::Exp);
        assert_eq!(w.bound(0, "db").unwrap().taper, Taper::Lin, "-20 to 20");
        w.set_end(0, q, "db", false, 5.0);
        w.set_taper(0, "db", Taper::Exp);
        w.set_end(0, q, "db", true, -3.0);
        let b = w.bound(0, "db").unwrap();
        assert_eq!((b.from, b.to, b.taper), (5.0, 20.0, Taper::Exp));
        plays(&w);
    }

    #[test]
    fn levels_of_a_mix_are_values_like_the_others() {
        let mut w = pedal(include_str!("../../../pedals/ember/pedal.json"));
        let i = w.find("clean").unwrap();
        assert!((w.at(i, "levels.0", 1.0) - 1.0).abs() < 1e-9);
        let q = Param {
            min: -1.5,
            max: 1.5,
            ..*param("amount")
        };
        w.slide(i, &q, "levels.1", 0.5);
        assert!((w.at(i, "levels.1", 1.0) - 0.5).abs() < 1e-9);
        plays(&w);
        // Without a list of levels in the file.
        let mut w = Work::empty();
        w.insert_part(1, "mix", &json!({}));
        w.circuit_mut().unwrap()[1]
            .as_object_mut()
            .unwrap()
            .remove("levels");
        w.slide(1, &q, "levels.0", 0.25);
        assert_eq!(w.circuit()[1]["levels"], json!([0.25, 1]));
        plays(&w);
    }

    #[test]
    fn a_curve_is_drawn_with_a_pen() {
        let mut w = pedal(include_str!("../../../pedals/ember/pedal.json"));
        let i = w.find("clip").unwrap();
        let mut c = Curve::read(&w.circuit()[i], f64::tanh);
        assert!((c.0[16] - 3f64.tanh()).abs() < 1e-9);
        c.stroke([0.0, 0.0], [3.0, 0.9], true);
        assert_eq!((c.0[8], c.0[16], c.0[0]), (0.0, 0.9, -0.9));
        w.set_points(i, &c);
        plays(&w);
        let back = Curve::read(&w.circuit()[i], |_| 9.0);
        assert!(back.0.iter().zip(c.0).all(|(a, b)| (a - b).abs() < 1e-3));
        w.set_curve(i, "tube");
        plays(&w);
    }

    /// A copy has another name, no paint and no author.
    #[test]
    fn a_copy_starts_bare() {
        let ember = pedal(include_str!("../../../pedals/ember/pedal.json"));
        let copy = ember.copy(|n| ["EMBER", "EMBER 2"].contains(&n));
        assert_eq!(copy.name(), "EMBER 3");
        assert_eq!(copy.pedal["face"]["paint"], crate::RAW);
        assert!(copy.pedal.get("author").is_none());
        assert_eq!(copy.pedal["sound"], ember.pedal["sound"]);
        assert_eq!(printed("Été d’hiver-2 !", 20), "ETE DHIVER-2 ");
    }
}
