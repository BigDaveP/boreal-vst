//! CLAMP: a noise gate that also works while the player plays.
//!
//! It listens to the clean guitar and acts in two places, as a hardware gate
//! does when it is wired around an amplifier:
//!
//! ```text
//! guitar -+-> [pre: soft expander] -> EMBER, FORGE, cabinet -> [post: expander, closing low-pass] ->
//!         |            ^                                                ^
//!         +-> listen --+------------ delay(path latency) --------------+
//! ```
//!
//! `over` is the string's level minus THRESH, in dB. From 6 dB up, both
//! stages return exactly their input. As the string dies they turn the sound
//! down little by little, and the low-pass closes on what is left of the
//! highs: the hiss. No lookahead: no latency.

use crate::util::{Smoother, db_to_gain};

/// The listener: the guitar's RMS over this time, about the half period of a
/// low E (82 Hz)...
const RMS_MS: f32 = 6.0;
/// ...or its power over this much shorter time when that is `JUMP` times the
/// level (10 dB): the attack of a note after a rest...
const QUICK_MS: f32 = 0.25;
const JUMP: f32 = 10.0;
/// ...and the highest value over this time: the gain follows neither the wave
/// of a bass note nor the beats of a low power chord. Then the level falls by
/// 60 dB in `decay_ms`.
const HOLD_MS: f32 = 32.0;
/// Under THRESH the level only turns back up for a rise larger than this, and
/// stays this much behind it: the hiss's own ups and downs do not move the
/// gain.
const PLAY_DB: f32 = 2.0;
/// After a reset the gate stays open for this time, the time to hear a note
/// that is already there, then closes at once whatever DECAY says.
const START_MS: f32 = 10.0;
/// The level of silence, as a power (-140 dB).
const SILENCE: f32 = 1e-14;
/// Largest square taken in: one absurd sample must not make the level
/// infinite.
const MAX_SQUARE: f32 = 1e30;

/// From this level above THRESH up, `pre` and `post` return exactly their
/// input.
const OPEN_DB: f32 = 6.0;
/// `pre`: gain change per dB under THRESH, and its floor.
const PRE_SLOPE: f32 = 0.5;
const PRE_FLOOR_DB: f32 = -40.0;
/// `post`: the same, plus a steeper slope from a little under THRESH down.
const POST_SLOPE: f32 = 0.5;
const POST_STEEP_DB: f32 = -6.0;
const POST_STEEP_SLOPE: f32 = 3.0;
const POST_FLOOR_DB: f32 = -80.0;
/// `post`'s low-pass (two one-poles): its cutoff is the lowest one at THRESH
/// and doubles every `LP_OCTAVE_DB`.
const LP_HZ: (f32, f32) = (1_800.0, 16_000.0);
const LP_OCTAVE_DB: f32 = 4.0;
/// The low-pass fades out between these two levels.
const LP_FADE_DB: (f32, f32) = (3.0, OPEN_DB);

/// The gains open and close with these time constants.
const OPEN_MS: f32 = 0.2;
const CLOSE_MS: f32 = 5.0;
/// Closer than this (-100 dB), a gain lands on its target.
const SNAP: f32 = 1e-5;
/// Fade of the pedal's on/off.
const FADE_MS: f32 = 5.0;
/// Ramp of THRESH.
const SMOOTH_MS: f32 = 20.0;
/// The level and the gains' targets are worked out about this many times per
/// second, whatever the host's block size; the gains move at every sample.
const CONTROL_HZ: f32 = 6_000.0;
/// Fed to the low-pass so its states never decay into denormals.
const ANTI_DENORMAL: f32 = 1e-20;

#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ClampSettings {
    /// Threshold, -90..-20 dB: how far a string may die before it is held back.
    pub thresh_db: f32,
    /// Closing time (60 dB fall of the level heard), 5..500 ms.
    pub decay_ms: f32,
}

impl Default for ClampSettings {
    fn default() -> Self {
        Self {
            thresh_db: -60.0,
            decay_ms: 60.0,
        }
    }
}

/// Share of the way a one-pole of `ms` covers in one step at `rate`.
fn step_coef(ms: f32, rate: f32) -> f32 {
    1.0 - (-1.0 / (ms * 0.001 * rate)).exp()
}

/// `ms` in control steps, at least one.
fn steps(ms: f32, control_rate: f32) -> usize {
    (ms * 0.001 * control_rate).round().max(1.0) as usize
}

fn pre_gain(over: f32) -> f32 {
    db_to_gain((PRE_SLOPE * over).clamp(PRE_FLOOR_DB, 0.0))
}

fn post_gain(over: f32) -> f32 {
    let db = POST_SLOPE * over.min(0.0) + POST_STEEP_SLOPE * (over - POST_STEEP_DB).min(0.0);
    db_to_gain(db.max(POST_FLOOR_DB))
}

fn lowpass_hz(over: f32) -> f32 {
    let hz = LP_HZ.0 * (over / LP_OCTAVE_DB).exp2();
    hz.clamp(LP_HZ.0, LP_HZ.1)
}

/// Share of the unfiltered sound in `post`.
fn dry_share(over: f32) -> f32 {
    ((over - LP_FADE_DB.0) / (LP_FADE_DB.1 - LP_FADE_DB.0)).clamp(0.0, 1.0)
}

/// The string's level.
struct Listener {
    /// Factor of the level's fall per control step.
    release: f32,
    /// THRESH, moved at the control rate.
    thresh: Smoother,
    /// Sum of the squares since the last control step.
    sum: f32,
    /// The guitar's power in the last control steps, `RMS_MS` long.
    powers: Vec<f32>,
    power_pos: usize,
    /// Control steps in `QUICK_MS`.
    quick: usize,
    /// Their mean in the last control steps, `HOLD_MS` long.
    means: Vec<f32>,
    mean_pos: usize,
    /// The level, as a power, before `PLAY_DB`; then, in dB, after it.
    level: f32,
    level_db: f32,
    /// Control steps left of `START_MS`.
    starting: usize,
}

impl Listener {
    fn new() -> Self {
        Self {
            release: 0.0,
            thresh: Smoother::new(SMOOTH_MS),
            sum: 0.0,
            powers: Vec::new(),
            power_pos: 0,
            quick: 1,
            means: Vec::new(),
            mean_pos: 0,
            level: 0.0,
            level_db: 0.0,
            starting: 0,
        }
    }

    fn prepare(&mut self, control_rate: f32) {
        self.powers = vec![0.0; steps(RMS_MS, control_rate)];
        self.quick = steps(QUICK_MS, control_rate);
        self.means = vec![0.0; steps(HOLD_MS, control_rate)];
        self.thresh.prepare(control_rate);
    }

    fn set(&mut self, s: &ClampSettings, control_rate: f32) {
        self.thresh.set_target(s.thresh_db);
        let steps = (s.decay_ms.max(0.1) * 0.001 * control_rate).max(1.0);
        self.release = 10f32.powf(-6.0 / steps); // 60 dB, as a power
    }

    #[inline]
    fn hear(&mut self, x: f32) {
        self.sum += (x * x).min(MAX_SQUARE);
    }

    /// One control step, `every` samples after the last: the string's level
    /// above THRESH, in dB.
    fn over(&mut self, every: usize) -> f32 {
        self.powers[self.power_pos] = self.sum / every as f32;
        self.power_pos = (self.power_pos + 1) % self.powers.len();
        self.sum = 0.0;
        // Added up afresh each time: no rounding error piles up.
        let n = self.powers.len();
        let mean = self.powers.iter().sum::<f32>() / n as f32;
        let quick = (1..=self.quick)
            .map(|k| self.powers[(self.power_pos + n - k) % n])
            .sum::<f32>()
            / self.quick as f32;
        let attack = quick > self.level * JUMP;
        self.means[self.mean_pos] = if attack { quick.max(mean) } else { mean };
        self.mean_pos = (self.mean_pos + 1) % self.means.len();
        let highest = self.means.iter().copied().fold(SILENCE, f32::max);
        self.level = highest.max(self.level * self.release);

        let now = 10.0 * self.level.log10();
        let thresh = self.thresh.next();
        let play = (thresh - now).clamp(0.0, PLAY_DB);
        self.level_db = self.level_db.clamp(now - play, now);
        let over = self.level_db - thresh;
        if self.starting > 0 {
            self.starting -= 1;
            return over.max(OPEN_DB);
        }
        over
    }

    /// Starts open: a note played at once is left alone from its first
    /// sample.
    fn reset(&mut self, thresh_db: f32, control_rate: f32) {
        self.thresh.snap(thresh_db);
        self.sum = 0.0;
        self.powers.fill(0.0);
        self.power_pos = 0;
        self.means.fill(0.0);
        self.mean_pos = 0;
        self.level = SILENCE;
        self.level_db = 10.0 * SILENCE.log10();
        self.starting = steps(START_MS, control_rate);
    }
}

/// A value between 0 (closed) and 1 (open) that follows its target: fast up,
/// slowly down, and exactly on it in the end.
#[derive(Clone, Copy, Default)]
struct Glide {
    now: f32,
    target: f32,
}

impl Glide {
    fn snap(&mut self, v: f32) {
        self.now = v;
        self.target = v;
    }

    #[inline]
    fn next(&mut self, open: f32, close: f32) -> f32 {
        let d = self.target - self.now;
        if d.abs() <= SNAP {
            self.now = self.target;
        } else {
            self.now += d * if d > 0.0 { open } else { close };
        }
        self.now
    }
}

/// `v` with the pedal on by `on` (0..1); off, exactly 1.
#[inline]
fn engaged(v: f32, on: f32) -> f32 {
    1.0 + on * (v - 1.0)
}

pub struct Clamp {
    sr: f32,
    on: bool,
    settings: ClampSettings,
    listener: Listener,
    /// Samples per control step.
    every: usize,
    /// Samples before the next control step in `pre`, and before the oldest
    /// level in `heard` is due in `post`.
    pre_wait: usize,
    post_wait: usize,
    /// The levels `pre` heard that `post` has not reached yet (a ring).
    heard: Vec<f32>,
    write: usize,
    read: usize,
    path_latency: usize,
    /// How much each stage is on, 0..1.
    pre_on: Smoother,
    post_on: Smoother,
    open: f32,
    close: f32,
    pre_gain: Glide,
    post_gain: Glide,
    /// `pre`'s gain at each sample of the block, from `listen` to `apply`.
    gains: Vec<f32>,
    /// Share of the unfiltered sound, then the low-pass: coefficient, state.
    dry: Glide,
    lp_coef: Glide,
    lp: [f32; 2],
}

impl Clamp {
    pub fn new() -> Self {
        let mut c = Self {
            sr: 48_000.0,
            on: false,
            settings: ClampSettings::default(),
            listener: Listener::new(),
            every: 1,
            pre_wait: 0,
            post_wait: 0,
            heard: Vec::new(),
            write: 0,
            read: 0,
            path_latency: 0,
            pre_on: Smoother::new(FADE_MS),
            post_on: Smoother::new(FADE_MS),
            open: 0.0,
            close: 0.0,
            pre_gain: Glide::default(),
            post_gain: Glide::default(),
            gains: Vec::new(),
            dry: Glide::default(),
            lp_coef: Glide::default(),
            lp: [0.0; 2],
        };
        c.prepare(48_000.0, 0, 0);
        c
    }

    /// Off the audio thread: allocates. `path_latency`: samples between `pre`
    /// and `post` (EMBER, FORGE and the cabinet).
    pub fn prepare(&mut self, sample_rate: f32, max_block: usize, path_latency: usize) {
        self.sr = sample_rate;
        self.every = (sample_rate / CONTROL_HZ).round().max(1.0) as usize;
        self.path_latency = path_latency;
        // `pre` gets ahead of `post` by a block and the path at most.
        self.heard = vec![0.0; (max_block + path_latency) / self.every + 2];
        self.gains = vec![1.0; max_block];
        self.listener.prepare(self.control_rate());
        self.open = step_coef(OPEN_MS, sample_rate);
        self.close = step_coef(CLOSE_MS, sample_rate);
        self.pre_on.prepare(sample_rate);
        self.post_on.prepare(sample_rate);
        let (on, s) = (self.on, self.settings);
        self.set(on, &s);
        self.reset();
    }

    /// Clears the state; the settings jump to their targets.
    pub fn reset(&mut self) {
        self.listener
            .reset(self.settings.thresh_db, self.control_rate());
        let on = if self.on { 1.0 } else { 0.0 };
        self.pre_on.snap(on);
        self.post_on.snap(on);
        self.heard.fill(0.0);
        self.write = 0;
        self.read = 0;
        self.pre_wait = 0;
        self.post_wait = self.path_latency;
        self.lp = [0.0; 2];
        // Open, as the listener starts.
        self.pre_gain.snap(1.0);
        self.post_gain.snap(1.0);
        self.dry.snap(1.0);
        self.lp_coef.snap(self.lowpass_coef(OPEN_DB));
    }

    /// Once per block. Switching on or off fades over 5 ms, THRESH ramps
    /// over 20 ms.
    pub fn set(&mut self, on: bool, s: &ClampSettings) {
        self.on = on;
        self.settings = *s;
        let mix = if on { 1.0 } else { 0.0 };
        self.pre_on.set_target(mix);
        self.post_on.set_target(mix);
        self.listener.set(s, self.control_rate());
    }

    /// Listens to the clean guitar in `x`, at most `max_block` samples. Runs
    /// before `apply` and `post` on every block; off, it still listens.
    pub fn listen(&mut self, x: &[f32]) {
        debug_assert!(x.len() <= self.gains.len());
        for (k, &x) in x.iter().enumerate() {
            self.listener.hear(x);
            if self.pre_wait == 0 {
                self.pre_wait = self.every;
                let over = self.listener.over(self.every);
                self.heard[self.write] = over;
                self.write = (self.write + 1) % self.heard.len();
                self.pre_gain.target = pre_gain(over);
            }
            self.pre_wait -= 1;
            let g = self.pre_gain.next(self.open, self.close);
            if let Some(gain) = self.gains.get_mut(k) {
                *gain = engaged(g, self.pre_on.next());
            }
        }
    }

    /// The first stage, wherever the pedal is on the board: expands the same
    /// block in place.
    pub fn apply(&self, buf: &mut [f32]) {
        for (x, g) in buf.iter_mut().zip(&self.gains) {
            *x *= g;
        }
    }

    /// `listen` and `apply`, for a pedal that comes first.
    pub fn pre(&mut self, buf: &mut [f32]) {
        self.listen(buf);
        self.apply(buf);
    }

    /// The amplified sound of the same block: closing low-pass, then expander.
    pub fn post(&mut self, buf: &mut [f32]) {
        for x in buf.iter_mut() {
            if self.post_wait == 0 {
                self.post_wait = self.every;
                let over = self.heard[self.read];
                self.read = (self.read + 1) % self.heard.len();
                self.post_gain.target = post_gain(over);
                self.dry.target = dry_share(over);
                self.lp_coef.target = self.lowpass_coef(over);
            }
            self.post_wait -= 1;
            let on = self.post_on.next();
            let gain = self.post_gain.next(self.open, self.close);
            let dry = self.dry.next(self.open, self.close);
            let k = self.lp_coef.next(self.open, self.close);
            // The low-pass always runs, so its sound is there to fade in.
            let [a, b] = &mut self.lp;
            *a += k * (*x + ANTI_DENORMAL - *a);
            *b += k * (*a - *b);
            let dry = engaged(dry, on);
            if dry < 1.0 {
                *x = *b + dry * (*x - *b);
            }
            *x *= engaged(gain, on);
        }
    }

    #[cfg(test)]
    pub(crate) fn path_latency(&self) -> usize {
        self.path_latency
    }

    fn control_rate(&self) -> f32 {
        self.sr / self.every as f32
    }

    fn lowpass_coef(&self, over: f32) -> f32 {
        1.0 - (-2.0 * std::f32::consts::PI * lowpass_hz(over) / self.sr).exp()
    }
}

impl Default for Clamp {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::gain_to_db;

    /// The curves the author chose by ear (spec 5.3), against the string's
    /// level over THRESH. A gate that closes more fails here too.
    #[test]
    fn clamp_curves_are_the_approved_ones() {
        // over, pre dB, post dB, low-pass Hz, share left unfiltered.
        for (over, pre, post, hz, dry) in [
            (20.0, 0.0, 0.0, 16_000.0, 1.0),
            (6.0, 0.0, 0.0, 5_091.2, 1.0),
            (4.0, 0.0, 0.0, 3_600.0, 1.0 / 3.0),
            (3.0, 0.0, 0.0, 3_027.2, 0.0),
            (0.0, 0.0, 0.0, 1_800.0, 0.0),
            (-6.0, -3.0, -3.0, 1_800.0, 0.0),
            (-10.0, -5.0, -17.0, 1_800.0, 0.0),
            (-20.0, -10.0, -52.0, 1_800.0, 0.0),
        ] {
            let near = |what: &str, got: f32, want: f32, tol: f32| {
                assert!(
                    (got - want).abs() <= tol,
                    "{what} at {over} dB over THRESH: {got}, not {want}"
                );
            };
            near("pre", gain_to_db(pre_gain(over)), pre, 0.01);
            near("post", gain_to_db(post_gain(over)), post, 0.01);
            near("low-pass", lowpass_hz(over), hz, 1.0);
            near("dry share", dry_share(over), dry, 1e-4);
        }
    }
}
