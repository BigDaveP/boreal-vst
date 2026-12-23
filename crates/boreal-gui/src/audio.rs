//! The sound card, as the application shows it. In a host there is none:
//! the host has its own settings.

use crate::i18n::Lang;
use std::sync::Arc;

/// What plays the engine when there is no host.
pub trait AudioDesk: Send + Sync {
    /// How things are now. Called at each frame: it does not wait for the
    /// sound card.
    fn state(&self) -> Arc<AudioState>;

    /// Asks for a change, which [`state`](Self::state) shows once it is
    /// made.
    fn ask(&self, ask: AudioAsk);
}

/// A change of the sound card's settings; the numbers are places in the
/// lists of [`AudioState`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AudioAsk {
    System(usize),
    Input(Option<usize>),
    /// The first channel of the pair the guitar is plugged in, from 0.
    Channel(u16),
    Output(usize),
    Rate(usize),
    Buffer(usize),
    /// Look for the cards again, and open the chosen one.
    Again,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct AudioState {
    /// What drives the cards, such as WASAPI and ASIO.
    pub systems: Vec<String>,
    pub system: usize,
    /// One driver is both the input and the output.
    pub one_card: bool,
    pub inputs: Vec<String>,
    /// Without one, the amp is silent.
    pub input: Option<usize>,
    /// How many channels the input has, and the first of the pair in use.
    pub channels: u16,
    pub channel: u16,
    pub outputs: Vec<String>,
    pub output: Option<usize>,
    pub rates: Vec<u32>,
    pub rate: u32,
    pub buffers: Vec<u32>,
    pub buffer: u32,
    pub status: AudioStatus,
    /// Times the sound was cut since the card opened.
    pub cuts: u32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum AudioStatus {
    #[default]
    Opening,
    /// The guitar is heard this long after the string, about.
    Playing {
        delay_ms: f32,
    },
    /// The output is open; no input was chosen.
    NoInput,
    Trouble(AudioTrouble),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AudioTrouble {
    NoOutput,
    Busy,
    /// It was unplugged, or never came back.
    Gone,
    /// The system keeps the microphones from the application.
    Refused,
    /// Not at this rate or with this buffer.
    Unsupported,
    /// The system's own words.
    Other(String),
}

impl AudioState {
    /// Something for the player to do before they are heard.
    pub fn needs_the_player(&self) -> bool {
        matches!(self.status, AudioStatus::NoInput | AudioStatus::Trouble(_))
    }

    /// The button on the floor.
    pub fn button(&self, lang: Lang) -> String {
        match (&self.status, lang) {
            (AudioStatus::Playing { delay_ms }, Lang::Fr) => {
                format!("Latence {}", ms(*delay_ms, lang))
            }
            (AudioStatus::Playing { delay_ms }, Lang::En) => {
                format!("Latency {}", ms(*delay_ms, lang))
            }
            (AudioStatus::NoInput, Lang::Fr) => "Brancher la guitare".to_owned(),
            (AudioStatus::NoInput, Lang::En) => "Plug in the guitar".to_owned(),
            (_, Lang::Fr) => "Carte de son".to_owned(),
            (_, Lang::En) => "Sound card".to_owned(),
        }
    }

    /// How it is going, in a sentence or two.
    pub fn sentence(&self, lang: Lang) -> String {
        let fr = lang == Lang::Fr;
        let pick = |a: &str, b: &str| (if fr { a } else { b }).to_owned();
        match &self.status {
            AudioStatus::Opening => pick("La carte de son s’ouvre.", "The sound card is opening."),
            AudioStatus::NoInput => pick(
                "Choisis l’entrée où ta guitare est branchée. Avec un micro ouvert près des haut-parleurs, mets un casque : le son sifflerait.",
                "Choose the input your guitar is plugged in. With an open microphone near the speakers, wear headphones: it would howl.",
            ),
            AudioStatus::Playing { delay_ms } => {
                let delay = ms(*delay_ms, lang);
                match self.cuts {
                    0 if fr => format!("Environ {delay} entre la corde et le son."),
                    0 => format!("About {delay} from the string to the sound."),
                    1 if fr => {
                        "Le son a coupé une fois. Si ça revient, prends un tampon plus grand."
                            .to_owned()
                    }
                    1 => "The sound was cut once. If it happens again, take a larger buffer."
                        .to_owned(),
                    n if fr => format!("Le son a coupé {n} fois. Prends un tampon plus grand."),
                    n => format!("The sound was cut {n} times. Take a larger buffer."),
                }
            }
            AudioStatus::Trouble(trouble) => match trouble {
                AudioTrouble::NoOutput => {
                    pick("Aucune sortie de son trouvée.", "No sound output found.")
                }
                AudioTrouble::Busy => pick(
                    "Un autre logiciel tient la carte de son. Ferme-le, puis réessaie.",
                    "Another program holds the sound card. Close it, then try again.",
                ),
                AudioTrouble::Gone => pick(
                    "La carte de son ne répond plus. Rebranche-la : elle reprendra toute seule.",
                    "The sound card no longer answers. Plug it back in: it will start again by itself.",
                ),
                AudioTrouble::Refused => pick(
                    "Le système refuse l’accès au micro. Permets-le à Boréal dans ses réglages de confidentialité, puis réessaie.",
                    "The system denies access to the microphone. Allow it for Boréal in the privacy settings, then try again.",
                ),
                AudioTrouble::Unsupported => pick(
                    "La carte de son n’accepte pas ces réglages. Essaie une autre fréquence ou un autre tampon.",
                    "The sound card does not take these settings. Try another rate or buffer.",
                ),
                AudioTrouble::Other(words) if fr => {
                    format!("La carte de son ne s’ouvre pas. {words}")
                }
                AudioTrouble::Other(words) => format!("The sound card does not open. {words}"),
            },
        }
    }
}

/// `48 kHz`, `44,1 kHz`.
pub fn kilohertz(rate: u32, lang: Lang) -> String {
    let khz = (f64::from(rate) / 1000.0).to_string();
    match lang {
        Lang::Fr => format!("{} kHz", khz.replace('.', ",")),
        Lang::En => format!("{khz} kHz"),
    }
}

/// `7 ms`, and a decimal under ten.
pub fn ms(v: f32, lang: Lang) -> String {
    let v = if v < 9.95 {
        format!("{v:.1}")
    } else {
        format!("{v:.0}")
    };
    match lang {
        Lang::Fr => format!("{} ms", v.replace('.', ",")),
        Lang::En => format!("{v} ms"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_read_well() {
        assert_eq!(kilohertz(44_100, Lang::Fr), "44,1 kHz");
        assert_eq!(kilohertz(48_000, Lang::En), "48 kHz");
        assert_eq!(ms(7.34, Lang::Fr), "7,3 ms");
        assert_eq!(ms(9.97, Lang::En), "10 ms");
    }

    #[test]
    fn it_says_what_to_do() {
        let mut state = AudioState {
            rate: 48_000,
            status: AudioStatus::NoInput,
            ..AudioState::default()
        };
        assert!(state.needs_the_player());
        assert_eq!(state.button(Lang::Fr), "Brancher la guitare");
        state.status = AudioStatus::Playing { delay_ms: 6.5 };
        assert!(!state.needs_the_player());
        assert_eq!(state.button(Lang::Fr), "Latence 6,5 ms");
        state.cuts = 3;
        assert!(state.sentence(Lang::Fr).contains("3 fois"));
        state.status = AudioStatus::Trouble(AudioTrouble::Gone);
        assert!(state.needs_the_player());
    }
}
