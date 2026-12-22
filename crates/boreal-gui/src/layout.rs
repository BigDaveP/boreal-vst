//! Where the pedals of the board go in the window: on the floor, over the
//! amp ([`Floor`]), and on the browser's line, with the amp among them
//! ([`Line`]). Logical pixels at 100 %, from the window's top left corner.

use crate::board::{Board, Part, Place, Slot};
use egui::{Pos2, Rect, Vec2, pos2, vec2};

/// The size of a pedal's image.
pub const PEDAL: Vec2 = Vec2::new(150.0, 265.0);
/// Between two pedals, room for their plugs and the cable, for a pedal of
/// full size.
const GAP: f32 = 69.0;
/// Between the two parts, where the amp's cables go down.
const AMP_GAP: f32 = 170.0;

/// The floor's room for the pedals, left to right.
const FLOOR_X: (f32, f32) = (86.0, 1130.0);
/// The middle of the pedals: of one row, then of each part's own.
const ROW_Y: f32 = 244.5;
const ROWS_Y: [f32; 2] = [170.0, 343.0];
/// Two rows have room for pedals this large, with their names over them.
const ROWS_ZOOM: f32 = 0.54;

/// The browser's line.
const LINE_X: (f32, f32) = (46.0, 1154.0);
const LINE_Y: f32 = 146.0;
const LINE_ZOOM: f32 = 82.0 / PEDAL.x;
/// The amp on the line: its image's size, and how large it is drawn when a
/// pedal is at [`LINE_ZOOM`].
pub const AMP: Vec2 = Vec2::new(658.0, 216.0);
const LINE_AMP_ZOOM: f32 = 0.48;

/// A pedal and the place it has.
#[derive(Clone, Debug, PartialEq)]
pub struct Spot {
    pub place: Place,
    pub pedal: String,
    pub rect: Rect,
}

/// The rows' middle and left edges, then every pedal of `slots`.
fn row(slots: &[Slot], part: Part, left: f32, middle: f32, zoom: f32) -> Vec<Spot> {
    let size = PEDAL * zoom;
    let step = (PEDAL.x + GAP) * zoom;
    let at = |i: usize| pos2(left + step * i as f32, middle - size.y / 2.0);
    let spot = |(index, slot): (usize, &Slot)| Spot {
        place: Place::new(part, index),
        pedal: slot.pedal.clone(),
        rect: Rect::from_min_size(at(index), size),
    };
    slots.iter().enumerate().map(spot).collect()
}

/// The width of `n` pedals in a row, at full size.
fn width(n: usize) -> f32 {
    (n as f32 * (PEDAL.x + GAP) - GAP).max(0.0)
}

/// The board on the floor: both parts in a row, or each in its own when
/// that leaves the pedals larger.
#[derive(Clone, Debug, PartialEq)]
pub struct Floor {
    pub spots: Vec<Spot>,
    /// 1 for pedals of full size.
    pub zoom: f32,
    pub two_rows: bool,
    /// Where the second part starts, for a row that has none yet.
    opening: f32,
}

impl Floor {
    pub fn new(board: &Board) -> Self {
        let room = FLOOR_X.1 - FLOOR_X.0;
        let (before, after) = (&board.before, &board.after);
        let gap = if after.is_empty() { 0.0 } else { AMP_GAP };
        let one = (room / (width(before.len()) + gap + width(after.len()))).min(1.0);
        let longest = width(before.len().max(after.len()));
        let two = (room / longest).min(ROWS_ZOOM);
        let two_rows = !after.is_empty() && one < two;
        let left = FLOOR_X.0;
        let (zoom, mut spots) = if two_rows {
            (two, row(before, Part::Before, left, ROWS_Y[0], two))
        } else {
            (one, row(before, Part::Before, left, ROW_Y, one))
        };
        let end = left + width(before.len()) * zoom;
        spots.extend(if two_rows {
            row(after, Part::After, left, ROWS_Y[1], zoom)
        } else {
            row(after, Part::After, end + gap * zoom, ROW_Y, zoom)
        });
        Self {
            spots,
            zoom,
            two_rows,
            opening: end + AMP_GAP * zoom,
        }
    }

    /// Where the pedal `held` would go, dropped at `at`; `None` off the
    /// floor. The place is counted without it, as [`Board::put`] wants.
    pub fn target(&self, at: Pos2, held: &str) -> Option<Place> {
        if !(56.0..430.0).contains(&at.y) || !(0.0..1200.0).contains(&at.x) {
            return None;
        }
        let part = if self.two_rows {
            if at.y < (ROWS_Y[0] + ROWS_Y[1]) / 2.0 {
                Part::Before
            } else {
                Part::After
            }
        } else {
            let first = self.spots.iter().find(|s| s.place.part == Part::After);
            let split = first.map_or(self.opening, |s| s.rect.left() - AMP_GAP / 2.0 * self.zoom);
            if at.x < split {
                Part::Before
            } else {
                Part::After
            }
        };
        Some(place(&self.spots, part, at.x, held))
    }
}

/// The place in `part` for the pedal `held`, over `x`.
fn place(spots: &[Spot], part: Part, x: f32, held: &str) -> Place {
    let left = |s: &&Spot| s.place.part == part && s.pedal != held && s.rect.center().x < x;
    Place::new(part, spots.iter().filter(left).count())
}

/// The whole signal on one line, the amp between the two parts.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub spots: Vec<Spot>,
    pub zoom: f32,
    pub amp: Rect,
}

impl Line {
    pub fn new(board: &Board) -> Self {
        let (before, after) = (&board.before, &board.after);
        let amp = AMP.x * LINE_AMP_ZOOM / LINE_ZOOM;
        let gaps = GAP * (usize::from(!before.is_empty()) + usize::from(!after.is_empty())) as f32;
        let whole = width(before.len()) + width(after.len()) + amp + gaps;
        let zoom = ((LINE_X.1 - LINE_X.0) / whole).min(LINE_ZOOM);
        let left = 600.0 - whole * zoom / 2.0;
        let mut spots = row(before, Part::Before, left, LINE_Y, zoom);
        let gap = GAP * zoom;
        let x = spots.last().map_or(left, |s| s.rect.right() + gap);
        let size = AMP * LINE_AMP_ZOOM * zoom / LINE_ZOOM;
        let amp = Rect::from_min_size(pos2(x, LINE_Y - size.y / 2.0), size);
        spots.extend(row(after, Part::After, amp.right() + gap, LINE_Y, zoom));
        Self { spots, zoom, amp }
    }

    /// As [`Floor::target`], on the line.
    pub fn target(&self, at: Pos2, held: &str) -> Option<Place> {
        if !LINE_ZONE.contains(at) {
            return None;
        }
        let part = if at.x < self.amp.center().x {
            Part::Before
        } else {
            Part::After
        };
        Some(place(&self.spots, part, at.x, held))
    }
}

/// The browser's line in the window, over its shelves.
pub const LINE_ZONE: Rect = Rect {
    min: Pos2 { x: 0.0, y: 56.0 },
    max: Pos2 {
        x: 1200.0,
        y: 236.0,
    },
};

/// Room around a pedal for its plugs.
pub fn plugs(rect: Rect, zoom: f32) -> Rect {
    rect.expand2(vec2(GAP / 2.0 * zoom, 0.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::{CLAMP, EMBER, TN1};

    fn board(before: usize, after: usize) -> Board {
        let slots = |n: usize, of: &str| -> Vec<Slot> {
            (0..n).map(|i| Slot::new(&format!("x.{of}{i}"))).collect()
        };
        Board {
            before: slots(before, "b"),
            after: slots(after, "a"),
            ..Board::default()
        }
    }

    /// The board of a new project is where the art has it.
    #[test]
    fn first_board_is_at_full_size() {
        let floor = Floor::new(&Board::default());
        assert_eq!(floor.zoom, 1.0);
        let at: Vec<Pos2> = floor.spots.iter().map(|s| s.rect.min).collect();
        let want = [86.0, 305.0, 524.0].map(|x| pos2(x, 112.0));
        assert_eq!(at, want);
        assert!(floor.spots.iter().all(|s| s.rect.size() == PEDAL));
    }

    /// From one pedal to twelve, whatever the split: in the window, apart,
    /// in the order of the signal, and never too small to turn a knob.
    #[test]
    fn every_board_fits() {
        for before in 1..=12 {
            for after in 0..=(12 - before) {
                let b = board(before, after);
                let floor = Floor::new(&b);
                let line = Line::new(&b);
                assert_eq!(floor.spots.len(), before + after);
                let zone = Rect::from_min_max(pos2(0.0, 56.0), pos2(1160.0, 430.0));
                for (spots, zone, zoom) in [
                    (&floor.spots, zone, floor.zoom),
                    (&line.spots, LINE_ZONE, line.zoom),
                ] {
                    let what = format!("{before} + {after}");
                    for s in spots {
                        assert!(zone.contains_rect(s.rect), "{what}: {s:?}");
                    }
                    for (i, a) in spots.iter().enumerate() {
                        for b in &spots[i + 1..] {
                            let (a, b) = (plugs(a.rect, zoom), plugs(b.rect, zoom));
                            assert!(!a.shrink(0.1).intersects(b), "{what}");
                        }
                    }
                }
                let amp = line.amp;
                assert!(LINE_ZONE.contains_rect(amp));
                for s in &line.spots {
                    let ahead = s.rect.right() < amp.left();
                    assert_eq!(ahead, s.place.part == Part::Before);
                }
                assert!(floor.zoom >= 0.4, "{before} + {after}: {}", floor.zoom);
            }
        }
        assert!(!Floor::new(&board(4, 1)).two_rows);
        assert!(Floor::new(&board(7, 3)).two_rows);
    }

    /// Held where it would be dropped, a pedal stays there: the target does
    /// not flicker as the others make room.
    #[test]
    fn a_target_holds_still() {
        for start in [Board::default(), board(2, 2), board(6, 4)] {
            for y in [150.0, 244.0, 360.0] {
                for x in (10..1190).step_by(7) {
                    let at = pos2(x as f32, y);
                    let held = "x.new";
                    let mut trial = start.clone();
                    let mut last = None;
                    for _ in 0..4 {
                        let target = Floor::new(&trial).target(at, held).unwrap();
                        trial = start.clone();
                        trial.put(held, target);
                        if last == Some(target) {
                            break;
                        }
                        last = Some(target);
                    }
                    let again = Floor::new(&trial).target(at, held);
                    assert_eq!(again, last, "{at:?} {}", start.before.len());
                }
            }
        }
    }

    #[test]
    fn a_pedal_drops_where_it_is_held() {
        let floor = Floor::new(&Board::default());
        let target = |x| floor.target(pos2(x, 240.0), CLAMP);
        assert_eq!(target(610.0), Some(Place::new(Part::Before, 2)));
        assert_eq!(target(300.0), Some(Place::new(Part::Before, 1)));
        assert_eq!(target(1000.0), Some(Place::new(Part::After, 0)));
        assert_eq!(floor.target(pos2(300.0, 600.0), CLAMP), None);
        let line = Line::new(&Board::default());
        let right = pos2(line.amp.right() + 20.0, 140.0);
        assert_eq!(line.target(right, EMBER), Some(Place::new(Part::After, 0)));
        assert_eq!(line.target(pos2(600.0, 500.0), EMBER), None);
        assert_eq!(Board::default().before[0].pedal, TN1);
    }
}
