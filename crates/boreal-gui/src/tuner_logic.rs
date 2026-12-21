//! The TN-1 tuner's logic, without egui (rule R34): its 14 modes, the
//! reading shown for a pitch, the one-second hold, the cent and stream
//! meters, and what the pedal lights in one frame.

use crate::ballistics::Needle;
use crate::settings::UserSettings;
use boreal_dsp::tuner::{A4_RANGE_HZ, nearest_note};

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

    /// The mode at `index` in [`ALL`](Self::ALL); `None` past the last.
    pub fn from_index(index: u8) -> Option<TunerMode> {
        Self::ALL.get(usize::from(index)).copied()
    }
}

impl Default for TunerMode {
    fn default() -> Self {
        Self::ALL[usize::from(Self::DEFAULT_INDEX)]
    }
}

/// The index after `index` in [`TunerMode::ALL`], back to the first after
/// the last (the MODE button). An index out of range starts again at 0.
pub fn next_mode(index: u8) -> u8 {
    if usize::from(index) + 1 < TunerMode::ALL.len() {
        index + 1
    } else {
        0
    }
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

/// What the pedal shows for a pitch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TunerReading {
    /// The note's letter (chromatic) or the string's number.
    pub glyph: char,
    /// The sharp dot (chromatic only).
    pub sharp: bool,
    /// Deviation from the note or string, cents (positive = sharp).
    pub cents: f32,
    /// Within [`IN_TUNE_CENTS`].
    pub in_tune: bool,
}

/// A deviation this small, either way, is in tune.
pub const IN_TUNE_CENTS: f32 = 2.0;

/// Guitar strings in standard tuning, as MIDI notes: E2 A2 D3 G3 B3 E4
/// (strings 6 to 1).
const GUITAR: [i32; 6] = [40, 45, 50, 55, 59, 64];
/// Bass strings: E1 A1 D2 G2 (strings 4 to 1).
const BASS: [i32; 4] = [28, 33, 38, 43];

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
/// Chromatic ♭k shows the note of `hz` raised k semitones, so a guitar
/// tuned k semitones down reads with the standard names. Guitar and bass
/// ♭k show the number of the nearest string (in cents) of the standard
/// tuning lowered k semitones, and the deviation from it.
pub fn read(hz: f32, a4: f32, mode: TunerMode) -> Option<TunerReading> {
    if !(hz.is_finite() && hz > 0.0) {
        return None;
    }
    let a4 = a4_in_range(a4);
    let (glyph, sharp, cents) = match mode.kind {
        ModeKind::Chromatic => {
            let raised = f64::from(hz) * 2f64.powf(f64::from(mode.flats) / 12.0);
            let note = nearest_note(raised as f32, a4)?;
            let glyph = note.name.chars().next()?;
            (glyph, note.name.ends_with('#'), note.cents)
        }
        ModeKind::Guitar => nearest_string(hz, a4, &GUITAR, mode.flats)?,
        ModeKind::Bass => nearest_string(hz, a4, &BASS, mode.flats)?,
    };
    cents.is_finite().then_some(TunerReading {
        glyph,
        sharp,
        cents,
        in_tune: cents.abs() <= IN_TUNE_CENTS,
    })
}

/// The string of `strings` (lowest first, lowered `flats` semitones)
/// nearest `hz` in cents: its number (the highest string is 1) and the
/// deviation.
fn nearest_string(hz: f32, a4: f32, strings: &[i32], flats: u8) -> Option<(char, bool, f32)> {
    let semis = 69.0 + 12.0 * (f64::from(hz) / f64::from(a4)).log2();
    let (i, cents) = strings
        .iter()
        .map(|&midi| 100.0 * (semis - f64::from(midi - i32::from(flats))))
        .enumerate()
        .min_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))?;
    let number = u32::try_from(strings.len() - i).ok()?;
    Some((char::from_digit(number, 10)?, false, cents as f32))
}

/// How long the last reading stays on after the pitch is lost, seconds.
pub const HOLD_S: f64 = 1.0;

/// Keeps the last pitch shown for [`HOLD_S`] after the signal goes.
#[derive(Clone, Copy, Debug, Default)]
pub struct TunerHold {
    /// The last valid pitch and when it was heard.
    last: Option<(f32, f64)>,
}

impl TunerHold {
    /// The reading at `now_s` (seconds): `hz` read in `mode`, or the last
    /// pitch heard within [`HOLD_S`], read with today's `a4` and `mode`.
    pub fn update(
        &mut self,
        hz: f32,
        a4: f32,
        mode: TunerMode,
        now_s: f64,
    ) -> Option<TunerReading> {
        if let Some(r) = read(hz, a4, mode) {
            self.last = Some((hz, now_s));
            return Some(r);
        }
        match self.last {
            Some((held, at)) if now_s - at <= HOLD_S => read(held, a4, mode),
            _ => {
                self.last = None;
                None
            }
        }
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

/// The 21 LEDs and the two arrows.
#[derive(Clone, Debug)]
pub struct MeterState {
    /// The deviation shown by the cent display, cents.
    needle: Needle,
    /// The stream's LED, −10.5 … 10.5 before rounding.
    stream: f32,
    lit: [i8; 3],
    n_lit: usize,
    arrows: (bool, bool),
}

impl Default for MeterState {
    fn default() -> Self {
        Self {
            needle: Needle::tuner(),
            stream: 0.0,
            lit: [0; 3],
            n_lit: 0,
            arrows: (false, false),
        }
    }
}

impl MeterState {
    /// One frame of `dt` seconds showing `reading` on `meter`.
    pub fn update(&mut self, reading: Option<&TunerReading>, meter: Meter, dt: f32) {
        self.show(reading, meter, dt, false);
    }

    /// Reduced motion: the cent display, the deviation at once.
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

    fn show(&mut self, reading: Option<&TunerReading>, meter: Meter, dt: f32, jump: bool) {
        let Some(r) = reading.filter(|r| r.cents.is_finite()) else {
            // Dark; the next note starts from the centre.
            self.needle.jump(0.0);
            self.stream = 0.0;
            self.light(&[]);
            self.arrows = (false, false);
            return;
        };
        let cents = r.cents.clamp(-SCALE_CENTS, SCALE_CENTS);
        if jump {
            self.needle.jump(cents);
        } else {
            self.needle.step(cents, dt);
        }
        if r.in_tune {
            self.stream = 0.0;
            self.light(&IN_TUNE_LEDS);
            self.arrows = (true, true);
            return;
        }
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

/// What the big TN-1 lights in one frame, besides CHECK (lit while it is
/// open).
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
}

/// How long the chosen mode's LED shows after a MODE click, seconds.
pub const MODE_SHOWN_S: f64 = 1.0;
/// How long the new A4 shows after a PITCH click, seconds (rule R40).
pub const PITCH_SHOWN_S: f64 = 1.5;

/// The big pedal's state between frames: the hold, the meter, and what a
/// button click shows for a moment.
#[derive(Clone, Debug, Default)]
pub struct TunerPanel {
    hold: TunerHold,
    meter: MeterState,
    mode_until: Option<f64>,
    pitch_until: Option<f64>,
    lights: Lights,
}

impl TunerPanel {
    /// Forgets the last reading (the tuner opens again).
    pub fn clear_reading(&mut self) {
        self.hold = TunerHold::default();
        self.meter = MeterState::default();
    }

    /// Forgets everything, the button timers included: they count on the
    /// window's clock, which starts again at 0 in each new window.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// A MODE click at `now`: the mode's LED shows alone for a second.
    pub fn show_mode(&mut self, now: f64) {
        self.mode_until = Some(now + MODE_SHOWN_S);
    }

    /// A PITCH click at `now`: the new A4 shows for 1.5 s.
    pub fn show_pitch(&mut self, now: f64) {
        self.pitch_until = Some(now + PITCH_SHOWN_S);
    }

    /// The new A4 is shown at `now`.
    pub fn pitch_shown(&self, now: f64) -> bool {
        self.pitch_until.is_some_and(|t| now < t)
    }

    fn mode_shown(&self, now: f64) -> bool {
        self.mode_until.is_some_and(|t| now < t)
    }

    /// The lights of the last [`frame`](Self::frame).
    pub fn lights(&self) -> &Lights {
        &self.lights
    }

    /// One frame at `now` (seconds), `dt` after the last: the pitch `hz`
    /// read with the settings' A4, mode and meter. `mode_led` is the LED
    /// under the current mode on the scale. With `reduce` (reduced motion)
    /// the deviation jumps to its value on the cent display.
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
        let (mode_shown, pitch_shown) = (self.mode_shown(now), self.pitch_shown(now));
        let lights = &mut self.lights;
        lights.leds.clear();
        if mode_shown {
            lights.leds.push(mode_led);
            (lights.flat_arrow, lights.sharp_arrow) = (false, false);
        } else {
            lights.leds.extend_from_slice(self.meter.lit());
            (lights.flat_arrow, lights.sharp_arrow) = self.meter.arrows();
        }
        if pitch_shown {
            lights.glyph = last_digit(settings.a4_hz);
            lights.sharp = false;
        } else {
            lights.glyph = reading.map(|r| r.glyph);
            lights.sharp = reading.is_some_and(|r| r.sharp);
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
            cents: f32::NAN,
            in_tune: false,
        };
        let mut s = MeterState::default();
        s.update(Some(&r), Meter::Cent, 1.0 / 60.0);
        assert!(s.lit().is_empty());
    }
}
