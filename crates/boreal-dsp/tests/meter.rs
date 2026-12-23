use boreal_dsp::meter::{PeakMeter, RmsMeter};
use boreal_dsp::testkit::*;

#[global_allocator]
static A: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

const RATES: [f32; 4] = [44_100.0, 48_000.0, 96_000.0, 192_000.0];

fn db(rms: f32) -> f32 {
    20.0 * rms.log10()
}

fn meter(sr: f32) -> RmsMeter {
    let mut m = RmsMeter::new();
    m.prepare(sr);
    m
}

#[test]
fn meter_sine_reads_rms() {
    for sr in RATES {
        for hz in [100.0, 1000.0] {
            let x = sine(sr, hz, 0.0, 2.0);
            let mut m = meter(sr);
            for c in x.chunks(64) {
                m.push(c);
            }
            let r = db(m.rms());
            assert!((r + 3.01).abs() <= 0.1, "sr {sr}, {hz} Hz: {r} dB");
        }
    }
}

/// The one-pole average of the squared signal reaches 1 - 1/e (63 %) of its
/// final value one time constant (300 ms) after a step.
#[test]
fn meter_time_constant() {
    for sr in RATES {
        let x = sine(sr, 1000.0, -6.0, 0.3);
        let mut m = meter(sr);
        m.push(&silence((0.5 * sr) as usize));
        assert_eq!(m.rms(), 0.0, "sr {sr}");
        m.push(&x);
        let final_ms = 0.5 * 10f32.powf(-6.0 / 10.0);
        let ratio = m.rms() * m.rms() / final_ms;
        assert!((ratio - 0.632).abs() <= 0.03, "sr {sr}: {ratio}");
    }
}

#[test]
fn meter_block_invariance() {
    for sr in RATES {
        let x = noise(5, -12.0, (1.5 * sr) as usize);
        let reading = |block: usize| {
            let mut m = meter(sr);
            for c in x.chunks(block) {
                m.push(c);
            }
            m.push(&[]);
            m.rms()
        };
        let a = reading(1);
        assert!(a > 0.0);
        for block in [17, 64, 4096, x.len()] {
            let b = reading(block);
            assert!(
                (a - b).abs() <= 1e-6 * a,
                "sr {sr}, blocks of {block}: {a} vs {b}"
            );
        }
    }
}

#[test]
fn meter_no_alloc() {
    let sr = 48_000.0;
    let x = sine(sr, 220.0, -12.0, 1.0);
    let mut m = meter(sr);
    let mut r = 0.0;
    run_no_alloc(|| {
        for c in x.chunks(256) {
            m.push(c);
        }
        r = m.rms();
        m.reset();
    });
    assert!(r > 0.0);
    assert_eq!(m.rms(), 0.0);
}

#[test]
fn meter_reset_prepare_and_bad_input() {
    let mut m = RmsMeter::new();
    assert_eq!(m.rms(), 0.0);
    m.prepare(96_000.0);
    m.push(&[1.0; 4800]);
    assert!(m.rms() > 0.0);
    m.reset();
    assert_eq!(m.rms(), 0.0);
    // Non-finite samples count as silence rather than poisoning the meter.
    m.push(&[f32::NAN, f32::INFINITY, f32::NEG_INFINITY]);
    assert_eq!(m.rms(), 0.0);
    m.push(&[0.5; 9600]);
    let before = m.rms();
    m.push(&[f32::NAN]);
    assert!(m.rms().is_finite() && m.rms() <= before);
    // A long silence decays to exactly zero, never to a denormal.
    m.push(&silence(96_000 * 60));
    assert_eq!(m.rms(), 0.0);
    // `prepare` clears the state too.
    m.push(&[1.0; 4800]);
    m.prepare(44_100.0);
    assert_eq!(m.rms(), 0.0);
}

/// The peak meter jumps to a louder sample and falls 20 dB in a second, the
/// same whatever the rate and the blocks.
#[test]
fn peak_meter_jumps_and_falls() {
    for sr in RATES {
        for block in [1, 64, 4096] {
            let mut m = PeakMeter::new(sr);
            assert_eq!(m.peak(), 0.0);
            m.push(&[0.1, -0.5, 0.2]);
            assert!((db(m.peak()) + 6.02).abs() < 0.01, "sr {sr}");
            for c in silence((0.5 * sr) as usize).chunks(block) {
                m.push(c);
            }
            let fallen = db(m.peak());
            assert!(
                (fallen + 16.02).abs() < 0.1,
                "sr {sr}, blocks of {block}: {fallen} dB"
            );
        }
    }
}

#[test]
fn peak_meter_bad_input_and_silence() {
    let mut m = PeakMeter::new(48_000.0);
    // Not a number, or infinite: silence. Over full scale: full scale, so
    // the meter comes down at once when the input does.
    m.push(&[f32::NAN, f32::INFINITY, f32::NEG_INFINITY]);
    assert_eq!(m.peak(), 0.0);
    m.push(&[8.0]);
    assert_eq!(m.peak(), 1.0);
    // A long silence ends at exactly zero, never at a denormal.
    let quiet = silence(48_000 * 10);
    run_no_alloc(|| m.push(&quiet));
    assert_eq!(m.peak(), 0.0);
    m.push(&[0.5]);
    m.reset();
    assert_eq!(m.peak(), 0.0);
}
