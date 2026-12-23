//! Needle ballistics: a damped spring solved exactly over each frame, so the
//! needle moves the same at any frame rate; and the VU scale.

/// A meter needle: position (0..1 of its travel) and speed (per second),
/// pulled toward a target by a damped spring of natural frequency `wn`
/// (rad/s) and damping ratio `zeta` (at most 1).
#[derive(Debug, Clone, PartialEq)]
pub struct Needle {
    pos: f32,
    vel: f32,
    wn: f32,
    zeta: f32,
}

impl Needle {
    /// A VU needle: ωn = 16.7 rad/s, ζ = 0.8 (1.5 % overshoot, 99 % in
    /// about 0.23 s).
    pub fn vu() -> Self {
        Self::new(16.7, 0.8)
    }

    /// The tuner's needle: ωn = 8 rad/s, critically damped (no overshoot).
    pub fn tuner() -> Self {
        Self::new(8.0, 1.0)
    }

    fn new(wn: f32, zeta: f32) -> Self {
        debug_assert!(wn > 0.0 && (0.0..=1.0).contains(&zeta));
        Self {
            pos: 0.0,
            vel: 0.0,
            wn,
            zeta,
        }
    }

    pub fn pos(&self) -> f32 {
        self.pos
    }

    /// Moves the needle `dt` seconds toward `target`, held constant over the
    /// step: the spring's analytic solution, not a numerical integration.
    /// A non-positive or non-finite `dt`, or a non-finite target, does
    /// nothing.
    pub fn step(&mut self, target: f32, dt: f32) {
        if !(dt > 0.0 && dt.is_finite() && target.is_finite()) {
            return;
        }
        let (wn, zeta, t) = (f64::from(self.wn), f64::from(self.zeta), f64::from(dt));
        // e = pos − target obeys e'' + 2ζωn e' + ωn² e = 0.
        let e0 = f64::from(self.pos) - f64::from(target);
        let v0 = f64::from(self.vel);
        let decay = (-zeta * wn * t).exp();
        let (e, v) = if zeta < 1.0 - 1e-6 {
            let wd = wn * (1.0 - zeta * zeta).sqrt();
            let b = (v0 + zeta * wn * e0) / wd;
            let (sin, cos) = (wd * t).sin_cos();
            let e = decay * (e0 * cos + b * sin);
            let v = decay * (v0 * cos - (wn * wn * e0 + zeta * wn * v0) / wd * sin);
            (e, v)
        } else {
            let b = v0 + wn * e0;
            (decay * (e0 + b * t), decay * (v0 - wn * b * t))
        };
        self.pos = (f64::from(target) + e) as f32;
        self.vel = v as f32;
    }

    /// Puts the needle on `target` at rest (reduced motion).
    pub fn jump(&mut self, target: f32) {
        if target.is_finite() {
            self.pos = target;
            self.vel = 0.0;
        }
    }
}

/// Lower and upper stops of a needle, as a position.
pub const VU_STOPS: (f32, f32) = (-0.02, 1.04);

/// Position of 0 VU on the scale: the red arc starts at 26° of a −48°…+48°
/// sweep, 74/96 of the way.
pub const VU_ZERO: f32 = 74.0 / 96.0;

/// Needle position (0..1) for a level in VU (dB relative to 0 VU): −20 → 0,
/// 0 → 74/96, +3 → 1, linear in between and beyond, held by the stops at
/// −0.02 and 1.04. No level (NaN, −∞) rests on the lower stop.
pub fn vu_position(db_rel_0vu: f32) -> f32 {
    if db_rel_0vu.is_nan() {
        return VU_STOPS.0;
    }
    let pos = if db_rel_0vu < 0.0 {
        (db_rel_0vu + 20.0) / 20.0 * VU_ZERO
    } else {
        VU_ZERO + db_rel_0vu / 3.0 * (1.0 - VU_ZERO)
    };
    pos.clamp(VU_STOPS.0, VU_STOPS.1)
}
