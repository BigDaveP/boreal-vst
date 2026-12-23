//! Where the parts of a circuit go on their board, and the traces between
//! them: rows that turn at each end, as on the website
//! (`components/atelier/Board.tsx`).

use boreal_atelier::{parts, sources};
use egui::{Pos2, Vec2, pos2, vec2};
use serde_json::Value as Json;
use std::collections::HashMap;

/// A part on the board: its place in the circuit, and its middle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cell {
    /// -1 for the guitar, the circuit's length for the output.
    pub part: isize,
    pub at: Pos2,
    row: usize,
    /// The sound goes to the right.
    right: bool,
}

/// Between two parts that follow each other: where one can be added.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gap {
    pub at: Pos2,
    /// The place it would take.
    pub before: usize,
}

pub struct Plan {
    /// The guitar, the parts that the sound goes through, the output.
    pub cells: Vec<Cell>,
    /// The parts that move the others.
    pub drivers: Vec<Cell>,
    pub gaps: Vec<Gap>,
    pub wires: Vec<Vec<Pos2>>,
    pub links: Vec<Vec<Pos2>>,
    /// The width of a cell, and the height of a picture.
    pub cell: f32,
    pub art: f32,
    pub height: f32,
}

const TOP: f32 = 34.0;
/// Under a picture: a name on two lines, then what it does.
const WORDS: f32 = 70.0;
const EDGE: f32 = 30.0;
/// The least and the most a cell takes.
const CELL: (f32, f32) = (104.0, 190.0);
const CUT: f32 = 12.0;

/// `points` with the corners cut, as on a real board.
fn trace(points: &[Pos2]) -> Vec<Pos2> {
    let mut line = Vec::with_capacity(points.len() * 2);
    for (i, p) in points.iter().enumerate() {
        if i == 0 || i + 1 == points.len() {
            line.push(*p);
            continue;
        }
        for near in [points[i - 1], points[i + 1]] {
            let way = near - *p;
            let far = way.length().max(1.0);
            line.push(*p + way * (CUT.min(far / 2.0) / far));
        }
    }
    line
}

impl Plan {
    /// The board of `circuit`, `size` large at best: a long circuit is
    /// higher.
    pub fn new(circuit: &[Json], size: Vec2) -> Self {
        let places = |control: bool| {
            let all = circuit.iter().enumerate();
            all.filter(move |(_, b)| parts::is_control(b) == control)
                .map(|(i, _)| i)
                .collect::<Vec<usize>>()
        };
        let (sound, control) = (places(false), places(true));
        let count = sound.len() + 2;
        let room = size.x - 2.0 * EDGE;
        let fit = |cols: usize| {
            let rows = count
                .div_ceil(cols)
                .max(control.len().div_ceil(cols).min(1));
            let cell = (room / cols as f32).min(CELL.1);
            let art = cell * 0.68;
            let under = if control.is_empty() { 0.0 } else { art + WORDS };
            (cols, cell, art, TOP + rows as f32 * (art + WORDS) + under)
        };
        let most = ((room / CELL.0) as usize).max(3);
        let sizes: Vec<_> = (3..=most).map(fit).collect();
        // The largest parts that show the whole circuit; else the most in a
        // row.
        let best = sizes.iter().find(|s| s.3 <= size.y);
        let (cols, cell, art, _) = *best.or(sizes.last()).expect("3 columns at least");
        let rows = count.div_ceil(cols);
        let pitch = art + WORDS;
        let left = (size.x - cell * cols as f32) / 2.0;
        let spot = |n: usize, part: isize| {
            let (row, c) = (n / cols, n % cols);
            let right = row.is_multiple_of(2);
            let c = if right { c } else { cols - 1 - c };
            let at = pos2(
                left + cell * (c as f32 + 0.5),
                TOP + row as f32 * pitch + art / 2.0,
            );
            Cell {
                part,
                at,
                row,
                right,
            }
        };
        let mut cells = vec![spot(0, -1)];
        cells.extend(
            sound
                .iter()
                .enumerate()
                .map(|(n, i)| spot(n + 1, *i as isize)),
        );
        cells.push(spot(count - 1, circuit.len() as isize));

        let outer = |c: &Cell| {
            if c.right {
                left + cell * cols as f32 + 6.0
            } else {
                left - 6.0
            }
        };
        let mut gaps = Vec::new();
        let mut ways = Vec::new();
        for pair in cells.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let (at, way) = if a.row == b.row {
                (a.at + (b.at - a.at) / 2.0, vec![a.at, b.at])
            } else {
                let x = outer(&a);
                let turn = [a.at, pos2(x, a.at.y), pos2(x, b.at.y), b.at];
                (pos2(x, (a.at.y + b.at.y) / 2.0), turn.to_vec())
            };
            gaps.push(Gap {
                at,
                before: b.part as usize,
            });
            ways.push(way);
        }

        let name = |i: usize| circuit[i].get("id").and_then(Json::as_str).unwrap_or("");
        let mut by: HashMap<&str, usize> = HashMap::from([("input", 0)]);
        for (n, i) in sound.iter().enumerate() {
            by.insert(name(*i), n + 1);
        }
        let from = sources(circuit);
        let mut lanes: HashMap<usize, usize> = HashMap::new();
        let mut wires = Vec::new();
        for (n, c) in cells.iter().enumerate().skip(1) {
            let last = [String::new()];
            let inputs = match from.get(c.part as usize) {
                Some(inputs) => inputs.as_slice(),
                None => &last,
            };
            for input in inputs {
                let a = match by.get(input.as_str()) {
                    Some(a) => *a,
                    None if n + 1 == cells.len() => n - 1,
                    None => continue,
                };
                if a + 1 == n {
                    wires.push(trace(&ways[a]));
                    continue;
                }
                let a = &cells[a];
                let side = |right: bool| if right { 1.0 } else { -1.0 };
                let tap = a.at.x + side(a.right) * cell / 2.0;
                let used = lanes.entry(c.row).or_insert(0);
                let y = TOP + c.row as f32 * pitch - 12.0 - *used as f32 * 8.0;
                *used += 1;
                let end = c.at.x - side(c.right) * art * 0.2;
                wires.push(trace(&[
                    a.at,
                    pos2(tap, a.at.y),
                    pos2(tap, y),
                    pos2(end, y),
                    pos2(end, c.at.y),
                ]));
            }
        }

        let base = TOP + rows as f32 * pitch;
        let driver = |(n, i): (usize, &usize)| Cell {
            part: *i as isize,
            at: pos2(left + cell * (n as f32 + 0.5), base + 10.0 + art / 2.0),
            row: rows,
            right: true,
        };
        let drivers: Vec<Cell> = control.iter().enumerate().map(driver).collect();
        let mut links = Vec::new();
        for c in &cells {
            let Some(b) = usize::try_from(c.part).ok().and_then(|i| circuit.get(i)) else {
                continue;
            };
            let mut movers = Vec::new();
            look(b, &mut movers);
            for by in movers {
                if let Some(d) = drivers.iter().find(|d| name(d.part as usize) == by) {
                    let (x, y) = (c.at.x + art * 0.3, base - 2.0);
                    links.push(trace(&[d.at, pos2(d.at.x, y), pos2(x, y), pos2(x, c.at.y)]));
                }
            }
        }
        let under = if control.is_empty() { 0.0 } else { art + WORDS };
        Self {
            cells,
            drivers,
            gaps,
            wires,
            links,
            cell,
            art,
            height: base + under,
        }
    }

    /// Everything `by` lower.
    pub fn lower(&mut self, by: f32) {
        let cells = self.cells.iter_mut().chain(&mut self.drivers);
        cells.for_each(|c| c.at.y += by);
        self.gaps.iter_mut().for_each(|g| g.at.y += by);
        let lines = self.wires.iter_mut().chain(&mut self.links);
        lines.flatten().for_each(|at| at.y += by);
        self.height += by;
    }

    /// The gap nearest to `at`.
    pub fn nearest(&self, at: Pos2) -> usize {
        let far = |g: &Gap| g.at.distance_sq(at);
        let all = self.gaps.iter().enumerate();
        all.min_by(|a, b| far(a.1).total_cmp(&far(b.1)))
            .map_or(0, |(i, _)| i)
    }

    /// The size of the picture of a part whose width is `ratio` times its
    /// height.
    pub fn picture(&self, ratio: f32) -> Vec2 {
        let wide = (self.art * ratio).min(self.cell * 0.94);
        vec2(wide, wide / ratio)
    }
}

/// The parts that move a value of `v`.
fn look(v: &Json, found: &mut Vec<String>) {
    match v {
        Json::Object(o) => {
            if let Some(by) = v.pointer("/mod/by").and_then(Json::as_str)
                && !found.iter().any(|f| f == by)
            {
                found.push(by.to_owned());
            }
            o.values().for_each(|v| look(v, found));
        }
        Json::Array(a) => a.iter().for_each(|v| look(v, found)),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::atelier::{starts, work_of};

    /// Every part of every pedal has a cell of its own, and a wire in.
    #[test]
    fn every_part_has_its_place() {
        for (id, guest) in starts() {
            let work = work_of(guest);
            let circuit = work.circuit();
            let plan = Plan::new(circuit, vec2(580.0, 730.0));
            assert_eq!(
                plan.cells.len() + plan.drivers.len(),
                circuit.len() + 2,
                "{id}"
            );
            let all: Vec<&Cell> = plan.cells.iter().chain(&plan.drivers).collect();
            for (i, a) in all.iter().enumerate() {
                assert!(a.at.x > plan.cell / 2.0 && a.at.x < 580.0 - plan.cell / 2.0);
                for b in &all[i + 1..] {
                    let apart = (a.at - b.at).abs();
                    assert!(
                        apart.x >= plan.cell - 0.1 || apart.y >= plan.art,
                        "{id}: {a:?} {b:?}"
                    );
                }
            }
            assert!(plan.wires.len() + 1 >= plan.cells.len(), "{id}");
            assert!(plan.height <= 730.0, "{id}: {}", plan.height);
        }
    }

    #[test]
    fn a_part_lands_in_the_nearest_gap() {
        let work = work_of(&starts()[1].1);
        let plan = Plan::new(work.circuit(), vec2(580.0, 730.0));
        for (i, gap) in plan.gaps.iter().enumerate() {
            assert_eq!(plan.nearest(gap.at + vec2(6.0, -4.0)), i);
        }
        assert_eq!(plan.gaps.last().unwrap().before, work.circuit().len());
    }
}
