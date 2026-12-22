//! The TN-1 tuner: readings in each of its 14 modes, the cent and stream
//! meters, the one-second hold, its MODE, STREAM / CENT and PITCH buttons,
//! and opening and closing it. Then the live tuner: the same reading on the
//! small pedal and in the top bar, the TN-1 open or not.

use boreal_dsp::tuner::Reading;
use boreal_gui::app::REPAINT_EVERY;
use boreal_gui::assets::Manifest;
use boreal_gui::bridge::{Call, FakeBridge};
use boreal_gui::settings::UserSettings;
use boreal_gui::tuner_logic::{
    Lights, Meter, MeterState, ModeKind, TunerHold, TunerMode, TunerOutput, TunerPanel,
    TunerReading, next_mode, read,
};
use boreal_gui::vfd;
use boreal_gui::views::tuner::{SHADE, segments};
use boreal_gui::{BorealApp, BorealUi, Shared};
use egui::emath::GuiRounding;
use egui::{
    Color32, Event, Key, Modifiers, PointerButton, Pos2, Rect, Shape, ViewportId, pos2, vec2,
};
use egui_kittest::Harness;
use nice_plug_core::params::Params;
use nice_plug_core::params::internals::ParamPtr;
use nice_plug_egui::NiceEguiApp;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;

const DT: f32 = 1.0 / 60.0;
/// Frames of `DT` a new note is read before it shows: 70 ms after the first.
const CONFIRM_FRAMES: usize = 6;
const A4: f32 = 440.0;

fn mode(kind: ModeKind, flats: u8) -> TunerMode {
    TunerMode { kind, flats }
}

fn chromatic(flats: u8) -> TunerMode {
    mode(ModeKind::Chromatic, flats)
}

fn guitar(flats: u8) -> TunerMode {
    mode(ModeKind::Guitar, flats)
}

fn bass(flats: u8) -> TunerMode {
    mode(ModeKind::Bass, flats)
}

fn reading(hz: f32, m: TunerMode) -> TunerReading {
    read(hz, A4, m).unwrap_or_else(|| panic!("no reading for {hz} Hz in {m:?}"))
}

fn near(got: f32, want: f32, tol: f32) -> bool {
    (got - want).abs() <= tol
}

// ---------------------------------------------------------------- readings

#[test]
fn modes_in_printed_order() {
    let want = [
        bass(3),
        bass(2),
        bass(1),
        bass(0),
        guitar(6),
        guitar(5),
        guitar(4),
        guitar(3),
        guitar(2),
        guitar(1),
        guitar(0),
        chromatic(2),
        chromatic(1),
        chromatic(0),
    ];
    assert_eq!(TunerMode::ALL, want);
    assert_eq!(TunerMode::default(), chromatic(0));
    assert_eq!(Meter::default(), Meter::Cent);
}

#[test]
fn tuner_display_rejects_invalid() {
    for m in TunerMode::ALL {
        for hz in [0.0, f32::NAN, -5.0, f32::INFINITY, f32::NEG_INFINITY] {
            assert!(read(hz, A4, m).is_none(), "{hz} Hz in {m:?}");
            let mut hold = TunerHold::default();
            assert!(hold.update(hz, A4, m, 0.0).is_none(), "{hz} Hz in {m:?}");
        }
    }
    // A reference A that is not a number reads against 440 Hz.
    let r = read(82.41, f32::NAN, chromatic(0)).unwrap();
    assert_eq!(r.glyph, 'E');
    assert!(r.in_tune);
}

#[test]
fn chromatic_reading() {
    let r = reading(82.41, chromatic(0));
    assert_eq!((r.glyph, r.sharp), ('E', false));
    assert!(r.cents.abs() < 0.5, "{}", r.cents);
    assert!(r.in_tune);

    let r = reading(83.0, chromatic(0));
    assert_eq!((r.glyph, r.sharp), ('E', false));
    assert!(near(r.cents, 12.0, 1.0), "{}", r.cents);
    assert!(!r.in_tune);

    let r = reading(81.5, chromatic(0));
    assert_eq!(r.glyph, 'E');
    assert!(near(r.cents, -19.0, 1.0), "{}", r.cents);
    assert!(!r.in_tune);

    let r = reading(92.50, chromatic(0));
    assert_eq!((r.glyph, r.sharp), ('F', true));
}

/// The frequency of MIDI note `midi` with A4 at 440 Hz.
fn midi_hz(midi: i32) -> f32 {
    440.0 * 2f32.powf((midi - 69) as f32 / 12.0)
}

/// What a reading names: letter, sharp dot and octave.
fn name(r: TunerReading) -> (char, bool, i32) {
    (r.glyph, r.sharp, r.octave)
}

/// `hz` moved by `cents`.
fn detuned(hz: f32, cents: f32) -> f32 {
    hz * 2f32.powf(cents / 1200.0)
}

fn mode_at(index: u8) -> TunerMode {
    TunerMode::from_index(index).unwrap_or_else(|| panic!("no mode {index}"))
}

/// D standard (rule R45): the strings read as the notes they are, in
/// chromatic ♭0 and in guitar ♭2.
#[test]
fn d_standard_reads_true_names() {
    let strings = [
        (73.42, 'D', 2),
        (98.00, 'G', 2),
        (130.81, 'C', 3),
        (174.61, 'F', 3),
        (220.00, 'A', 3),
        (293.66, 'D', 4),
    ];
    for index in [13, 8] {
        for (hz, letter, octave) in strings {
            let r = reading(hz, mode_at(index));
            assert_eq!(name(r), (letter, false, octave), "{hz} Hz, mode {index}");
            assert!(r.cents.abs() < 1.0, "{hz} Hz, mode {index}: {}", r.cents);
        }
    }
}

#[test]
fn guitar_shows_letters() {
    // The 7-string guitar, lowest first: B1 E2 A2 D3 G3 B3 E4.
    let strings = [
        (35, 'B', 1),
        (40, 'E', 2),
        (45, 'A', 2),
        (50, 'D', 3),
        (55, 'G', 3),
        (59, 'B', 3),
        (64, 'E', 4),
    ];
    for (midi, letter, octave) in strings {
        let r = reading(midi_hz(midi), guitar(0));
        assert_eq!(name(r), (letter, false, octave), "{midi}");
        assert!(r.in_tune, "{midi}: {}", r.cents);
    }
    // Guitar ♭1: string 6 is D#2; ♭6, A#1.
    let r = reading(77.78, guitar(1));
    assert_eq!(name(r), ('D', true, 2));
    assert!(r.in_tune, "{}", r.cents);
    let r = reading(58.27, guitar(1));
    assert_eq!(name(r), ('A', true, 1), "string 7");
    let r = reading(58.27, guitar(6));
    assert_eq!(name(r), ('A', true, 1), "string 6");
    assert!(r.in_tune, "{}", r.cents);
    // The deviation is from the string aimed at, not the nearest note.
    let r = reading(85.0, guitar(0));
    assert_eq!(name(r), ('E', false, 2));
    assert!(near(r.cents, 54.0, 1.0), "{}", r.cents);
    assert!(!r.in_tune);
    let r = reading(64.0, guitar(0));
    assert_eq!(name(r), ('B', false, 1));
    assert!(near(r.cents, 61.0, 1.5), "{}", r.cents);
}

#[test]
fn bass_shows_letters() {
    // The 6-string bass: B0 E1 A1 D2 G2 C3.
    let strings = [
        (23, 'B', 0),
        (28, 'E', 1),
        (33, 'A', 1),
        (38, 'D', 2),
        (43, 'G', 2),
        (48, 'C', 3),
    ];
    for (midi, letter, octave) in strings {
        let r = reading(midi_hz(midi), bass(0));
        assert_eq!(name(r), (letter, false, octave), "{midi}");
        assert!(r.in_tune, "{midi}: {}", r.cents);
    }
    // Lowered with the others: B0 ♭1 is A#0, C3 ♭3 is A2.
    let r = reading(29.14, bass(1));
    assert_eq!(name(r), ('A', true, 0));
    assert!(r.in_tune, "{}", r.cents);
    let r = reading(110.0, bass(3));
    assert_eq!(name(r), ('A', false, 2));
    assert!(r.in_tune, "{}", r.cents);
    // Across the octave: C3 ♭1 is B2, not B3.
    let r = reading(123.47, bass(1));
    assert_eq!(name(r), ('B', false, 2));
    assert!(r.in_tune, "{}", r.cents);
}

#[test]
fn no_digit_in_any_mode() {
    for index in 0..TunerMode::ALL.len() as u8 {
        let Some(m) = TunerMode::from_index(index) else {
            continue;
        };
        // 27.5 Hz (A0) to 1.3 kHz, by semitones.
        for midi in 21..=88 {
            let hz = midi_hz(midi);
            let r = reading(hz, m);
            assert!(
                ('A'..='G').contains(&r.glyph),
                "{hz} Hz in {m:?}: {}",
                r.glyph
            );
            assert_ne!(segments(r.glyph), 0);
        }
    }
}

/// MODE goes from guitar ♭0 to chromatic ♭0 (rule R46): the transposed
/// chromatic modes keep their place on the scale but cannot be chosen.
#[test]
fn mode_button_skips_transposed() {
    let seen: Vec<u8> = std::iter::successors(Some(0), |&i| Some(next_mode(i)))
        .skip(1)
        .take(13)
        .collect();
    assert_eq!(seen, [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 13, 0, 1]);
    assert_eq!((next_mode(11), next_mode(12)), (13, 13));
    assert_eq!(TunerMode::from_index(11), None);
    assert_eq!(TunerMode::from_index(12), None);
}

// ------------------------------------------------------------------ meters

/// A reading `cents` off, as `read` would give it.
fn off_by(cents: f32) -> TunerReading {
    TunerReading {
        glyph: 'E',
        sharp: false,
        octave: 2,
        cents,
        in_tune: cents.abs() <= 2.0,
    }
}

/// The meter after `seconds` at 60 images per second on `cents`.
fn run(state: &mut MeterState, cents: f32, meter: Meter, seconds: f32) {
    let r = off_by(cents);
    for _ in 0..(seconds * 60.0).round() as usize {
        state.update(Some(&r), meter, DT);
    }
}

fn settled(cents: f32) -> MeterState {
    let mut state = MeterState::default();
    run(&mut state, cents, Meter::Cent, 3.0);
    state
}

#[test]
fn meter_cent_leds() {
    let s = settled(-14.0);
    assert_eq!(s.lit(), [-3]);
    assert_eq!(s.arrows(), (true, false));
    let s = settled(23.0);
    assert_eq!(s.lit(), [5]);
    assert_eq!(s.arrows(), (false, true));
    let s = settled(-1.5);
    assert_eq!(s.lit(), [-1, 0, 1]);
    assert_eq!(s.arrows(), (true, true));
    let s = settled(80.0);
    assert_eq!(s.lit(), [10]);
    assert_eq!(s.arrows(), (false, true));
    let s = settled(-80.0);
    assert_eq!(s.lit(), [-10]);

    // The deviation goes through the tuner's needle: it does not get
    // there at once.
    let mut s = MeterState::default();
    run(&mut s, 50.0, Meter::Cent, 1.0 / 60.0);
    assert!(s.lit()[0] < 10, "{:?}", s.lit());
    // Reduced motion: it jumps there.
    let mut s = MeterState::default();
    s.jump(Some(&off_by(50.0)));
    assert_eq!(s.lit(), [10]);
}

/// The lit LED of a stream meter.
fn one_led(s: &MeterState) -> i8 {
    assert_eq!(s.lit().len(), 1, "{:?}", s.lit());
    s.lit()[0]
}

/// How far the stream moved left (positive) in one second on `cents`.
fn stream_left(cents: f32) -> i32 {
    let mut s = MeterState::default();
    run(&mut s, cents, Meter::Stream, 1.0 / 60.0);
    let start = i32::from(one_led(&s));
    run(&mut s, cents, Meter::Stream, 1.0);
    let end = i32::from(one_led(&s));
    // Around the loop of 21 LEDs, in -10..=10.
    (start - end + 10).rem_euclid(21) - 10
}

#[test]
fn meter_stream_moves() {
    assert!(
        (3..=5).contains(&stream_left(-20.0)),
        "{}",
        stream_left(-20.0)
    );
    assert!(
        (7..=9).contains(&stream_left(-40.0)),
        "{}",
        stream_left(-40.0)
    );
    // Too high: it runs right.
    assert!(
        (-5..=-3).contains(&stream_left(20.0)),
        "{}",
        stream_left(20.0)
    );
    // In tune: it stops on the three centre LEDs (before the in-tune
    // sweep, half a second in).
    let mut s = MeterState::default();
    run(&mut s, -20.0, Meter::Stream, 0.7);
    run(&mut s, 1.0, Meter::Stream, 0.4);
    assert_eq!(s.lit(), [-1, 0, 1]);
    assert_eq!(s.arrows(), (true, true));
    // It loops round the 21 LEDs and stays on the scale.
    let mut s = MeterState::default();
    for _ in 0..600 {
        s.update(Some(&off_by(-50.0)), Meter::Stream, DT);
        assert!((-10..=10).contains(&one_led(&s)));
    }
}

#[test]
fn tuner_holds_one_second() {
    let m = chromatic(0);
    let mut hold = TunerHold::default();
    for i in 0..60 {
        hold.update(82.41, A4, m, f64::from(i) / 60.0 - 59.0 / 60.0);
    }
    // Last heard at 0. Not a frame less than the second, nor more.
    let held = hold.update(0.0, A4, m, 0.99);
    assert_eq!(held.map(|r| r.glyph), Some('E'));
    assert!(hold.update(0.0, A4, m, 1.01).is_none());
    assert!(hold.update(f32::NAN, A4, m, 1.2).is_none());

    // Then every LED goes out.
    let mut s = settled(-14.0);
    s.update(None, Meter::Cent, DT);
    assert!(s.lit().is_empty());
    assert_eq!(s.arrows(), (false, false));
    let mut s = MeterState::default();
    run(&mut s, -20.0, Meter::Stream, 0.5);
    s.update(None, Meter::Stream, DT);
    assert!(s.lit().is_empty());
    assert_eq!(s.arrows(), (false, false));
}

/// What a [`TunerHold`] shows, frame by frame at `fps`, for a pitch in Hz
/// held so many seconds, then the next: the note and its cents.
fn shown(fps: f64, pitches: &[(f32, f64)]) -> Vec<Option<TunerReading>> {
    let mut hold = TunerHold::default();
    let mut out = Vec::new();
    let mut end = 0.0;
    for &(hz, seconds) in pitches {
        end += seconds;
        while (out.len() as f64) < end * fps - 1e-6 {
            let now = out.len() as f64 / fps;
            out.push(hold.update(hz, A4, chromatic(0), now));
        }
    }
    out
}

/// The notes of `seen`, without repeats.
fn notes(seen: &[Option<TunerReading>]) -> Vec<Option<(char, bool, i32)>> {
    let mut notes: Vec<_> = seen.iter().map(|r| r.map(name)).collect();
    notes.dedup();
    notes
}

const D3_HZ: f32 = 146.832;
const D3: Option<(char, bool, i32)> = Some(('D', false, 3));

/// While a note is played, the detector now and then reads an octave or a
/// letter that is not there, for a frame or a few: the note shown stays,
/// with its own cents.
#[test]
fn a_stray_reading_never_replaces_the_note() {
    let d3 = detuned(D3_HZ, 7.0);
    for fps in [30.0, 57.0, 60.0, 144.0] {
        let seen = shown(
            fps,
            &[
                (d3, 0.5),
                (73.416, 0.05), // D2
                (d3, 0.05),
                (77.782, 1.0 / fps), // D#2
                (d3, 0.02),
                (73.416, 0.1), // an octave takes longer
                (d3, 0.02),
                (155.563, 0.035), // D#3, then A2, then D#3 again
                (110.0, 0.035),
                (155.563, 0.035),
                (d3, 0.5),
            ],
        );
        assert_eq!(notes(&seen), [None, D3], "{fps} images a second");
        for r in seen.iter().flatten() {
            assert!(near(r.cents, 7.0, 0.1), "{fps}: {}", r.cents);
        }
    }
}

/// A stray reading, then silence: it never shows, and it does not make a
/// held note stay longer.
#[test]
fn a_stray_reading_is_never_held() {
    for fps in [30.0, 57.0, 60.0, 144.0] {
        let seen = shown(fps, &[(0.0, 0.2), (77.782, 0.05), (0.0, 1.5)]);
        assert_eq!(notes(&seen), [None], "{fps} images a second");
        // Nor do strays of the same note add up over longer silences, or
        // over short ones the time in between.
        let strays = [(77.782, 0.05), (0.0, 0.1)].repeat(5);
        assert_eq!(notes(&shown(fps, &strays)), [None], "{fps} images a second");
        let strays = [(77.782, 0.5 / fps), (0.0, 0.034)].repeat(9);
        assert_eq!(notes(&shown(fps, &strays)), [None], "{fps} images a second");

        // Heard until 0.5 s; strays at 0.9 s, and just before the end.
        let seen = shown(
            fps,
            &[
                (D3_HZ, 0.5),
                (0.0, 0.4),
                (77.782, 0.05),
                (0.0, 0.5),
                (103.83, 0.05),
                (0.0, 0.5),
            ],
        );
        assert_eq!(notes(&seen), [None, D3, None], "{fps} images a second");
        let last = seen.iter().rposition(Option::is_some).unwrap() as f64 / fps;
        assert!((1.4..1.51).contains(&last), "{fps}: until {last} s");
    }
}

/// The detector loses the pitch for a moment at each pick: a silence of
/// 60 ms at most pauses the time a new note has been read, and is not part of
/// it. A longer one, or another note, starts it again.
#[test]
fn a_pick_pauses_the_confirmation() {
    // Every millisecond: when D3 shows, in ms after the first reading.
    let shows = |pitches: &[(f32, f64)]| {
        let seen = shown(1000.0, pitches);
        seen.iter().position(|r| r.map(name) == D3)
    };
    let near_ms = |got: Option<usize>, want: usize| got.is_some_and(|ms| ms.abs_diff(want) <= 3);
    // 40 ms, a silence, and the 30 ms left: later by the silence.
    for silence in [10, 30, 58] {
        let gap = f64::from(silence) / 1000.0;
        let at = shows(&[(D3_HZ, 0.04), (0.0, gap), (D3_HZ, 0.2)]);
        assert!(near_ms(at, 70 + silence as usize), "{silence} ms: {at:?}");
    }
    // Two picks.
    let twice = [(D3_HZ, 0.03), (0.0, 0.05), (D3_HZ, 0.03), (0.0, 0.05)];
    let at = shows(&[&twice[..], &[(D3_HZ, 0.2)]].concat());
    assert!(near_ms(at, 170), "{at:?}");
    // Not long enough without the silence.
    let short = [(D3_HZ, 0.03), (0.0, 0.05), (D3_HZ, 0.03), (0.0, 0.3)];
    assert_eq!(shows(&short), None);

    // Longer: the 70 ms start again.
    for silence in [62, 100, 500] {
        let gap = f64::from(silence) / 1000.0;
        let at = shows(&[(D3_HZ, 0.06), (0.0, gap), (D3_HZ, 0.2)]);
        assert!(near_ms(at, 130 + silence as usize), "{silence} ms: {at:?}");
    }
    // Another note in the silence: again.
    let other = [(D3_HZ, 0.06), (0.0, 0.01), (110.0, 0.005), (0.0, 0.01)];
    let at = shows(&[&other[..], &[(D3_HZ, 0.2)]].concat());
    assert!(near_ms(at, 155), "{at:?}");

    // An octave from the note shown, 120 ms are read in the same way.
    let octave = [(73.416, 0.3), (D3_HZ, 0.08), (0.0, 0.05), (D3_HZ, 0.2)];
    let at = shows(&octave);
    assert!(near_ms(at, 470), "{at:?}");

    // A late frame on either side of a silence may hide a longer one.
    for late in [[0.05, 0.4, 0.42], [0.05, 0.07, 0.42]] {
        let mut hold = TunerHold::default();
        for i in 0..4 {
            let now = f64::from(i) / 60.0;
            assert_eq!(hold.update(D3_HZ, A4, chromatic(0), now), None);
        }
        for (now, hz) in late.into_iter().zip([D3_HZ, 0.0, D3_HZ]) {
            assert_eq!(hold.update(hz, A4, chromatic(0), now), None, "{late:?}");
        }
        let after = hold.update(D3_HZ, A4, chromatic(0), 0.47);
        assert_eq!(after, None, "{late:?}");
    }
}

/// At a window's frame rates, a note picked fast, four times lost for 34 ms,
/// shows.
#[test]
fn a_note_picked_fast_shows() {
    for fps in [30.0, 57.0, 60.0, 144.0] {
        let picks = [(D3_HZ, 0.067), (0.0, 0.034)].repeat(4);
        let seen = shown(fps, &[&[(110.0, 0.5)], &picks[..]].concat());
        assert_eq!(notes(&seen).last(), Some(&D3), "{fps} images a second");
    }
}

/// A new note shows once it has been read for about 70 ms,
/// one an octave away for 120 ms: always under 150 ms, whatever the frame
/// rate.
#[test]
fn a_new_note_shows_within_150_ms() {
    for fps in [30.0, 50.0, 57.0, 60.0, 75.0, 144.0] {
        for (from, to, least) in [
            (0.0, D3_HZ, 0.07),
            (110.0, D3_HZ, 0.07),
            (73.416, D3_HZ, 0.12),
            (293.665, D3_HZ, 0.12),
            // Another letter, two octaves: as any note.
            (587.33, D3_HZ, 0.07),
        ] {
            let seen = shown(fps, &[(from, 0.5), (to, 0.5)]);
            let first = seen.iter().position(|r| r.map(name) == D3).unwrap();
            let took = first as f64 / fps - 0.5;
            assert!(
                (least - 1.0 / fps..0.15).contains(&took),
                "{from} Hz to {to} Hz at {fps}: {took} s"
            );
        }
    }
}

/// The time between two frames is not all time the note was read: a late
/// frame confirms nothing on its own.
#[test]
fn a_late_frame_confirms_nothing() {
    let m = chromatic(0);
    let show = |hold: &mut TunerHold, hz, now| hold.update(hz, A4, m, now).map(name);
    let mut hold = TunerHold::default();
    assert_eq!(show(&mut hold, D3_HZ, 0.0), None);
    assert_eq!(show(&mut hold, D3_HZ, 0.5), None);
    // Three frames agree: slow as the window is, the note shows.
    assert_eq!(show(&mut hold, D3_HZ, 1.0), D3);
    // The same from one note to another.
    assert_eq!(show(&mut hold, 110.0, 1.1), D3);
    assert_eq!(show(&mut hold, 110.0, 1.6), D3);
    assert_eq!(show(&mut hold, D3_HZ, 1.7), D3);
    // Late frames do not make a held note stay past its second either.
    assert_eq!(show(&mut hold, 110.0, 1.8), D3);
    assert_eq!(show(&mut hold, 110.0, 2.8), None);
}

/// A peg turned slowly, D2 up to G2 and back: the cents follow at once,
/// and the letter is never more than a moment behind.
#[test]
fn a_gliding_pitch_is_followed() {
    for rate in [10.0, 50.0, 200.0, 400.0] {
        let mut hold = TunerHold::default();
        let half = (500.0 / rate * 60.0) as i32;
        let mut behind = 0;
        for i in 0..2 * half {
            let cents = f64::from(half - (i - half).abs()) / 60.0 * rate;
            // The detector's own wobble, a cent and a half either way.
            let wobble = f64::from(i * 7919 % 13) / 4.0 - 1.5;
            let hz = detuned(73.416, (cents + wobble) as f32);
            let got = hold.update(hz, A4, chromatic(0), f64::from(i) / 60.0);
            let true_one = reading(hz, chromatic(0));
            if got.map(name) == Some(name(true_one)) {
                assert_eq!(got.unwrap().cents, true_one.cents);
                behind = 0;
            } else {
                behind += 1;
            }
            assert!(behind <= 8, "{rate} cents a second, {i}: {behind}");
        }
    }
}

/// MODE and PITCH change how a pitch is read, not the pitch: the note shown
/// follows at once, held or not.
#[test]
fn the_settings_act_at_once() {
    for heard in [85.0, 0.0] {
        let mut hold = TunerHold::default();
        for i in 0..30 {
            hold.update(85.0, A4, chromatic(0), f64::from(i) / 60.0);
        }
        let show = |hold: &mut TunerHold, a4, m| hold.update(heard, a4, m, 0.6).unwrap();
        assert_eq!(
            name(show(&mut hold, A4, chromatic(0))),
            ('F', false, 2),
            "{heard}"
        );
        assert_eq!(name(show(&mut hold, A4, guitar(0))), ('E', false, 2));
        let sharp = show(&mut hold, 432.0, chromatic(0)).cents;
        assert!(near(
            sharp,
            read(85.0, 432.0, chromatic(0)).unwrap().cents,
            1e-3
        ));
    }
}

/// A frame of the in-tune sweep: the two LEDs `-k` and `k` (one LED at the
/// centre), or `None` for anything else.
fn sweep_pair(lit: &[i8]) -> Option<i8> {
    match lit {
        [0] => Some(0),
        [a, b] if *a == -*b && *b > 0 => Some(*b),
        _ => None,
    }
}

/// The runs of frames in `seen` that show a sweep: (first index, the
/// pairs in order).
fn sweeps(seen: &[Vec<i8>]) -> Vec<(usize, Vec<i8>)> {
    let mut out: Vec<(usize, Vec<i8>)> = Vec::new();
    let mut last = None;
    for (i, lit) in seen.iter().enumerate() {
        match sweep_pair(lit) {
            Some(k) if last == Some(i.wrapping_sub(1)) => {
                out.last_mut().unwrap().1.push(k);
                last = Some(i);
            }
            Some(k) => {
                out.push((i, vec![k]));
                last = Some(i);
            }
            None => {}
        }
    }
    out
}

/// The in-tune sweep (rule R42): in tune without a break for 0.5 s, the LEDs run
/// from both ends to the centre in 0.4 s, once per note, then the in-tune
/// display; the next sweep needs the note to leave the in-tune zone or to
/// go.
#[test]
fn in_tune_sweeps_once() {
    let mut s = MeterState::default();
    let tune = off_by(0.5);
    let mut seen = Vec::new();
    for _ in 0..180 {
        s.update(Some(&tune), Meter::Cent, DT);
        seen.push(s.lit().to_vec());
    }
    let found = sweeps(&seen);
    assert_eq!(found.len(), 1, "{found:?}");
    let (start, pairs) = &found[0];
    // 0.5 s in (frame 30 ends at 0.5 s), from the ends…
    assert!((29..=30).contains(start), "{start}");
    assert_eq!(pairs[0], 10);
    // …to the centre, in 0.4 s.
    assert!(pairs.windows(2).all(|w| w[1] <= w[0]), "{pairs:?}");
    assert!(pairs.last().unwrap() <= &1, "{pairs:?}");
    assert!((23..=25).contains(&pairs.len()), "{}", pairs.len());
    // Before and after: the in-tune display.
    for (i, lit) in seen.iter().enumerate() {
        if i < *start || i >= start + pairs.len() {
            assert_eq!(lit, &[-1, 0, 1], "frame {i}");
        }
    }
    assert_eq!(s.arrows(), (true, true));

    // At +10 ¢ for a moment, then in tune again: a new sweep 0.5 s later.
    run(&mut s, 10.0, Meter::Cent, 0.1);
    assert_ne!(s.lit(), [-1, 0, 1]);
    assert_eq!(s.arrows(), (false, true));
    let mut seen = Vec::new();
    for _ in 0..90 {
        s.update(Some(&tune), Meter::Cent, DT);
        seen.push(s.lit().to_vec());
    }
    let found = sweeps(&seen);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!((29..=30).contains(&found[0].0), "{found:?}");

    // The note goes (the hold is over), then comes back: armed again.
    s.update(None, Meter::Cent, DT);
    let mut seen = Vec::new();
    for _ in 0..60 {
        s.update(Some(&tune), Meter::Cent, DT);
        seen.push(s.lit().to_vec());
    }
    assert_eq!(sweeps(&seen).len(), 1);

    // A break in the in-tune run starts the half second again.
    let mut s = MeterState::default();
    run(&mut s, 0.5, Meter::Cent, 0.4);
    run(&mut s, 5.0, Meter::Cent, 1.0 / 60.0);
    let mut seen = Vec::new();
    for _ in 0..28 {
        s.update(Some(&tune), Meter::Cent, DT);
        seen.push(s.lit().to_vec());
    }
    assert!(sweeps(&seen).is_empty(), "{seen:?}");

    // The stream display sweeps too.
    let mut s = MeterState::default();
    let mut seen = Vec::new();
    for _ in 0..60 {
        s.update(Some(&tune), Meter::Stream, DT);
        seen.push(s.lit().to_vec());
    }
    assert_eq!(sweeps(&seen).len(), 1);
}

/// Straight from one in-tune note to another, with no gap between them:
/// each sweeps, half a second after it came.
#[test]
fn in_tune_sweeps_for_each_note() {
    let note = |glyph, sharp, octave| TunerReading {
        glyph,
        sharp,
        octave,
        ..off_by(0.5)
    };
    let swept = |s: &mut MeterState, r: TunerReading, frames: usize| {
        let seen: Vec<_> = (0..frames)
            .map(|_| {
                s.update(Some(&r), Meter::Cent, DT);
                s.lit().to_vec()
            })
            .collect();
        sweeps(&seen)
    };
    let mut s = MeterState::default();
    // Another letter, then the same letter with its sharp, then an octave up
    // (the guitar's two E strings).
    for (glyph, sharp, octave) in [
        ('E', false, 2),
        ('A', false, 2),
        ('A', true, 2),
        ('E', false, 2),
        ('E', false, 4),
    ] {
        let found = swept(&mut s, note(glyph, sharp, octave), 90);
        assert_eq!(found.len(), 1, "{glyph} {sharp} {octave}: {found:?}");
        assert!((29..=30).contains(&found[0].0), "{found:?}");
    }

    // The half second is each note's own: 0.4 s on E do not count for A.
    let mut s = MeterState::default();
    assert!(swept(&mut s, note('E', false, 2), 24).is_empty());
    assert!(swept(&mut s, note('A', false, 2), 24).is_empty());
    // A note that comes during a sweep stops it.
    assert_eq!(swept(&mut s, note('A', false, 2), 15).len(), 1);
    assert!(swept(&mut s, note('D', false, 2), 24).is_empty());

    // On the pedal: E2, then A2 at once.
    let settings = UserSettings::default();
    let mut panel = TunerPanel::default();
    let seen: Vec<_> = (0..180)
        .map(|i| {
            let hz = if i < 90 { 82.41 } else { 110.0 };
            let now = f64::from(i) / 60.0;
            panel.frame(hz, &settings, 0, now, DT, false).leds.clone()
        })
        .collect();
    assert_eq!(sweeps(&seen).len(), 2);
}

/// A new note, straight after another: its LED starts from the centre, as
/// after a silence, and never passes by the other side, where the note
/// before was.
#[test]
fn a_new_note_starts_from_the_centre() {
    for (from, to) in [(-14.0, 20.0), (-40.0, 20.0), (30.0, -5.0)] {
        for meter in [Meter::Cent, Meter::Stream] {
            let mut s = MeterState::default();
            run(&mut s, from, meter, 1.0);
            let next = TunerReading {
                glyph: 'G',
                ..off_by(to)
            };
            let mut alone = MeterState::default();
            for frame in 0..60 {
                s.update(Some(&next), meter, DT);
                alone.update(Some(&next), meter, DT);
                assert_eq!(s.lit(), alone.lit(), "{from} to {to}, frame {frame}");
                if meter == Meter::Cent {
                    let led = f32::from(one_led(&s));
                    assert!(led * to >= 0.0, "{from} to {to}, frame {frame}: {led}");
                }
            }
        }
    }
}

/// Reduced motion: no sweep, on the meter or the pedal.
#[test]
fn in_tune_sweep_skipped_when_reduced() {
    let mut s = MeterState::default();
    for _ in 0..120 {
        s.jump(Some(&off_by(0.5)));
        assert_eq!(s.lit(), [-1, 0, 1]);
    }
    let settings = UserSettings::default();
    let mut panel = TunerPanel::default();
    for i in 0..120 {
        let lights = panel.frame(82.41, &settings, 0, f64::from(i) / 60.0, DT, true);
        let want: &[i8] = if i < CONFIRM_FRAMES as u32 - 1 {
            &[]
        } else {
            &[-1, 0, 1]
        };
        assert_eq!(lights.leds, want, "frame {i}");
    }
    // Without it, the pedal sweeps.
    let mut panel = TunerPanel::default();
    let swept = (0..120).any(|i| {
        let lights = panel.frame(82.41, &settings, 0, f64::from(i) / 60.0, DT, false);
        lights.leds == [-10, 10]
    });
    assert!(swept);
}

/// MODE shows the chosen mode's LED alone for two seconds.
#[test]
fn mode_led_two_seconds() {
    let settings = UserSettings::default();
    let mut panel = TunerPanel::default();
    for i in 0..CONFIRM_FRAMES {
        panel.frame(81.5, &settings, 4, 9.0 + i as f64 / 60.0, DT, true);
    }
    let meter = panel.lights(true).leds.clone();
    assert_eq!(meter, [-4]);
    panel.show_mode(10.0);
    for now in [10.0, 11.0, 11.9, 11.99] {
        assert_eq!(
            panel.frame(81.5, &settings, 4, now, DT, true).leds,
            [4],
            "{now}"
        );
    }
    assert_eq!(panel.frame(81.5, &settings, 4, 12.01, DT, true).leds, meter);
}

/// PITCH: the A4's last digit blinks at 2 Hz while it shows (1.5 s).
#[test]
fn pitch_digit_blinks() {
    let settings = UserSettings {
        a4_hz: 441.0,
        ..UserSettings::default()
    };
    let mut panel = TunerPanel::default();
    panel.show_pitch(10.0);
    let glyph =
        |panel: &mut TunerPanel, now: f64| panel.frame(82.41, &settings, 0, now, DT, false).glyph;
    assert_eq!(glyph(&mut panel, 10.1), Some('1'));
    assert_eq!(glyph(&mut panel, 10.35), None);
    assert_eq!(glyph(&mut panel, 10.6), Some('1'));
    assert_eq!(glyph(&mut panel, 10.85), None);
    assert_eq!(glyph(&mut panel, 11.1), Some('1'));
    // Over: the note.
    assert_eq!(glyph(&mut panel, 11.6), Some('E'));
}

// ------------------------------------------------------------- the window

/// A parameter set for [`BorealApp`], which needs one: no parameters.
struct NoParams;

// SAFETY: no parameter pointers at all.
unsafe impl Params for NoParams {
    fn param_map(&self) -> Vec<(String, ParamPtr, String)> {
        Vec::new()
    }
}

/// A fresh settings file path in an empty temporary folder.
fn settings_file(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "boreal-gui-tuner-test-{}-{name}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.join("settings.toml")
}

struct Rig {
    h: Harness<'static, BorealUi>,
    bridge: FakeBridge,
    shared: Arc<Shared>,
    path: PathBuf,
}

fn rig_with(name: &str, settings: UserSettings) -> Rig {
    let bridge = FakeBridge::new(&[("clamp_on", 0.0, 0.0), ("ember_on", 0.0, 0.0)]);
    let shared = Arc::new(Shared::default());
    let path = settings_file(name);
    let boreal = BorealUi::new(Box::new(bridge.clone()), shared.clone(), settings)
        .with_settings_path(path.clone());
    let h = window(boreal);
    Rig {
        h,
        bridge,
        shared,
        path,
    }
}

/// A window on `boreal`, two frames in. Each window's clock starts at 0.
fn window(boreal: BorealUi) -> Harness<'static, BorealUi> {
    let mut h = Harness::builder()
        .with_size(vec2(1200.0, 870.0))
        .with_step_dt(DT)
        .build_ui_state(|ui, boreal: &mut BorealUi| boreal.ui(ui), boreal);
    h.run_steps(2);
    h
}

impl Drop for Rig {
    fn drop(&mut self) {
        if let Some(dir) = self.path.parent() {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

fn rig(name: &str) -> Rig {
    rig_with(name, UserSettings::default())
}

fn hit_at(object: &str, name: &str) -> Pos2 {
    let o = &Manifest::embedded().objects[object];
    let [x, y, w, h] = o.hits.iter().find(|h| h.name == name).unwrap().rect;
    pos2(o.x + x + w / 2.0, o.y + y + h / 2.0)
}

/// Screen centre of a lamp, and the size of its lit sprite.
fn lamp_at(object: &str, name: &str) -> (Pos2, egui::Vec2) {
    let manifest = Manifest::embedded();
    let o = &manifest.objects[object];
    let l = o.lamps.iter().find(|l| l.name == name).unwrap();
    let i = manifest.images[&l.on];
    (pos2(o.x + l.cx, o.y + l.cy), vec2(i.w as f32, i.h as f32))
}

impl Rig {
    fn frames(&mut self, n: usize) {
        self.h.run_steps(n);
    }

    /// Five frames: hover, press, release, and two more.
    fn click(&mut self, at: Pos2) {
        self.h.hover_at(at);
        self.h.step();
        self.h.drag_at(at);
        self.h.step();
        self.h.drop_at(at);
        self.h.step();
        self.frames(2);
    }

    /// The pointer moves to `pos`, in the next frame's input. The
    /// harness's own events take a frame each; these share it.
    fn move_to(&mut self, pos: Pos2) {
        self.h.input_mut().events.push(Event::PointerMoved(pos));
    }

    /// A button goes down or up at `pos`, in the next frame's input.
    fn button(&mut self, pos: Pos2, button: PointerButton, pressed: bool) {
        self.h.input_mut().events.push(Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers: Modifiers::NONE,
        });
    }

    fn key(&mut self, key: Key) {
        self.h.key_press(key);
        self.h.step();
        self.frames(1);
    }

    /// The host closes the window and opens a new one on the same
    /// interface; `notify` is whether it says so (`editor_closed`).
    fn reopen(&mut self, notify: bool) {
        if notify {
            self.h.state_mut().editor_closed();
        } else {
            self.h.state_mut().release_textures();
        }
        let spare = BorealUi::new(
            Box::new(FakeBridge::default()),
            Arc::new(Shared::default()),
            UserSettings::default(),
        );
        let old = std::mem::replace(&mut self.h, window(spare));
        self.h = window(old.into_state());
    }

    fn open(&self) -> bool {
        self.shared.tuner_open.load(Ordering::Relaxed)
    }

    fn saved(&self) -> UserSettings {
        UserSettings::load_from(&self.path)
    }

    /// The lit sprite of a lamp is painted this frame, untinted.
    fn lamp_lit(&self, object: &str, name: &str) -> bool {
        self.sprite_painted(object, name, 1.0, |c| c == Color32::WHITE)
    }

    /// The lit sprite of a lamp, `zoom` times its size, painted with a
    /// tint `tint` accepts.
    fn sprite_painted(
        &self,
        object: &str,
        name: &str,
        zoom: f32,
        tint: impl Fn(Color32) -> bool,
    ) -> bool {
        let (center, size) = lamp_at(object, name);
        self.h.output().shapes.iter().any(|s| match &s.shape {
            Shape::Mesh(m) => {
                let r = m.calc_bounds();
                (r.center() - center).length() < 0.01
                    && (r.size() - size * zoom).length() < 0.01
                    && m.vertices.iter().all(|v| tint(v.color))
            }
            _ => false,
        })
    }

    /// The names of the textures painted this frame.
    fn textures(&self) -> Vec<String> {
        let tex = self.h.ctx.tex_manager();
        let tex = tex.read();
        self.h
            .output()
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                Shape::Mesh(m) => tex.meta(m.texture_id).map(|t| t.name.clone()),
                _ => None,
            })
            .collect()
    }

    /// Whether the shade over the scene covers `at`.
    fn shaded(&self, at: Pos2) -> bool {
        self.h.output().shapes.iter().any(|s| match &s.shape {
            Shape::Rect(r) if r.fill == SHADE => r.rect.contains(at),
            Shape::Mesh(m) if m.vertices.iter().all(|v| v.color == SHADE) => {
                m.indices.chunks(3).any(|t| {
                    let [a, b, c] = [0, 1, 2].map(|k| m.vertices[t[k] as usize].pos);
                    let side = |p: Pos2, q: Pos2| (q - p).x * (at - p).y - (q - p).y * (at - p).x;
                    let (d1, d2, d3) = (side(a, b), side(b, c), side(c, a));
                    let neg = d1 < 0.0 || d2 < 0.0 || d3 < 0.0;
                    let pos = d1 > 0.0 || d2 > 0.0 || d3 > 0.0;
                    !(neg && pos)
                })
            }
            _ => false,
        })
    }

    /// Centres of the lit dots of the top bar's display painted this frame,
    /// not the live tuner's beside it.
    fn vfd_dot_centres(&self) -> Vec<Pos2> {
        let bar = &Manifest::embedded().objects["topbar"];
        let vfd = bar.vfd.as_ref().unwrap();
        let [x, y, w, h] = vfd.rect;
        let display = egui::Rect::from_min_size(pos2(bar.x + x, bar.y + y), vec2(w, h));
        self.h
            .output()
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                Shape::Rect(r) if r.fill == vfd.color => Some(r.rect.center()),
                _ => None,
            })
            .filter(|&dot| display.contains(dot))
            .collect()
    }

    /// Lit dots of the top bar's display painted this frame.
    fn vfd_dots(&self) -> usize {
        self.vfd_dot_centres().len()
    }

    /// The rectangles painted this frame inside `area`, back to front:
    /// each with its colour, the blurred ones (glows) left out.
    fn rects_in(&self, area: Rect) -> Vec<(Rect, Color32)> {
        let shapes = self.h.output().shapes.iter();
        shapes
            .filter_map(|s| match &s.shape {
                Shape::Rect(r) if r.blur_width == 0.0 && area.contains_rect(r.rect) => {
                    Some((r.rect, r.fill))
                }
                _ => None,
            })
            .collect()
    }

    /// What the live tuner says, read back from its lit dots.
    fn live_text(&self) -> String {
        let tuner = &Manifest::embedded().objects["live_tuner"];
        let layout = tuner.vfd.as_ref().unwrap();
        let [x, y, w, h] = layout.rect;
        let area = Rect::from_min_size(pos2(tuner.x + x, tuner.y + y), vec2(w, h));
        let origin = pos2(tuner.x + layout.origin[0], tuner.y + layout.origin[1]);
        let mut cells: Vec<[u8; vfd::ROWS]> = Vec::new();
        for (dot, fill) in self.rects_in(area) {
            if fill != layout.color {
                continue;
            }
            let at = dot.min - origin;
            let pitch = layout.dot + layout.gap;
            // The dots are on whole pixels, up to half a one away.
            let cell = ((at.x + pitch / 2.0) / layout.cell_w) as usize;
            let col = ((at.x - cell as f32 * layout.cell_w) / pitch).round() as usize;
            let row = (at.y / pitch).round() as usize;
            cells.resize(cells.len().max(cell + 1), [0; vfd::ROWS]);
            cells[cell][row] |= 1 << (vfd::COLS - 1 - col);
        }
        let known = |rows: &[u8; vfd::ROWS]| {
            "ABCDEFG#-0123456789"
                .chars()
                .find(|&c| vfd::glyph(c) == Some(rows))
                .unwrap_or('?')
        };
        cells.iter().map(known).collect()
    }

    /// The live tuner's 15 segments, left to right.
    fn live_strip(&self) -> Vec<(Rect, Color32)> {
        // Right of three characters.
        let area = Rect::from_min_max(pos2(620.0, 12.0), pos2(760.0, 45.0));
        self.rects_in(area)
    }

    /// Its lit segments, -7..=7.
    fn live_segments(&self) -> Vec<i8> {
        let strip = self.live_strip();
        assert_eq!(strip.len(), 15);
        let lit = strip.iter().enumerate().filter(|(_, s)| s.1.is_opaque());
        lit.map(|(i, _)| i as i8 - 7).collect()
    }

    /// The lamps of the TN-1 `object` lit this frame, in the manifest's
    /// order; not the big one's plugs.
    fn lit_lamps(&self, object: &str) -> Vec<&'static str> {
        self.lamps_painted(object, |c| c == Color32::WHITE)
    }

    /// The same, painted with a tint `tint` accepts.
    fn lamps_painted(&self, object: &str, tint: impl Fn(Color32) -> bool) -> Vec<&'static str> {
        let lamps = Manifest::embedded().objects[object].lamps.iter();
        lamps
            .map(|l| l.name.as_str())
            .filter(|n| !n.starts_with("plug_") && self.sprite_painted(object, n, 1.0, &tint))
            .collect()
    }
}

fn mode_led(index: usize) -> i8 {
    Manifest::embedded().objects["tn1_big"].modes[index].led
}

#[test]
fn mode_button_cycles() {
    let mut r = rig("mode");
    r.shared.tuner_open.store(true, Ordering::Relaxed);
    r.shared.tuner_hz.store(81.5);
    r.frames(180);
    assert_eq!(r.h.state().settings().tuner_mode, 13);
    let meter_leds = r.h.state().tuner_lights().leds.clone();
    assert!(!meter_leds.is_empty());

    // From the default (chromatic ♭0, the last), round the 12 modes.
    for want in (0..=10).chain([13]) {
        r.click(hit_at("tn1_big", "mode"));
        assert_eq!(usize::from(r.h.state().settings().tuner_mode), want);
        assert_eq!(usize::from(r.saved().tuner_mode), want, "saved");
        // The chosen mode's LED, alone, for two seconds.
        let lights = r.h.state().tuner_lights();
        assert_eq!(lights.leds, [mode_led(want)], "mode {want}");
        assert!(!lights.flat_arrow && !lights.sharp_arrow);
        let led = format!("led_{}", mode_led(want));
        assert!(r.lamp_lit("tn1_big", &led), "{led}");
    }
    assert_eq!(r.h.state().settings().tuner_mode, 13);
    // Two frames have passed since the click; two seconds after it, the
    // meter.
    r.frames(114);
    assert_eq!(r.h.state().tuner_lights().leds, [mode_led(13)]);
    r.frames(6);
    assert_eq!(r.h.state().tuner_lights().leds, meter_leds);
}

#[test]
fn meter_button_toggles() {
    let mut r = rig("meter");
    r.shared.tuner_open.store(true, Ordering::Relaxed);
    r.frames(1);
    assert_eq!(r.h.state().settings().tuner_meter, Meter::Cent);
    r.click(hit_at("tn1_big", "stream_cent"));
    assert_eq!(r.h.state().settings().tuner_meter, Meter::Stream);
    assert_eq!(r.saved().tuner_meter, Meter::Stream);
    r.click(hit_at("tn1_big", "stream_cent"));
    assert_eq!(r.h.state().settings().tuner_meter, Meter::Cent);
    assert_eq!(r.saved().tuner_meter, Meter::Cent);
}

/// A press and its release in one frame (a fast click, or a slow frame).
#[test]
fn meter_button_takes_a_click_within_one_frame() {
    let mut r = rig("meter_fast");
    r.shared.tuner_open.store(true, Ordering::Relaxed);
    r.frames(2);
    let at = hit_at("tn1_big", "stream_cent");
    r.move_to(at);
    r.h.step();
    for want in [Meter::Stream, Meter::Cent] {
        r.button(at, PointerButton::Primary, true);
        r.button(at, PointerButton::Primary, false);
        r.h.step();
        r.frames(3);
        assert_eq!(r.h.state().settings().tuner_meter, want);
        assert_eq!(r.saved().tuner_meter, want);
    }
    assert!(!r.h.state().tuner_bright());
}

/// Only the primary button acts, as on the other buttons.
#[test]
fn meter_button_ignores_the_other_buttons() {
    let mut r = rig("meter_right");
    r.shared.tuner_open.store(true, Ordering::Relaxed);
    r.frames(2);
    let at = hit_at("tn1_big", "stream_cent");
    r.move_to(at);
    r.h.step();
    for button in [PointerButton::Secondary, PointerButton::Middle] {
        for held in [0, 1, 130] {
            r.button(at, button, true);
            r.frames(held);
            r.button(at, button, false);
            r.h.step();
            r.frames(2);
            assert_eq!(
                r.h.state().settings().tuner_meter,
                Meter::Cent,
                "{button:?} {held}"
            );
            assert!(!r.h.state().tuner_bright(), "{button:?} {held}");
        }
    }
}

/// A press that leaves the button is given up: neither the display nor the
/// brightness, even if it comes back.
#[test]
fn meter_button_gives_up_a_press_dragged_off() {
    let mut r = rig("meter_off");
    r.shared.tuner_open.store(true, Ordering::Relaxed);
    r.frames(2);
    let at = hit_at("tn1_big", "stream_cent");
    let off = at + vec2(0.0, 120.0);
    for (back, wait) in [(false, 3), (false, 130), (true, 3), (true, 130)] {
        r.move_to(at);
        r.h.step();
        r.button(at, PointerButton::Primary, true);
        r.frames(3);
        r.move_to(off);
        r.frames(3);
        let end = if back { at } else { off };
        r.move_to(end);
        r.frames(wait);
        r.button(end, PointerButton::Primary, false);
        r.h.step();
        r.frames(2);
        assert_eq!(
            r.h.state().settings().tuner_meter,
            Meter::Cent,
            "{back} {wait}"
        );
        assert!(!r.h.state().tuner_bright(), "{back} {wait}");
        assert!(r.open());
    }
    // Moved off and released within one frame.
    r.move_to(at);
    r.h.step();
    r.button(at, PointerButton::Primary, true);
    r.frames(3);
    r.move_to(off);
    r.button(off, PointerButton::Primary, false);
    r.h.step();
    r.frames(2);
    assert_eq!(r.h.state().settings().tuner_meter, Meter::Cent);
    // The next click acts.
    r.click(at);
    assert_eq!(r.h.state().settings().tuner_meter, Meter::Stream);
}

#[test]
fn pitch_buttons() {
    let mut r = rig("pitch");
    r.shared.tuner_open.store(true, Ordering::Relaxed);
    r.shared.tuner_hz.store(82.41);
    r.frames(CONFIRM_FRAMES);
    assert_eq!(r.h.state().vfd_text(), "INIT");
    assert_eq!(r.h.state().tuner_lights().glyph, Some('E'));

    r.click(hit_at("tn1_big", "pitch_up"));
    assert_eq!(r.h.state().settings().a4_hz, 441.0);
    assert_eq!(r.saved().a4_hz, 441.0);
    assert_eq!(r.h.state().vfd_text(), "A4 441HZ");
    assert_eq!(
        r.vfd_dots(),
        boreal_gui::vfd::lit_dots("A4 441HZ"),
        "the display shows it"
    );
    assert_eq!(r.h.state().tuner_lights().glyph, Some('1'));
    assert!(!r.h.state().tuner_lights().sharp);
    // The display is not under the shade (rule R40), the scene is.
    let dots = r.vfd_dot_centres();
    assert_eq!(dots.len(), boreal_gui::vfd::lit_dots("A4 441HZ"));
    for dot in dots {
        assert!(!r.shaded(dot), "{dot:?} is shaded");
    }
    assert!(r.shaded(hit_at("clamp", "treadle")));
    assert!(r.shaded(hit_at("topbar", "fork")));
    // 1.5 s after the click (two frames ago), the display's own text.
    r.frames(84);
    assert_eq!(r.h.state().vfd_text(), "A4 441HZ");
    r.frames(6);
    assert_eq!(r.h.state().vfd_text(), "INIT");
    assert_eq!(r.vfd_dots(), boreal_gui::vfd::lit_dots("INIT"));
    assert_eq!(r.h.state().tuner_lights().glyph, Some('E'));

    r.click(hit_at("tn1_big", "pitch_down"));
    assert_eq!(r.h.state().settings().a4_hz, 440.0);
    assert_eq!(r.h.state().vfd_text(), "A4 440HZ");
    assert_eq!(r.h.state().tuner_lights().glyph, Some('0'));

    // The ends of the range.
    for (a4, zone, digit) in [(446.0, "pitch_up", '6'), (432.0, "pitch_down", '2')] {
        let settings = UserSettings {
            a4_hz: a4,
            ..UserSettings::default()
        };
        let mut r = rig_with("pitch-ends", settings);
        r.shared.tuner_open.store(true, Ordering::Relaxed);
        r.frames(1);
        r.click(hit_at("tn1_big", zone));
        assert_eq!(r.h.state().settings().a4_hz, a4);
        assert_eq!(r.h.state().tuner_lights().glyph, Some(digit));
        assert_eq!(r.h.state().vfd_text(), format!("A4 {a4}HZ"));
    }
}

/// Through the window: shown, held for a second, then dark.
#[test]
fn tuner_holds_in_the_window() {
    let mut r = rig("hold");
    r.shared.tuner_open.store(true, Ordering::Relaxed);
    r.shared.tuner_hz.store(81.5);
    r.frames(60);
    assert_eq!(r.h.state().tuner_lights().glyph, Some('E'));
    assert!(r.lamp_lit("tn1_big", "flat_arrow"));
    r.shared.tuner_hz.store(0.0);
    r.frames(54);
    assert_eq!(r.h.state().tuner_lights().glyph, Some('E'));
    r.frames(12);
    let lights = r.h.state().tuner_lights();
    assert_eq!(lights.glyph, None);
    assert!(lights.leds.is_empty());
    assert!(!lights.flat_arrow && !lights.sharp_arrow);
    for seg in ["seg_a", "seg_b", "seg_g", "sharp", "flat_arrow"] {
        assert!(!r.lamp_lit("tn1_big", seg), "{seg}");
    }
    // CHECK stays lit while the tuner is open.
    assert!(r.lamp_lit("tn1_big", "check"));
}

#[test]
fn tuner_opens_and_mutes() {
    let mut r = rig("open");
    assert!(!r.open());
    assert!(!r.lamp_lit("tn1", "check"));

    // The floor pedal opens it; the big view's own pedal closes it.
    r.click(hit_at("tn1", "pedal"));
    assert!(r.open());
    assert!(r.lamp_lit("tn1", "check"), "the floor CHECK LED");
    assert!(r.lamp_lit("tn1_big", "check"));
    r.click(hit_at("tn1_big", "pedal"));
    assert!(!r.open());
    assert!(!r.lamp_lit("tn1", "check"));
    assert!(!r.lamp_lit("tn1_big", "check"));

    // So does the floor pedal's face, where the note shows.
    r.click(lamp_at("tn1", "seg_g").0);
    assert!(r.open());
    r.click(hit_at("tn1_big", "pedal"));
    assert!(!r.open());

    // The fork and `T` toggle it.
    r.click(hit_at("topbar", "fork"));
    assert!(r.open());
    r.click(hit_at("topbar", "fork"));
    assert!(!r.open());
    r.key(Key::T);
    assert!(r.open());
    r.key(Key::T);
    assert!(!r.open());

    // Escape closes it, and does nothing when it is closed.
    r.key(Key::T);
    r.key(Key::Escape);
    assert!(!r.open());
    r.key(Key::Escape);
    assert!(!r.open());

    // A click on the big pedal's body away from its buttons does nothing.
    r.key(Key::T);
    r.bridge.clear_calls();
    let big = &Manifest::embedded().objects["tn1_big"];
    r.click(pos2(big.x + 20.0, big.y + 250.0));
    assert!(r.open());
    // The wheel over a knob below does not turn it.
    let clamp = &Manifest::embedded().objects["clamp"];
    let thresh = clamp.knobs.iter().find(|k| k.label == "THRESH").unwrap();
    r.h.hover_at(pos2(clamp.x + thresh.cx, clamp.y + thresh.cy));
    r.h.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: vec2(0.0, 3.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: egui::Modifiers::NONE,
    });
    r.frames(10);
    assert!(r.bridge.calls().is_empty(), "{:?}", r.bridge.calls());
    // A click outside it closes it, and does not reach the scene below.
    r.bridge.clear_calls();
    r.click(hit_at("clamp", "treadle"));
    assert!(!r.open());
    assert!(
        !r.bridge
            .calls()
            .contains(&Call::Set("clamp_on".into(), 1.0)),
        "{:?}",
        r.bridge.calls()
    );
    // Closed, the scene takes clicks again.
    r.click(hit_at("clamp", "treadle"));
    assert!(
        r.bridge
            .calls()
            .contains(&Call::Set("clamp_on".into(), 1.0))
    );

    // The window closes while the tuner is open: the output is not left
    // muted.
    let shared = Arc::new(Shared::default());
    let mut app = BorealApp::new(
        Arc::new(NoParams),
        shared.clone(),
        UserSettings::default(),
        None,
    );
    shared.tuner_open.store(true, Ordering::Relaxed);
    app.editor_closed();
    assert!(!shared.tuner_open.load(Ordering::Relaxed));
}

/// The host stops calling the plugin with a note held: the open tuner goes
/// dark, as when the note ends.
#[test]
fn tuner_goes_dark_when_the_host_stops() {
    let mut r = rig("stopped");
    r.shared.tuner_open.store(true, Ordering::Relaxed);
    let note = Reading {
        freq_hz: 110.0,
        clarity: 1.0,
    };
    for _ in 0..60 {
        r.shared.publish(512, (0.1, 0.1), 0.1, Some(note));
        r.frames(1);
    }
    assert_eq!(r.h.state().tuner_lights().glyph, Some('A'));
    // 0.2 s, the tuner's own second of hold, and a frame.
    r.frames(80);
    assert_eq!(*r.h.state().tuner_lights(), Lights::default());
}

/// STREAM / CENT held two seconds: high brightness, the display kept; a
/// shorter press switches the display on release, the brightness kept.
/// Not saved; a new plugin starts at normal brightness.
#[test]
fn long_press_brightness() {
    let mut r = rig("bright");
    r.shared.tuner_open.store(true, Ordering::Relaxed);
    r.shared.tuner_hz.store(81.5);
    r.frames(60);
    assert!(!r.h.state().tuner_bright());
    let at = hit_at("tn1_big", "stream_cent");
    r.h.hover_at(at);
    r.h.step();

    // Held: at 1.9 s nothing yet; at 2.0 s bright, while still held.
    r.h.drag_at(at);
    r.h.step();
    r.frames(113);
    assert!(!r.h.state().tuner_bright());
    r.frames(7);
    assert!(r.h.state().tuner_bright());
    assert_eq!(r.h.state().settings().tuner_meter, Meter::Cent);
    r.h.drop_at(at);
    r.h.step();
    r.frames(2);
    assert!(r.h.state().tuner_bright());
    assert_eq!(
        r.h.state().settings().tuner_meter,
        Meter::Cent,
        "never both"
    );
    assert!(!r.path.exists(), "nothing to save");

    // Bright: the lit LED's halo 1.6 times as large, the unlit ones show a
    // little.
    let lit = format!("led_{}", r.h.state().tuner_lights().leds[0]);
    assert!(r.lamp_lit("tn1_big", &lit));
    assert!(r.sprite_painted("tn1_big", &lit, 1.6, |c| c.a() < 255));
    assert!(r.sprite_painted("tn1_big", "led_10", 1.0, |c| c.a() < 255));
    assert!(!r.lamp_lit("tn1_big", "led_10"));

    // A short press: the display switches on release, the brightness stays.
    r.h.drag_at(at);
    r.h.step();
    r.frames(17);
    assert_eq!(
        r.h.state().settings().tuner_meter,
        Meter::Cent,
        "on release"
    );
    r.h.drop_at(at);
    r.h.step();
    r.frames(2);
    assert_eq!(r.h.state().settings().tuner_meter, Meter::Stream);
    assert_eq!(r.saved().tuner_meter, Meter::Stream);
    assert!(r.h.state().tuner_bright());

    // Held again: back to normal.
    r.h.drag_at(at);
    r.h.step();
    r.frames(121);
    r.h.drop_at(at);
    r.h.step();
    r.frames(2);
    assert!(!r.h.state().tuner_bright());
    assert_eq!(r.h.state().settings().tuner_meter, Meter::Stream);
    assert!(!r.sprite_painted("tn1_big", "led_10", 1.0, |c| c.a() < 255));

    // Bright again, then the plugin is loaded anew: normal.
    r.h.drag_at(at);
    r.h.step();
    r.frames(121);
    r.h.drop_at(at);
    r.h.step();
    assert!(r.h.state().tuner_bright());
    let text = std::fs::read_to_string(&r.path).unwrap();
    assert!(!text.contains("bright"), "{text}");
    let fresh = BorealUi::new(
        Box::new(FakeBridge::default()),
        Arc::new(Shared::default()),
        r.saved(),
    );
    assert!(!fresh.tuner_bright());
}

/// A click on a jack moves the TN-1's cable there (rule R42): BYPASS lets
/// the sound through while the tuner is open. Saved, and the cables layer
/// shows the plug in that jack.
#[test]
fn bypass_jack_click() {
    let mut r = rig("jack");
    assert_eq!(r.h.state().settings().tuner_output, TunerOutput::Output);
    assert!(!r.shared.tuner_bypass.load(Ordering::Relaxed));
    let layers = |r: &Rig| {
        let t = r.textures();
        (
            t.iter().any(|n| n == "floor_cables"),
            t.iter().any(|n| n == "floor_cables_bypass"),
        )
    };
    assert_eq!(layers(&r), (true, false));

    r.click(hit_at("tn1", "jack_bypass"));
    assert_eq!(r.h.state().settings().tuner_output, TunerOutput::Bypass);
    assert_eq!(r.saved().tuner_output, TunerOutput::Bypass);
    assert!(r.shared.tuner_bypass.load(Ordering::Relaxed));
    assert_eq!(layers(&r), (false, true));
    assert!(!r.open(), "the jack does not open the tuner");

    r.click(hit_at("tn1", "jack_output"));
    assert_eq!(r.h.state().settings().tuner_output, TunerOutput::Output);
    assert_eq!(r.saved().tuner_output, TunerOutput::Output);
    assert!(!r.shared.tuner_bypass.load(Ordering::Relaxed));
    assert_eq!(layers(&r), (true, false));

    // Open, the big pedal shows its plug in the chosen jack, and its jacks
    // move it too, without closing it.
    r.key(Key::T);
    assert!(r.lamp_lit("tn1_big", "plug_output"));
    assert!(!r.lamp_lit("tn1_big", "plug_bypass"));
    r.click(hit_at("tn1_big", "jack_bypass"));
    assert!(r.open());
    assert_eq!(r.h.state().settings().tuner_output, TunerOutput::Bypass);
    assert!(r.shared.tuner_bypass.load(Ordering::Relaxed));
    assert!(r.lamp_lit("tn1_big", "plug_bypass"));
    assert!(!r.lamp_lit("tn1_big", "plug_output"));
    r.click(hit_at("tn1_big", "jack_output"));
    assert!(r.open());
    assert_eq!(r.h.state().settings().tuner_output, TunerOutput::Output);

    // The settings' choice reaches the audio thread when the interface
    // starts.
    let shared = Arc::new(Shared::default());
    let settings = UserSettings {
        tuner_output: TunerOutput::Bypass,
        ..UserSettings::default()
    };
    let _ui = BorealUi::new(Box::new(FakeBridge::default()), shared.clone(), settings);
    assert!(shared.tuner_bypass.load(Ordering::Relaxed));
}

/// A new window's clock starts again at 0: a PITCH or MODE display that
/// was running when the window closed does not come back in the next one.
#[test]
fn tuner_forgets_its_timers_when_the_window_closes() {
    for notify in [true, false] {
        let mut r = rig(if notify { "reopen" } else { "reopen-silent" });
        // Five seconds in, the tuner open on a note; MODE then PITCH ▼.
        r.frames(300);
        r.shared.tuner_open.store(true, Ordering::Relaxed);
        r.shared.tuner_hz.store(82.41);
        r.frames(CONFIRM_FRAMES);
        r.click(hit_at("tn1_big", "mode"));
        r.click(hit_at("tn1_big", "pitch_down"));
        assert_eq!(r.h.state().vfd_text(), "A4 439HZ");
        assert_eq!(r.h.state().tuner_lights().glyph, Some('9'));
        assert_eq!(r.h.state().tuner_lights().leds, [mode_led(0)]);

        // Closed and opened again within the second.
        r.reopen(notify);
        assert_eq!(r.h.state().vfd_text(), "INIT", "notify: {notify}");
        assert_eq!(r.open(), !notify, "editor_closed closes the tuner");
        r.shared.tuner_open.store(true, Ordering::Relaxed);
        r.frames(CONFIRM_FRAMES);
        // The note in the new mode (bass ♭3), not the A4 digit, and the
        // meter, not the mode's LED.
        let want = read(82.41, 439.0, TunerMode::ALL[0]).unwrap();
        let lights = r.h.state().tuner_lights();
        assert_eq!(lights.glyph, Some(want.glyph), "notify: {notify}");
        assert_ne!(lights.glyph, Some('9'));
        assert!(!lights.leds.is_empty());
        assert_ne!(lights.leds, [mode_led(0)], "notify: {notify}");
        assert_eq!(r.h.state().settings().a4_hz, 439.0);
    }
}

/// Escape is the tuner's only while it is open; `T` is not taken from a
/// text field.
#[test]
fn keys_are_taken_only_when_they_act() {
    struct Window {
        boreal: BorealUi,
        text: String,
        focus: bool,
        escape_left: bool,
    }
    let shared = Arc::new(Shared::default());
    let boreal = BorealUi::new(
        Box::new(FakeBridge::default()),
        shared.clone(),
        UserSettings::default(),
    )
    .with_settings_path(PathBuf::from("unused.toml"));
    let state = Window {
        boreal,
        text: String::new(),
        focus: false,
        escape_left: false,
    };
    let mut h = Harness::builder()
        .with_size(vec2(1200.0, 870.0))
        .with_accessibility_check(false)
        .build_ui_state(
            |ui, w: &mut Window| {
                w.boreal.ui(ui);
                w.escape_left |= ui.input(|i| i.key_pressed(Key::Escape));
                let field = egui::Rect::from_min_size(pos2(600.0, 700.0), vec2(200.0, 20.0));
                let r = ui.put(field, egui::TextEdit::singleline(&mut w.text));
                if std::mem::take(&mut w.focus) {
                    r.request_focus();
                }
            },
            state,
        );
    h.run_steps(2);
    let open = || shared.tuner_open.load(Ordering::Relaxed);

    // Closed: Escape is left for others.
    h.key_press(Key::Escape);
    h.run_steps(2);
    assert!(h.state().escape_left);
    // Open: Escape closes it and is taken.
    h.state_mut().escape_left = false;
    shared.tuner_open.store(true, Ordering::Relaxed);
    h.run_steps(2);
    h.key_press(Key::Escape);
    h.run_steps(2);
    assert!(!open());
    assert!(!h.state().escape_left);

    // A text field has the focus: `T` is typing, not the tuner.
    h.state_mut().focus = true;
    h.run_steps(2);
    h.key_press(Key::T);
    h.run_steps(2);
    assert!(!open());
}

/// Reduced motion: the cent display, the deviation at once.
#[test]
fn reduced_motion_shows_cents_at_once() {
    let mut s = MeterState::default();
    s.jump(Some(&off_by(-14.0)));
    assert_eq!(s.lit(), [-3]);
    assert_eq!(s.arrows(), (true, false));
    s.jump(Some(&off_by(1.0)));
    assert_eq!(s.lit(), [-1, 0, 1]);
    s.jump(None);
    assert!(s.lit().is_empty());
}

// --------------------------------------------------------- the live tuner

/// D2 and, on the 7-segment display, its lower case `d`.
const D2: f32 = 73.416;
const D_SEGS: [&str; 5] = ["seg_b", "seg_c", "seg_d", "seg_e", "seg_g"];

/// The TN-1 closed: the note is on the top bar's display and on the small
/// pedal all the same, and the sound is not muted.
#[test]
fn live_tuner_reads_while_closed() {
    let mut r = rig("live");
    assert_eq!(r.live_text(), "--");
    assert!(r.live_segments().is_empty());
    assert!(r.lit_lamps("tn1").is_empty());

    r.shared.tuner_hz.store(D2);
    r.frames(CONFIRM_FRAMES - 1);
    assert_eq!(r.live_text(), "--", "not confirmed yet");
    assert!(r.lit_lamps("tn1").is_empty());
    r.frames(1);
    assert_eq!(r.live_text(), "D2");
    assert_eq!(r.live_segments(), [0]);
    let mut want = vec!["check", "flat_arrow", "sharp_arrow"];
    want.extend(["led_-1", "led_0", "led_1"]);
    want.extend(D_SEGS);
    assert_eq!(r.lit_lamps("tn1"), want);
    assert!(!r.open(), "the sound stays on");
    assert!(r.lit_lamps("tn1_big").is_empty());

    // 14 cents flat, once the pedal's needle has settled.
    r.shared.tuner_hz.store(detuned(D2, -14.0));
    r.frames(180);
    assert_eq!(r.live_text(), "D2");
    assert_eq!(r.live_segments(), [-2]);
    let mut want = vec!["check", "flat_arrow", "led_-3"];
    want.extend(D_SEGS);
    assert_eq!(r.lit_lamps("tn1"), want);

    // A sharp: F#3, 30 cents high.
    r.shared.tuner_hz.store(detuned(185.0, 30.0));
    r.frames(180);
    assert_eq!(r.live_text(), "F#3");
    assert_eq!(r.live_segments(), [4]);
    let want = [
        "check",
        "sharp_arrow",
        "led_6",
        "seg_a",
        "seg_e",
        "seg_f",
        "seg_g",
        "sharp",
    ];
    assert_eq!(r.lit_lamps("tn1"), want);
}

/// The bar and the small pedal read the pitch with the user's A4 and mode.
#[test]
fn live_tuner_reads_with_the_settings() {
    let settings = |a4_hz, tuner_mode| UserSettings {
        a4_hz,
        tuner_mode,
        ..UserSettings::default()
    };
    for (settings, hz, text, segments, arrows) in [
        // 432 Hz: the A itself, or 32 cents flat of 440 Hz.
        (settings(432.0, 13), 432.0, "A4", [0], (true, true)),
        (settings(440.0, 13), 432.0, "A4", [-4], (true, false)),
        // 85 Hz: a low F, or the guitar's string 6 half a semitone high.
        (settings(440.0, 13), 85.0, "F2", [-6], (true, false)),
        (settings(440.0, 10), 85.0, "E2", [7], (false, true)),
    ] {
        let mut r = rig_with("live-settings", settings);
        r.shared.tuner_hz.store(hz);
        r.frames(60);
        assert_eq!(r.live_text(), text, "{hz} Hz");
        assert_eq!(r.live_segments(), segments, "{hz} Hz");
        let lit = |name| r.lamp_lit("tn1", name);
        assert_eq!((lit("flat_arrow"), lit("sharp_arrow")), arrows, "{hz} Hz");
    }
}

/// The strip as the approved mockup draws it: amber near, red far, green
/// and 6 px taller in the centre; the 14 others at 16 %.
#[test]
fn live_tuner_strip_colours() {
    let green = Color32::from_rgb(0x53, 0xf2, 0xa8);
    let amber = Color32::from_rgb(0xff, 0xb5, 0x2e);
    let red = Color32::from_rgb(0xff, 0x4b, 0x3e);
    let mut r = rig("strip");
    r.shared.tuner_hz.store(D2);
    r.frames(CONFIRM_FRAMES);
    for (cents, lit) in [(0.0, 7), (-14.0, 5), (14.0, 9), (-22.0, 4), (49.0, 14)] {
        r.shared.tuner_hz.store(detuned(D2, cents));
        r.frames(1);
        let strip = r.live_strip();
        assert_eq!(strip.len(), 15);
        for (i, (rect, fill)) in strip.into_iter().enumerate() {
            let colour = match i.abs_diff(7) {
                0 => green,
                1 | 2 => amber,
                _ => red,
            };
            let want = if i == lit {
                colour
            } else {
                colour.gamma_multiply(0.16)
            };
            assert_eq!(fill, want, "{cents} cents, segment {i}");
            let height = if i == 7 { 16.0 } else { 10.0 };
            assert!(near(rect.height(), height, 0.01), "{i}: {rect:?}");
            assert!(near(rect.width(), 4.6, 0.01), "{i}: {rect:?}");
            assert!(near(rect.center().y, 28.0, 0.01), "{i}: {rect:?}");
            assert!(near(rect.left(), 623.0 + 8.6 * i as f32, 0.01), "{rect:?}");
        }
    }
}

/// On both displays, at each window size with snapped dots, the dots are all
/// as large, with a pixel or more between neighbours: dots that touch make
/// a bar of a stroke, and a blot of a `#`. At 100 % some have to touch: dots
/// of 2 px every 2.8 px leave one pair of columns and one of rows without a
/// pixel between them.
#[test]
fn dots_are_even_and_apart() {
    let bar = &Manifest::embedded().objects["topbar"];
    let [x, y, w, h] = bar.vfd.as_ref().unwrap().rect;
    let displays = [
        ("INIT", Rect::from_min_size(pos2(x, y), vec2(w, h))),
        (
            "F#3",
            Rect::from_min_max(pos2(552.0, 11.0), pos2(622.0, 45.0)),
        ),
    ];
    for ppp in [1.0, 1.25, 1.5, 2.0] {
        let mut r = rig("dots");
        r.h.set_pixels_per_point(ppp);
        r.shared.tuner_hz.store(185.0);
        r.frames(2 + CONFIRM_FRAMES);
        assert_eq!(r.h.ctx.pixels_per_point(), ppp);
        assert_eq!(r.h.state().vfd_text(), "INIT");
        assert_eq!(r.live_text(), "F#3");
        for (text, display) in displays {
            // As egui draws them, in pixels.
            let dots: Vec<Rect> = r
                .rects_in(display)
                .into_iter()
                .map(|(dot, _)| dot.round_to_pixels(ppp) * ppp)
                .filter(|dot| dot.width() < 10.0)
                .collect();
            let chars = text.chars().count();
            assert_eq!(dots.len(), chars * vfd::ROWS * vfd::COLS, "{text} at {ppp}");
            let side = (2.2 * ppp).floor();
            for dot in &dots {
                let even = (dot.size() - vec2(side, side)).length() < 0.01;
                assert!(even, "{text} at {ppp}: {dot:?}");
            }
            // The space between neighbours, along one axis.
            let gaps = |min: fn(&Rect) -> f32| {
                let mut at: Vec<i32> = dots.iter().map(|d| min(d).round() as i32).collect();
                at.sort_unstable();
                at.dedup();
                let gaps = at.windows(2).map(|p| p[1] - p[0] - side as i32);
                gaps.collect::<Vec<_>>()
            };
            let (columns, rows) = (gaps(|d| d.min.x), gaps(|d| d.min.y));
            assert_eq!(columns.len(), chars * vfd::COLS - 1);
            assert_eq!(rows.len(), vfd::ROWS - 1);
            let least = if ppp < 1.25 { 0 } else { 1 };
            assert!(
                columns.iter().chain(&rows).all(|&gap| gap >= least),
                "{text} at {ppp}: columns {columns:?}, rows {rows:?}"
            );
        }
    }
}

/// The note goes: it stays a second, then the display shows `--` and the
/// small pedal is dark.
#[test]
fn live_tuner_goes_blank() {
    let mut r = rig("blank");
    r.shared.tuner_hz.store(D2);
    r.frames(120);
    r.shared.tuner_hz.store(0.0);
    r.frames(54);
    assert_eq!(r.live_text(), "D2", "at 0.9 s");
    assert_eq!(r.live_segments(), [0]);
    assert!(r.lamp_lit("tn1", "check") && r.lamp_lit("tn1", "seg_d"));
    r.frames(18);
    assert_eq!(r.live_text(), "--", "at 1.2 s");
    assert!(r.live_segments().is_empty());
    assert!(r.lit_lamps("tn1").is_empty());
}

/// The host stops calling the plugin with a note held: 0.2 s, then the
/// second of hold.
#[test]
fn live_tuner_dark_when_the_host_stops() {
    let mut r = rig("live-stopped");
    let note = Reading {
        freq_hz: D2,
        clarity: 1.0,
    };
    for _ in 0..60 {
        r.shared.publish(512, (0.1, 0.1), 0.1, Some(note));
        r.frames(1);
    }
    r.frames(66);
    assert_eq!(r.live_text(), "D2", "at 1.1 s");
    r.frames(14);
    assert_eq!(r.live_text(), "--", "at 1.33 s");
    assert!(r.live_segments().is_empty());
    assert!(r.lit_lamps("tn1").is_empty());
}

/// A window opened again shows nothing of the last one; the settings panel
/// does not stop the live tuner.
#[test]
fn live_tuner_survives_reopen() {
    for notify in [true, false] {
        let mut r = rig(if notify { "live-reopen" } else { "live-silent" });
        r.shared.tuner_hz.store(D2);
        r.frames(60);
        assert_eq!(r.live_text(), "D2");
        r.shared.tuner_hz.store(0.0);
        if notify {
            r.h.state_mut().editor_closed();
        }
        r.h.state_mut().release_textures();
        // The new window's first frames.
        let spare = window(BorealUi::new(
            Box::new(FakeBridge::default()),
            Arc::new(Shared::default()),
            UserSettings::default(),
        ));
        let boreal = std::mem::replace(&mut r.h, spare).into_state();
        r.h = Harness::builder()
            .with_size(vec2(1200.0, 870.0))
            .with_step_dt(DT)
            .with_max_steps(1)
            .build_ui_state(|ui, boreal: &mut BorealUi| boreal.ui(ui), boreal);
        assert_eq!(r.live_text(), "--", "notify: {notify}");
        assert!(r.lit_lamps("tn1").is_empty());

        r.h.state_mut().open_settings();
        r.shared.tuner_hz.store(D2);
        r.frames(CONFIRM_FRAMES);
        assert!(r.h.state().settings_open());
        assert_eq!(r.live_text(), "D2");
        r.shared.tuner_hz.store(110.0);
        r.frames(CONFIRM_FRAMES);
        assert_eq!(r.live_text(), "A2");
        assert!(!r.open());
    }
}

/// The host stopped on a note before the window opened, for the first time or
/// again: its last pitch is still published, and is not shown. The host back,
/// the note is.
#[test]
fn a_window_opened_after_the_host_stopped_is_dark() {
    let play = |r: &Rig, blocks: usize| {
        let note = Reading {
            freq_hz: D2,
            clarity: 1.0,
        };
        for _ in 0..blocks {
            r.shared.publish(512, (0.1, 0.1), 0.1, Some(note));
        }
    };
    let blank = |r: &mut Rig, when: &str| {
        for frame in 0..90 {
            r.frames(1);
            assert_eq!(r.live_text(), "--", "{when}, frame {frame}");
            assert!(r.lit_lamps("tn1").is_empty(), "{when}, frame {frame}");
        }
        for _ in 0..CONFIRM_FRAMES {
            play(r, 1);
            r.frames(1);
        }
        assert_eq!(r.live_text(), "D2", "{when}: the host plays again");
    };
    // The first window on this plugin.
    let mut r = rig("stale");
    play(&r, 100);
    let boreal = BorealUi::new(
        Box::new(r.bridge.clone()),
        r.shared.clone(),
        UserSettings::default(),
    )
    .with_settings_path(r.path.clone());
    r.h = window(boreal);
    blank(&mut r, "first window");
    // Another one, told of or not; the host went on in between.
    for notify in [true, false] {
        if notify {
            r.h.state_mut().editor_closed();
        }
        play(&r, 100);
        r.reopen(notify);
        blank(
            &mut r,
            if notify {
                "reopened"
            } else {
                "reopened, unsaid"
            },
        );
    }
}

/// Opened during a note, the big TN-1 shows it in the first frame that
/// draws the pedal (it fades in), its needle where the small one's was; so
/// it does within the second of hold.
#[test]
fn opening_keeps_the_note() {
    let mut r = rig("keeps");
    r.shared.tuner_hz.store(detuned(D2, -14.0));
    r.frames(180);
    let small = r.lit_lamps("tn1");
    assert!(small.contains(&"led_-3"), "{small:?}");
    for hz in [detuned(D2, -14.0), 0.0] {
        r.shared.tuner_hz.store(hz);
        r.shared.tuner_open.store(true, Ordering::Relaxed);
        r.frames(1);
        if !r.textures().iter().any(|t| t == "tn1_big") {
            // egui only measures a layer in its very first frame.
            r.frames(1);
        }
        assert!(r.textures().iter().any(|t| t == "tn1_big"));
        assert_eq!(r.lamps_painted("tn1_big", |c| c.a() > 0), small, "{hz} Hz");
        assert_eq!(r.lit_lamps("tn1"), small, "both alike");
        r.shared.tuner_open.store(false, Ordering::Relaxed);
        r.frames(1);
        assert_eq!(r.lit_lamps("tn1"), small);
    }
}

/// A click on the display or the fork opens the TN-1; the next one, which
/// lands outside the big pedal, closes it.
#[test]
fn live_tuner_click_opens() {
    let mut r = rig("live-click");
    for (object, zone) in [("live_tuner", "open"), ("topbar", "fork")] {
        assert!(!r.open());
        r.click(hit_at(object, zone));
        assert!(r.open(), "{object}");
        r.click(hit_at(object, zone));
        assert!(!r.open(), "{object}");
    }
}

/// Closed without a note, the small pedal is dark, whatever a button of the
/// big one was still showing; open, it shows what the big one does.
#[test]
fn small_pedal_follows_the_big_one() {
    let mut r = rig("mirror");
    r.key(Key::T);
    assert_eq!(r.lit_lamps("tn1"), ["check"]);
    r.click(hit_at("tn1_big", "mode"));
    r.click(hit_at("tn1_big", "pitch_up"));
    let big = r.lit_lamps("tn1_big");
    assert!(big.iter().any(|l| l.starts_with("led_")), "{big:?}");
    assert!(big.iter().any(|l| l.starts_with("seg_")), "{big:?}");
    assert_eq!(r.lit_lamps("tn1"), big);
    r.key(Key::T);
    assert!(!r.open());
    assert!(r.lit_lamps("tn1").is_empty());
    r.shared.tuner_hz.store(81.5);
    r.frames(180);
    let note = r.lit_lamps("tn1");
    assert!(note.contains(&"flat_arrow"), "{note:?}");

    // Closed again, it is back on the note from the first frame, like the
    // bar, however long the button's own display had left.
    r.key(Key::T);
    r.click(hit_at("tn1_big", "mode"));
    // The needle settles on the new note under the mode's LED.
    r.frames(60);
    r.click(hit_at("tn1_big", "pitch_up"));
    r.click(hit_at("tn1_big", "pitch_down"));
    assert!(r.lamp_lit("tn1", &format!("led_{}", mode_led(1))));
    assert_ne!(r.lit_lamps("tn1"), note);
    assert_eq!(r.h.state().tuner_lights().glyph, Some('1'));
    r.h.key_press(Key::T);
    r.h.step();
    assert!(!r.open());
    // In that mode, bass ♭2, 81.5 Hz is an F over a semitone flat.
    let mut want = vec!["check", "flat_arrow", "led_-10"];
    want.extend(["seg_a", "seg_e", "seg_f", "seg_g"]);
    for frame in 0..120 {
        assert_eq!(r.live_text(), "F2", "frame {frame}");
        assert_eq!(r.lit_lamps("tn1"), want, "frame {frame}");
        r.frames(1);
    }

    // While A4 shows on the big pedal, the live tuner still names the note.
    r.shared.tuner_hz.store(87.31);
    r.key(Key::T);
    r.click(hit_at("tn1_big", "pitch_down"));
    assert_eq!(r.h.state().tuner_lights().glyph, Some('0'));
    assert_eq!(r.live_text(), "F2");

    // High brightness is the big pedal's alone.
    r.frames(120);
    let at = hit_at("tn1_big", "stream_cent");
    r.move_to(at);
    r.button(at, PointerButton::Primary, true);
    r.frames(125);
    r.button(at, PointerButton::Primary, false);
    r.frames(2);
    assert!(r.h.state().tuner_bright());
    assert!(r.sprite_painted("tn1_big", "led_10", 1.0, |c| c.a() < 255));
    assert!(!r.sprite_painted("tn1", "led_10", 1.0, |c| c.a() < 255));
}

/// STREAM / CENT held as the TN-1 closes: the press is lost, and does
/// nothing when it opens again.
#[test]
fn closing_drops_the_press() {
    let mut r = rig("press");
    r.shared.tuner_hz.store(D2);
    r.key(Key::T);
    let at = hit_at("tn1_big", "stream_cent");
    r.move_to(at);
    r.h.step();
    r.button(at, PointerButton::Primary, true);
    r.frames(60);
    r.key(Key::T);
    assert!(!r.open());
    r.frames(120);
    r.button(at, PointerButton::Primary, false);
    r.h.step();
    r.key(Key::T);
    r.frames(2);
    assert!(r.open());
    assert!(!r.h.state().tuner_bright());
    assert_eq!(r.h.state().settings().tuner_meter, Meter::Cent);
}

/// The same with the button still held when the TN-1 opens again, two
/// seconds after the press or sooner. egui takes it for held on the pedal
/// just opened, but not for over it in its first frame: a press that left
/// the button.
#[test]
fn a_press_held_while_closed_does_nothing() {
    for closed in [3, 130] {
        let mut r = rig("press-held");
        r.key(Key::T);
        let at = hit_at("tn1_big", "stream_cent");
        r.move_to(at);
        r.h.step();
        r.button(at, PointerButton::Primary, true);
        r.frames(30);
        r.key(Key::T);
        assert!(!r.open());
        r.frames(closed);
        r.key(Key::T);
        assert!(r.open());
        r.frames(5);
        assert!(!r.h.state().tuner_bright(), "closed {closed} frames");
        r.button(at, PointerButton::Primary, false);
        r.h.step();
        r.frames(2);
        assert!(!r.h.state().tuner_bright(), "closed {closed} frames");
        let meter = r.h.state().settings().tuner_meter;
        assert_eq!(meter, Meter::Cent, "closed {closed} frames");
        // The next click acts.
        r.click(at);
        assert_eq!(r.h.state().settings().tuner_meter, Meter::Stream);
    }
}

/// Once the first frame has loaded the textures, no frame of the live tuner
/// makes or changes one, whatever the note does; and the window asks for
/// its next frame no sooner than without a note.
#[test]
fn live_tuner_makes_no_texture() {
    let shared = Arc::new(Shared::default());
    let mut boreal = BorealUi::new(
        Box::new(FakeBridge::default()),
        shared.clone(),
        UserSettings::default(),
    )
    .with_settings_path(PathBuf::from("unused.toml"));
    // Not the harness, which takes the texture updates for itself.
    let ctx = egui::Context::default();
    let mut frame = |i: u32| {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 870.0))),
            time: Some(f64::from(i) / 60.0),
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| boreal.ui(ui));
        let changed = out.textures_delta.set.len() + out.textures_delta.free.len();
        out.textures_delta.clear();
        let delay = out.viewport_output[&ViewportId::ROOT].repaint_delay;
        (changed, delay)
    };
    assert!(frame(0).0 > 50, "the scene's textures");
    frame(1);
    for i in 2..400 {
        let hz = match i {
            2..60 => 0.0,
            // A note that moves, then others, then none.
            60..200 => D2 + 0.02 * i as f32,
            200..240 => 110.0,
            240..280 => 185.0,
            _ => 0.0,
        };
        shared.tuner_hz.store(hz);
        assert_eq!(frame(i), (0, REPAINT_EVERY), "frame {i}, {hz} Hz");
    }
}

/// A held note paints the very same shapes from one frame to the next, and
/// one that moves only changes its lights.
#[test]
fn live_tuner_changes_only_its_lights() {
    let mut r = rig("cost");
    let shapes = |r: &Rig| -> Vec<Shape> {
        let shapes = r.h.output().shapes.iter();
        shapes.map(|s| s.shape.clone()).collect()
    };
    r.shared.tuner_hz.store(detuned(D2, -14.0));
    r.frames(180);
    let held = shapes(&r);
    r.frames(1);
    assert!(shapes(&r) == held, "a held note paints the same");

    r.shared.tuner_hz.store(detuned(D2, -7.0));
    r.frames(180);
    assert_eq!(r.live_segments(), [-1]);
    let moved = shapes(&r);
    assert_eq!(moved.len(), held.len());
    let changed = held.iter().zip(&moved).filter(|(a, b)| a != b).count();
    // The two segments and the glow between them in the bar, one LED on the
    // pedal.
    assert_eq!(changed, 4);
}

// --------------------------------------------------------------- snapshots

#[cfg(feature = "snapshots")]
fn snapshot(name: &str, hz: f32, tuner_mode: u8) {
    let settings = UserSettings {
        tuner_mode,
        ..UserSettings::default()
    };
    snapshot_after(name, hz, settings, 180);
}

/// The big tuner on `hz` after `steps` frames at 60 per second.
#[cfg(feature = "snapshots")]
fn snapshot_after(name: &str, hz: f32, settings: UserSettings, steps: usize) {
    snapshot_window(name, hz, settings, steps, true);
}

/// The window on `hz` after `steps` frames, the TN-1 `open` or not.
#[cfg(feature = "snapshots")]
fn snapshot_window(name: &str, hz: f32, settings: UserSettings, steps: usize, open: bool) {
    let shared = Arc::new(Shared::default());
    // Nothing is clicked, so nothing is saved there.
    let boreal = BorealUi::new(
        Box::new(FakeBridge::new(&[("out_volume", 0.75, 0.75)])),
        shared.clone(),
        settings,
    )
    .with_settings_path(PathBuf::from("unused.toml"));
    shared.tuner_open.store(open, Ordering::Relaxed);
    shared.tuner_hz.store(hz);
    let mut h = Harness::builder()
        .with_size(vec2(1200.0, 870.0))
        .with_pixels_per_point(1.0)
        .with_step_dt(DT)
        .wgpu()
        .build_ui_state(|ui, boreal: &mut BorealUi| boreal.ui(ui), boreal);
    // Three seconds: the needle settles.
    h.run_steps(steps);
    h.snapshot(name);
}

/// The cable in BYPASS: the big pedal's plug in its lower jack.
#[cfg(feature = "snapshots")]
#[test]
fn snapshot_tuner_bypass() {
    let settings = UserSettings {
        tuner_output: TunerOutput::Bypass,
        ..UserSettings::default()
    };
    snapshot_after("snapshot_tuner_bypass", 81.9, settings, 180);
}

/// The in-tune sweep half way: shown in tune for 0.7 s, the two LEDs half way
/// to the centre.
#[cfg(feature = "snapshots")]
#[test]
fn snapshot_tuner_in_tune_sweep() {
    snapshot_after(
        "snapshot_tuner_in_tune_sweep",
        82.41,
        UserSettings::default(),
        41 + CONFIRM_FRAMES,
    );
}

/// Chromatic ♭0, E about 10 cents low.
#[cfg(feature = "snapshots")]
#[test]
fn snapshot_tuner_cent() {
    snapshot("snapshot_tuner_cent", 81.9, 13);
}

#[cfg(feature = "snapshots")]
#[test]
fn snapshot_tuner_in_tune() {
    snapshot("snapshot_tuner_in_tune", 82.41, 13);
}

/// Guitar ♭0, string 5 about 9 cents high.
#[cfg(feature = "snapshots")]
#[test]
fn snapshot_tuner_guitar() {
    snapshot("snapshot_tuner_guitar", 110.6, 10);
}

/// The TN-1 closed: D2, 14 cents flat, in the top bar and on the small
/// pedal.
#[cfg(feature = "snapshots")]
#[test]
fn snapshot_live_tuner_flat() {
    let (hz, settings) = (detuned(D2, -14.0), UserSettings::default());
    snapshot_window("snapshot_live_tuner_flat", hz, settings, 180, false);
}

#[cfg(feature = "snapshots")]
#[test]
fn snapshot_live_tuner_in_tune() {
    let settings = UserSettings::default();
    snapshot_window("snapshot_live_tuner_in_tune", D2, settings, 180, false);
}
