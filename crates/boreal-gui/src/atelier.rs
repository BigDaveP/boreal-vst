//! What L'atelier remembers while it is open: the pedal on the bench, what
//! was done to it, and the part being looked at. The window's side of it is
//! in `views::atelier`, the link with the board and the files in
//! `app::atelier`.

use crate::board::{ATELIER, Guest};
use crate::catalog::plain;
use boreal_atelier::{Bench, Made, Market, Work};
use boreal_blocks::{BlockPedal, Pedal};
use boreal_dsp::Mono;
use egui::{Rect, Vec2};
use std::collections::HashMap;
use std::sync::{Arc, LazyLock};

/// Changes of one kind closer than this are one step to undo.
const GESTURE_S: f64 = 0.8;
const MOST_STEPS: usize = 100;

macro_rules! files {
    ($($id:literal),*) => {
        [$(($id, include_str!(concat!("../../../pedals/", $id, "/pedal.json")))),*]
    };
}

/// The engine of `pedal` with every part in place: it takes its values with
/// the first sound.
pub fn at_rest(pedal: &Pedal) -> BlockPedal {
    let mut engine = BlockPedal::new(pedal);
    engine.process(&mut [0.0; 64]);
    engine
}

/// What a new pedal starts from: a box with only its volume, or a copy of
/// one of Boréal's. Its identifier, then the pedal.
pub fn starts() -> &'static [(&'static str, Guest)] {
    static STARTS: LazyLock<Vec<(&str, Guest)>> = LazyLock::new(|| {
        let empty = ("vide", Guest::new(&Work::empty()));
        let files = files![
            "ember", "anvil", "burr", "howl", "delve", "tamp", "rime", "whorl", "wake"
        ];
        let read = files.into_iter().map(|(id, text)| {
            let made = serde_json::from_str(text).ok().map(Made::read);
            let work = made.and_then(Result::ok).map(|made| Work::of(&made));
            (id, work.and_then(|w| Guest::new(&w)))
        });
        std::iter::once(empty)
            .chain(read)
            .filter_map(|(id, guest)| Some((id, guest?)))
            .collect()
    });
    &STARTS
}

/// The pedal a board holds, as the workshop changes it.
pub fn work_of(guest: &Guest) -> Work {
    Work {
        pedal: guest.made.json().clone(),
        values: guest.values.clone(),
        muted: guest.muted.clone(),
    }
}

/// The name of the pedal in the player's folder, from the board's.
pub fn id_of(pedal: &str) -> &str {
    pedal.strip_prefix(ATELIER).unwrap_or(pedal)
}

/// A part in the player's hand: its place in the circuit, and how far it
/// was carried.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Carried {
    pub part: usize,
    pub by: Vec2,
}

/// The list of what can set a value, open under its button.
#[derive(Clone, Debug, PartialEq)]
pub struct Popup {
    pub key: String,
    /// The button, on screen.
    pub under: Rect,
}

/// A pedal of the marketplace that is only being tried: nothing of it is
/// kept before the player asks for it, or changes it.
#[derive(Clone, Debug)]
pub struct Shown {
    pub by: String,
    pub about: String,
    pub licence: String,
    /// What it comes from, and who made that.
    pub credits: Vec<String>,
}

/// The pedal on the bench.
pub struct Open {
    /// Its name on the board.
    pub pedal: &'static str,
    /// What it was copied from.
    pub from: String,
    /// It is someone's, and not one of the player's yet.
    pub shown: Option<Shown>,
    /// It was just added to the player's.
    pub added: bool,
    /// The page that sends it to the marketplace is open.
    pub publishing: bool,
    /// The player asked to send it: what is missing is said.
    pub asked: bool,
    pub work: Work,
    /// As it was when it was opened.
    pub was: Work,
    /// `work`, as it is played and shown.
    pub guest: Guest,
    /// Whether `guest` has a seat, on the board or for a trial.
    pub seated: bool,
    past: Vec<Work>,
    future: Vec<Work>,
    /// The kind of the last change, and when.
    last: Option<(String, f64)>,
    /// Grows with each change of `work`.
    pub version: u64,
    /// The version that the board and the parameters have.
    pub heard: u64,
    /// The knobs too go where `work` has them.
    pub moves_knobs: bool,
    /// The knobs that the parameters turn, in order.
    pub heard_knobs: Vec<String>,
    /// The state of the player's files that was looked at.
    pub turn: Option<u64>,
    /// Why it could not be saved.
    pub lost: Option<String>,
    /// Since when something is to be saved.
    pub unsaved: Option<f64>,
    /// The player's own version, when the project has another one.
    pub mine: Option<Work>,
    pub picked: Option<String>,
    /// A part is to be added before this place.
    pub adding: Option<usize>,
    pub carried: Option<Carried>,
    pub popup: Option<Popup>,
    /// Why the last change was refused.
    pub refused: Option<String>,
    /// Both halves of a curve are drawn alike.
    pub alike: bool,
    /// Where the pen was.
    pub pen: Option<[f64; 2]>,
    /// Texts being typed.
    pub typed: HashMap<String, String>,
    probe: Option<(u64, BlockPedal)>,
}

impl Open {
    /// `None` when the engine refuses the pedal.
    pub fn new(pedal: &'static str, from: String, work: Work) -> Option<Self> {
        let guest = Guest::new(&work)?;
        let mut open = Self {
            pedal,
            from,
            shown: None,
            added: false,
            publishing: false,
            asked: false,
            was: work.clone(),
            guest,
            seated: false,
            past: Vec::new(),
            future: Vec::new(),
            last: None,
            version: 1,
            heard: 0,
            moves_knobs: true,
            heard_knobs: Vec::new(),
            turn: None,
            lost: None,
            unsaved: None,
            mine: None,
            picked: None,
            adding: None,
            carried: None,
            popup: None,
            refused: None,
            alike: true,
            pen: None,
            typed: HashMap::new(),
            probe: None,
            work,
        };
        // Something to draw from the start.
        let clip = |b: &&serde_json::Value| boreal_atelier::parts::block(b) == "clip";
        let circuit = open.work.circuit();
        let first = circuit.iter().find(clip).or(circuit.first());
        open.picked = first.and_then(|b| Some(b.get("id")?.as_str()?.to_owned()));
        Some(open)
    }

    pub fn id(&self) -> &str {
        id_of(self.pedal)
    }

    /// The place of the part being looked at.
    pub fn part(&self) -> Option<usize> {
        self.work.find(self.picked.as_ref()?)
    }

    pub fn pick(&mut self, part: Option<String>) {
        self.picked = part;
        self.publishing = false;
        self.adding = None;
        self.popup = None;
        self.pen = None;
    }

    /// Changes the pedal, at the time `now`. Changes with the same `tag`
    /// that follow each other are undone together. What the engine refuses
    /// is not done, and `refused` says why.
    pub fn put(&mut self, tag: &str, now: f64, change: impl FnOnce(&mut Work)) -> bool {
        let mut next = self.work.clone();
        change(&mut next);
        if next == self.work {
            return true;
        }
        let made = match Made::read(next.pedal.clone()) {
            Ok(made) => Arc::new(made),
            Err(e) => {
                self.refused = Some(e.to_string());
                return false;
            }
        };
        let goes_on = matches!(&self.last, Some((t, at)) if t == tag && now - at < GESTURE_S);
        if !goes_on {
            self.past.push(self.work.clone());
            if self.past.len() > MOST_STEPS {
                self.past.remove(0);
            }
        }
        self.future.clear();
        self.last = Some((tag.to_owned(), now));
        self.take(next, made, now);
        true
    }

    fn take(&mut self, next: Work, made: Arc<Made>, now: f64) {
        self.guest.made = made;
        self.guest.values = next.values.clone();
        self.guest.muted = next.muted.clone();
        self.work = next;
        self.version += 1;
        self.unsaved = Some(now);
        self.added = false;
        self.refused = None;
        if self.part().is_none() {
            self.picked = None;
        }
    }

    /// The player turned a screw: it is where it is, there is nothing to
    /// undo.
    pub fn turned(&mut self, screw: &str, v: f64, now: f64) {
        self.followed(screw, v, now);
        self.version += 1;
    }

    /// The parameter of a knob moved.
    pub fn followed(&mut self, knob: &str, v: f64, now: f64) {
        self.work.values.insert(knob.to_owned(), v);
        self.guest.values.insert(knob.to_owned(), v);
        self.unsaved = Some(now);
        self.probe = None;
    }

    /// It goes on as `pedal`, under the name that `work` has.
    pub fn becomes(&mut self, pedal: &'static str, work: Work) {
        if let Ok(made) = Made::read(work.pedal.clone()) {
            self.guest.made = Arc::new(made);
            self.work = work;
        }
        self.pedal = pedal;
        self.version += 1;
    }

    /// It is one of the player's from now on, under a name that is not
    /// `taken`. A drawing of Boréal is for its own pedals only.
    pub fn adopt(&mut self, taken: impl Fn(&str) -> bool) {
        if self.shown.take().is_none() {
            return;
        }
        let mut work = self.work.clone();
        work.rename_apart(taken);
        if !matches!(self.guest.made.face, boreal_atelier::Face::Case { .. }) {
            work.pedal["face"] = serde_json::json!({
                "enclosure": "stomp", "paint": boreal_atelier::RAW
            });
        }
        // Undone, a change does not bring back what is someone else's.
        let steps = self.past.iter_mut().chain(&mut self.future);
        for step in steps.chain([&mut self.was]) {
            for key in ["name", "face"] {
                step.pedal[key] = work.pedal[key].clone();
            }
        }
        self.becomes(self.pedal, work);
        self.added = true;
    }

    /// Whether there is a step to go back to, or forward.
    pub fn can(&self, back: bool) -> bool {
        !if back { &self.past } else { &self.future }.is_empty()
    }

    /// Something was changed since it was opened.
    pub fn changed(&self) -> bool {
        !self.past.is_empty()
    }

    /// One step back, or forward. The knobs of the front stay in place.
    pub fn step(&mut self, back: bool, now: f64) {
        let from = if back {
            &mut self.past
        } else {
            &mut self.future
        };
        let Some(mut next) = from.pop() else { return };
        let Ok(made) = Made::read(next.pedal.clone()) else {
            return;
        };
        for knob in &self.guest.made.knobs {
            if let (Some(v), true) = (
                self.work.values.get(&knob.id),
                next.values.contains_key(&knob.id),
            ) {
                next.values.insert(knob.id.clone(), *v);
            }
        }
        let was = self.work.clone();
        if back {
            self.future.push(was);
        } else {
            self.past.push(was);
        }
        self.last = None;
        self.take(next, Arc::new(made), now);
    }

    /// Whether the part `i` is no longer as it was.
    pub fn differs(&self, i: usize) -> bool {
        let part = &self.work.circuit()[i];
        let name = part.get("id").and_then(serde_json::Value::as_str);
        let was = name.and_then(|n| self.was.find(n));
        was.is_none_or(|k| self.was.circuit()[k] != *part)
    }

    /// The pedal with its knobs where they are, to ask what a part does.
    pub fn probe(&mut self) -> &BlockPedal {
        let version = self.version;
        if self.probe.as_ref().is_none_or(|(v, _)| *v != version) {
            // Whole: a muted part still shows what it does.
            let mut pedal = self.guest.made.heard(&[]);
            let guest = &self.guest;
            let all = pedal.knobs.iter_mut().chain(&mut pedal.trims);
            for (i, control) in all.enumerate() {
                control.default = guest.value(i) as f32;
            }
            self.probe = Some((version, at_rest(&pedal)));
        }
        &self.probe.as_ref().expect("made above").1
    }
}

/// A pedal just deleted, which can come back.
#[derive(Clone, Debug)]
pub struct Thrown {
    pub from: String,
    pub work: Work,
}

/// A pedal on the shelves of the marketplace.
pub struct Offer {
    pub id: String,
    pub by: String,
    pub guest: Guest,
    /// The kind of effect, in the file's words.
    pub kind: String,
    /// Its names and what is said of it, for the search.
    words: String,
}

/// The marketplace in the window.
#[derive(Default)]
pub struct Stall {
    /// The state of the list that `offers` shows.
    turn: u64,
    pub offers: Vec<Offer>,
    pub query: String,
    /// The kind looked for, among those that are there.
    pub kind: Option<String>,
    pub popup: Option<Popup>,
}

impl Stall {
    /// Reads the list again when it is another one. A pedal that this
    /// version cannot play is not shown.
    pub fn follow(&mut self, market: &Market) {
        if self.turn == market.turn {
            return;
        }
        self.turn = market.turn;
        let read = market.items.iter().filter_map(|item| {
            let work = boreal_atelier::market::taken(item)?;
            let kind = work.category().to_owned();
            let named = boreal_atelier::parts::KINDS.iter().find(|k| k.0 == kind);
            let named = named.map_or("", |k| k.1[0]);
            let about = boreal_atelier::market::about(&work);
            let words = format!("{} {} {about} {kind} {named}", work.name(), item.by);
            Some(Offer {
                id: item.id.clone(),
                by: item.by.clone(),
                guest: Guest::new(&work)?,
                kind,
                words: plain(&words),
            })
        });
        self.offers = read.collect();
        let there = |kind: &String| self.offers.iter().any(|o| o.kind == *kind);
        if !self.kind.as_ref().is_none_or(there) {
            self.kind = None;
        }
    }

    /// Those that the search and the kind leave.
    pub fn found(&self) -> Vec<&Offer> {
        let query = plain(&self.query);
        let meant = |o: &&Offer| {
            self.kind.as_ref().is_none_or(|k| *k == o.kind)
                && query.split_whitespace().all(|w| o.words.contains(w))
        };
        self.offers.iter().filter(meant).collect()
    }
}

/// L'atelier, open.
#[derive(Default)]
pub struct Atelier {
    /// The first page shows the marketplace, not the player's pedals.
    pub market: bool,
    pub stall: Stall,
    /// The pedal on the bench; the first page without one.
    pub open: Option<Open>,
    pub thrown: Option<Thrown>,
    /// What the player types: the account's code, then a bench's key.
    pub code: String,
    pub key: String,
    /// What was typed is not a key.
    pub bad_key: bool,
    /// The bench of the website that is open here too.
    pub link: Option<Bench>,
    /// Its last news, and what it was last told.
    pub turn: Option<u64>,
    pub told: Option<(String, Work)>,
    /// Why it closed.
    pub over: Option<boreal_atelier::Both>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open() -> Open {
        let (_, ember) = &starts()[1];
        Open::new("atelier:a", "ember".into(), work_of(ember)).unwrap()
    }

    #[test]
    fn a_pedal_starts_from_any_of_them() {
        assert_eq!(starts().len(), 10);
        for (id, guest) in starts() {
            assert!(Open::new("atelier:a", (*id).into(), work_of(guest)).is_some());
        }
    }

    #[test]
    fn a_gesture_is_one_step() {
        let mut o = open();
        let first = o.work.clone();
        for (k, t) in [("GEL", 0.0), ("GELE", 0.3), ("GELEE", 0.9)] {
            assert!(o.put("name", t, |w| w.set_name(k)));
        }
        o.put("mute", 1.0, |w| w.mute("clip"));
        assert_eq!(o.guest.muted, ["clip"]);
        o.turned("drive", 9.0, 1.1);
        o.step(true, 2.0);
        assert!(o.guest.muted.is_empty());
        assert_eq!(o.work.values["drive"], 9.0, "the knob stays");
        assert_eq!(o.work.name(), "GELEE");
        o.step(true, 2.0);
        assert_eq!(o.work.pedal, first.pedal);
        assert!(!o.can(true) && o.can(false));
        o.step(false, 2.0);
        assert_eq!(o.guest.made.name, "GELEE");
        o.put("name", 9.0, |w| w.set_name("ICE"));
        assert!(!o.can(false));
    }

    #[test]
    fn a_change_that_cannot_play_is_not_done() {
        let mut o = open();
        let version = o.version;
        assert!(!o.put("bad", 0.0, |w| w.pedal["sound"]["version"] = 99.into()));
        assert!(o.refused.is_some() && !o.can(true) && o.version == version);
        assert!(o.put("mute", 0.0, |w| w.mute("clip")));
        assert!(o.refused.is_none());
    }

    #[test]
    fn the_curves_follow_the_knobs() {
        let mut o = open();
        let i = o.work.find("bass_cut").unwrap();
        let before = o.probe().response_db(i, 200.0);
        o.put("turn", 0.0, |w| {
            w.values.insert("body".into(), 0.0);
        });
        assert!(o.probe().response_db(i, 200.0) < before - 6.0);
        assert!(!o.differs(i));
        o.put("shape", 0.0, |w| w.set_shape(i, "lowpass"));
        assert!(o.differs(i));
    }
}
