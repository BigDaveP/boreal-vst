//! The board in the window: the floor, the browser, and the pedals moved
//! from one to the other.

use boreal_atelier::{Made, Work, Workshop};
use boreal_dsp::board::{BoardOrder, Pedal};
use boreal_gui::board::{ATELIER, CLAMP, EMBER, GUEST_PARAMS, Guest, RIME, TN1, WAKE, WHORL};
use boreal_gui::bridge::{Call, FakeBridge};
use boreal_gui::catalog::{Shelf, hundred};
use boreal_gui::layout::{Floor, Line};
use boreal_gui::{Board, BorealUi, Bridge, Shared, SharedBoard, UserSettings};
use egui::{Event, Key, Modifiers, PointerButton, Pos2, Rect, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;

struct Rig {
    h: Harness<'static, BorealUi>,
    bridge: FakeBridge,
    board: Arc<SharedBoard>,
    dir: PathBuf,
}

impl Drop for Rig {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

const PARAMS: &[(&str, f32, f32)] = &[
    ("out_volume", 0.75, 0.75),
    ("clamp_on", 1.0, 0.0),
    ("clamp_thresh", 0.35, 0.35),
    ("clamp_decay", 0.4, 0.4),
    ("ember_on", 1.0, 0.0),
    ("ember_drive", 0.3, 0.5),
    ("ember_tone", 0.6, 0.5),
    ("ember_level", 0.5, 0.5),
    ("rime_on", 1.0, 1.0),
    ("rime_rate", 0.4, 0.4),
    ("rime_depth", 0.5, 0.5),
    ("rime_mix", 0.5, 0.5),
    ("whorl_on", 0.0, 1.0),
    ("whorl_rate", 0.3, 0.3),
    ("whorl_depth", 0.6, 0.6),
    ("whorl_feedback", 0.3, 0.3),
    ("wake_on", 1.0, 1.0),
    ("wake_rate", 0.3, 0.3),
    ("wake_depth", 0.6, 0.6),
    ("wake_regen", 0.5, 0.5),
    ("wake_mix", 0.5, 0.5),
    ("a_forge_channel", 1.0, 0.0),
    ("a_forge_c3_gain", 0.7, 0.5),
    ("a_forge_c3_bass", 0.5, 0.5),
    ("a_forge_c3_mid", 0.45, 0.5),
    ("a_forge_c3_treble", 0.6, 0.5),
    ("a_forge_c3_presence", 0.5, 0.5),
    ("a_forge_c3_master", 0.4, 0.5),
    ("a_forge_resonance", 0.5, 0.5),
    ("a_forge_geq_80", 0.5, 0.5),
    ("a_forge_geq_240", 0.6, 0.5),
    ("a_forge_geq_750", 0.4, 0.5),
    ("a_forge_geq_2200", 0.5, 0.5),
    ("a_forge_geq_6600", 0.65, 0.5),
    ("a_mic_x", 0.32, 0.32),
    ("a_mic_y", 0.32, 0.32),
    ("a_mic_distance", 2.5 / 30.0, 2.5 / 30.0),
    ("a_fx_loop", 1.0, 1.0),
];

fn rig_with(name: &str, change: impl FnOnce(BorealUi) -> BorealUi) -> Rig {
    let dir = std::env::temp_dir().join(format!("boreal-board-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let seats = GUEST_PARAMS.iter().flat_map(|seat| {
        let knobs = seat[1..].iter().map(|k| (*k, 0.5, 0.5));
        std::iter::once((seat[0], 0.0, 1.0)).chain(knobs)
    });
    let params: Vec<(&str, f32, f32)> = PARAMS.iter().copied().chain(seats).collect();
    let bridge = FakeBridge::new(&params);
    let board = Arc::new(SharedBoard::default());
    let boreal = BorealUi::new(
        Box::new(bridge.clone()),
        Arc::new(Shared::default()),
        UserSettings {
            language: Some(boreal_gui::i18n::Lang::Fr),
            ..UserSettings::default()
        },
    )
    .with_settings_path(dir.join("settings.toml"))
    .with_shop(Workshop::at(&dir.join("atelier"), "http://127.0.0.1:9"))
    .with_board(board.clone());
    let builder = Harness::builder()
        .with_size(vec2(1200.0, 870.0))
        .with_step_dt(1.0 / 60.0);
    #[cfg(feature = "snapshots")]
    let builder = builder.wgpu();
    let mut h = builder.build_ui_state(|ui, boreal: &mut BorealUi| boreal.ui(ui), change(boreal));
    h.run_steps(2);
    Rig {
        h,
        bridge,
        board,
        dir,
    }
}

/// A pedal of the player's: a copy of one of Boréal's, painted.
fn made(of: &str, name: &str, paint: Option<&str>) -> Work {
    let made = Made::read(serde_json::from_str(of).unwrap()).unwrap();
    let mut work = Work::of(&made).copy(|_| false);
    work.set_name(name);
    if let Some(paint) = paint {
        work.set_paint(paint);
    }
    work
}

const ANVIL: &str = include_str!("../../../pedals/anvil/pedal.json");
const BURR: &str = include_str!("../../../pedals/burr/pedal.json");
const WHORL_FILE: &str = include_str!("../../../pedals/whorl/pedal.json");

/// The window of a player with three pedals of their own.
fn workshop_rig(name: &str) -> Rig {
    let mut r = rig_with(name, |boreal| boreal);
    let shop = Workshop::at(&r.dir.join("atelier"), "http://127.0.0.1:9");
    let mut library = shop.library();
    let put = |l: &mut boreal_atelier::Library, id, work| l.put(id, "vide", work).unwrap();
    put(&mut library, "one", made(ANVIL, "GIVRE", Some("#24506b")));
    put(&mut library, "two", made(BURR, "SAPIN 2", None));
    put(
        &mut library,
        "three",
        made(WHORL_FILE, "BRUME", Some("#e2ddd0")),
    );
    drop(library);
    r.h.run_steps(2);
    r
}

fn rig(name: &str) -> Rig {
    rig_with(name, |boreal| boreal)
}

fn names(part: &[boreal_gui::board::Slot]) -> Vec<&str> {
    part.iter().map(|s| s.pedal.as_str()).collect()
}

impl Rig {
    fn value(&self, id: &str) -> f32 {
        self.bridge.normalized(id)
    }

    fn button(&mut self, at: Pos2, pressed: bool) {
        self.h.event(Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        self.h.run_steps(1);
    }

    fn move_to(&mut self, at: Pos2) {
        self.h.event(Event::PointerMoved(at));
        self.h.run_steps(1);
    }

    fn click(&mut self, at: Pos2) {
        self.move_to(at);
        self.button(at, true);
        self.button(at, false);
        self.h.run_steps(2);
    }

    fn shelf(&mut self, label: &str) {
        self.open();
        self.press(label);
    }

    /// Picks up at `from` and holds at `to`.
    fn hold(&mut self, from: Pos2, to: Pos2) {
        self.move_to(from);
        self.button(from, true);
        for k in 1..=6 {
            self.move_to(from + (to - from) * k as f32 / 6.0);
        }
        self.h.run_steps(2);
    }

    fn drag(&mut self, from: Pos2, to: Pos2) {
        self.hold(from, to);
        self.button(to, false);
        self.h.run_steps(2);
    }

    fn key(&mut self, key: Key) {
        self.h.key_press(key);
        self.h.run_steps(2);
    }

    /// Clicks what is labelled `label`; the last one if there are several.
    fn press(&mut self, label: &str) {
        let at = self.at(label);
        self.click(at);
    }

    fn at(&self, label: &str) -> Pos2 {
        let nodes = self.h.query_all_by_label(label);
        let mut rects = nodes.map(|n| n.rect());
        rects
            .next_back()
            .unwrap_or_else(|| panic!("no {label}"))
            .center()
    }

    fn shows(&self, label: &str) -> bool {
        self.h.query_all_by_label(label).next().is_some()
    }

    fn open(&mut self) {
        self.press("Ajouter une pédale");
        assert!(self.h.state().browser().is_some());
    }

    /// Where a pedal of the saved board is, by a part of its box without a
    /// control.
    fn on_floor(&self, pedal: &str) -> Pos2 {
        let floor = Floor::new(&self.board.read());
        let spot = floor.spots.iter().find(|s| s.pedal == pedal).unwrap();
        spot.rect.min + vec2(75.0, 118.0) * floor.zoom
    }

    fn on_line(&self, pedal: &str) -> Pos2 {
        let line = Line::new(&self.board.read());
        let spot = line.spots.iter().find(|s| s.pedal == pedal).unwrap();
        spot.rect.center()
    }

    /// Where the first knob of the player's pedal `id` stands, 0..1.
    fn board_default(&self, id: &str) -> f32 {
        let shop = Workshop::at(&self.dir.join("atelier"), "http://127.0.0.1:9");
        let library = shop.library();
        let draft = library.get(&id[ATELIER.len()..]).unwrap();
        (Guest::new(&draft.work).unwrap().value(0) / 10.0) as f32
    }

    fn before(&self) -> Vec<String> {
        names(&self.board.read().before)
            .into_iter()
            .map(Into::into)
            .collect()
    }

    fn after(&self) -> Vec<String> {
        names(&self.board.read().after)
            .into_iter()
            .map(Into::into)
            .collect()
    }
}

/// A pedal is heard as soon as it is chosen, kept only when asked.
#[test]
fn a_pedal_is_tried_then_kept() {
    let mut r = rig("try");
    r.open();
    assert_eq!(
        r.board.order(),
        BoardOrder::default(),
        "opening changes nothing"
    );
    r.press("WHORL");
    let with = BoardOrder::new(&[Pedal::Clamp, Pedal::Ember], &[Pedal::Phaser]);
    assert_eq!(r.board.order(), with);
    assert_eq!(r.after(), [""; 0], "not saved yet");
    assert_eq!(r.bridge.normalized("whorl_on"), 1.0, "tried switched on");

    r.press("Sans");
    assert_eq!(r.board.order(), BoardOrder::default());
    r.press("Avec");
    assert_eq!(r.board.order(), with);

    r.press("Garder sur le pédalier");
    assert_eq!(r.after(), [WHORL]);
    assert_eq!(r.board.order(), with);
    assert!(!r.board.trying());
    // Kept, it can be compared too, and taken off.
    r.press("Sans");
    assert_eq!(r.board.order(), BoardOrder::default());
    assert_eq!(r.after(), [WHORL]);
    r.press("Retirer du pédalier");
    assert_eq!(r.after(), [""; 0]);
    assert_eq!(r.board.order(), BoardOrder::default());
}

/// Closing the browser, or the window, ends the trial.
#[test]
fn a_trial_ends_with_the_browser() {
    let mut r = rig("ends");
    r.open();
    r.press("RIME");
    assert!(r.board.trying());
    r.key(Key::Escape);
    assert!(r.h.state().browser().is_none());
    assert_eq!(r.board.order(), BoardOrder::default());
    r.open();
    r.press("RIME");
    r.h.state_mut().editor_closed();
    assert!(!r.board.trying());
    assert_eq!(r.board.order(), BoardOrder::default());
}

/// A project that loads during a trial is not lost, and the trial goes on
/// from its board.
#[test]
fn a_project_loads_during_a_trial() {
    let mut r = rig("load");
    r.open();
    r.press("RIME");
    r.board.edit(|b| {
        b.take(CLAMP);
    });
    r.h.run_steps(2);
    let want = BoardOrder::new(&[Pedal::Ember], &[Pedal::Chorus]);
    assert_eq!(r.board.order(), want);
    assert_eq!(r.before(), [TN1, EMBER]);
    r.press("Garder sur le pédalier");
    assert_eq!(r.after(), [RIME]);
    assert_eq!(r.before(), [TN1, EMBER]);
}

/// The host hears of a change by the pedal's switch.
#[test]
fn the_host_is_told() {
    let mut r = rig("told");
    r.bridge.clear_calls();
    let (from, to) = (r.on_floor(CLAMP), pos2(640.0, 230.0));
    r.drag(from, to);
    assert_eq!(r.before(), [TN1, EMBER, CLAMP]);
    let want = [
        Call::Begin("clamp_on".into()),
        Call::Set("clamp_on".into(), 1.0),
        Call::End("clamp_on".into()),
    ];
    assert_eq!(r.bridge.calls(), want);
}

/// On the floor: along its part, over the amp's gap, and back with Escape.
#[test]
fn pedals_move_on_the_floor() {
    let mut r = rig("floor");
    let (from, to) = (r.on_floor(EMBER), r.on_floor(CLAMP) - vec2(20.0, 0.0));
    r.drag(from, to);
    assert_eq!(r.before(), [TN1, EMBER, CLAMP]);
    r.drag(r.on_floor(EMBER), pos2(1000.0, 250.0));
    assert_eq!((r.before().len(), r.after()), (2, vec![EMBER.to_owned()]));
    assert_eq!(
        r.board.order(),
        BoardOrder::new(&[Pedal::Clamp], &[Pedal::Ember])
    );

    // Dropped off the floor, it goes back.
    r.drag(r.on_floor(CLAMP), pos2(600.0, 700.0));
    assert_eq!(r.before(), [TN1, CLAMP]);
    r.hold(r.on_floor(CLAMP), pos2(1000.0, 250.0));
    r.key(Key::Escape);
    r.button(pos2(1000.0, 250.0), false);
    assert_eq!(r.before(), [TN1, CLAMP]);
    // The tuner stays first, and still opens.
    r.drag(r.on_floor(TN1), pos2(1000.0, 250.0));
    assert_eq!(r.before(), [TN1, CLAMP]);
    r.click(r.on_floor(TN1));
    assert!(r.h.state().shared().tuner_open.load(Ordering::Relaxed));
}

/// The window closes with a pedal in hand.
#[test]
fn closing_drops_the_pedal_in_hand() {
    let mut r = rig("close");
    r.hold(r.on_floor(CLAMP), pos2(1000.0, 250.0));
    r.h.state_mut().editor_closed();
    r.h.run_steps(1);
    r.button(pos2(1000.0, 250.0), false);
    assert_eq!(r.before(), [TN1, CLAMP, EMBER]);
}

/// The knobs of a moved pedal still turn, and do not pick it up.
#[test]
fn controls_follow_their_pedal() {
    let mut r = rig("knobs");
    r.board.edit(|b| {
        for id in [RIME, WHORL, WAKE] {
            b.put(id, b.usual_place(id));
        }
    });
    r.h.run_steps(2);
    let floor = Floor::new(&r.board.read());
    let spot = floor.spots.iter().find(|s| s.pedal == WAKE).unwrap();
    let wake = &boreal_gui::assets::Manifest::embedded().objects["wake"];
    let knob = wake.knobs.iter().find(|k| k.label == "REGEN").unwrap();
    let at = spot.rect.min + vec2(knob.cx, knob.cy) * floor.zoom;
    let was = r.board.read().clone();
    r.drag(at, at - vec2(0.0, 50.0));
    assert!((r.bridge.normalized("wake_regen") - 0.7).abs() < 0.01);
    assert_eq!(*r.board.read(), was);
    let [x, y, w, h] = wake.hits.iter().find(|h| h.name == "treadle").unwrap().rect;
    r.click(spot.rect.min + vec2(x + w / 2.0, y + h / 2.0) * floor.zoom);
    assert_eq!(r.bridge.normalized("wake_on"), 0.0);
}

/// From its shelf to the line, before or after the amp; from the line to
/// the shelves, off the board.
#[test]
fn pedals_come_and_go_by_hand() {
    let mut r = rig("hand");
    r.open();
    let shelf = r.at("WAKE");
    let line = Line::new(&Board::default());
    r.drag(shelf, pos2(line.amp.right() + 30.0, 140.0));
    assert_eq!(r.after(), [WAKE]);
    // The line opens where the pedal comes in, so go past CLAMP.
    let to = r.on_line(CLAMP) - vec2(60.0, 0.0);
    r.drag(r.at("RIME"), to);
    assert_eq!(r.before(), [TN1, RIME, CLAMP, EMBER]);
    r.drag(r.on_line(EMBER), pos2(600.0, 600.0));
    assert_eq!(r.before(), [TN1, RIME, CLAMP]);
    // Let go over the shelves, one from its shelf goes back to it.
    r.press("Toutes");
    r.drag(r.at("WHORL"), pos2(600.0, 600.0));
    assert_eq!(r.after(), [WAKE]);
}

/// The search takes the letters, `T` included; Escape empties it first.
#[test]
fn typing_in_the_search() {
    let mut r = rig("search");
    r.open();
    r.press("Chercher une pédale");
    r.h.key_press(Key::T);
    r.h.event(Event::Text("ti".into()));
    r.h.run_steps(2);
    assert!(!r.h.state().shared().tuner_open.load(Ordering::Relaxed));
    assert_eq!(r.h.state().browser().unwrap().query, "ti");
    r.h.event(Event::Text("zz".into()));
    r.h.run_steps(2);
    assert!(!r.shows("WHORL"));
    r.key(Key::Escape);
    let query = r.h.state().browser().map(|b| b.query.clone());
    assert_eq!(query.as_deref(), Some(""));
    r.key(Key::Escape);
    assert!(r.h.state().browser().is_none());
}

/// Stars are saved, for every project, and have their shelf.
#[test]
fn favorites_are_kept() {
    let mut r = rig("stars");
    r.open();
    r.press("WHORL");
    let star = pos2(1162.0, 559.0);
    r.click(star);
    assert!(r.h.state().favorites().holds(WHORL));
    let text = std::fs::read_to_string(r.dir.join("pedals.toml")).unwrap();
    assert!(text.contains(WHORL), "{text}");
    r.click(star);
    assert!(!r.h.state().favorites().holds(WHORL));
}

/// A hundred pedals: one category at a time, the rest by scrolling.
#[test]
fn a_hundred_pedals() {
    let mut r = rig_with("hundred", |b| b.with_catalog(hundred()));
    r.open();
    let count = |r: &Rig| {
        let all = r.h.query_all_by_label_contains("Exemple");
        all.count()
    };
    let shown = count(&r);
    assert!(
        (5..=20).contains(&shown),
        "only what is seen is drawn: {shown}"
    );
    r.press("Fuzz");
    let fuzz = Shelf::Of(boreal_gui::catalog::Category::Fuzz);
    assert_eq!(r.h.state().browser().unwrap().shelf, fuzz);
    assert!((1..10).contains(&count(&r)));
}

/// A pedal of a later version keeps its place, drawn as unknown.
/// A pedal of the player's is tried, kept, turned and taken off like the
/// others, by the parameters of its seat.
#[test]
fn a_pedal_of_the_workshop_joins_the_board() {
    let mut r = workshop_rig("workshop");
    r.shelf("Mes pédales");
    r.press("GIVRE");
    let id = format!("{ATELIER}one");
    assert!(!r.board.read().holds(&id), "only tried");
    assert!(r.board.trying());
    assert!(r.board.order().before().any(|p| p == Pedal::Guest(0)));
    let [on, level, ..] = GUEST_PARAMS[0];
    assert_eq!(r.value(on), 1.0);
    let default = r.board_default(&id);
    assert!((r.value(level) - default).abs() < 1e-6);
    r.press("Garder sur le pédalier");
    assert!(!r.board.trying());
    assert_eq!(r.board.read().guest(&id).unwrap().seat, 0);
    assert!((r.value(level) - default).abs() < 1e-6);
    r.press("BRUME");
    r.press("Garder sur le pédalier");
    assert_eq!(r.after(), [format!("{ATELIER}three")]);
    assert_eq!(r.board.read().guest(&r.after()[0]).unwrap().seat, 1);
    r.press("GIVRE");
    r.press("Retirer du pédalier");
    assert!(!r.board.read().holds(&id));
    r.key(Key::Escape);
    // On the floor its switch and its knobs work.
    let at = r.on_floor(&format!("{ATELIER}three"));
    let [on, rate, ..] = GUEST_PARAMS[1];
    r.click(at + vec2(0.0, 100.0));
    assert_eq!(r.value(on), 0.0);
    let was = r.value(rate);
    let knob = at + vec2(-35.0, -84.0);
    r.drag(knob, knob - vec2(0.0, 50.0));
    assert!(r.value(rate) > was + 0.1, "{was} {}", r.value(rate));
}

/// A project brings a pedal the player does not have; a ninth one waits.
#[test]
fn a_full_board_says_so() {
    let mut r = workshop_rig("full");
    r.board.edit(|b| {
        for i in 0..8 {
            let guest = Guest::new(&made(BURR, &format!("PROJET {i}"), None)).unwrap();
            let place = b.usual_place_of(&guest);
            assert!(b.put_guest(&format!("{ATELIER}p{i}"), guest, place));
        }
    });
    r.h.run_steps(2);
    r.shelf("Mes pédales");
    assert!(r.shows("PROJET 3"));
    r.press("GIVRE");
    assert!(!r.board.trying());
    assert!(!r.shows("Garder sur le pédalier"));
    r.drag(r.at("GIVRE"), pos2(700.0, 146.0));
    assert!(!r.board.read().holds(&format!("{ATELIER}one")));
}

#[test]
fn unknown_pedals_keep_their_place() {
    let mut r = rig("unknown");
    let json = r#"{"before":[{"pedal":"tn1"},{"pedal":"x.fuzz","gain":3},{"pedal":"ember"}]}"#;
    r.board.edit(|b| *b = Board::from_json(json).unwrap());
    r.h.run_steps(2);
    r.drag(r.on_floor(EMBER), r.on_floor("x.fuzz") - vec2(20.0, 0.0));
    assert_eq!(r.before(), [TN1, EMBER, "x.fuzz"]);
    assert_eq!(r.board.read().before[2].more["gain"], 3);
    r.open();
    r.press("EMBER");
}

/// The cabinet's front in the window, and the microphone's tip on it.
const CAB: Rect = Rect {
    min: pos2(44.0, 446.0),
    max: pos2(456.0, 850.0),
};

fn mic_tip(r: &Rig) -> Pos2 {
    CAB.min + vec2(r.value("a_mic_x"), r.value("a_mic_y")) * CAB.size()
}

/// The choice shows once a pedal is after the amp, and one click is one
/// gesture.
#[test]
fn the_pedals_after_the_amp_change_jacks() {
    let mut r = rig("loop");
    assert!(!r.shows("Après le micro"), "nothing to plug in yet");
    r.board.edit(|b| b.put(WAKE, b.usual_place(WAKE)));
    r.h.run_steps(2);
    r.press("Boucle de l’ampli");
    assert!(r.bridge.calls().is_empty(), "already there");
    r.press("Après le micro");
    assert_eq!(r.value("a_fx_loop"), 0.0);
    assert_eq!(r.bridge.calls().len(), 3);
    r.press("Boucle de l’ampli");
    assert_eq!(r.value("a_fx_loop"), 1.0);
}

/// Dragged by its body, the microphone keeps its distance to the pointer,
/// in one gesture on each axis, and stays over the cloth.
#[test]
fn the_microphone_goes_where_it_is_dragged() {
    let mut r = rig("mic");
    let start = mic_tip(&r);
    let body = start + vec2(40.0, 70.0);
    let by = vec2(130.0, 90.0);
    r.drag(body, body + by);
    assert!((mic_tip(&r) - start - by).length() < 0.1);
    let gestures =
        |r: &Rig, want: fn(&Call) -> bool| r.bridge.calls().into_iter().filter(want).count();
    assert_eq!(gestures(&r, |c| matches!(c, Call::Begin(_))), 2);
    assert_eq!(gestures(&r, |c| matches!(c, Call::End(_))), 2);
    assert_eq!(r.value("a_mic_distance"), 2.5 / 30.0);

    let body = mic_tip(&r) + vec2(40.0, 70.0);
    r.drag(body, pos2(1100.0, 100.0));
    let tip = mic_tip(&r);
    assert!(CAB.shrink(15.0).contains(tip), "{tip:?}");
    assert!(tip.x > 430.0 && tip.y < 470.0, "{tip:?}");
}

/// The wheel over the cabinet, or Shift and a drag, moves it away from the
/// cloth; a double-click puts it back.
#[test]
fn the_microphone_moves_back_and_returns() {
    let mut r = rig("mic-far");
    r.move_to(CAB.center());
    r.h.event(Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: vec2(0.0, 6.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: Modifiers::NONE,
    });
    r.h.run_steps(40);
    let far = r.value("a_mic_distance");
    assert!(far > 0.15, "{far}");
    let calls = r.bridge.calls();
    assert_eq!(calls.first(), Some(&Call::Begin("a_mic_distance".into())));
    assert_eq!(calls.last(), Some(&Call::End("a_mic_distance".into())));

    r.bridge.host_set("a_mic_x", 0.7);
    r.h.run_steps(1);
    let body = mic_tip(&r) + vec2(40.0, 70.0);
    r.click(body);
    r.click(body);
    assert_eq!(r.value("a_mic_x"), 0.32);
    assert_eq!(r.value("a_mic_distance"), 2.5 / 30.0);
}

#[cfg(feature = "snapshots")]
mod snapshots {
    use super::*;

    fn full(b: &mut Board) {
        for id in [RIME, WHORL, WAKE] {
            b.put(id, b.usual_place(id));
        }
    }

    #[test]
    fn snapshot_board_full() {
        let mut r = rig("s-full");
        r.board.edit(full);
        r.h.run_steps(2);
        r.h.snapshot("snapshot_board_full");
    }

    /// With more pedals than a row takes, those of a later version here.
    #[test]
    fn snapshot_board_two_rows() {
        let mut r = rig("s-rows");
        r.board.edit(|b| {
            full(b);
            for k in 0..5 {
                b.before
                    .push(boreal_gui::board::Slot::new(&format!("x.{k}")));
            }
        });
        r.h.run_steps(2);
        r.h.snapshot("snapshot_board_two_rows");
    }

    /// The pedals after the amp on the microphone's cable, which is far back
    /// from another speaker.
    #[test]
    fn snapshot_after_the_mic() {
        let mut r = rig("s-after");
        r.board.edit(full);
        for (id, v) in [("a_fx_loop", 0.0), ("a_mic_x", 0.7), ("a_mic_y", 0.62)] {
            r.bridge.host_set(id, v);
        }
        r.bridge.host_set("a_mic_distance", 0.8);
        r.h.run_steps(2);
        r.h.snapshot("snapshot_after_the_mic");
    }

    #[test]
    fn snapshot_workshop_pedals() {
        let mut r = workshop_rig("workshop-floor");
        for (id, of, name, paint) in [
            ("one", ANVIL, "GIVRE", Some("#24506b")),
            ("two", BURR, "SAPIN 2", None),
            ("three", WHORL_FILE, "BRUME", Some("#e2ddd0")),
        ] {
            let guest = Guest::new(&made(of, name, paint)).unwrap();
            r.board.edit(|b| {
                let place = b.usual_place_of(&guest);
                b.put_guest(&format!("{ATELIER}{id}"), guest, place);
            });
        }
        r.bridge.set_normalized(GUEST_PARAMS[0][0], 1.0);
        r.h.run_steps(2);
        r.h.snapshot("snapshot_board_workshop");
        r.shelf("Mes pédales");
        r.press("GIVRE");
        r.move_to(pos2(600.0, 780.0));
        r.h.snapshot("snapshot_browser_workshop");
    }

    #[test]
    fn snapshot_browser() {
        let mut r = rig("s-browser");
        r.open();
        r.press("RIME");
        r.h.snapshot("snapshot_browser");
    }

    #[test]
    fn snapshot_browser_hundred() {
        let mut r = rig_with("s-hundred", |b| b.with_catalog(hundred()));
        r.open();
        r.press("Overdrive");
        r.press("EMBER");
        r.h.snapshot("snapshot_browser_hundred");
    }

    #[test]
    fn snapshot_pedal_in_hand() {
        let mut r = rig("s-hand");
        r.open();
        let line = Line::new(&Board::default());
        r.hold(r.at("WAKE"), pos2(line.amp.right() + 40.0, 170.0));
        r.h.snapshot("snapshot_pedal_in_hand");
    }
}

/// The top bar's arrows load the presets: parameters, pedals and name. A
/// parameter already at its value is not written.
#[test]
fn the_arrows_load_the_presets() {
    use boreal_gui::assets::Manifest;
    use boreal_gui::{Preset, Presets};
    use std::sync::RwLock;
    let loud = Preset {
        name: "LOUD",
        values: vec![("ember_drive".into(), 0.9), ("ember_tone".into(), 0.6)],
        board: Board::playing(BoardOrder::new(&[Pedal::Ember], &[Pedal::Chorus])),
    };
    let init = Preset {
        name: "INIT",
        values: vec![("ember_drive".into(), 0.3)],
        board: Board::default(),
    };
    let name = Arc::new(RwLock::new("INIT".to_owned()));
    let presets = Presets::new(vec![init, loud], name.clone());
    let mut r = rig_with("presets", |boreal| boreal.with_presets(presets));
    let arrow = |name: &str| {
        let bar = &Manifest::embedded().objects["topbar"];
        let hit = bar.hits.iter().find(|h| h.name == name).unwrap();
        let [x, y, w, h] = hit.rect;
        pos2(x + w / 2.0, y + h / 2.0)
    };
    assert_eq!(r.h.state().vfd_text(), "INIT");
    r.click(arrow("next"));
    assert_eq!(r.h.state().vfd_text(), "LOUD");
    assert_eq!(*name.read().unwrap(), "LOUD", "what the project saves");
    let id = || "ember_drive".to_owned();
    assert_eq!(
        r.bridge.calls(),
        [Call::Begin(id()), Call::Set(id(), 0.9), Call::End(id())]
    );
    assert_eq!(names(&r.board.read().before), [TN1, EMBER]);
    assert_eq!(names(&r.board.read().after), [RIME]);
    // Around the end, then back.
    r.click(arrow("next"));
    assert_eq!(r.h.state().vfd_text(), "INIT");
    assert_eq!(r.value("ember_drive"), 0.3);
    assert_eq!(*r.board.read(), Board::default());
    r.click(arrow("previous"));
    assert_eq!(r.h.state().vfd_text(), "LOUD");
}
