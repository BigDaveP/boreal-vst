//! A room: four all-passes that scatter each attack, then eight delay lines
//! that feed one another (a Hadamard matrix keeps their power), each losing
//! what the decay asks for on every lap.
//!
//! It gives the room alone; a `blend` or a `mix` adds the guitar.

use crate::engine::{ANTI_DENORMAL, Ramp};
use boreal_dsp::modulation::Line;
use boreal_dsp::util::OnePole;
use std::f32::consts::TAU;

const LINES: usize = 8;
/// Lengths in the largest room, ms: no two share a divisor, so that their
/// echoes do not pile up into a note.
const LENGTHS: [[f32; LINES]; 2] = [
    [43.7, 51.1, 59.9, 67.3, 76.1, 84.9, 95.3, 107.9],
    [45.1, 49.3, 61.7, 65.9, 78.7, 82.3, 97.1, 104.3],
];
/// The scattering all-passes, ms, and how much each sends around.
const SCATTER: [[f32; 4]; 2] = [[2.13, 3.67, 6.89, 10.57], [2.31, 3.41, 7.13, 10.03]];
const SCATTER_GAIN: [f32; 4] = [0.75, 0.75, 0.625, 0.625];
/// Signs of the lines at the output: the two sides hear the room differently.
const OUT: [[f32; LINES]; 2] = [
    [1.0, -1.0, 1.0, 1.0, -1.0, 1.0, -1.0, -1.0],
    [1.0, 1.0, -1.0, 1.0, -1.0, -1.0, 1.0, -1.0],
];
/// The lengths move by this much at the most, so that a long tail does not ring.
const SWAY_MS: f32 = 0.45;
const SWAY_HZ: [f32; LINES] = [0.31, 0.47, 0.59, 0.71, 0.83, 0.37, 0.53, 0.67];
/// The room as loud as what enters it.
const LEVEL: f32 = 1.4;

#[derive(Clone, Debug)]
pub struct Reverb {
    side: usize,
    scatter: [Line; 4],
    scatter_len: [f32; 4],
    lines: [Line; LINES],
    damp: [OnePole; LINES],
    keep: [f32; LINES],
    length: [Ramp; LINES],
    phase: [f32; LINES],
    level: Ramp,
}

impl Reverb {
    pub fn new(right: bool) -> Self {
        Self {
            side: usize::from(right),
            scatter: Default::default(),
            scatter_len: [0.0; 4],
            lines: Default::default(),
            damp: [OnePole::default(); LINES],
            keep: [0.0; LINES],
            length: [Ramp::default(); LINES],
            phase: std::array::from_fn(|i| i as f32 / LINES as f32),
            level: Ramp::default(),
        }
    }

    pub fn prepare(&mut self, rate: f32) {
        for (i, line) in self.scatter.iter_mut().enumerate() {
            self.scatter_len[i] = (SCATTER[self.side][i] * 0.001 * rate).round();
            line.prepare(self.scatter_len[i] + 2.0);
        }
        for (line, ms) in self.lines.iter_mut().zip(LENGTHS[self.side]) {
            line.prepare((ms + SWAY_MS) * 0.001 * rate + 4.0);
        }
    }

    pub fn reset(&mut self) {
        self.scatter.iter_mut().for_each(Line::reset);
        self.lines.iter_mut().for_each(Line::reset);
        self.damp.iter_mut().for_each(OnePole::reset);
        self.phase = std::array::from_fn(|i| i as f32 / LINES as f32);
    }

    /// `decay`: seconds to lose 60 dB; `size`: 0 to 1, of the largest room;
    /// `damp`: Hz; `motion`: 0 to 1.
    pub fn update(&mut self, v: &[f32], moved: bool, jump: bool, n: usize, rate: f32) {
        let &[decay, size, damp, motion] = v else {
            return;
        };
        let mut lost = 0.0;
        for i in 0..LINES {
            let ms = LENGTHS[self.side][i] * size;
            if moved {
                self.keep[i] = 10f32.powf(-3.0 * ms * 0.001 / decay);
                self.damp[i].set(damp, rate);
            }
            lost += 1.0 - self.keep[i] * self.keep[i];
            if !jump {
                self.phase[i] = (self.phase[i] + SWAY_HZ[i] * n as f32 / rate).fract();
            }
            let sway = motion * SWAY_MS * (TAU * self.phase[i]).sin();
            // A small room moves less, or it would be out of tune.
            let ms = ms + sway * size.sqrt();
            self.length[i].to((ms * 0.001 * rate).max(2.0), n, jump);
        }
        // A held note is as loud in a long room as in a short one.
        let level = LEVEL * (lost / LINES as f32).sqrt();
        self.level.to(level, n, jump);
    }

    pub fn process(&mut self, x: &mut [f32]) {
        let sign = &OUT[self.side];
        for v in x {
            let mut s = *v + ANTI_DENORMAL;
            for ((line, &len), g) in self
                .scatter
                .iter_mut()
                .zip(&self.scatter_len)
                .zip(SCATTER_GAIN)
            {
                let late = line.read(len);
                let into = s - g * late;
                line.write(into);
                s = late + g * into;
            }
            let mut a = [0.0; LINES];
            for i in 0..LINES {
                let late = self.lines[i].read(self.length[i].next());
                a[i] = self.keep[i] * self.damp[i].lowpass(late);
            }
            let out: f32 = a.iter().zip(sign).map(|(a, s)| a * s).sum();
            // Hadamard, three rounds of sums and differences.
            for half in [4, 2, 1] {
                for i in 0..LINES {
                    if i & half == 0 {
                        let (p, q) = (a[i], a[i + half]);
                        (a[i], a[i + half]) = (p + q, p - q);
                    }
                }
            }
            const EVEN: f32 = 0.353_553_4; // 1 / sqrt(8)
            for (i, (line, a)) in self.lines.iter_mut().zip(a).enumerate() {
                // In with alternate signs, so that the lines do not start together.
                let enter = if i & 1 == 0 { s } else { -s };
                line.write(EVEN * (a + enter));
            }
            *v = out * self.level.next();
        }
    }
}
