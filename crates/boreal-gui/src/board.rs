//! The pedalboard as a project saves it (rule R50): which pedals it holds, in
//! which order, in two parts, before the amp and after the cabinet.
//!
//! ```json
//! {"version":1,
//!  "before":[{"pedal":"tn1"},{"pedal":"clamp"},{"pedal":"ember"}],
//!  "after":[]}
//! ```
//!
//! A pedal is named by its permanent identifier; its knobs are plugin
//! parameters, saved with them. A pedal of L'atelier is there in full, so
//! that the project plays the same on another computer and after the pedal
//! has changed in the workshop:
//!
//! ```json
//! {"pedal":"atelier:k3x9","seat":0,"file":{…pedal.json…},"values":{"body":4},"muted":[]}
//! ```
//!
//! `seat` says which parameters are its switch and its knobs
//! ([`GUEST_PARAMS`]); `values` holds the rest, the screws inside.
//!
//! The format only ever grows: whatever this
//! version does not know (a pedal, an entry of a pedal, an entry of the
//! board) is kept as it was read and written back, so a project made with a
//! later version loses nothing here.

use boreal_atelier::{Made, Values, Work};
use boreal_blocks::BlockPair;
use boreal_dsp::board::{BoardOrder, Pedal};
use boreal_dsp::guest::{Door, GUESTS, VALUES};
use nice_plug_core::params::persist::PersistentField;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError, RwLock, RwLockReadGuard};

use crate::shared::AtomicF32;

/// Version of the format written by this build.
pub const BOARD_VERSION: u32 = 1;

/// Identifiers of the pedals this version has. Final, like the parameters'.
pub const TN1: &str = "tn1";
pub const CLAMP: &str = "clamp";
pub const EMBER: &str = "ember";
pub const RIME: &str = "rime";
pub const WHORL: &str = "whorl";
pub const WAKE: &str = "wake";
pub const PEDALS: [&str; 6] = [TN1, CLAMP, EMBER, RIME, WHORL, WAKE];

/// What the identifier of a pedal of L'atelier starts with.
pub const ATELIER: &str = "atelier:";

/// Knobs of a guest's front that are parameters.
pub const GUEST_KNOBS: usize = 4;

/// The parameters of each seat: the switch, then the knobs. Final.
pub const GUEST_PARAMS: [[&str; 1 + GUEST_KNOBS]; GUESTS] = [
    [
        "atelier_on_1",
        "atelier_k1_1",
        "atelier_k2_1",
        "atelier_k3_1",
        "atelier_k4_1",
    ],
    [
        "atelier_on_2",
        "atelier_k1_2",
        "atelier_k2_2",
        "atelier_k3_2",
        "atelier_k4_2",
    ],
    [
        "atelier_on_3",
        "atelier_k1_3",
        "atelier_k2_3",
        "atelier_k3_3",
        "atelier_k4_3",
    ],
    [
        "atelier_on_4",
        "atelier_k1_4",
        "atelier_k2_4",
        "atelier_k3_4",
        "atelier_k4_4",
    ],
    [
        "atelier_on_5",
        "atelier_k1_5",
        "atelier_k2_5",
        "atelier_k3_5",
        "atelier_k4_5",
    ],
    [
        "atelier_on_6",
        "atelier_k1_6",
        "atelier_k2_6",
        "atelier_k3_6",
        "atelier_k4_6",
    ],
    [
        "atelier_on_7",
        "atelier_k1_7",
        "atelier_k2_7",
        "atelier_k3_7",
        "atelier_k4_7",
    ],
    [
        "atelier_on_8",
        "atelier_k1_8",
        "atelier_k2_8",
        "atelier_k3_8",
        "atelier_k4_8",
    ],
];

/// The board of the projects saved before it could be changed.
const FIRST_BOARD: [&str; 3] = [TN1, CLAMP, EMBER];

/// The two parts of the board.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    /// Before the amp.
    Before,
    /// After the cabinet.
    After,
}

/// A place on the board: the `index`th of its part.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub part: Part,
    pub index: usize,
}

impl Place {
    pub fn new(part: Part, index: usize) -> Self {
        Self { part, index }
    }
}

/// Where each kind of pedal usually goes, in the order of the signal: the
/// pedals of this version, and the kinds of a file.
const USUAL: [(&str, Part); 25] = [
    (TN1, Part::Before),
    (CLAMP, Part::Before),
    ("gate", Part::Before),
    ("compressor", Part::Before),
    ("wah", Part::Before),
    ("filter", Part::Before),
    ("pitch", Part::Before),
    ("octaver", Part::Before),
    ("harmonizer", Part::Before),
    ("equalizer", Part::Before),
    ("boost", Part::Before),
    (EMBER, Part::Before),
    ("overdrive", Part::Before),
    ("distortion", Part::Before),
    ("fuzz", Part::Before),
    (RIME, Part::After),
    ("chorus", Part::After),
    (WHORL, Part::After),
    ("phaser", Part::After),
    (WAKE, Part::After),
    ("flanger", Part::After),
    ("tremolo", Part::After),
    ("vibrato", Part::After),
    ("delay", Part::After),
    ("reverb", Part::After),
];

/// A pedal of L'atelier on the board.
#[derive(Clone, Debug, PartialEq)]
pub struct Guest {
    /// Which parameters turn it, and where the engine plays it.
    pub seat: usize,
    pub made: Arc<Made>,
    /// Where its knobs and screws were put; the parameters win for the
    /// first [`GUEST_KNOBS`] knobs.
    pub values: Values,
    /// Parts heard as if they were not there.
    pub muted: Vec<String>,
}

impl Guest {
    /// The pedal of the workshop, for the seat [`Board::put_guest`] will
    /// give it; `None` when the engine refuses it.
    pub fn new(work: &Work) -> Option<Self> {
        Some(Self {
            seat: 0,
            made: Arc::new(Made::read(work.pedal.clone()).ok()?),
            values: work.values.clone(),
            muted: work.muted.clone(),
        })
    }

    /// Where the control `i` stands, 0 to 10, in the engine's order.
    pub fn value(&self, i: usize) -> f64 {
        let control = self.made.controls().nth(i);
        control.map_or(5.0, |c| {
            self.values.get(&c.id).copied().unwrap_or(c.default)
        })
    }

    /// The parameters of its knobs, in order.
    pub fn knob_params(&self) -> impl Iterator<Item = &'static str> + use<> {
        let count = self.made.knobs.len().min(GUEST_KNOBS);
        GUEST_PARAMS[self.seat][1..=count].iter().copied()
    }

    pub fn switch_param(&self) -> &'static str {
        GUEST_PARAMS[self.seat][0]
    }

    /// What the engine has to know again when it changes.
    fn same_sound(&self, other: &Self) -> bool {
        (Arc::ptr_eq(&self.made, &other.made) || self.made == other.made)
            && self.muted == other.muted
    }
}

/// A pedal at its place on the board.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "SavedSlot", into = "SavedSlot")]
pub struct Slot {
    pub pedal: String,
    /// The pedal itself, when it comes from L'atelier and this version can
    /// play it.
    pub guest: Option<Guest>,
    /// Entries of a later version.
    pub more: Map<String, Value>,
}

/// A slot as a project holds it.
#[derive(Clone, Serialize, Deserialize)]
struct SavedSlot {
    pedal: String,
    #[serde(flatten)]
    more: Map<String, Value>,
}

impl From<SavedSlot> for Slot {
    fn from(SavedSlot { pedal, mut more }: SavedSlot) -> Self {
        let mut guest = None;
        if pedal.starts_with(ATELIER)
            && let Some(Ok(made)) = more.get("file").cloned().map(Made::read)
        {
            let read = |v: Option<Value>| v.unwrap_or(Value::Null);
            more.remove("file");
            guest = Some(Guest {
                // One that is not a seat: `tidy` finds another.
                seat: read(more.remove("seat"))
                    .as_u64()
                    .map_or(GUESTS, |s| s.min(GUESTS as u64) as usize),
                values: serde_json::from_value(read(more.remove("values"))).unwrap_or_default(),
                muted: serde_json::from_value(read(more.remove("muted"))).unwrap_or_default(),
                made: Arc::new(made),
            });
        }
        Self { pedal, guest, more }
    }
}

impl From<Slot> for SavedSlot {
    fn from(slot: Slot) -> Self {
        let mut more = slot.more;
        if let Some(guest) = slot.guest {
            more.insert("seat".into(), guest.seat.into());
            more.insert("file".into(), guest.made.json().clone());
            let values = guest.values.into_iter().map(|(k, v)| (k, v.into()));
            more.insert("values".into(), Value::Object(values.collect()));
            if !guest.muted.is_empty() {
                more.insert("muted".into(), guest.muted.into());
            }
        }
        Self {
            pedal: slot.pedal,
            more,
        }
    }
}

impl Slot {
    pub fn new(pedal: &str) -> Self {
        Self {
            pedal: pedal.to_owned(),
            guest: None,
            more: Map::new(),
        }
    }

    /// Whether this version has the pedal. One it does not have lets the
    /// sound through and keeps its place.
    pub fn is_known(&self) -> bool {
        self.guest.is_some() || PEDALS.contains(&self.pedal.as_str())
    }

    /// Its place in [`USUAL`].
    fn rank(&self) -> Option<usize> {
        let kind = match &self.guest {
            Some(g) => g.made.category.as_str(),
            None => self.pedal.as_str(),
        };
        USUAL.iter().position(|(k, _)| *k == kind)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Board {
    /// Version of the build that last changed the format, never lowered: a
    /// later version's board stays marked as such.
    #[serde(default = "first_version")]
    pub version: u32,
    /// From the guitar to the amp's input, in the order of the signal.
    #[serde(default)]
    pub before: Vec<Slot>,
    /// From the cabinet's microphone to the output volume.
    #[serde(default)]
    pub after: Vec<Slot>,
    /// Entries of a later version.
    #[serde(flatten)]
    pub more: Map<String, Value>,
}

fn first_version() -> u32 {
    1
}

impl Default for Board {
    /// The board of the projects saved before it could be changed.
    fn default() -> Self {
        Self {
            version: BOARD_VERSION,
            before: FIRST_BOARD.map(Slot::new).into(),
            after: Vec::new(),
            more: Map::new(),
        }
    }
}

impl Board {
    /// The board read from a project's JSON, made playable by
    /// [`tidy`](Self::tidy); `None` when it is not a board.
    pub fn from_json(json: &str) -> Option<Self> {
        let mut board: Self = serde_json::from_str(json).ok()?;
        board.tidy();
        Some(board)
    }

    /// Repairs what a hand-edited or damaged project may hold. The TN-1 is
    /// first, before the amp (rule R34). A pedal of this version is on the
    /// board once, since its knobs are one set of parameters: its first
    /// place in the signal wins. Each guest has a seat of its own; one more
    /// than there are seats is put aside, silent, as an unknown pedal is.
    /// Unknown pedals are never touched.
    pub fn tidy(&mut self) {
        self.version = self.version.max(BOARD_VERSION);
        let mut seen = vec![TN1.to_owned()];
        let mut first = None;
        for part in [&mut self.before, &mut self.after] {
            part.retain(|slot| {
                if slot.pedal == TN1 && first.is_none() {
                    first = Some(slot.clone());
                }
                if !slot.is_known() {
                    return true;
                }
                let new = !seen.contains(&slot.pedal);
                if new {
                    seen.push(slot.pedal.clone());
                }
                new
            });
        }
        self.before
            .insert(0, first.unwrap_or_else(|| Slot::new(TN1)));
        let mut taken = [false; GUESTS];
        let mut lost = Vec::new();
        for part in [Part::Before, Part::After] {
            for (index, slot) in self.part(part).iter().enumerate() {
                match slot.guest.as_ref().map(|g| g.seat) {
                    Some(seat) if seat < GUESTS && !taken[seat] => taken[seat] = true,
                    Some(_) => lost.push(Place::new(part, index)),
                    None => {}
                }
            }
        }
        for Place { part, index } in lost {
            let free = taken.iter().position(|t| !t);
            let slot = &mut self.part_mut(part)[index];
            match (free, &mut slot.guest) {
                (Some(seat), Some(guest)) => {
                    guest.seat = seat;
                    taken[seat] = true;
                }
                // Kept as it was read.
                _ => {
                    let saved = SavedSlot::from(slot.clone());
                    slot.more = saved.more;
                    slot.more.remove("seat");
                    slot.guest = None;
                }
            }
        }
    }

    /// The pedals of L'atelier, with their identifiers.
    pub fn guests(&self) -> impl Iterator<Item = (&str, &Guest)> {
        let all = self.before.iter().chain(&self.after);
        all.filter_map(|s| Some((s.pedal.as_str(), s.guest.as_ref()?)))
    }

    pub fn guest(&self, pedal: &str) -> Option<&Guest> {
        self.guests().find(|(p, _)| *p == pedal).map(|(_, g)| g)
    }

    pub fn guest_mut(&mut self, pedal: &str) -> Option<&mut Guest> {
        let all = self.before.iter_mut().chain(&mut self.after);
        all.filter(|s| s.pedal == pedal)
            .find_map(|s| s.guest.as_mut())
    }

    /// `pedal` goes by the name `new`, where it is.
    pub fn rename(&mut self, pedal: &str, new: &str) {
        let all = self.before.iter_mut().chain(&mut self.after);
        for slot in all.filter(|s| s.pedal == pedal) {
            slot.pedal = new.to_owned();
        }
    }

    /// The seat a guest would take; `None` when all are taken.
    pub fn free_seat(&self) -> Option<usize> {
        (0..GUESTS).find(|s| self.guests().all(|(_, g)| g.seat != *s))
    }

    /// Where a guest goes when the player does not say.
    pub fn usual_place_of(&self, guest: &Guest) -> Place {
        let slot = Slot {
            guest: Some(guest.clone()),
            ..Slot::new(ATELIER)
        };
        let part = if guest.made.after() {
            Part::After
        } else {
            Part::Before
        };
        self.place_by_rank(slot.rank(), part)
    }

    /// Puts a pedal of L'atelier at `place`, on a free seat. `false`: there
    /// is none, or the pedal is there already.
    pub fn put_guest(&mut self, pedal: &str, mut guest: Guest, place: Place) -> bool {
        let Some(seat) = self.free_seat().filter(|_| !self.holds(pedal)) else {
            return false;
        };
        guest.seat = seat;
        self.insert(
            Slot {
                guest: Some(guest),
                ..Slot::new(pedal)
            },
            place,
        );
        true
    }

    pub fn part(&self, part: Part) -> &Vec<Slot> {
        match part {
            Part::Before => &self.before,
            Part::After => &self.after,
        }
    }

    fn part_mut(&mut self, part: Part) -> &mut Vec<Slot> {
        match part {
            Part::Before => &mut self.before,
            Part::After => &mut self.after,
        }
    }

    pub fn place_of(&self, pedal: &str) -> Option<Place> {
        [Part::Before, Part::After].into_iter().find_map(|part| {
            let index = self.part(part).iter().position(|s| s.pedal == pedal)?;
            Some(Place::new(part, index))
        })
    }

    pub fn holds(&self, pedal: &str) -> bool {
        self.place_of(pedal).is_some()
    }

    /// Where `pedal` goes when the player does not say: in its usual part,
    /// ahead of the first pedal that usually comes later.
    pub fn usual_place(&self, pedal: &str) -> Place {
        let rank = Slot::new(pedal).rank();
        self.place_by_rank(rank, rank.map_or(Part::Before, |r| USUAL[r].1))
    }

    fn place_by_rank(&self, rank: Option<usize>, part: Part) -> Place {
        let slots = self.part(part);
        let later = |s: &Slot| rank.is_some_and(|own| s.rank().is_some_and(|r| r > own));
        let index = slots.iter().position(later).unwrap_or(slots.len());
        Place::new(part, index)
    }

    /// Puts `pedal` at `place`, counted without it: it leaves the place it
    /// had, with its entries. The TN-1 never moves and nothing goes ahead of
    /// it.
    pub fn put(&mut self, pedal: &str, place: Place) {
        if pedal == TN1 {
            return;
        }
        let slot = self.take(pedal).unwrap_or_else(|| Slot::new(pedal));
        self.insert(slot, place);
    }

    /// Puts `pedal` at `place` whether it is on the board or not; `guest` is
    /// the pedal itself when it comes from L'atelier. `false`: no seat left.
    pub fn bring(&mut self, pedal: &str, guest: Option<&Guest>, place: Place) -> bool {
        match guest.filter(|_| !self.holds(pedal)) {
            Some(guest) => self.put_guest(pedal, guest.clone(), place),
            None => {
                self.put(pedal, place);
                true
            }
        }
    }

    fn insert(&mut self, slot: Slot, place: Place) {
        let first = usize::from(place.part == Part::Before && self.holds(TN1));
        let slots = self.part_mut(place.part);
        slots.insert(place.index.min(slots.len()).max(first), slot);
    }

    /// Takes `pedal` off the board. The TN-1 stays.
    pub fn take(&mut self, pedal: &str) -> Option<Slot> {
        if pedal == TN1 {
            return None;
        }
        let Place { part, index } = self.place_of(pedal)?;
        Some(self.part_mut(part).remove(index))
    }

    /// The board that plays `order`, tuner first.
    pub fn playing(order: BoardOrder) -> Self {
        // A preset holds no guest.
        let slot = |pedal: Pedal| {
            Some(Slot::new(match pedal {
                Pedal::Clamp => CLAMP,
                Pedal::Ember => EMBER,
                Pedal::Chorus => RIME,
                Pedal::Phaser => WHORL,
                Pedal::Flanger => WAKE,
                Pedal::Guest(_) => return None,
            }))
        };
        let mut board = Self {
            before: order.before().filter_map(slot).collect(),
            after: order.after().filter_map(slot).collect(),
            ..Self::default()
        };
        board.before.insert(0, Slot::new(TN1));
        board
    }

    /// What the audio thread plays of the board. The TN-1 is not part of it:
    /// the tuner listens at the input whatever the order. A pedal this
    /// version does not have lets the sound through.
    pub fn order(&self) -> BoardOrder {
        let pedals = |part: &[Slot]| -> Vec<Pedal> {
            let pedal = |slot: &Slot| match slot.pedal.as_str() {
                CLAMP => Some(Pedal::Clamp),
                EMBER => Some(Pedal::Ember),
                RIME => Some(Pedal::Chorus),
                WHORL => Some(Pedal::Phaser),
                WAKE => Some(Pedal::Flanger),
                _ => slot.guest.as_ref().map(|g| Pedal::Guest(g.seat as u8)),
            };
            part.iter().filter_map(pedal).collect()
        };
        BoardOrder::new(&pedals(&self.before), &pedals(&self.after))
    }
}

/// What the audio thread reads of a seat.
struct Seat {
    /// Knobs of its front, up to [`GUEST_KNOBS`]: these are parameters.
    knobs: AtomicU8,
    /// The other controls, 0 to 10, at their place in the engine's order.
    values: [AtomicF32; VALUES],
}

/// The project's board, shared by the host, the window and the audio thread.
/// The last one only reads the order and the screws, from atomics, and takes
/// the guests at the [`Door`]: it never waits.
pub struct SharedBoard {
    board: RwLock<Board>,
    /// A trial is heard in place of the board (`order` is its own).
    trying: AtomicBool,
    order: AtomicU64,
    door: Arc<Door>,
    seats: [Seat; GUESTS],
    /// The guests that the engine has.
    seated: Mutex<[Option<Guest>; GUESTS]>,
}

impl Default for SharedBoard {
    fn default() -> Self {
        let board = Board::default();
        let seats = std::array::from_fn(|_| Seat {
            knobs: AtomicU8::new(GUEST_KNOBS as u8),
            values: std::array::from_fn(|_| AtomicF32::new(5.0)),
        });
        Self {
            order: AtomicU64::new(board.order().to_bits()),
            board: RwLock::new(board),
            trying: AtomicBool::new(false),
            door: Arc::default(),
            seats,
            seated: Mutex::default(),
        }
    }
}

impl SharedBoard {
    /// Where the chain takes the guests.
    pub fn door(&self) -> Arc<Door> {
        self.door.clone()
    }

    /// Audio thread.
    pub fn order(&self) -> BoardOrder {
        BoardOrder::from_bits(self.order.load(Ordering::Relaxed))
    }

    /// Audio thread: what turns the guest at `seat`, its front's knobs being
    /// at `params`.
    pub fn guest_values(&self, seat: usize, params: [f32; GUEST_KNOBS]) -> [f32; VALUES] {
        let seat = &self.seats[seat];
        let knobs = usize::from(seat.knobs.load(Ordering::Relaxed));
        std::array::from_fn(|i| match params.get(i) {
            Some(v) if i < knobs => *v,
            _ => seat.values[i].load(),
        })
    }

    pub fn read(&self) -> RwLockReadGuard<'_, Board> {
        self.board.read().unwrap_or_else(PoisonError::into_inner)
    }

    /// Hands what `board` holds to the audio thread. Under the board's lock:
    /// two changes are heard in their order.
    fn hear(&self, board: &Board) {
        let mut seated = self.seated.lock().unwrap_or_else(PoisonError::into_inner);
        for (_, guest) in board.guests() {
            let (seat, had) = (&self.seats[guest.seat], &mut seated[guest.seat]);
            for (i, v) in seat.values.iter().enumerate() {
                v.store(guest.value(i) as f32);
            }
            let knobs = guest.made.knobs.len().min(GUEST_KNOBS);
            seat.knobs.store(knobs as u8, Ordering::Relaxed);
            if !had.as_ref().is_some_and(|h| h.same_sound(guest)) {
                let pedal = BlockPair::new(&guest.made.heard(&guest.muted));
                self.door.send(guest.seat, Box::new(pedal));
            }
            *had = Some(guest.clone());
        }
        self.order.store(board.order().to_bits(), Ordering::Relaxed);
    }

    /// Lets `trial` be heard without touching the board a project saves;
    /// `None` goes back to it. The next change of the board ends the trial.
    pub fn try_out(&self, trial: Option<&Board>) {
        let board = self.board.write().unwrap_or_else(PoisonError::into_inner);
        self.trying.store(trial.is_some(), Ordering::Relaxed);
        self.hear(trial.unwrap_or(&board));
    }

    /// A trial is heard.
    pub fn trying(&self) -> bool {
        self.trying.load(Ordering::Relaxed)
    }

    /// Changes the board, which stays playable ([`Board::tidy`]), and what
    /// is heard with it.
    pub fn edit(&self, change: impl FnOnce(&mut Board)) {
        let mut board = self.board.write().unwrap_or_else(PoisonError::into_inner);
        change(&mut board);
        board.tidy();
        self.trying.store(false, Ordering::Relaxed);
        self.hear(&board);
    }
}

impl<'a> PersistentField<'a, Board> for SharedBoard {
    fn set(&self, new_value: Board) {
        self.edit(|board| *board = new_value);
    }

    fn map<F, R>(&self, f: F) -> R
    where
        F: Fn(&Board) -> R,
    {
        f(&self.read())
    }
}

impl<'a> PersistentField<'a, Board> for Arc<SharedBoard> {
    fn set(&self, new_value: Board) {
        self.edit(|board| *board = new_value);
    }

    fn map<F, R>(&self, f: F) -> R
    where
        F: Fn(&Board) -> R,
    {
        f(&self.read())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(part: &[Slot]) -> Vec<&str> {
        part.iter().map(|s| s.pedal.as_str()).collect()
    }

    /// Projects are saved with them: a pedal never changes its name here.
    #[test]
    fn pedal_ids_are_final() {
        let ids = ["tn1", "clamp", "ember", "rime", "whorl", "wake"];
        assert_eq!(PEDALS, ids);
    }

    /// The format, to the byte: projects hold it for good.
    #[test]
    fn default_board_is_written_as_documented() {
        let json = serde_json::to_string(&Board::default()).unwrap();
        assert_eq!(
            json,
            r#"{"version":1,"before":[{"pedal":"tn1"},{"pedal":"clamp"},{"pedal":"ember"}],"after":[]}"#
        );
        assert_eq!(Board::from_json(&json), Some(Board::default()));
    }

    #[test]
    fn both_parts_keep_their_order() {
        let json = r#"{"version":1,"before":[{"pedal":"tn1"},{"pedal":"ember"}],"after":[{"pedal":"clamp"}]}"#;
        let board = Board::from_json(json).unwrap();
        assert_eq!(names(&board.before), [TN1, EMBER]);
        assert_eq!(names(&board.after), [CLAMP]);
        assert_eq!(serde_json::to_string(&board).unwrap(), json);
    }

    /// Unknown pedals keep their place and their own entries, on either
    /// side of the amp; so do unknown entries of the board.
    #[test]
    fn a_later_version_loses_nothing() {
        let json = r#"{"version":3,"before":[{"pedal":"tn1"},{"pedal":"x.fuzz","knobs":{"gain":0.5},"on":true},{"pedal":"ember","color":"red"}],"after":[{"pedal":"x.echo","ms":380},{"pedal":"x.echo","ms":90}],"split":{"mode":"dual"}}"#;
        let board = Board::from_json(json).unwrap();
        assert!(!board.before[1].is_known());
        let back = serde_json::to_string(&board).unwrap();
        let (a, b): (Value, Value) = (
            serde_json::from_str(&back).unwrap(),
            serde_json::from_str(json).unwrap(),
        );
        assert_eq!(a, b);
    }

    #[test]
    fn a_damaged_board_is_repaired() {
        let board = Board::from_json(
            r#"{"before":[{"pedal":"ember"},{"pedal":"tn1","color":"red"},{"pedal":"ember"}],
                "after":[{"pedal":"tn1"},{"pedal":"ember"},{"pedal":"clamp"}]}"#,
        )
        .unwrap();
        assert_eq!(names(&board.before), [TN1, EMBER]);
        assert_eq!(board.before[0].more["color"], "red");
        assert_eq!(names(&board.after), [CLAMP]);
        assert_eq!(names(&Board::from_json("{}").unwrap().before), [TN1]);
        for bad in ["", "[]", "3", r#"{"before":[{"on":true}]}"#] {
            assert_eq!(Board::from_json(bad), None, "{bad}");
        }
    }

    /// The audio thread hears the known pedals, in both parts, as soon as
    /// the board changes.
    #[test]
    fn the_order_follows_the_board() {
        let shared = SharedBoard::default();
        assert_eq!(shared.order(), BoardOrder::default());
        shared.edit(|b| {
            b.before = vec![Slot::new(EMBER), Slot::new("x.fuzz")];
            b.after = vec![Slot::new("x.echo"), Slot::new(CLAMP)];
        });
        assert_eq!(names(&shared.read().before), [TN1, EMBER, "x.fuzz"]);
        assert_eq!(
            shared.order(),
            BoardOrder::new(&[Pedal::Ember], &[Pedal::Clamp])
        );
        shared.set(Board::default());
        assert_eq!(shared.order(), BoardOrder::default());
    }

    #[test]
    fn a_pedal_goes_to_its_usual_place() {
        let mut board = Board::default();
        assert_eq!(board.take(CLAMP).unwrap().pedal, CLAMP);
        assert_eq!(names(&board.before), [TN1, EMBER]);
        let usual = board.usual_place(CLAMP);
        assert_eq!(usual, Place::new(Part::Before, 1));
        board.put(CLAMP, usual);
        assert_eq!(board, Board::default());
    }

    /// The effects usually come after the amp, in stereo.
    #[test]
    fn effects_go_after_the_amp() {
        let mut board = Board::default();
        for pedal in [WAKE, RIME, WHORL] {
            board.put(pedal, board.usual_place(pedal));
        }
        assert_eq!(names(&board.after), [RIME, WHORL, WAKE]);
        let effects = [Pedal::Chorus, Pedal::Phaser, Pedal::Flanger];
        assert_eq!(
            board.order(),
            BoardOrder::new(&[Pedal::Clamp, Pedal::Ember], &effects)
        );
    }

    /// Places are counted without the pedal that moves; it takes its own
    /// entries along.
    #[test]
    fn a_pedal_moves_with_what_it_holds() {
        let json = r#"{"before":[{"pedal":"tn1"},{"pedal":"clamp","color":"red"},{"pedal":"ember"}],"after":[{"pedal":"x.echo"}]}"#;
        let mut board = Board::from_json(json).unwrap();
        board.put(CLAMP, Place::new(Part::Before, 2));
        assert_eq!(names(&board.before), [TN1, EMBER, CLAMP]);
        board.put(CLAMP, Place::new(Part::After, 0));
        assert_eq!(names(&board.before), [TN1, EMBER]);
        assert_eq!(names(&board.after), [CLAMP, "x.echo"]);
        assert_eq!(board.after[0].more["color"], "red");
        // Past the end is the end.
        board.put(CLAMP, Place::new(Part::After, 9));
        assert_eq!(names(&board.after), ["x.echo", CLAMP]);
        assert_eq!(board.place_of(CLAMP), Some(Place::new(Part::After, 1)));
        assert_eq!(board.place_of("x.fuzz"), None);
    }

    #[test]
    fn the_tuner_stays_first() {
        let mut board = Board::default();
        assert_eq!(board.take(TN1), None);
        board.put(TN1, Place::new(Part::After, 0));
        assert_eq!(board, Board::default());
        board.put(EMBER, Place::new(Part::Before, 0));
        assert_eq!(names(&board.before), [TN1, EMBER, CLAMP]);
    }

    /// A trial is heard and never saved; a change of the board, or a project
    /// that loads, ends it.
    #[test]
    fn a_trial_leaves_the_board_alone() {
        let shared = SharedBoard::default();
        let mut without = shared.read().clone();
        without.take(EMBER);
        shared.try_out(Some(&without));
        assert!(shared.trying());
        assert_eq!(shared.order(), without.order());
        assert_eq!(*shared.read(), Board::default());
        shared.try_out(None);
        assert!(!shared.trying());
        assert_eq!(shared.order(), BoardOrder::default());

        shared.try_out(Some(&without));
        shared.set(Board::default());
        assert!(!shared.trying());
        assert_eq!(shared.order(), BoardOrder::default());
    }

    /// A pedal of L'atelier as a project holds it, on the seat `seat`.
    fn made(id: &str, seat: &str, extra: &str) -> String {
        let file = include_str!("../../../pedals/burr/pedal.json");
        format!(r#"{{"pedal":"atelier:{id}","seat":{seat},"file":{file},"values":{{}}{extra}}}"#)
    }

    fn holding(pedals: &[String]) -> Board {
        let json = format!(
            r#"{{"before":[{{"pedal":"tn1"}},{}],"after":[]}}"#,
            pedals.join(",")
        );
        Board::from_json(&json).unwrap()
    }

    /// The parameters of the seats are final, and named after them.
    #[test]
    fn seats_have_their_parameters() {
        for (i, seat) in GUEST_PARAMS.iter().enumerate() {
            for (k, id) in ["on", "k1", "k2", "k3", "k4"].iter().zip(seat) {
                assert_eq!(*id, format!("atelier_{k}_{}", i + 1));
            }
        }
    }

    /// The whole pedal is in the project and comes back as it was, with what
    /// a later version wrote beside it.
    #[test]
    fn a_pedal_of_the_workshop_is_saved_in_full() {
        let extra = r#","muted":["tone"],"later":7"#;
        let board = holding(&[made("a1", "3", extra)]);
        let guest = board.guest("atelier:a1").unwrap();
        assert_eq!((guest.seat, guest.made.name.as_str()), (3, "BURR"));
        assert_eq!(guest.muted, ["tone"]);
        assert_eq!(board.before[1].more["later"], 7);
        assert_eq!(board.order(), BoardOrder::new(&[Pedal::Guest(3)], &[]));
        let back = serde_json::to_string(&board).unwrap();
        assert_eq!(Board::from_json(&back).unwrap(), board);
        let slot: Value = serde_json::from_str::<Value>(&back).unwrap()["before"][1].clone();
        let want: Value = serde_json::from_str(&made("a1", "3", extra)).unwrap();
        assert_eq!(slot, want);
    }

    /// One seat for each pedal. Past the last, a pedal stays in the project
    /// and is not heard; so is one that the engine cannot play.
    #[test]
    fn every_guest_has_a_seat() {
        let odd = ["0", "0", "-1", "99", "null", "2", "2", "7", "1", "1"];
        let all: Vec<String> = odd
            .iter()
            .enumerate()
            .map(|(i, seat)| made(&format!("p{i}"), seat, ""))
            .collect();
        let board = holding(&all);
        let mut seats: Vec<usize> = board.guests().map(|(_, g)| g.seat).collect();
        assert_eq!((seats[0], seats[5], seats[6]), (0, 2, 7), "theirs");
        seats.sort_unstable();
        assert_eq!(seats, [0, 1, 2, 3, 4, 5, 6, 7]);
        assert_eq!(board.free_seat(), None);
        let out: Vec<_> = board.before[1..].iter().filter(|s| !s.is_known()).collect();
        assert_eq!(out.len(), 2);
        assert!(out.iter().all(|s| s.more.contains_key("file")));

        let broken = r#"{"pedal":"atelier:x","seat":1,"file":{"sound":{"version":9}}}"#;
        let board = holding(&[broken.to_owned()]);
        assert!(!board.before[1].is_known());
        let back = serde_json::to_value(&board.before[1]).unwrap();
        assert_eq!(back, serde_json::from_str::<Value>(broken).unwrap());
    }

    /// The knobs of the front are the parameters'; the screws are the
    /// project's.
    #[test]
    fn screws_reach_the_engine() {
        let shared = SharedBoard::default();
        let mut work = Work::of(
            &Made::read(
                serde_json::from_str(include_str!("../../../pedals/ember/pedal.json")).unwrap(),
            )
            .unwrap(),
        );
        work.values.insert("clean".into(), 1.5);
        let guest = Guest::new(&work).unwrap();
        shared.edit(|b| {
            let place = b.usual_place_of(&guest);
            assert_eq!(place, Place::new(Part::Before, 3), "after EMBER");
            assert!(b.put_guest("atelier:mine", guest.clone(), place));
            assert!(!b.put_guest("atelier:mine", guest.clone(), place), "once");
        });
        let heard = shared.guest_values(0, [1.0, 2.0, 3.0, 4.0]);
        assert_eq!(heard[..7], [1.0, 2.0, 3.0, 5.0, 1.5, 0.0, 5.0]);
        let params: Vec<_> = shared
            .read()
            .guest("atelier:mine")
            .unwrap()
            .knob_params()
            .collect();
        assert_eq!(params, ["atelier_k1_1", "atelier_k2_1", "atelier_k3_1"]);
    }

    /// A pedal goes where its kind usually goes.
    #[test]
    fn a_guest_goes_with_its_kind() {
        let mut board = Board::default();
        for pedal in [RIME, WHORL] {
            board.put(pedal, board.usual_place(pedal));
        }
        let mut work = Work::empty();
        for (kind, part, index) in [
            ("compressor", Part::Before, 2),
            ("fuzz", Part::Before, 3),
            ("phaser", Part::After, 2),
            ("chorus", Part::After, 1),
            ("reverb", Part::After, 2),
        ] {
            work.set_category(kind);
            let guest = Guest::new(&work).unwrap();
            assert_eq!(
                board.usual_place_of(&guest),
                Place::new(part, index),
                "{kind}"
            );
        }
    }
}
