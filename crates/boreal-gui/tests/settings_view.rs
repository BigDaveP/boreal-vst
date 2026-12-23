//! The « Atelier » settings panel: the live input ladder and its
//! calibration mark, the calibration wizard, the guitar's input, the
//! reference A, 0 VU, the window size, the language and the host's line;
//! save errors; the panel against the tuner; the window scale across a
//! reopen.

use boreal_dsp::util::db_to_gain;
use boreal_gui::app::{ScaleRequest, apply_pending_scale};
use boreal_gui::assets::Manifest;
use boreal_gui::bridge::FakeBridge;
use boreal_gui::i18n::{self, Lang, Text, tr};
use boreal_gui::motion::work_area;
use boreal_gui::settings::{Change, InputChannel, UiScale, UserSettings};
use boreal_gui::shared::{CAL_DONE, CAL_IDLE, CAL_MEASURING};
use boreal_gui::tuner_logic::{Meter, TunerOutput};
use boreal_gui::views::settings::{EMBER_500, SEGMENTS, Zone, lit_segments, segment_zone};
use boreal_gui::{BorealUi, Presets, Shared, create_editor};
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

    fn settings(&self) -> UserSettings {
        *self.h.state().settings()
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
    assert!(r.has("Joue ton passage le plus fort pendant la mesure."));
    assert!(r.has("Encore 5 s"));
    assert!(!r.has("Mesurer 5 s"));
    assert!(r.bar_fill() < 0.01);

    // Measuring, 40 % done: the button counts down, the ladder stays live.
    r.shared.in_peak.store(db_to_gain(-15.0));
    r.audio(CAL_MEASURING, 0.4, f32::NAN);
    assert!(r.has("Encore 3 s"));
    assert_eq!(r.lit_drawn(), 22);
    let bar = r.h.get_by_role(Role::ProgressIndicator);
    assert_eq!(bar.accesskit_node().numeric_value(), Some(0.4f32 as f64));
    let fill = r.bar_fill();
    assert!((fill - 0.4).abs() < 0.01, "{fill}");

    // « Annuler » stops it there, and the calibration stays.
    r.button("Annuler");
    assert_eq!(r.cal_state(), CAL_IDLE);
    assert!(r.has("Mesurer 5 s") && !r.has("Annuler"));
    assert!(r.has(&dbfs_fr(-12.0)));
    // So it does before the audio thread has started, which it may never do
    // if the host does not call the plugin.
    r.button("Mesurer 5 s");
    assert!(r.shared.cal_request.load(Ordering::Relaxed));
    r.button("Annuler");
    assert!(!r.shared.cal_request.load(Ordering::Relaxed));
    assert!(r.has("Mesurer 5 s"));
    r.button("Mesurer 5 s");

    // Done: the suggestion, « Appliquer » and « Annuler ».
    r.audio(CAL_DONE, 1.0, -9.5);
    assert!(r.h.query_by_role(Role::ProgressIndicator).is_none());
    assert!(r.has(&dbfs_fr(-9.5)), "the suggestion");
    assert!(r.has("Crête mesurée, dBFS"));
    r.button("Appliquer");
    assert_eq!(r.shared.cal_dbfs.load(), -9.5);
    assert_eq!(r.h.state().settings().cal_dbfs, -9.5);
    assert_eq!(r.saved().cal_dbfs, -9.5);
    assert_eq!(r.cal_state(), CAL_IDLE, "done goes back to idle");
    assert!(r.has(&dbfs_fr(-9.5)), "the new calibration");
    assert!(r.has("Crête calibrée, dBFS"));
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
        assert!(r.has(&dbfs_fr(-12.0)), "the calibration in force");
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

// ------------------------------------------------------------- the ladder

/// 32 segments of 1.5 dB from −48 to 0 dBFS, lit up to the peak: green
/// below −12, amber below −3, red above.
#[test]
fn ladder_segments() {
    assert_eq!(SEGMENTS, 32);
    for (peak, lit) in [
        (f32::NEG_INFINITY, 0),
        (f32::NAN, 0),
        (-60.0, 0),
        (-48.0, 0),
        (-15.0, 22),
        (-12.0, 24),
        (-3.0, 30),
        (0.0, 32),
        (6.0, 32),
    ] {
        assert_eq!(lit_segments(peak), lit, "{peak}");
    }
    for i in 0..SEGMENTS {
        let want = match i {
            0..=23 => Zone::Green,
            24..=29 => Zone::Amber,
            _ => Zone::Red,
        };
        assert_eq!(segment_zone(i), want, "{i}");
    }

    // On the panel: the live peak, the ladder's value for assistive
    // technology and its lit segments.
    let mut r = rig("ladder", fr());
    r.open_panel();
    assert_eq!(r.lit_drawn(), 0);
    for (peak, lit) in [(-15.0, 22), (-1.0, 31), (-40.0, 5)] {
        r.shared.in_peak.store(db_to_gain(peak));
        r.frames(1);
        assert_eq!(r.lit_drawn(), lit, "{peak}");
        let ladder = r.h.get_by_role_and_label(Role::Meter, "Entrée en direct");
        let value = ladder.accesskit_node().numeric_value().unwrap();
        assert!((value - f64::from(peak)).abs() < 0.01, "{value}");
    }
}

/// The host stops calling the plugin: the ladder falls to nothing at the
/// peak's own speed, and comes back with the host.
#[test]
fn ladder_falls_when_the_host_stops() {
    let mut r = rig("ladder-stopped", fr());
    r.open_panel();
    let play = |r: &Rig| r.shared.publish(512, (0.1, 0.1), db_to_gain(-1.0), None);
    for _ in 0..60 {
        play(&r);
        r.frames(1);
        assert_eq!(r.lit_drawn(), 31);
    }
    // 0.2 s before it counts as stopped, then 20 dB in a second.
    r.frames(72);
    let after = r.lit_drawn();
    assert!((17..=19).contains(&after), "{after}");
    r.frames(120);
    assert_eq!(r.lit_drawn(), 0);
    play(&r);
    r.frames(1);
    assert_eq!(r.lit_drawn(), 31);
}

/// The sprites are the colours their names say, at both scales.
#[test]
fn ladder_sprites_have_their_colours() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/gen");
    let middle = |name: &str, scale: u8| -> [i32; 3] {
        let file = std::fs::File::open(dir.join(format!("{name}@{scale}x.png"))).unwrap();
        let mut reader = png::Decoder::new(std::io::BufReader::new(file))
            .read_info()
            .unwrap();
        let mut data = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut data).unwrap();
        assert_eq!(info.color_type, png::ColorType::Rgba, "{name}");
        let (w, h) = (info.width as usize, info.height as usize);
        let at = (h / 2 * w + w / 2) * 4;
        [data[at], data[at + 1], data[at + 2]].map(i32::from)
    };
    for scale in [1, 2] {
        let [r, g, _] = middle("ladder_green", scale);
        assert!(g > r + 60, "green at {scale}x: {r} {g}");
        let [r, g, b] = middle("ladder_amber", scale);
        assert!(r > g + 30 && g > b + 60, "amber at {scale}x: {r} {g} {b}");
        let [r, g, _] = middle("ladder_red", scale);
        assert!(r > g + 100, "red at {scale}x: {r} {g}");
    }
}

/// The « calibrée » mark stands at `cal_dbfs` on the ladder's own scale.
#[test]
fn cal_marker_follows_cal_dbfs() {
    let mut r = rig("marker", fr());
    r.open_panel();
    let ladder = r.zone("ladder");
    let at = |db: f32| ladder.left() + ladder.width() * (db + 48.0) / 48.0;
    assert!((r.marker_drawn() - at(-12.0)).abs() <= 0.5);

    r.button("Mesurer 5 s");
    r.audio(CAL_DONE, 1.0, -24.0);
    // The suggestion is not yet the calibration.
    assert!((r.marker_drawn() - at(-12.0)).abs() <= 0.5);
    r.button("Appliquer");
    assert!((r.marker_drawn() - at(-24.0)).abs() <= 0.5);
    assert!(r.rect_of("calibrée").left() > at(-24.0));

    // At either end of the calibration range, its label stays on the
    // panel and clear of the ladder's own label.
    for cal in [-40.0, 0.0] {
        r.button("Mesurer 5 s");
        r.audio(CAL_DONE, 1.0, cal);
        r.button("Appliquer");
        assert!((r.marker_drawn() - at(cal)).abs() <= 0.5, "{cal}");
        let label = r.rect_of("calibrée");
        assert!(r.panel_rect().contains_rect(label), "{cal}: {label:?}");
        let live = r.live_label();
        assert!(live.right() < label.left(), "{cal}: {live:?} {label:?}");
    }
}

impl Rig {
    /// The panel, on screen.
    fn panel_rect(&self) -> Rect {
        let m = Manifest::embedded();
        let o = &m.objects["settings_panel"];
        let i = m.images[&o.image];
        Rect::from_min_size(pos2(o.x, o.y), vec2(i.w as f32, i.h as f32))
    }

    /// The panel's zone `name`, on screen.
    fn zone(&self, name: &str) -> Rect {
        let o = &Manifest::embedded().objects["settings_panel"];
        let [x, y, w, h] = o.hits.iter().find(|h| h.name == name).unwrap().rect;
        Rect::from_min_size(pos2(o.x + x, o.y + y), vec2(w, h))
    }

    /// The ladder's label « Entrée en direct ».
    fn live_label(&self) -> Rect {
        self.h
            .get_by_role_and_label(Role::Label, "Entrée en direct")
            .rect()
    }

    /// Where the last frame drew images the size of `image`: their centres.
    fn drawn(&self, image: &str) -> Vec<Pos2> {
        let i = Manifest::embedded().images[image];
        let size = vec2(i.w as f32, i.h as f32);
        self.h
            .output()
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                Shape::Mesh(m) => Some(m.calc_bounds()),
                _ => None,
            })
            .filter(|r| (r.size() - size).abs().max_elem() < 0.01)
            .map(|r| r.center())
            .collect()
    }

    /// Lit segments of the ladder in the last frame, from its left end
    /// without a gap, each in its zone's colour.
    fn lit_drawn(&self) -> usize {
        let ladder = self.zone("ladder");
        let pitch = (ladder.width() + 2.0) / SEGMENTS as f32;
        let size = {
            let i = Manifest::embedded().images["ladder_green"];
            vec2(i.w as f32, i.h as f32)
        };
        // The three colours have the same size: the texture tells them apart.
        let textures = self.h.ctx.tex_manager();
        let textures = textures.read();
        let segments: Vec<(f32, String)> = self
            .h
            .output()
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                Shape::Mesh(m) => Some((m.calc_bounds(), m.texture_id)),
                _ => None,
            })
            .filter(|(r, _)| {
                (r.size() - size).abs().max_elem() < 0.01 && ladder.contains(r.center())
            })
            .map(|(r, id)| (r.center().x, textures.meta(id).unwrap().name.clone()))
            .collect();
        for (i, (x, sprite)) in segments.iter().enumerate() {
            let want = ladder.left() + pitch * i as f32 + pitch / 2.0 - 1.0;
            assert!((x - want).abs() < 0.01, "segment {i} at {x}");
            // Green below −12 dBFS, amber below −3, red above.
            let want = match i {
                0..=23 => "ladder_green",
                24..=29 => "ladder_amber",
                _ => "ladder_red",
            };
            assert_eq!(sprite, want, "segment {i}");
        }
        segments.len()
    }

    /// The x of the calibration mark in the last frame.
    fn marker_drawn(&self) -> f32 {
        let marks = self.drawn("cal_marker");
        assert_eq!(marks.len(), 1, "{marks:?}");
        marks[0].x
    }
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
    let prefix = "Impossible d'enregistrer\u{a0}: ";
    assert!(tr(Text::CouldNotSave, Lang::Fr).starts_with("Impossible d'enregistrer"));
    let error = r.h.get_by_label_contains(prefix).rect();
    assert!(
        error.top() >= r.rect_of("Calibration de l’entrée").bottom(),
        "{error:?}"
    );
    assert!(
        error.bottom() <= r.rect_of("Entrée guitare").top(),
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
    r.button("0 VU correspond à +");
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
        r.h.get_by_label_contains("Impossible d'enregistrer\u{a0}: ")
            .rect();
    assert!(
        error.top() >= r.rect_of("La de référence").bottom(),
        "{error:?}"
    );
    assert!(
        error.bottom() <= r.rect_of("0 VU correspond à").top(),
        "{error:?}"
    );
}

// ------------------------------------------- two instances, one file

/// Another instance of the plugin on `r`'s settings file, with a window of
/// its own. Its folder goes with `r`.
fn other_instance(r: &Rig, settings: UserSettings) -> Rig {
    rig_at(r.dir.join("none"), r.path.clone(), settings)
}

/// Two instances share the settings file. Each save changes the one
/// setting its player changed: what the other wrote since stays.
#[test]
fn a_save_keeps_what_another_instance_wrote() {
    let mut one = rig("two-save", fr());
    let mut two = other_instance(&one, fr());
    one.open_panel();
    one.button("Mesurer 5 s");
    one.audio(CAL_DONE, 1.0, -20.0);
    one.button("Appliquer");
    assert_eq!(one.saved().cal_dbfs, -20.0);

    // Every way to change a setting in the other one.
    two.open_panel();
    two.button_or_option("Droite");
    two.button("La de référence +");
    two.button("0 VU correspond à +");
    two.button_or_option("125\u{a0}%");
    two.button_or_option("English");
    two.h.key_press(Key::T);
    two.frames(2);
    two.click(tn1_big("mode"));
    two.click(tn1_big("stream_cent"));
    two.click(tn1_big("jack_bypass"));
    let saved = one.saved();
    assert_eq!(saved.cal_dbfs, -20.0, "{saved:?}");
    let want = UserSettings {
        cal_dbfs: -20.0,
        ..two.settings()
    };
    assert_eq!(saved, want);
    assert_ne!(want, two.settings(), "the other one keeps its own value");

    // And the first one, which knows nothing of those, keeps them.
    one.button("La de référence \u{2212}");
    assert_eq!(
        one.saved(),
        UserSettings {
            a4_hz: 439.0,
            ..want
        }
    );

    // A calibration measured again at the value this one already has is a
    // choice too.
    two.h.key_press(Key::Escape);
    two.frames(2);
    two.open_panel();
    two.button("Measure 5 s");
    two.audio(CAL_DONE, 1.0, -12.0);
    two.button("Apply");
    assert_eq!(one.saved().cal_dbfs, -12.0);
}

/// Another instance chose otherwise since: a click on the choice this one
/// still shows is a choice too, and is saved.
#[test]
fn reselecting_writes_over_another_instance() {
    let settings = UserSettings {
        ui_scale: Some(UiScale::P100),
        ..fr()
    };
    let mut one = rig("two-reselect", settings);
    settings.save_to(&one.path).unwrap();
    let mut two = other_instance(&one, settings);
    one.open_panel();
    two.open_panel();
    let other = UserSettings {
        input_channel: InputChannel::Right,
        ui_scale: Some(UiScale::P125),
        language: Some(Lang::En),
        tuner_output: TunerOutput::Bypass,
        ..settings
    };
    for label in ["Droite", "125\u{a0}%", "English"] {
        two.button_or_option(label);
    }
    two.h.key_press(Key::T);
    two.frames(2);
    two.click(tn1_big("jack_bypass"));
    assert_eq!(one.saved(), other);

    one.button_or_option("Gauche");
    let mut want = UserSettings {
        input_channel: InputChannel::Left,
        ..other
    };
    assert_eq!(one.saved(), want);
    one.button_or_option("100\u{a0}%");
    want.ui_scale = Some(UiScale::P100);
    assert_eq!(one.saved(), want);
    one.button_or_option("Français");
    want.language = Some(Lang::Fr);
    assert_eq!(one.saved(), want);
    one.h.key_press(Key::T);
    one.frames(2);
    one.click(tn1_big("jack_output"));
    want.tuner_output = TunerOutput::Output;
    assert_eq!(one.saved(), want);
    assert_eq!(one.settings(), settings, "nothing changed in this one");
}

/// The file already has the choice clicked again: it is not written.
#[test]
fn reselecting_what_the_file_has_writes_nothing() {
    let settings = UserSettings {
        ui_scale: Some(UiScale::P100),
        ..fr()
    };
    let mut r = rig("reselect-same", settings);
    settings.save_to(&r.path).unwrap();
    let text = format!("# as is\n{}", std::fs::read_to_string(&r.path).unwrap());
    std::fs::write(&r.path, &text).unwrap();
    r.open_panel();
    for label in ["Gauche", "100\u{a0}%", "Français"] {
        r.button_or_option(label);
        assert_eq!(std::fs::read_to_string(&r.path).unwrap(), text, "{label}");
    }
    r.h.key_press(Key::T);
    r.frames(2);
    r.click(tn1_big("jack_output"));
    assert_eq!(std::fs::read_to_string(&r.path).unwrap(), text, "the jack");
}

impl Rig {
    /// The host closes the window and opens it again.
    fn reopen(&mut self) {
        self.h.state_mut().editor_closed();
        let old = std::mem::replace(&mut self.h, window(spare(), 1.0));
        let mut boreal = old.into_state();
        boreal.editor_opened();
        self.h = window(boreal, 1.0);
    }
}

/// An editor that opens shows, and gives the audio thread, what the other
/// instance saved since; but its window keeps the size it opened with.
#[test]
fn an_editor_that_opens_reads_the_file_again() {
    let mut one = rig("two-open", fr());
    let two = other_instance(&one, fr());
    let new = UserSettings {
        cal_dbfs: -20.0,
        a4_hz: 443.0,
        vu_ref_dbfs: -14.0,
        ui_scale: Some(UiScale::P125),
        language: Some(Lang::En),
        tuner_mode: 4,
        tuner_meter: Meter::Stream,
        tuner_output: TunerOutput::Bypass,
        input_channel: InputChannel::Sum,
    };
    new.save_to(&two.path).unwrap();
    // A measure on the old input was under way when the window closed.
    one.open_panel();
    one.button("Mesurer 5 s");
    one.audio(CAL_MEASURING, 0.5, f32::NAN);

    one.reopen();
    assert_eq!(
        one.settings(),
        UserSettings {
            ui_scale: None,
            ..new
        }
    );
    assert_eq!(one.shared.cal_dbfs.load(), -20.0);
    assert_eq!(one.shared.input_channel(), InputChannel::Sum);
    assert!(one.shared.tuner_bypass.load(Ordering::Relaxed));
    assert_eq!(one.cal_state(), CAL_IDLE);
    assert!(!one.shared.cal_request.load(Ordering::Relaxed));
    one.open_panel();
    assert!(one.has("Measure 5 s") && one.has("443 Hz"));
    assert!(one.has(&i18n::dbfs(-20.0, 1, Lang::En)));
    assert_eq!(UserSettings::load_from(&two.path), new, "nothing written");
}

/// A file that is damaged, cut short, gone or unreadable when the editor
/// opens or saves leaves the values in force as they are, and a save of one
/// setting then writes them all.
#[test]
fn a_damaged_file_resets_nothing() {
    let good = UserSettings {
        cal_dbfs: -20.0,
        a4_hz: 443.0,
        vu_ref_dbfs: -14.0,
        ui_scale: Some(UiScale::P100),
        language: Some(Lang::Fr),
        tuner_mode: 4,
        tuner_meter: Meter::Stream,
        tuner_output: TunerOutput::Bypass,
        input_channel: InputChannel::Right,
    };
    let want = UserSettings {
        a4_hz: 444.0,
        ..good
    };
    let damages: [(&str, Option<&[u8]>); 6] = [
        ("not TOML", Some(b"{{{")),
        ("a wrong type", Some(b"cal_dbfs = \"loud\"\n")),
        ("not text", Some(b"cal_dbfs = -20\n\xff\xfe")),
        ("empty", Some(b"")),
        ("cut short", Some(b"cal_dbfs = -20.0\n")),
        ("gone", None),
    ];
    for (what, bytes) in damages {
        let mut r = rig("damaged", good);
        good.save_to(&r.path).unwrap();
        match bytes {
            Some(bytes) => std::fs::write(&r.path, bytes).unwrap(),
            None => std::fs::remove_file(&r.path).unwrap(),
        }
        r.reopen();
        assert_eq!(r.settings(), good, "{what}");
        assert_eq!(r.shared.cal_dbfs.load(), -20.0, "{what}");
        r.open_panel();
        r.button("La de référence +");
        assert_eq!(r.saved(), want, "{what}");
        assert!(r.h.query_by_label_contains("Impossible").is_none());
    }

    // Unreadable: nothing is known of what it holds, so nothing replaces it.
    let mut r = rig("damaged", good);
    std::fs::create_dir(&r.path).unwrap();
    r.reopen();
    assert_eq!(r.settings(), good);
    r.open_panel();
    r.button("La de référence +");
    assert_eq!(r.settings(), want, "in force for the session");
    assert!(r.h.query_by_label_contains("Impossible").is_some());
    assert!(r.path.is_dir());
}

/// A change that could not be saved stays in force for the session, also
/// when the window opens again, and goes with the next save that works.
#[test]
fn an_unsaved_change_outlives_the_window() {
    let mut r = rig("unsaved", fr());
    std::fs::create_dir(&r.path).unwrap();
    r.open_panel();
    r.button("La de référence +");
    assert!(r.h.query_by_label_contains("Impossible").is_some());

    // Meanwhile the file can be written again, and another instance does.
    std::fs::remove_dir(&r.path).unwrap();
    let other = UserSettings {
        cal_dbfs: -20.0,
        a4_hz: 435.0,
        ..fr()
    };
    other.save_to(&r.path).unwrap();
    r.reopen();
    assert_eq!(r.settings().a4_hz, 441.0);
    assert_eq!(r.settings().cal_dbfs, -20.0);
    r.open_panel();
    r.button("0 VU correspond à +");
    let saved = r.saved();
    assert_eq!((saved.a4_hz, saved.vu_ref_dbfs), (441.0, -17.0));
    assert_eq!(saved.cal_dbfs, -20.0);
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
    r.button("0 VU correspond à \u{2212}");
    assert_eq!(r.h.state().settings().vu_ref_dbfs, -19.0);
    assert!(r.has("\u{2212}19 dBFS"));
    assert_eq!(r.saved().vu_ref_dbfs, -19.0);
    for _ in 0..20 {
        r.button("0 VU correspond à +");
    }
    assert_eq!(r.h.state().settings().vu_ref_dbfs, -6.0, "bounded at -6");
}

/// At a bound, the button that would pass it is disabled, and a click on
/// it changes nothing.
#[test]
fn stepper_bounds() {
    for (a4, vu, down, up) in [(432.0, -24.0, false, true), (446.0, -6.0, true, false)] {
        let mut r = rig(
            "bounds",
            UserSettings {
                a4_hz: a4,
                vu_ref_dbfs: vu,
                ..fr()
            },
        );
        r.open_panel();
        for name in ["La de référence", "0 VU correspond à"] {
            for (step, can) in [("\u{2212}", down), ("+", up)] {
                let label = format!("{name} {step}");
                let node = r.h.get_by_role_and_label(Role::Button, &label);
                assert_eq!(!node.accesskit_node().is_disabled(), can, "{label} at {a4}");
                if !can {
                    r.button(&label);
                }
            }
        }
        let s = r.h.state().settings();
        assert_eq!((s.a4_hz, s.vu_ref_dbfs), (a4, vu));
        assert!(!r.path.exists(), "nothing changed, nothing written");
    }
}

// ----------------------------------------------------------- guitar input

/// Left, right or both: for the audio thread at once, and saved.
#[test]
fn guitar_input_choice() {
    let mut r = rig("input", fr());
    r.open_panel();
    assert!(r.has("Entrée guitare"));
    for (label, channel) in [
        ("Droite", InputChannel::Right),
        ("Somme", InputChannel::Sum),
        ("Gauche", InputChannel::Left),
    ] {
        r.button_or_option(label);
        assert_eq!(r.shared.input_channel(), channel);
        assert_eq!(r.h.state().settings().input_channel, channel);
        assert_eq!(r.saved().input_channel, channel);
    }
    // The settings' choice reaches the audio thread before any click.
    let r = rig(
        "input-start",
        UserSettings {
            input_channel: InputChannel::Sum,
            ..fr()
        },
    );
    assert_eq!(r.shared.input_channel(), InputChannel::Sum);
}

/// A suggestion measured on one input says nothing of another: changing
/// the input discards it, and nothing can apply it any more.
#[test]
fn another_input_discards_the_suggestion() {
    let mut r = rig("input-done", fr());
    r.open_panel();
    r.button("Mesurer 5 s");
    r.audio(CAL_DONE, 1.0, -20.0);
    // The input in force, clicked again: nothing changes.
    r.button_or_option("Gauche");
    assert_eq!(r.cal_state(), CAL_DONE);
    assert!(r.has("Appliquer") && r.has(&dbfs_fr(-20.0)));

    r.button_or_option("Droite");
    assert_eq!(r.cal_state(), CAL_IDLE);
    assert!(!r.shared.cal_request.load(Ordering::Relaxed), "no new one");
    assert!(!r.has("Appliquer"));
    assert!(!r.has(&dbfs_fr(-20.0)));
    assert!(r.has("Mesurer 5 s"));
    assert_eq!(r.shared.cal_dbfs.load(), -12.0);
    assert_eq!(r.saved().cal_dbfs, -12.0);

    // « Aucun signal clair » was about the old input too.
    r.button("Mesurer 5 s");
    r.audio(CAL_DONE, 1.0, f32::NAN);
    r.button_or_option("Somme");
    assert_eq!(r.cal_state(), CAL_IDLE);
    assert!(!r.has("Aucun signal clair"));
}

/// A running measure starts again on the new input; without a measure,
/// changing the input starts none.
#[test]
fn another_input_restarts_the_measure() {
    let mut r = rig("input-measuring", fr());
    r.open_panel();
    r.button_or_option("Droite");
    assert!(!r.shared.cal_request.load(Ordering::Relaxed));
    assert_eq!(r.cal_state(), CAL_IDLE);

    r.button("Mesurer 5 s");
    r.audio(CAL_MEASURING, 0.6, f32::NAN);
    assert!(r.has("Encore 2 s"));
    // The input in force: the measure goes on.
    r.button_or_option("Droite");
    assert!(!r.shared.cal_request.load(Ordering::Relaxed));
    assert!(r.has("Encore 2 s"));

    r.button_or_option("Somme");
    assert!(r.shared.cal_request.load(Ordering::Relaxed), "asked again");
    assert!(r.has("Encore 5 s"));
    // The old measure may end in the block that was running: its result
    // does not show while the new one is asked for.
    r.shared.cal_suggest.store(-20.0);
    r.shared.cal_state.store(CAL_DONE, Ordering::Release);
    r.frames(2);
    assert!(!r.has("Appliquer"));
    assert!(r.has("Encore 5 s"));

    // A measure asked for and not yet started stays asked for.
    r.button_or_option("Gauche");
    assert!(r.shared.cal_request.load(Ordering::Relaxed));
    assert!(r.has("Encore 5 s"));
}

/// The one selected option of each choice is exposed as such.
#[test]
fn latch_selected_is_exposed() {
    let mut r = rig(
        "latch",
        UserSettings {
            input_channel: InputChannel::Right,
            ui_scale: Some(UiScale::P125),
            ..fr()
        },
    );
    r.open_panel();
    for (label, on) in [
        ("Gauche", false),
        ("Droite", true),
        ("Somme", false),
        ("75\u{a0}%", false),
        ("100\u{a0}%", false),
        ("125\u{a0}%", true),
        ("150\u{a0}%", false),
        ("Français", true),
        ("English", false),
    ] {
        assert_eq!(r.selected(label), on, "{label}");
    }
    r.button_or_option("Gauche");
    assert!(r.selected("Gauche") && !r.selected("Droite"));
}

/// Every control answers the keyboard: Tab goes through them in the
/// panel's order, Space presses the one in focus.
#[test]
fn keyboard_reaches_the_controls() {
    let mut r = rig("keyboard", fr());
    r.open_panel();
    let focused = |r: &Rig, label: &str| r.h.get_by_label(label).accesskit_node().is_focused();
    r.h.get_by_label("Mesurer 5 s").focus();
    r.frames(2);
    assert!(focused(&r, "Mesurer 5 s"));
    for label in ["Gauche", "Droite"] {
        r.h.key_press(Key::Tab);
        r.frames(2);
        assert!(focused(&r, label), "{label}");
    }
    r.h.key_press(Key::Space);
    r.frames(2);
    assert_eq!(r.h.state().settings().input_channel, InputChannel::Right);
}

/// A click whose press and release fall in one frame works on every
/// control of the panel, even when the pointer arrives in that frame.
#[test]
fn click_within_a_frame() {
    type Changed = fn(&Rig) -> bool;
    let controls: [(&str, Changed); 14] = [
        ("measure", |r| r.shared.cal_request.load(Ordering::Relaxed)),
        ("cancel", |r| r.cal_state() == CAL_IDLE),
        ("input_left", |r| {
            r.settings().input_channel == InputChannel::Left
        }),
        ("input_right", |r| {
            r.settings().input_channel == InputChannel::Right
        }),
        ("input_sum", |r| {
            r.settings().input_channel == InputChannel::Sum
        }),
        ("a4_down", |r| r.settings().a4_hz == 439.0),
        ("a4_up", |r| r.settings().a4_hz == 441.0),
        ("vu_down", |r| r.settings().vu_ref_dbfs == -19.0),
        ("vu_up", |r| r.settings().vu_ref_dbfs == -17.0),
        ("scale_75", |r| r.settings().ui_scale == Some(UiScale::P75)),
        ("scale_100", |r| {
            r.settings().ui_scale == Some(UiScale::P100)
        }),
        ("scale_125", |r| {
            r.settings().ui_scale == Some(UiScale::P125)
        }),
        ("scale_150", |r| {
            r.settings().ui_scale == Some(UiScale::P150)
        }),
        ("lang_en", |r| r.settings().language == Some(Lang::En)),
    ];
    for arrives in [false, true] {
        for (zone, changed) in controls {
            let mut r = rig(
                "one-frame",
                UserSettings {
                    input_channel: if zone == "input_left" {
                        InputChannel::Sum
                    } else {
                        InputChannel::Left
                    },
                    ui_scale: Some(if zone == "scale_100" {
                        UiScale::P150
                    } else {
                        UiScale::P100
                    }),
                    ..fr()
                },
            );
            r.open_panel();
            if zone == "cancel" {
                r.audio(CAL_DONE, 1.0, -20.0);
            }
            assert!(!changed(&r), "{zone}: already");
            let at = r.zone(zone).center();
            r.h.hover_at(if arrives { pos2(300.0, 500.0) } else { at });
            r.h.step();
            let button = |pressed| egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            let events = [egui::Event::PointerMoved(at), button(true), button(false)];
            r.h.input_mut().events.extend(events);
            r.h.step();
            assert!(changed(&r), "{zone}, pointer arriving: {arrives}");
        }
    }
}

// ------------------------------------------------------- the host's line

#[test]
fn host_line_text() {
    let line = |lang| i18n::host_line(48_000.0, 64, 19, lang);
    assert_eq!(
        line(Lang::Fr),
        "48 kHz · bloc 64 (1,3 ms) · latence Boréal 0,4 ms"
    );
    assert_eq!(
        line(Lang::En),
        "48 kHz · block 64 (1.3 ms) · Boréal latency 0.4 ms"
    );
    assert_eq!(
        i18n::host_line(44_100.0, 512, 0, Lang::Fr),
        "44,1 kHz · bloc 512 (11,6 ms) · latence Boréal 0,0 ms"
    );

    // On the panel: nothing until the host has set the plugin up.
    let mut r = rig("host", fr());
    r.open_panel();
    assert!(r.h.query_by_label_contains("kHz").is_none());
    r.shared.publish_host(48_000.0, 64, 19);
    r.frames(1);
    assert!(r.has(&line(Lang::Fr)));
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
        assert_eq!(r.h.state().settings().ui_scale, Some(scale));
        assert_eq!(r.saved().ui_scale, Some(scale));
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

/// A window that opened at 75 % for want of room says so, and saves it only
/// if its player chooses a size.
#[test]
fn the_size_really_used_is_shown() {
    let mut r = rig("scale-auto", fr());
    r.h.state_mut().release_textures();
    let boreal = std::mem::replace(&mut r.h, window(spare(), 1.0)).into_state();
    r.h = window(boreal.with_scale(UiScale::P75), 0.75);
    r.open_panel();
    assert!(r.selected("75\u{a0}%") && !r.selected("100\u{a0}%"));
    r.button("La de référence +");
    assert_eq!(r.saved().ui_scale, None);
    r.button_or_option("100\u{a0}%");
    assert!(r.selected("100\u{a0}%"));
    assert_eq!(r.saved().ui_scale, Some(UiScale::P100));
    assert_eq!(r.h.ctx.zoom_factor(), 1.0);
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
    // Without a choice, the screen says.
    let first = match UiScale::for_screen(work_area()) {
        UiScale::P75 => (900, 653),
        _ => (1200, 870),
    };
    for (scale, want) in [
        (None, first),
        (Some(UiScale::P75), (900, 653)),
        (Some(UiScale::P100), (1200, 870)),
        (Some(UiScale::P125), (1500, 1088)),
        (Some(UiScale::P150), (1800, 1305)),
    ] {
        let settings = UserSettings {
            ui_scale: scale,
            ..UserSettings::default()
        };
        let shared = Arc::new(Shared::default());
        let editor = create_editor(
            Arc::new(NoParams),
            Arc::default(),
            shared,
            settings,
            None,
            Presets::default(),
        )
        .unwrap();
        assert_eq!(editor.size(), NativeSize::new(want.0, want.1), "{scale:?}");
    }
}

/// A scale chosen in another instance between the plugin's creation and its
/// window's first opening counts; one chosen later leaves the window as it is.
#[test]
fn first_opening_takes_the_scale_saved_since() {
    let dir = temp_dir("scale-since");
    let path = dir.join("settings.toml");
    let shared = Arc::new(Shared::default());
    let editor = create_editor(
        Arc::new(NoParams),
        Arc::default(),
        shared,
        fr(),
        Some(path.clone()),
        Presets::default(),
    )
    .unwrap();
    for (scale, want) in [(UiScale::P125, (1500, 1088)), (UiScale::P150, (1500, 1088))] {
        fr().save_changes(&mut vec![Change::Scale(scale).into()], &path)
            .unwrap();
        assert_eq!(editor.size(), NativeSize::new(want.0, want.1), "{scale:?}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// The window reopens at 125 % and 150 %: 1200 × 870 points with 2x
/// images, and nothing asked of the window. A window that opens at another
/// size (the zoom applied twice) is asked once for 1200 × 870 points.
#[test]
fn reopen_at_125_and_150() {
    for (scale, ppp) in [(UiScale::P125, 1.25), (UiScale::P150, 1.5)] {
        let settings = UserSettings {
            ui_scale: Some(scale),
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
        assert_eq!(r.selected(l.name()), l == lang, "{l:?}");
    }
    assert!(!r.path.exists(), "nothing chosen, nothing written");
}

impl Rig {
    /// The choice labelled `label` is the one in force.
    fn selected(&self, label: &str) -> bool {
        let option = self.h.get_by_role_and_label(Role::RadioButton, label);
        option.accesskit_node().toggled() == Some(Toggled::True)
    }

    /// Clicks the choice labelled `label`.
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

/// The panel over the window at `ppp`, the guitar peaking at −15 dBFS, or
/// at −1 dBFS (the ladder's three colours) while `measuring`, in a host at
/// 48 kHz.
#[cfg(feature = "snapshots")]
fn snapshot(name: &str, lang: Lang, ppp: f32, measuring: bool) {
    let settings = UserSettings {
        language: Some(lang),
        ..UserSettings::default()
    };
    let shared = Arc::new(Shared::default());
    let peak = if measuring { -1.0 } else { -15.0 };
    shared.in_peak.store(db_to_gain(peak));
    shared.publish_host(48_000.0, 64, 19);
    if measuring {
        shared.cal_progress.store(0.35);
        shared.cal_state.store(CAL_MEASURING, Ordering::Release);
    }
    // Nothing is changed, so nothing is saved there.
    let boreal = BorealUi::new(
        Box::new(FakeBridge::new(&[("out_volume", 0.75, 0.75)])),
        shared,
        settings,
    )
    .with_settings_path(PathBuf::from("unused.toml"));
    let mut h = Harness::builder()
        .with_size(vec2(1200.0, 870.0))
        .with_pixels_per_point(ppp)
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
    snapshot("snapshot_settings_open", Lang::Fr, 1.0, false);
}

#[cfg(feature = "snapshots")]
#[test]
fn snapshot_settings_open_en() {
    snapshot("snapshot_settings_open_en", Lang::En, 1.0, false);
}

#[cfg(feature = "snapshots")]
#[test]
fn snapshot_settings_measuring() {
    snapshot("snapshot_settings_measuring", Lang::Fr, 1.0, true);
}
