//! Zero-latency partitioned convolution.
//!
//! The impulse response `h` is split into a head of `B = 64` taps and
//! uniform partitions of `B` taps for the rest:
//!
//! - the head is a direct-form FIR, run sample by sample, so the most recent
//!   input reaches the output at once (no latency);
//! - every partition `p >= 1` is convolved in the frequency domain by uniform
//!   partitioned overlap-save (FFT size `2B`): each time a frame of `B` input
//!   samples completes, its spectrum enters a frequency-domain delay line,
//!   and `sum_p H_p * X_{j-p}` is inverse-transformed into the tail output of
//!   the next `B` samples. Partition `p` only needs input frames that are at
//!   least `p >= 1` frames old, all complete when the next frame starts.
//!
//! Processing is driven by the internal frame position, not by the host's
//! blocks, so the output does not depend on how the input is sliced.
//!
//! Cost: per sample, a 64-tap dot product; once per 64 samples, one real FFT
//! and one inverse FFT of 128 points and `P * 65` complex multiply-adds
//! (`P` partitions: about 510 for a 170 ms IR at 192 kHz). That burst lands on
//! the sample that completes a frame, so with tiny host blocks (16 samples)
//! one block in four carries it. `process` never allocates.

use realfft::num_complex::Complex;
use realfft::{ComplexToReal, RealFftPlanner, RealToComplex};
use std::sync::Arc;

/// Head length and partition size.
pub const B: usize = 64;
/// FFT size of a partition.
const N: usize = 2 * B;
/// Spectrum bins of a real FFT of size `N`.
const BINS: usize = B + 1;

pub struct Convolver {
    /// Head taps, reversed: `head[i] = h[B - 1 - i]`.
    head: [f32; B],
    /// Previous input frame (`[..B]`) then the current one (`[B..]`).
    xbuf: [f32; N],
    /// Position of the next sample in the current frame, `0..B`.
    pos: usize,
    /// Tail output for the current frame.
    tail_out: [f32; B],
    /// Number of tail partitions (`ceil((len - B) / B)`, may be 0).
    parts: usize,
    /// Partition spectra, split real/imag, `parts * BINS` each, scaled by `1/N`.
    h_re: Vec<f32>,
    h_im: Vec<f32>,
    /// Frequency-domain delay line: the last `parts` input-window spectra.
    fdl_re: Vec<f32>,
    fdl_im: Vec<f32>,
    /// Slot of the newest spectrum in the delay line.
    fdl_head: usize,
    acc_re: [f32; BINS],
    acc_im: [f32; BINS],
    fft: Arc<dyn RealToComplex<f32>>,
    ifft: Arc<dyn ComplexToReal<f32>>,
    time: Vec<f32>,
    spec: Vec<Complex<f32>>,
    scratch_fwd: Vec<Complex<f32>>,
    scratch_inv: Vec<Complex<f32>>,
}

impl Convolver {
    /// Prepares the convolution with `ir` (off the audio thread: allocates).
    ///
    /// An empty `ir` gives silence. Subnormal coefficients are flushed to zero.
    ///
    /// `max_block` is accepted for symmetry with the other processors but is
    /// not a limit: nothing in [`process`](Self::process) is sized by the host
    /// block, so a call longer than `max_block` is processed like any other
    /// (sample by sample through the internal 64-sample frames), without
    /// allocating, and gives the same output as smaller blocks.
    pub fn new(ir: &[f32], max_block: usize) -> Self {
        let _ = max_block;
        let clean = |v: f32| if v.is_normal() { v } else { 0.0 };
        let mut head = [0.0f32; B];
        for (i, &v) in ir.iter().take(B).enumerate() {
            head[B - 1 - i] = clean(v);
        }

        let parts = ir.len().saturating_sub(B).div_ceil(B);
        let mut planner = RealFftPlanner::<f32>::new();
        let fft = planner.plan_fft_forward(N);
        let ifft = planner.plan_fft_inverse(N);
        let mut time = fft.make_input_vec();
        let mut spec = fft.make_output_vec();
        let mut scratch_fwd = fft.make_scratch_vec();
        let scratch_inv = ifft.make_scratch_vec();

        let mut h_re = vec![0.0f32; parts * BINS];
        let mut h_im = vec![0.0f32; parts * BINS];
        let scale = 1.0 / N as f32;
        for p in 0..parts {
            time.fill(0.0);
            let start = (p + 1) * B;
            let end = (start + B).min(ir.len());
            for (t, &v) in time.iter_mut().zip(&ir[start..end]) {
                *t = clean(v);
            }
            fft.process_with_scratch(&mut time, &mut spec, &mut scratch_fwd)
                .expect("partition FFT sizes");
            for (k, c) in spec.iter().enumerate() {
                h_re[p * BINS + k] = c.re * scale;
                h_im[p * BINS + k] = c.im * scale;
            }
        }

        Self {
            head,
            xbuf: [0.0; N],
            pos: 0,
            tail_out: [0.0; B],
            parts,
            h_re,
            h_im,
            fdl_re: vec![0.0; parts * BINS],
            fdl_im: vec![0.0; parts * BINS],
            fdl_head: 0,
            acc_re: [0.0; BINS],
            acc_im: [0.0; BINS],
            fft,
            ifft,
            time,
            spec,
            scratch_fwd,
            scratch_inv,
        }
    }

    /// Zeroes the input history and pending output (no allocation).
    pub fn reset(&mut self) {
        self.xbuf = [0.0; N];
        self.pos = 0;
        self.tail_out = [0.0; B];
        self.fdl_re.fill(0.0);
        self.fdl_im.fill(0.0);
        self.fdl_head = 0;
    }

    /// Convolves `buf` in place. Any length (including 0); never allocates.
    pub fn process(&mut self, buf: &mut [f32]) {
        let mut rest = buf;
        while !rest.is_empty() {
            let n = (B - self.pos).min(rest.len());
            let (seg, tail) = rest.split_at_mut(n);
            for y in seg.iter_mut() {
                self.xbuf[B + self.pos] = *y;
                let window = &self.xbuf[self.pos + 1..self.pos + 1 + B];
                *y = dot(&self.head, window) + self.tail_out[self.pos];
                self.pos += 1;
            }
            if self.pos == B {
                self.end_frame();
            }
            rest = tail;
        }
    }

    /// The current frame is complete: computes the tail of the next frame.
    fn end_frame(&mut self) {
        self.pos = 0;
        if self.parts == 0 {
            self.xbuf.copy_within(B.., 0);
            return;
        }

        // Spectrum of the window [previous frame, current frame].
        self.time.copy_from_slice(&self.xbuf);
        self.xbuf.copy_within(B.., 0);
        let r =
            self.fft
                .process_with_scratch(&mut self.time, &mut self.spec, &mut self.scratch_fwd);
        debug_assert!(r.is_ok());
        self.fdl_head = if self.fdl_head == 0 {
            self.parts - 1
        } else {
            self.fdl_head - 1
        };
        let slot = self.fdl_head * BINS;
        for (k, c) in self.spec.iter().enumerate() {
            self.fdl_re[slot + k] = c.re;
            self.fdl_im[slot + k] = c.im;
        }

        // Partition p (1-based) meets the spectrum p - 1 frames older than
        // the newest one: slots fdl_head, fdl_head + 1, ... (wrapping).
        self.acc_re = [0.0; BINS];
        self.acc_im = [0.0; BINS];
        let newer = (self.parts - self.fdl_head) * BINS;
        let (h_re_a, h_re_b) = self.h_re.split_at(newer);
        let (h_im_a, h_im_b) = self.h_im.split_at(newer);
        let (x_re_b, x_re_a) = self.fdl_re.split_at(slot);
        let (x_im_b, x_im_a) = self.fdl_im.split_at(slot);
        cmac(
            &mut self.acc_re,
            &mut self.acc_im,
            h_re_a,
            h_im_a,
            x_re_a,
            x_im_a,
        );
        cmac(
            &mut self.acc_re,
            &mut self.acc_im,
            h_re_b,
            h_im_b,
            x_re_b,
            x_im_b,
        );

        for (k, c) in self.spec.iter_mut().enumerate() {
            *c = Complex::new(self.acc_re[k], self.acc_im[k]);
        }
        // DC and Nyquist of a real signal's spectrum are real.
        self.spec[0].im = 0.0;
        self.spec[B].im = 0.0;
        let r =
            self.ifft
                .process_with_scratch(&mut self.spec, &mut self.time, &mut self.scratch_inv);
        debug_assert!(r.is_ok());
        // Overlap-save: the second half is the valid linear convolution.
        self.tail_out.copy_from_slice(&self.time[B..]);
    }
}

/// Dot product with eight independent accumulators (vectorisable).
#[inline]
fn dot(a: &[f32; B], b: &[f32]) -> f32 {
    let mut acc = [0.0f32; 8];
    for (x, y) in a.as_chunks::<8>().0.iter().zip(b.as_chunks::<8>().0) {
        for k in 0..8 {
            acc[k] += x[k] * y[k];
        }
    }
    acc.iter().sum()
}

/// `acc += sum over partitions of h * x` (complex, split layout), over
/// matching runs of whole `BINS`-long spectra.
#[inline]
fn cmac(
    acc_re: &mut [f32; BINS],
    acc_im: &mut [f32; BINS],
    h_re: &[f32],
    h_im: &[f32],
    x_re: &[f32],
    x_im: &[f32],
) {
    let it = h_re
        .as_chunks::<BINS>()
        .0
        .iter()
        .zip(h_im.as_chunks::<BINS>().0)
        .zip(
            x_re.as_chunks::<BINS>()
                .0
                .iter()
                .zip(x_im.as_chunks::<BINS>().0),
        );
    for ((hr, hi), (xr, xi)) in it {
        for k in 0..BINS {
            acc_re[k] += hr[k] * xr[k] - hi[k] * xi[k];
            acc_im[k] += hr[k] * xi[k] + hi[k] * xr[k];
        }
    }
}
