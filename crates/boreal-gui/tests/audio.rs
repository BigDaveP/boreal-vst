//! The sound card in the application's window: its button on the floor, and
//! the sheet that chooses it. In a host there is neither.

use boreal_gui::audio::{AudioAsk, AudioDesk, AudioState, AudioStatus, AudioTrouble};
use boreal_gui::bridge::FakeBridge;
use boreal_gui::i18n::Lang;
use boreal_gui::{BorealUi, Shared, UserSettings};
use egui::{Key, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct FakeDesk {
    state: Mutex<Arc<AudioState>>,
    asked: Mutex<Vec<AudioAsk>>,
}

impl AudioDesk for FakeDesk {
    fn state(&self) -> Arc<AudioState> {
        self.state.lock().unwrap().clone()
    }

    fn ask(&self, ask: AudioAsk) {
        self.asked.lock().unwrap().push(ask);
    }
}

fn card() -> AudioState {
    AudioState {
        systems: vec!["WASAPI".into(), "ASIO".into()],
        inputs: vec![
            "Réseau de microphones".into(),
            "Analogue 1 + 2 (Focusrite USB Audio)".into(),
        ],
        input: Some(1),
        channels: 2,
        outputs: vec!["Haut-parleurs (Focusrite USB Audio)".into()],
        output: Some(0),
        rates: vec![44_100, 48_000],
        rate: 48_000,
        buffers: vec![64, 128, 256],
        buffer: 128,
        status: AudioStatus::Playing { delay_ms: 6.4 },
        ..AudioState::default()
    }
}

struct Rig {
    h: Harness<'static, BorealUi>,
    desk: Arc<FakeDesk>,
    shared: Arc<Shared>,
}

fn rig(state: Option<AudioState>) -> Rig {
    let desk = Arc::new(FakeDesk::default());
    let shared = Arc::new(Shared::default());
    let mut boreal = BorealUi::new(
        Box::new(FakeBridge::new(&[("out_volume", 0.75, 0.75)])),
        shared.clone(),
        UserSettings {
            language: Some(Lang::Fr),
            ..UserSettings::default()
        },
    );
    if let Some(state) = state {
        *desk.state.lock().unwrap() = Arc::new(state);
        boreal = boreal.with_audio(desk.clone());
    }
    let builder = Harness::builder()
        .with_size(vec2(1200.0, 870.0))
        .with_step_dt(1.0 / 60.0);
    #[cfg(feature = "snapshots")]
    let builder = builder.wgpu();
    let mut h = builder.build_ui_state(|ui, boreal: &mut BorealUi| boreal.ui(ui), boreal);
    h.run_steps(2);
    Rig { h, desk, shared }
}

impl Rig {
    fn click(&mut self, label: &str) {
        self.h.get_by_label(label).click();
        self.h.run_steps(3);
    }

    fn set(&mut self, change: impl FnOnce(&mut AudioState)) {
        let mut state = card();
        change(&mut state);
        *self.desk.state.lock().unwrap() = Arc::new(state);
        self.h.run_steps(2);
    }

    fn asked(&self) -> Vec<AudioAsk> {
        std::mem::take(&mut self.desk.asked.lock().unwrap())
    }
}

#[test]
fn a_host_has_no_sound_card() {
    let r = rig(None);
    assert!(r.h.query_by_label_contains("Carte de son").is_none());
    assert!(r.h.query_by_label_contains("guitare").is_none());
}

#[test]
fn each_setting_is_asked_for() {
    let mut r = rig(Some(card()));
    r.click("Latence 6,4 ms");
    for (list, choice, ask) in [
        (
            "Guitare: Analogue 1 + 2 (Focusrite USB Audio)",
            "Réseau de microphones",
            AudioAsk::Input(Some(0)),
        ),
        (
            "Guitare: Analogue 1 + 2 (Focusrite USB Audio)",
            "Aucune",
            AudioAsk::Input(None),
        ),
        ("Fréquence: 48 kHz", "44,1 kHz", AudioAsk::Rate(0)),
        (
            "Tampon: 128 échantillons, 2,7 ms",
            "64 échantillons, 1,3 ms",
            AudioAsk::Buffer(0),
        ),
    ] {
        r.click(list);
        r.click(choice);
        assert_eq!(r.asked(), [ask], "{list}");
    }
    r.click("ASIO");
    assert_eq!(r.asked(), [AudioAsk::System(1)]);

    // Eight inputs: which two.
    r.set(|s| s.channels = 8);
    r.click("Prises: 1 et 2");
    r.click("5 et 6");
    assert_eq!(r.asked(), [AudioAsk::Channel(4)]);
}

#[test]
fn escape_closes_the_list_then_the_sheet() {
    let mut r = rig(Some(card()));
    r.click("Latence 6,4 ms");
    r.click("Fréquence: 48 kHz");
    assert!(r.h.query_by_label("44,1 kHz").is_some());
    r.h.key_press(Key::Escape);
    r.h.run_steps(2);
    assert!(r.h.query_by_label("44,1 kHz").is_none());
    assert!(r.h.query_by_label("Fréquence: 48 kHz").is_some());
    r.h.key_press(Key::Escape);
    r.h.run_steps(2);
    assert!(r.h.query_by_label("Fréquence: 48 kHz").is_none());
}

#[test]
fn the_window_opens_on_the_question() {
    let mut r = rig(None);
    let desk = Arc::new(FakeDesk::default());
    *desk.state.lock().unwrap() = Arc::new(AudioState {
        input: None,
        status: AudioStatus::NoInput,
        ..card()
    });
    let settings = UserSettings {
        language: Some(Lang::Fr),
        ..UserSettings::default()
    };
    let path = std::env::temp_dir().join(format!("boreal-audio-{}", std::process::id()));
    let mut boreal = BorealUi::new(Box::new(FakeBridge::new(&[])), r.shared.clone(), settings)
        .with_settings_path(path.join("settings.toml"))
        .with_audio(desk);
    boreal.editor_opened();
    *r.h.state_mut() = boreal;
    r.h.run_steps(2);
    assert!(r.h.query_by_label("Guitare: Aucune").is_some());
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn trouble_says_what_to_do() {
    let mut r = rig(Some(card()));
    r.click("Latence 6,4 ms");
    r.set(|s| s.status = AudioStatus::Trouble(AudioTrouble::Busy));
    assert!(r.h.query_by_label_contains("Un autre logiciel").is_some());
    r.click("Réessayer");
    assert_eq!(r.asked(), [AudioAsk::Again]);
}

#[cfg(feature = "snapshots")]
#[test]
fn snapshot_the_sound_card() {
    let mut r = rig(Some(card()));
    r.shared.in_peak.store(0.2);
    r.click("Latence 6,4 ms");
    r.h.hover_at(egui::pos2(1190.0, 860.0));
    r.h.run_steps(30);
    r.h.snapshot("snapshot_audio");
    r.click("Tampon: 128 échantillons, 2,7 ms");
    r.h.snapshot("snapshot_audio_list");
    r.h.key_press(Key::Escape);
    r.set(|s| s.status = AudioStatus::Trouble(AudioTrouble::Gone));
    r.h.snapshot("snapshot_audio_gone");
}
