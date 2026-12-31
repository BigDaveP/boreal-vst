//! The pedal file: what it may say, and the checks on what it says.
//!
//! Anything can be in a file that comes from somebody else. Every number is
//! finite and inside its range, every list has a longest length, and a block
//! reads only blocks above it, so no file can loop, allocate without bound or
//! blow up.

use crate::curve::{Curve, DOMAIN};
use serde_json::{Map, Value as Json};

/// Version of the `sound` part. A file with a higher one is refused.
///
/// 2 adds `reverb`, `pitch`, and `quality` on `clip` and `octave`.
/// What a file holds decides the version it should say: [`Pedal::version`].
pub const VERSION: u64 = 2;

/// Longest lists and largest sizes of a file.
pub mod limits {
    pub const FILE_BYTES: usize = 64 * 1024;
    pub const BLOCKS: usize = 32;
    pub const KNOBS: usize = 8;
    pub const TRIMS: usize = 8;
    pub const INPUTS: usize = 6;
    pub const POINTS: usize = 17;
    pub const ID_LEN: usize = 32;
    /// Total of the delay lines, ms.
    pub const DELAY_MS: f32 = 4_000.0;
    /// Work of the whole circuit, in the units of `BlockSpec::cost`.
    pub const COST: f32 = 200.0;
}

/// Why a file is refused: where, and what.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    pub at: String,
    pub what: String,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.at, self.what)
    }
}

impl std::error::Error for Error {}

type Res<T> = Result<T, Error>;

fn err<T>(at: impl Into<String>, what: impl Into<String>) -> Res<T> {
    Err(Error {
        at: at.into(),
        what: what.into(),
    })
}

/// A number of a block: its name in the file, its range and its default.
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct ParamSpec {
    pub name: &'static str,
    pub min: f32,
    pub max: f32,
    pub default: f32,
    pub unit: &'static str,
}

/// A kind of block: the source of the checks, of the documentation and of the
/// workshop's controls.
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct BlockSpec {
    pub name: &'static str,
    pub params: &'static [ParamSpec],
    /// Text settings: name, then what it may be; the first is the default.
    pub options: &'static [(&'static str, &'static [&'static str])],
    /// It gives a control signal, not a sound.
    pub control: bool,
    /// It makes new frequencies: it runs oversampled.
    pub oversampled: bool,
    /// Work per sample, relative to a `gain`.
    pub cost: f32,
}

const fn p(name: &'static str, min: f32, max: f32, default: f32, unit: &'static str) -> ParamSpec {
    ParamSpec {
        name,
        min,
        max,
        default,
        unit,
    }
}

const fn block(
    name: &'static str,
    params: &'static [ParamSpec],
    options: &'static [(&'static str, &'static [&'static str])],
    cost: f32,
) -> BlockSpec {
    BlockSpec {
        name,
        params,
        options,
        control: false,
        oversampled: false,
        cost,
    }
}

/// `high` folds less for the same sound, and works more.
const QUALITY: (&str, &[&str]) = ("quality", &["normal", "high"]);

const FILTER_SHAPES: &[&str] = &[
    "lowpass",
    "highpass",
    "bandpass",
    "notch",
    "peak",
    "lowshelf",
    "highshelf",
];

pub const BLOCKS: &[BlockSpec] = &[
    block("gain", &[p("db", -80.0, 80.0, 0.0, "dB")], &[], 1.0),
    block(
        "filter",
        &[
            p("freq", 10.0, 100_000.0, 1_000.0, "Hz"),
            p("q", 0.1, 20.0, 0.707, ""),
            p("db", -30.0, 30.0, 0.0, "dB"),
        ],
        &[("shape", FILTER_SHAPES), ("slope", &["12", "6"])],
        2.0,
    ),
    BlockSpec {
        oversampled: true,
        ..block(
            "clip",
            &[
                p("bias", -2.0, 2.0, 0.0, ""),
                p("headroom", 0.05, 4.0, 1.0, ""),
            ],
            &[("curve", &Curve::NAMES), QUALITY],
            4.0,
        )
    },
    block("mix", &[p("levels", -4.0, 4.0, 1.0, "")], &[], 1.0),
    block("blend", &[p("amount", 0.0, 1.0, 0.5, "")], &[], 1.0),
    block(
        "delay",
        &[
            p("ms", 0.05, 2_000.0, 300.0, "ms"),
            p("feedback", -0.95, 0.95, 0.0, ""),
            p("damp", 200.0, 20_000.0, 20_000.0, "Hz"),
        ],
        &[],
        4.0,
    ),
    block(
        "phaser",
        &[
            p("freq", 20.0, 10_000.0, 650.0, "Hz"),
            p("feedback", -0.95, 0.95, 0.0, ""),
        ],
        &[("stages", &["4", "2", "6", "8", "10", "12"])],
        4.0,
    ),
    block(
        "octave",
        &[p("track", 60.0, 1_000.0, 300.0, "Hz")],
        &[QUALITY],
        3.0,
    ),
    block("pitch", &[p("shift", -24.0, 24.0, 12.0, "st")], &[], 20.0),
    block(
        "reverb",
        &[
            p("decay", 0.1, 20.0, 2.0, "s"),
            p("size", 0.1, 1.0, 0.6, ""),
            p("damp", 200.0, 20_000.0, 5_000.0, "Hz"),
            p("motion", 0.0, 1.0, 0.3, ""),
        ],
        &[],
        40.0,
    ),
    BlockSpec {
        control: true,
        ..block(
            "envelope",
            &[
                p("threshold", -80.0, 0.0, -40.0, "dB"),
                p("range", 1.0, 80.0, 40.0, "dB"),
                p("attack", 0.1, 500.0, 5.0, "ms"),
                p("release", 1.0, 5_000.0, 100.0, "ms"),
            ],
            &[],
            2.0,
        )
    },
    BlockSpec {
        control: true,
        ..block(
            "lfo",
            &[
                p("rate", 0.01, 20.0, 1.0, "Hz"),
                p("spread", 0.0, 0.5, 0.25, ""),
            ],
            &[("wave", &["sine", "triangle", "square"])],
            0.5,
        )
    },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    LowPass,
    HighPass,
    BandPass,
    Notch,
    Peak,
    LowShelf,
    HighShelf,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wave {
    Sine,
    Triangle,
    Square,
}

#[derive(Clone, Debug)]
pub enum Kind {
    Gain,
    Filter {
        shape: Shape,
        gentle: bool,
    },
    /// `true`: high quality.
    Clip(Curve, bool),
    Mix,
    Blend,
    Delay,
    Phaser {
        stages: usize,
    },
    Octave {
        high: bool,
    },
    Pitch,
    Reverb,
    Envelope,
    Lfo(Wave),
}

impl Kind {
    /// Between two clips, it still works at the plain rate.
    pub(crate) fn works_aside(&self) -> bool {
        matches!(self, Self::Reverb | Self::Pitch)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// What comes into the pedal.
    Input,
    /// The output of a block, by its place in the circuit.
    Node(usize),
}

/// How a value moves between `from` and `to` as the knob turns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Taper {
    Lin,
    /// The same ratio per step: for frequencies and times.
    Exp,
    /// `1 / value` is linear: the cutoff of a real pot and capacitor.
    Inv,
}

impl Taper {
    pub fn at(self, from: f32, to: f32, t: f32) -> f32 {
        if t <= 0.0 {
            return from;
        }
        if t >= 1.0 {
            return to;
        }
        match self {
            Self::Lin => from + (to - from) * t,
            Self::Exp => from * (to / from).powf(t),
            Self::Inv => 1.0 / (1.0 / from + (1.0 / to - 1.0 / from) * t),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Base {
    Fixed(f32),
    /// `knob`: place among the knobs, then the trims.
    Knob {
        knob: usize,
        from: f32,
        to: f32,
        taper: Taper,
    },
}

/// How far a control signal moves a value.
pub type Amount = Base;

/// `amount` times the control signal is added to the value; for a
/// frequency, it is in octaves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Modulation {
    /// Place of an `envelope` or an `lfo` in the circuit.
    pub by: usize,
    pub amount: Amount,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Value {
    pub base: Base,
    pub modulation: Option<Modulation>,
}

#[derive(Clone, Debug)]
pub struct Node {
    pub id: String,
    pub spec: &'static BlockSpec,
    pub kind: Kind,
    pub inputs: Vec<Source>,
    /// One per `spec.params`; for a `mix`, one level per input.
    pub values: Vec<Value>,
}

impl Node {
    pub fn param(&self, i: usize) -> &'static ParamSpec {
        &self.spec.params[i.min(self.spec.params.len() - 1)]
    }
}

/// A knob of the face, or a trim inside. 0 to 10.
#[derive(Clone, Debug, PartialEq)]
pub struct Control {
    pub id: String,
    pub default: f32,
}

/// The part of a pedal file that makes the sound.
#[derive(Clone, Debug)]
pub struct Pedal {
    pub knobs: Vec<Control>,
    pub trims: Vec<Control>,
    pub circuit: Vec<Node>,
    /// Place of the block that is heard.
    pub output: usize,
}

fn object<'a>(j: &'a Json, at: &str) -> Res<&'a Map<String, Json>> {
    match j.as_object() {
        Some(o) => Ok(o),
        None => err(at, "should be an object"),
    }
}

fn list<'a>(j: &'a Json, at: &str, most: usize) -> Res<&'a Vec<Json>> {
    match j.as_array() {
        Some(a) if a.len() <= most => Ok(a),
        Some(a) => err(at, format!("{} entries, {most} at most", a.len())),
        None => err(at, "should be a list"),
    }
}

fn number(j: &Json, at: &str, min: f32, max: f32) -> Res<f32> {
    match j.as_f64().map(|v| v as f32) {
        Some(v) if v.is_finite() && v >= min && v <= max => Ok(v),
        Some(v) => err(at, format!("{v} is outside {min} to {max}")),
        None => err(at, "should be a number"),
    }
}

fn text<'a>(j: &'a Json, at: &str) -> Res<&'a str> {
    match j.as_str() {
        Some(s) => Ok(s),
        None => err(at, "should be a text"),
    }
}

fn identifier(j: Option<&Json>, at: &str) -> Res<String> {
    let Some(j) = j else {
        return err(at, "needs an `id`");
    };
    let id = text(j, at)?;
    let fine = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_';
    if id.is_empty() || id.len() > limits::ID_LEN || !id.chars().all(fine) {
        return err(at, "an `id` is 1 to 32 of a-z, 0-9 and _");
    }
    Ok(id.to_owned())
}

fn controls(j: Option<&Json>, at: &str, most: usize) -> Res<Vec<Control>> {
    let Some(j) = j else { return Ok(Vec::new()) };
    list(j, at, most)?
        .iter()
        .enumerate()
        .map(|(i, j)| {
            let at = format!("{at}[{i}]");
            let o = object(j, &at)?;
            Ok(Control {
                id: identifier(o.get("id"), &at)?,
                default: match o.get("default") {
                    Some(d) => number(d, &format!("{at}.default"), 0.0, 10.0)?,
                    None => 5.0,
                },
            })
        })
        .collect()
}

/// What the values of a circuit may refer to.
struct Names<'a> {
    controls: Vec<&'a str>,
}

impl Names<'_> {
    fn base(&self, o: &Map<String, Json>, at: &str, min: f32, max: f32, default: f32) -> Res<Base> {
        let Some(name) = o.get("knob") else {
            return Ok(Base::Fixed(match o.get("value") {
                Some(v) => number(v, at, min, max)?,
                None => default,
            }));
        };
        let name = text(name, at)?;
        let Some(knob) = self.controls.iter().position(|c| *c == name) else {
            return err(at, format!("no knob or trim named `{name}`"));
        };
        let end = |key: &str| match o.get(key) {
            Some(v) => number(v, &format!("{at}.{key}"), min, max),
            None => err(at, format!("needs `{key}`")),
        };
        let (from, to) = (end("from")?, end("to")?);
        let taper = match o.get("taper").map(|t| text(t, at)).transpose()? {
            None | Some("lin") => Taper::Lin,
            Some("exp") => Taper::Exp,
            Some("inv") => Taper::Inv,
            Some(t) => return err(at, format!("unknown taper `{t}`")),
        };
        if taper != Taper::Lin && from * to <= 0.0 {
            return err(at, "this taper cannot start, end or pass at 0");
        }
        Ok(Base::Knob {
            knob,
            from,
            to,
            taper,
        })
    }

    fn value(&self, j: Option<&Json>, at: &str, spec: &ParamSpec, before: &[Node]) -> Res<Value> {
        let fixed = |v| Value {
            base: Base::Fixed(v),
            modulation: None,
        };
        let Some(j) = j else {
            return Ok(fixed(spec.default));
        };
        let Some(o) = j.as_object() else {
            return Ok(fixed(number(j, at, spec.min, spec.max)?));
        };
        known(o, at, &["value", "knob", "from", "to", "taper", "mod"])?;
        let base = self.base(o, at, spec.min, spec.max, spec.default)?;
        let modulation = match o.get("mod") {
            None => None,
            Some(m) => {
                let at = format!("{at}.mod");
                let m = object(m, &at)?;
                known(m, &at, &["by", "amount"])?;
                let by = text(m.get("by").unwrap_or(&Json::Null), &at)?;
                let Some(by) = before.iter().position(|n| n.id == by && n.spec.control) else {
                    return err(at, format!("no `envelope` or `lfo` named `{by}` above"));
                };
                let span = if spec.unit == "Hz" {
                    10.0
                } else {
                    spec.max - spec.min
                };
                let amount = match m.get("amount") {
                    None => return err(at, "needs `amount`"),
                    Some(Json::Object(o)) => {
                        known(o, &at, &["value", "knob", "from", "to", "taper"])?;
                        self.base(o, &at, -span, span, 0.0)?
                    }
                    Some(v) => Base::Fixed(number(v, &at, -span, span)?),
                };
                Some(Modulation { by, amount })
            }
        };
        Ok(Value { base, modulation })
    }
}

/// A misspelled setting is an error, not a setting left at its default.
fn known(o: &Map<String, Json>, at: &str, keys: &[&str]) -> Res<()> {
    match o.keys().find(|k| !keys.contains(&k.as_str())) {
        Some(k) => err(at, format!("unknown field `{k}`")),
        None => Ok(()),
    }
}

fn option(o: &Map<String, Json>, at: &str, name: &str, choices: &'static [&str]) -> Res<usize> {
    let Some(j) = o.get(name) else { return Ok(0) };
    let given = match j {
        Json::Number(n) => n.to_string(),
        _ => text(j, at)?.to_owned(),
    };
    match choices.iter().position(|c| *c == given) {
        Some(i) => Ok(i),
        None => err(
            format!("{at}.{name}"),
            format!("`{given}` is not one of {}", choices.join(", ")),
        ),
    }
}

fn drawn(j: &Json, at: &str) -> Res<Curve> {
    let points = list(j, at, limits::POINTS)?
        .iter()
        .map(|p| {
            let p = list(p, at, 2)?;
            if p.len() != 2 {
                return err(at, "a point is [x, y]");
            }
            Ok((
                number(&p[0], at, -DOMAIN, DOMAIN)?,
                number(&p[1], at, -1.5, 1.5)?,
            ))
        })
        .collect::<Res<Vec<_>>>()?;
    if points.len() < 2 {
        return err(at, "needs 2 points at least");
    }
    if points.windows(2).any(|w| w[1].0 - w[0].0 < 0.01) {
        return err(at, "the points go from left to right, 0.01 apart at least");
    }
    Ok(Curve::drawn(&points))
}

impl Pedal {
    /// Reads `knobs` and `sound` of a pedal file; the rest (name, face,
    /// author...) is left to others.
    pub fn parse(file: &str) -> Res<Self> {
        if file.len() > limits::FILE_BYTES {
            return err("file", format!("larger than {} bytes", limits::FILE_BYTES));
        }
        let j: Json = serde_json::from_str(file).or_else(|e| err("file", e.to_string()))?;
        let top = object(&j, "file")?;
        let knobs = controls(top.get("knobs"), "knobs", limits::KNOBS)?;
        let sound = object(top.get("sound").unwrap_or(&Json::Null), "sound")?;
        known(sound, "sound", &["version", "trims", "circuit"])?;
        match sound.get("version").and_then(Json::as_u64) {
            Some(1..=VERSION) => {}
            Some(v) => {
                return err("sound.version", format!("{v} needs a more recent Boréal"));
            }
            None => return err("sound.version", "should be 1"),
        }
        let trims = controls(sound.get("trims"), "sound.trims", limits::TRIMS)?;
        let names = Names {
            controls: knobs.iter().chain(&trims).map(|c| c.id.as_str()).collect(),
        };
        for (i, n) in names.controls.iter().enumerate() {
            if names.controls[..i].contains(n) {
                return err("knobs", format!("two knobs or trims named `{n}`"));
            }
        }
        let blocks = list(
            sound.get("circuit").unwrap_or(&Json::Null),
            "circuit",
            limits::BLOCKS,
        )?;
        let mut circuit: Vec<Node> = Vec::with_capacity(blocks.len());
        for (i, j) in blocks.iter().enumerate() {
            let node = read_block(j, &format!("circuit[{i}]"), &names, &circuit)?;
            circuit.push(node);
        }
        let Some(output) = circuit.iter().rposition(|n| !n.spec.control) else {
            return err("circuit", "needs a block that gives a sound");
        };
        let pedal = Self {
            circuit,
            output,
            trims,
            knobs,
        };
        let delay = pedal.delay_ms();
        if delay > limits::DELAY_MS {
            return err(
                "circuit",
                format!(
                    "{delay:.0} ms of delay in all, {} at most",
                    limits::DELAY_MS
                ),
            );
        }
        let cost = pedal.cost();
        if cost > limits::COST {
            return err(
                "circuit",
                format!("too much work: {cost:.0}, {} at most", limits::COST),
            );
        }
        Ok(pedal)
    }

    /// First and last oversampled blocks: everything between them is
    /// oversampled too, so the pedal goes up and down once.
    pub fn oversampled(&self) -> Option<(usize, usize)> {
        let first = self.circuit.iter().position(|n| n.spec.oversampled)?;
        let last = self.circuit.iter().rposition(|n| n.spec.oversampled)?;
        Some((first, last))
    }

    /// The version of the format this circuit asks for: an engine that knows
    /// no more than the one before could not play it.
    pub fn version(&self) -> u64 {
        let new = self.circuit.iter().any(|n| {
            matches!(
                n.kind,
                Kind::Reverb | Kind::Pitch | Kind::Clip(_, true) | Kind::Octave { high: true }
            )
        });
        1 + u64::from(new)
    }

    /// Work per sample, in the units of [`BlockSpec::cost`].
    pub fn cost(&self) -> f32 {
        let span = self.oversampled();
        self.circuit
            .iter()
            .enumerate()
            .map(|(i, n)| {
                let hi = span.is_some_and(|(a, b)| (a..=b).contains(&i));
                let size = match n.kind {
                    Kind::Phaser { stages } => stages as f32 / 4.0,
                    Kind::Mix => n.inputs.len() as f32,
                    Kind::Clip(_, true) => 1.25,
                    Kind::Octave { high: true } => 1.5,
                    _ => 1.0,
                };
                let work = n.spec.cost * size;
                match hi {
                    // Down and up again.
                    true if n.kind.works_aside() => work + 12.0,
                    true => 4.0 * work,
                    false => work,
                }
            })
            .sum::<f32>()
            + if span.is_some() { 12.0 } else { 0.0 }
    }

    /// Longest delay each `delay` can be asked for, added up.
    fn delay_ms(&self) -> f32 {
        self.circuit
            .iter()
            .filter(|n| matches!(n.kind, Kind::Delay))
            .map(|n| n.values[0].highest().min(n.spec.params[0].max))
            .sum()
    }
}

impl Base {
    fn highest(self) -> f32 {
        match self {
            Self::Fixed(v) => v,
            Self::Knob { from, to, .. } => from.max(to),
        }
    }

    fn lowest(self) -> f32 {
        match self {
            Self::Fixed(v) => v,
            Self::Knob { from, to, .. } => from.min(to),
        }
    }
}

impl Value {
    /// The highest this can be asked to go, before its range stops it.
    pub fn highest(&self) -> f32 {
        let swing = self.modulation.map_or(0.0, |m| {
            m.amount.highest().abs().max(m.amount.lowest().abs())
        });
        self.base.highest() + swing
    }
}

fn read_block(j: &Json, at: &str, names: &Names, before: &[Node]) -> Res<Node> {
    let o = object(j, at)?;
    let id = identifier(o.get("id"), at)?;
    let at = format!("{at} `{id}`");
    if id == "input" || before.iter().any(|n| n.id == id) {
        return err(at, "this `id` is already taken");
    }
    let name = text(
        o.get("block").unwrap_or(&Json::Null),
        &format!("{at}.block"),
    )?;
    let Some(spec) = BLOCKS.iter().find(|b| b.name == name) else {
        return err(at, format!("no block named `{name}`"));
    };
    let mut keys = vec!["id", "block", "in", "points"];
    keys.extend(spec.params.iter().map(|p| p.name));
    keys.extend(spec.options.iter().map(|o| o.0));
    if spec.name != "clip" {
        keys.retain(|k| *k != "points");
    }
    if spec.name == "lfo" {
        keys.retain(|k| *k != "in");
    }
    known(o, &at, &keys)?;

    let source = |j: &Json| {
        let name = text(j, &format!("{at}.in"))?;
        if name == "input" {
            return Ok(Source::Input);
        }
        match before.iter().position(|n| n.id == name && !n.spec.control) {
            Some(i) => Ok(Source::Node(i)),
            None => err(format!("{at}.in"), format!("no sound named `{name}` above")),
        }
    };
    let previous = before
        .iter()
        .rposition(|n| !n.spec.control)
        .map_or(Source::Input, Source::Node);
    let inputs = match o.get("in") {
        _ if spec.name == "lfo" => vec![],
        None => vec![previous],
        Some(Json::Array(a)) => {
            list(&o["in"], &format!("{at}.in"), limits::INPUTS)?;
            a.iter().map(source).collect::<Res<Vec<_>>>()?
        }
        Some(j) => vec![source(j)?],
    };
    let wanted = match spec.name {
        "mix" => 1..=limits::INPUTS,
        "blend" => 2..=2,
        "lfo" => 0..=0,
        _ => 1..=1,
    };
    if !wanted.contains(&inputs.len()) {
        return err(
            format!("{at}.in"),
            format!("{} inputs, {} wanted", inputs.len(), wanted.end()),
        );
    }

    let pick = |name: &str| {
        let (_, choices) = spec.options.iter().find(|(n, _)| *n == name).unwrap();
        option(o, &at, name, choices).map(|i| (i, choices[i]))
    };
    let kind = match spec.name {
        "gain" => Kind::Gain,
        "filter" => {
            const SHAPES: [Shape; 7] = [
                Shape::LowPass,
                Shape::HighPass,
                Shape::BandPass,
                Shape::Notch,
                Shape::Peak,
                Shape::LowShelf,
                Shape::HighShelf,
            ];
            let (shape, gentle) = (SHAPES[pick("shape")?.0], pick("slope")?.0 == 1);
            if gentle && !matches!(shape, Shape::LowPass | Shape::HighPass) {
                return err(at, "slope 6 is for lowpass and highpass only");
            }
            Kind::Filter { shape, gentle }
        }
        "clip" => {
            let high = pick("quality")?.0 == 1;
            let curve = match o.get("points") {
                Some(_) if o.contains_key("curve") => {
                    return err(at, "either `curve` or `points`, not both");
                }
                Some(p) => drawn(p, &format!("{at}.points"))?,
                None => Curve::named(pick("curve")?.1).expect("a listed curve exists"),
            };
            Kind::Clip(if high { curve.tabled() } else { curve }, high)
        }
        "mix" => Kind::Mix,
        "blend" => Kind::Blend,
        "delay" => Kind::Delay,
        "phaser" => Kind::Phaser {
            stages: pick("stages")?
                .1
                .parse()
                .expect("a listed count is a number"),
        },
        "octave" => Kind::Octave {
            high: pick("quality")?.0 == 1,
        },
        "pitch" => Kind::Pitch,
        "reverb" => Kind::Reverb,
        "envelope" => Kind::Envelope,
        _ => Kind::Lfo([Wave::Sine, Wave::Triangle, Wave::Square][pick("wave")?.0]),
    };

    let values = if spec.name == "mix" {
        let levels = match o.get("levels") {
            None => vec![None; inputs.len()],
            Some(l) => {
                let l = list(l, &format!("{at}.levels"), limits::INPUTS)?;
                if l.len() != inputs.len() {
                    return err(format!("{at}.levels"), "one level per input");
                }
                l.iter().map(Some).collect()
            }
        };
        levels
            .into_iter()
            .map(|l| names.value(l, &format!("{at}.levels"), &spec.params[0], before))
            .collect::<Res<Vec<_>>>()?
    } else {
        spec.params
            .iter()
            .map(|p| names.value(o.get(p.name), &format!("{at}.{}", p.name), p, before))
            .collect::<Res<Vec<_>>>()?
    };
    Ok(Node {
        id,
        spec,
        kind,
        inputs,
        values,
    })
}
