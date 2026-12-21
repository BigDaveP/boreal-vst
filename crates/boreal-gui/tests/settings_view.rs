//! The settings panel: the calibration wizard, the reference A, 0 VU, the
//! window size and the language; save errors; the panel against the tuner;
//! the window scale across a reopen.

use boreal_gui::app::{ScaleRequest, apply_pending_scale};
use boreal_gui::assets::Manifest;
use boreal_gui::bridge::FakeBridge;
use boreal_gui::i18n::{self, Lang, Text, tr};
use boreal_gui::settings::{UiScale, UserSettings};
use boreal_gui::shared::{CAL_DONE, CAL_IDLE, CAL_MEASURING};
use boreal_gui::views::settings::EMBER_500;
use boreal_gui::{BorealUi, Shared, create_editor};
use egui::accesskit::{Role, Toggled};
use egui::{Key, Pos2, Rect, Shape, ViewportCommand, ViewportId, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use nice_plug_core::editor::Editor;
use nice_plug_core::editor::dpi::NativeSize;
use nice_plug_core::params::Params;
use nice_plug_core::params::internals::ParamPtr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;

const DT: f32 = 1.0 / 60.0;

fn fr() -> UserSettings {
    UserSettings {
        language: Some(Lang::Fr),
        ..UserSettings::default()
    }
}

/// A fresh, empty temporary folder.
fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "boreal-gui-settings-view-{}-{name}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Files left in `dir` other than `keep`.
fn other_files(dir: &Path, keep: &str) -> Vec<String> {
    std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n != keep)
        .collect()
}

/// The interface the harness drives: one frame of the window, then what
/// the editor does after it (the window scale goes to the adapter).
fn frame(ui: &mut egui::Ui, boreal: &mut BorealUi) {
    boreal.ui(ui);
    apply_pending_scale(ui.ctx(), boreal);
}

struct Rig {
    h: Harness<'static, BorealUi>,
    bridge: FakeBridge,
    shared: Arc<Shared>,
    dir: PathBuf,
    path: PathBuf,
}

impl Drop for Rig {
    fn drop(&mut self) {
        make_writable(&self.dir);
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn rig(name: &str, settings: UserSettings) -> Rig {
    let dir = temp_dir(name);
    rig_at(dir.clone(), dir.join("settings.toml"), settings)
}

fn rig_at(dir: PathBuf, path: PathBuf, settings: UserSettings) -> Rig {
    let shared = Arc::new(Shared::default());
    let bridge = FakeBridge::new(&[("out_volume", 0.75, 0.75), ("ember_on", 0.0, 0.0)]);
    let boreal = BorealUi::new(Box::new(bridge.clone()), shared.clone(), settings)
        .with_settings_path(path.clone());
    Rig {
        h: window(boreal, 1.0),
        bridge,
        shared,
        dir,
        path,
    }
}

/// A 1200 × 870 window on `boreal`, two frames in.
fn window(boreal: BorealUi, ppp: f32) -> Harness<'static, BorealUi> {
    let mut h = Harness::builder()
        .with_size(vec2(1200.0, 870.0))
        .with_pixels_per_point(ppp)
        .with_step_dt(DT)
        .build_ui_state(frame, boreal);
    h.run_steps(2);
    h
}

fn cog() -> Pos2 {
    let o = &Manifest::embedded().objects["topbar"];
    let [x, y, w, h] = o.hits.iter().find(|h| h.name == "cog").unwrap().rect;
    pos2(o.x + x + w / 2.0, o.y + y + h / 2.0)
}

fn tn1_big(zone: &str) -> Pos2 {
    let o = &Manifest::embedded().objects["tn1_big"];
    let [x, y, w, h] = o.hits.iter().find(|h| h.name == zone).unwrap().rect;
    pos2(o.x + x + w / 2.0, o.y + y + h / 2.0)
}

impl Rig {
    fn frames(&mut self, n: usize) {
        self.h.run_steps(n);
    }

    /// Hover, press, release, and two more frames.
    fn click(&mut self, at: Pos2) {
        self.h.hover_at(at);
        self.h.step();
        self.h.drag_at(at);
        self.h.step();
        self.h.drop_at(at);
        self.h.step();
        self.frames(2);
    }

    fn open_panel(&mut self) {
        assert!(!self.panel_open());
        self.click(cog());
        assert!(self.panel_open(), "the cog did not open the panel");
    }

    fn panel_open(&self) -> bool {
        self.h.state().settings_open()
    }

    /// The rectangle of the widget labelled `label`.
    fn rect_of(&self, label: &str) -> Rect {
        self.h.get_by_label(label).rect()
    }

    fn has(&self, label: &str) -> bool {
        self.h.query_by_label(label).is_some()
    }

    /// Clicks the button labelled `label`.
    fn button(&mut self, label: &str) {
        let node = self.h.get_by_role_and_label(Role::Button, label);
        let at = node.rect().center();
        self.click(at);
    }

    fn saved(&self) -> UserSettings {
        UserSettings::load_from(&self.path)
    }

    fn cal_state(&self) -> u8 {
        self.shared.cal_state.load(Ordering::Acquire)
    }

    /// What the audio thread does: its state after the values.
    fn audio(&mut self, state: u8, progress: f32, suggest: f32) {
        self.shared.cal_request.store(false, Ordering::Relaxed);
        self.shared.cal_progress.store(progress);
        self.shared.cal_suggest.store(suggest);
        self.shared.cal_state.store(state, Ordering::Release);
        self.frames(2);
    }

    /// The share of the progress bar filled in the last frame: the width
    /// of its `ember-500` fill over the width of its track; 0 without one.
    fn bar_fill(&self) -> f32 {
        let track = self.h.get_by_role(Role::ProgressIndicator).rect();
        let fills: Vec<Rect> = self
            .h
            .output()
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                Shape::Rect(r) if r.fill == EMBER_500 && track.contains_rect(r.rect) => {
                    Some(r.rect)
                }
                _ => None,
            })
            .collect();
        assert!(fills.len() <= 1, "{fills:?}");
        fills.first().map_or(0.0, |fill| {
            assert!(
                (fill.left() - track.left()).abs() < 1.5,
                "{fill:?} in {track:?}"
            );
            fill.width() / track.width()
        })
    }
}

/// `v` dBFS as the panel shows it in French: one decimal, a comma and a
/// true minus sign.
fn dbfs_fr(v: f32) -> String {
    i18n::dbfs(v, 1, Lang::Fr)
}

// ------------------------------------------------------------ calibration

#[test]
fn calibration_flow() {
    let mut r = rig("cal-flow", fr());
    r.open_panel();
    assert!(r.has(&dbfs_fr(-12.0)), "the current calibration");
    assert_eq!(dbfs_fr(-12.0), "\u{2212}12,0 dBFS");

    // « Mesurer 5 s » asks the audio thread for a measure.
    r.button("Mesurer 5 s");
    assert!(r.shared.cal_request.load(Ordering::Relaxed));
    assert_eq!(r.cal_state(), CAL_IDLE);
    // Until the audio thread starts, the measure shows at 0 %, and no
    // second measure can be asked.
    assert!(r.has("Joue fort pendant 5 secondes"));
    assert!(!r.has("Mesurer 5 s"));
    assert!(r.bar_fill() < 0.01);

    // Measuring, 40 % done.
    r.audio(CAL_MEASURING, 0.4, f32::NAN);
    assert!(r.has("Joue fort pendant 5 secondes"));
    let bar = r.h.get_by_role(Role::ProgressIndicator);
    assert_eq!(bar.accesskit_node().numeric_value(), Some(0.4f32 as f64));
    let fill = r.bar_fill();
    assert!((fill - 0.4).abs() < 0.01, "{fill}");

    // Done: the suggestion, « Appliquer » and « Annuler ».
    r.audio(CAL_DONE, 1.0, -9.5);
    assert!(r.h.query_by_role(Role::ProgressIndicator).is_none());
    assert!(r.has(&dbfs_fr(-9.5)), "the suggestion");
    r.button("Appliquer");
    assert_eq!(r.shared.cal_dbfs.load(), -9.5);
    assert_eq!(r.h.state().settings().cal_dbfs, -9.5);
    assert_eq!(r.saved().cal_dbfs, -9.5);
    assert_eq!(r.cal_state(), CAL_IDLE, "done goes back to idle");
    assert!(r.has(&dbfs_fr(-9.5)), "the new calibration");
    assert!(r.has("Mesurer 5 s"));
    assert!(!r.has("Appliquer"));

    // « Annuler » changes nothing, and writes nothing.
    r.button("Mesurer 5 s");
    r.audio(CAL_DONE, 1.0, -20.0);
    assert!(r.has(&dbfs_fr(-20.0)));
    std::fs::remove_file(&r.path).unwrap();
    r.button("Annuler");
    assert_eq!(r.shared.cal_dbfs.load(), -9.5);
    assert_eq!(r.h.state().settings().cal_dbfs, -9.5);
    assert!(!r.path.exists(), "Annuler wrote the file");
    assert_eq!(r.cal_state(), CAL_IDLE);
    assert!(!r.has(&dbfs_fr(-20.0)));
    assert!(r.has("Mesurer 5 s"));
}

#[test]
fn calibration_no_signal() {
    for suggest in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let mut r = rig("cal-none", fr());
        r.open_panel();
        r.button("Mesurer 5 s");
        r.audio(CAL_DONE, 1.0, suggest);
        assert!(r.has("Aucun signal clair"), "{suggest}");
        assert!(!r.has("Appliquer"), "{suggest}");
        r.button("Annuler");
        assert_eq!(r.cal_state(), CAL_IDLE);
        assert_eq!(r.shared.cal_dbfs.load(), -12.0);
        assert!(!r.has("Aucun signal clair"));
        assert!(r.has("Mesurer 5 s"));
    }
}

/// A suggestion outside the calibration range is brought into it.
#[test]
fn calibration_suggestion_is_bounded() {
    let mut r = rig("cal-bounds", fr());
    r.open_panel();
    r.button("Mesurer 5 s");
    r.audio(CAL_DONE, 1.0, 3.0);
    assert!(r.has(&dbfs_fr(0.0)));
    r.button("Appliquer");
    assert_eq!(r.shared.cal_dbfs.load(), 0.0);
}

// ------------------------------------------------------------ save errors

fn make_writable(dir: &Path) {
    if let Ok(meta) = std::fs::metadata(dir) {
        let mut perms = meta.permissions();
        #[allow(clippy::permissions_set_readonly_false)]
        perms.set_readonly(false);
        let _ = std::fs::set_permissions(dir, perms);
    }
}

/// A settings path that cannot be written: in a read-only folder where the
/// system enforces it; otherwise (root, Windows) a folder stands where the
/// file goes, so the final rename fails.
fn unwritable(name: &str) -> (PathBuf, PathBuf) {
    let dir = temp_dir(name);
    let path = dir.join("settings.toml");
    let mut perms = std::fs::metadata(&dir).unwrap().permissions();
    perms.set_readonly(true);
    std::fs::set_permissions(&dir, perms).unwrap();
    let probe = dir.join("probe");
    if std::fs::write(&probe, "x").is_ok() {
        let _ = std::fs::remove_file(&probe);
        make_writable(&dir);
        std::fs::create_dir(&path).unwrap();
    }
    (dir, path)
}

#[test]
fn settings_write_error_is_shown() {
    let (dir, path) = unwritable("write-error");
    let mut r = rig_at(dir, path, fr());
    r.open_panel();
    r.button("Mesurer 5 s");
    r.audio(CAL_DONE, 1.0, -9.5);
    r.button("Appliquer");

    // Applied for the session all the same.
    assert_eq!(r.shared.cal_dbfs.load(), -9.5);
    assert_eq!(r.h.state().settings().cal_dbfs, -9.5);
    assert_eq!(r.cal_state(), CAL_IDLE);
    // The error, under the calibration row.
    let prefix = "Impossible d'enregistrer : ";
    assert!(tr(Text::CouldNotSave, Lang::Fr).starts_with("Impossible d'enregistrer"));
    let error = r.h.get_by_label_contains(prefix).rect();
    assert!(
        error.top() >= r.rect_of("Calibration").bottom(),
        "{error:?}"
    );
    assert!(
        error.bottom() <= r.rect_of("La de référence").top(),
        "{error:?}"
    );
    // No temporary file is left.
    assert_eq!(other_files(&r.dir, "settings.toml"), Vec::<String>::new());

    // The folder can be written again: the next change saves everything,
    // and the error goes.
    make_writable(&r.dir);
    if r.path.is_dir() {
        std::fs::remove_dir(&r.path).unwrap();
    }
    r.button("0 VU +");
    assert!(r.h.query_by_label_contains(prefix).is_none());
    assert_eq!(r.saved().cal_dbfs, -9.5);
    assert_eq!(r.saved().vu_ref_dbfs, -17.0);
}

/// A save from the tuner goes the same way: its error shows in the panel,
/// under the reference A (rule R40: the PITCH buttons change it).
#[test]
fn tuner_save_error_shows_in_the_panel() {
    let (dir, path) = unwritable("tuner-error");
    let mut r = rig_at(dir, path, fr());
    r.shared.tuner_open.store(true, Ordering::Relaxed);
    r.frames(2);
    r.click(tn1_big("pitch_up"));
    assert_eq!(r.h.state().settings().a4_hz, 441.0);
    r.h.key_press(Key::Escape);
    r.frames(2);
    assert!(!r.shared.tuner_open.load(Ordering::Relaxed));

    r.open_panel();
    assert!(r.has("441 Hz"));
    let error =
        r.h.get_by_label_contains("Impossible d'enregistrer : ")
            .rect();
    assert!(
        error.top() >= r.rect_of("La de référence").bottom(),
        "{error:?}"
    );
    assert!(error.bottom() <= r.rect_of("0 VU").top(), "{error:?}");
}

// ---------------------------------------------------------- A4 and 0 VU

#[test]
fn reference_a_and_vu_steppers() {
    let mut r = rig("steppers", fr());
    r.open_panel();
    assert!(r.has("440 Hz"));
    r.button("La de référence +");
    assert!(r.has("441 Hz"));
    assert_eq!(r.h.state().settings().a4_hz, 441.0);
    assert_eq!(r.saved().a4_hz, 441.0);
    for _ in 0..12 {
        r.button("La de référence \u{2212}");
    }
    assert_eq!(r.h.state().settings().a4_hz, 432.0, "bounded at 432");
    assert!(r.has("432 Hz"));
    // At the bound, nothing changes and nothing is written.
    std::fs::remove_file(&r.path).unwrap();
    r.button("La de référence \u{2212}");
    assert!(!r.path.exists());

    assert!(r.has(&i18n::dbfs(-18.0, 0, Lang::Fr)));
    r.button("0 VU \u{2212}");
    assert_eq!(r.h.state().settings().vu_ref_dbfs, -19.0);
    assert!(r.has("\u{2212}19 dBFS"));
    assert_eq!(r.saved().vu_ref_dbfs, -19.0);
    for _ in 0..20 {
        r.button("0 VU +");
    }
    assert_eq!(r.h.state().settings().vu_ref_dbfs, -6.0, "bounded at -6");
}

// ------------------------------------------------------------ window size

#[test]
fn scale_step_resizes() {
    // This window leaves the request where it is, to read it.
    let dir = temp_dir("scale");
    let mut r = rig_at(dir.clone(), dir.join("settings.toml"), fr());
    r.h.state_mut().release_textures();
    let boreal = std::mem::replace(&mut r.h, window(spare(), 1.0)).into_state();
    r.h = Harness::builder()
        .with_size(vec2(1200.0, 870.0))
        .with_step_dt(DT)
        .build_ui_state(|ui, boreal: &mut BorealUi| boreal.ui(ui), boreal);
    r.frames(2);
    r.open_panel();
    assert_eq!(r.h.state().pending_scale(), None);
    assert_eq!(r.h.state().texture_scale(), Some(1));
    // egui's own keyboard zoom would leave the four steps.
    assert!(!r.h.ctx.options(|o| o.zoom_with_keyboard));

    for (percent, scale, size, factor, textures) in [
        (125, UiScale::P125, (1500, 1088), 1.25, 2),
        (150, UiScale::P150, (1800, 1305), 1.5, 2),
        (75, UiScale::P75, (900, 653), 0.75, 1),
        (100, UiScale::P100, (1200, 870), 1.0, 1),
    ] {
        let at = r.rect_of(&i18n::percent(percent, Lang::Fr)).center();
        r.click(at);
        // The request the adapter gets.
        assert_eq!(
            r.h.state().pending_scale(),
            Some(ScaleRequest { size, factor }),
            "{percent}"
        );
        assert_eq!(r.h.state().settings().ui_scale, scale);
        assert_eq!(r.saved().ui_scale, scale);
        // Applied: egui zooms, and the images follow.
        let ctx = r.h.ctx.clone();
        apply_pending_scale(&ctx, r.h.state_mut());
        assert_eq!(r.h.state().pending_scale(), None);
        r.frames(2);
        assert_eq!(r.h.ctx.zoom_factor(), factor, "{percent}");
        assert_eq!(r.h.ctx.pixels_per_point(), factor, "{percent}");
        assert_eq!(r.h.state().texture_scale(), Some(textures), "{percent}");
        assert!(r.panel_open());
    }
    assert_eq!(i18n::percent(125, Lang::Fr), "125\u{a0}%");

    // The step in force asks for nothing.
    let at = r.rect_of(&i18n::percent(100, Lang::Fr)).center();
    r.click(at);
    assert_eq!(r.h.state().pending_scale(), None);
}

/// An interface for a window that is about to be replaced.
fn spare() -> BorealUi {
    BorealUi::new(
        Box::new(FakeBridge::default()),
        Arc::new(Shared::default()),
        UserSettings::default(),
    )
    .with_settings_path(PathBuf::from("unused.toml"))
}

/// A parameter set for the editor, which needs one: no parameters.
struct NoParams;

// SAFETY: no parameter pointers at all.
unsafe impl Params for NoParams {
    fn param_map(&self) -> Vec<(String, ParamPtr, String)> {
        Vec::new()
    }
}

/// The host asks the editor's size before it opens the window: zoomed by
/// the window scale. (The host's display scale is not known then: 1.)
#[test]
fn editor_size_follows_the_scale() {
    for (scale, want) in [
        (UiScale::P75, (900, 653)),
        (UiScale::P100, (1200, 870)),
        (UiScale::P125, (1500, 1088)),
        (UiScale::P150, (1800, 1305)),
    ] {
        let settings = UserSettings {
            ui_scale: scale,
            ..UserSettings::default()
        };
        let editor =
            create_editor(Arc::new(NoParams), Arc::new(Shared::default()), settings).unwrap();
        assert_eq!(editor.size(), NativeSize::new(want.0, want.1), "{scale:?}");
    }
}

/// The window reopens at 125 % and 150 %: 1200 × 870 points with 2x
/// images, and nothing asked of the window. A window that opens at another
/// size (the zoom applied twice) is asked once for 1200 × 870 points.
#[test]
fn reopen_at_125_and_150() {
    for (scale, ppp) in [(UiScale::P125, 1.25), (UiScale::P150, 1.5)] {
        let settings = UserSettings {
            ui_scale: scale,
            ..fr()
        };
        let dir = temp_dir("reopen");
        let mut boreal = BorealUi::new(
            Box::new(FakeBridge::default()),
            Arc::new(Shared::default()),
            settings,
        )
        .with_settings_path(dir.join("settings.toml"));
        for _ in 0..2 {
            let mut h = window(boreal, ppp);
            for _ in 0..3 {
                h.step();
                let asked = h.output().viewport_output[&ViewportId::ROOT]
                    .commands
                    .iter()
                    .any(|c| matches!(c, ViewportCommand::InnerSize(_)));
                assert!(!asked, "{scale:?}");
            }
            assert_eq!(h.state().texture_scale(), Some(2));
            assert_eq!(h.ctx.content_rect().size(), vec2(1200.0, 870.0));
            h.state_mut().editor_closed();
            boreal = h.into_state();
        }

        // Opened at the zoomed size, in points: at its first frame (in
        // `build`), the window is asked for 1200 × 870 points, and the
        // harness, like egui-baseview, resizes it.
        let wrong = vec2(1200.0, 870.0) * ppp;
        let mut h = Harness::builder()
            .with_size(wrong)
            .with_pixels_per_point(ppp)
            .with_step_dt(DT)
            .build_ui_state(frame, boreal);
        assert_eq!(
            h.ctx.content_rect().size(),
            vec2(1200.0, 870.0),
            "{scale:?}"
        );
        // Asked once only.
        h.set_size(wrong);
        for _ in 0..3 {
            h.step();
            let asked = h.output().viewport_output[&ViewportId::ROOT]
                .commands
                .iter()
                .any(|c| matches!(c, ViewportCommand::InnerSize(_)));
            assert!(!asked, "{scale:?}");
        }
        drop(h);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

// --------------------------------------------------------------- language

#[test]
fn language_switch() {
    let mut r = rig("language", fr());
    assert_eq!(r.h.state().lang(), Lang::Fr);
    r.open_panel();
    assert!(r.has("Mesurer 5 s"));
    assert!(r.has(i18n::LANGUAGE_ROW));
    r.button_or_option("English");
    assert_eq!(r.h.state().lang(), Lang::En);
    assert!(r.has("Measure 5 s"));
    assert!(!r.has("Mesurer 5 s"));
    assert!(r.has("Reference A"));
    assert!(r.has("Window size"));
    assert!(r.has(&i18n::percent(125, Lang::En)));
    assert_eq!(i18n::percent(125, Lang::En), "125%");
    assert!(r.has(&i18n::dbfs(-12.0, 1, Lang::En)));
    assert_eq!(i18n::dbfs(-12.0, 1, Lang::En), "\u{2212}12.0 dBFS");
    assert_eq!(r.saved().language, Some(Lang::En));

    r.button_or_option("Français");
    assert!(r.has("Mesurer 5 s"));
    assert_eq!(r.saved().language, Some(Lang::Fr));
}

/// Without a choice in the settings, the language comes from the
/// installer or the system, and the panel shows it selected.
#[test]
fn language_without_a_choice() {
    let mut r = rig("language-none", UserSettings::default());
    let lang = r.h.state().lang();
    assert_eq!(lang, i18n::default_lang());
    assert_eq!(r.h.state().settings().language, None);
    r.open_panel();
    for l in Lang::ALL {
        let option = r.h.get_by_role_and_label(Role::RadioButton, l.name());
        let on = option.accesskit_node().toggled() == Some(Toggled::True);
        assert_eq!(on, l == lang, "{l:?}");
    }
    assert!(!r.path.exists(), "nothing chosen, nothing written");
}

impl Rig {
    /// Clicks a segmented option labelled `label`.
    fn button_or_option(&mut self, label: &str) {
        let node = self.h.get_by_role_and_label(Role::RadioButton, label);
        let at = node.rect().center();
        self.click(at);
    }
}

// ------------------------------------------------- the panel and the tuner

#[test]
fn panel_opens_and_closes() {
    let mut r = rig("open-close", fr());
    r.open_panel();
    assert!(r.has("Réglages"));
    // The cog again closes it.
    r.click(cog());
    assert!(!r.panel_open());
    assert!(!r.has("Réglages"));

    // Escape closes it.
    r.open_panel();
    r.h.key_press(Key::Escape);
    r.h.step();
    assert!(!r.panel_open());

    // A click outside closes it, and switches nothing below.
    r.open_panel();
    r.bridge.clear_calls();
    let o = &Manifest::embedded().objects["ember"];
    let [x, y, w, h] = o.hits.iter().find(|h| h.name == "footswitch").unwrap().rect;
    r.click(pos2(o.x + x + w / 2.0, o.y + y + h / 2.0));
    assert!(!r.panel_open());
    assert_eq!(r.bridge.calls(), []);

    // The window closes: so does the panel.
    r.open_panel();
    r.h.state_mut().editor_closed();
    assert!(!r.panel_open());
}

#[test]
fn panel_and_tuner_are_never_open_together() {
    let mut r = rig("exclusive", fr());
    r.open_panel();
    // T opens the tuner, which closes the panel.
    r.h.key_press(Key::T);
    r.frames(2);
    assert!(r.shared.tuner_open.load(Ordering::Relaxed));
    assert!(!r.panel_open());
    // Escape closes the tuner.
    r.h.key_press(Key::Escape);
    r.frames(2);
    assert!(!r.shared.tuner_open.load(Ordering::Relaxed));

    // The panel opens: the tuner, opened from anywhere, closes it.
    r.open_panel();
    r.shared.tuner_open.store(true, Ordering::Relaxed);
    r.frames(2);
    assert!(!r.panel_open());
    // With the tuner open, a click on the cog lands outside the big pedal:
    // it closes the tuner.
    r.click(cog());
    assert!(!r.shared.tuner_open.load(Ordering::Relaxed));
    // Opening the panel closes the tuner.
    r.shared.tuner_open.store(true, Ordering::Relaxed);
    r.frames(1);
    r.h.state_mut().open_settings();
    r.frames(2);
    assert!(r.panel_open());
    assert!(!r.shared.tuner_open.load(Ordering::Relaxed));
}

// -------------------------------------------------------------- snapshots

#[cfg(feature = "snapshots")]
fn snapshot(name: &str, lang: Lang) {
    let settings = UserSettings {
        language: Some(lang),
        ..UserSettings::default()
    };
    // Nothing is changed, so nothing is saved there.
    let boreal = BorealUi::new(
        Box::new(FakeBridge::new(&[("out_volume", 0.75, 0.75)])),
        Arc::new(Shared::default()),
        settings,
    )
    .with_settings_path(PathBuf::from("unused.toml"));
    let mut h = Harness::builder()
        .with_size(vec2(1200.0, 870.0))
        .with_pixels_per_point(1.0)
        .with_step_dt(DT)
        .wgpu()
        .build_ui_state(frame, boreal);
    h.run_steps(2);
    h.state_mut().open_settings();
    h.run_steps(3);
    h.snapshot(name);
}

#[cfg(feature = "snapshots")]
#[test]
fn snapshot_settings_open() {
    snapshot("snapshot_settings_open", Lang::Fr);
}

#[cfg(feature = "snapshots")]
#[test]
fn snapshot_settings_open_en() {
    snapshot("snapshot_settings_open_en", Lang::En);
}
