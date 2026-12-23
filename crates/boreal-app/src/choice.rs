//! What the player chose for the sound card, kept in `audio.toml`, and what
//! their cards allow.

use boreal_gui::settings::write_atomically;
use cpal::traits::DeviceTrait;
use cpal::{Device, SampleFormat, SupportedBufferSize, SupportedStreamConfigRange};
use serde::{Deserialize, Serialize};
use std::io;
use std::path::Path;

/// The rates offered, when the cards take them. The first is the usual one.
const RATES: [u32; 4] = [44_100, 48_000, 88_200, 96_000];
const USUAL_RATE: u32 = 48_000;
/// The buffers offered.
const BUFFERS: [u32; 7] = [32, 64, 128, 256, 512, 1024, 2048];
const USUAL_BUFFER: u32 = 128;

/// More channels than any card has: what a virtual one says it takes.
const TOO_MANY: u16 = 64;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Choice {
    /// What drives the cards; the system's own when empty.
    pub system: String,
    /// The cards, by the name the system never changes. Without an input,
    /// nothing is heard: the application never opens a microphone that the
    /// player did not choose.
    pub input: Option<String>,
    /// The system's own when `None`.
    pub output: Option<String>,
    pub channel: u16,
    pub rate: Option<u32>,
    pub buffer: Option<u32>,
}

impl Choice {
    pub fn load(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|text| toml::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        let text = toml::to_string(self).map_err(io::Error::other)?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        write_atomically(path, text.as_bytes())
    }
}

/// One way of a card: its input, or its output.
pub struct Card {
    pub id: String,
    pub name: String,
    pub device: Device,
    ways: Vec<SupportedStreamConfigRange>,
    channels: u16,
}

/// How a card is opened.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Way {
    pub channels: u16,
    pub format: SampleFormat,
}

impl Card {
    pub fn input(device: &Device) -> Option<Self> {
        let ways = device.supported_input_configs().ok()?.collect();
        let usual = device.default_input_config().ok();
        Self::new(device, ways, usual.map(|c| c.channels()))
    }

    pub fn output(device: &Device) -> Option<Self> {
        let ways = device.supported_output_configs().ok()?.collect();
        let usual = device.default_output_config().ok();
        Self::new(device, ways, usual.map(|c| c.channels()))
    }

    fn new(
        device: &Device,
        ways: Vec<SupportedStreamConfigRange>,
        usual: Option<u16>,
    ) -> Option<Self> {
        let most = ways
            .iter()
            .map(SupportedStreamConfigRange::channels)
            .max()?;
        let name = device.description().ok()?.name().to_owned();
        Some(Self {
            id: device.id().ok()?.to_string(),
            name,
            device: device.clone(),
            channels: usual.unwrap_or(most),
            ways,
        })
    }

    fn takes(&self, rate: u32) -> bool {
        self.ways.iter().any(|w| w.contains_rate(rate))
    }

    /// At `rate`: with the card's own number of channels as an input, in
    /// stereo as an output when it can.
    pub fn way(&self, rate: u32, output: bool) -> Option<Way> {
        let own = if (output && self.channels != 2) || self.channels > TOO_MANY {
            2
        } else {
            self.channels
        };
        best(&self.ways, rate, own)
    }
}

/// The way that has `channels`, or the nearest above, or below; then the
/// format nearest to the engine's.
fn best(ways: &[SupportedStreamConfigRange], rate: u32, channels: u16) -> Option<Way> {
    let format = |f: SampleFormat| match f {
        SampleFormat::F32 => 0,
        SampleFormat::I32 => 1,
        SampleFormat::I24 => 2,
        SampleFormat::F64 => 3,
        SampleFormat::I16 => 4,
        SampleFormat::U16 => 5,
        _ => 6,
    };
    let ways = ways.iter().filter(|w| w.contains_rate(rate));
    let ways = ways.filter(|w| format(w.sample_format()) < 6);
    let way = ways.min_by_key(|w| {
        let has = w.channels();
        let far = (has < channels, has.abs_diff(channels));
        (far, format(w.sample_format()))
    })?;
    Some(Way {
        channels: way.channels(),
        format: way.sample_format(),
    })
}

/// The rates `output` takes, those of `input` first when they share one:
/// otherwise the input is brought to the output's.
pub fn rates(input: Option<&Card>, output: &Card) -> Vec<u32> {
    let taken = |cards: &[&Card]| -> Vec<u32> {
        let all = RATES.iter().copied();
        all.filter(|r| cards.iter().all(|c| c.takes(*r))).collect()
    };
    let both = input.map_or(Vec::new(), |i| taken(&[i, output]));
    let mut rates = if both.is_empty() {
        taken(&[output])
    } else {
        both
    };
    if rates.is_empty() {
        // A card with a rate of its own.
        rates.extend(output.ways.first().map(|w| w.max_sample_rate()));
    }
    rates
}

/// The rate to open at: the one asked for, or the usual one, among those
/// there are.
pub fn rate(asked: Option<u32>, rates: &[u32]) -> Option<u32> {
    let among = |r: u32| rates.contains(&r).then_some(r);
    asked
        .and_then(among)
        .or_else(|| among(USUAL_RATE))
        .or(rates.first().copied())
}

/// The input's rate, to go with `rate` at the output.
pub fn input_rate(input: &Card, rate: u32) -> Option<u32> {
    if input.takes(rate) {
        return Some(rate);
    }
    let near = |r: &u32| r.abs_diff(rate);
    let own = || input.ways.first().map(|w| w.max_sample_rate());
    let known = RATES.iter().copied().filter(|r| input.takes(*r));
    known.min_by_key(near).or_else(own)
}

/// The buffers that both cards take at `rate`.
pub fn buffers(input: Option<&Card>, output: &Card, rate: u32) -> Vec<u32> {
    let (mut min, mut max) = (0, u32::MAX);
    for card in input.into_iter().chain([output]) {
        let way = card.ways.iter().find(|w| w.contains_rate(rate));
        if let Some(SupportedBufferSize::Range { min: a, max: b }) = way.map(|w| w.buffer_size()) {
            min = min.max(*a);
            max = max.min(*b);
        }
    }
    let mut all: Vec<u32> = BUFFERS
        .iter()
        .copied()
        .filter(|b| (min..=max).contains(b))
        .collect();
    if all.is_empty() {
        // One size only, or two cards that share none.
        all.push(if min == 0 { USUAL_BUFFER } else { min });
    }
    all
}

/// The buffer nearest to the one asked for, or to the usual one.
pub fn buffer(asked: Option<u32>, buffers: &[u32]) -> u32 {
    let want = asked.unwrap_or(USUAL_BUFFER);
    let near = buffers.iter().copied().min_by_key(|b| b.abs_diff(want));
    near.unwrap_or(want)
}

/// `cards` with names that are all different: the second of a name says so.
pub fn tell_apart(cards: &mut [Card]) {
    for i in 1..cards.len() {
        let (before, rest) = cards.split_at_mut(i);
        let own = rest[0].name.clone();
        let mut n = 1;
        while before.iter().any(|c| c.name == rest[0].name) {
            n += 1;
            rest[0].name = format!("{own} ({n})");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn way(channels: u16, rates: (u32, u32), format: SampleFormat) -> SupportedStreamConfigRange {
        let buffer = SupportedBufferSize::Range { min: 64, max: 1024 };
        SupportedStreamConfigRange::new(channels, rates.0, rates.1, buffer, format)
    }

    #[test]
    fn a_choice_comes_back() {
        let dir = std::env::temp_dir().join(format!("boreal-app-choice-{}", std::process::id()));
        let path = dir.join("Boreal").join("audio.toml");
        assert_eq!(Choice::load(&path), Choice::default());
        let choice = Choice {
            input: Some("alsa:hw:1".into()),
            channel: 2,
            buffer: Some(64),
            ..Choice::default()
        };
        choice.save(&path).unwrap();
        assert_eq!(Choice::load(&path), choice);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_best_way_in() {
        let all = (44_100, 96_000);
        let ways = [
            way(1, all, SampleFormat::F32),
            way(2, all, SampleFormat::I16),
            way(2, all, SampleFormat::I32),
            way(8, (48_000, 48_000), SampleFormat::I32),
        ];
        let found = |rate, channels| best(&ways, rate, channels).map(|w| (w.channels, w.format));
        assert_eq!(found(48_000, 2), Some((2, SampleFormat::I32)));
        assert_eq!(found(48_000, 8), Some((8, SampleFormat::I32)));
        assert_eq!(found(44_100, 8), Some((2, SampleFormat::I32)));
        assert_eq!(found(48_000, 1), Some((1, SampleFormat::F32)));
        assert_eq!(found(22_050, 2), None);
    }

    #[test]
    fn what_is_asked_for_or_near() {
        assert_eq!(rate(Some(96_000), &[44_100, 96_000]), Some(96_000));
        assert_eq!(rate(Some(96_000), &[44_100, 48_000]), Some(48_000));
        assert_eq!(rate(None, &[44_100]), Some(44_100));
        assert_eq!(rate(None, &[]), None);
        assert_eq!(buffer(None, &BUFFERS), 128);
        assert_eq!(buffer(Some(64), &[480]), 480);
    }
}
