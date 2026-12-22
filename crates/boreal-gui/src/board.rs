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
//! parameters, saved with them. The format only ever grows: whatever this
//! version does not know (a pedal, an entry of a pedal, an entry of the
//! board) is kept as it was read and written back, so a project made with a
//! later version loses nothing here.

use boreal_dsp::board::{BoardOrder, Pedal};
use nice_plug_core::params::persist::PersistentField;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, PoisonError, RwLock, RwLockReadGuard};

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

/// Where each pedal usually goes, in the order of the signal.
const USUAL: [(&str, Part); 6] = [
    (TN1, Part::Before),
    (CLAMP, Part::Before),
    (EMBER, Part::Before),
    (RIME, Part::After),
    (WHORL, Part::After),
    (WAKE, Part::After),
];

/// A pedal at its place on the board.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Slot {
    pub pedal: String,
    /// Entries of a later version.
    #[serde(flatten)]
    pub more: Map<String, Value>,
}

impl Slot {
    pub fn new(pedal: &str) -> Self {
        Self {
            pedal: pedal.to_owned(),
            more: Map::new(),
        }
    }

    /// Whether this version has the pedal. One it does not have lets the
    /// sound through and keeps its place.
    pub fn is_known(&self) -> bool {
        PEDALS.contains(&self.pedal.as_str())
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
    /// place in the signal wins. Unknown pedals are never touched.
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
        let rank = |id: &str| USUAL.iter().position(|(p, _)| *p == id);
        let Some(own) = rank(pedal) else {
            return Place::new(Part::Before, self.before.len());
        };
        let part = USUAL[own].1;
        let slots = self.part(part);
        let later = |s: &Slot| rank(&s.pedal).is_some_and(|r| r > own);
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
        let slot = |pedal: Pedal| {
            Slot::new(match pedal {
                Pedal::Clamp => CLAMP,
                Pedal::Ember => EMBER,
                Pedal::Chorus => RIME,
                Pedal::Phaser => WHORL,
                Pedal::Flanger => WAKE,
            })
        };
        let mut board = Self {
            before: order.before().map(slot).collect(),
            after: order.after().map(slot).collect(),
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
                _ => None,
            };
            part.iter().filter_map(pedal).collect()
        };
        BoardOrder::new(&pedals(&self.before), &pedals(&self.after))
    }
}

/// The project's board, shared by the host, the window and the audio thread.
/// The last one only reads the order, from an atomic: it never waits.
pub struct SharedBoard {
    board: RwLock<Board>,
    /// A trial is heard in place of the board (`order` is its own).
    trying: AtomicBool,
    order: AtomicU64,
}

impl Default for SharedBoard {
    fn default() -> Self {
        let board = Board::default();
        Self {
            order: AtomicU64::new(board.order().to_bits()),
            board: RwLock::new(board),
            trying: AtomicBool::new(false),
        }
    }
}

impl SharedBoard {
    /// Audio thread.
    pub fn order(&self) -> BoardOrder {
        BoardOrder::from_bits(self.order.load(Ordering::Relaxed))
    }

    pub fn read(&self) -> RwLockReadGuard<'_, Board> {
        self.board.read().unwrap_or_else(PoisonError::into_inner)
    }

    /// Lets `trial` be heard without touching the board a project saves;
    /// `None` goes back to it. The next change of the board ends the trial.
    pub fn try_out(&self, trial: Option<&Board>) {
        let board = self.board.write().unwrap_or_else(PoisonError::into_inner);
        let heard = trial.unwrap_or(&board).order();
        self.trying.store(trial.is_some(), Ordering::Relaxed);
        self.order.store(heard.to_bits(), Ordering::Relaxed);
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
        // Under the lock: two changes publish their orders in their order.
        self.order.store(board.order().to_bits(), Ordering::Relaxed);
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
}
