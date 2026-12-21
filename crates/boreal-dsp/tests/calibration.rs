use boreal_dsp::calibration::*;
use boreal_dsp::testkit::*;
use boreal_dsp::util::*;

#[global_allocator]
static A: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

#[test]
fn gain_maps_card_level_to_reference() {
    assert!((calibration_gain(-12.0) - 1.0).abs() < 1e-6);
    assert!((calibration_gain(-24.0) - db_to_gain(12.0)).abs() < 1e-5);
    assert_eq!(calibration_gain(-80.0), calibration_gain(-40.0));
    assert_eq!(calibration_gain(10.0), calibration_gain(0.0));
}

#[test]
fn meter_suggests_strum_peak() {
    for sr in [44_100.0, 48_000.0, 96_000.0, 192_000.0] {
        let mut x = sine(sr, 110.0, -18.0, 5.0);
        let mid = x.len() / 2;
        x[mid] = 1.0; // isolated click at 0 dBFS
        let mut m = CalibrationMeter::new(sr);
        let early = (sr * 4.9) as usize;
        for c in x[..early].chunks(77) {
            m.push(c);
        }
        assert!(!m.done(), "sr {sr}");
        assert_eq!(m.suggest(), None);
        for c in x[early..].chunks(77) {
            m.push(c);
        }
        assert!(m.done(), "sr {sr}");
        assert_eq!(m.suggest(), Some(-18.0), "sr {sr}");
        // Samples after 5 s are ignored.
        m.push(&vec![1.0; sr as usize]);
        assert_eq!(m.suggest(), Some(-18.0));
    }
}

#[test]
fn meter_silence_gives_none() {
    let sr = 48_000.0;
    let mut m = CalibrationMeter::new(sr);
    m.push(&silence(5 * 48_000));
    assert!(m.done());
    assert_eq!(m.suggest(), None);
}

#[test]
fn meter_clamps_and_push_does_not_allocate() {
    let sr = 48_000.0;
    let x = sine(sr, 110.0, -3.0, 5.0);
    let mut m = CalibrationMeter::new(sr);
    run_no_alloc(|| {
        for c in x.chunks(64) {
            m.push(c);
        }
    });
    assert_eq!(m.suggest(), Some(-3.0));
    let mut m = CalibrationMeter::new(sr);
    m.push(&sine(sr, 110.0, -50.0, 5.0));
    assert_eq!(m.suggest(), Some(-40.0));
}
