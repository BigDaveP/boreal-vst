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

pub use app::{BorealApp, BorealUi, ScaleRequest};
pub use bridge::{Bridge, NiceBridge};
pub use i18n::{Lang, Text, tr};
pub use settings::{UiScale, UserSettings};
pub use shared::{AtomicF32, Shared};

use nice_plug_core::context::gui::GuiContext;
use nice_plug_core::editor::dpi::{LogicalSize, NativeSize, Size};
use nice_plug_core::editor::{Editor, HostMethods, ParentWindowHandle, ResizeHint, SpawnedEditor};
use nice_plug_core::params::Params;
use nice_plug_core::plugin::TrackInfo;
use nice_plug_egui::{
    EguiEditor, EguiEditorHandle, EguiEditorState, EguiNiceSettings, RepaintNotifier,
};
use std::error::Error;
use std::sync::Arc;

/// Window size at 100 %, logical pixels (spec §6.4).
pub const WINDOW_SIZE: (f64, f64) = (1200.0, 870.0);

/// The plugin's editor: nice-plug-egui's, which it hands everything but
/// its size to.
///
/// nice-plug-egui 0.6.0 reports the window's size without its zoom (the
/// window scale) before the window first opens, and in logical pixels on
/// macOS, without it at all times. The host would then make room for a
/// 1200 × 870 window at 125 %. This editor reports 1200 × 870 zoomed, at
/// the display's scale as the last window saw it (1 before the first).
pub struct BorealEditor {
    inner: EguiEditor<BorealApp>,
    state: Arc<EguiEditorState>,
    display_scale: Arc<AtomicF32>,
}

impl Editor for BorealEditor {
    type Handle = EguiEditorHandle;

    fn spawn(
        &self,
        parent: Option<ParentWindowHandle>,
        wait_for_parent: bool,
        fallback_scale_factor: Option<f64>,
        gui_context: GuiContext,
        host: Option<HostMethods>,
    ) -> Result<SpawnedEditor<Self::Handle>, Box<dyn Error>> {
        self.inner.spawn(
            parent,
            wait_for_parent,
            fallback_scale_factor,
            gui_context,
            host,
        )
    }

    fn size(&self) -> NativeSize<u32> {
        window_size(self.state.user_scale_factor(), self.display_scale.load())
    }

    fn resize_hint(&self) -> ResizeHint {
        self.inner.resize_hint()
    }

    fn track_info_updated(&self, info: TrackInfo) {
        self.inner.track_info_updated(info);
    }

    unsafe fn assume_standalone_in_process(&self) {
        // SAFETY: the caller upholds the same invariants.
        unsafe { self.inner.assume_standalone_in_process() }
    }
}

/// 1200 × 870 zoomed by `zoom`, in native pixels at the display scale
/// `display` (1 when it is not known).
fn window_size(zoom: f32, display: f32) -> NativeSize<u32> {
    let display = if display.is_finite() && display > 0.0 {
        display
    } else {
        1.0
    };
    let zoom = f64::from(zoom);
    let logical = LogicalSize::new(WINDOW_SIZE.0 * zoom, WINDOW_SIZE.1 * zoom);
    NativeSize::from_size(Size::Logical(logical), f64::from(display))
}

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
    let app = BorealApp::new(params, shared, settings);
    let display_scale = app.display_scale.clone();
    let inner = nice_plug_egui::create_egui_editor(
        state.clone(),
        RepaintNotifier::new(),
        EguiNiceSettings::new().with_tile("Boréal"),
        app,
    )?;
    Some(BorealEditor {
        inner,
        state,
        display_scale,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_size_at_each_step() {
        assert_eq!(window_size(1.25, f32::NAN), NativeSize::new(1500, 1088));
        assert_eq!(window_size(1.25, 0.0), NativeSize::new(1500, 1088));
        // A 150 % display: physical pixels, except on macOS (points).
        let want = if cfg!(target_os = "macos") {
            NativeSize::new(1500, 1088)
        } else {
            NativeSize::new(2250, 1631)
        };
        assert_eq!(window_size(1.25, 1.5), want);
        assert_eq!(window_size(1.0, 1.0), NativeSize::new(1200, 870));
    }
}
