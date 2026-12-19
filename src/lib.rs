//! The calculations, independent of the interface.
//!
//! Signals are complex baseband, relative to their carrier. The squared magnitude of a sample is
//! its power in mW (50 Ω). Every frame holds `N` samples and is treated as circular.

pub mod chain;
pub mod demod;
pub mod dsp;
pub mod lang;
pub mod measure;
pub mod preset;
pub mod signal;

pub use rustfft::num_complex::Complex64 as C;

/// Samples in a frame.
pub const N: usize = 16384;

pub fn db(x: f64) -> f64 {
    10.0 * x.max(1e-30).log10()
}

pub fn lin(x: f64) -> f64 {
    10f64.powf(x / 10.0)
}

/// Thermal noise density at 290 K, mW/Hz.
pub fn kt() -> f64 {
    lin(-173.98)
}
