//! The window: [`BorealUi`] draws it and runs without a host; [`BorealApp`]
//! connects it to nice-plug-egui.

use crate::bridge::{Bridge, NiceBridge};
use crate::settings::UserSettings;
use crate::shared::Shared;
use egui::Color32;
use nice_plug_core::context::gui::GuiContext;
use nice_plug_core::params::Params;
use nice_plug_egui::baseview::HandlerError;
use nice_plug_egui::{Frame, NiceEguiApp};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// `bg-000` (design system, Stage theme): the window background.
pub const BG_000: Color32 = Color32::from_rgb(0x08, 0x0b, 0x10);

/// The whole interface, independent of the host.
pub struct BorealUi {
    bridge: Box<dyn Bridge>,
    shared: Arc<Shared>,
    settings: UserSettings,
    /// Where the settings panel saves; `None` if the system has no
    /// configuration folder.
    settings_path: Option<PathBuf>,
}

impl BorealUi {
    /// Saves its settings to [`UserSettings::default_path`].
    pub fn new(bridge: Box<dyn Bridge>, shared: Arc<Shared>, settings: UserSettings) -> Self {
        Self {
            bridge,
            shared,
            settings,
            settings_path: UserSettings::default_path(),
        }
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
        &*self.bridge
    }

    /// The host's parameter access changes each time the window opens.
    pub fn set_bridge(&mut self, bridge: Box<dyn Bridge>) {
        self.bridge = bridge;
    }

    /// One frame of the whole window. For now, the background alone.
    pub fn ui(&mut self, ui: &mut egui::Ui) {
        ui.painter().rect_filled(ui.max_rect(), 0.0, BG_000);
    }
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
        _egui_ctx: egui::Context,
        nice_gui_ctx: GuiContext,
        _frame: &mut Frame,
    ) -> Result<(), HandlerError> {
        let bridge = Box::new(NiceBridge::new(self.params.clone(), nice_gui_ctx));
        match &mut self.ui {
            Some(ui) => ui.set_bridge(bridge),
            None => {
                self.ui = Some(BorealUi::new(bridge, self.shared.clone(), self.settings));
            }
        }
        Ok(())
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut Frame) {
        if let Some(boreal) = &mut self.ui {
            boreal.ui(ui);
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
}
