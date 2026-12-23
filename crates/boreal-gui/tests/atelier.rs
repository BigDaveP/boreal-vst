//! L'atelier in the window: a pedal is made, changed, heard and kept.

use boreal_atelier::{Work, Workshop};
use boreal_gui::atelier::{Open, starts};
use boreal_gui::board::GUEST_PARAMS;
use boreal_gui::bridge::FakeBridge;
use boreal_gui::i18n::Lang;
use boreal_gui::{BorealUi, Bridge, Shared, SharedBoard, UserSettings};
use egui::{Event, Key, Modifiers, PointerButton, Pos2, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use std::path::PathBuf;
use std::sync::Arc;

struct Rig {
    h: Harness<'static, BorealUi>,
    bridge: FakeBridge,
    board: Arc<SharedBoard>,
    shop: Arc<Workshop>,
    dir: PathBuf,
}

impl Drop for Rig {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn rig(name: &str, lang: Lang) -> Rig {
    let dir = std::env::temp_dir().join(format!("boreal-atelier-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let seats = GUEST_PARAMS.iter().flat_map(|seat| {
        let knobs = seat[1..].iter().map(|k| (*k, 0.5, 0.5));
        std::iter::once((seat[0], 0.0, 1.0)).chain(knobs)
    });
    let params: Vec<_> = seats.chain([("out_volume", 0.75, 0.75)]).collect();
    let bridge = FakeBridge::new(&params);
    let board = Arc::new(SharedBoard::default());
    let shop = Workshop::at(&dir.join("atelier"), "http://127.0.0.1:9");
    let boreal = BorealUi::new(
        Box::new(bridge.clone()),
        Arc::new(Shared::default()),
        UserSettings {
            language: Some(lang),
            ..UserSettings::default()
        },
    )
    .with_settings_path(dir.join("settings.toml"))
    .with_shop(shop.clone())
    .with_board(board.clone());
    let builder = Harness::builder()
        .with_size(vec2(1200.0, 870.0))
        .with_step_dt(1.0 / 60.0);
    #[cfg(feature = "snapshots")]
    // Only the images need a renderer: eight of them at once are slow, and
    // Mesa's crashed once on GitHub.
    let builder = if name == "shots" {
        builder.wgpu()
    } else {
        builder
    };
    let mut h = builder.build_ui_state(|ui, boreal: &mut BorealUi| boreal.ui(ui), boreal);
    h.run_steps(2);
    h.state_mut().open_atelier(None);
    h.run_steps(2);
    Rig {
        h,
        bridge,
        board,
        shop,
        dir,
    }
}

impl Rig {
    fn press(&mut self, label: &str) {
        let at = self.h.get_by_label(label).rect().center();
        self.click(at);
    }

    fn click(&mut self, at: Pos2) {
        self.h.event(Event::PointerMoved(at));
        for pressed in [true, false] {
            self.button(at, pressed);
        }
        self.h.run_steps(2);
    }

    fn button(&mut self, pos: Pos2, pressed: bool) {
        self.h.event(Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        self.h.run_steps(1);
    }

    fn drag(&mut self, path: &[Pos2]) {
        self.h.event(Event::PointerMoved(path[0]));
        self.button(path[0], true);
        for at in &path[1..] {
            self.h.event(Event::PointerMoved(*at));
            self.h.run_steps(1);
        }
        self.button(path[path.len() - 1], false);
        self.h.run_steps(2);
    }

    fn key(&mut self, key: Key, modifiers: Modifiers) {
        self.h.key_press_modifiers(modifiers, key);
        self.h.run_steps(2);
    }

    /// Half a second goes by.
    fn wait(&mut self) {
        self.h.run_steps(30);
    }

    fn open(&self) -> &Open {
        let atelier = self.h.state().atelier().expect("L'atelier is closed");
        atelier.open.as_ref().expect("nothing on the bench")
    }

    fn parts(&self) -> Vec<String> {
        let id = |b: &serde_json::Value| b["id"].as_str().unwrap().to_owned();
        self.open().work.circuit().iter().map(id).collect()
    }

    fn saved(&self) -> Vec<Work> {
        let library = self.shop.library();
        library
            .drafts()
            .iter()
            .map(|(_, d)| d.work.clone())
            .collect()
    }
}

/// The whole way: from EMBER, a change is heard, undone, kept and put on
/// the board; the project has it and so does the player.
#[test]
fn a_pedal_is_made_heard_and_kept() {
    let mut r = rig("whole", Lang::Fr);
    r.press("Partir de EMBER");
    assert_eq!(r.open().work.name(), "EMBER");
    assert!(r.board.trying(), "it is heard at once");
    assert!(
        r.board.read().guests().next().is_none(),
        "the project is as it was"
    );
    assert_eq!(r.bridge.normalized(GUEST_PARAMS[0][0]), 1.0);
    r.wait();
    assert!(r.saved().is_empty(), "nothing was changed yet");

    let before = r.parts();
    r.press("Retirer");
    assert_eq!(r.parts().len(), before.len() - 1);
    r.key(Key::Z, Modifiers::COMMAND);
    assert_eq!(r.parts(), before);
    r.press("Refaire");
    assert_eq!(r.parts().len(), before.len() - 1);
    r.wait();
    assert_eq!(r.saved().len(), 1);
    assert_eq!(r.saved()[0].pedal, r.open().work.pedal);

    r.press("Mettre sur le pédalier");
    r.wait();
    assert!(!r.board.trying());
    let (pedal, made) = {
        let board = r.board.read();
        let (id, guest) = board.guests().next().unwrap();
        (id.to_owned(), guest.made.clone())
    };
    assert_eq!(pedal, r.open().pedal);
    assert_eq!(made.json(), &r.open().work.pedal);
    r.press("Mes pédales");
    r.press("Fermer");
    assert!(r.h.state().atelier().is_none());
    assert_eq!(r.board.read().guests().count(), 1);
}

/// The knobs of the front are the host's: they come in, and stay in place
/// when a change is undone.
#[test]
fn the_front_plays() {
    let mut r = rig("front", Lang::Fr);
    r.press("Partir de EMBER");
    let knob = GUEST_PARAMS[0][1];
    let first = r.open().guest.made.knobs[0].id.clone();
    r.bridge.begin(knob);
    r.bridge.set_normalized(knob, 0.9);
    r.bridge.end(knob);
    r.h.run_steps(2);
    assert!((r.open().work.values[&first] - 9.0).abs() < 1e-5);
    r.press("Retirer");
    r.press("Annuler");
    assert!((r.bridge.normalized(knob) - 0.9).abs() < 1e-6);
    // Without the first knob, the second one's parameter is the first.
    let second = r.open().guest.made.knobs[1].id.clone();
    let k2 = GUEST_PARAMS[0][2];
    r.bridge.set_normalized(k2, 0.2);
    r.h.run_steps(2);
    r.press("Nom et apparence");
    let label = r.open().guest.made.knobs[0].label[0].clone();
    r.press(&format!("Enlever {label}"));
    assert_eq!(r.open().guest.made.knobs[0].id, second);
    assert!((r.bridge.normalized(knob) - 0.2).abs() < 1e-6);
}

/// A curve is drawn with the pen, a part is dragged, one is added.
#[test]
fn the_circuit_changes_by_hand() {
    let mut r = rig("hand", Lang::Fr);
    r.press("Partir de EMBER");
    let i = r.open().part().unwrap();
    assert_eq!(r.open().work.circuit()[i]["block"], "clip");
    let y = r.h.get_by_label("Point 9 de la courbe").rect().center();
    r.drag(&[
        y + vec2(40.0, 0.0),
        y + vec2(70.0, -30.0),
        y + vec2(120.0, -50.0),
    ]);
    let points = r.open().work.circuit()[i]["points"].clone();
    let at = |k: usize| points[k][1].as_f64().unwrap();
    assert!(at(14) > 0.3 && (at(14) + at(2)).abs() < 1e-9, "{points}");
    r.press("Comme avant");
    assert!(r.open().work.circuit()[i].get("points").is_none());

    let before = r.parts();
    r.press("Ajouter une pièce ici, position 1");
    r.press("Retard");
    assert_eq!(r.parts().len(), before.len() + 1);
    assert!(r.parts()[0].starts_with("delay"));
    assert_eq!(r.open().picked, Some(r.parts()[0].clone()));

    // To the other end.
    let delay = r.h.get_all_by_label("Retard").next().unwrap().rect();
    let end =
        r.h.get_all_by_label_contains("Ajouter une pièce ici")
            .last()
            .unwrap();
    let (from, to) = (delay.center_top() + vec2(0.0, 30.0), end.rect().center());
    r.drag(&[from, from + vec2(20.0, 20.0), to]);
    assert!(
        r.parts().last().unwrap().starts_with("delay"),
        "{:?}",
        r.parts()
    );
}

/// A value goes from fixed to a new screw, which turns it.
#[test]
fn a_new_screw_turns_a_value() {
    let mut r = rig("screw", Lang::Fr);
    r.press("Partir de Vide");
    r.press("Ajouter une pièce ici, position 1");
    r.press("Filtre");
    r.press("Fréquence, réglé par: Fixe");
    r.press("Nouvelle vis");
    let trims = r.open().guest.made.trims.clone();
    assert_eq!((trims.len(), trims[0].label[0].as_str()), (1, "Fréquence"));
    let before = r.open().work.at(0, "freq", 0.0);
    let screw = pos2(120.0, 552.0);
    r.drag(&[screw, screw - vec2(0.0, 40.0), screw - vec2(0.0, 80.0)]);
    assert!(r.open().work.at(0, "freq", 0.0) > before * 1.3);
}

/// The project's version of a pedal is not the player's any more: a change
/// makes another pedal, and the player's stays.
#[test]
fn a_project_keeps_its_own_version() {
    let mut r = rig("version", Lang::Fr);
    r.press("Partir de BURR");
    r.press("Mettre sur le pédalier");
    r.wait();
    let old = r.open().pedal;
    let id = r.open().id().to_owned();
    r.press("Mes pédales");
    let mut other = r.saved()[0].clone();
    other.set_paint("#24506b");
    r.shop.library().put(&id, "burr", other.clone()).unwrap();
    r.h.state_mut().open_atelier(Some(old));
    r.wait();
    assert!(r.open().mine.is_some());
    r.press("Retirer");
    r.wait();
    assert_ne!(r.open().pedal, old);
    assert_eq!(r.open().work.name(), "BURR 2");
    assert_eq!(r.saved().len(), 2);
    assert!(r.saved().contains(&other), "the player's stays");
    let board = r.board.read();
    let on_board: Vec<_> = board
        .guests()
        .map(|(id, g)| (id, g.made.name.as_str()))
        .collect();
    assert_eq!(on_board, [(r.open().pedal, "BURR 2")]);
}

#[test]
fn a_pedal_leaves_and_comes_back() {
    let mut r = rig("leaves", Lang::En);
    r.press("Start from HOWL");
    r.press("Remove");
    r.wait();
    r.press("Name and look");
    r.press("Delete this pedal");
    assert!(r.saved().is_empty() && !r.board.trying());
    r.press("Put back");
    assert_eq!(r.saved().len(), 1);
    // Escape goes out.
    r.key(Key::Escape, Modifiers::NONE);
    assert!(r.h.state().atelier().is_none());
}

/// Every part of every pedal opens in the panel, in both languages.
#[test]
fn every_part_has_its_page() {
    for lang in [Lang::Fr, Lang::En] {
        let mut r = rig("pages", lang);
        for (id, _) in starts() {
            r.h.state_mut().open_atelier(None);
            r.h.run_steps(1);
            let name = match (*id, lang) {
                ("vide", Lang::Fr) => "Vide".to_owned(),
                ("vide", Lang::En) => "Empty".to_owned(),
                (id, _) => id.to_uppercase(),
            };
            r.press(&format!(
                "{} {name}",
                ["Partir de", "Start from"][usize::from(lang == Lang::En)]
            ));
            for part in r.parts() {
                r.h.state_mut().look_at(&part);
                r.h.run_steps(1);
                assert!(r.open().refused.is_none(), "{id} {part}");
            }
            r.key(Key::Escape, Modifiers::NONE);
        }
    }
}

#[cfg(feature = "snapshots")]
#[test]
fn snapshot_the_atelier() {
    let mut r = rig("shots", Lang::Fr);
    r.h.snapshot("snapshot_atelier_empty");
    r.press("Partir de EMBER");
    r.h.event(Event::PointerMoved(pos2(5.0, 865.0)));
    r.h.run_steps(2);
    r.h.snapshot("snapshot_atelier_clip");
    let filter = r
        .open()
        .work
        .circuit()
        .iter()
        .position(|b| b["shape"] == "peak");
    let filter = filter.unwrap_or(0);
    let id = r.parts()[filter].clone();
    r.h.state_mut().look_at(&id);
    r.h.run_steps(2);
    r.h.snapshot("snapshot_atelier_filter");
    r.press("Nom et apparence");
    r.press("Lac");
    r.wait();
    r.h.snapshot("snapshot_atelier_identity");
    r.press("Ajouter une pièce ici, position 2");
    r.h.snapshot("snapshot_atelier_tray");
    r.press("Mettre sur le pédalier");
    r.press("Mes pédales");
    for name in ["ANVIL", "WAKE"] {
        r.press(&format!("Partir de {name}"));
        if name == "WAKE" {
            r.h.run_steps(2);
            r.h.snapshot("snapshot_atelier_wake");
        }
        r.press("Retirer");
        r.wait();
        r.press("Mes pédales");
    }
    r.h.event(Event::PointerMoved(pos2(5.0, 865.0)));
    r.h.run_steps(2);
    r.h.snapshot("snapshot_atelier_home");
}
