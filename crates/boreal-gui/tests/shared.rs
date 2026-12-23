//! The audio thread's side of the shared state: calibration and telemetry.

use boreal_dsp::calibration::CalibrationMeter;
use boreal_dsp::testkit::{run_no_alloc, silence, sine};
use boreal_dsp::tuner::Reading;
use boreal_gui::shared::{CAL_DONE, CAL_IDLE, CAL_MEASURING, Shared};
use std::sync::atomic::Ordering;

#[global_allocator]
static A: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

const SR: f32 = 48_000.0;
const BLOCK: usize = 64;

fn state(s: &Shared) -> u8 {
    s.cal_state.load(Ordering::Acquire)
}

/// Feeds `x` in host-sized blocks, as `process` does.
fn feed(s: &Shared, meter: &mut CalibrationMeter, x: &[f32]) {
    for block in x.chunks(BLOCK) {
        s.start_calibration(meter);
        s.run_calibration(meter, block);
    }
}

#[test]
fn calibration_measures_on_request() {
    let shared = Shared::default();
    let mut meter = CalibrationMeter::new(SR);
    let x = sine(SR, 110.0, -18.0, 6.0);

    // Nothing happens until the interface asks.
    feed(&shared, &mut meter, &x[..BLOCK * 10]);
    assert_eq!(state(&shared), CAL_IDLE);
    assert_eq!(shared.cal_progress.load(), 0.0);

    shared.cal_request.store(true, Ordering::Relaxed);
    let half = (SR * 2.5) as usize;
    run_no_alloc(|| feed(&shared, &mut meter, &x[..half]));
    assert!(
        !shared.cal_request.load(Ordering::Relaxed),
        "request consumed"
    );
    assert_eq!(state(&shared), CAL_MEASURING);
    assert!((shared.cal_progress.load() - 0.5).abs() < 0.01);
    assert!(shared.cal_suggest.load().is_nan());

    run_no_alloc(|| feed(&shared, &mut meter, &x[half..]));
    assert_eq!(state(&shared), CAL_DONE);
    assert_eq!(shared.cal_progress.load(), 1.0);
    assert_eq!(shared.cal_suggest.load(), -18.0);

    // Done stays done (until the interface dismisses it) and the calibration
    // level itself is the interface's to change.
    feed(&shared, &mut meter, &x[..BLOCK * 10]);
    assert_eq!(state(&shared), CAL_DONE);
    assert_eq!(shared.cal_dbfs.load(), -12.0);
}

#[test]
fn calibration_restarts_and_reports_no_signal() {
    let shared = Shared::default();
    let mut meter = CalibrationMeter::new(SR);
    let loud = sine(SR, 110.0, -6.0, 2.0);
    let quiet = silence((SR * 5.0) as usize);

    // A loud start, then a new request: the measure starts over, and five
    // seconds of silence give no suggestion.
    shared.cal_request.store(true, Ordering::Relaxed);
    feed(&shared, &mut meter, &loud);
    assert!(shared.cal_progress.load() > 0.3);
    shared.cal_request.store(true, Ordering::Relaxed);
    run_no_alloc(|| feed(&shared, &mut meter, &quiet[..BLOCK]));
    assert_eq!(state(&shared), CAL_MEASURING);
    assert!(shared.cal_progress.load() < 0.01, "restarted");
    run_no_alloc(|| feed(&shared, &mut meter, &quiet[BLOCK..]));
    assert_eq!(state(&shared), CAL_DONE);
    assert!(shared.cal_suggest.load().is_nan());

    // Asking again after a result measures again.
    shared.cal_state.store(CAL_IDLE, Ordering::Relaxed);
    shared.cal_request.store(true, Ordering::Relaxed);
    feed(&shared, &mut meter, &loud[..BLOCK]);
    assert_eq!(state(&shared), CAL_MEASURING);
}

#[test]
fn telemetry_is_published() {
    let shared = Shared::default();
    let reading = Reading {
        freq_hz: 82.4,
        clarity: 0.97,
    };
    run_no_alloc(|| shared.publish(64, (0.25, 0.5), 0.4, Some(reading)));
    assert_eq!(shared.in_rms.load(), 0.25);
    assert_eq!(shared.out_rms.load(), 0.5);
    assert_eq!(shared.in_peak.load(), 0.4);
    assert_eq!(shared.tuner_hz.load(), 82.4);

    shared.publish_host(48_000.0, 128, 0);
    shared.publish(96, (0.0, 0.0), 0.0, None);
    assert_eq!(shared.blocks(), (2, 0.002));
    assert_eq!(shared.tuner_hz.load(), 0.0);
    for bad in [f32::NAN, f32::INFINITY, 0.0, -10.0] {
        shared.publish(
            64,
            (0.0, 0.0),
            0.0,
            Some(Reading {
                freq_hz: bad,
                clarity: 1.0,
            }),
        );
        assert_eq!(shared.tuner_hz.load(), 0.0, "{bad}");
    }
}

/// What the host set, for the settings panel's last line: nothing until
/// the plugin is prepared.
#[test]
fn host_values_are_published() {
    let shared = Shared::default();
    assert_eq!(shared.host(), None);
    shared.publish_host(48_000.0, 64, 19);
    let host = shared.host().unwrap();
    assert_eq!(
        (host.sample_rate, host.max_block, host.latency_samples),
        (48_000.0, 64, 19)
    );
}
