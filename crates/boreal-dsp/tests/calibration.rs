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

/// Pushes `x` into a fresh meter at 48 kHz in blocks of 512 and returns it.
fn measured(x: &[f32]) -> CalibrationMeter {
    let mut m = CalibrationMeter::new(48_000.0);
    for c in x.chunks(512) {
        m.push(c);
    }
    m
}

#[test]
fn calibration_silence_gives_none() {
    let sr = 48_000.0;
    let m = measured(&sine(sr, 110.0, -61.0, 5.0));
    assert!(m.done());
    assert_eq!(m.suggest(), None);
    let m = measured(&sine(sr, 110.0, -59.0, 5.0));
    assert!(m.done());
    // Above the silence floor; brought into the accepted range.
    assert_eq!(m.suggest(), Some(CAL_RANGE_DBFS.0));
}

#[test]
fn calibration_rounds_half_db() {
    let sr = 48_000.0;
    for (peak, expect) in [
        (-13.3, -13.5),
        (-13.2, -13.0),
        (-13.26, -13.5),
        (-6.1, -6.0),
    ] {
        let m = measured(&sine(sr, 110.0, peak, 5.0));
        assert_eq!(m.suggest(), Some(expect), "peak {peak} dBFS");
    }
}

/// One 4096-sample block straddles the end of the 5 s measure: its samples
/// after 5 s are not counted (here they are full scale, louder than anything
/// measured; the isolated -6 dBFS click is the loudest window, dropped).
#[test]
fn calibration_block_straddles_end() {
    for sr in [44_100.0, 48_000.0, 96_000.0, 192_000.0] {
        let total = (5.0 * sr) as usize;
        let mut x = sine(sr, 110.0, -20.0, 5.0);
        x.truncate(total);
        x[total / 2] = 0.5; // -6 dBFS click
        x.extend(std::iter::repeat_n(1.0f32, 4096));
        let mut m = CalibrationMeter::new(sr);
        let head = total - 2048;
        for c in x[..head].chunks(4096) {
            m.push(c);
        }
        assert!(!m.done(), "sr {sr}");
        assert!(m.progress() < 1.0, "sr {sr}");
        m.push(&x[head..head + 4096]);
        assert!(m.done(), "sr {sr}");
        assert_eq!(m.progress(), 1.0, "sr {sr}");
        assert_eq!(m.suggest(), Some(-20.0), "sr {sr}");
    }
}

#[test]
fn calibration_progress_counts_time() {
    let sr = 48_000.0;
    let mut m = CalibrationMeter::new(sr);
    assert_eq!(m.progress(), 0.0);
    m.push(&silence(48_000));
    assert!((m.progress() - 0.2).abs() < 1e-6, "{}", m.progress());
    m.push(&silence(5 * 48_000));
    assert_eq!(m.progress(), 1.0);
}

#[test]
fn calibration_reset_restarts() {
    let sr = 48_000.0;
    let loud = sine(sr, 110.0, -10.0, 5.0);
    let soft = sine(sr, 110.0, -25.0, 5.0);
    let mut m = measured(&loud);
    assert_eq!(m.suggest(), Some(-10.0));
    run_no_alloc(|| m.reset());
    assert_eq!(m.progress(), 0.0);
    assert!(!m.done());
    assert_eq!(m.suggest(), None);
    // A complete new measure, which the old one does not influence.
    let half = soft.len() / 2;
    run_no_alloc(|| {
        for c in soft[..half].chunks(512) {
            m.push(c);
        }
    });
    assert!(!m.done());
    assert!((m.progress() - 0.5).abs() < 1e-3, "{}", m.progress());
    for c in soft[half..].chunks(512) {
        m.push(c);
    }
    assert!(m.done());
    assert_eq!(m.suggest(), Some(-25.0));
    // Reset mid-measure restarts from zero too.
    m.reset();
    m.push(&loud[..half]);
    m.reset();
    assert_eq!(m.progress(), 0.0);
    for c in soft.chunks(512) {
        m.push(c);
    }
    assert_eq!(m.suggest(), Some(-25.0));
}
