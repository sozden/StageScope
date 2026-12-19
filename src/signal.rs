//! The message and the modulator.

use std::f64::consts::{FRAC_1_SQRT_2, PI, TAU};

use serde::{Deserialize, Serialize};

use crate::dsp::{Dsp, Rng, signed};
use crate::lang::t;
use crate::{C, N, kt, lin};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Kind {
    Cw,
    Am,
    Fm,
    Ssb,
    TwoTone,
    Gfsk,
    Bpsk,
    Qpsk,
    Qam16,
    Qam64,
    Ofdm,
    Lora,
}

impl Kind {
    pub const ALL: [Kind; 12] = [
        Kind::Cw,
        Kind::Am,
        Kind::Fm,
        Kind::Ssb,
        Kind::TwoTone,
        Kind::Gfsk,
        Kind::Bpsk,
        Kind::Qpsk,
        Kind::Qam16,
        Kind::Qam64,
        Kind::Ofdm,
        Kind::Lora,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Kind::Cw => t("CW carrier", "CW taşıyıcı"),
            Kind::Am => "AM",
            Kind::Fm => "FM",
            Kind::Ssb => "SSB (USB)",
            Kind::TwoTone => t("Two-tone test", "İki ton testi"),
            Kind::Gfsk => "GFSK",
            Kind::Bpsk => "BPSK",
            Kind::Qpsk => "QPSK",
            Kind::Qam16 => "16-QAM",
            Kind::Qam64 => "64-QAM",
            Kind::Ofdm => "OFDM",
            Kind::Lora => t("LoRa-like", "LoRa benzeri"),
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            Kind::Cw => t(
                "A single unmodulated line. Its width is not the signal’s: it is the width of the analyser’s RBW filter.",
                "Modülasyonsuz tek çizgi. Çizginin genişliği sinyalin değil, analizörün RBW süzgecinin genişliğidir.",
            ),
            Kind::Am => t(
                "Two equal sidebands, one tone frequency away on each side of the carrier. On the oscilloscope the envelope draws the sound.",
                "Taşıyıcının iki yanında ses frekansı kadar uzakta iki eş yan bant. Osiloskopta zarf, sesin şeklini çizer.",
            ),
            Kind::Fm => t(
                "The sidebands follow the Bessel functions. The envelope is flat: the information is in the frequency, not the amplitude.",
                "Yan bantlar Bessel fonksiyonlarını izler. Osiloskopta zarf düzdür: bilgi genlikte değil, frekanstadır.",
            ),
            Kind::Ssb => t(
                "No carrier and no lower sideband, only the voice band moved up to the carrier frequency. The envelope changes with the voice.",
                "Taşıyıcı ve alt yan bant yok; yalnız konuşma bandı taşıyıcının üstüne taşınmış. Zarf sesle birlikte değişir.",
            ),
            Kind::TwoTone => t(
                "A linearity test. The oscilloscope shows a beat pattern, the spectrum two lines. A non-linear stage adds IM3 on both sides.",
                "Doğrusallık testi. Osiloskopta vuru deseni, spektrumda iki çizgi. Doğrusal olmayan kat iki yana IM3 ekler.",
            ),
            Kind::Gfsk => t(
                "Constant amplitude. A saturated amplifier does not widen it, so it suits efficient amplifiers.",
                "Sabit genlikli. Doyan yükselteç genişlemeye yol açmaz, bu yüzden verimli yükselteçle kullanılır.",
            ),
            Kind::Bpsk => t(
                "A flat-topped block, 1.35 times as wide as the symbol rate. The envelope drops to zero as the phase turns by 180 degrees.",
                "Düz tepeli blok; genişliği sembol hızının 1,35 katı. Faz 180 derece dönerken zarf sıfıra iner.",
            ),
            Kind::Qpsk => t(
                "The same spectrum as BPSK, but two bits per symbol. The constellation shows the difference.",
                "BPSK ile aynı spektrum şekli, ama sembol başına iki bit. Farkı takımyıldız gösterir.",
            ),
            Kind::Qam16 => t(
                "The amplitude carries information too. Compression pulls in the outer points first.",
                "Genlik de bilgi taşır; sıkışma önce dış noktaları içeri çeker.",
            ),
            Kind::Qam64 => t(
                "Many bits, little tolerance. A little noise or compression spoils the EVM at once.",
                "Çok bit, az tolerans. Küçük gürültü ya da sıkışma EVM değerini hemen bozar.",
            ),
            Kind::Ofdm => t(
                "72 subcarriers form a rectangular block. On the oscilloscope it looks like noise, and its peaks strain the amplifier.",
                "72 alt taşıyıcı dikdörtgen bir blok oluşturur. Osiloskopta gürültüye benzer; tepeleri yükselteci zorlar.",
            ),
            Kind::Lora => t(
                "Chirps that sweep the band from end to end. The envelope is constant; the I/Q view shows the frequency sliding.",
                "Bandı baştan sona tarayan cıvıltılar. Zarf sabittir; I/Q görünümünde frekansın kaydığı görülür.",
            ),
        }
    }

    pub fn has_tone(self) -> bool {
        matches!(self, Kind::Am | Kind::Fm)
    }

    pub fn has_rate(self) -> bool {
        matches!(self, Kind::Gfsk | Kind::Ofdm | Kind::Lora) || self.levels() > 0
    }

    /// For `has_rate`: the setting is a bandwidth, not a symbol rate.
    pub fn rate_is_width(self) -> bool {
        matches!(self, Kind::Ofdm | Kind::Lora)
    }

    /// Levels per axis of the single-carrier digital kinds.
    fn levels(self) -> usize {
        match self {
            Kind::Bpsk => 1,
            Kind::Qpsk => 2,
            Kind::Qam16 => 4,
            Kind::Qam64 => 8,
            _ => 0,
        }
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Source {
    pub kind: Kind,
    pub fc_mhz: f64,
    /// Power of the carrier for AM, of each tone for two-tone, of the whole signal otherwise.
    pub dbm: f64,
    pub iq_pct: f64,
    pub tone_khz: f64,
    pub depth_pct: f64,
    pub dev_khz: f64,
    pub rate_khz: f64,
    pub spacing_khz: f64,
}

impl Default for Source {
    fn default() -> Self {
        Source {
            kind: Kind::Qpsk,
            fc_mhz: 435.0,
            dbm: -30.0,
            iq_pct: 0.0,
            tone_khz: 1.0,
            depth_pct: 70.0,
            dev_khz: 2.4,
            rate_khz: 250.0,
            spacing_khz: 10.0,
        }
    }
}

/// The modulator output and what is needed to measure it.
#[derive(Clone, Default)]
pub struct Signal {
    pub iq: Vec<C>,
    pub fs: f64,
    /// Channel width, and the distance of its centre from the carrier, Hz.
    pub bw: f64,
    pub ctr: f64,
    /// The symbols sent; empty for kinds without a constellation.
    pub syms: Vec<C>,
    /// The message on the same time axis as `iq`, about ±1.
    pub msg: Vec<f64>,
    /// First sample of the oscilloscope window, and its automatic length in seconds.
    pub t0: usize,
    pub span: f64,
}

/// Symbols repeated at the start of every frame, so that the oscilloscope picture stands still.
const FIXED: usize = 64;
const ALPHA: f64 = 0.35;

/// The root raised cosine filter at frequency `f`.
fn rrc(f: f64, rs: f64) -> f64 {
    let x = f.abs() / rs;
    let (lo, hi) = ((1.0 - ALPHA) / 2.0, (1.0 + ALPHA) / 2.0);
    if x < lo {
        1.0
    } else if x > hi {
        0.0
    } else {
        (PI / 2.0 / ALPHA * (x - lo)).cos()
    }
}

pub fn shape(d: &mut Dsp, x: &mut [C], fs: f64, rs: f64, gain: f64) {
    d.fft(x);
    for (k, z) in x.iter_mut().enumerate() {
        *z *= gain * rrc(signed(k) * fs / N as f64, rs);
    }
    d.ifft(x);
}

pub const OFDM_N: usize = 256;
pub const OFDM_CP: usize = 16;
pub const OFDM_HALF: i32 = 36;

impl Source {
    /// Modulation of unit power (unit carrier for AM, unit tones for two-tone).
    fn unit(&self, d: &mut Dsp) -> Signal {
        let mut pat = Rng::new(0xC0FFEE);
        let n = N as f64;
        let rs = self.rate_khz * 1e3;
        let mut s = Signal { iq: vec![C::ZERO; N], msg: vec![0.0; N], ..Default::default() };
        match self.kind {
            Kind::Cw => {
                (s.fs, s.bw) = (1e5, 1e4);
                s.iq.fill(C::ONE);
                s.msg.fill(1.0);
                s.span = 6.0 / (self.fc_mhz * 1e6);
            }
            Kind::Am | Kind::Fm => {
                let am = self.kind == Kind::Am;
                let ft = self.tone_khz * 1e3;
                s.fs = if am { 40e3 } else { 64e3 };
                s.bw = if am { 2.8 * ft } else { 2.0 * (self.dev_khz * 1e3 + ft) };
                s.span = 3.0 / ft;
                // on an FFT bin, so that the frame stays circular
                let k = (ft * n / s.fs).round();
                let beta = self.dev_khz / self.tone_khz;
                for i in 0..N {
                    let a = TAU * k * i as f64 / n;
                    s.msg[i] = a.cos();
                    s.iq[i] = if am {
                        C::new(1.0 + self.depth_pct / 100.0 * a.cos(), 0.0)
                    } else {
                        C::from_polar(1.0, beta * a.sin())
                    };
                }
            }
            Kind::Ssb => {
                // harmonics of a 125 Hz pitch, shaped like the vowel "a"
                (s.fs, s.bw, s.ctr, s.span) = (24e3, 2800.0, 1500.0, 24e-3);
                let k0 = (125.0 * n / s.fs).round() as usize;
                let g = |f: f64, c: f64, w: f64| (-((f - c) / w).powi(2)).exp();
                let mut e = 0.0;
                for h in 2..=22 {
                    let f = (h * k0) as f64 * s.fs / n;
                    let a = g(f, 700.0, 260.0) + 0.6 * g(f, 1150.0, 220.0) + 0.3 * g(f, 2500.0, 350.0) + 0.03;
                    s.iq[h * k0] = C::from_polar(a, TAU * pat.unit());
                    e += a * a;
                }
                d.ifft(&mut s.iq);
                let q = n / e.sqrt();
                s.iq.iter_mut().for_each(|z| *z *= q);
                let top = s.iq.iter().map(|z| z.re.abs()).fold(0.0, f64::max);
                s.msg = s.iq.iter().map(|z| z.re / top).collect();
            }
            Kind::TwoTone => {
                let sp = self.spacing_khz * 1e3;
                (s.fs, s.bw, s.span) = (16.0 * sp, 1.5 * sp, 3.0 / sp);
                s.msg = (0..N).map(|i| (TAU * i as f64 / 32.0).cos()).collect();
                s.iq = s.msg.iter().map(|v| C::new(2.0 * v, 0.0)).collect();
            }
            Kind::Gfsk => {
                (s.fs, s.bw, s.t0, s.span) = (8.0 * rs, 1.5 * rs, 64, 20.0 / rs);
                let bits: Vec<f64> =
                    (0..N / 8).map(|i| if i < FIXED { pat.sign() } else { d.rng.sign() }).collect();
                s.msg = (0..N).map(|i| bits[i / 8]).collect();
                // two moving averages come close to a Gaussian filter
                let mut f = s.msg.clone();
                for _ in 0..2 {
                    f = (0..N).map(|i| (0..6).map(|j| f[(i + N + j - 3) % N]).sum::<f64>() / 6.0).collect();
                }
                let mut ph = Vec::with_capacity(N);
                let mut p = 0.0;
                for v in &f {
                    ph.push(p);
                    p += PI * 0.7 / 8.0 * v;
                }
                let fix = (p - TAU * (p / TAU).round()) / n;
                s.iq = ph.iter().enumerate().map(|(i, p)| C::from_polar(1.0, p - fix * i as f64)).collect();
            }
            Kind::Ofdm => {
                let len = OFDM_N + OFDM_CP;
                s.fs = rs * OFDM_N as f64 / f64::from(2 * OFDM_HALF);
                (s.bw, s.span) = (1.03 * rs, 2.0 * len as f64 / s.fs);
                let h = OFDM_N as f64 / f64::from(2 * OFDM_HALF).sqrt();
                for (b, o) in (0..N).step_by(len).enumerate() {
                    let mut x = vec![C::ZERO; OFDM_N];
                    let mut row = vec![];
                    for k in (-OFDM_HALF..=OFDM_HALF).filter(|k| *k != 0) {
                        let r = if b < 4 { &mut pat } else { &mut d.rng };
                        let z = C::new(r.sign(), r.sign()) * FRAC_1_SQRT_2;
                        x[k.rem_euclid(OFDM_N as i32) as usize] = z;
                        row.push(z);
                    }
                    d.ifft(&mut x);
                    for i in 0..len.min(N - o) {
                        s.iq[o + i] = x[(i + OFDM_N - OFDM_CP) % OFDM_N] * h;
                        s.msg[o + i] = row[i * row.len() / len].re.signum();
                    }
                    if o + len <= N {
                        s.syms.extend(row);
                    }
                }
            }
            Kind::Lora => {
                (s.fs, s.bw, s.span) = (4.0 * rs, 1.05 * rs, 1536.0 / (4.0 * rs));
                let (mut p, mut v) = (0.0, 0.0);
                for i in 0..N {
                    if i % 512 == 0 {
                        let r = if i < 4 * 512 { &mut pat } else { &mut d.rng };
                        v = r.below(128) as f64 / 128.0;
                    }
                    s.iq[i] = C::from_polar(1.0, p);
                    s.msg[i] = 2.0 * v - 1.0;
                    p += TAU * ((v + (i % 512) as f64 / 512.0).fract() - 0.5) / 4.0;
                }
            }
            Kind::Bpsk | Kind::Qpsk | Kind::Qam16 | Kind::Qam64 => {
                (s.fs, s.bw, s.t0, s.span) = (8.0 * rs, (1.0 + ALPHA) * rs, 64, 20.0 / rs);
                let l = self.kind.levels();
                // levels ±1, ±3 … on each axis; q brings the mean power to one
                let q = if l == 1 { 1.0 } else { (2.0 * ((l * l) as f64 - 1.0) / 3.0).sqrt() };
                let top = if l == 1 { 1.0 } else { (l - 1) as f64 / q };
                for i in 0..N / 8 {
                    let r = if i < FIXED { &mut pat } else { &mut d.rng };
                    let z = if l == 1 {
                        C::new(r.sign(), 0.0)
                    } else {
                        let mut axis = || (2 * r.below(l) + 1) as f64 - l as f64;
                        C::new(axis(), axis()) / q
                    };
                    s.iq[i * 8] = z;
                    s.syms.push(z);
                    // the filter peaks in the middle of the symbol
                    for j in 0..8 {
                        s.msg[(i * 8 + j + N - 4) % N] = z.re / top;
                    }
                }
                shape(d, &mut s.iq, s.fs, rs, 8.0);
            }
        }
        s
    }

    /// The modulator output with its level, IQ error and thermal noise.
    pub fn generate(&self, d: &mut Dsp) -> Signal {
        let mut s = self.unit(d);
        let a = lin(self.dbm).sqrt();
        let e = self.iq_pct / 100.0;
        for z in &mut s.iq {
            *z = (*z + z.conj() * e + e / 2.0) * a;
        }
        d.add_noise(&mut s.iq, kt() * s.fs);
        s
    }
}
