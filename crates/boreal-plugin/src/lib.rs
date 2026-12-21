//! Boréal plugin shell (CLAP + VST3).

use nice_plug::prelude::*;
use std::num::NonZeroU32;
use std::sync::Arc;

/// Plugin parameters. Identifiers are final: never rename an `#[id]`.
#[derive(Params)]
pub struct BorealParams {
    #[id = "out_volume"]
    pub out_volume: FloatParam,
}

pub struct Boreal {
    params: Arc<BorealParams>,
}

impl Default for Boreal {
    fn default() -> Self {
        Self {
            params: Arc::new(BorealParams {
                out_volume: FloatParam::new(
                    "Output Volume",
                    0.0,
                    FloatRange::Linear {
                        min: -60.0,
                        max: 12.0,
                    },
                )
                .with_unit(" dB")
                .with_smoother(SmoothingStyle::Linear(20.0)),
            }),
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

    fn process(
        &mut self,
        buffer: &mut Buffer,
        _aux: &mut AuxiliaryBuffers,
        _context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        for mut frame in buffer.iter_samples() {
            let gain = util::db_to_gain_fast(self.params.out_volume.smoothed.next());
            // The guitar is read from input channel 0 and copied to every output channel.
            let guitar = *frame.get_mut(0).unwrap() * gain;
            for sample in frame {
                *sample = guitar;
            }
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
