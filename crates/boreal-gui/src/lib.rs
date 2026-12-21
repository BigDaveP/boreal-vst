//! Boréal's editor (egui through nice-plug-egui), its global settings, and
//! the state it shares with the audio thread.

pub mod app;
pub mod assets;
pub mod ballistics;
pub mod bridge;
pub mod i18n;
pub mod motion;
pub mod settings;
pub mod shared;
pub mod tuner_logic;
pub mod vfd;
pub mod views;
pub mod widgets;

pub use app::{BorealApp, BorealUi};
pub use bridge::{Bridge, NiceBridge};
pub use i18n::{Lang, Text, tr};
pub use settings::{UiScale, UserSettings};
pub use shared::{AtomicF32, Shared};

use nice_plug_core::editor::dpi::LogicalSize;
use nice_plug_core::params::Params;
use nice_plug_egui::{EguiEditor, EguiEditorState, EguiNiceSettings, RepaintNotifier};
use std::sync::Arc;

/// Window size at 100 %, logical pixels (spec §6.4).
pub const WINDOW_SIZE: (f64, f64) = (1200.0, 870.0);

/// The editor the plugin returns from `Plugin::editor()`.
pub type BorealEditor = EguiEditor<BorealApp>;

/// The plugin's editor: a 1200 × 870 window zoomed by the settings' window
/// scale.
pub fn create_editor(
    params: Arc<dyn Params>,
    shared: Arc<Shared>,
    settings: UserSettings,
) -> Option<BorealEditor> {
    let state = EguiEditorState::from_size(
        LogicalSize::new(WINDOW_SIZE.0, WINDOW_SIZE.1),
        settings.ui_scale.factor(),
    );
    nice_plug_egui::create_egui_editor(
        state,
        RepaintNotifier::new(),
        EguiNiceSettings::new().with_tile("Boréal"),
        BorealApp::new(params, shared, settings),
    )
}
