//! FFT, window and random numbers.

use std::collections::HashMap;
use std::f64::consts::TAU;
use std::sync::Arc;

use rustfft::FftPlanner;

use crate::{C, N};

pub struct Window {
    pub w: Vec<f64>,
    pub sum: f64,
    /// Equivalent noise bandwidth in FFT bins.
    pub enbw: f64,
}

impl Window {
    /// Four-term Blackman-Harris: side lobes 92 dB down.
    fn new(n: usize) -> Self {
        let w: Vec<f64> = (0..n)
            .map(|i| {
                let a = TAU * i as f64 / n as f64;
                0.35875 - 0.48829 * a.cos() + 0.14128 * (2.0 * a).cos() - 0.01168 * (3.0 * a).cos()
            })
            .collect();
        let sum: f64 = w.iter().sum();
        let sq: f64 = w.iter().map(|x| x * x).sum();
        Window { w, sum, enbw: n as f64 * sq / sum / sum }
    }
}

pub struct Dsp {
    planner: FftPlanner<f64>,
    windows: HashMap<usize, Arc<Window>>,
    pub rng: Rng,
    /// Seconds since the start; moves what changes slowly from frame to frame.
    pub time: f64,
}

impl Default for Dsp {
    fn default() -> Self {
        Dsp { planner: FftPlanner::new(), windows: HashMap::new(), rng: Rng::new(0x5DEE_CE66), time: 0.0 }
    }
}

impl Dsp {
    pub fn fft(&mut self, x: &mut [C]) {
        self.planner.plan_fft_forward(x.len()).process(x);
    }

    /// Inverse transform, scaled by 1/N.
    pub fn ifft(&mut self, x: &mut [C]) {
        self.planner.plan_fft_inverse(x.len()).process(x);
        let k = 1.0 / x.len() as f64;
        x.iter_mut().for_each(|z| *z *= k);
    }

    pub fn window(&mut self, n: usize) -> Arc<Window> {
        self.windows.entry(n).or_insert_with(|| Arc::new(Window::new(n))).clone()
    }

    /// Adds white noise with a total power of `p` mW.
    pub fn add_noise(&mut self, x: &mut [C], p: f64) {
        let a = (p.max(0.0) / 2.0).sqrt();
        for z in x {
            *z += self.rng.gauss() * a;
        }
    }
}

/// Signed index of bin `k` in a circular frame.
pub fn signed(k: usize) -> f64 {
    if k < N / 2 { k as f64 } else { k as f64 - N as f64 }
}

/// xorshift64*: good enough for noise, and needs no library.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed | 1)
    }

    fn bits(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// In [0, 1).
    pub fn unit(&mut self) -> f64 {
        (self.bits() >> 11) as f64 / (1u64 << 53) as f64
    }

    pub fn below(&mut self, n: usize) -> usize {
        (self.unit() * n as f64) as usize
    }

    /// +1 or −1 with equal chance.
    pub fn sign(&mut self) -> f64 {
        if self.unit() < 0.5 { -1.0 } else { 1.0 }
    }

    /// Two independent Gaussian numbers of unit variance.
    pub fn gauss(&mut self) -> C {
        let r = (-2.0 * (1.0 - self.unit()).ln()).sqrt();
        C::from_polar(r, TAU * self.unit())
    }
}
