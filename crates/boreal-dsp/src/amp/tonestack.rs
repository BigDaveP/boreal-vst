//! Passive three-knob tone stack (treble, bass and mid pots, three caps).
//!
//! The classic passive RC network found after the preamp of most guitar
//! amps. Node names below; the input is driven by a low impedance and the
//! output (treble wiper) is unloaded:
//!
//! ```text
//!  in --C1--+ T
//!           |
//!          R1 treble pot, wiper = out: (1-t)R1 above, t R1 below
//!           |
//!           + B -----C2-----+ X
//!           |               |
//!          l R2 bass        |
//!           |               |
//!           + M -----C3-----+
//!           |               |
//!          m R3 mid         R4 slope
//!           |               |
//!          gnd              in
//! ```
//!
//! Nodal analysis of this network gives a third-order transfer function
//! with no constant term in the numerator (it blocks DC), whose coefficients
//! are polynomial in the pot positions `t`, `l`, `m` (see
//! [`ToneStackValues::analog`]; a unit test checks it against a direct
//! nodal solve). With every knob at 0 the output is grounded through the
//! treble, bass and mid pots and the stack is silent. The knobs interact,
//! as on the real circuit.
//!
//! Discretisation: bilinear transform (no prewarping; the warping is below
//! 0.1 dB up to 5 kHz at 44.1 kHz), direct form II transposed in `f64`.
//! The knobs are smoothed over 20 ms and the coefficients recomputed every
//! sample while a knob moves.

use crate::util::Smoother;

const SMOOTH_MS: f32 = 20.0;
const ANTI_DENORMAL: f64 = 1e-20;

/// Component values in ohms and farads. `r1` treble pot, `r2` bass pot,
/// `r3` mid pot, `r4` slope resistor, `c1` treble cap, `c2` bass cap,
/// `c3` mid cap.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToneStackValues {
    pub r1: f64,
    pub r2: f64,
    pub r3: f64,
    pub r4: f64,
    pub c1: f64,
    pub c2: f64,
    pub c3: f64,
}

impl ToneStackValues {
    /// FORGE's stack, typical of American high-gain amps: 250k treble pot,
    /// 1M bass pot (audio taper), 25k mid pot, 100k slope resistor, 250 pF
    /// treble cap, 33 nF bass and mid caps. At noon it has a mid dip near
    /// 450 Hz about 6.5 dB below 100 Hz.
    pub const AMERICAN: Self = Self {
        r1: 250e3,
        r2: 1e6,
        r3: 25e3,
        r4: 100e3,
        c1: 250e-12,
        c2: 33e-9,
        c3: 33e-9,
    };

    /// RAMPART's stack: a lower slope resistor and a larger treble cap fill
    /// the mids. At noon the dip is near 650 Hz, about 4.4 dB below 80 Hz.
    /// `r3` is the mid pot and its parallel resistor taken together.
    pub const RAMPART: Self = Self {
        r1: 250e3,
        r2: 1e6,
        r3: 25e3,
        r4: 47e3,
        c1: 470e-12,
        c2: 22e-9,
        c3: 22e-9,
    };

    /// REGENT's stack, which sits before the gain: larger bass and mid caps
    /// and a small mid pot. At the settings it is meant for (bass 2, mid 4,
    /// treble 7) it lowers the lows by 17 dB against the highs.
    ///
    /// The published schematics disagree on `r4` and `r2` (150k and 1M, or
    /// 100k and 250k). These are the first pair, not checked on an amp.
    pub const REGENT: Self = Self {
        r1: 250e3,
        r2: 1e6,
        r3: 10e3,
        r4: 150e3,
        c1: 250e-12,
        c2: 100e-9,
        c3: 47e-9,
    };

    /// SOVEREIGN's stack: the lowest slope resistor of the four, so the mids
    /// stay. At noon the dip is near 650 Hz, about 4 dB below 80 Hz.
    pub const SOVEREIGN: Self = Self {
        r1: 250e3,
        r2: 1e6,
        r3: 25e3,
        r4: 33e3,
        c1: 470e-12,
        c2: 22e-9,
        c3: 22e-9,
    };

    /// Continuous-time transfer function for pot positions `t` (treble),
    /// `l` (bass), `m` (mid), each 0..1:
    /// `H(s) = (b0 + b1 s + b2 s^2 + b3 s^3) / (a0 + a1 s + a2 s^2 + a3 s^3)`,
    /// returned as `([b0..b3], [a0..a3])` with `a0 = 1` and `b0 = 0`.
    pub fn analog(&self, t: f64, l: f64, m: f64) -> ([f64; 4], [f64; 4]) {
        let Self {
            r1,
            r2,
            r3,
            r4,
            c1,
            c2,
            c3,
        } = *self;
        let b1 = t * c1 * r1 + l * (c1 + c2) * r2 + m * (c1 + c2 + c3) * r3;
        let b2 = t * (c1 * c2 + c1 * c3) * r1 * r4
            + l * (c1 * c2 * r1 * r2 + c1 * c2 * r2 * r4 + c1 * c3 * r2 * r4)
            + m * (c1 * c2 * r1 * r3 + c1 * c2 * r3 * r4 + c1 * c3 * r1 * r3 + c1 * c3 * r3 * r4)
            + l * m * (c1 * c3 + c2 * c3) * r2 * r3;
        let b3 = c1 * c2 * c3 * r2 * (l * m * (r1 * r3 + r3 * r4) + l * t * r1 * r4);
        let a1 = c1 * r1 + (c2 + c3) * r4 + l * (c1 + c2) * r2 + m * (c1 + c2 + c3) * r3;
        let a2 = (c1 * c2 + c1 * c3) * r1 * r4
            + l * (c1 * c2 * r1 * r2 + c1 * c2 * r2 * r4 + c1 * c3 * r2 * r4 + c2 * c3 * r2 * r4)
            + m * (c1 * c2 * r1 * r3 + c1 * c2 * r3 * r4 + c1 * c3 * r1 * r3 + c1 * c3 * r3 * r4)
            + l * m * (c1 * c3 + c2 * c3) * r2 * r3;
        let a3 = c1 * c2 * c3 * r2 * (l * m * (r1 * r3 + r3 * r4) + l * r1 * r4);
        ([0.0, b1, b2, b3], [1.0, a1, a2, a3])
    }
}

/// Pot positions (t, l, m) for knobs 0..10. Treble and mid pots are linear;
/// the bass pot is audio taper (10 % of its resistance at mid rotation).
fn positions(bass: f32, mid: f32, treble: f32) -> (f64, f64, f64) {
    let t = treble.clamp(0.0, 10.0) as f64 / 10.0;
    let m = mid.clamp(0.0, 10.0) as f64 / 10.0;
    let l = (100f64.powf(bass.clamp(0.0, 10.0) as f64 / 10.0) - 1.0) / 99.0;
    (t, l, m)
}

/// Bilinear transform `s = c (1 - z^-1) / (1 + z^-1)` of a third-order
/// analog filter; returns digital `(b, a)` normalised so that `a[0] = 1`.
fn bilinear3(b: [f64; 4], a: [f64; 4], c: f64) -> ([f64; 4], [f64; 4]) {
    // (1 - z^-1)^k (1 + z^-1)^(3 - k), coefficients in powers of z^-1.
    const E: [[f64; 4]; 4] = [
        [1.0, 3.0, 3.0, 1.0],
        [1.0, 1.0, -1.0, -1.0],
        [1.0, -1.0, -1.0, 1.0],
        [1.0, -3.0, 3.0, -1.0],
    ];
    let mut bd = [0.0; 4];
    let mut ad = [0.0; 4];
    let mut ck = 1.0;
    for k in 0..4 {
        for i in 0..4 {
            bd[i] += b[k] * ck * E[k][i];
            ad[i] += a[k] * ck * E[k][i];
        }
        ck *= c;
    }
    let inv = 1.0 / ad[0];
    for i in 0..4 {
        bd[i] *= inv;
        ad[i] *= inv;
    }
    (bd, ad)
}

fn digital(v: &ToneStackValues, sr: f64, knobs: [f32; 3]) -> ([f64; 4], [f64; 4]) {
    let (t, l, m) = positions(knobs[0], knobs[1], knobs[2]);
    let (b, a) = v.analog(t, l, m);
    bilinear3(b, a, 2.0 * sr)
}

#[derive(Clone, Debug)]
pub struct ToneStack {
    values: ToneStackValues,
    sr: f64,
    /// Bass, mid, treble (0..10): targets and their smoothers.
    target: [f32; 3],
    knobs: [Smoother; 3],
    current: [f32; 3],
    b: [f64; 4],
    a: [f64; 4],
    z: [f64; 3],
}

impl ToneStack {
    /// Knobs start at 5.
    pub fn new(values: ToneStackValues) -> Self {
        let mut s = Self {
            values,
            sr: 48_000.0,
            target: [5.0; 3],
            knobs: [Smoother::new(SMOOTH_MS); 3],
            current: [5.0; 3],
            b: [0.0; 4],
            a: [1.0, 0.0, 0.0, 0.0],
            z: [0.0; 3],
        };
        s.prepare(48_000.0);
        s
    }

    /// Off the audio thread: snaps the knobs to their targets and clears the state.
    pub fn prepare(&mut self, sr: f32) {
        self.sr = sr as f64;
        for (k, &v) in self.knobs.iter_mut().zip(&self.target) {
            k.prepare(sr);
            k.snap(v);
        }
        self.current = self.target;
        (self.b, self.a) = digital(&self.values, self.sr, self.current);
        self.reset();
    }

    pub fn reset(&mut self) {
        self.z = [0.0; 3];
    }

    /// Knobs 0..10; ramps over 20 ms.
    pub fn set(&mut self, bass: f32, mid: f32, treble: f32) {
        self.target = [
            bass.clamp(0.0, 10.0),
            mid.clamp(0.0, 10.0),
            treble.clamp(0.0, 10.0),
        ];
        for (k, &v) in self.knobs.iter_mut().zip(&self.target) {
            k.set_target(v);
        }
    }

    #[inline]
    pub fn tick(&mut self, x: f32) -> f32 {
        let k = [
            self.knobs[0].next(),
            self.knobs[1].next(),
            self.knobs[2].next(),
        ];
        if k != self.current {
            self.current = k;
            (self.b, self.a) = digital(&self.values, self.sr, k);
        }
        let (b, a, z) = (&self.b, &self.a, &mut self.z);
        let x = x as f64 + ANTI_DENORMAL;
        let y = b[0] * x + z[0];
        z[0] = b[1] * x - a[1] * y + z[1];
        z[1] = b[2] * x - a[2] * y + z[2];
        z[2] = b[3] * x - a[3] * y;
        if y.abs() < 1e-18 { 0.0 } else { y as f32 }
    }

    /// Magnitude response in dB at `hz` of the digital filter at rate `sr`,
    /// for the knob targets last given to `set` (not the smoothed values).
    pub fn response_db(&self, sr: f32, hz: f32) -> f32 {
        let (b, a) = digital(&self.values, sr as f64, self.target);
        let w = 2.0 * std::f64::consts::PI * hz as f64 / sr as f64;
        let eval = |c: &[f64; 4]| {
            let (mut re, mut im) = (0.0, 0.0);
            for (k, &ck) in c.iter().enumerate() {
                let (s, co) = (k as f64 * w).sin_cos();
                re += ck * co;
                im -= ck * s;
            }
            re * re + im * im
        };
        (10.0 * (eval(&b) / eval(&a)).max(1e-30).log10()) as f32
    }
}

impl Default for ToneStack {
    fn default() -> Self {
        Self::new(ToneStackValues::AMERICAN)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Copy, Debug)]
    struct C(f64, f64);
    impl std::ops::Add for C {
        type Output = C;
        fn add(self, o: C) -> C {
            C(self.0 + o.0, self.1 + o.1)
        }
    }
    impl std::ops::Sub for C {
        type Output = C;
        fn sub(self, o: C) -> C {
            C(self.0 - o.0, self.1 - o.1)
        }
    }
    impl std::ops::Mul for C {
        type Output = C;
        fn mul(self, o: C) -> C {
            C(self.0 * o.0 - self.1 * o.1, self.0 * o.1 + self.1 * o.0)
        }
    }
    impl std::ops::Div for C {
        type Output = C;
        fn div(self, o: C) -> C {
            let d = o.0 * o.0 + o.1 * o.1;
            C(
                (self.0 * o.0 + self.1 * o.1) / d,
                (self.1 * o.0 - self.0 * o.1) / d,
            )
        }
    }

    /// Output voltage of the network for 1 V in, by direct nodal analysis.
    #[allow(clippy::needless_range_loop)] // row operations index two rows of `y`
    fn nodal(v: &ToneStackValues, t: f64, l: f64, m: f64, hz: f64) -> C {
        const T: usize = 0;
        const O: usize = 1;
        const B: usize = 2;
        const M: usize = 3;
        const X: usize = 4;
        let s = C(0.0, 2.0 * std::f64::consts::PI * hz);
        let mut y = [[C(0.0, 0.0); 5]; 5];
        let mut i = [C(0.0, 0.0); 5];
        let mut between = |p: usize, q: usize, g: C| {
            y[p][p] = y[p][p] + g;
            y[q][q] = y[q][q] + g;
            y[p][q] = y[p][q] - g;
            y[q][p] = y[q][p] - g;
        };
        between(T, O, C(1.0 / ((1.0 - t) * v.r1), 0.0));
        between(O, B, C(1.0 / (t * v.r1), 0.0));
        between(B, M, C(1.0 / (l * v.r2), 0.0));
        between(X, B, s * C(v.c2, 0.0));
        between(X, M, s * C(v.c3, 0.0));
        // To ground or to the 1 V input.
        let g_c1 = s * C(v.c1, 0.0);
        y[T][T] = y[T][T] + g_c1;
        i[T] = g_c1;
        y[M][M] = y[M][M] + C(1.0 / (m * v.r3), 0.0);
        let g_r4 = C(1.0 / v.r4, 0.0);
        y[X][X] = y[X][X] + g_r4;
        i[X] = g_r4;
        // Gaussian elimination with partial pivoting.
        for col in 0..5 {
            let p = (col..5)
                .max_by(|&a, &b| {
                    let na = y[a][col].0.hypot(y[a][col].1);
                    let nb = y[b][col].0.hypot(y[b][col].1);
                    na.total_cmp(&nb)
                })
                .unwrap();
            y.swap(col, p);
            i.swap(col, p);
            for r in col + 1..5 {
                let f = y[r][col] / y[col][col];
                for c in col..5 {
                    y[r][c] = y[r][c] - f * y[col][c];
                }
                i[r] = i[r] - f * i[col];
            }
        }
        let mut x = [C(0.0, 0.0); 5];
        for r in (0..5).rev() {
            let mut acc = i[r];
            for c in r + 1..5 {
                acc = acc - y[r][c] * x[c];
            }
            x[r] = acc / y[r][r];
        }
        x[O]
    }

    fn analog_at(v: &ToneStackValues, t: f64, l: f64, m: f64, hz: f64) -> C {
        let (b, a) = v.analog(t, l, m);
        let s = C(0.0, 2.0 * std::f64::consts::PI * hz);
        let poly = |c: [f64; 4]| {
            let mut acc = C(0.0, 0.0);
            for &ck in c.iter().rev() {
                acc = acc * s + C(ck, 0.0);
            }
            acc
        };
        poly(b) / poly(a)
    }

    #[test]
    fn closed_form_matches_nodal_analysis() {
        let other = ToneStackValues {
            r1: 220e3,
            r2: 500e3,
            r3: 10e3,
            r4: 56e3,
            c1: 470e-12,
            c2: 22e-9,
            c3: 47e-9,
        };
        for v in [ToneStackValues::AMERICAN, other] {
            for (t, l, m) in [
                (0.5, 0.5, 0.5),
                (0.1, 0.9, 0.3),
                (0.95, 0.02, 0.8),
                (0.3, 0.3, 0.05),
            ] {
                for hz in [10.0, 63.0, 250.0, 1000.0, 4000.0, 16000.0] {
                    let n = nodal(&v, t, l, m, hz);
                    let h = analog_at(&v, t, l, m, hz);
                    let err = (n - h).0.hypot((n - h).1) / n.0.hypot(n.1);
                    assert!(err < 1e-9, "{t}/{l}/{m} {hz} Hz: {n:?} vs {h:?}");
                }
            }
        }
    }

    #[test]
    fn bilinear_matches_analog_at_low_frequency() {
        let v = ToneStackValues::AMERICAN;
        let sr = 48_000.0;
        let (b, a) = v.analog(0.5, 0.2, 0.5);
        let (bd, ad) = bilinear3(b, a, 2.0 * sr);
        let hz = 100.0;
        let w = 2.0 * std::f64::consts::PI * hz / sr;
        let eval = |c: [f64; 4]| {
            let mut acc = C(0.0, 0.0);
            for (k, &ck) in c.iter().enumerate() {
                let (s, co) = (k as f64 * w).sin_cos();
                acc = acc + C(ck * co, -ck * s);
            }
            acc
        };
        let hd = eval(bd) / eval(ad);
        let ha = analog_at(&v, 0.5, 0.2, 0.5, hz);
        let err = (hd - ha).0.hypot((hd - ha).1) / ha.0.hypot(ha.1);
        assert!(err < 1e-3, "{hd:?} vs {ha:?}");
    }
}
