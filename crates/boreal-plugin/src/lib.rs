//! Boréal plugin shell (CLAP + VST3): relays the parameters and the live
//! settings to the DSP [`Chain`], publishes its levels and pitch to the
//! interface, and opens the editor.

pub mod params;

use boreal_dsp::calibration::CalibrationMeter;
use boreal_dsp::chain::Chain;
use boreal_gui::Shared;
use nice_plug::prelude::*;
use std::num::NonZeroU32;
use std::sync::Arc;
use std::sync::atomic::Ordering;

pub use boreal_gui::UserSettings;
pub use params::BorealParams;

pub struct Boreal {
    params: Arc<BorealParams>,
    /// Global settings, read once off the audio thread; never part of the
    /// preset state. The editor starts from them.
    user: UserSettings,
    /// Live state shared with the interface: calibration level, tuner
    /// switch (rule R30), levels and pitch.
    shared: Arc<Shared>,
    chain: Chain,
    /// The input calibration measure, made in `activate` for its rate.
    cal_meter: CalibrationMeter,
    /// Copy of the guitar (input channel 0), which the chain writes over.
    input: Vec<f32>,
}

impl Default for Boreal {
    fn default() -> Self {
        Self::new(UserSettings::load())
    }
}

impl Boreal {
    /// A plugin starting from the global settings `user`.
    fn new(user: UserSettings) -> Self {
        let shared = Shared::new(user.cal_dbfs);
        let bypass = user.tuner_output == boreal_gui::tuner_logic::TunerOutput::Bypass;
        shared.tuner_bypass.store(bypass, Ordering::Relaxed);
        Self {
            params: Arc::new(BorealParams::default()),
            shared: Arc::new(shared),
            user,
            chain: Chain::new(),
            cal_meter: CalibrationMeter::new(48_000.0),
            input: Vec::new(),
        }
    }

    /// The chain's settings: the parameters, and from the interface's
    /// atomics the calibration and the tuner. The open tuner mutes the
    /// output only while the TN-1's cable is in OUTPUT, not in BYPASS
    /// (rule R42).
    fn chain_settings(&self) -> boreal_dsp::chain::ChainSettings {
        let mut s = self.params.chain_settings(
            self.shared.cal_dbfs.load(),
            self.shared.tuner_open.load(Ordering::Relaxed),
        );
        s.tuner_thru = self.shared.tuner_bypass.load(Ordering::Relaxed);
        s
    }

    /// Off the audio thread: the chain and the input copy for blocks of up
    /// to `max_block` at `sample_rate`.
    fn prepare(&mut self, sample_rate: f32, max_block: usize) {
        let max_block = max_block.max(1);
        // Settings first: `prepare` then starts from them without a ramp.
        self.chain.set(&self.chain_settings());
        self.chain.prepare(sample_rate, max_block);
        self.cal_meter = CalibrationMeter::new(sample_rate);
        self.input = vec![0.0; max_block];
    }

    /// Audio thread: the guitar, read from `left` (input channel 0),
    /// through the chain into `left` and `right`; then the levels and the
    /// pitch are published.
    fn process_channels(&mut self, left: &mut [f32], right: &mut [f32]) {
        self.chain.set(&self.chain_settings());
        let n = left.len().min(right.len());
        let mut start = 0;
        while start < n && !self.input.is_empty() {
            let end = (start + self.input.len()).min(n);
            let input = &mut self.input[..end - start];
            input.copy_from_slice(&left[start..end]);
            self.shared.run_calibration(&mut self.cal_meter, input);
            self.chain
                .process(input, &mut left[start..end], &mut right[start..end]);
            start = end;
        }
        self.shared.publish(self.chain.levels(), self.chain.tuner());
    }
}

impl Plugin for Boreal {
    const NAME: &'static str = "Boréal";
    const VENDOR: &'static str = "BigDaveP";
    const URL: &'static str = "https://github.com/BigDaveP/boreal-vst";
    const EMAIL: &'static str = "";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[
        AudioIOLayout {
            main_input_channels: NonZeroU32::new(2),
            main_output_channels: NonZeroU32::new(2),
            ..AudioIOLayout::const_default()
        },
        AudioIOLayout {
            main_input_channels: NonZeroU32::new(1),
            main_output_channels: NonZeroU32::new(2),
            ..AudioIOLayout::const_default()
        },
    ];

    type SysExMessage = ();
    type BackgroundTask = ();
    type Editor = boreal_gui::BorealEditor;

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn editor(&mut self, _async_executor: AsyncExecutor<Self>) -> Option<Self::Editor> {
        boreal_gui::create_editor(self.params.clone(), self.shared.clone(), self.user)
    }

    fn activate(
        &mut self,
        _audio_io_layout: &AudioIOLayout,
        buffer_config: &BufferConfig,
        context: &mut impl ActivateContext<Self>,
    ) -> bool {
        self.prepare(
            buffer_config.sample_rate,
            buffer_config.max_buffer_size as usize,
        );
        context.set_latency_samples(self.chain.latency() as u32);
        true
    }

    fn reset(&mut self) {
        self.chain.reset();
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        _aux: &mut AuxiliaryBuffers,
        _context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        let n = buffer.samples();
        let channels = buffer.as_slice();
        let Some((left, rest)) = channels.split_first_mut() else {
            return ProcessStatus::Normal;
        };
        let Some(right) = rest.first_mut() else {
            return ProcessStatus::Normal; // every layout has two outputs
        };
        // The guitar is read from input channel 0; the same signal goes to L and R.
        self.process_channels(&mut left[..n], &mut right[..n]);
        ProcessStatus::Normal
    }
}

impl ClapPlugin for Boreal {
    const CLAP_ID: &'static str = "io.github.bigdavep.boreal";
    const CLAP_DESCRIPTION: Option<&'static str> = Some("Guitar amp and effects");
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::AudioEffect,
        ClapFeature::Stereo,
        ClapFeature::Mono,
        ClapFeature::Distortion,
    ];
}

impl Vst3Plugin for Boreal {
    const VST3_CLASS_ID: [u8; 16] = *b"BorealGuitarFx01";
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] =
        &[Vst3SubCategory::Fx, Vst3SubCategory::Distortion];
}

nice_export_clap!(Boreal);
nice_export_vst3!(Boreal);

#[cfg(test)]
mod tests {
    use super::*;
    use boreal_gui::Bridge;
    use boreal_gui::NiceBridge;
    use nice_plug::context::gui::{GuiContext, GuiContextInner};
    use std::sync::Mutex;

    /// A host that applies every write at once and logs the gesture.
    #[derive(Default)]
    struct FakeHost {
        log: Mutex<Vec<String>>,
    }

    impl GuiContextInner for FakeHost {
        fn plugin_api(&self) -> PluginApi {
            PluginApi::Clap
        }
        unsafe fn raw_begin_set_parameter(&self, param: ParamPtr) {
            let name = unsafe { param.name() }.to_owned();
            self.log.lock().unwrap().push(format!("begin {name}"));
        }
        unsafe fn raw_set_parameter_normalized(&self, param: ParamPtr, normalized: f32) {
            // SAFETY: the test's parameters outlive the bridge.
            unsafe { param._internal_set_normalized_value(normalized) };
            self.log.lock().unwrap().push(format!("set {normalized}"));
        }
        unsafe fn raw_end_set_parameter(&self, param: ParamPtr) {
            let name = unsafe { param.name() }.to_owned();
            self.log.lock().unwrap().push(format!("end {name}"));
        }
        fn get_state(&self) -> PluginState {
            unimplemented!()
        }
        fn set_state(&self, _state: PluginState) {}
        fn request_restart(&self) {}
    }

    /// The tuner open with its cable in BYPASS (rule R42): the output is the
    /// chain's own, as with the tuner closed; in OUTPUT, silence.
    #[test]
    fn tuner_bypass_passes_audio() {
        const N: usize = 256;
        let run = |open: bool, bypass: bool| -> Vec<f32> {
            let mut p = Boreal::new(UserSettings::default());
            p.shared.tuner_open.store(open, Ordering::Relaxed);
            p.shared.tuner_bypass.store(bypass, Ordering::Relaxed);
            p.prepare(48_000.0, N);
            let mut out = Vec::new();
            for block in 0..40 {
                let mut left: Vec<f32> = (0..N)
                    .map(|i| {
                        let t = (block * N + i) as f32 / 48_000.0;
                        0.3 * (std::f32::consts::TAU * 196.0 * t).sin()
                    })
                    .collect();
                let mut right = vec![0.0; N];
                p.process_channels(&mut left, &mut right);
                assert_eq!(left, right);
                out.extend(left);
            }
            out
        };
        let closed = run(false, false);
        assert!(closed.iter().any(|x| x.abs() > 1e-3), "the chain sounds");
        assert_eq!(run(true, true), closed);
        assert!(run(true, false).iter().all(|&x| x == 0.0));
        // Closed, BYPASS changes nothing.
        assert_eq!(run(false, true), closed);
    }

    /// The editor's bridge reads and writes the plugin's parameters by id.
    #[test]
    fn nice_bridge_reaches_the_params() {
        let params = Arc::new(BorealParams::default());
        let host = Arc::new(FakeHost::default());
        let bridge = NiceBridge::new(params.clone(), GuiContext::new(host.clone()));

        let d = bridge.default_normalized("ember_drive");
        assert_eq!(bridge.normalized("ember_drive"), d);
        assert_eq!(d, params.ember.drive.default_normalized_value());

        bridge.begin("ember_drive");
        bridge.set_normalized("ember_drive", 0.8);
        bridge.set_normalized("ember_drive", f32::NAN); // ignored
        bridge.end("ember_drive");
        assert_eq!(params.ember.drive.value(), 8.0);
        assert_eq!(bridge.normalized("ember_drive"), 0.8);
        assert_eq!(bridge.display("ember_drive"), "8.00");
        assert_eq!(bridge.display("out_volume"), "0.0 dB");
        assert_eq!(
            *host.log.lock().unwrap(),
            ["begin EMBER Drive", "set 0.8", "end EMBER Drive"]
        );

        // Unknown ids (the old `tuner_on` among them) read 0 and write nothing.
        for id in ["tuner_on", "nope"] {
            assert_eq!(bridge.normalized(id), 0.0);
            bridge.begin(id);
            bridge.set_normalized(id, 1.0);
            bridge.end(id);
            assert_eq!(bridge.display(id), "");
        }
        assert_eq!(host.log.lock().unwrap().len(), 3);
    }
}
