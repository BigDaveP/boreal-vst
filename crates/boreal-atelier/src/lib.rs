//! L'atelier without a window: the pedals a player makes, what changing one
//! does to its file, where they are kept, and the link with the workshop of
//! the website.
//!
//! The website's workshop has the same rules in TypeScript: a pedal goes from
//! one to the other and back, so both must read and write it the same way.

pub mod library;
mod made;
pub mod market;
pub mod online;
pub mod parts;
mod work;

pub use library::{Draft, Library};
pub use made::{Control, Face, Made, PAINTS, Paint, RAW, Stroke};
pub use market::{Item, Market, Refusal, Sending, Sent, State};
pub use online::{Account, Bench, OnBench, Seen, Workshop, key_in};
pub use work::{
    Bound, Curve, Error, KNOBS, LABEL, NAME, TRIM, TRIMS, Taper, Values, Work, number_at, printed,
    sources, written,
};

/// A text in French, then in English.
pub type Both = [&'static str; 2];
