//! Boréal without a host: the same engine and the same window, for the
//! application (`boreal-app`), which plays the part of the host.

use crate::{Boreal, presets, state};
use boreal_dsp::chain::Chain;
use boreal_gui::audio::AudioDesk;
use boreal_gui::{BorealEditor, UserSettings};
use nice_plug::prelude::*;
use nice_plug_core::context::PluginApi;
use nice_plug_core::context::gui::{GuiContext, GuiContextInner};
use nice_plug_core::params::InternalParamMut;
use nice_plug_core::params::internals::ParamPtr;
use nice_plug_core::plugin::ParamValue;
use std::num::NonZeroU32;
use std::sync::Arc;

/// The engine, played by the sound card.
pub struct Engine(Boreal);

impl Default for Engine {
    fn default() -> Self {
        Self::new(UserSettings::load())
    }
}

impl Engine {
    pub fn new(user: UserSettings) -> Self {
        Self(Boreal::new(user))
    }

    /// What is played, which outlives the engine's turns on the audio
    /// thread.
    pub fn session(&self) -> Session {
        Session {
            params: self.0.params.clone(),
        }
    }

    /// What the window shows, to open it once the engine plays.
    pub fn window(&self) -> Window {
        Window {
            params: self.0.params.clone(),
            shared: self.0.shared.clone(),
            user: self.0.user,
        }
    }

    /// Off the audio thread: ready for blocks of about `block` at
    /// `sample_rate`, from one channel or two.
    pub fn prepare(&mut self, sample_rate: f32, block: usize, mono: bool) {
        self.0.set_layout(&AudioIOLayout {
            main_input_channels: NonZeroU32::new(if mono { 1 } else { 2 }),
            main_output_channels: NonZeroU32::new(2),
            ..AudioIOLayout::const_default()
        });
        self.0.prepare(sample_rate, block);
        self.0.reset();
    }

    /// Audio thread: `left` and `right` hold the input, then the sound.
    pub fn process(&mut self, left: &mut [f32], right: &mut [f32]) {
        flush_denormals();
        self.0.process_channels(left, right);
    }

    /// Samples from the input to the output.
    pub fn latency(&self) -> usize {
        Chain::latency(&self.0.chain)
    }
}

/// The window's side of the engine.
pub struct Window {
    params: Arc<crate::BorealParams>,
    shared: Arc<boreal_gui::Shared>,
    user: UserSettings,
}

impl Window {
    /// The window, with the choice of the sound card.
    pub fn open(self, desk: Arc<dyn AudioDesk>) -> Option<BorealEditor> {
        let editor = boreal_gui::create_editor(
            self.params.clone(),
            self.params.board.clone(),
            self.shared,
            self.user,
            UserSettings::default_path(),
            presets::all(&self.params),
        )?;
        Some(editor.with_audio(desk))
    }
}

/// Numbers too small to hear count as zero, for this thread: they would
/// slow the filters down a great deal. Plugins get this from their wrapper.
fn flush_denormals() {
    #[cfg(target_arch = "x86_64")]
    {
        const FLUSH_TO_ZERO: u32 = 1 << 15;
        let mut mxcsr = 0_u32;
        // SAFETY: reads and writes this thread's own control register,
        // whose other bits stay as they are.
        unsafe {
            std::arch::asm!("stmxcsr [{}]", in(reg) &mut mxcsr);
            mxcsr |= FLUSH_TO_ZERO;
            std::arch::asm!("ldmxcsr [{}]", in(reg) &mxcsr);
        }
    }
    #[cfg(target_arch = "aarch64")]
    {
        const FLUSH_TO_ZERO: u64 = 1 << 24;
        let mut fpcr: u64;
        // SAFETY: as above.
        unsafe {
            std::arch::asm!("mrs {}, fpcr", out(reg) fpcr);
            fpcr |= FLUSH_TO_ZERO;
            std::arch::asm!("msr fpcr, {}", in(reg) fpcr);
        }
    }
}

/// The parameters and the board, kept from one launch to the next as a
/// project keeps them.
#[derive(Clone)]
pub struct Session {
    params: Arc<crate::BorealParams>,
}

impl Session {
    /// As a host would save it.
    pub fn save(&self) -> String {
        serde_json::to_string(&self.state()).expect("plain data")
    }

    /// Takes back what [`save`](Self::save) gave; `false`, and nothing
    /// changes, if it is not that.
    pub fn restore(&self, saved: &str) -> bool {
        let Ok(state) = serde_json::from_str::<PluginState>(saved) else {
            return false;
        };
        self.take(state);
        true
    }

    fn state(&self) -> PluginState {
        let value = |param: ParamPtr| {
            // SAFETY: the parameters live as long as `self.params`.
            unsafe {
                match param {
                    ParamPtr::FloatParam(p) => ParamValue::F32((*p).unmodulated_plain_value()),
                    ParamPtr::IntParam(p) => ParamValue::I32((*p).unmodulated_plain_value()),
                    ParamPtr::BoolParam(p) => ParamValue::Bool((*p).unmodulated_plain_value()),
                    ParamPtr::EnumParam(p) => match (*p).unmodulated_plain_id() {
                        Some(id) => ParamValue::String(id.to_owned()),
                        None => ParamValue::I32((*p).unmodulated_plain_value()),
                    },
                }
            }
        };
        let params = self.params.param_map().into_iter();
        PluginState {
            version: env!("CARGO_PKG_VERSION").to_owned(),
            params: params.map(|(id, p, _)| (id, value(p))).collect(),
            fields: self.params.serialize_fields(),
        }
    }

    fn take(&self, mut state: PluginState) {
        state::prepare(&mut state);
        for (id, param, _) in self.params.param_map() {
            // SAFETY: the parameters live as long as `self.params`.
            unsafe {
                match (param, state.params.get(&id)) {
                    (ParamPtr::FloatParam(p), Some(ParamValue::F32(v))) => {
                        (*p)._internal_set_plain_value(*v);
                    }
                    (ParamPtr::IntParam(p), Some(ParamValue::I32(v))) => {
                        (*p)._internal_set_plain_value(*v);
                    }
                    (ParamPtr::BoolParam(p), Some(ParamValue::Bool(v))) => {
                        (*p)._internal_set_plain_value(*v);
                    }
                    (ParamPtr::EnumParam(p), Some(ParamValue::I32(v))) => {
                        (*p)._internal_set_plain_value(*v);
                    }
                    (ParamPtr::EnumParam(p), Some(ParamValue::String(v))) => {
                        (*p).set_from_id(v);
                    }
                    _ => {}
                }
            }
        }
        self.params.deserialize_fields(&state.fields);
    }

    /// How the window changes the parameters.
    pub fn context(&self) -> GuiContext {
        GuiContext::new(Arc::new(Direct(self.clone())))
    }
}

/// Without a host in between, the window writes the parameters itself: each
/// is one atomic, which the engine reads at its next block.
struct Direct(Session);

impl GuiContextInner for Direct {
    fn plugin_api(&self) -> PluginApi {
        PluginApi::Standalone
    }

    unsafe fn raw_begin_set_parameter(&self, _: ParamPtr) {}

    unsafe fn raw_set_parameter_normalized(&self, param: ParamPtr, normalized: f32) {
        // SAFETY: the caller's promise.
        unsafe { param._internal_set_normalized_value(normalized) };
    }

    unsafe fn raw_end_set_parameter(&self, _: ParamPtr) {}

    fn get_state(&self) -> PluginState {
        self.0.state()
    }

    fn set_state(&self, state: PluginState) {
        self.0.take(state);
    }

    fn request_restart(&self) {}
}

#[cfg(test)]
mod tests {
    use super::*;
    use boreal_gui::board::Board;

    fn param(engine: &Engine, id: &str) -> ParamPtr {
        let map = engine.0.params.param_map();
        map.into_iter().find(|(i, ..)| i == id).unwrap().1
    }

    #[test]
    fn a_session_comes_back() {
        let one = Engine::new(UserSettings::default());
        let session = one.session();
        let at_rest = session.save();
        // SAFETY: `one` holds the parameters.
        unsafe {
            param(&one, "ember_drive")._internal_set_normalized_value(0.25);
            param(&one, "ember_on")._internal_set_normalized_value(1.0);
        }
        one.0.params.board.edit(|b| {
            let place = b.usual_place("rime");
            b.put("rime", place);
        });
        let saved = session.save();
        assert_ne!(saved, at_rest);

        let two = Engine::new(UserSettings::default());
        assert!(two.session().restore(&saved));
        assert_eq!(two.session().save(), saved);
        // SAFETY: `two` holds the parameters.
        let drive = unsafe { param(&two, "ember_drive").unmodulated_normalized_value() };
        assert!((drive - 0.25).abs() < 1e-6);
        let board: Board = two.0.params.board.read().clone();
        assert!(board.holds("rime"));
        assert!(!two.session().restore("not a session"));
        assert_eq!(two.session().save(), saved);
    }

    #[test]
    fn it_plays_from_one_channel() {
        let mut engine = Engine::new(UserSettings::default());
        engine.prepare(48_000.0, 128, true);
        let mut loudest = 0.0_f32;
        for block in 0..200 {
            let mut left: Vec<f32> = (0..128)
                .map(|i| ((block * 128 + i) as f32 * 0.03).sin() * 0.2)
                .collect();
            let mut right = vec![f32::NAN; 128];
            engine.process(&mut left, &mut right);
            loudest = left.iter().fold(loudest, |m, x| m.max(x.abs()));
            assert!(right.iter().all(|x| x.is_finite()));
        }
        assert!(loudest > 0.001);
        assert!(engine.latency() < 200);
    }
}
