//! The pedals and their order around the amp, as the audio thread reads them.
//!
//! The whole order fits in 64 bits, so another thread hands it over in one
//! atomic store. What a project saves is richer (`boreal_gui::board`): this
//! is the part of it that makes sound. The tuner is not here: it always
//! listens to the guitar, whatever the board.

use crate::guest::GUESTS;

/// A pedal the chain can run. The values are internal: nothing saves them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum Pedal {
    Clamp,
    Ember,
    Chorus,
    Phaser,
    Flanger,
    /// The pedal in this seat ([`crate::guest`]), from 0.
    Guest(u8),
}

impl Pedal {
    /// The chain's own.
    pub const OWN: [Pedal; 5] = [
        Pedal::Clamp,
        Pedal::Ember,
        Pedal::Chorus,
        Pedal::Phaser,
        Pedal::Flanger,
    ];

    /// 1 to 13; 0 for a seat that does not exist.
    fn code(self) -> u64 {
        match self {
            Pedal::Clamp => 1,
            Pedal::Ember => 2,
            Pedal::Chorus => 3,
            Pedal::Phaser => 4,
            Pedal::Flanger => 5,
            Pedal::Guest(k) if usize::from(k) < GUESTS => 6 + u64::from(k),
            Pedal::Guest(_) => 0,
        }
    }

    fn from_code(code: u64) -> Option<Self> {
        match code {
            1..=5 => Some(Self::OWN[code as usize - 1]),
            6.. if code < 6 + GUESTS as u64 => Some(Pedal::Guest(code as u8 - 6)),
            _ => None,
        }
    }
}

const BITS: u32 = 4;
const MASK: u64 = (1 << BITS) - 1;
/// Marks the amp in the sequence.
const AMP: u64 = MASK;

/// Up to one of each [`Pedal`], in the order of the signal, before the amp and
/// after the cabinet.
#[derive(Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(from = "Parts", into = "Parts"))]
pub struct BoardOrder(u64);

impl BoardOrder {
    /// A pedal named twice keeps its first place.
    pub fn new(before: &[Pedal], after: &[Pedal]) -> Self {
        let mut bits = 0;
        let mut at = 0;
        let mut seen = 0u32;
        let mut push = |code: u64| {
            bits |= code << at;
            at += BITS;
        };
        for (k, part) in [before, after].into_iter().enumerate() {
            if k == 1 {
                push(AMP);
            }
            for &p in part {
                let code = p.code();
                if code != 0 && seen & (1 << code) == 0 {
                    seen |= 1 << code;
                    push(code);
                }
            }
        }
        Self(bits)
    }

    pub fn to_bits(self) -> u64 {
        self.0
    }

    /// The order `to_bits` gave. Any other number gives some valid order.
    pub fn from_bits(bits: u64) -> Self {
        let read = |part: Part| {
            let mut out = [Pedal::Clamp; 16];
            let mut n = 0;
            for p in part {
                out[n] = p;
                n += 1;
            }
            (out, n)
        };
        let order = Self(bits);
        let ((b, nb), (a, na)) = (read(order.before()), read(order.after()));
        Self::new(&b[..nb], &a[..na])
    }

    /// From the guitar to the amp's input.
    pub fn before(self) -> Part {
        Part(self.0)
    }

    /// From the cabinet to the output volume.
    pub fn after(self) -> Part {
        let mut rest = self.0;
        while rest != 0 {
            let code = rest & MASK;
            rest >>= BITS;
            if code == AMP {
                break;
            }
        }
        Part(rest)
    }

    pub fn holds(self, pedal: Pedal) -> bool {
        self.before().chain(self.after()).any(|p| p == pedal)
    }
}

impl Default for BoardOrder {
    /// CLAMP, EMBER, the amp.
    fn default() -> Self {
        Self::new(&[Pedal::Clamp, Pedal::Ember], &[])
    }
}

impl std::fmt::Debug for BoardOrder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list()
            .entries(self.before())
            .entry(&format_args!("amp"))
            .entries(self.after())
            .finish()
    }
}

/// The pedals of one part, in order.
#[derive(Clone, Copy, Debug)]
pub struct Part(u64);

impl Iterator for Part {
    type Item = Pedal;

    fn next(&mut self) -> Option<Pedal> {
        let pedal = Pedal::from_code(self.0 & MASK)?;
        self.0 >>= BITS;
        Some(pedal)
    }
}

/// The order in a settings file.
#[cfg(feature = "serde")]
#[derive(serde::Serialize, serde::Deserialize)]
struct Parts {
    #[serde(default)]
    before: Vec<Pedal>,
    #[serde(default)]
    after: Vec<Pedal>,
}

#[cfg(feature = "serde")]
impl From<Parts> for BoardOrder {
    fn from(p: Parts) -> Self {
        Self::new(&p.before, &p.after)
    }
}

#[cfg(feature = "serde")]
impl From<BoardOrder> for Parts {
    fn from(o: BoardOrder) -> Self {
        Self {
            before: o.before().collect(),
            after: o.after().collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Pedal::*;

    fn parts(o: BoardOrder) -> (Vec<Pedal>, Vec<Pedal>) {
        (o.before().collect(), o.after().collect())
    }

    fn all() -> Vec<Pedal> {
        let guests = (0..GUESTS as u8).map(Guest);
        Pedal::OWN.into_iter().chain(guests).collect()
    }

    #[test]
    fn order_round_trips() {
        for (before, after) in [
            (vec![], vec![]),
            (vec![Clamp, Ember], vec![]),
            (vec![], vec![Chorus]),
            (vec![Ember, Phaser, Clamp], vec![Flanger, Chorus]),
            (all(), vec![]),
            (vec![], all()),
        ] {
            let o = BoardOrder::new(&before, &after);
            assert_eq!(parts(o), (before, after));
            assert_eq!(BoardOrder::from_bits(o.to_bits()), o);
        }
    }

    #[test]
    fn a_pedal_is_there_once() {
        let o = BoardOrder::new(&[Ember, Ember, Clamp], &[Clamp, Chorus]);
        assert_eq!(parts(o), (vec![Ember, Clamp], vec![Chorus]));
        assert!(o.holds(Chorus) && !o.holds(Flanger));
        let o = BoardOrder::new(&[Guest(7), Guest(200), Guest(0)], &[Guest(7)]);
        assert_eq!(parts(o), (vec![Guest(7), Guest(0)], vec![]));
    }

    #[test]
    fn any_bits_are_an_order() {
        let mut bits = 1u64;
        for _ in 0..20_000 {
            bits = bits.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            let (b, a) = parts(BoardOrder::from_bits(bits));
            assert!(b.len() + a.len() <= all().len());
        }
    }
}
