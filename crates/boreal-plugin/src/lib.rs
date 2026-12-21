//! Boréal plugin shell (CLAP + VST3): relays the parameters and the user
//! settings to the DSP [`Chain`].

pub mod params;
pub mod settings;

use boreal_dsp::chain::Chain;
use nice_plug::prelude::*;
use std::num::NonZeroU32;
use std::sync::Arc;

pub use params::BorealParams;
pub use settings::UserSettings;

pub struct Boreal {
    params: Arc<BorealParams>,
    /// Global settings (calibration), read once off the audio thread;
    /// never part of the preset state.
    user: UserSettings,
    chain: Chain,
    /// Copy of the guitar (input channel 0), which the chain writes over.
    input: Vec<f32>,
}

impl Default for Boreal {
    fn default() -> Self {
        Self {
            params: Arc::new(BorealParams::default()),
            user: UserSettings::load(),
            chain: Chain::new(),
            input: Vec::new(),
        }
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
    type Editor = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn activate(
        &mut self,
        _audio_io_layout: &AudioIOLayout,
        buffer_config: &BufferConfig,
        context: &mut impl ActivateContext<Self>,
    ) -> bool {
        let max_block = (buffer_config.max_buffer_size as usize).max(1);
        // Settings first: `prepare` then starts from them without a ramp.
        self.chain
            .set(&self.params.chain_settings(self.user.cal_dbfs));
        self.chain.prepare(buffer_config.sample_rate, max_block);
        self.input = vec![0.0; max_block];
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
        self.chain
            .set(&self.params.chain_settings(self.user.cal_dbfs));
        let n = buffer.samples();
        let channels = buffer.as_slice();
        let Some((left, rest)) = channels.split_first_mut() else {
            return ProcessStatus::Normal;
        };
        let Some(right) = rest.first_mut() else {
            return ProcessStatus::Normal; // every layout has two outputs
        };
        // The guitar is read from input channel 0; the same signal goes to L and R.
        let mut start = 0;
        while start < n && !self.input.is_empty() {
            let end = (start + self.input.len()).min(n);
            let input = &mut self.input[..end - start];
            input.copy_from_slice(&left[start..end]);
            self.chain
                .process(input, &mut left[start..end], &mut right[start..end]);
            start = end;
        }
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
