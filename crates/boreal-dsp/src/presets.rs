//! The factory presets (three-amps spec, §6): the pedals and their order,
//! the amp, the cabinet. Never the calibration, the tuner or the output
//! volume, which belong to the player's rig: they are left at their defaults
//! here, and whoever loads a preset leaves them alone.
//!
//! Names are final: projects remember which one they started from. They fit
//! the top bar's display (14 characters).

use crate::amp::{
    AmpModel, ForgeChannelSettings, ForgeSettings, RampartSettings, RegentSettings,
    SovereignSettings,
};
use crate::board::{BoardOrder, Pedal};
use crate::cab::CabSettings;
use crate::chain::ChainSettings;
use crate::clamp::ClampSettings;
use crate::ember::EmberSettings;
use crate::modulation::ChorusSettings;

/// The preset a new project starts from: every setting at its default.
pub const INIT: &str = "INIT";

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Preset {
    pub name: &'static str,
    pub settings: ChainSettings,
}

/// In the order the arrows go through them.
pub fn factory() -> Vec<Preset> {
    [
        (INIT, ChainSettings::default()),
        ("DROP D CRUSH", drop_d_crush()),
        ("DROP C MACHINE", drop_c_machine()),
        ("DROP A WEIGHT", drop_a_weight()),
        ("THRASH GALLOP", thrash_gallop()),
        ("DOWNPICK", downpick()),
        ("PROG RHYTHM", prog_rhythm()),
        ("PROG LEAD", prog_lead()),
        ("GROOVE BITE", groove_bite()),
        ("THREE CHORDS", three_chords()),
        ("HEAVY MIDS", heavy_mids()),
        ("NORTHERN DEATH", northern_death()),
        ("GLASS CLEAN", glass_clean()),
    ]
    .map(|(name, settings)| Preset { name, settings })
    .to_vec()
}

fn drop_d_crush() -> ChainSettings {
    let mut forge = ForgeSettings {
        channel: 3,
        geq_on: true,
        geq_db: [3.0, 0.0, -3.5, 0.0, -1.3],
        resonance: 6.6,
        ..ForgeSettings::default()
    };
    forge.ch[2] = ForgeChannelSettings {
        gain: 6.9,
        bass: 6.3,
        mid: 3.7,
        treble: 5.4,
        presence: 2.6,
        master: 4.1,
    };
    ChainSettings {
        forge,
        cab: cab(5.0),
        ..tight(
            ClampSettings {
                thresh_db: -42.0,
                decay_ms: 188.0,
            },
            EmberSettings {
                drive: 7.7,
                tone: 8.1,
                level: 8.4,
            },
        )
    }
}

fn drop_c_machine() -> ChainSettings {
    ChainSettings {
        model: AmpModel::Rampart,
        rampart: RampartSettings {
            lead_pre: 6.5,
            lead_post: 5.0,
            low: 5.5,
            mid: 3.5,
            high: 6.5,
            resonance: 5.5,
            presence: 5.5,
            ..RampartSettings::default()
        },
        ..tight(
            ClampSettings {
                thresh_db: -45.0,
                decay_ms: 120.0,
            },
            EmberSettings {
                drive: 1.0,
                tone: 5.5,
                level: 7.5,
            },
        )
    }
}

/// The lower the string, the less gain and lows before the amp.
fn drop_a_weight() -> ChainSettings {
    ChainSettings {
        model: AmpModel::Rampart,
        rampart: RampartSettings {
            lead_pre: 5.8,
            lead_post: 5.0,
            low: 3.0,
            mid: 5.5,
            high: 7.5,
            resonance: 5.5,
            presence: 6.5,
            ..RampartSettings::default()
        },
        ..tight(
            ClampSettings {
                thresh_db: -45.0,
                decay_ms: 90.0,
            },
            EmberSettings {
                drive: 0.0,
                tone: 6.5,
                level: 8.5,
            },
        )
    }
}

/// REGENT behind CLAMP, with no pedal pushing it: its tone stack already
/// keeps the lows out of the gain. `level_db` puts it at the others' volume.
fn regent(regent: RegentSettings, thresh_db: f32, decay_ms: f32, level_db: f32) -> ChainSettings {
    ChainSettings {
        clamp_on: true,
        clamp: ClampSettings {
            thresh_db,
            decay_ms,
        },
        model: AmpModel::Regent,
        regent,
        cab: cab(level_db),
        ..ChainSettings::default()
    }
}

fn thrash_gallop() -> ChainSettings {
    let amp = RegentSettings {
        volume: 9.5,
        treble: 7.0,
        bass: 2.0,
        middle: 4.0,
        master: 4.0,
        lead_drive: 5.0,
        lead_master: 3.75,
        presence: 4.5,
        geq_db: [5.0, 0.0, -6.0, 2.5, 5.0],
        ..RegentSettings::default()
    };
    regent(amp, -45.0, 90.0, 7.8)
}

fn downpick() -> ChainSettings {
    let amp = RegentSettings {
        volume: 9.0,
        treble: 7.0,
        bass: 1.75,
        middle: 4.0,
        master: 4.5,
        lead_drive: 7.0,
        lead_master: 5.0,
        presence: 4.5,
        geq_db: [6.0, 0.0, -7.0, 3.0, 6.0],
        ..RegentSettings::default()
    };
    regent(amp, -45.0, 80.0, -1.8)
}

fn prog_rhythm() -> ChainSettings {
    let amp = RegentSettings {
        volume: 7.5,
        treble: 6.0,
        bass: 5.0,
        middle: 4.0,
        lead_drive: 8.0,
        presence: 3.0,
        geq_db: [5.0, -4.0, -7.0, 5.0, 6.0],
        ..RegentSettings::default()
    };
    regent(amp, -45.0, 120.0, 1.4)
}

/// The mids forward and the notes left to ring.
fn prog_lead() -> ChainSettings {
    let amp = RegentSettings {
        volume: 7.5,
        treble: 6.5,
        bass: 2.0,
        middle: 6.0,
        lead_drive: 8.0,
        presence: 4.0,
        shift: true,
        geq_db: [1.0, 1.0, 1.5, 1.0, 0.0],
        ..RegentSettings::default()
    };
    regent(amp, -55.0, 250.0, 0.0)
}

fn groove_bite() -> ChainSettings {
    let amp = RegentSettings {
        volume: 7.5,
        treble: 6.5,
        bass: 2.5,
        middle: 6.0,
        lead_drive: 7.5,
        presence: 4.5,
        geq_db: [4.0, 0.0, -2.0, 3.0, 5.0],
        ..RegentSettings::default()
    };
    regent(amp, -42.0, 80.0, 0.0)
}

/// SOVEREIGN straight in, CLAMP only there for the silences.
fn sovereign(sovereign: SovereignSettings, clamp: ClampSettings, level_db: f32) -> ChainSettings {
    ChainSettings {
        clamp_on: true,
        clamp,
        model: AmpModel::Sovereign,
        sovereign,
        cab: cab(level_db),
        ..ChainSettings::default()
    }
}

fn three_chords() -> ChainSettings {
    let amp = SovereignSettings {
        gain: 7.5,
        bass: 5.0,
        middle: 6.0,
        treble: 7.0,
        presence: 6.0,
        master: 5.5,
        ..SovereignSettings::default()
    };
    let clamp = ClampSettings {
        thresh_db: -55.0,
        decay_ms: 150.0,
    };
    sovereign(amp, clamp, -2.4)
}

/// No lows but those the amp keeps with BASS at 0, and every mid it has.
fn heavy_mids() -> ChainSettings {
    let amp = SovereignSettings {
        gain: 9.0,
        bass: 0.0,
        middle: 10.0,
        treble: 3.0,
        presence: 4.5,
        ..SovereignSettings::default()
    };
    let clamp = ClampSettings {
        thresh_db: -50.0,
        decay_ms: 150.0,
    };
    sovereign(amp, clamp, 1.4)
}

/// EMBER makes the gain the amp does not have, and tightens it.
fn northern_death() -> ChainSettings {
    let amp = SovereignSettings {
        gain: 7.0,
        bass: 5.0,
        middle: 5.0,
        treble: 6.5,
        presence: 6.0,
        ..SovereignSettings::default()
    };
    let clamp = ClampSettings {
        thresh_db: -45.0,
        decay_ms: 100.0,
    };
    ChainSettings {
        ember_on: true,
        ember: EmberSettings {
            drive: 2.0,
            tone: 6.0,
            level: 8.0,
        },
        ..sovereign(amp, clamp, 0.3)
    }
}

fn glass_clean() -> ChainSettings {
    let mut forge = ForgeSettings {
        channel: 1,
        geq_on: true,
        geq_db: [-2.0, -3.0, 0.0, 4.0, 5.0],
        ..ForgeSettings::default()
    };
    forge.ch[0] = ForgeChannelSettings {
        gain: 3.0,
        bass: 2.5,
        mid: 4.5,
        treble: 8.5,
        presence: 9.0,
        master: 8.0,
    };
    ChainSettings {
        forge,
        cab: cab(8.0),
        chorus: ChorusSettings {
            rate: 3.0,
            depth: 3.5,
            mix: 3.5,
        },
        board: BoardOrder::new(&[Pedal::Clamp, Pedal::Ember], &[Pedal::Chorus]),
        ..ChainSettings::default()
    }
}

/// The cabinet, louder by `level_db`: every preset plays about as loud as
/// INIT, and the author's amp knobs stay his.
fn cab(level_db: f32) -> CabSettings {
    CabSettings {
        level_db,
        ..CabSettings::default()
    }
}

/// CLAMP, then EMBER pushing the amp.
fn tight(clamp: ClampSettings, ember: EmberSettings) -> ChainSettings {
    ChainSettings {
        clamp_on: true,
        clamp,
        ember_on: true,
        ember,
        ..ChainSettings::default()
    }
}
