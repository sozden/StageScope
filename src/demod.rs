//! The receiver at the end of the chain: from the signal at the probe back to sound.

use std::f64::consts::{PI, TAU};

use crate::chain::{Frame, Node};
use crate::dsp::Dsp;
use crate::measure::front_end;
use crate::signal::{Kind, Source};
use crate::{C, N};

/// Pitch of a received carrier, Hz.
const BEAT: f64 = 700.0;
/// The audio band, Hz.
const LOW: f64 = 50.0;
const HIGH: f64 = 3400.0;

pub struct Audio {
    /// One frame of sound, about ±1. Its end joins its beginning.
    pub wave: Vec<f64>,
    /// What was sent, at the level it has in `wave`.
    pub sent: Vec<f64>,
    pub fs: f64,
    /// Everything heard against everything that does not belong there, dB.
    pub sinad: f64,
}

impl Kind {
    pub fn has_sound(self) -> bool {
        matches!(self, Kind::Am | Kind::Fm | Kind::Ssb) || self.is_tone()
    }

    /// Heard as a whistle: the receiver sits beside the carrier.
    fn is_tone(self) -> bool {
        matches!(self, Kind::Cw | Kind::Morse | Kind::Rtty | Kind::Ft8)
    }
}

/// Keeps `lo..hi` Hz and moves it `late` samples later.
fn filter(x: &mut [C], fs: f64, lo: f64, hi: f64, late: f64, d: &mut Dsp) {
    d.fft(x);
    let n = x.len();
    for (k, z) in x.iter_mut().enumerate() {
        let k = if k < n / 2 { k as f64 } else { k as f64 - n as f64 };
        let f = k * fs / n as f64;
        *z = if (lo..=hi).contains(&f) { *z * C::from_polar(1.0, -TAU * k * late / n as f64) } else { C::ZERO };
    }
    d.ifft(x);
}

/// `m` times as many samples of the same signal.
fn stretch(x: &mut Vec<C>, m: usize, d: &mut Dsp) {
    let n = x.len();
    if m == 1 {
        return;
    }
    d.fft(x);
    let mut y = vec![C::ZERO; n * m];
    y[..n / 2].copy_from_slice(&x[..n / 2]);
    y[n * m - n / 2..].copy_from_slice(&x[n / 2..]);
    d.ifft(&mut y);
    y.iter_mut().for_each(|z| *z *= m as f64);
    *x = y;
}

/// `None` for modulations that carry no sound. A reversed band is tuned in on the other sideband.
pub fn demodulate(src: &Source, fr: &Frame, nd: &Node, d: &mut Dsp) -> Option<Audio> {
    if !src.kind.has_sound() {
        return None;
    }
    let fs = fr.sig.fs;
    let mut x = front_end(nd, fs, d);
    if nd.inv {
        x.iter_mut().for_each(|z| *z = z.conj());
    }
    let (lo, hi) = match src.kind {
        Kind::Cw | Kind::Morse => (-250.0, 250.0),
        Kind::Rtty => (-(0.5 * fr.sig.bw + 120.0), 0.5 * fr.sig.bw + 120.0),
        Kind::Ft8 => (-80.0, 80.0),
        Kind::Ssb => (200.0, 3000.0),
        Kind::Am => (-4000.0, 4000.0),
        _ => (-(0.55 * fr.sig.bw).max(6000.0), (0.55 * fr.sig.bw).max(6000.0)),
    };
    filter(&mut x, fs, lo, hi, 0.0, d);
    // narrow signals are sampled too slowly for the whistle
    let up = if src.kind.is_tone() { (8e3 / fs).log2().ceil().max(0.0) as u32 } else { 0 };
    let mut pure = if fr.sig.pure.is_empty() { vec![C::ONE; N] } else { fr.sig.pure.clone() };
    for v in [&mut x, &mut pure] {
        stretch(v, 1 << up, d);
    }
    let (fs, n) = (fs * f64::from(1 << up), x.len());
    let beat = (BEAT * n as f64 / fs).round() / n as f64;
    let rms = (x.iter().map(|z| z.norm_sqr()).sum::<f64>() / n as f64).sqrt().max(1e-30);
    let mean = x.iter().map(|z| z.norm()).sum::<f64>() / n as f64;
    let tone = |i: usize| TAU * (beat * i as f64).fract();
    let mut a: Vec<C> = match src.kind {
        k if k.is_tone() => x.iter().enumerate().map(|(i, z)| (z * C::from_polar(0.5 / rms, tone(i))).re).collect(),
        Kind::Ssb => x.iter().map(|z| z.re * 0.3 / rms).collect(),
        Kind::Am => x.iter().map(|z| 0.7 * (z.norm() / mean.max(1e-30) - 1.0)).collect(),
        // the phase step between neighbours; 5 kHz of deviation gives full level
        _ => (0..N).map(|i| (x[(i + 1) % N] * x[i].conj()).arg() * fs / (2.0 * PI) / 5000.0).collect::<Vec<f64>>(),
    }
    .into_iter()
    .map(|v| C::new(v, 0.0))
    .collect();
    // a phase step belongs halfway between its two samples
    let late = if src.kind == Kind::Fm { 0.5 } else { 0.0 };
    filter(&mut a, fs, LOW, HIGH, late, d);
    let wave: Vec<f64> = a.iter().map(|z| 2.0 * z.re).collect(); // both halves of the band
    let mut sent: Vec<f64> = match src.kind {
        k if k.is_tone() => pure.iter().enumerate().map(|(i, z)| (z * C::from_polar(1.0, tone(i))).re).collect(),
        _ => fr.sig.msg.clone(),
    };
    let dot = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f64>();
    let g = dot(&wave, &sent) / dot(&sent, &sent);
    sent.iter_mut().for_each(|v| *v *= g);
    let bad: f64 = wave.iter().zip(&sent).map(|(a, b)| (a - b).powi(2)).sum();
    let sinad = crate::db(dot(&wave, &wave) / bad.max(1e-30));
    Some(Audio { wave, sent, fs, sinad })
}
