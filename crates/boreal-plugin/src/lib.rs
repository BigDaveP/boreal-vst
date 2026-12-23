//! Boréal plugin shell (CLAP + VST3): relays the parameters and the live
//! settings to the DSP [`Chain`], publishes its levels and pitch to the
//! interface, and opens the editor.

pub mod params;
pub mod presets;
pub mod standalone;
pub mod state;

use boreal_dsp::calibration::CalibrationMeter;
use boreal_dsp::chain::Chain;
use boreal_dsp::meter::PeakMeter;
use boreal_gui::Shared;
use boreal_gui::settings::InputChannel;
use nice_plug::prelude::*;
use std::num::NonZeroU32;
use std::sync::Arc;
use std::sync::atomic::Ordering;

pub use boreal_gui::UserSettings;
pub use params::BorealParams;

pub struct Boreal {
    params: Arc<BorealParams>,
    /// Global settings as they were when the plugin was created, read off
    /// the audio thread; never part of the preset state. The editor starts
    /// from them, and reads the file again each time it opens.
    user: UserSettings,
    /// Live state shared with the interface: calibration level, guitar
    /// input, tuner switch (rule R30), levels and pitch.
    shared: Arc<Shared>,
    chain: Chain,
    /// The input calibration measure, made in `activate` for its rate.
    cal_meter: CalibrationMeter,
    /// The guitar's peak before calibration, for the interface.
    in_peak: PeakMeter,
    /// The host's input is mono: the guitar is its one channel.
    mono_input: bool,
    /// Copy of the guitar (rule R43), which the chain writes over.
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
        shared.set_input_channel(user.input_channel);
        let params = Arc::new(BorealParams::default());
        Self {
            chain: Chain::with_door(params.board.door()),
            params,
            shared: Arc::new(shared),
            user,
            cal_meter: CalibrationMeter::new(48_000.0),
            in_peak: PeakMeter::new(48_000.0),
            mono_input: false,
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

    /// Off the audio thread: remembers whether the input is mono.
    fn set_layout(&mut self, layout: &AudioIOLayout) {
        self.mono_input = layout.main_input_channels == NonZeroU32::new(1);
    }

    /// Off the audio thread: the chain, the meters and the input copy for
    /// blocks of up to `max_block` at `sample_rate`, which the interface is
    /// told.
    fn prepare(&mut self, sample_rate: f32, max_block: usize) {
        let max_block = max_block.max(1);
        // Settings first: `prepare` then starts from them without a ramp.
        self.chain.set(&self.chain_settings());
        self.chain.prepare(sample_rate, max_block);
        self.cal_meter = CalibrationMeter::new(sample_rate);
        self.in_peak = PeakMeter::new(sample_rate);
        self.input = vec![0.0; max_block];
        self.shared
            .publish_host(sample_rate, max_block as u32, self.chain.latency() as u32);
    }

    /// Audio thread: the guitar, read from `left` and `right` (input
    /// channels 0 and 1) as the settings say, through the chain into both;
    /// then the levels and the pitch are published. With a mono input,
    /// `right` holds no input and only `left` is read.
    fn process_channels(&mut self, left: &mut [f32], right: &mut [f32]) {
        self.chain.set(&self.chain_settings());
        // Before the input is chosen: a measure asked for with another
        // input hears nothing of the old one.
        self.shared.start_calibration(&mut self.cal_meter);
        let channel = if self.mono_input {
            InputChannel::Left
        } else {
            self.shared.input_channel()
        };
        let n = left.len().min(right.len());
        let mut start = 0;
        while start < n && !self.input.is_empty() {
            let end = (start + self.input.len()).min(n);
            let input = &mut self.input[..end - start];
            // Both channels are read before the chain writes over them.
            let (l, r) = (&mut left[start..end], &mut right[start..end]);
            match channel {
                InputChannel::Left => input.copy_from_slice(l),
                InputChannel::Right => input.copy_from_slice(r),
                InputChannel::Sum => {
                    for ((x, l), r) in input.iter_mut().zip(&*l).zip(&*r) {
                        *x = (l + r) / 2.0;
                    }
                }
            }
            self.in_peak.push(input);
            self.shared.run_calibration(&mut self.cal_meter, input);
            self.chain.process(input, l, r);
            start = end;
        }
        self.shared.publish(
            n,
            self.chain.levels(),
            self.in_peak.peak(),
            self.chain.tuner(),
        );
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
        boreal_gui::create_editor(
            self.params.clone(),
            self.params.board.clone(),
            self.shared.clone(),
            self.user,
            UserSettings::default_path(),
            presets::all(&self.params),
        )
    }

    fn filter_state(state: &mut PluginState) {
        state::prepare(state);
    }

    fn activate(
        &mut self,
        audio_io_layout: &AudioIOLayout,
        buffer_config: &BufferConfig,
        context: &mut impl ActivateContext<Self>,
    ) -> bool {
        self.set_layout(audio_io_layout);
        self.prepare(
            buffer_config.sample_rate,
            buffer_config.max_buffer_size as usize,
        );
        context.set_latency_samples(self.chain.latency() as u32);
        true
    }

    fn reset(&mut self) {
        self.chain.reset();
        self.in_peak.reset();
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
        // One guitar in; the same signal goes to L and R.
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

    /// A pedal of L'atelier saved in a project plays as soon as the project
    /// opens, in a plugin that never saw it; its knobs are the parameters of
    /// its seat.
    #[test]
    fn a_project_plays_its_workshop_pedal() {
        const N: usize = 256;
        let run = |circuit: &str, knob: f32| -> f32 {
            let mut p = Boreal::new(UserSettings::default());
            let board = format!(
                r#"{{"before":[{{"pedal":"atelier:x","seat":4,"file":{{
                    "knobs":[{{"id":"level","label":"LEVEL","default":5}}],
                    "sound":{{"version":1,"circuit":{circuit}}}}}}}],"after":[]}}"#
            );
            let fields = std::collections::BTreeMap::from([("board", board)]);
            let project = serde_json::json!({ "params": {}, "fields": fields });
            let mut project = serde_json::from_value(project).unwrap();
            Boreal::filter_state(&mut project);
            p.params.deserialize_fields(&project.fields);
            let k1 = p.params.atelier[4].k1.as_ptr();
            // SAFETY: test only. `p` outlives `k1`.
            unsafe { k1._internal_set_normalized_value(knob) };
            p.prepare(48_000.0, N);
            let mut peak = 0.0f32;
            for block in 0..20 {
                let mut left: Vec<f32> = (0..N)
                    .map(|i| 0.1 * ((block * N + i) as f32 * 0.03).sin())
                    .collect();
                let mut right = vec![0.0; N];
                p.process_channels(&mut left, &mut right);
                peak = left.iter().fold(peak, |m, x| m.max(x.abs()));
            }
            peak
        };
        let level = r#"[{"id":"a","block":"gain","db":{"knob":"level","from":-80,"to":0}}]"#;
        let (off, full) = (run(level, 0.0), run(level, 1.0));
        assert!(full > 100.0 * off, "{full} and {off}");
        // The one the engine refuses lets the guitar through.
        assert!(run("[]", 0.0) > 100.0 * off);
    }

    /// The guitar comes from the chosen input (rule R43): L, R or
    /// (L + R)/2, the same through the chain, the live peak and the
    /// calibration's measure; a mono input is always channel 0. The buffers
    /// are the host's, processed in place, longer than the block prepared.
    #[test]
    fn input_channel_routing() {
        const N: usize = 256;
        let [stereo, mono] = Boreal::AUDIO_IO_LAYOUTS else {
            panic!("two layouts");
        };
        let tone = |hz: f32, gain: f32| -> Vec<f32> {
            (0..N * 40)
                .map(|i| gain * (std::f32::consts::TAU * hz * i as f32 / 48_000.0).sin())
                .collect()
        };
        let l = tone(196.0, 0.3);
        let r = tone(330.0, 0.15);
        let sum: Vec<f32> = l.iter().zip(&r).map(|(a, b)| (a + b) / 2.0).collect();
        // The output, and the live peak after it.
        let run = |layout: &AudioIOLayout, channel, l: &[f32], r: &[f32]| -> (Vec<f32>, f32) {
            let mut p = Boreal::new(UserSettings {
                input_channel: channel,
                ..UserSettings::default()
            });
            p.set_layout(layout);
            p.prepare(48_000.0, N);
            let (mut left, mut right) = (l.to_vec(), r.to_vec());
            let blocks = left.chunks_mut(N * 5 / 2).zip(right.chunks_mut(N * 5 / 2));
            for (left, right) in blocks {
                p.process_channels(left, right);
            }
            assert_eq!(left, right);
            (left, p.shared.in_peak.load())
        };
        let left_only = |x: &[f32]| run(stereo, InputChannel::Left, x, &vec![0.0; x.len()]);

        let of_left = left_only(&l);
        assert!(of_left.0.iter().any(|x| x.abs() > 1e-3), "the chain sounds");
        assert!((of_left.1 - 0.3).abs() < 0.01, "raw, before calibration");
        assert_eq!(run(stereo, InputChannel::Left, &l, &r), of_left);
        assert_eq!(run(stereo, InputChannel::Right, &l, &r), left_only(&r));
        assert_eq!(run(stereo, InputChannel::Sum, &l, &r), left_only(&sum));
        for channel in InputChannel::ALL {
            assert_eq!(run(mono, channel, &l, &r), of_left, "{channel:?}, mono");
        }
    }

    /// The calibration measures the chosen input, on the live peak's scale.
    #[test]
    fn calibration_measures_the_chosen_input() {
        let mut p = Boreal::new(UserSettings {
            input_channel: InputChannel::Right,
            ..UserSettings::default()
        });
        p.prepare(48_000.0, 512);
        p.shared.cal_request.store(true, Ordering::Release);
        for _ in 0..480 {
            let mut left = [0.9; 512];
            let mut right = [0.25; 512];
            p.process_channels(&mut left, &mut right);
        }
        assert_eq!(p.shared.cal_suggest.load(), -12.0);
        assert_eq!(p.shared.in_peak.load(), 0.25);
    }

    /// What the settings panel's last line shows, once prepared.
    #[test]
    fn host_values_reach_the_panel() {
        let mut p = Boreal::new(UserSettings::default());
        assert_eq!(p.shared.host(), None);
        p.prepare(96_000.0, 128);
        let host = p.shared.host().unwrap();
        assert_eq!((host.sample_rate, host.max_block), (96_000.0, 128));
        assert_eq!(host.latency_samples, p.chain.latency() as u32);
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
