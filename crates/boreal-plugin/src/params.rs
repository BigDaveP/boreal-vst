//! Plugin parameters. Identifiers are final (project automation depends on
//! them): never rename an `#[id]`.
//!
//! No parameter is smoothed here: the DSP smooths every value per sample,
//! so the plugin reads plain values once per block.

use boreal_dsp::amp::forge::FORGE_GEQ_RANGE_DB;
use boreal_dsp::amp::{
    AmpModel, FORGE_GEQ_HZ, ForgeChannelSettings, ForgeSettings, GEQ_HZ, GEQ_RANGE_DB,
    RampartSettings, RegentSettings, SovereignSettings,
};
use boreal_dsp::cab::mic::DISTANCE_MAX_CM;
use boreal_dsp::cab::{CabSettings, LEVEL_MAX_DB, LEVEL_MIN_DB, MicSettings};
use boreal_dsp::chain::{ChainSettings, OUT_RANGE_DB};
use boreal_dsp::clamp::ClampSettings;
use boreal_dsp::ember::EmberSettings;
use boreal_dsp::guest::{GUESTS, GuestSettings};
use boreal_dsp::modulation::{ChorusSettings, FlangerSettings, PhaserSettings};
use boreal_dsp::presets::INIT;
use boreal_gui::SharedBoard;
use boreal_gui::board::GUEST_KNOBS;
use boreal_gui::widgets::model::MODELS;
use nice_plug::prelude::*;
use std::sync::{Arc, RwLock};

use crate::state::Kept;

/// CLAMP threshold range, dB, and release range, ms.
const CLAMP_THRESH_DB: (f32, f32) = (-90.0, -20.0);
const CLAMP_DECAY_MS: (f32, f32) = (5.0, 500.0);

/// A front-panel knob, 0..10.
fn knob(name: &str, default: f32) -> FloatParam {
    FloatParam::new(
        name,
        default,
        FloatRange::Linear {
            min: 0.0,
            max: 10.0,
        },
    )
    .with_step_size(0.01)
    .with_value_to_string(formatters::v2s_f32_rounded(2))
}

fn db(name: &str, default: f32, (min, max): (f32, f32)) -> FloatParam {
    FloatParam::new(name, default, FloatRange::Linear { min, max })
        .with_unit(" dB")
        .with_step_size(0.1)
        .with_value_to_string(formatters::v2s_f32_rounded(1))
}

/// A place on the cabinet's front, 0..1, shown in percent.
fn place(name: &str, default: f32) -> FloatParam {
    FloatParam::new(name, default, FloatRange::Linear { min: 0.0, max: 1.0 })
        .with_unit(" %")
        .with_value_to_string(formatters::v2s_f32_percentage(0))
        .with_string_to_value(formatters::s2v_f32_percentage())
}

/// An amp's lead channel when on, its rhythm channel when off.
fn lead_param(name: &str, default: bool) -> BoolParam {
    BoolParam::new(name, default)
        .with_value_to_string(Arc::new(|lead| {
            if lead { "Lead" } else { "Rhythm" }.to_owned()
        }))
        .with_string_to_value(Arc::new(|s| match s.trim().to_lowercase().as_str() {
            "lead" => Some(true),
            "rhythm" => Some(false),
            _ => None,
        }))
}

/// SOVEREIGN's input: I when on, II when off.
fn input_param(name: &str, default: bool) -> BoolParam {
    BoolParam::new(name, default)
        .with_value_to_string(Arc::new(|high| if high { "I" } else { "II" }.to_owned()))
        .with_string_to_value(Arc::new(|s| match s.trim().to_uppercase().as_str() {
            "I" | "1" => Some(true),
            "II" | "2" => Some(false),
            _ => None,
        }))
}

/// The amp's model. Hosts store automation as a fraction of the range: a
/// range with more places would move them all.
fn model_param(default: AmpModel) -> IntParam {
    let range = IntRange::Linear {
        min: 1,
        max: MODELS as i32,
    };
    let default = match default {
        AmpModel::Forge => 1,
        AmpModel::Rampart => 2,
        AmpModel::Regent => 3,
        AmpModel::Sovereign => 4,
    };
    IntParam::new("Amp Model", default, range)
        .with_value_to_string(Arc::new(|n| match n {
            1 => "FORGE".to_owned(),
            2 => "RAMPART".to_owned(),
            3 => "REGENT".to_owned(),
            4 => "SOVEREIGN".to_owned(),
            n => n.to_string(),
        }))
        .with_string_to_value(Arc::new(|s| match s.trim().to_uppercase().as_str() {
            "FORGE" => Some(1),
            "RAMPART" => Some(2),
            "REGENT" => Some(3),
            "SOVEREIGN" => Some(4),
            n => n.parse().ok().filter(|n| (1..=MODELS as i32).contains(n)),
        }))
}

#[derive(Params)]
pub struct BorealParams {
    /// The pedals and their order, before and after the amp (rule R50).
    /// The audio thread only reads its order, from an atomic.
    #[persist = "board"]
    pub board: Arc<SharedBoard>,
    /// Name of the preset the project started from.
    #[persist = "preset"]
    pub preset: Arc<RwLock<String>>,
    /// What a later version saved (see [`crate::state`]).
    #[persist = "kept"]
    pub(crate) kept: RwLock<Kept>,

    #[id = "out_volume"]
    pub out_volume: FloatParam,
    /// The pedals after the amp are in its effects loop, or on the
    /// microphone's cable.
    #[id = "a_fx_loop"]
    pub fx_loop: BoolParam,

    #[nested(group = "CLAMP")]
    pub clamp: ClampParams,
    #[nested(group = "EMBER")]
    pub ember: EmberParams,
    #[nested(group = "RIME")]
    pub rime: RimeParams,
    #[nested(group = "WHORL")]
    pub whorl: WhorlParams,
    #[nested(group = "WAKE")]
    pub wake: WakeParams,
    /// The pedals of L'atelier, by their seat on the board: `atelier_on_1`
    /// to `atelier_k4_8`.
    #[nested(array, group = "ATELIER")]
    pub atelier: [AtelierParams; GUESTS],
    /// Which amp plays (see [`model_param`]).
    #[id = "a_model"]
    pub model_a: IntParam,
    #[nested(group = "FORGE A")]
    pub forge_a: ForgeParams,
    #[nested(group = "RAMPART A")]
    pub rampart_a: RampartParams,
    #[nested(group = "REGENT A")]
    pub regent_a: RegentParams,
    #[nested(group = "SOVEREIGN A")]
    pub sovereign_a: SovereignParams,
    #[nested(group = "CAB A")]
    pub cab_a: CabParams,
}

#[derive(Params)]
pub struct ClampParams {
    #[id = "clamp_on"]
    pub on: BoolParam,
    #[id = "clamp_thresh"]
    pub thresh: FloatParam,
    #[id = "clamp_decay"]
    pub decay: FloatParam,
}

#[derive(Params)]
pub struct EmberParams {
    #[id = "ember_on"]
    pub on: BoolParam,
    #[id = "ember_drive"]
    pub drive: FloatParam,
    #[id = "ember_tone"]
    pub tone: FloatParam,
    #[id = "ember_level"]
    pub level: FloatParam,
}

#[derive(Params)]
pub struct RimeParams {
    #[id = "rime_on"]
    pub on: BoolParam,
    #[id = "rime_rate"]
    pub rate: FloatParam,
    #[id = "rime_depth"]
    pub depth: FloatParam,
    #[id = "rime_mix"]
    pub mix: FloatParam,
}

#[derive(Params)]
pub struct WhorlParams {
    #[id = "whorl_on"]
    pub on: BoolParam,
    #[id = "whorl_rate"]
    pub rate: FloatParam,
    #[id = "whorl_depth"]
    pub depth: FloatParam,
    #[id = "whorl_feedback"]
    pub feedback: FloatParam,
}

#[derive(Params)]
pub struct WakeParams {
    #[id = "wake_on"]
    pub on: BoolParam,
    #[id = "wake_rate"]
    pub rate: FloatParam,
    #[id = "wake_depth"]
    pub depth: FloatParam,
    #[id = "wake_regen"]
    pub regen: FloatParam,
    #[id = "wake_mix"]
    pub mix: FloatParam,
}

/// A seat for a pedal of L'atelier. The host cannot be told the names of
/// its knobs, which change with the pedal.
#[derive(Params)]
pub struct AtelierParams {
    #[id = "atelier_on"]
    pub on: BoolParam,
    #[id = "atelier_k1"]
    pub k1: FloatParam,
    #[id = "atelier_k2"]
    pub k2: FloatParam,
    #[id = "atelier_k3"]
    pub k3: FloatParam,
    #[id = "atelier_k4"]
    pub k4: FloatParam,
}

#[derive(Params)]
pub struct ForgeParams {
    #[id = "a_forge_channel"]
    pub channel: IntParam,

    #[id = "a_forge_c1_gain"]
    pub c1_gain: FloatParam,
    #[id = "a_forge_c1_bass"]
    pub c1_bass: FloatParam,
    #[id = "a_forge_c1_mid"]
    pub c1_mid: FloatParam,
    #[id = "a_forge_c1_treble"]
    pub c1_treble: FloatParam,
    #[id = "a_forge_c1_presence"]
    pub c1_presence: FloatParam,
    #[id = "a_forge_c1_master"]
    pub c1_master: FloatParam,

    #[id = "a_forge_c2_gain"]
    pub c2_gain: FloatParam,
    #[id = "a_forge_c2_bass"]
    pub c2_bass: FloatParam,
    #[id = "a_forge_c2_mid"]
    pub c2_mid: FloatParam,
    #[id = "a_forge_c2_treble"]
    pub c2_treble: FloatParam,
    #[id = "a_forge_c2_presence"]
    pub c2_presence: FloatParam,
    #[id = "a_forge_c2_master"]
    pub c2_master: FloatParam,

    #[id = "a_forge_c3_gain"]
    pub c3_gain: FloatParam,
    #[id = "a_forge_c3_bass"]
    pub c3_bass: FloatParam,
    #[id = "a_forge_c3_mid"]
    pub c3_mid: FloatParam,
    #[id = "a_forge_c3_treble"]
    pub c3_treble: FloatParam,
    #[id = "a_forge_c3_presence"]
    pub c3_presence: FloatParam,
    #[id = "a_forge_c3_master"]
    pub c3_master: FloatParam,

    #[id = "a_forge_geq_on"]
    pub geq_on: BoolParam,
    #[id = "a_forge_geq_80"]
    pub geq_80: FloatParam,
    #[id = "a_forge_geq_240"]
    pub geq_240: FloatParam,
    #[id = "a_forge_geq_750"]
    pub geq_750: FloatParam,
    #[id = "a_forge_geq_2200"]
    pub geq_2200: FloatParam,
    #[id = "a_forge_geq_6600"]
    pub geq_6600: FloatParam,
    #[id = "a_forge_resonance"]
    pub resonance: FloatParam,
}

#[derive(Params)]
pub struct RampartParams {
    /// Lead when on, rhythm when off.
    #[id = "a_rampart_channel"]
    pub lead: BoolParam,
    #[id = "a_rampart_rhythm_pre"]
    pub rhythm_pre: FloatParam,
    #[id = "a_rampart_rhythm_post"]
    pub rhythm_post: FloatParam,
    #[id = "a_rampart_crunch"]
    pub crunch: BoolParam,
    #[id = "a_rampart_bright"]
    pub bright: BoolParam,
    #[id = "a_rampart_lead_pre"]
    pub lead_pre: FloatParam,
    #[id = "a_rampart_lead_post"]
    pub lead_post: FloatParam,
    #[id = "a_rampart_low"]
    pub low: FloatParam,
    #[id = "a_rampart_mid"]
    pub mid: FloatParam,
    #[id = "a_rampart_high"]
    pub high: FloatParam,
    #[id = "a_rampart_resonance"]
    pub resonance: FloatParam,
    #[id = "a_rampart_presence"]
    pub presence: FloatParam,
}

#[derive(Params)]
pub struct RegentParams {
    /// Lead when on, rhythm when off.
    #[id = "a_regent_lead_on"]
    pub lead: BoolParam,
    #[id = "a_regent_volume"]
    pub volume: FloatParam,
    #[id = "a_regent_treble"]
    pub treble: FloatParam,
    #[id = "a_regent_bass"]
    pub bass: FloatParam,
    #[id = "a_regent_middle"]
    pub middle: FloatParam,
    #[id = "a_regent_master"]
    pub master: FloatParam,
    #[id = "a_regent_lead_drive"]
    pub lead_drive: FloatParam,
    #[id = "a_regent_lead_master"]
    pub lead_master: FloatParam,
    #[id = "a_regent_presence"]
    pub presence: FloatParam,
    #[id = "a_regent_bright"]
    pub bright: BoolParam,
    #[id = "a_regent_shift"]
    pub shift: BoolParam,
    #[id = "a_regent_deep"]
    pub deep: BoolParam,
    #[id = "a_regent_geq_on"]
    pub geq_on: BoolParam,
    #[id = "a_regent_geq_80"]
    pub geq_80: FloatParam,
    #[id = "a_regent_geq_240"]
    pub geq_240: FloatParam,
    #[id = "a_regent_geq_750"]
    pub geq_750: FloatParam,
    #[id = "a_regent_geq_2200"]
    pub geq_2200: FloatParam,
    #[id = "a_regent_geq_6600"]
    pub geq_6600: FloatParam,
}

#[derive(Params)]
pub struct SovereignParams {
    /// Input I when on, II when off.
    #[id = "a_sovereign_input"]
    pub input: BoolParam,
    #[id = "a_sovereign_gain"]
    pub gain: FloatParam,
    #[id = "a_sovereign_master"]
    pub master: FloatParam,
    #[id = "a_sovereign_bass"]
    pub bass: FloatParam,
    #[id = "a_sovereign_middle"]
    pub middle: FloatParam,
    #[id = "a_sovereign_treble"]
    pub treble: FloatParam,
    #[id = "a_sovereign_presence"]
    pub presence: FloatParam,
}

#[derive(Params)]
pub struct CabParams {
    #[id = "a_cab_on"]
    pub on: BoolParam,
    #[id = "a_cab_level"]
    pub level: FloatParam,
    #[id = "a_mic_x"]
    pub mic_x: FloatParam,
    #[id = "a_mic_y"]
    pub mic_y: FloatParam,
    #[id = "a_mic_distance"]
    pub mic_distance: FloatParam,
}

impl Default for BorealParams {
    fn default() -> Self {
        Self::with_defaults(&ChainSettings::default())
    }
}

impl BorealParams {
    /// Parameters whose defaults are `d`: a new project's, or a preset's.
    pub(crate) fn with_defaults(d: &ChainSettings) -> Self {
        Self {
            board: Arc::default(),
            preset: Arc::new(RwLock::new(INIT.to_owned())),
            kept: RwLock::default(),
            out_volume: db("Output Volume", d.out_db, OUT_RANGE_DB),
            fx_loop: BoolParam::new("Effects Loop", d.fx_loop),
            clamp: ClampParams::new(d.clamp_on, &d.clamp),
            ember: EmberParams::new(d.ember_on, &d.ember),
            rime: RimeParams::new(d.chorus_on, &d.chorus),
            whorl: WhorlParams::new(d.phaser_on, &d.phaser),
            wake: WakeParams::new(d.flanger_on, &d.flanger),
            atelier: std::array::from_fn(|i| AtelierParams::new(i + 1, &d.guests[i])),
            model_a: model_param(d.model),
            forge_a: ForgeParams::new(&d.forge),
            rampart_a: RampartParams::new(&d.rampart),
            regent_a: RegentParams::new(&d.regent),
            sovereign_a: SovereignParams::new(&d.sovereign),
            cab_a: CabParams::new(&d.cab),
        }
    }
}

impl ClampParams {
    fn new(on: bool, d: &ClampSettings) -> Self {
        Self {
            on: BoolParam::new("CLAMP On", on),
            thresh: db("CLAMP Thresh", d.thresh_db, CLAMP_THRESH_DB),
            decay: FloatParam::new(
                "CLAMP Decay",
                d.decay_ms,
                FloatRange::Skewed {
                    min: CLAMP_DECAY_MS.0,
                    max: CLAMP_DECAY_MS.1,
                    factor: FloatRange::skew_factor(-1.5),
                },
            )
            .with_unit(" ms")
            .with_step_size(1.0)
            .with_value_to_string(formatters::v2s_f32_rounded(0)),
        }
    }
}

impl EmberParams {
    fn new(on: bool, d: &EmberSettings) -> Self {
        Self {
            on: BoolParam::new("EMBER On", on),
            drive: knob("EMBER Drive", d.drive),
            tone: knob("EMBER Tone", d.tone),
            level: knob("EMBER Level", d.level),
        }
    }
}

impl RimeParams {
    fn new(on: bool, d: &ChorusSettings) -> Self {
        Self {
            on: BoolParam::new("RIME On", on),
            rate: knob("RIME Rate", d.rate),
            depth: knob("RIME Depth", d.depth),
            mix: knob("RIME Mix", d.mix),
        }
    }
}

impl WhorlParams {
    fn new(on: bool, d: &PhaserSettings) -> Self {
        Self {
            on: BoolParam::new("WHORL On", on),
            rate: knob("WHORL Rate", d.rate),
            depth: knob("WHORL Depth", d.depth),
            feedback: knob("WHORL Feedback", d.feedback),
        }
    }
}

impl WakeParams {
    fn new(on: bool, d: &FlangerSettings) -> Self {
        Self {
            on: BoolParam::new("WAKE On", on),
            rate: knob("WAKE Rate", d.rate),
            depth: knob("WAKE Depth", d.depth),
            regen: knob("WAKE Regen", d.regen),
            mix: knob("WAKE Mix", d.mix),
        }
    }
}

impl AtelierParams {
    fn new(seat: usize, d: &GuestSettings) -> Self {
        let k = |n: usize| knob(&format!("ATELIER {seat} Knob {n}"), d.values[n - 1]);
        Self {
            on: BoolParam::new(format!("ATELIER {seat} On"), d.on),
            k1: k(1),
            k2: k(2),
            k3: k(3),
            k4: k(4),
        }
    }

    fn knobs(&self) -> [f32; GUEST_KNOBS] {
        [&self.k1, &self.k2, &self.k3, &self.k4].map(|k| k.value())
    }
}

impl ForgeParams {
    fn new(d: &ForgeSettings) -> Self {
        let [c1, c2, c3] = d.ch;
        let geq = |i: usize| {
            let name = format!("GEQ {} Hz", FORGE_GEQ_HZ[i]);
            db(
                &name,
                d.geq_db[i],
                (-FORGE_GEQ_RANGE_DB, FORGE_GEQ_RANGE_DB),
            )
        };
        Self {
            channel: IntParam::new(
                "Channel",
                d.channel as i32,
                IntRange::Linear { min: 1, max: 3 },
            ),
            c1_gain: knob("Ch1 Gain", c1.gain),
            c1_bass: knob("Ch1 Bass", c1.bass),
            c1_mid: knob("Ch1 Mid", c1.mid),
            c1_treble: knob("Ch1 Treble", c1.treble),
            c1_presence: knob("Ch1 Presence", c1.presence),
            c1_master: knob("Ch1 Master", c1.master),
            c2_gain: knob("Ch2 Gain", c2.gain),
            c2_bass: knob("Ch2 Bass", c2.bass),
            c2_mid: knob("Ch2 Mid", c2.mid),
            c2_treble: knob("Ch2 Treble", c2.treble),
            c2_presence: knob("Ch2 Presence", c2.presence),
            c2_master: knob("Ch2 Master", c2.master),
            c3_gain: knob("Ch3 Gain", c3.gain),
            c3_bass: knob("Ch3 Bass", c3.bass),
            c3_mid: knob("Ch3 Mid", c3.mid),
            c3_treble: knob("Ch3 Treble", c3.treble),
            c3_presence: knob("Ch3 Presence", c3.presence),
            c3_master: knob("Ch3 Master", c3.master),
            geq_on: BoolParam::new("GEQ On", d.geq_on),
            geq_80: geq(0),
            geq_240: geq(1),
            geq_750: geq(2),
            geq_2200: geq(3),
            geq_6600: geq(4),
            resonance: knob("Resonance", d.resonance),
        }
    }

    fn settings(&self) -> ForgeSettings {
        let ch = |g: &FloatParam,
                  b: &FloatParam,
                  m: &FloatParam,
                  t: &FloatParam,
                  p: &FloatParam,
                  v: &FloatParam| ForgeChannelSettings {
            gain: g.value(),
            bass: b.value(),
            mid: m.value(),
            treble: t.value(),
            presence: p.value(),
            master: v.value(),
        };
        ForgeSettings {
            channel: self.channel.value().clamp(1, 3) as u8,
            ch: [
                ch(
                    &self.c1_gain,
                    &self.c1_bass,
                    &self.c1_mid,
                    &self.c1_treble,
                    &self.c1_presence,
                    &self.c1_master,
                ),
                ch(
                    &self.c2_gain,
                    &self.c2_bass,
                    &self.c2_mid,
                    &self.c2_treble,
                    &self.c2_presence,
                    &self.c2_master,
                ),
                ch(
                    &self.c3_gain,
                    &self.c3_bass,
                    &self.c3_mid,
                    &self.c3_treble,
                    &self.c3_presence,
                    &self.c3_master,
                ),
            ],
            geq_on: self.geq_on.value(),
            geq_db: [
                self.geq_80.value(),
                self.geq_240.value(),
                self.geq_750.value(),
                self.geq_2200.value(),
                self.geq_6600.value(),
            ],
            resonance: self.resonance.value(),
        }
    }
}

impl RampartParams {
    fn new(d: &RampartSettings) -> Self {
        Self {
            lead: lead_param("RAMPART Channel", d.lead),
            rhythm_pre: knob("RAMPART Rhythm Pre", d.rhythm_pre),
            rhythm_post: knob("RAMPART Rhythm Post", d.rhythm_post),
            crunch: BoolParam::new("RAMPART Crunch", d.crunch),
            bright: BoolParam::new("RAMPART Bright", d.bright),
            lead_pre: knob("RAMPART Lead Pre", d.lead_pre),
            lead_post: knob("RAMPART Lead Post", d.lead_post),
            low: knob("RAMPART Low", d.low),
            mid: knob("RAMPART Mid", d.mid),
            high: knob("RAMPART High", d.high),
            resonance: knob("RAMPART Resonance", d.resonance),
            presence: knob("RAMPART Presence", d.presence),
        }
    }

    fn settings(&self) -> RampartSettings {
        RampartSettings {
            lead: self.lead.value(),
            rhythm_pre: self.rhythm_pre.value(),
            rhythm_post: self.rhythm_post.value(),
            crunch: self.crunch.value(),
            bright: self.bright.value(),
            lead_pre: self.lead_pre.value(),
            lead_post: self.lead_post.value(),
            low: self.low.value(),
            mid: self.mid.value(),
            high: self.high.value(),
            resonance: self.resonance.value(),
            presence: self.presence.value(),
        }
    }
}

impl RegentParams {
    fn new(d: &RegentSettings) -> Self {
        let geq = |i: usize| {
            let name = format!("REGENT GEQ {} Hz", GEQ_HZ[i]);
            db(&name, d.geq_db[i], (-GEQ_RANGE_DB, GEQ_RANGE_DB))
        };
        Self {
            lead: lead_param("REGENT Mode", d.lead),
            volume: knob("REGENT Volume", d.volume),
            treble: knob("REGENT Treble", d.treble),
            bass: knob("REGENT Bass", d.bass),
            middle: knob("REGENT Middle", d.middle),
            master: knob("REGENT Master", d.master),
            lead_drive: knob("REGENT Lead Drive", d.lead_drive),
            lead_master: knob("REGENT Lead Master", d.lead_master),
            presence: knob("REGENT Presence", d.presence),
            bright: BoolParam::new("REGENT Bright", d.bright),
            shift: BoolParam::new("REGENT Shift", d.shift),
            deep: BoolParam::new("REGENT Deep", d.deep),
            geq_on: BoolParam::new("REGENT GEQ On", d.geq_on),
            geq_80: geq(0),
            geq_240: geq(1),
            geq_750: geq(2),
            geq_2200: geq(3),
            geq_6600: geq(4),
        }
    }

    fn settings(&self) -> RegentSettings {
        RegentSettings {
            lead: self.lead.value(),
            volume: self.volume.value(),
            treble: self.treble.value(),
            bass: self.bass.value(),
            middle: self.middle.value(),
            master: self.master.value(),
            lead_drive: self.lead_drive.value(),
            lead_master: self.lead_master.value(),
            presence: self.presence.value(),
            bright: self.bright.value(),
            shift: self.shift.value(),
            deep: self.deep.value(),
            geq_on: self.geq_on.value(),
            geq_db: [
                self.geq_80.value(),
                self.geq_240.value(),
                self.geq_750.value(),
                self.geq_2200.value(),
                self.geq_6600.value(),
            ],
        }
    }
}

impl SovereignParams {
    fn new(d: &SovereignSettings) -> Self {
        Self {
            input: input_param("SOVEREIGN Input", d.high),
            gain: knob("SOVEREIGN Gain", d.gain),
            master: knob("SOVEREIGN Master", d.master),
            bass: knob("SOVEREIGN Bass", d.bass),
            middle: knob("SOVEREIGN Middle", d.middle),
            treble: knob("SOVEREIGN Treble", d.treble),
            presence: knob("SOVEREIGN Presence", d.presence),
        }
    }

    fn settings(&self) -> SovereignSettings {
        SovereignSettings {
            high: self.input.value(),
            gain: self.gain.value(),
            master: self.master.value(),
            bass: self.bass.value(),
            middle: self.middle.value(),
            treble: self.treble.value(),
            presence: self.presence.value(),
        }
    }
}

impl CabParams {
    fn new(d: &CabSettings) -> Self {
        Self {
            on: BoolParam::new("CAB On", d.on),
            level: db("CAB Level", d.level_db, (LEVEL_MIN_DB, LEVEL_MAX_DB)),
            mic_x: place("MIC Across", d.mic.x),
            mic_y: place("MIC Down", d.mic.y),
            mic_distance: FloatParam::new(
                "MIC Distance",
                d.mic.distance_cm,
                FloatRange::Linear {
                    min: 0.0,
                    max: DISTANCE_MAX_CM,
                },
            )
            .with_unit(" cm")
            .with_step_size(0.1)
            .with_value_to_string(formatters::v2s_f32_rounded(1)),
        }
    }
}

impl BorealParams {
    /// The chain settings for the current parameter values. `cal_dbfs`
    /// comes from the user settings and `tuner_on` from the interface
    /// (rule R30), never from the preset; so does `tuner_thru`, which the
    /// plugin sets (rule R42; `false` here).
    pub fn chain_settings(&self, cal_dbfs: f32, tuner_on: bool) -> ChainSettings {
        ChainSettings {
            cal_dbfs,
            tuner_on,
            tuner_thru: false,
            clamp_on: self.clamp.on.value(),
            clamp: ClampSettings {
                thresh_db: self.clamp.thresh.value(),
                decay_ms: self.clamp.decay.value(),
            },
            ember_on: self.ember.on.value(),
            ember: EmberSettings {
                drive: self.ember.drive.value(),
                tone: self.ember.tone.value(),
                level: self.ember.level.value(),
            },
            model: match self.model_a.value() {
                2 => AmpModel::Rampart,
                3 => AmpModel::Regent,
                4 => AmpModel::Sovereign,
                _ => AmpModel::Forge,
            },
            forge: self.forge_a.settings(),
            rampart: self.rampart_a.settings(),
            regent: self.regent_a.settings(),
            sovereign: self.sovereign_a.settings(),
            cab: CabSettings {
                on: self.cab_a.on.value(),
                level_db: self.cab_a.level.value(),
                mic: MicSettings {
                    x: self.cab_a.mic_x.value(),
                    y: self.cab_a.mic_y.value(),
                    distance_cm: self.cab_a.mic_distance.value(),
                },
            },
            fx_loop: self.fx_loop.value(),
            out_db: self.out_volume.value(),
            board: self.board.order(),
            chorus_on: self.rime.on.value(),
            chorus: ChorusSettings {
                rate: self.rime.rate.value(),
                depth: self.rime.depth.value(),
                mix: self.rime.mix.value(),
            },
            phaser_on: self.whorl.on.value(),
            phaser: PhaserSettings {
                rate: self.whorl.rate.value(),
                depth: self.whorl.depth.value(),
                feedback: self.whorl.feedback.value(),
            },
            flanger_on: self.wake.on.value(),
            flanger: FlangerSettings {
                rate: self.wake.rate.value(),
                depth: self.wake.depth.value(),
                regen: self.wake.regen.value(),
                mix: self.wake.mix.value(),
            },
            guests: std::array::from_fn(|i| GuestSettings {
                on: self.atelier[i].on.value(),
                values: self.board.guest_values(i, self.atelier[i].knobs()),
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The parameter defaults are the DSP defaults.
    #[test]
    fn params_defaults_match_settings() {
        let p = BorealParams::default();
        assert_eq!(p.chain_settings(-12.0, false), ChainSettings::default());
    }

    /// The tuner is not a parameter (rule R30): it reaches the chain from
    /// the interface's atomic only.
    #[test]
    fn tuner_is_not_a_parameter() {
        let p = BorealParams::default();
        assert!(p.param_map().iter().all(|(id, _, _)| id != "tuner_on"));
        assert!(p.chain_settings(-12.0, true).tuner_on);
        assert!(!p.chain_settings(-12.0, false).tuner_on);
    }

    /// The identifiers, in full: they are final. `tuner_on` left them at
    /// step 3 (rule R30), the one exception.
    #[test]
    fn params_ids_are_final() {
        let p = BorealParams::default();
        let mut ids: Vec<String> = p.param_map().into_iter().map(|(id, _, _)| id).collect();
        ids.sort();
        let mut want: Vec<String> = [
            "out_volume",
            "clamp_on",
            "clamp_thresh",
            "clamp_decay",
            "ember_on",
            "ember_drive",
            "ember_tone",
            "ember_level",
            "a_forge_channel",
            "rime_on",
            "rime_rate",
            "rime_depth",
            "rime_mix",
            "whorl_on",
            "whorl_rate",
            "whorl_depth",
            "whorl_feedback",
            "wake_on",
            "wake_rate",
            "wake_depth",
            "wake_regen",
            "wake_mix",
            "a_forge_geq_on",
            "a_forge_geq_80",
            "a_forge_geq_240",
            "a_forge_geq_750",
            "a_forge_geq_2200",
            "a_forge_geq_6600",
            "a_forge_resonance",
            "a_cab_on",
            "a_cab_level",
            "a_mic_x",
            "a_mic_y",
            "a_mic_distance",
            "a_fx_loop",
            "a_model",
            "a_rampart_channel",
            "a_rampart_rhythm_pre",
            "a_rampart_rhythm_post",
            "a_rampart_crunch",
            "a_rampart_bright",
            "a_rampart_lead_pre",
            "a_rampart_lead_post",
            "a_rampart_low",
            "a_rampart_mid",
            "a_rampart_high",
            "a_rampart_resonance",
            "a_rampart_presence",
            "a_regent_lead_on",
            "a_regent_volume",
            "a_regent_treble",
            "a_regent_bass",
            "a_regent_middle",
            "a_regent_master",
            "a_regent_lead_drive",
            "a_regent_lead_master",
            "a_regent_presence",
            "a_regent_bright",
            "a_regent_shift",
            "a_regent_deep",
            "a_regent_geq_on",
            "a_regent_geq_80",
            "a_regent_geq_240",
            "a_regent_geq_750",
            "a_regent_geq_2200",
            "a_regent_geq_6600",
            "a_sovereign_input",
            "a_sovereign_gain",
            "a_sovereign_master",
            "a_sovereign_bass",
            "a_sovereign_middle",
            "a_sovereign_treble",
            "a_sovereign_presence",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        for n in 1..=3 {
            for k in ["gain", "bass", "mid", "treble", "presence", "master"] {
                want.push(format!("a_forge_c{n}_{k}"));
            }
        }
        for seat in 1..=8 {
            for k in ["on", "k1", "k2", "k3", "k4"] {
                want.push(format!("atelier_{k}_{seat}"));
            }
        }
        want.sort();
        assert_eq!(ids, want);
    }

    /// The interface writes the seats' parameters by these names.
    #[test]
    fn the_interface_knows_the_seats() {
        let ids: Vec<String> = BorealParams::default()
            .param_map()
            .into_iter()
            .map(|(id, _, _)| id)
            .collect();
        for id in boreal_gui::board::GUEST_PARAMS.concat() {
            assert!(ids.iter().any(|i| i == id), "{id}");
        }
    }

    /// The interface and the parameter agree on where each amp is, and
    /// on its name.
    #[test]
    fn amp_models_are_where_the_interface_puts_them() {
        let p = BorealParams::default();
        for (n, name, model) in [
            (1, "FORGE", AmpModel::Forge),
            (2, "RAMPART", AmpModel::Rampart),
            (3, "REGENT", AmpModel::Regent),
            (4, "SOVEREIGN", AmpModel::Sovereign),
        ] {
            let v = boreal_gui::widgets::model::normalized(n);
            assert_eq!(p.model_a.preview_plain(v), n as i32);
            assert_eq!(p.model_a.normalized_value_to_string(v, true), name);
            let ptr = p.model_a.as_ptr();
            // SAFETY: test only. `p` outlives `ptr`, and nothing else holds it.
            unsafe { ptr._internal_set_normalized_value(v) };
            assert_eq!(p.chain_settings(-12.0, false).model, model);
        }
    }

    /// Hosts read back what they show.
    #[test]
    fn amp_model_names_round_trip() {
        let p = model_param(AmpModel::Forge);
        for k in 0..MODELS {
            let v = k as f32 / (MODELS - 1) as f32;
            let text = p.normalized_value_to_string(v, true);
            assert_eq!(p.string_to_normalized_value(&text), Some(v), "{text}");
        }
    }

    /// The new gate keeps the saved projects' values: same identifiers, same
    /// ranges (automation is stored normalized), same defaults.
    #[test]
    fn clamp_params_unchanged() {
        let p = BorealParams::default();
        let ids: Vec<String> = p.param_map().into_iter().map(|(id, _, _)| id).collect();
        for id in ["clamp_on", "clamp_thresh", "clamp_decay"] {
            assert!(ids.iter().any(|i| i == id), "{id} is gone");
        }
        let c = &p.clamp;
        assert!(!c.on.default_plain_value());
        for (param, min, max, default) in [
            (&c.thresh, -90.0, -20.0, -60.0),
            (&c.decay, 5.0, 500.0, 60.0),
        ] {
            assert_eq!(param.preview_plain(0.0), min);
            assert_eq!(param.preview_plain(1.0), max);
            assert_eq!(param.default_plain_value(), default);
        }
    }

    /// Every parameter reaches its own field of the chain settings: moving
    /// any one of them away from its default changes the settings, and no
    /// two parameters change them the same way.
    #[test]
    fn params_reach_the_chain() {
        let p = BorealParams::default();
        let base = p.chain_settings(-20.0, false);
        assert_eq!(base.cal_dbfs, -20.0);
        let mut seen: Vec<(String, ChainSettings)> = Vec::new();
        for (id, ptr, _) in p.param_map() {
            // SAFETY: test only. `p` outlives `ptr`, and no host or other
            // thread holds these parameters.
            unsafe {
                let d = ptr.default_normalized_value();
                let moved = match id.as_str() {
                    _ if d < 0.5 => 1.0,
                    _ => 0.0,
                };
                ptr._internal_set_normalized_value(moved);
                let s = p.chain_settings(-20.0, false);
                ptr._internal_set_normalized_value(d);
                assert_ne!(s, base, "{id} does not reach the chain");
                if let Some((other, _)) = seen.iter().find(|(_, t)| *t == s) {
                    panic!("{id} and {other} change the same setting");
                }
                seen.push((id, s));
            }
        }
        assert_eq!(p.chain_settings(-20.0, false), base);
    }
}
