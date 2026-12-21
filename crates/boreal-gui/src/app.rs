//! The window: [`BorealUi`] draws it and runs without a host; [`BorealApp`]
//! connects it to nice-plug-egui.

use crate::assets::{Assets, texture_scale_for};
use crate::ballistics::{Needle, VU_STOPS};
use crate::bridge::{Bridge, NiceBridge, Tracked};
use crate::motion::{drive_vu, reduce_motion};
use crate::settings::UserSettings;
use crate::shared::Shared;
use crate::views::{self, Meters, Scene};
use egui::Color32;
use nice_plug_core::context::gui::GuiContext;
use nice_plug_core::params::Params;
use nice_plug_egui::baseview::HandlerError;
use nice_plug_egui::{Frame, NiceEguiApp};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// `bg-000` (design system, Stage theme): the window background.
pub const BG_000: Color32 = Color32::from_rgb(0x08, 0x0b, 0x10);

/// The interface's text face (OFL, see `ASSETS.md`).
const ARCHIVO_REGULAR: &[u8] = include_bytes!("../assets/gen/fonts/Archivo-Regular.ttf");

/// Gives `ctx` Archivo as its only font. egui is built without its own
/// fonts, and text drawn without one panics. Takes effect at the next frame.
pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::empty();
    fonts.font_data.insert(
        "Archivo".to_owned(),
        Arc::new(egui::FontData::from_static(ARCHIVO_REGULAR)),
    );
    for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
        fonts
            .families
            .entry(family)
            .or_default()
            .push("Archivo".to_owned());
    }
    ctx.set_fonts(fonts);
}

/// The window repaints this often while open (60 images per second).
pub const REPAINT_EVERY: Duration = Duration::from_nanos(1_000_000_000 / 60);

/// The whole interface, independent of the host.
pub struct BorealUi {
    bridge: Tracked,
    shared: Arc<Shared>,
    settings: UserSettings,
    /// Where the settings panel saves; `None` if the system has no
    /// configuration folder.
    settings_path: Option<PathBuf>,
    /// The scene's textures, for the open window's egui context.
    assets: Option<Assets>,
    vu_in: Needle,
    vu_out: Needle,
    /// The system's reduced-motion setting, read at most once a second.
    reduce_motion: (bool, Option<Instant>),
}

/// How often the system's reduced-motion setting is read.
const REDUCE_MOTION_EVERY: Duration = Duration::from_secs(1);

impl BorealUi {
    /// Saves its settings to [`UserSettings::default_path`].
    pub fn new(bridge: Box<dyn Bridge>, shared: Arc<Shared>, settings: UserSettings) -> Self {
        Self {
            bridge: Tracked::new(bridge),
            shared,
            settings,
            settings_path: UserSettings::default_path(),
            assets: None,
            vu_in: resting_vu(),
            vu_out: resting_vu(),
            reduce_motion: (false, None),
        }
    }

    /// The reduced-motion setting, asked of the system once a second.
    fn reduce_motion(&mut self, now: Instant) -> bool {
        let (value, read_at) = self.reduce_motion;
        if read_at.is_some_and(|t| now.duration_since(t) < REDUCE_MOTION_EVERY) {
            return value;
        }
        let value = reduce_motion();
        self.reduce_motion = (value, Some(now));
        value
    }

    /// Moves both VU needles toward the levels the audio thread published.
    fn step_meters(&mut self, dt: f32) {
        let reduce = self.reduce_motion(Instant::now());
        let reference = self.settings.vu_ref_dbfs;
        let in_rms = self.shared.in_rms.load();
        let out_rms = self.shared.out_rms.load();
        drive_vu(&mut self.vu_in, in_rms, reference, dt, reduce);
        drive_vu(&mut self.vu_out, out_rms, reference, dt, reduce);
    }

    /// Saves its settings to `path` instead (tests).
    pub fn with_settings_path(mut self, path: PathBuf) -> Self {
        self.settings_path = Some(path);
        self
    }

    pub fn settings(&self) -> &UserSettings {
        &self.settings
    }

    pub fn settings_path(&self) -> Option<&Path> {
        self.settings_path.as_deref()
    }

    pub fn shared(&self) -> &Arc<Shared> {
        &self.shared
    }

    pub fn bridge(&self) -> &dyn Bridge {
        &self.bridge
    }

    /// The host's parameter access changes each time the window opens.
    pub fn set_bridge(&mut self, bridge: Box<dyn Bridge>) {
        self.bridge.end_open();
        self.bridge = Tracked::new(bridge);
    }

    /// Ends the gestures still in flight (the window closed mid-drag).
    /// Does nothing when none is open.
    pub fn end_gestures(&self) {
        self.bridge.end_open();
    }

    /// Loads the scene's textures into `ctx`, at the scale of its display
    /// ([`texture_scale_for`]), and its font.
    pub fn load_textures(&mut self, ctx: &egui::Context) {
        install_fonts(ctx);
        let scale = texture_scale_for(ctx.pixels_per_point());
        self.assets = Some(Assets::load(scale, ctx));
    }

    /// Drops the textures (the window closed; its context goes with it).
    pub fn release_textures(&mut self) {
        self.assets = None;
    }

    /// The scale of the loaded textures, `None` when none are.
    pub fn texture_scale(&self) -> Option<u8> {
        self.assets.as_ref().map(Assets::scale)
    }

    /// One frame of the whole window. Loads the textures if they are
    /// missing or no longer match the display's scale.
    pub fn ui(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        if self.texture_scale() != Some(texture_scale_for(ctx.pixels_per_point())) {
            self.load_textures(&ctx);
        }
        // A long pause (hidden window) must not fling the needles.
        self.step_meters(ctx.input(|i| i.unstable_dt).min(0.1));
        let window = ctx.content_rect();
        let painter = ui.painter().with_clip_rect(window);
        painter.rect_filled(window, 0.0, BG_000);
        if let Some(assets) = &self.assets {
            let scene = Scene {
                ui,
                painter: &painter,
                assets,
                bridge: &self.bridge,
                origin: window.min,
            };
            let meters = Meters {
                vu_in: self.vu_in.pos(),
                vu_out: self.vu_out.pos(),
            };
            views::paint(&scene, meters);
        }
        ctx.request_repaint_after(REPAINT_EVERY);
    }
}

impl Drop for BorealUi {
    fn drop(&mut self) {
        self.bridge.end_open();
    }
}

/// A VU needle at rest on its lower stop.
fn resting_vu() -> Needle {
    let mut needle = Needle::vu();
    needle.jump(VU_STOPS.0);
    needle
}

/// The nice-plug-egui side. The [`BorealUi`] is made when the window first
/// opens and kept when it closes, so the interface state outlives the
/// window; each opening gives it a new [`NiceBridge`].
pub struct BorealApp {
    params: Arc<dyn Params>,
    shared: Arc<Shared>,
    settings: UserSettings,
    ui: Option<BorealUi>,
}

impl BorealApp {
    pub fn new(params: Arc<dyn Params>, shared: Arc<Shared>, settings: UserSettings) -> Self {
        Self {
            params,
            shared,
            settings,
            ui: None,
        }
    }
}

impl NiceEguiApp for BorealApp {
    fn build(
        &mut self,
        egui_ctx: egui::Context,
        nice_gui_ctx: GuiContext,
        _frame: &mut Frame,
    ) -> Result<(), HandlerError> {
        let bridge = Box::new(NiceBridge::new(self.params.clone(), nice_gui_ctx));
        let ui = match &mut self.ui {
            Some(ui) => {
                ui.set_bridge(bridge);
                ui
            }
            None => self
                .ui
                .insert(BorealUi::new(bridge, self.shared.clone(), self.settings)),
        };
        // The display's scale may only be known at the first frame, which
        // reloads the textures if it differs.
        ui.load_textures(&egui_ctx);
        Ok(())
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut Frame) {
        if let Some(boreal) = &mut self.ui {
            boreal.ui(ui);
        }
    }

    fn editor_closed(&mut self) {
        if let Some(boreal) = &mut self.ui {
            boreal.end_gestures();
            boreal.release_textures();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bridge::FakeBridge;

    /// One frame at 1200 × 870 paints the whole window in `bg-000`.
    #[test]
    fn ui_paints_the_background() {
        let mut boreal = BorealUi::new(
            Box::new(FakeBridge::default()),
            Arc::new(Shared::default()),
            UserSettings::default(),
        )
        .with_settings_path(PathBuf::from("unused.toml"));
        assert_eq!(boreal.settings_path(), Some(Path::new("unused.toml")));

        let ctx = egui::Context::default();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 870.0));
        let input = egui::RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        };
        let out = ctx.run_ui(input, |ui| boreal.ui(ui));
        let painted = out.shapes.iter().any(|clipped| match &clipped.shape {
            egui::Shape::Rect(r) => r.fill == BG_000 && r.rect.contains_rect(screen),
            _ => false,
        });
        out.drop_without_applying_deltas();
        assert!(painted, "no full-window bg-000 rectangle");
    }

    /// A steady level moves the needles to its reading, and silence brings
    /// them back; the setting is read once a second.
    #[test]
    fn meters_follow_the_published_levels() {
        let shared = Arc::new(Shared::default());
        let mut boreal = BorealUi::new(
            Box::new(FakeBridge::default()),
            shared.clone(),
            UserSettings::default(),
        );
        shared.in_rms.store(10f32.powf(-18.0 / 20.0));
        for _ in 0..120 {
            boreal.step_meters(1.0 / 60.0);
        }
        assert!(
            (boreal.vu_in.pos() - 0.7708).abs() < 1e-3,
            "{}",
            boreal.vu_in.pos()
        );
        // The output heard nothing.
        assert!((boreal.vu_out.pos() - VU_STOPS.0).abs() < 1e-3);
        shared.in_rms.store(0.0);
        for _ in 0..120 {
            boreal.step_meters(1.0 / 60.0);
        }
        assert!((boreal.vu_in.pos() - VU_STOPS.0).abs() < 1e-3);

        let t0 = Instant::now();
        boreal.reduce_motion = (true, Some(t0));
        assert!(boreal.reduce_motion(t0 + Duration::from_millis(900)));
        // After a second, it is read again (no reduction off Windows).
        assert!(!boreal.reduce_motion(t0 + Duration::from_millis(1100)));
    }
}
