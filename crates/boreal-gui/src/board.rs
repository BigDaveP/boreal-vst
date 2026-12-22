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

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// Version of the format written by this build.
pub const BOARD_VERSION: u32 = 1;

/// Identifiers of the pedals this version has. Final, like the parameters'.
pub const TN1: &str = "tn1";
pub const CLAMP: &str = "clamp";
pub const EMBER: &str = "ember";
pub const PEDALS: [&str; 3] = [TN1, CLAMP, EMBER];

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
            before: PEDALS.map(Slot::new).into(),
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
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(part: &[Slot]) -> Vec<&str> {
        part.iter().map(|s| s.pedal.as_str()).collect()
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
}
