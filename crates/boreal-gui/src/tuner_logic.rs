//! The TN-1 tuner's logic, without egui (rules R34, R42, R45 and R46): the
//! 14 modes printed on its scale, 12 of which can be chosen, the reading
//! shown for a pitch (the true note; 7-string guitar, 6-string bass), the
//! one-second hold, the cent and stream meters with the in-tune sweep,
//! its two outputs, the STREAM / CENT button's long press (high
//! brightness), and what the pedal lights in one frame.

use crate::ballistics::Needle;
use crate::settings::UserSettings;
use boreal_dsp::tuner::{A4_RANGE_HZ, NoteReading, nearest_note};

/// The three families of modes printed on the scale.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ModeKind {
    Bass,
    Guitar,
    Chromatic,
}

/// A mode: its family, and how many semitones the instrument is tuned
/// down (the ♭ count).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TunerMode {
    pub kind: ModeKind,
    pub flats: u8,
}

const fn m(kind: ModeKind, flats: u8) -> TunerMode {
    TunerMode { kind, flats }
}

impl TunerMode {
    /// The 14 modes in the order printed left to right: bass ♭3 … ♭0,
    /// guitar ♭6 … ♭0, chromatic ♭2 … ♭0.
    pub const ALL: [TunerMode; 14] = {
        use ModeKind::{Bass, Chromatic, Guitar};
        [
            m(Bass, 3),
            m(Bass, 2),
            m(Bass, 1),
            m(Bass, 0),
            m(Guitar, 6),
            m(Guitar, 5),
            m(Guitar, 4),
            m(Guitar, 3),
            m(Guitar, 2),
            m(Guitar, 1),
            m(Guitar, 0),
            m(Chromatic, 2),
            m(Chromatic, 1),
            m(Chromatic, 0),
        ]
    };

    /// Index of the default mode (chromatic ♭0) in [`ALL`](Self::ALL).
    pub const DEFAULT_INDEX: u8 = 13;

    /// The mode that can be chosen at `index` in [`ALL`](Self::ALL); `None`
    /// past the last, and for the transposed chromatic ♭2 and ♭1 (rule R46),
    /// which stay only as printed positions on the scale.
    pub fn from_index(index: u8) -> Option<TunerMode> {
        Self::ALL
            .get(usize::from(index))
            .copied()
            .filter(|m| m.kind != ModeKind::Chromatic || m.flats == 0)
    }
}

impl Default for TunerMode {
    fn default() -> Self {
        Self::ALL[usize::from(Self::DEFAULT_INDEX)]
    }
}

/// The index of the mode after `index` (the MODE button): the next one that
/// can be chosen in [`TunerMode::ALL`], back to the first after the last. An
/// index out of range starts again at 0.
pub fn next_mode(index: u8) -> u8 {
    (index.saturating_add(1)..=TunerMode::DEFAULT_INDEX)
        .find(|&i| TunerMode::from_index(i).is_some())
        .unwrap_or(0)
}

/// How the 21 LEDs show the deviation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Meter {
    /// One LED per 5 cents.
    #[default]
    Cent,
    /// A LED running toward the side the note must go.
    Stream,
}

impl Meter {
    /// The name stored in `settings.toml`.
    pub fn code(self) -> &'static str {
        match self {
            Meter::Cent => "cent",
            Meter::Stream => "stream",
        }
    }

    /// `"cent"` or `"stream"`; anything else is `None`.
    pub fn from_code(code: &str) -> Option<Meter> {
        match code {
            "cent" => Some(Meter::Cent),
            "stream" => Some(Meter::Stream),
            _ => None,
        }
    }

    /// The other one (the STREAM / CENT button).
    pub fn toggled(self) -> Meter {
        match self {
            Meter::Cent => Meter::Stream,
            Meter::Stream => Meter::Cent,
        }
    }
}

/// The TN-1's two outputs (rule R42): the board's cable leaves from one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TunerOutput {
    /// Muted while the tuner is open.
    #[default]
    Output,
    /// Always heard, the tuner open or not.
    Bypass,
}

impl TunerOutput {
    /// The name stored in `settings.toml`.
    pub fn code(self) -> &'static str {
        match self {
            TunerOutput::Output => "output",
            TunerOutput::Bypass => "bypass",
        }
    }

    /// `"output"` or `"bypass"`; anything else is `None`.
    pub fn from_code(code: &str) -> Option<TunerOutput> {
        match code {
            "output" => Some(TunerOutput::Output),
            "bypass" => Some(TunerOutput::Bypass),
            _ => None,
        }
    }
}

/// What the pedal shows for a pitch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TunerReading {
    /// The letter of the note, `A` to `G` (rule R45).
    pub glyph: char,
    /// The sharp dot.
    pub sharp: bool,
    /// The note's octave, scientific pitch notation (A4 is the reference A).
    pub octave: i32,
    /// Deviation from the note, or from the string's note, cents (positive =
    /// sharp).
    pub cents: f32,
    /// Within [`IN_TUNE_CENTS`].
    pub in_tune: bool,
}

impl TunerReading {
    /// The note it names: its letter, sharp dot and octave.
    fn note(&self) -> (char, bool, i32) {
        (self.glyph, self.sharp, self.octave)
    }
}

/// A deviation this small, either way, is in tune.
pub const IN_TUNE_CENTS: f32 = 2.0;

/// Guitar strings in standard tuning, lowest first, as MIDI notes:
/// B1 E2 A2 D3 G3 B3 E4 (strings 7 to 1; rule R42).
const GUITAR: [i32; 7] = [35, 40, 45, 50, 55, 59, 64];
/// Bass strings: low B0, E1 A1 D2 G2 (4 to 1), high C3.
const BASS: [i32; 6] = [23, 28, 33, 38, 43, 48];

/// The reference A within its range; 440 Hz if it is not a number.
fn a4_in_range(a4: f32) -> f32 {
    if a4.is_finite() {
        a4.clamp(A4_RANGE_HZ.0, A4_RANGE_HZ.1)
    } else {
        440.0
    }
}

/// The reading of `hz` in `mode` with A4 at `a4` Hz; `None` when `hz` is
/// not a finite, positive frequency.
///
/// Every mode names a true note (rule R45). Chromatic shows the note nearest
/// `hz`. Guitar and bass ♭k show the note of the nearest string (in cents) of
/// the standard tuning lowered k semitones, and the deviation from that
/// string.
pub fn read(hz: f32, a4: f32, mode: TunerMode) -> Option<TunerReading> {
    if !(hz.is_finite() && hz > 0.0) {
        return None;
    }
    let a4 = a4_in_range(a4);
    let note = match mode.kind {
        ModeKind::Chromatic => nearest_note(hz, a4)?,
        ModeKind::Guitar => nearest_string(hz, a4, &GUITAR, mode.flats)?,
        ModeKind::Bass => nearest_string(hz, a4, &BASS, mode.flats)?,
    };
    note.cents.is_finite().then_some(TunerReading {
        glyph: note.name.chars().next()?,
        sharp: note.name.ends_with('#'),
        octave: note.octave,
        cents: note.cents,
        in_tune: note.cents.abs() <= IN_TUNE_CENTS,
    })
}

/// The note of the string of `strings` (lowered `flats` semitones) nearest
/// `hz` in cents, with the deviation of `hz` from it.
fn nearest_string(hz: f32, a4: f32, strings: &[i32], flats: u8) -> Option<NoteReading> {
    let semis = 69.0 + 12.0 * (f64::from(hz) / f64::from(a4)).log2();
    let (midi, cents) = strings
        .iter()
        .map(|&midi| {
            let midi = midi - i32::from(flats);
            (midi, 100.0 * (semis - f64::from(midi)))
        })
        .min_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))?;
    // Its name, whatever the reference A: the note's own pitch at 440 Hz.
    let pitch = 440.0 * 2f64.powf(f64::from(midi - 69) / 12.0);
    let note = nearest_note(pitch as f32, 440.0)?;
    Some(NoteReading {
        cents: cents as f32,
        ..note
    })
}

/// How long the last reading stays on after the pitch is lost, seconds.
pub const HOLD_S: f64 = 1.0;

/// A new note shows once it has been read this long, no other between,
/// seconds: at an attack, or in a chord, the detector reads octaves and
/// letters that are not there, for a few hundredths of a second each.
pub const CONFIRM_S: f64 = 0.07;
/// One an octave from the note shown, its commonest mistake, takes longer.
pub const CONFIRM_OCTAVE_S: f64 = 0.12;
/// Between two frames that read the same note, no more than this counts as
/// time it was read: a late frame alone never confirms a note, it takes
/// three that agree.
const CONFIRM_STEP_S: f64 = CONFIRM_S / 2.0;
/// A silence this long at most, seconds, only pauses that time: the detector
/// loses the pitch for a moment at each pick. After a longer one it starts
/// again.
const PAUSE_S: f64 = 0.06;

/// The pitch to show: the last note confirmed ([`CONFIRM_S`]), kept
/// [`HOLD_S`] after it is last heard. Its deviation follows each reading at
/// once.
#[derive(Clone, Copy, Debug, Default)]
pub struct TunerHold {
    /// The last pitch of the note shown and when it was heard.
    shown: Option<(f32, f64)>,
    /// A pitch of another note, not confirmed yet.
    next: Option<Unconfirmed>,
}

/// A note read, but not for long enough to show.
#[derive(Clone, Copy, Debug)]
struct Unconfirmed {
    hz: f32,
    /// How long it has been read, seconds, pauses left out…
    read_s: f64,
    /// …up to this time.
    at: f64,
    /// Not read since this time.
    silent: Option<f64>,
}

impl Unconfirmed {
    /// Not read at `now_s`: still the same try, unless the silence is too
    /// long. The frame before may be long past, and hide some of it.
    fn pause(self, now_s: f64) -> Option<Self> {
        let silent = self.silent.or(Some(now_s));
        (now_s - self.at <= PAUSE_S).then_some(Self { silent, ..self })
    }

    /// How long it has been read when it is again at `now_s`.
    fn read_until(&self, now_s: f64) -> f64 {
        match self.silent {
            None => self.read_s + (now_s - self.at).clamp(0.0, CONFIRM_STEP_S),
            Some(since) if now_s - since <= PAUSE_S => self.read_s,
            Some(_) => 0.0,
        }
    }
}

impl TunerHold {
    /// The reading to show at `now_s` (seconds), `hz` being the pitch
    /// heard: read in `mode` with A4 at `a4`, as is the pitch held.
    pub fn update(
        &mut self,
        hz: f32,
        a4: f32,
        mode: TunerMode,
        now_s: f64,
    ) -> Option<TunerReading> {
        self.shown = self.shown.filter(|&(_, at)| now_s - at <= HOLD_S);
        let shown = self.shown.and_then(|(hz, _)| read(hz, a4, mode));
        let Some(heard) = read(hz, a4, mode) else {
            self.next = self.next.and_then(|n| n.pause(now_s));
            return shown;
        };
        if shown.is_none_or(|s| s.note() != heard.note()) {
            let read_s = match self.next {
                Some(n) if read(n.hz, a4, mode).map(|r| r.note()) == Some(heard.note()) => {
                    n.read_until(now_s)
                }
                _ => 0.0,
            };
            let octave = shown.is_some_and(|s| {
                (s.glyph, s.sharp) == (heard.glyph, heard.sharp)
                    && s.octave.abs_diff(heard.octave) == 1
            });
            if read_s < if octave { CONFIRM_OCTAVE_S } else { CONFIRM_S } {
                self.next = Some(Unconfirmed {
                    hz,
                    read_s,
                    at: now_s,
                    silent: None,
                });
                return shown;
            }
        }
        self.shown = Some((hz, now_s));
        self.next = None;
        Some(heard)
    }
}

/// The LEDs at either end of the scale: −10 … +10.
pub const LED_END: i8 = 10;
/// Cents per LED in the cent display (±50 ¢ = ±10 LEDs).
pub const CENTS_PER_LED: f32 = 5.0;
/// The stream runs `|deviation| / 5` LEDs a second…
const STREAM_CENTS_PER_LED_PER_S: f32 = 5.0;
/// …the deviation counted up to the end of the scale.
const SCALE_CENTS: f32 = CENTS_PER_LED * LED_END as f32;
/// The three centre LEDs: in tune.
const IN_TUNE_LEDS: [i8; 3] = [-1, 0, 1];
const LEDS: f32 = (2 * LED_END + 1) as f32;
/// The in-tune sweep (rule R42): in tune this long without a break,
/// seconds…
pub const SWEEP_STEADY_S: f32 = 0.5;
/// …the LEDs run from both ends to the centre in this long, seconds.
pub const SWEEP_S: f32 = 0.4;

/// The in-tune sweep of the note being played.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum InTune {
    /// Not in tune (or no note).
    #[default]
    Waiting,
    /// In tune for this long, seconds, without a break.
    Steady(f32),
    /// Sweeping, for this long, seconds.
    Sweep(f32),
    /// Swept for this note (or reduced motion): nothing more until it
    /// leaves the in-tune zone, goes or gives way to another.
    Done,
}

/// The 21 LEDs and the two arrows.
#[derive(Clone, Debug)]
pub struct MeterState {
    /// The deviation shown by the cent display, cents.
    needle: Needle,
    /// The stream's LED, −10.5 … 10.5 before rounding.
    stream: f32,
    sweep: InTune,
    /// The note shown: its letter, sharp dot and octave.
    note: Option<(char, bool, i32)>,
    lit: [i8; 3],
    n_lit: usize,
    arrows: (bool, bool),
}

impl Default for MeterState {
    fn default() -> Self {
        Self {
            needle: Needle::tuner(),
            stream: 0.0,
            sweep: InTune::Waiting,
            note: None,
            lit: [0; 3],
            n_lit: 0,
            arrows: (false, false),
        }
    }
}

/// The two LEDs `elapsed` seconds into the in-tune sweep: from
/// −10 and +10 to the centre.
fn sweep_leds(elapsed: f32) -> [i8; 2] {
    let left = 1.0 - (elapsed / SWEEP_S).clamp(0.0, 1.0);
    let k = (left * f32::from(LED_END)).round() as i8;
    [-k, k]
}

impl MeterState {
    /// One frame of `dt` seconds showing `reading` on `meter`. A note in
    /// tune for [`SWEEP_STEADY_S`] without a break sweeps once; another
    /// note starts again.
    pub fn update(&mut self, reading: Option<&TunerReading>, meter: Meter, dt: f32) {
        self.show(reading, meter, dt, false);
    }

    /// Reduced motion: the cent display, the deviation at once, no sweep.
    pub fn jump(&mut self, reading: Option<&TunerReading>) {
        self.show(reading, Meter::Cent, 0.0, true);
    }

    /// The lit LEDs, −10 … +10, left to right.
    pub fn lit(&self) -> &[i8] {
        &self.lit[..self.n_lit]
    }

    /// The "too low" and "too high" arrows.
    pub fn arrows(&self) -> (bool, bool) {
        self.arrows
    }

    fn light(&mut self, leds: &[i8]) {
        self.n_lit = leds.len().min(self.lit.len());
        self.lit[..self.n_lit].copy_from_slice(&leds[..self.n_lit]);
    }

    /// One in-tune frame of `dt` seconds: the time into the sweep, if it
    /// sweeps now. Reduced motion (`jump`) never sweeps.
    fn sweep_step(&mut self, dt: f32, jump: bool) -> Option<f32> {
        if jump {
            self.sweep = InTune::Done;
            return None;
        }
        self.sweep = match self.sweep {
            InTune::Waiting => InTune::Steady(dt),
            InTune::Steady(t) if t + dt >= SWEEP_STEADY_S => InTune::Sweep(t + dt - SWEEP_STEADY_S),
            InTune::Steady(t) => InTune::Steady(t + dt),
            InTune::Sweep(t) if t + dt >= SWEEP_S => InTune::Done,
            InTune::Sweep(t) => InTune::Sweep(t + dt),
            InTune::Done => InTune::Done,
        };
        match self.sweep {
            InTune::Sweep(t) => Some(t),
            _ => None,
        }
    }

    fn show(&mut self, reading: Option<&TunerReading>, meter: Meter, dt: f32, jump: bool) {
        let Some(r) = reading.filter(|r| r.cents.is_finite()) else {
            // Dark; the next note starts from the centre.
            self.needle.jump(0.0);
            self.stream = 0.0;
            self.sweep = InTune::Waiting;
            self.note = None;
            self.light(&[]);
            self.arrows = (false, false);
            return;
        };
        let note = Some(r.note());
        if self.note != note {
            // From the centre, as after silence: not from where the note
            // before was, which may be the wrong side.
            self.needle.jump(0.0);
            self.stream = 0.0;
            self.sweep = InTune::Waiting;
            self.note = note;
        }
        let cents = r.cents.clamp(-SCALE_CENTS, SCALE_CENTS);
        if jump {
            self.needle.jump(cents);
        } else {
            self.needle.step(cents, dt);
        }
        if r.in_tune {
            self.stream = 0.0;
            self.arrows = (true, true);
            match self.sweep_step(dt.max(0.0), jump) {
                Some(elapsed) => {
                    let [l, r] = sweep_leds(elapsed);
                    if l == r {
                        self.light(&[0]);
                    } else {
                        self.light(&[l, r]);
                    }
                }
                None => self.light(&IN_TUNE_LEDS),
            }
            return;
        }
        self.sweep = InTune::Waiting;
        self.arrows = (r.cents < 0.0, r.cents > 0.0);
        let led = match meter {
            Meter::Cent => self.needle.pos() / CENTS_PER_LED,
            Meter::Stream => {
                let moved = self.stream + cents / STREAM_CENTS_PER_LED_PER_S * dt.max(0.0);
                // Round the loop of 21 LEDs, centred on 0.
                self.stream = (moved + LEDS / 2.0).rem_euclid(LEDS) - LEDS / 2.0;
                self.stream
            }
        };
        let led = led.round().clamp(-f32::from(LED_END), f32::from(LED_END)) as i8;
        self.light(&[led]);
    }
}

/// What the TN-1 lights in one frame, besides CHECK (lit while it is open
/// or has a reading), and the reading behind it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lights {
    /// The lit LEDs of the scale, −10 … +10.
    pub leds: Vec<i8>,
    pub flat_arrow: bool,
    pub sharp_arrow: bool,
    /// What the 7-segment display shows; `None`: dark.
    pub glyph: Option<char>,
    /// The sharp dot.
    pub sharp: bool,
    /// The reading shown, held a second after the note; the lights may show
    /// something else for a moment after a click.
    pub reading: Option<TunerReading>,
}

/// How long the chosen mode's LED shows after a MODE click, seconds
/// (rule R42).
pub const MODE_SHOWN_S: f64 = 2.0;
/// How long the new A4 shows after a PITCH click, seconds (rule R40).
pub const PITCH_SHOWN_S: f64 = 1.5;
/// Meanwhile its digit blinks: on, then off, this long each (2 Hz).
pub const PITCH_BLINK_S: f64 = 0.25;
/// STREAM / CENT held this long switches the brightness, seconds.
pub const BRIGHT_HOLD_S: f64 = 2.0;

/// A button that acts on release or after a long press, this frame. Only
/// the primary button counts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Press {
    /// Held down since a press on it.
    pub down: bool,
    /// The pointer is on it.
    pub over: bool,
    /// Released on it this frame, however long the press was.
    pub released_over: bool,
    /// Clicked this frame. A press and its release within one frame show
    /// only here.
    pub clicked: bool,
}

/// The TN-1's state between frames, open or not: the hold, the meter, what a
/// button click shows for a moment, the STREAM / CENT press and the
/// brightness.
#[derive(Clone, Debug, Default)]
pub struct TunerPanel {
    hold: TunerHold,
    meter: MeterState,
    mode_until: Option<f64>,
    /// When the PITCH display started.
    pitch_at: Option<f64>,
    /// STREAM / CENT is held: since when, and whether the press is spent
    /// (it switched the brightness, or left the button).
    meter_press: Option<(f64, bool)>,
    /// High brightness (rule R42). Not saved.
    bright: bool,
    /// The reading's own lights: the small pedal's while the TN-1 is closed.
    live: Lights,
    /// The same, or for a moment what a button click shows: the lights of
    /// both pedals while it is open.
    lights: Lights,
}

impl TunerPanel {
    /// Forgets everything but the brightness, the button timers included:
    /// they count on the window's clock, which starts again at 0 in each
    /// new window. The brightness lasts as long as the plugin, like the
    /// pedal's until it is unplugged.
    pub fn reset(&mut self) {
        *self = Self {
            bright: self.bright,
            ..Self::default()
        };
    }

    /// A MODE click at `now`: the mode's LED shows alone for two seconds.
    pub fn show_mode(&mut self, now: f64) {
        self.mode_until = Some(now + MODE_SHOWN_S);
    }

    /// A PITCH click at `now`: the new A4 shows for 1.5 s.
    pub fn show_pitch(&mut self, now: f64) {
        self.pitch_at = Some(now);
    }

    /// High brightness is on.
    pub fn bright(&self) -> bool {
        self.bright
    }

    /// The STREAM / CENT button at `now`. Held [`BRIGHT_HOLD_S`], it
    /// switches the brightness at once; released sooner on the button, it
    /// returns `true`: switch the display. Never both. A press that leaves
    /// the button is given up.
    pub fn meter_button(&mut self, press: Press, now: f64) -> bool {
        let start = match (press.down, self.meter_press) {
            // Pressed and released since the last frame.
            (false, None) => return press.clicked,
            (_, start) => start.unwrap_or((now, false)),
        };
        let (at, mut spent) = start;
        spent |= press.down && !press.over;
        let released = !press.down && (press.released_over || press.clicked);
        if !spent && now - at >= BRIGHT_HOLD_S && (press.down || released) {
            self.bright = !self.bright;
            spent = true;
        }
        self.meter_press = press.down.then_some((at, spent));
        released && !spent
    }

    /// The new A4 is shown at `now`.
    pub fn pitch_shown(&self, now: f64) -> bool {
        self.pitch_at
            .is_some_and(|t| (t..t + PITCH_SHOWN_S).contains(&now))
    }

    /// The A4's digit is lit at `now` while it blinks.
    fn pitch_digit_on(&self, now: f64) -> bool {
        self.pitch_at
            .is_some_and(|t| ((now - t) / PITCH_BLINK_S).floor() as i64 % 2 == 0)
    }

    fn mode_shown(&self, now: f64) -> bool {
        self.mode_until.is_some_and(|t| now < t)
    }

    /// The lights of the last [`frame`](Self::frame), the TN-1 `open` or
    /// not: what a click on it was showing goes when it closes.
    pub fn lights(&self, open: bool) -> &Lights {
        if open { &self.lights } else { &self.live }
    }

    /// One frame at `now` (seconds), `dt` after the last: the pitch `hz`
    /// read with the settings' A4, mode and meter; after a MODE click the
    /// mode's LED alone, after a PITCH click the A4's blinking digit.
    /// `mode_led` is the LED under the current mode on the scale. With
    /// `reduce` (reduced motion) the deviation jumps to its value on the
    /// cent display, without the in-tune sweep.
    pub fn frame(
        &mut self,
        hz: f32,
        settings: &UserSettings,
        mode_led: i8,
        now: f64,
        dt: f32,
        reduce: bool,
    ) -> &Lights {
        let mode = TunerMode::from_index(settings.tuner_mode).unwrap_or_default();
        let reading = self.hold.update(hz, settings.a4_hz, mode, now);
        if reduce {
            self.meter.jump(reading.as_ref());
        } else {
            self.meter
                .update(reading.as_ref(), settings.tuner_meter, dt);
        }
        let live = &mut self.live;
        live.leds.clear();
        live.leds.extend_from_slice(self.meter.lit());
        (live.flat_arrow, live.sharp_arrow) = self.meter.arrows();
        live.glyph = reading.map(|r| r.glyph);
        live.sharp = reading.is_some_and(|r| r.sharp);
        live.reading = reading;

        self.lights.clone_from(&self.live);
        if self.mode_shown(now) {
            self.lights.leds.clear();
            self.lights.leds.push(mode_led);
            (self.lights.flat_arrow, self.lights.sharp_arrow) = (false, false);
        }
        if self.pitch_shown(now) {
            // The digit blinks while it shows (rule R42).
            let digit_on = self.pitch_digit_on(now);
            self.lights.glyph = last_digit(settings.a4_hz).filter(|_| digit_on);
            self.lights.sharp = false;
        }
        &self.lights
    }
}

/// The units digit of the reference A, as the 7-segment display shows it.
fn last_digit(a4: f32) -> Option<char> {
    char::from_digit(a4_whole_hz(a4) % 10, 10)
}

/// The reference A in whole hertz, within its range (440 if it is not a
/// number): what the displays show and the PITCH buttons step from.
pub fn a4_whole_hz(a4: f32) -> u32 {
    a4_in_range(a4).round() as u32
}

/// The reference A after a PITCH click, one hertz `up` or down from its
/// whole value, held within 432–446 Hz.
pub fn step_a4(a4: f32, up: bool) -> f32 {
    let step = if up { 1.0 } else { -1.0 };
    (a4_whole_hz(a4) as f32 + step).clamp(A4_RANGE_HZ.0, A4_RANGE_HZ.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn next_mode_wraps() {
        assert_eq!(next_mode(0), 1);
        assert_eq!(next_mode(10), 13);
        assert_eq!(next_mode(12), 13);
        assert_eq!(next_mode(13), 0);
        assert_eq!(next_mode(200), 0);
        assert_eq!(TunerMode::from_index(14), None);
        assert_eq!(TunerMode::from_index(13), Some(TunerMode::default()));
    }

    #[test]
    fn meter_codes() {
        for m in [Meter::Cent, Meter::Stream] {
            assert_eq!(Meter::from_code(m.code()), Some(m));
            assert_eq!(m.toggled().toggled(), m);
        }
        assert_eq!(Meter::from_code("x"), None);
    }

    #[test]
    fn last_digit_of_a4() {
        assert_eq!(last_digit(441.0), Some('1'));
        assert_eq!(last_digit(440.4), Some('0'));
        assert_eq!(last_digit(f32::NAN), Some('0'));
        assert_eq!(last_digit(500.0), Some('6'));
        assert_eq!(step_a4(440.0, true), 441.0);
        assert_eq!(step_a4(440.4, true), 441.0);
        assert_eq!(step_a4(446.0, true), 446.0);
        assert_eq!(step_a4(432.0, false), 432.0);
        assert_eq!(step_a4(f32::NAN, false), 439.0);
    }

    #[test]
    fn a_reading_without_a_finite_deviation_is_dark() {
        let r = TunerReading {
            glyph: 'E',
            sharp: false,
            octave: 2,
            cents: f32::NAN,
            in_tune: false,
        };
        let mut s = MeterState::default();
        s.update(Some(&r), Meter::Cent, 1.0 / 60.0);
        assert!(s.lit().is_empty());
    }
}
