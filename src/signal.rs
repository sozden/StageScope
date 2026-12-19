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
    Morse,
    Rtty,
    Ft8,
    Psk8,
    Apsk16,
}

impl Kind {
    pub const ALL: [Kind; 17] = [
        Kind::Cw,
        Kind::Morse,
        Kind::Am,
        Kind::Fm,
        Kind::Ssb,
        Kind::TwoTone,
        Kind::Rtty,
        Kind::Ft8,
        Kind::Gfsk,
        Kind::Bpsk,
        Kind::Qpsk,
        Kind::Psk8,
        Kind::Apsk16,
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
            Kind::Morse => t("Morse keying", "Mors"),
            Kind::Rtty => "RTTY",
            Kind::Ft8 => "FT8",
            Kind::Psk8 => "8PSK (DVB-S2)",
            Kind::Apsk16 => "16APSK (DVB-S2)",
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
            Kind::Morse => t(
                "A carrier switched on and off with the word PARIS. Hard edges spread clicks far to both sides; a few milliseconds of rise time remove them.",
                "PARIS sözcüğüyle açılıp kapanan taşıyıcı. Sert kenarlar iki yana tıkırtı yayar; birkaç milisaniyelik yükselme süresi bunu giderir.",
            ),
            Kind::Rtty => t(
                "Text at 45.45 baud in the five-bit Baudot code. The carrier jumps between two tones, the higher one for a mark. The waterfall shows both tracks.",
                "Beş bitlik Baudot koduyla 45,45 baud yazı. Taşıyıcı iki ton arasında atlar, üstteki “mark” tonudur. Şelalede iki iz görünür.",
            ),
            Kind::Ft8 => t(
                "One whole transmission: 79 symbols on eight tones, only 50 Hz wide. The message is random, the three sync patterns are real. The waterfall shows the steps.",
                "Baştan sona bir gönderme: sekiz tonda 79 sembol, yalnız 50 Hz geniş. Mesaj rastgele, üç eşleme deseni gerçek. Adımlar şelalede görünür.",
            ),
            Kind::Psk8 => t(
                "Three bits per symbol in eight phases. All points have the same amplitude, so it takes compression better than QAM. Used by satellite television.",
                "Sekiz fazda sembol başına üç bit. Bütün noktalar eş genliktedir, bu yüzden sıkışmaya QAM’den iyi dayanır. Uydu televizyonu kullanır.",
            ),
            Kind::Apsk16 => t(
                "Two rings instead of a square. With only two amplitudes a satellite amplifier can run closer to its limit than with 16-QAM.",
                "Kare yerine iki halka. Yalnız iki genlik olduğundan uydu yükselteci 16-QAM’e göre sınırına daha yakın çalışabilir.",
            ),
        }
    }

    pub fn has_tone(self) -> bool {
        matches!(self, Kind::Am | Kind::Fm)
    }

    pub fn has_rate(self) -> bool {
        matches!(self, Kind::Gfsk | Kind::Ofdm | Kind::Lora) || !self.points().is_empty()
    }

    /// For `has_rate`: the setting is a bandwidth, not a symbol rate.
    pub fn rate_is_width(self) -> bool {
        matches!(self, Kind::Ofdm | Kind::Lora)
    }

    /// The message jumps from value to value.
    pub fn is_digital(self) -> bool {
        self.has_rate() || matches!(self, Kind::Rtty | Kind::Ft8)
    }

    /// Frames of several seconds. The waterfall shows how they change within a frame:
    /// window length and distance between its rows, in samples.
    pub fn rows(self) -> Option<(usize, usize)> {
        match self {
            Kind::Morse => Some((256, 102)),
            Kind::Rtty => Some((128, 48)),
            Kind::Ft8 => Some((400, 102)),
            Kind::Lora => Some((128, 32)),
            _ => None,
        }
    }

    /// The constellation of the single-carrier digital kinds, mean power one.
    fn points(self) -> Vec<C> {
        let square = |l: i32| -> Vec<C> {
            let axis = move || (0..l).map(move |i| f64::from(2 * i + 1 - l));
            let q = (2.0 * f64::from(l * l - 1) / 3.0).sqrt();
            axis().flat_map(|a| axis().map(move |b| C::new(a, b) / q)).collect()
        };
        let ring = |n: usize, r: f64| (0..n).map(move |i| C::from_polar(r, TAU * (i as f64 + 0.5) / n as f64));
        match self {
            Kind::Bpsk => vec![C::ONE, -C::ONE],
            Kind::Qpsk => square(2),
            Kind::Qam16 => square(4),
            Kind::Qam64 => square(8),
            Kind::Psk8 => ring(8, 1.0).collect(),
            Kind::Apsk16 => {
                // the ring ratio of DVB-S2 at code rate 2/3
                let (g, n) = (3.15, (4.0 + 12.0 * 3.15f64.powi(2)) / 16.0);
                ring(4, 1.0 / n.sqrt()).chain(ring(12, g / n.sqrt())).collect()
            }
            _ => vec![],
        }
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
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
    /// Morse speed and the rise time of its edges.
    pub wpm: f64,
    pub rise_ms: f64,
    /// Distance of the two RTTY tones.
    pub shift_hz: f64,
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
            wpm: 20.0,
            rise_ms: 5.0,
            shift_hz: 170.0,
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
    /// For keyed tones: the modulation without noise, to compare the sound with.
    pub pure: Vec<C>,
    /// The message on the same time axis as `iq`, about ±1.
    pub msg: Vec<f64>,
    /// First sample of the oscilloscope window, and its automatic length in seconds.
    pub t0: usize,
    pub span: f64,
}

/// Morse elements of PARIS with the word space: 50 units, 1 for key down.
fn paris() -> Vec<f64> {
    let mut v = vec![];
    for letter in [".--.", ".-", ".-.", "..", "..."] {
        for e in letter.bytes() {
            v.extend(std::iter::repeat_n(1.0, if e == b'-' { 3 } else { 1 }));
            v.push(0.0);
        }
        v.extend([0.0; 2]);
    }
    v.extend([0.0; 4]);
    v
}

/// The text in Baudot code, in half bits: start bit, five data bits, one and a half stop bits.
fn baudot(text: &str) -> Vec<f64> {
    const CODES: [u8; 26] =
        [3, 25, 14, 9, 1, 13, 26, 20, 6, 11, 15, 18, 28, 12, 24, 22, 23, 10, 5, 16, 7, 30, 19, 29, 21, 17];
    let mut v = vec![];
    for b in text.bytes() {
        let c = if b == b' ' { 4 } else { CODES[usize::from(b - b'A')] };
        v.extend([-1.0; 2]);
        (0..5).for_each(|i| v.extend([if c >> i & 1 == 1 { 1.0 } else { -1.0 }; 2]));
        v.extend([1.0; 3]);
    }
    v
}

/// A phase that follows `f` (Hz), bent slightly so that the frame closes on itself.
fn fm(f: &[f64], fs: f64) -> Vec<C> {
    let mut p = 0.0;
    let ph: Vec<f64> = f
        .iter()
        .map(|v| {
            p += TAU * v / fs;
            p
        })
        .collect();
    let fix = (p - TAU * (p / TAU).round()) / f.len() as f64;
    ph.iter().enumerate().map(|(i, p)| C::from_polar(1.0, p - fix * i as f64)).collect()
}

/// Circular moving average over `n` samples.
fn smooth(x: &[f64], n: usize) -> Vec<f64> {
    let n = n.max(1);
    let at = |i: usize| x[i % x.len()];
    let mut sum: f64 = (0..n).map(|j| at(x.len() + j - n / 2)).sum();
    (0..x.len())
        .map(|i| {
            let v = sum / n as f64;
            sum += at(x.len() + i + n - n / 2) - at(x.len() + i - n / 2);
            v
        })
        .collect()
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
    /// Brings values from a file into the range of their sliders.
    pub fn tidy(&mut self) {
        let d = Source::default();
        let fix = |v: &mut f64, def: f64, min: f64, max: f64| *v = if v.is_finite() { v.clamp(min, max) } else { def };
        fix(&mut self.fc_mhz, d.fc_mhz, 1.0, 2500.0);
        fix(&mut self.dbm, d.dbm, -130.0, 10.0);
        fix(&mut self.iq_pct, d.iq_pct, 0.0, 20.0);
        fix(&mut self.tone_khz, d.tone_khz, 0.3, 3.0);
        fix(&mut self.depth_pct, d.depth_pct, 0.0, 120.0);
        fix(&mut self.dev_khz, d.dev_khz, 0.0, 10.0);
        fix(&mut self.rate_khz, d.rate_khz, 25.0, 1000.0);
        fix(&mut self.spacing_khz, d.spacing_khz, 1.0, 200.0);
        fix(&mut self.wpm, d.wpm, 5.0, 60.0);
        fix(&mut self.rise_ms, d.rise_ms, 0.0, 20.0);
        fix(&mut self.shift_hz, d.shift_hz, 85.0, 850.0);
    }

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
            Kind::Morse => {
                // one word fills the frame: 50 units of 1.2 s / wpm
                s.fs = n / (50.0 * 1.2 / self.wpm);
                (s.bw, s.span) = (8.0 * self.wpm, 50.0 * 1.2 / self.wpm * 0.999);
                let key = paris();
                let x: Vec<f64> = (0..N).map(|i| key[i * 50 / N]).collect();
                // twice over half the time rounds the corners
                let half = (self.rise_ms * 5e-4 * s.fs).round() as usize;
                s.msg = smooth(&smooth(&x, half), half);
                s.iq = s.msg.iter().map(|v| C::new(*v, 0.0)).collect();
                s.pure = s.iq.clone();
            }
            Kind::Rtty => {
                s.fs = 45.45 * 64.0;
                (s.bw, s.span) = (self.shift_hz + 100.0, 0.5);
                let mut bits = baudot("CQ CQ TEST RYRYRYRYRYRYRYRYRYRYRYRY");
                bits.resize(N / 32 + 1, 1.0);
                s.msg = (0..N).map(|i| bits[i / 32]).collect();
                let f: Vec<f64> = smooth(&s.msg, 8).iter().map(|v| v * self.shift_hz / 2.0).collect();
                s.iq = fm(&f, s.fs);
                s.pure = s.iq.clone();
            }
            Kind::Ft8 => {
                // 79 symbols of 0.16 s, 200 samples each; silence fills the frame
                const LEN: usize = 200;
                (s.fs, s.bw, s.span) = (LEN as f64 / 0.16, 56.0, 79.0 * 0.16);
                let mut tones: Vec<f64> = (0..79).map(|_| pat.below(8) as f64).collect();
                for o in [0, 36, 72] {
                    tones[o..o + 7].copy_from_slice(&[3.0, 1.0, 4.0, 0.0, 6.0, 5.0, 2.0]);
                }
                let at = |i: usize| (i / LEN).min(78);
                let x: Vec<f64> = (0..N).map(|i| tones[at(i)] - 3.5).collect();
                s.msg = x.iter().map(|v| v / 3.5).collect();
                let f: Vec<f64> = smooth(&smooth(&x, 70), 70).iter().map(|v| v * 6.25).collect();
                s.iq = fm(&f, s.fs);
                let on = 79 * LEN;
                for (i, z) in s.iq.iter_mut().enumerate() {
                    let edge = (i as f64 / 25.0).min((on as f64 - i as f64) / 25.0).clamp(0.0, 1.0);
                    *z *= 0.5 - 0.5 * (PI * edge).cos();
                }
                s.pure = s.iq.clone();
            }
            Kind::Bpsk | Kind::Qpsk | Kind::Qam16 | Kind::Qam64 | Kind::Psk8 | Kind::Apsk16 => {
                (s.fs, s.bw, s.t0, s.span) = (8.0 * rs, (1.0 + ALPHA) * rs, 64, 20.0 / rs);
                let points = self.kind.points();
                let top = points.iter().map(|z| z.re).fold(0.0, f64::max);
                for i in 0..N / 8 {
                    let r = if i < FIXED { &mut pat } else { &mut d.rng };
                    let z = points[r.below(points.len())];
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
