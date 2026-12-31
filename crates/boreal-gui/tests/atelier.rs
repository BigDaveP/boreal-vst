//! L'atelier in the window: a pedal is made, changed, heard and kept.

use boreal_atelier::{Work, Workshop, market};
use boreal_gui::atelier::{Open, starts};
use boreal_gui::board::GUEST_PARAMS;
use boreal_gui::bridge::FakeBridge;
use boreal_gui::i18n::Lang;
use boreal_gui::{BorealUi, Bridge, Shared, SharedBoard, UserSettings};
use egui::{Event, Key, Modifiers, PointerButton, Pos2, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::{Value as Json, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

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
    rig_with(name, lang, "http://127.0.0.1:9")
}

fn rig_with(name: &str, lang: Lang, site: &str) -> Rig {
    let dir = std::env::temp_dir().join(format!("boreal-atelier-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let seats = GUEST_PARAMS.iter().flat_map(|seat| {
        let knobs = seat[1..].iter().map(|k| (*k, 0.5, 0.5));
        std::iter::once((seat[0], 0.0, 1.0)).chain(knobs)
    });
    let params: Vec<_> = seats.chain([("out_volume", 0.75, 0.75)]).collect();
    let bridge = FakeBridge::new(&params);
    let board = Arc::new(SharedBoard::default());
    let shop = Workshop::at(&dir.join("atelier"), site);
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
    let builder = if name.starts_with("shots") {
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

    /// The panel, down to its last line.
    fn foot(&mut self) {
        self.h.event(Event::PointerMoved(pos2(1000.0, 700.0)));
        self.h.run_steps(1);
        self.h.event(Event::MouseWheel {
            source: egui::MouseWheelSource::Wheel,
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0.0, -2000.0),
            phase: egui::TouchPhase::Move,
            modifiers: Modifiers::NONE,
        });
        self.h.run_steps(30);
    }

    /// Until the network's thread did what is asked.
    fn until(&mut self, what: &str, done: impl Fn(&Workshop) -> bool) {
        let end = Instant::now() + Duration::from_secs(10);
        while !done(&self.shop) {
            assert!(Instant::now() < end, "{what}");
            std::thread::sleep(Duration::from_millis(5));
        }
        self.h.run_steps(2);
    }

    /// Writes `words` in the field `label`.
    fn type_in(&mut self, label: &str, words: &str) {
        self.press(label);
        self.key(Key::A, Modifiers::COMMAND);
        self.h.event(Event::Text(words.to_owned()));
        self.h.run_steps(2);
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

/// The website, as far as the marketplace goes: what each player made is
/// there, `sam` is who signs in, and the pedals they send are in what is
/// returned.
fn website() -> (String, Arc<Mutex<Vec<Json>>>) {
    let sent: Arc<Mutex<Vec<Json>>> = Arc::default();
    let shelf = |id: &str, by: &str, from: usize, paint: &str, about: &str, more: Json| {
        let mut work = boreal_gui::atelier::work_of(&starts()[from].1).copy(|_| false);
        work.set_name(&id[id.find('.').unwrap() + 1..].replace('-', " "));
        work.set_paint(paint);
        market::set_about(&mut work, about);
        for (key, v) in more.as_object().unwrap() {
            work.pedal[key] = v.clone();
        }
        json!({ "id": id, "by": by, "out": 1, "pedal": work.pedal })
    };
    let ours = |name: &str, i: usize| {
        let pedal = starts()[i].1.made.json().clone();
        json!({ "id": name, "by": "Boréal", "out": 0, "pedal": pedal })
    };
    let free = |licence: &str| json!({ "licence": licence });
    let copied = json!({ "licence": "GPL-3.0-or-later",
        "credits": ["EMBER, Boréal (GPL-3.0-or-later)"] });
    let all = json!([
        shelf(
            "nadia.brume",
            "nadia",
            1,
            "#24506b",
            "Un lac le matin, juste avant que ça craque.",
            copied
        ),
        shelf(
            "karl.verglas",
            "karl",
            2,
            "#a9c4d4",
            "Froide et coupante, sans pitié.",
            free("GPL-3.0-or-later")
        ),
        shelf(
            "nadia.tourbe",
            "nadia",
            3,
            "#5b4639",
            "Grasse comme la terre mouillée.",
            free("CC-BY-4.0")
        ),
        shelf(
            "lou-ann.vigie",
            "lou-ann",
            6,
            "#e2ddd0",
            "Pousse l’ampli sans le changer.",
            free("CC0-1.0")
        ),
        shelf(
            "theo.dortoir",
            "theo",
            8,
            "#4c4a80",
            "Tourne lentement, comme un plafond la nuit.",
            free("CC-BY-4.0")
        ),
        ours("ember", 1),
        ours("anvil", 2),
        ours("burr", 3),
        ours("whorl", 8),
        ours("wake", 9),
    ]);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let there = sent.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut lines = BufReader::new(stream.try_clone().unwrap());
            let (mut first, mut long) = (String::new(), 0);
            if lines.read_line(&mut first).unwrap_or(0) == 0 {
                continue;
            }
            loop {
                let mut line = String::new();
                lines.read_line(&mut line).unwrap();
                if let Some(n) = line.to_lowercase().strip_prefix("content-length:") {
                    long = n.trim().parse().unwrap();
                }
                if line.trim().is_empty() {
                    break;
                }
            }
            let mut body = vec![0; long];
            lines.read_exact(&mut body).unwrap();
            let body: Json = serde_json::from_slice(&body).unwrap_or(Json::Null);
            let path = first.split(' ').nth(1).unwrap();
            let mut sent = there.lock().unwrap();
            let (mut status, mut said) = (200, Json::Null);
            match (
                first.split(' ').next().unwrap(),
                path.strip_prefix("/api/atelier/shop/"),
            ) {
                (_, Some("market")) => said = all.clone(),
                (_, Some("pair")) => said = json!({ "token": "t0k", "pseudo": "sam" }),
                (_, Some("drafts")) => {
                    said = json!({ "now": 1, "took": {}, "left": [], "drafts": [] });
                }
                ("POST", Some("pedals")) if body["name"] == "TROP FORT" => {
                    status = 422;
                    said = json!({ "says": "Le serveur a mesuré autre chose que la page.", "verdicts": [
                        { "good": false, "says": "Volume en l’allumant : +15,2 dB",
                          "more": "Baisse-le de 3,2 dB au moins." },
                        { "good": true, "says": "Crête la plus forte : -4,1 dB" },
                        { "good": true, "says": "Chaque bouton et chaque vis change le son" },
                        { "good": true, "says": "Silencieuse quand tu ne joues pas" }] });
                }
                ("POST", Some("pedals")) => {
                    // The server writes the sheet; what it is sent is most of it.
                    let mut pedal = body.clone();
                    pedal["about"] = json!({ "fr": body["about"], "en": body["about"] });
                    pedal["face"] = json!({ "enclosure": "stomp", "paint": body["paint"] });
                    let id = format!("sam.{}", body["name"].as_str().unwrap().to_lowercase());
                    sent.retain(|p| p["id"] != id.as_str());
                    sent.insert(
                        0,
                        json!({ "id": id, "from": body["from"], "state": "sent",
                        "sent": 1_798_675_200_000_u64, "pedal": pedal }),
                    );
                }
                ("DELETE", _) => sent.clear(),
                _ => {}
            }
            if said.is_null() {
                said = json!({ "pseudo": "sam", "pedals": *sent });
            }
            let said = said.to_string();
            let _ = write!(
                stream,
                "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{said}",
                said.len()
            );
        }
    });
    (url, sent)
}

/// A pedal of the marketplace is played as it is, then becomes the
/// player's when they ask for it, or when they change it.
#[test]
fn a_pedal_of_the_marketplace_is_tried_then_kept() {
    let (url, _) = website();
    let mut r = rig_with("market", Lang::Fr, &url);
    r.press("Marketplace");
    r.until("the marketplace", |s| s.market().turn > 0);
    r.type_in("Un nom, un son, un musicien", "nadia");
    let there = |r: &Rig, name: &str| r.h.query_by_label(name).is_some();
    assert!(there(&r, "TOURBE par nadia") && !there(&r, "VERGLAS par karl"));
    r.key(Key::Escape, Modifiers::NONE);
    assert!(there(&r, "VERGLAS par karl"), "the search goes first");

    r.press("BRUME par nadia");
    assert!(r.board.trying(), "it is heard at once");
    assert_eq!(r.open().from, "nadia.brume");
    let knob = GUEST_PARAMS[0][1];
    r.bridge.set_normalized(knob, 0.9);
    r.wait();
    r.press("Marketplace");
    assert!(r.saved().is_empty(), "trying keeps nothing");

    r.press("BRUME par nadia");
    r.press("Ajouter à mes pédales");
    assert_eq!(r.saved().len(), 1);
    assert_eq!(r.saved()[0].pedal["face"]["paint"], "#24506b");
    r.press("Marketplace");
    // Changed, it is another of the player's; undone, it still is.
    r.press("BRUME par nadia");
    let part = r.parts()[0].clone();
    r.h.state_mut().look_at(&part);
    r.h.run_steps(1);
    r.press("Retirer");
    r.wait();
    assert_eq!((r.saved().len(), r.open().work.name()), (2, "BRUME 2"));
    r.press("Annuler");
    assert_eq!(r.open().work.name(), "BRUME 2");
    // A drawing of Boréal stays on its own pedals; the board keeps it too.
    r.press("Marketplace");
    r.press("WAKE par Boréal");
    r.press("Mettre sur le pédalier");
    r.wait();
    assert_eq!(r.saved().len(), 3);
    assert_eq!(r.open().work.pedal["face"]["paint"], "#b4babf");
    let board = r.board.read();
    let made = &board.guest(r.open().pedal).unwrap().made;
    assert_eq!(made.json(), &r.open().work.pedal);
}

/// From a pedal in progress to one that waits, with every stop on the way.
#[test]
fn a_pedal_is_published() {
    let (url, sent) = website();
    let mut r = rig_with("publish", Lang::Fr, &url);
    r.press("Partir de Vide");
    r.press("Publier");
    r.press("Lac");
    r.type_in("Nom", "TROP FORT");
    assert!(
        r.h.query_by_label("Envoyer").is_none(),
        "not without an account"
    );
    r.type_in("Code du compte", "ABCD-2345");
    r.press("Connecter");
    r.until("the account", |s| s.account().sent.is_some());
    r.press("Envoyer");
    assert!(
        r.shop.account().sending.is_none(),
        "it says nothing of its sound"
    );
    r.type_in("Comment elle sonne", "Claire et froide comme un lac.");
    r.press("Envoyer");
    let refused = |s: &Workshop| s.account().sending.is_some_and(|s| s.refused.is_some());
    r.until("the refusal", refused);
    assert!(sent.lock().unwrap().is_empty());
    r.type_in("Nom", "FROST");
    r.foot();
    r.press("Envoyer");
    r.until("the pedal", |s| s.account().sending.is_none());
    let got = sent.lock().unwrap()[0].clone();
    assert_eq!(
        (&got["from"], &got["pedal"]["licence"]),
        (&json!("vide"), &json!("CC-BY-4.0"))
    );
    assert_eq!(got["pedal"]["paint"], "#24506b");
    assert!(
        r.h.query_by_label("Envoyer").is_none(),
        "nothing new to send"
    );
    // Changed since, it can go again; then it comes back.
    r.press("Glace");
    assert!(r.h.query_by_label("Envoyer cette version").is_some());
    r.press("Annuler l’envoi");
    r.until("it is back", |s| {
        s.account().sent.is_some_and(|s| s.is_empty())
    });
    assert!(r.h.query_by_label("Envoyer").is_some());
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
    let screw = pos2(120.0, 594.0);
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

#[cfg(feature = "snapshots")]
#[test]
fn snapshot_the_marketplace() {
    let (url, sent) = website();
    let mut r = rig_with("shots-market", Lang::Fr, &url);
    let away = |r: &mut Rig| {
        r.h.event(Event::PointerMoved(pos2(5.0, 865.0)));
        r.h.run_steps(2);
    };
    r.press("Marketplace");
    r.until("the marketplace", |s| s.market().turn > 0);
    away(&mut r);
    r.h.snapshot("snapshot_market");
    r.press("BRUME par nadia");
    away(&mut r);
    r.h.snapshot("snapshot_market_sheet");
    r.press("Marketplace");
    r.press("VIGIE par lou-ann");
    r.press("Ajouter à mes pédales");
    r.press("Publier");
    away(&mut r);
    r.h.snapshot("snapshot_publish");
    r.shop.join("ABCD-2345");
    r.until("the account", |s| s.account().sent.is_some());
    r.type_in("Nom", "TROP FORT");
    r.foot();
    r.press("Envoyer");
    let refused = |s: &Workshop| s.account().sending.is_some_and(|s| s.refused.is_some());
    r.until("the refusal", refused);
    r.foot();
    r.h.snapshot("snapshot_publish_refused");
    r.type_in("Nom", "VIGIE 2");
    r.press("Envoyer");
    r.until("the pedal", |s| s.account().sending.is_none());
    away(&mut r);
    r.h.snapshot("snapshot_publish_waits");
    // Answered.
    {
        let mut sent = sent.lock().unwrap();
        sent[0]["state"] = "back".into();
        sent[0]["word"] =
            "Belle idée. Le volume monte trop d’un coup : resserre LEVEL, puis renvoie-la.".into();
    }
    r.shop.news();
    r.until("the answer", |s| {
        s.account()
            .sent
            .is_some_and(|s| s[0].state == boreal_atelier::State::Back)
    });
    away(&mut r);
    r.h.snapshot("snapshot_publish_back");
    r.press("Marketplace");
    r.press("Mes pédales");
    away(&mut r);
    r.h.snapshot("snapshot_atelier_sent");
}
