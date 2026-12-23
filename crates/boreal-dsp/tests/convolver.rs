use boreal_dsp::cab::{Convolver, Ir, IrError};
use boreal_dsp::testkit::*;

#[global_allocator]
static A: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

const RATES: [f32; 4] = [44_100.0, 48_000.0, 96_000.0, 192_000.0];

/// Random IR scaled to unit energy, the level `Ir::prepared` gives at 48 kHz.
fn random_ir(seed: u64, n: usize) -> Vec<f32> {
    let mut h = noise(seed, 0.0, n);
    let e: f64 = h.iter().map(|&v| (v as f64) * (v as f64)).sum();
    let g = (1.0 / e.sqrt()) as f32;
    h.iter_mut().for_each(|v| *v *= g);
    h
}

/// Decaying noise, a rough stand-in for a cabinet IR (test data only).
fn decaying_ir(seed: u64, sr: f32, secs: f32) -> Vec<f32> {
    let n = (sr * secs).round() as usize;
    let mut h = noise(seed, 0.0, n);
    let tau = 0.010 * sr; // 10 ms decay
    for (i, v) in h.iter_mut().enumerate() {
        *v *= (-(i as f32) / tau).exp();
    }
    h
}

fn direct_f64(ir: &[f32], x: &[f32]) -> Vec<f64> {
    (0..x.len())
        .map(|n| {
            let mut acc = 0.0f64;
            for (m, &h) in ir.iter().enumerate().take(n + 1) {
                acc += h as f64 * x[n - m] as f64;
            }
            acc
        })
        .collect()
}

fn run(conv: &mut Convolver, input: &[f32], block: usize) -> Vec<f32> {
    let mut out = input.to_vec();
    for chunk in out.chunks_mut(block.max(1)) {
        conv.process(chunk);
    }
    out
}

fn max_err(a: &[f32], b: &[f64]) -> f64 {
    a.iter()
        .zip(b)
        .map(|(&x, &y)| (x as f64 - y).abs())
        .fold(0.0, f64::max)
}

/// |H(f)| in dB of the IR `h` sampled at `sr`.
fn response_db(h: &[f32], sr: f32, hz: f32) -> f64 {
    let om = 2.0 * std::f64::consts::PI * hz as f64 / sr as f64;
    let (mut re, mut im) = (0.0f64, 0.0f64);
    for (n, &v) in h.iter().enumerate() {
        let (s, c) = (om * n as f64).sin_cos();
        re += v as f64 * c;
        im -= v as f64 * s;
    }
    10.0 * (re * re + im * im).log10()
}

#[test]
fn conv_matches_direct() {
    let ir = random_ir(7, 3000);
    let x = noise(11, 0.0, 20_000);
    let reference = direct_f64(&ir, &x);
    for block in [1, 16, 64, 100, 2048] {
        let mut conv = Convolver::new(&ir, 2048);
        let y = run(&mut conv, &x, block);
        let err = max_err(&y, &reference);
        assert!(err < 1e-5, "block {block}: max error {err:e}");
    }
}

#[test]
fn conv_matches_direct_odd_lengths() {
    // IRs shorter than the head, exactly one head, one partition and a bit.
    let x = noise(3, 0.0, 5000);
    for n in [0, 1, 17, 64, 65, 128, 129, 1000] {
        let ir = noise(n as u64 + 1, -6.0, n);
        let reference = direct_f64(&ir, &x);
        for block in [1, 37, 512] {
            let mut conv = Convolver::new(&ir, 512);
            let y = run(&mut conv, &x, block);
            let err = max_err(&y, &reference);
            assert!(err < 1e-5, "ir {n}, block {block}: max error {err:e}");
        }
    }
}

#[test]
fn conv_zero_latency() {
    let ir = random_ir(5, 3000);
    let mut conv = Convolver::new(&ir, 64);
    let mut buf = impulse(4096);
    conv.process(&mut buf);
    assert_eq!(buf[0], ir[0]);
    // The whole impulse response comes out, on time.
    for (i, (&y, &h)) in buf.iter().zip(&ir).enumerate() {
        assert!((y - h).abs() < 1e-6, "sample {i}: {y} vs {h}");
    }
    assert!(buf[3000..].iter().all(|v| v.abs() < 1e-6));
}

#[test]
fn conv_block_invariance() {
    let ir = random_ir(9, 5000);
    let x = noise(13, 0.0, 30_000);
    let mut a = Convolver::new(&ir, 2048);
    let mut b = Convolver::new(&ir, 2048);
    let ya = run(&mut a, &x, 16);
    let yb = run(&mut b, &x, 2048);
    for (i, (p, q)) in ya.iter().zip(&yb).enumerate() {
        assert!((p - q).abs() <= 1e-6, "sample {i}: {p} vs {q}");
    }
}

#[test]
fn conv_reset_restarts() {
    let ir = random_ir(21, 2000);
    let x = noise(22, 0.0, 6000);
    let mut conv = Convolver::new(&ir, 256);
    let first = run(&mut conv, &x, 256);
    conv.reset();
    let second = run(&mut conv, &x, 256);
    assert_eq!(first, second);
}

#[test]
fn conv_clean() {
    for sr in RATES {
        let ir = Ir {
            samples: decaying_ir(31, 48_000.0, 0.25),
            sample_rate: 48_000.0,
        }
        .prepared(sr);
        let n = sr as usize; // 1 s
        let signals = [
            noise(41, 0.0, n),
            silence(n),
            impulse(n),
            sine(sr, 1000.0, 0.0, 1.0),
        ];
        for x in signals {
            let mut conv = Convolver::new(&ir, 512);
            let y = run(&mut conv, &x, 512);
            assert_clean(&y);
        }
    }
}

#[test]
fn conv_no_alloc() {
    let ir = random_ir(17, 32_000); // ~170 ms at 192 kHz
    let max_block = 256;
    let mut conv = Convolver::new(&ir, max_block);
    let mut small = noise(1, 0.0, 17);
    let mut full = noise(2, 0.0, max_block);
    let mut empty: Vec<f32> = Vec::new();
    let mut oversized = noise(3, 0.0, 3 * max_block + 5);
    run_no_alloc(|| {
        conv.process(&mut small);
        conv.process(&mut full);
        conv.process(&mut empty);
        conv.process(&mut oversized);
        conv.reset();
        conv.process(&mut full);
    });
}

#[test]
fn conv_oversized_blocks_match() {
    // Blocks longer than max_block give the same output as small blocks.
    let ir = random_ir(19, 3000);
    let x = noise(23, 0.0, 10_000);
    let mut a = Convolver::new(&ir, 64);
    let mut b = Convolver::new(&ir, 64);
    let ya = run(&mut a, &x, 64);
    let yb = run(&mut b, &x, 4096);
    for (i, (p, q)) in ya.iter().zip(&yb).enumerate() {
        assert!((p - q).abs() <= 1e-6, "sample {i}: {p} vs {q}");
    }
}

fn wav_bytes(
    spec: hound::WavSpec,
    write: impl FnOnce(&mut hound::WavWriter<&mut std::io::Cursor<Vec<u8>>>),
) -> Vec<u8> {
    let mut cursor = std::io::Cursor::new(Vec::new());
    {
        let mut w = hound::WavWriter::new(&mut cursor, spec).expect("writer");
        write(&mut w);
        w.finalize().expect("finalize");
    }
    cursor.into_inner()
}

#[test]
fn ir_reads_formats() {
    let left = decaying_ir(51, 48_000.0, 0.05);
    let right = noise(52, -6.0, left.len());

    // 24-bit integer, mono.
    let spec24 = hound::WavSpec {
        channels: 1,
        sample_rate: 44_100,
        bits_per_sample: 24,
        sample_format: hound::SampleFormat::Int,
    };
    let scale = (1 << 23) as f32;
    let bytes = wav_bytes(spec24, |w| {
        for &v in &left {
            let q = (v * scale).round().clamp(-scale, scale - 1.0) as i32;
            w.write_sample(q).unwrap();
        }
    });
    let ir = Ir::from_wav_bytes(&bytes).expect("24-bit wav");
    assert_eq!(ir.sample_rate, 44_100.0);
    assert_eq!(ir.samples.len(), left.len());
    for (i, (&a, &b)) in ir.samples.iter().zip(&left).enumerate() {
        assert!((a - b).abs() < 1e-6, "24-bit sample {i}: {a} vs {b}");
    }

    // 32-bit float, stereo: channel 0 is read.
    let spec_f = hound::WavSpec {
        channels: 2,
        sample_rate: 96_000,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let bytes = wav_bytes(spec_f, |w| {
        for (&l, &r) in left.iter().zip(&right) {
            w.write_sample(l).unwrap();
            w.write_sample(r).unwrap();
        }
    });
    let ir = Ir::from_wav_bytes(&bytes).expect("float wav");
    assert_eq!(ir.sample_rate, 96_000.0);
    assert_eq!(ir.samples.len(), left.len());
    for (i, (&a, &b)) in ir.samples.iter().zip(&left).enumerate() {
        assert!((a - b).abs() < 1e-6, "float sample {i}: {a} vs {b}");
    }

    // 16-bit integer: scaled to +-1.
    let spec16 = hound::WavSpec {
        channels: 1,
        sample_rate: 48_000,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let bytes = wav_bytes(spec16, |w| {
        w.write_sample(i16::MIN).unwrap();
        w.write_sample(16_384i16).unwrap();
    });
    let ir = Ir::from_wav_bytes(&bytes).expect("16-bit wav");
    assert_eq!(ir.samples, vec![-1.0, 0.5]);

    // Arbitrary bytes are not a WAV.
    let junk: Vec<u8> = (0..1000u32).map(|i| (i * 37 % 251) as u8).collect();
    assert_eq!(Ir::from_wav_bytes(&junk).unwrap_err(), IrError::NotWav);
    assert_eq!(Ir::from_wav_bytes(&[]).unwrap_err(), IrError::NotWav);
}

#[test]
fn ir_rejects_empty_and_too_long() {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 8_000,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let empty = wav_bytes(spec, |_| {});
    assert_eq!(Ir::from_wav_bytes(&empty).unwrap_err(), IrError::Empty);
    let silent = wav_bytes(spec, |w| {
        for _ in 0..100 {
            w.write_sample(0i16).unwrap();
        }
    });
    assert_eq!(Ir::from_wav_bytes(&silent).unwrap_err(), IrError::Empty);
    let long = wav_bytes(spec, |w| {
        for _ in 0..(10 * 8_000 + 1) {
            w.write_sample(1000i16).unwrap();
        }
    });
    assert_eq!(Ir::from_wav_bytes(&long).unwrap_err(), IrError::TooLong);
    let ten_secs = wav_bytes(spec, |w| {
        for _ in 0..(10 * 8_000) {
            w.write_sample(1000i16).unwrap();
        }
    });
    assert!(Ir::from_wav_bytes(&ten_secs).is_ok());
    // Errors print a message and are std errors.
    let e: Box<dyn std::error::Error> = Box::new(IrError::TooLong);
    assert!(!e.to_string().is_empty());
}

#[test]
fn ir_prepared_resamples() {
    let samples = decaying_ir(61, 44_100.0, 0.1);
    let ir = Ir {
        samples: samples.clone(),
        sample_rate: 44_100.0,
    };

    // Length before the cut.
    let up = ir.resampled(96_000.0);
    let ratio = up.len() as f64 / samples.len() as f64;
    assert!((ratio - 2.18).abs() <= 0.01, "length ratio {ratio}");
    // Resampling keeps the filter's response (not the waveform's level).
    let d = response_db(&up, 96_000.0, 1000.0) - response_db(&samples, 44_100.0, 1000.0);
    assert!(d.abs() <= 0.5, "resampled response at 1 kHz moved {d} dB");

    // The prepared IR sounds the same at both rates.
    let at_44 = ir.prepared(44_100.0);
    let at_96 = ir.prepared(96_000.0);
    let d = response_db(&at_96, 96_000.0, 1000.0) - response_db(&at_44, 44_100.0, 1000.0);
    assert!(d.abs() <= 0.5, "prepared response at 1 kHz moved {d} dB");
}

#[test]
fn ir_prepared_cuts_fades_and_normalises() {
    // 1 s IR at 48 kHz: cut to 170 ms, faded out, unit energy.
    let ir = Ir {
        samples: noise(71, 0.0, 48_000),
        sample_rate: 48_000.0,
    };
    let h = ir.prepared(48_000.0);
    assert_eq!(h.len(), (0.170f32 * 48_000.0).round() as usize);
    let e: f64 = h.iter().map(|&v| (v as f64) * (v as f64)).sum();
    assert!((e - 1.0).abs() < 1e-4, "energy {e}");
    assert_eq!(*h.last().unwrap(), 0.0);
    // Fade: the last 10 ms decay, the part before is untouched noise.
    let fade = (0.010f32 * 48_000.0).round() as usize;
    let tail = &h[h.len() - fade..];
    let tail_peak_late = tail[fade * 3 / 4..]
        .iter()
        .fold(0.0f32, |m, v| m.max(v.abs()));
    let body_peak = h[..h.len() - fade]
        .iter()
        .fold(0.0f32, |m, v| m.max(v.abs()));
    assert!(tail_peak_late < 0.2 * body_peak);

    // Short IRs are not cut.
    let short = Ir {
        samples: decaying_ir(72, 48_000.0, 0.05),
        sample_rate: 48_000.0,
    };
    assert_eq!(short.prepared(48_000.0).len(), short.samples.len());

    // Changing IR keeps the level: two IRs, different gains, same energy.
    let loud = Ir {
        samples: short.samples.iter().map(|v| v * 8.0).collect(),
        sample_rate: 48_000.0,
    };
    let e = |h: &[f32]| h.iter().map(|&v| (v as f64) * (v as f64)).sum::<f64>();
    assert!((e(&loud.prepared(48_000.0)) - e(&short.prepared(48_000.0))).abs() < 1e-5);
}

#[test]
fn conv_and_ir_are_send() {
    fn send<T: Send + 'static>() {}
    send::<Convolver>();
    send::<Ir>();
}
