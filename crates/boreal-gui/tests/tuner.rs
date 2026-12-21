//! The TN-1 tuner: readings in each of its 14 modes, the cent and stream
//! meters, the one-second hold, its MODE, STREAM / CENT and PITCH buttons,
//! and opening and closing it.

use boreal_gui::assets::Manifest;
use boreal_gui::bridge::{Call, FakeBridge};
use boreal_gui::settings::UserSettings;
use boreal_gui::tuner_logic::{
    Meter, MeterState, ModeKind, TunerHold, TunerMode, TunerReading, read,
};
use boreal_gui::views::tuner::SHADE;
use boreal_gui::{BorealApp, BorealUi, Shared};
use egui::{Key, Pos2, Shape, pos2, vec2};
use egui_kittest::Harness;
use nice_plug_core::params::Params;
use nice_plug_core::params::internals::ParamPtr;
use nice_plug_egui::NiceEguiApp;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;

const DT: f32 = 1.0 / 60.0;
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

#[test]
fn chromatic_flat_modes() {
    let r = reading(77.78, chromatic(1));
    assert_eq!((r.glyph, r.sharp), ('E', false));
    assert!(r.in_tune, "{}", r.cents);
    let r = reading(73.42, chromatic(2));
    assert_eq!((r.glyph, r.sharp), ('E', false));
    assert!(r.in_tune, "{}", r.cents);
}

#[test]
fn guitar_strings() {
    let r = reading(110.0, guitar(0));
    assert_eq!(r.glyph, '5');
    assert!(r.in_tune);
    assert!(!r.sharp);
    assert_eq!(reading(196.0, guitar(0)).glyph, '3');
    assert_eq!(reading(329.63, guitar(0)).glyph, '1');
    let r = reading(85.0, guitar(0));
    assert_eq!(r.glyph, '6');
    assert!(near(r.cents, 54.0, 1.0), "{}", r.cents);
    assert!(!r.in_tune);

    let r = reading(77.78, guitar(1));
    assert_eq!(r.glyph, '6');
    assert!(r.in_tune, "{}", r.cents);
    let r = reading(58.27, guitar(6));
    assert_eq!(r.glyph, '6');
    assert!(r.in_tune, "{}", r.cents);
}

#[test]
fn bass_strings() {
    let r = reading(41.20, bass(0));
    assert_eq!(r.glyph, '4');
    assert!(r.in_tune, "{}", r.cents);
    assert_eq!(reading(98.0, bass(0)).glyph, '1');
    let r = reading(34.65, bass(3));
    assert_eq!(r.glyph, '4');
    assert!(r.in_tune, "{}", r.cents);
}

// ------------------------------------------------------------------ meters

/// A reading `cents` off, as `read` would give it.
fn off_by(cents: f32) -> TunerReading {
    TunerReading {
        glyph: 'E',
        sharp: false,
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
    // In tune: it stops on the three centre LEDs.
    let mut s = MeterState::default();
    run(&mut s, -20.0, Meter::Stream, 0.7);
    run(&mut s, 1.0, Meter::Stream, 0.5);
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
    let first = hold.update(82.41, A4, m, 0.0).unwrap();
    assert_eq!(first.glyph, 'E');
    let held = hold.update(0.0, A4, m, 0.9);
    assert_eq!(held.map(|r| r.glyph), Some('E'));
    assert!(hold.update(0.0, A4, m, 1.1).is_none());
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

    /// The lit sprite of a lamp is painted this frame.
    fn lamp_lit(&self, object: &str, name: &str) -> bool {
        let (center, size) = lamp_at(object, name);
        self.h.output().shapes.iter().any(|s| match &s.shape {
            Shape::Mesh(m) => {
                let r = m.calc_bounds();
                (r.center() - center).length() < 0.01 && (r.size() - size).length() < 0.01
            }
            _ => false,
        })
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

    /// Centres of the lit dots of the top bar's display painted this frame.
    fn vfd_dot_centres(&self) -> Vec<Pos2> {
        let color = Manifest::embedded().objects["topbar"]
            .vfd
            .as_ref()
            .unwrap()
            .color;
        self.h
            .output()
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                Shape::Rect(r) if r.fill == color => Some(r.rect.center()),
                _ => None,
            })
            .collect()
    }

    /// Lit dots of the top bar's display painted this frame.
    fn vfd_dots(&self) -> usize {
        let color = Manifest::embedded().objects["topbar"]
            .vfd
            .as_ref()
            .unwrap()
            .color;
        self.h
            .output()
            .shapes
            .iter()
            .filter(|s| matches!(&s.shape, Shape::Rect(r) if r.fill == color))
            .count()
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

    // From the default (chromatic ♭0, the last), round all 14 modes.
    for want in 0..14 {
        r.click(hit_at("tn1_big", "mode"));
        assert_eq!(usize::from(r.h.state().settings().tuner_mode), want);
        assert_eq!(usize::from(r.saved().tuner_mode), want, "saved");
        // The chosen mode's LED, alone, for a second.
        let lights = r.h.state().tuner_lights();
        assert_eq!(lights.leds, [mode_led(want)], "mode {want}");
        assert!(!lights.flat_arrow && !lights.sharp_arrow);
        let led = format!("led_{}", mode_led(want));
        assert!(r.lamp_lit("tn1_big", &led), "{led}");
    }
    assert_eq!(r.h.state().settings().tuner_mode, 13);
    // Two frames have passed since the click; a second after it, the meter.
    r.frames(54);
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

#[test]
fn pitch_buttons() {
    let mut r = rig("pitch");
    r.shared.tuner_open.store(true, Ordering::Relaxed);
    r.shared.tuner_hz.store(82.41);
    r.frames(2);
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
    let mut app = BorealApp::new(Arc::new(NoParams), shared.clone(), UserSettings::default());
    shared.tuner_open.store(true, Ordering::Relaxed);
    app.editor_closed();
    assert!(!shared.tuner_open.load(Ordering::Relaxed));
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
        r.frames(2);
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
        r.frames(2);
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

// --------------------------------------------------------------- snapshots

#[cfg(feature = "snapshots")]
fn snapshot(name: &str, hz: f32, tuner_mode: u8) {
    let settings = UserSettings {
        tuner_mode,
        ..UserSettings::default()
    };
    let shared = Arc::new(Shared::default());
    // Nothing is clicked, so nothing is saved there.
    let boreal = BorealUi::new(
        Box::new(FakeBridge::new(&[("out_volume", 0.75, 0.75)])),
        shared.clone(),
        settings,
    )
    .with_settings_path(PathBuf::from("unused.toml"));
    shared.tuner_open.store(true, Ordering::Relaxed);
    shared.tuner_hz.store(hz);
    let mut h = Harness::builder()
        .with_size(vec2(1200.0, 870.0))
        .with_pixels_per_point(1.0)
        .with_step_dt(DT)
        .wgpu()
        .build_ui_state(|ui, boreal: &mut BorealUi| boreal.ui(ui), boreal);
    // Three seconds: the needle settles.
    h.run_steps(180);
    h.snapshot(name);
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
