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
    /// Integral of `x` times the curve, for `spread`.
    moment: Vec<f64>,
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
        // Each piece of `y` is a straight line, so Simpson's rule is exact.
        let mut moment = Vec::with_capacity(CELLS + 1);
        let mut sum = 0.0;
        moment.push(sum);
        for (i, w) in y.windows(2).enumerate() {
            let (a, b) = (f64::from(w[0]), f64::from(w[1]));
            let x = i as f64 * step - f64::from(DOMAIN);
            sum += step / 6.0 * (x * a + 2.0 * (x + 0.5 * step) * (a + b) + (x + step) * b);
            moment.push(sum);
        }
        Self { y, area, moment }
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

    /// Where the curve is at `x`: what `rising` compares.
    #[inline]
    fn point(&self, x: f64) -> Point {
        const STEP: f64 = 2.0 * DOMAIN as f64 / CELLS as f64;
        let edge = f64::from(DOMAIN);
        let past = |edge: f64, i: usize| {
            let y = f64::from(self.y[i]);
            Point {
                x,
                area: self.area[i] + (x - edge) * y,
                moment: self.moment[i] + 0.5 * (x * x - edge * edge) * y,
            }
        };
        match Self::cell(x) {
            Some((i, f)) => {
                let a = f64::from(self.y[i]);
                let half = 0.5 * (f64::from(self.y[i + 1]) - a) * f;
                let (x0, w) = (i as f64 * STEP - edge, STEP * f);
                let (m, e) = (a + half, a + 2.0 * half);
                let middle = 4.0 * (x0 + 0.5 * w) * m;
                Point {
                    x,
                    area: self.area[i] + w * m,
                    moment: self.moment[i] + w / 6.0 * (x0 * a + middle + (x0 + w) * e),
                }
            }
            None if x < 0.0 => past(-edge, 0),
            None => past(edge, CELLS),
        }
    }

    /// Averages of the curve on the way from `a` to `b`: the weight falls from
    /// 1 at `a` to 0 at `b`, then the other way around.
    #[inline]
    fn halves(&self, a: &Point, b: &Point) -> (f64, f64) {
        let d = b.x - a.x;
        let edge = f64::from(DOMAIN);
        if d.abs() < 1e-3 || a.x.min(b.x) >= edge || a.x.max(b.x) <= -edge {
            // The centre of a triangle is a third of the way from its tall side.
            let at = |part: f64| 0.5 * self.value(a.x + d * part);
            return (at(1.0 / 3.0), at(2.0 / 3.0));
        }
        let per = 1.0 / d;
        let area = (b.area - a.area) * per;
        let rising = ((b.moment - a.moment) * per - a.x * area) * per;
        (area - rising, rising)
    }
}

/// A place on a curve, with the integrals of the curve and of `x` times the
/// curve up to there.
#[derive(Clone, Copy, Debug, Default)]
struct Point {
    x: f64,
    area: f64,
    moment: f64,
}

/// What `Curve::spread` keeps from one sample to the next.
#[derive(Clone, Copy, Debug, Default)]
pub struct Last {
    at: Point,
    /// Half of the next average: the way that led to `at`.
    half: f64,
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

    /// The same curve, in a table: `spread` needs one.
    pub fn tabled(self) -> Self {
        match self {
            Self::Soft => Self::Table(Box::new(Table::new(f64::tanh))),
            table => table,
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

    /// Average of the curve from the sample before last to `x` by way of the
    /// last one, where it weighs the most: second-order anti-aliasing, for a
    /// curve that is `tabled`. `last` starts as `still`.
    #[inline]
    pub fn spread(&self, x: f32, last: &mut Last) -> f32 {
        let Self::Table(t) = self else {
            return self.value(x);
        };
        let now = t.point(f64::from(x));
        let (falling, rising) = t.halves(&last.at, &now);
        let y = last.half + falling;
        *last = Last {
            at: now,
            half: rising,
        };
        y as f32
    }

    /// Average of the curve from the last sample to `x`; `last` is that sample
    /// and the integral of the curve up to it.
    #[inline]
    pub fn average(&self, x: f32, last: &mut (f32, f64)) -> f32 {
        let x1 = std::mem::replace(&mut last.0, x);
        match self {
            Self::Soft => tanh_adaa(x, x1),
            Self::Table(t) => {
                let (x, x1) = (f64::from(x), f64::from(x1));
                let area = t.integral(x);
                let area1 = std::mem::replace(&mut last.1, area);
                let dx = x - x1;
                if dx.abs() < 1e-5 {
                    t.value(0.5 * (x + x1)) as f32
                } else {
                    ((area - area1) / dx) as f32
                }
            }
        }
    }

    /// `last` of `spread`, for a wave that starts at 0.
    pub fn still(&self) -> Last {
        match self {
            Self::Soft => Default::default(),
            Self::Table(t) => Last {
                at: t.point(0.0),
                half: 0.5 * t.value(0.0),
            },
        }
    }

    /// `last` of `average`, for a wave that starts at 0.
    pub fn rest(&self) -> (f32, f64) {
        match self {
            Self::Soft => (0.0, 0.0),
            Self::Table(t) => (0.0, t.integral(0.0)),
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
                let mut last = c.rest();
                c.average(a, &mut last);
                let got = c.average(b, &mut last);
                assert!(
                    (f64::from(got) - sum / f64::from(n)).abs() < 1e-3,
                    "{name} {a}..{b}"
                );
            }
        }
    }
}
