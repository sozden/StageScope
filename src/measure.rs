//! Spectrum analyser, symbol decoder and oscilloscope.

use std::f64::consts::TAU;

use crate::chain::{Block, Digital, Frame, Node, Type, What, Zone, run, saturate};
use crate::dsp::Dsp;
use crate::signal::{Kind, OFDM_CP, OFDM_HALF, OFDM_N, Source, shape};
use crate::{C, N, db, kt, lin};

/// Noise figure and input IP3 of the analyser. Its floor is −150 dBm/Hz.
pub const SA_NF: f64 = 24.0;
pub const SA_IP3: f64 = 30.0;

pub(crate) fn front_end(nd: &Node, fs: f64, d: &mut Dsp) -> Vec<C> {
    let mut x = nd.iq.to_vec();
    d.add_noise(&mut x, kt() * fs * (lin(SA_NF) - 1.0));
    saturate(&mut x, 0.0, SA_IP3);
    x
}

pub fn rbw(fs: f64, nfft: usize, d: &mut Dsp) -> f64 {
    d.window(nfft).enbw * fs / nfft as f64
}

/// Averaged power spectrum in mW, lowest frequency first. A tone reads its own power.
pub fn spectrum(nd: &Node, fs: f64, nfft: usize, d: &mut Dsp) -> Vec<f64> {
    let x = front_end(nd, fs, d);
    let w = d.window(nfft);
    let mut out = vec![0.0; nfft];
    let mut count = 0;
    for o in (0..=N - nfft).step_by(nfft / 2).take(24) {
        let mut b: Vec<C> = x[o..o + nfft].iter().zip(&w.w).map(|(z, w)| z * w).collect();
        d.fft(&mut b);
        for (i, z) in b.iter().enumerate() {
            out[(i + nfft / 2) % nfft] += z.norm_sqr();
        }
        count += 1;
    }
    let q = 1.0 / (f64::from(count) * w.sum * w.sum);
    out.iter_mut().for_each(|v| *v *= q);
    out
}

/// One row of a waterfall: `len` samples starting at `at`, drawn out to `nfft` points.
pub fn row(nd: &Node, at: usize, len: usize, nfft: usize, fs: f64, d: &mut Dsp) -> Vec<f64> {
    let w = d.window(len);
    let noise = (kt() * fs * (lin(SA_NF) - 1.0) / 2.0).sqrt();
    let mut b = vec![C::ZERO; nfft];
    for (i, z) in b.iter_mut().take(len).enumerate() {
        *z = (nd.iq[(at + i) % N] + d.rng.gauss() * noise) * w.w[i];
    }
    d.fft(&mut b);
    b.rotate_right(nfft / 2);
    b.iter().map(|z| z.norm_sqr() / (w.sum * w.sum)).collect()
}

/// Total power in mW of a band `bw` wide, `c` Hz from the centre.
pub fn band(p: &[f64], fs: f64, c: f64, bw: f64, d: &mut Dsp) -> f64 {
    let n = p.len() as f64;
    let sum: f64 = p
        .iter()
        .enumerate()
        .filter(|(i, _)| ((*i as f64 - n / 2.0) * fs / n - c).abs() <= bw / 2.0)
        .map(|(_, v)| v)
        .sum();
    sum / d.window(p.len()).enbw
}

/// One signal in the wideband view; the channel itself has no `what`.
pub struct Line {
    pub f_mhz: f64,
    pub dbm: f64,
    pub what: Option<What>,
}

pub fn lines(nd: &Node) -> Vec<Line> {
    let power = |iq: &[C]| db(iq.iter().map(|z| z.norm_sqr()).sum::<f64>() / N as f64);
    let zones = nd.zones.iter().map(|z| Line { f_mhz: z.f_mhz, dbm: db(z.power()), what: Some(z.what) });
    std::iter::once(Line { f_mhz: nd.f_mhz, dbm: power(&nd.iq), what: None }).chain(zones).collect()
}

/// Points of the wideband trace, and its resolution bandwidth as a share of the span.
pub const WIDE: usize = 1600;
pub const WIDE_RBW: f64 = 1.0 / 160.0;

/// Zero to `span` MHz with an RBW wider than any channel, so each signal shows its total power.
/// `floor` is the noise density at the analyser in mW/Hz.
pub fn wide(lines: &[Line], span: f64, floor: f64, d: &mut Dsp) -> Vec<f64> {
    let rbw = span * WIDE_RBW;
    (0..WIDE)
        .map(|i| {
            let f = span * i as f64 / (WIDE - 1) as f64;
            let noise: f64 = (0..8).map(|_| d.rng.gauss().norm_sqr()).sum::<f64>() / 16.0;
            // Gaussian filter, 3 dB down at half the RBW
            let s: f64 = lines.iter().map(|l| lin(l.dbm - 12.0 * ((f - l.f_mhz) / rbw).powi(2))).sum();
            s + noise * floor * rbw * 1e6
        })
        .collect()
}

pub struct Symbols {
    pub pts: Vec<C>,
    /// Error vector magnitude, %.
    pub evm: f64,
}

/// Decodes knowing what was sent: amplitude and phase are corrected, noise and distortion remain.
pub fn symbols(src: &Source, fr: &Frame, nd: &Node, d: &mut Dsp) -> Option<Symbols> {
    let sig = &fr.sig;
    if sig.syms.is_empty() {
        return None;
    }
    let mut x = front_end(nd, sig.fs, d);
    if nd.inv {
        x.iter_mut().for_each(|z| *z = z.conj());
    }
    let mut z = Vec::with_capacity(sig.syms.len());
    if src.kind == Kind::Ofdm {
        for c in x.chunks_exact(OFDM_N + OFDM_CP) {
            let mut b = c[OFDM_CP..].to_vec();
            d.fft(&mut b);
            let on = (-OFDM_HALF..=OFDM_HALF).filter(|k| *k != 0);
            z.extend(on.map(|k| b[k.rem_euclid(OFDM_N as i32) as usize]));
        }
    } else {
        shape(d, &mut x, sig.fs, src.rate_khz * 1e3, 1.0);
        z.extend(x.iter().step_by(8));
    }
    if src.kind == Kind::Ofdm {
        // a receiver corrects every subcarrier on its own, which is what makes OFDM stand echoes
        let m = 2 * OFDM_HALF as usize;
        for k in 0..m {
            let pairs = || (k..z.len().min(sig.syms.len())).step_by(m);
            let e: f64 = pairs().map(|i| sig.syms[i].norm_sqr()).sum();
            let h: C = pairs().map(|i| z[i] * sig.syms[i].conj()).sum::<C>() / e;
            pairs().for_each(|i| z[i] /= h);
        }
    }
    let e: f64 = sig.syms.iter().map(|s| s.norm_sqr()).sum();
    let h: C = z.iter().zip(&sig.syms).map(|(a, s)| a * s.conj()).sum::<C>() / e;
    let pts: Vec<C> = z.iter().map(|a| a / h).collect();
    let err: f64 = pts.iter().zip(&sig.syms).map(|(a, s)| (a - s).norm_sqr()).sum();
    Some(Symbols { pts, evm: 100.0 * (err / e).sqrt() })
}

/// Turns a magnitude in √mW into peak volts across 50 Ω.
pub fn volts(a: f64) -> f64 {
    a * 0.1f64.sqrt()
}

/// The oscilloscope at one point. It is ideal: no noise of its own and no bandwidth limit.
pub struct Scope<'a> {
    iq: &'a [C],
    zones: &'a [Zone],
    fs: f64,
    t0: usize,
    pub f_hz: f64,
    adc: Option<Digital>,
    /// Smaller than one step of the converter: only noise carries it across.
    faint: bool,
}

impl<'a> Scope<'a> {
    pub fn new(fr: &'a Frame, nd: &'a Node) -> Self {
        let top = || nd.iq.iter().map(|z| z.norm_sqr()).fold(0.0, f64::max).sqrt();
        let faint = nd.adc.is_some_and(|a| top() < a.step);
        Scope { iq: &nd.iq, zones: &nd.zones, fs: fr.sig.fs, t0: fr.sig.t0, f_hz: nd.f_mhz * 1e6, adc: nd.adc, faint }
    }

    /// The longest window the record allows, s.
    pub fn max_span(&self) -> f64 {
        (N - 1 - self.t0) as f64 / self.fs
    }

    /// The highest frequency that shows, Hz.
    pub fn f_max(&self) -> f64 {
        // what lies 40 dB below the channel cannot be seen in the waveform
        let least = 1e-4 * self.iq.iter().map(|z| z.norm_sqr()).sum::<f64>() / N as f64;
        let seen = self.zones.iter().filter(|z| z.power() > least);
        seen.map(|z| z.f_mhz * 1e6).fold(self.f_hz, f64::max)
    }

    /// Complex envelope of the channel at time `t`, peak volts.
    pub fn envelope(&self, t: f64) -> C {
        self.sample(self.iq, t)
    }

    fn sample(&self, iq: &[C], t: f64) -> C {
        let p = (self.t0 as f64 + t * self.fs).clamp(0.0, (N - 1) as f64);
        let i = (p as usize).min(N - 2);
        let f = p - i as f64;
        (iq[i] * (1.0 - f) + iq[i + 1] * f) * volts(1.0)
    }

    /// Outline of the whole waveform. Harmonics are left out: they bend the carrier cycle
    /// but hardly move its peak.
    pub fn outline(&self, t: f64) -> f64 {
        let other = self.zones.iter().filter(|z| !z.what.harmonic());
        self.envelope(t).norm() + other.map(|z| self.sample(&z.iq, t).norm()).sum::<f64>()
    }

    /// The actual voltage at time `t`, carriers included; behind a converter, its steps.
    pub fn rf(&self, t: f64) -> f64 {
        let Some(a) = self.adc else { return self.analog(t) };
        let k = (t * a.rate_hz + 1e-6).floor();
        let (step, max) = (volts(a.step), volts(a.max));
        // any fixed scatter will do, as long as it stays put while the picture is drawn
        let dither = if self.faint { ((k * 12.9898).sin() * 43758.5453).rem_euclid(1.0) - 0.5 } else { 0.0 };
        ((self.analog(k / a.rate_hz) / step + dither).round() * step).clamp(-max, max)
    }

    fn analog(&self, t: f64) -> f64 {
        let wave = |iq: &[C], f: f64| (self.sample(iq, t) * C::from_polar(1.0, TAU * (f * t).fract())).re;
        wave(self.iq, self.f_hz) + self.zones.iter().map(|z| wave(&z.iq, z.f_mhz * 1e6)).sum::<f64>()
    }

    /// Highest outline within the window, V.
    pub fn peak(&self, span: f64) -> f64 {
        let last = (span * self.fs).ceil() as usize + 1;
        (0..=last.min(N - 1 - self.t0)).map(|i| self.outline(i as f64 / self.fs)).fold(0.0, f64::max)
    }
}

/// One step of a power sweep, all in dBm.
#[derive(Clone, Copy)]
pub struct Sweep {
    pub input: f64,
    /// Output with a single tone.
    pub out: f64,
    /// Each tone of a pair, and the IM3 product next to it.
    pub tone: f64,
    pub im3: f64,
}

/// Measures the equipment alone: added signals, echoes and Doppler shift are left out.
pub fn sweep_step(src: &Source, chain: &[Block], dbm: f64, d: &mut Dsp) -> Sweep {
    let mut chain: Vec<Block> = chain.to_vec();
    chain.retain(|b| !matches!(b.ty, Type::Interferer | Type::Far | Type::Echo));
    chain.iter_mut().filter(|b| b.ty == Type::Path).for_each(|b| b.p[2] = 0.0);
    let mut level = |kind: Kind, bins: &[i32]| -> Vec<f64> {
        let s = Source { kind, dbm, fc_mhz: src.fc_mhz, ..Default::default() };
        let fr = run(&s, &chain, d);
        let nd = &fr.nodes[chain.len()];
        let mut x = nd.iq.to_vec();
        d.fft(&mut x);
        let p = |k: i32| x[k.rem_euclid(N as i32) as usize].norm_sqr() / (N as f64).powi(2);
        bins.iter().map(|k| db((-2..=2).map(|j| p(k + j)).sum())).collect()
    };
    let out = level(Kind::Cw, &[0])[0];
    // the two tones lie N/32 bins from the centre, the products three times as far
    let k = N as i32 / 32;
    let v = level(Kind::TwoTone, &[k, 3 * k]);
    Sweep { input: dbm, out, tone: v[0], im3: v[1] }
}

/// What a finished sweep says about the chain.
pub struct Linearity {
    pub gain: f64,
    /// Input level where the gain has dropped by 1 dB.
    pub p1db: Option<f64>,
    /// Input level where tone and IM3 would meet.
    pub iip3: Option<f64>,
}

pub fn linearity(v: &[Sweep]) -> Linearity {
    let gain = |s: &Sweep| s.out - s.input;
    // noise lifts the weakest levels and compression lowers the strongest
    let mut g: Vec<f64> = v.iter().take(v.len() / 2).map(gain).collect();
    g.sort_by(f64::total_cmp);
    let small = g.get(g.len() / 2).copied().unwrap_or(0.0);
    let p1db = v.windows(2).find(|w| gain(&w[1]) < small - 1.0 && gain(&w[0]) >= small - 1.0).map(|w| {
        let (a, b) = (gain(&w[0]) - small, gain(&w[1]) - small);
        w[0].input + (w[1].input - w[0].input) * (a + 1.0) / (a - b)
    });
    // where the product grows three times as fast as the tones, and noise is far below
    let clean = v.windows(3).filter(|w| {
        let slope = (w[2].im3 - w[0].im3) / (w[2].input - w[0].input);
        (slope - 3.0).abs() < 0.15 && w[1].tone - w[1].im3 > 35.0
    });
    let iip3 = clean.map(|w| w[1].input + (w[1].tone - w[1].im3) / 2.0).collect::<Vec<_>>();
    let iip3 = (!iip3.is_empty()).then(|| iip3.iter().sum::<f64>() / iip3.len() as f64);
    Linearity { gain: small, p1db, iip3 }
}
