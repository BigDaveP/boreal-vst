//! The signal chain (spec §5.1), mono in, the same signal on both outputs:
//!
//! ```text
//! input -> calibration -+-> [before] -> amp -> cabinet -> CLAMP post -> [after] -> trim, volume -> L, R
//!                       +-> CLAMP listens ----------------------^
//!                       +-> tuner (always listens; mutes the output while on)
//! ```
//!
//! With `fx_loop` and a pedal in `[after]`, those are in the amp's effects
//! loop instead, and the rest is there twice, for a stereo sound:
//!
//! ```text
//! [before] -> preamp -> CLAMP post -> [after] -+-> power amp -> cabinet -> trim, volume -> L
//!                                              +-> power amp -> cabinet -> trim, volume -> R
//! ```
//!
//! The loop leaves the amp's oversampling and comes back, which takes a few
//! samples more; the other path waits for as many, so that the latency never
//! changes.
//!
//! `[before]` and `[after]` are the pedals, in the order of the board
//! ([`BoardOrder`], rule R50): mono before the amp, stereo after the cabinet.
//! By default, CLAMP's first stage then EMBER, and nothing after. A new order
//! is taken in a short silence: 8 ms down, 8 ms for the amp and the cabinet to
//! settle, 8 ms up.
//!
//! CLAMP listens to the clean guitar wherever it is on the board, and acts
//! twice: at its place, and on the amplified sound, where the amplified noise
//! is. That second stage comes before the pedals of `[after]`, so it never
//! cuts their tails; it is all that CLAMP does when it is put there itself.
//! CLAMP switches itself on and off. Off the board, it is off.
//!
//! EMBER's on/off crossfades over 5 ms between its output and its dry
//! input. Bypassed, it keeps running, so switching it back on fades in a
//! processor that already has the input's history, and its dry path is
//! delayed by its own latency: `latency()` never changes with the
//! switches, only with the sample rate.
//!
//! Pedals from outside ([`crate::guest`]) take seats, `Pedal::Guest`: built
//! elsewhere, they come in by the chain's [`Door`] while it plays. They are
//! the one thing that changes `latency()`: one that saturates adds a few
//! samples, which the host hears of the next time it prepares the plugin.
//!
//! The tuner analyses every block, on or off (rule R45). Turning it on mutes
//! the output with a 5 ms fade, unless `tuner_thru` lets the sound through
//! (the tuner pedal's BYPASS output, rule R42).
//!
//! Two RMS meters feed the VU needles: the input after calibration, and the
//! left output after the volume and the tuner mute.

use crate::Mono;
use crate::amp::{
    AmpModel, AmpRack, ForgeSettings, RampartSettings, RegentSettings, SovereignSettings,
};
use crate::board::{BoardOrder, Pedal};
use crate::cab::{Cab, CabSettings};
use crate::calibration::{REFERENCE_PEAK_DBFS, calibration_gain};
use crate::clamp::{Clamp, ClampSettings};
use crate::ember::{Ember, EmberSettings};
use crate::guest::{Door, GUESTS, GuestSettings, Guests};
use crate::meter::RmsMeter;
use crate::modulation::{
    Chorus, ChorusSettings, Flanger, FlangerSettings, Phaser, PhaserSettings, Stereo,
};
use crate::tuner::{Reading, Tuner};
use crate::util::{Smoother, db_to_gain};
use std::sync::Arc;

/// Output volume range, dB.
pub const OUT_RANGE_DB: (f32, f32) = (-60.0, 12.0);
/// Ramp of the calibration and volume gains (the house parameter ramp).
const SMOOTH_MS: f32 = 20.0;
/// Pedal bypass and tuner mute fades.
const FADE_MS: f32 = 5.0;
/// Each of the three steps of a change of order.
const REORDER_MS: f32 = 8.0;
/// Fixed output trim, applied with the volume (gain staging, ruling R19).
/// The DI notes at the -12 dBFS reference peak came out of the default
/// chain (FORGE channel 3, cabinet on, which adds about 8 dB at 1 kHz) at
/// -4.1 to +0.2 dBFS peak without it: clipping. With it, -10.1 to -5.8.
pub const OUTPUT_TRIM_DB: f32 = -6.0;

#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ChainSettings {
    /// Input calibration: the sound card's level for a hard pick, dBFS
    /// (-40..0; brought to the -12 dBFS reference).
    pub cal_dbfs: f32,
    pub tuner_on: bool,
    /// While the tuner is on, the output is heard instead of muted. Absent
    /// from older settings files: `false`.
    #[cfg_attr(feature = "serde", serde(default))]
    pub tuner_thru: bool,
    pub clamp_on: bool,
    pub clamp: ClampSettings,
    pub ember_on: bool,
    pub ember: EmberSettings,
    /// Which amp plays. Absent from older settings files, like the
    /// knobs of the amps that came after it: FORGE.
    #[cfg_attr(feature = "serde", serde(default))]
    pub model: AmpModel,
    pub forge: ForgeSettings,
    #[cfg_attr(feature = "serde", serde(default))]
    pub rampart: RampartSettings,
    #[cfg_attr(feature = "serde", serde(default))]
    pub regent: RegentSettings,
    #[cfg_attr(feature = "serde", serde(default))]
    pub sovereign: SovereignSettings,
    pub cab: CabSettings,
    /// The pedals after the amp are in its effects loop; if not, they are on
    /// the microphone's cable. Absent from older settings files: `false`.
    #[cfg_attr(feature = "serde", serde(default))]
    pub fx_loop: bool,
    /// Output volume, -60..+12 dB.
    pub out_db: f32,
    /// The pedals' order. Absent from older settings files, like the rest
    /// below: the default.
    #[cfg_attr(feature = "serde", serde(default))]
    pub board: BoardOrder,
    #[cfg_attr(feature = "serde", serde(default))]
    pub chorus_on: bool,
    #[cfg_attr(feature = "serde", serde(default))]
    pub chorus: ChorusSettings,
    #[cfg_attr(feature = "serde", serde(default))]
    pub phaser_on: bool,
    #[cfg_attr(feature = "serde", serde(default))]
    pub phaser: PhaserSettings,
    #[cfg_attr(feature = "serde", serde(default))]
    pub flanger_on: bool,
    #[cfg_attr(feature = "serde", serde(default))]
    pub flanger: FlangerSettings,
    /// The pedals from outside, by seat.
    #[cfg_attr(feature = "serde", serde(default))]
    pub guests: [GuestSettings; GUESTS],
}

impl Default for ChainSettings {
    fn default() -> Self {
        Self {
            cal_dbfs: REFERENCE_PEAK_DBFS,
            tuner_on: false,
            tuner_thru: false,
            clamp_on: false,
            clamp: ClampSettings::default(),
            ember_on: false,
            ember: EmberSettings::default(),
            model: AmpModel::default(),
            forge: ForgeSettings::default(),
            rampart: RampartSettings::default(),
            regent: RegentSettings::default(),
            sovereign: SovereignSettings::default(),
            cab: CabSettings::default(),
            fx_loop: true,
            out_db: 0.0,
            board: BoardOrder::default(),
            // Off the board: on as soon as they are put there.
            chorus_on: true,
            chorus: ChorusSettings::default(),
            phaser_on: true,
            phaser: PhaserSettings::default(),
            flanger_on: true,
            flanger: FlangerSettings::default(),
            guests: [GuestSettings::default(); GUESTS],
        }
    }
}

/// Fixed delay, in place; length 0 passes through.
struct Delay {
    line: Vec<f32>,
    pos: usize,
}

impl Delay {
    fn new(len: usize) -> Self {
        Self {
            line: vec![0.0; len],
            pos: 0,
        }
    }

    fn reset(&mut self) {
        self.line.fill(0.0);
        self.pos = 0;
    }

    fn process(&mut self, buf: &mut [f32]) {
        let len = self.line.len();
        if len == 0 {
            return;
        }
        for x in buf.iter_mut() {
            *x = std::mem::replace(&mut self.line[self.pos], *x);
            self.pos += 1;
            if self.pos == len {
                self.pos = 0;
            }
        }
    }
}

/// A pedal's on/off: a 5 ms crossfade with its dry input, the dry input
/// delayed by the pedal's latency.
struct Bypass {
    mix: Smoother,
    dry_delay: Delay,
}

impl Bypass {
    fn new() -> Self {
        Self {
            mix: Smoother::new(FADE_MS),
            dry_delay: Delay::new(0),
        }
    }

    fn target(on: bool) -> f32 {
        if on { 1.0 } else { 0.0 }
    }

    fn prepare(&mut self, sample_rate: f32, latency: usize, on: bool) {
        self.mix.prepare(sample_rate);
        self.mix.snap(Self::target(on));
        self.dry_delay = Delay::new(latency);
    }

    fn set(&mut self, on: bool) {
        self.mix.set_target(Self::target(on));
    }

    /// Runs `pedal` over `buf` and mixes it with the delayed dry signal
    /// (`dry` is scratch space as long as `buf`).
    fn process(&mut self, pedal: &mut impl Mono, buf: &mut [f32], dry: &mut [f32]) {
        dry.copy_from_slice(buf);
        pedal.process(buf);
        self.dry_delay.process(dry);
        for (y, &x) in buf.iter_mut().zip(dry.iter()) {
            let m = self.mix.next();
            // m = 0 gives exactly the dry signal, m = 1 exactly the pedal.
            *y = x + m * (*y - x);
        }
    }
}

/// EMBER, one per side: the right one runs only after the cabinet.
struct EmberPair {
    pedals: [Ember; 2],
    bypass: [Bypass; 2],
}

impl EmberPair {
    fn new() -> Self {
        Self {
            pedals: [Ember::new(), Ember::new()],
            bypass: [Bypass::new(), Bypass::new()],
        }
    }

    fn set(&mut self, on: bool, s: &EmberSettings) {
        self.pedals.iter_mut().for_each(|p| p.set(s));
        self.bypass.iter_mut().for_each(|b| b.set(on));
    }

    fn prepare(&mut self, sr: f32, max_block: usize, on: bool) {
        for (p, b) in self.pedals.iter_mut().zip(&mut self.bypass) {
            p.prepare(sr, max_block);
            b.prepare(sr, p.latency(), on);
        }
    }

    fn reset(&mut self, on: bool) {
        for (p, b) in self.pedals.iter_mut().zip(&mut self.bypass) {
            p.reset();
            b.dry_delay.reset();
            b.mix.snap(Bypass::target(on));
        }
    }

    fn process(&mut self, side: usize, buf: &mut [f32], dry: &mut [f32]) {
        self.bypass[side].process(&mut self.pedals[side], buf, dry);
    }

    fn latency(&self) -> usize {
        self.pedals[0].latency()
    }
}

/// A stereo pedal and its on/off, a 5 ms crossfade. These pedals have no
/// latency. Off, it keeps running, as the others do.
struct Switched<P> {
    pedal: P,
    mix: Smoother,
}

impl<P: Stereo> Switched<P> {
    fn new(pedal: P) -> Self {
        Self {
            pedal,
            mix: Smoother::new(FADE_MS),
        }
    }

    fn prepare(&mut self, sr: f32, on: bool) {
        self.pedal.prepare(sr);
        self.mix.prepare(sr);
        self.mix.snap(Bypass::target(on));
    }

    fn reset(&mut self, on: bool) {
        self.pedal.reset();
        self.mix.snap(Bypass::target(on));
    }

    fn tick(&mut self, l: f32, r: f32) -> (f32, f32) {
        let (wl, wr) = self.pedal.tick(l, r);
        let m = self.mix.next();
        (l + m * (wl - l), r + m * (wr - r))
    }

    /// Before the amp: the left side alone.
    fn process_mono(&mut self, buf: &mut [f32]) {
        for x in buf.iter_mut() {
            *x = self.tick(*x, *x).0;
        }
    }

    fn process(&mut self, l: &mut [f32], r: &mut [f32]) {
        for (l, r) in l.iter_mut().zip(r) {
            (*l, *r) = self.tick(*l, *r);
        }
    }
}

/// Where a change of the board's order is.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    Steady,
    Down,
    Silent,
    Up,
}

/// The way through the chain: what a [`Reorder`] changes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Route {
    board: BoardOrder,
    /// Through the effects loop. Not when it is empty: CLAMP alone does
    /// nothing there.
    looped: bool,
}

impl Route {
    fn of(s: &ChainSettings) -> Self {
        Self {
            board: s.board,
            looped: s.fx_loop && s.board.after().any(|p| p != Pedal::Clamp),
        }
    }
}

/// Takes a new order while nothing is heard.
struct Reorder {
    /// The order heard, and the one asked for last.
    now: Route,
    want: Route,
    step: Step,
    /// Samples left in the step, out of `len`.
    left: usize,
    len: usize,
}

impl Reorder {
    fn new() -> Self {
        Self {
            now: Route::default(),
            want: Route::default(),
            step: Step::Steady,
            left: 0,
            len: 1,
        }
    }

    fn prepare(&mut self, sr: f32) {
        self.len = (REORDER_MS * 0.001 * sr).round().max(1.0) as usize;
        self.settle();
    }

    /// Straight to the order asked for.
    fn settle(&mut self) {
        self.now = self.want;
        self.step = Step::Steady;
        self.left = 0;
    }

    /// Asks for an order. Tells whether it is taken at once.
    fn set(&mut self, want: Route) -> bool {
        self.want = want;
        if want == self.now {
            return false;
        }
        match self.step {
            Step::Steady => (self.step, self.left) = (Step::Down, self.len),
            // Back down from the level reached.
            Step::Up => (self.step, self.left) = (Step::Down, self.len - self.left),
            Step::Down | Step::Silent => {}
        }
        self.left == 0 && self.finish()
    }

    /// Samples of the next `n` that belong to the current step.
    fn span(&self, n: usize) -> usize {
        match self.step {
            Step::Steady => n,
            _ => n.min(self.left),
        }
    }

    /// The step's last sample is past: the next one. Tells whether the order
    /// has changed.
    fn finish(&mut self) -> bool {
        let next = |s: &mut Self, step| (s.step, s.left) = (step, s.len);
        match self.step {
            Step::Steady => false,
            Step::Up => {
                self.step = Step::Steady;
                false
            }
            Step::Silent if self.want == self.now => {
                next(self, Step::Up);
                false
            }
            Step::Down | Step::Silent => {
                let new = self.want != self.now;
                self.now = self.want;
                next(self, Step::Silent);
                new
            }
        }
    }

    /// The output's gain at the sample `k` of the span.
    fn gain(&self, k: usize) -> f32 {
        let left = (self.left - k) as f32 / self.len as f32;
        match self.step {
            Step::Steady => 1.0,
            Step::Down => left,
            Step::Silent => 0.0,
            Step::Up => 1.0 - left,
        }
    }

    /// `n` samples of the step went by. Tells whether the order has changed.
    fn advance(&mut self, n: usize) -> bool {
        if self.step == Step::Steady {
            return false;
        }
        self.left -= n;
        self.left == 0 && self.finish()
    }
}

pub struct Chain {
    max_block: usize,
    settings: ChainSettings,
    cal: Smoother,
    tuner: Tuner,
    clamp: Clamp,
    ember: EmberPair,
    chorus: Switched<Chorus>,
    phaser: Switched<Phaser>,
    flanger: Switched<Flanger>,
    guests: Guests,
    order: Reorder,
    amp: AmpRack,
    /// The path `amp` and `cab` last played, and whether they still hold
    /// something of the other one.
    looped: bool,
    settling: bool,
    /// The wait of the path without the loop.
    wait: Delay,
    /// One per side: the right one runs only after the loop.
    cab: [Cab; 2],
    volume: Smoother,
    /// 1 when the tuner is off, 0 when it mutes the output.
    mute: Smoother,
    in_meter: RmsMeter,
    out_meter: RmsMeter,
    /// Working buffer and the bypass's dry copy, `max_block` long.
    buf: Vec<f32>,
    dry: Vec<f32>,
}

fn cal_gain(cal_dbfs: f32) -> f32 {
    calibration_gain(if cal_dbfs.is_finite() {
        cal_dbfs
    } else {
        REFERENCE_PEAK_DBFS
    })
}

fn volume_gain(out_db: f32) -> f32 {
    let db = if out_db.is_finite() {
        out_db.clamp(OUT_RANGE_DB.0, OUT_RANGE_DB.1)
    } else {
        0.0
    };
    db_to_gain(db + OUTPUT_TRIM_DB)
}

/// 0 while the tuner mutes the output, else 1.
fn mute_target(s: &ChainSettings) -> f32 {
    if s.tuner_on && !s.tuner_thru {
        0.0
    } else {
        1.0
    }
}

impl Chain {
    /// With nobody at the door.
    pub fn new() -> Self {
        Self::with_door(Arc::default())
    }

    /// The pedals from outside come in by `door`.
    pub fn with_door(door: Arc<Door>) -> Self {
        let mut c = Self::build(door);
        c.prepare(48_000.0, 64);
        c
    }

    fn build(door: Arc<Door>) -> Self {
        Self {
            max_block: 0,
            settings: ChainSettings::default(),
            cal: Smoother::new(SMOOTH_MS),
            tuner: Tuner::new(48_000.0),
            clamp: Clamp::new(),
            ember: EmberPair::new(),
            chorus: Switched::new(Chorus::new()),
            phaser: Switched::new(Phaser::new()),
            flanger: Switched::new(Flanger::new()),
            guests: Guests::new(door, FADE_MS),
            order: Reorder::new(),
            amp: AmpRack::new(),
            looped: false,
            settling: false,
            wait: Delay::new(0),
            cab: [Cab::new(), Cab::new()],
            volume: Smoother::new(SMOOTH_MS),
            mute: Smoother::new(FADE_MS),
            in_meter: RmsMeter::new(),
            out_meter: RmsMeter::new(),
            buf: Vec::new(),
            dry: Vec::new(),
        }
    }

    /// Off the audio thread: allocates everything for `sr` and blocks of up
    /// to `max_block` (longer blocks are split). The current settings are
    /// applied without a ramp.
    pub fn prepare(&mut self, sr: f32, max_block: usize) {
        let max_block = max_block.max(1);
        self.max_block = max_block;
        let s = self.settings;
        self.order.set(Route::of(&s));
        self.order.prepare(sr);
        // Each processor gets the settings before `prepare`, which snaps
        // its smoothing to them: a fresh activation does not ramp.
        self.looped = self.order.now.looped;
        self.settling = false;
        self.set_pedals(&s);
        let ember_on = self.runs(Pedal::Ember, s.ember_on);
        self.ember.prepare(sr, max_block, ember_on);
        self.chorus.prepare(sr, s.chorus_on);
        self.phaser.prepare(sr, s.phaser_on);
        self.flanger.prepare(sr, s.flanger_on);
        self.guests.prepare(sr, max_block);
        self.amp
            .set(s.model, &s.forge, &s.rampart, &s.regent, &s.sovereign);
        self.amp.prepare(sr, max_block);
        self.wait = Delay::new(self.amp.loop_latency());
        for cab in &mut self.cab {
            cab.set(&s.cab);
            cab.prepare(sr, max_block);
        }
        // The path from the guitar to `post`. The cabinet reports no latency:
        // its IR peaks within 0.2 ms, and CLAMP opens that much ahead of it.
        // With EMBER after the cabinet the path is a few samples shorter:
        // CLAMP then opens that much late, which its slopes hide; so it does
        // before the loop, where the sound has not been through all of it.
        self.clamp.prepare(sr, max_block, self.latency());
        self.tuner = Tuner::new(sr);
        self.in_meter.prepare(sr);
        self.out_meter.prepare(sr);
        for (sm, v) in [
            (&mut self.cal, cal_gain(s.cal_dbfs)),
            (&mut self.volume, volume_gain(s.out_db)),
            (&mut self.mute, mute_target(&s)),
        ] {
            sm.prepare(sr);
            sm.snap(v);
        }
        self.buf = vec![0.0; max_block];
        self.dry = vec![0.0; max_block];
    }

    /// Whether a pedal switched `on` is heard: it is, if it is on the board.
    fn runs(&self, pedal: Pedal, on: bool) -> bool {
        on && self.order.now.board.holds(pedal)
    }

    fn set_pedals(&mut self, s: &ChainSettings) {
        let clamp_on = self.runs(Pedal::Clamp, s.clamp_on);
        let ember_on = self.runs(Pedal::Ember, s.ember_on);
        self.clamp.set(clamp_on, &s.clamp);
        self.ember.set(ember_on, &s.ember);
        self.chorus.pedal.set(&s.chorus);
        self.chorus.mix.set_target(Bypass::target(s.chorus_on));
        self.phaser.pedal.set(&s.phaser);
        self.phaser.mix.set_target(Bypass::target(s.phaser_on));
        self.flanger.pedal.set(&s.flanger);
        self.flanger.mix.set_target(Bypass::target(s.flanger_on));
        self.guests.set(&s.guests);
    }

    fn reset_pedals(&mut self) {
        let s = self.settings;
        let ember_on = self.runs(Pedal::Ember, s.ember_on);
        self.ember.reset(ember_on);
        self.chorus.reset(s.chorus_on);
        self.phaser.reset(s.phaser_on);
        self.flanger.reset(s.flanger_on);
        self.guests.reset();
    }

    /// The order has just changed, and nothing is heard: the pedals start
    /// afresh in their new places.
    fn reordered(&mut self) {
        let s = self.settings;
        // The other path's: what it last held is old.
        self.wait.reset();
        self.settling |= self.order.now.looped != self.looped;
        self.looped = self.order.now.looped;
        self.set_pedals(&s);
        self.reset_pedals();
    }

    /// Once per block. Knobs ramp over 20 ms, switches fade over 5 ms, a new
    /// order of the pedals takes 24 ms.
    pub fn set(&mut self, s: &ChainSettings) {
        self.settings = *s;
        self.cal.set_target(cal_gain(s.cal_dbfs));
        self.set_pedals(s);
        self.amp
            .set(s.model, &s.forge, &s.rampart, &s.regent, &s.sovereign);
        self.cab.iter_mut().for_each(|c| c.set(&s.cab));
        self.volume.set_target(volume_gain(s.out_db));
        self.mute.set_target(mute_target(s));
        if self.order.set(Route::of(s)) {
            self.reordered();
        }
    }

    /// Clears the internal state (no allocation); settings jump to their targets.
    pub fn reset(&mut self) {
        self.tuner.reset();
        self.in_meter.reset();
        self.out_meter.reset();
        self.order.settle();
        self.looped = self.order.now.looped;
        self.settling = false;
        let s = self.settings;
        self.set_pedals(&s);
        self.clamp.reset();
        self.reset_pedals();
        self.amp.reset();
        self.wait.reset();
        self.cab.iter_mut().for_each(Cab::reset);
        self.cal.snap(cal_gain(s.cal_dbfs));
        self.volume.snap(volume_gain(s.out_db));
        self.mute.snap(mute_target(&s));
    }

    /// Audio thread. Processes `input` into both outputs; any length (the
    /// three slices should be the same length; only the shortest is used).
    pub fn process(&mut self, input: &[f32], out_l: &mut [f32], out_r: &mut [f32]) {
        let n = input.len().min(out_l.len()).min(out_r.len());
        self.guests.welcome();
        let mut start = 0;
        while start < n {
            let end = start + self.order.span((n - start).min(self.max_block));
            self.process_chunk(
                &input[start..end],
                &mut out_l[start..end],
                &mut out_r[start..end],
            );
            if self.order.advance(end - start) {
                self.reordered();
            }
            if self.settling && self.order.step == Step::Up {
                // The amp has let go of what the other path left in it. The
                // cabinets would ring with that much longer.
                self.settling = false;
                self.cab.iter_mut().for_each(Cab::reset);
            }
            start = end;
        }
    }

    fn process_chunk(&mut self, input: &[f32], out_l: &mut [f32], out_r: &mut [f32]) {
        let n = input.len();
        let buf = &mut self.buf[..n];
        let dry = &mut self.dry[..n];
        for (b, &x) in buf.iter_mut().zip(input) {
            let x = if x.is_finite() { x } else { 0.0 };
            *b = x * self.cal.next();
        }
        self.in_meter.push(buf);
        self.tuner.push(buf);
        self.clamp.listen(buf);
        let Route {
            board: order,
            looped,
        } = self.order.now;
        for pedal in order.before() {
            match pedal {
                Pedal::Clamp => self.clamp.apply(buf),
                Pedal::Ember => self.ember.process(0, buf, dry),
                Pedal::Chorus => self.chorus.process_mono(buf),
                Pedal::Phaser => self.phaser.process_mono(buf),
                Pedal::Flanger => self.flanger.process_mono(buf),
                Pedal::Guest(k) => self.guests.process(k.into(), &mut [buf], dry),
            }
        }
        if !order.holds(Pedal::Ember) {
            // Off: only its latency, so that the plugin's never changes.
            self.ember.process(0, buf, dry);
        }
        if looped {
            self.amp.process_preamp(buf);
        } else {
            self.amp.process(buf);
            self.wait.process(buf);
            self.cab[0].process(buf);
        }
        self.clamp.post(buf);
        out_l.copy_from_slice(buf);
        out_r.copy_from_slice(buf);
        for pedal in order.after() {
            match pedal {
                // Its second stage has just run.
                Pedal::Clamp => {}
                Pedal::Ember => {
                    self.ember.process(0, out_l, dry);
                    self.ember.process(1, out_r, dry);
                }
                Pedal::Chorus => self.chorus.process(out_l, out_r),
                Pedal::Phaser => self.phaser.process(out_l, out_r),
                Pedal::Flanger => self.flanger.process(out_l, out_r),
                Pedal::Guest(k) => self.guests.process(k.into(), &mut [out_l, out_r], dry),
            }
        }
        if looped {
            for (side, out) in [&mut *out_l, &mut *out_r].into_iter().enumerate() {
                self.amp.process_power(side, out);
                self.cab[side].process(out);
            }
        }
        if self.order.step != Step::Steady {
            for (k, (l, r)) in out_l.iter_mut().zip(out_r.iter_mut()).enumerate() {
                let g = self.order.gain(k);
                *l *= g;
                *r *= g;
            }
        }
        for (l, r) in out_l.iter_mut().zip(out_r.iter_mut()) {
            let (volume, mute) = (self.volume.next(), self.mute.next());
            for y in [l, r] {
                *y = *y * volume * mute;
                if y.abs() < 1e-18 {
                    *y = 0.0;
                }
            }
        }
        self.out_meter.push(out_l);
    }

    /// Added latency in samples at the `prepare` rate: EMBER's and FORGE's
    /// oversamplers, and those of the pedals from outside that are on the
    /// board. For a given rate and board, constant whatever the switches.
    pub fn latency(&self) -> usize {
        let board = self.order.now.board;
        let guests = board.before().chain(board.after()).map(|p| match p {
            Pedal::Guest(k) => self.guests.latency(k.into()),
            _ => 0,
        });
        guests.sum::<usize>()
            + self.ember.latency()
            + self.amp.latency()
            + self.amp.loop_latency()
            + self.cab[0].latency()
    }

    /// The tuner's latest reading, on or off; `None` while it hears no clear
    /// pitch.
    pub fn tuner(&self) -> Option<Reading> {
        self.tuner.reading()
    }

    /// RMS levels, linear: (input after calibration, left output after the
    /// volume and the tuner mute). 300 ms average; 0 after `reset`.
    pub fn levels(&self) -> (f32, f32) {
        (self.in_meter.rms(), self.out_meter.rms())
    }
}

impl Default for Chain {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// CLAMP's second stage waits for the sound to come through the amp: by
    /// the path's latency, at every rate the host may move to.
    #[test]
    fn clamp_is_told_the_path_latency() {
        let mut c = Chain::new();
        let mut seen = Vec::new();
        for sr in [44_100.0, 192_000.0, 48_000.0, 96_000.0] {
            c.prepare(sr, 64);
            assert_eq!(c.clamp.path_latency(), c.latency(), "sr {sr}");
            seen.push(c.latency());
        }
        assert_eq!(seen, [15, 20, 15, 17]);
    }
}
