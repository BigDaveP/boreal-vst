//! FORGE must keep its sound (three-amps spec, §7.1): its renders are compared
//! with samples kept in `fixtures/forge_fingerprint.bin`.
//!
//! `BOREAL_BLESS=1` rewrites that file: only for a change of sound the author
//! asked for. The printed sum covers every sample; equal sums before and after
//! a change mean bit-identical renders on the same machine.

use boreal_dsp::Mono;
use boreal_dsp::amp::{Forge, ForgeSettings};
use boreal_dsp::testkit::*;

/// Samples kept per render, evenly spaced.
const KEPT: usize = 64;
/// -120 dBFS.
const TOLERANCE: f32 = 1e-6;

#[test]
fn forge_sounds_the_same() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/forge_fingerprint.bin"
    );
    let mut kept: Vec<(String, f32)> = Vec::new();
    let mut sum = 0xcbf2_9ce4_8422_2325u64;
    for sr in [44_100.0f32, 48_000.0, 96_000.0] {
        let x = pluck(sr, 82.4, -12.0, 12.0, 0.5);
        for channel in 1..=3u8 {
            for gain in [2.0, 5.0, 7.0, 10.0] {
                for geq_on in [false, true] {
                    let mut s = ForgeSettings {
                        channel,
                        geq_on,
                        ..ForgeSettings::default()
                    };
                    let c = &mut s.ch[channel as usize - 1];
                    c.gain = gain;
                    // Not the default, which may change without the sound changing.
                    c.master = 5.0;
                    let mut f = Forge::new();
                    f.set(&s);
                    f.prepare(sr, 64);
                    let y = process_in_blocks(&mut f, &x, 64);
                    for b in y.iter().flat_map(|v| v.to_le_bytes()) {
                        sum = (sum ^ u64::from(b)).wrapping_mul(0x100_0000_01b3);
                    }
                    for k in 0..KEPT {
                        let i = (k + 1) * (y.len() - 1) / KEPT;
                        let name =
                            format!("sr {sr} channel {channel} gain {gain} geq {geq_on} at {i}");
                        kept.push((name, y[i]));
                    }
                }
            }
        }
    }
    println!("sum of every sample: {sum:016x}");
    if std::env::var_os("BOREAL_BLESS").is_some() {
        let bytes: Vec<u8> = kept.iter().flat_map(|(_, v)| v.to_le_bytes()).collect();
        std::fs::write(path, bytes).unwrap();
        return;
    }
    let bytes = std::fs::read(path).unwrap();
    assert_eq!(bytes.len(), 4 * kept.len());
    for ((name, v), b) in kept.iter().zip(bytes.chunks_exact(4)) {
        let want = f32::from_le_bytes(b.try_into().unwrap());
        assert!((v - want).abs() <= TOLERANCE, "{name}: {v}, was {want}");
    }
}
