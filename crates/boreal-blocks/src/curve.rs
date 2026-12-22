//! Clipping curves, named or drawn, with first-order antiderivative
//! anti-aliasing (the output is the average of the curve between two samples).

use boreal_dsp::ember::tanh_adaa;

/// A drawn curve covers inputs from `-DOMAIN` to `DOMAIN`; beyond, it is flat.
pub const DOMAIN: f32 = 4.0;
const CELLS: usize = 1024;

#[derive(Clone, Debug)]
pub enum Curve {
    /// tanh, computed exactly.
    Soft,
    Table(Box<Table>),
}

/// The curve and its antiderivative on a regular grid.
#[derive(Clone, Debug)]
pub struct Table {
    y: Vec<f32>,
    area: Vec<f64>,
}

impl Table {
    fn new(f: impl Fn(f64) -> f64) -> Self {
        let step = 2.0 * f64::from(DOMAIN) / CELLS as f64;
        let y: Vec<f32> = (0..=CELLS)
            .map(|i| f(i as f64 * step - f64::from(DOMAIN)) as f32)
            .collect();
        let mut area = Vec::with_capacity(CELLS + 1);
        let mut sum = 0.0;
        area.push(sum);
        for w in y.windows(2) {
            sum += 0.5 * (f64::from(w[0]) + f64::from(w[1])) * step;
            area.push(sum);
        }
        Self { y, area }
    }

    /// Cell and place in it; `None` outside of the grid.
    #[inline]
    fn cell(x: f64) -> Option<(usize, f64)> {
        let at = (x + f64::from(DOMAIN)) * (CELLS as f64 / (2.0 * f64::from(DOMAIN)));
        (at >= 0.0 && at < CELLS as f64).then(|| (at as usize, at.fract()))
    }

    #[inline]
    fn value(&self, x: f64) -> f64 {
        match Self::cell(x) {
            Some((i, f)) => {
                let (a, b) = (f64::from(self.y[i]), f64::from(self.y[i + 1]));
                a + (b - a) * f
            }
            None => f64::from(self.y[if x < 0.0 { 0 } else { CELLS }]),
        }
    }

    #[inline]
    fn integral(&self, x: f64) -> f64 {
        const STEP: f64 = 2.0 * DOMAIN as f64 / CELLS as f64;
        match Self::cell(x) {
            Some((i, f)) => {
                let (a, b) = (f64::from(self.y[i]), f64::from(self.y[i + 1]));
                self.area[i] + STEP * f * (a + 0.5 * (b - a) * f)
            }
            None if x < 0.0 => (x + f64::from(DOMAIN)) * f64::from(self.y[0]),
            None => self.area[CELLS] + (x - f64::from(DOMAIN)) * f64::from(self.y[CELLS]),
        }
    }
}

impl Curve {
    pub const NAMES: [&'static str; 6] = ["soft", "hard", "diode", "tube", "fold", "rectify"];

    pub fn named(name: &str) -> Option<Self> {
        let table = |f: fn(f64) -> f64| Some(Self::Table(Box::new(Table::new(f))));
        match name {
            "soft" => Some(Self::Soft),
            // Two silicon diodes back to back, idealised.
            "hard" => table(|x| x.clamp(-1.0, 1.0)),
            // A diode's exponential knee.
            "diode" => table(|x| x.signum() * (1.0 - (-x.abs()).exp())),
            // A triode: one side runs out of room before the other.
            "tube" => table(|x| {
                if x < 0.0 {
                    x.tanh()
                } else {
                    0.6 * (x / 0.6).tanh()
                }
            }),
            // Past the top, the wave folds back on itself.
            "fold" => table(|x| (x * std::f64::consts::FRAC_PI_2).sin()),
            // Both halves of the wave on the same side: an octave up.
            "rectify" => table(|x| x.abs().min(1.0)),
            _ => None,
        }
    }

    /// Through `points` (x increasing), with no overshoot between them
    /// (monotone cubic, Fritsch and Carlson); flat before and after.
    pub fn drawn(points: &[(f32, f32)]) -> Self {
        let p: Vec<(f64, f64)> = points
            .iter()
            .map(|&(x, y)| (f64::from(x), f64::from(y)))
            .collect();
        let n = p.len();
        let slope: Vec<f64> = p
            .windows(2)
            .map(|w| (w[1].1 - w[0].1) / (w[1].0 - w[0].0))
            .collect();
        let tangent: Vec<f64> = (0..n)
            .map(|i| {
                if i == 0 {
                    return slope[0];
                }
                if i == n - 1 {
                    return slope[n - 2];
                }
                let (a, b) = (slope[i - 1], slope[i]);
                if a * b <= 0.0 {
                    return 0.0;
                }
                let (ha, hb) = (p[i].0 - p[i - 1].0, p[i + 1].0 - p[i].0);
                let (wa, wb) = (2.0 * hb + ha, hb + 2.0 * ha);
                (wa + wb) / (wa / a + wb / b)
            })
            .collect();
        Self::Table(Box::new(Table::new(|x| {
            if x <= p[0].0 {
                return p[0].1;
            }
            let Some(i) = p.windows(2).position(|w| x < w[1].0) else {
                return p[n - 1].1;
            };
            let h = p[i + 1].0 - p[i].0;
            let t = (x - p[i].0) / h;
            let (t2, t3) = (t * t, t * t * t);
            (2.0 * t3 - 3.0 * t2 + 1.0) * p[i].1
                + (t3 - 2.0 * t2 + t) * h * tangent[i]
                + (3.0 * t2 - 2.0 * t3) * p[i + 1].1
                + (t3 - t2) * h * tangent[i + 1]
        })))
    }

    /// The two halves of the wave are not treated the same.
    pub fn uneven(&self) -> bool {
        (0..=64).any(|i| {
            let x = DOMAIN * i as f32 / 64.0;
            (self.value(x) + self.value(-x)).abs() > 1e-3
        })
    }

    pub fn value(&self, x: f32) -> f32 {
        match self {
            Self::Soft => x.tanh(),
            Self::Table(t) => t.value(f64::from(x)) as f32,
        }
    }

    /// Average of the curve from `x1` to `x`.
    #[inline]
    pub fn average(&self, x: f32, x1: f32) -> f32 {
        match self {
            Self::Soft => tanh_adaa(x, x1),
            Self::Table(t) => {
                let (x, x1) = (f64::from(x), f64::from(x1));
                let dx = x - x1;
                if dx.abs() < 1e-5 {
                    t.value(0.5 * (x + x1)) as f32
                } else {
                    ((t.integral(x) - t.integral(x1)) / dx) as f32
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drawn_curve_passes_through_its_points_without_overshoot() {
        let points = [
            (-3.0, -0.9),
            (-0.5, -0.6),
            (0.0, 0.0),
            (0.4, 0.7),
            (2.0, 0.7),
        ];
        let c = Curve::drawn(&points);
        for (x, y) in points {
            assert!((c.value(x) - y).abs() < 2e-3, "{x}: {} / {y}", c.value(x));
        }
        for i in 0..800 {
            let y = c.value(i as f32 / 100.0 - 4.0);
            assert!((-0.9001..=0.7001).contains(&y));
        }
        assert_eq!(c.value(-100.0), -0.9);
    }

    #[test]
    fn the_average_is_the_integral_of_the_curve() {
        for name in Curve::NAMES {
            let c = Curve::named(name).unwrap();
            for (a, b) in [(-0.3f32, 0.9f32), (-6.0, 5.0), (2.0, 2.5), (-3.9, -7.0)] {
                let n = 20_000;
                let sum: f64 = (0..n)
                    .map(|i| f64::from(c.value(a + (b - a) * (i as f32 + 0.5) / n as f32)))
                    .sum();
                let got = c.average(b, a);
                assert!(
                    (f64::from(got) - sum / f64::from(n)).abs() < 1e-3,
                    "{name} {a}..{b}"
                );
            }
        }
    }
}
