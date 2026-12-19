//! The equipment in the measurement chain.

use std::f64::consts::{FRAC_2_PI, SQRT_2, TAU};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::dsp::{Dsp, signed};
use crate::lang::t;
use crate::measure::{SA_IP3, SA_NF};
use crate::signal::{Signal, Source};
use crate::{C, N, db, kt, lin};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Type {
    Lna,
    Pa,
    Att,
    Coax,
    Bpf,
    Lpf,
    Mixer,
    Interferer,
    Far,
    Adc,
    Path,
    Echo,
}

/// An adjustable value. Unit `×bw` is a multiple of the channel width, `×f` of the signal
/// frequency, `÷bw` of the time one over the channel width.
pub struct Param {
    name: (&'static str, &'static str),
    pub def: f64,
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub unit: &'static str,
}

impl Param {
    pub fn name(&self) -> &'static str {
        t(self.name.0, self.name.1)
    }

    /// Covers so many decades that a slider has to be logarithmic.
    pub fn wide(&self) -> bool {
        self.min > 0.0 && self.max / self.min > 1e4
    }
}

const fn p(
    en: &'static str,
    tr: &'static str,
    def: f64,
    min: f64,
    max: f64,
    step: f64,
    unit: &'static str,
) -> Param {
    Param { name: (en, tr), def, min, max, step, unit }
}

const LNA: [Param; 4] = [
    p("Gain", "Kazanç", 20.0, 0.0, 40.0, 1.0, "dB"),
    p("Noise figure", "Gürültü sayısı", 0.8, 0.2, 8.0, 0.1, "dB"),
    p("Input IP3", "Giriş IP3", -5.0, -30.0, 30.0, 1.0, "dBm"),
    p("Saturated output", "Doyum gücü (çıkış)", 8.0, -20.0, 60.0, 1.0, "dBm"),
];
const PA: [Param; 4] = [
    p("Gain", "Kazanç", 30.0, 0.0, 45.0, 1.0, "dB"),
    p("Noise figure", "Gürültü sayısı", 6.0, 1.0, 12.0, 0.5, "dB"),
    p("Input IP3", "Giriş IP3", 8.0, -20.0, 30.0, 1.0, "dBm"),
    p("Saturated output", "Doyum gücü (çıkış)", 32.0, -20.0, 60.0, 1.0, "dBm"),
];
const ATT: [Param; 1] = [p("Attenuation", "Zayıflatma", 10.0, 0.0, 60.0, 1.0, "dB")];
const COAX: [Param; 1] = [p("Length", "Uzunluk", 20.0, 1.0, 100.0, 1.0, "m")];
const BPF: [Param; 2] = [
    p("Bandwidth", "Bant genişliği", 1.5, 0.5, 6.0, 0.1, "×bw"),
    p("Insertion loss", "Araya girme kaybı", 1.5, 0.0, 8.0, 0.5, "dB"),
];
const LPF: [Param; 3] = [
    p("Cut-off", "Kesim frekansı", 1.4, 0.5, 4.0, 0.1, "×f"),
    p("Insertion loss", "Araya girme kaybı", 0.5, 0.0, 8.0, 0.5, "dB"),
    p("Order", "Derece", 5.0, 1.0, 9.0, 1.0, ""),
];
/// At this level the LO is clean.
const NO_SPURS: f64 = -80.0;
const MIXER: [Param; 5] = [
    p("LO frequency", "LO frekansı", 425.0, 1.0, 2500.0, 1.0, "MHz"),
    p("Conversion loss", "Çevrim kaybı", 7.0, 0.0, 12.0, 0.5, "dB"),
    p("Phase noise at 10 kHz", "Faz gürültüsü, 10 kHz", -95.0, -130.0, -50.0, 1.0, "dBc/Hz"),
    p("LO spurs", "LO izleri", NO_SPURS, NO_SPURS, -6.0, 1.0, "dBc"),
    p("Spur offset", "İzlerin uzaklığı", 40.0, 0.1, 100.0, 0.1, "kHz"),
];
const INTERFERER: [Param; 2] = [
    p("Power", "Güç", -30.0, -110.0, 10.0, 1.0, "dBm"),
    p("Offset", "Uzaklık", 1.6, 0.8, 2.3, 0.1, "×bw"),
];
const FAR: [Param; 2] = [
    p("Frequency", "Frekans", 415.1, 1.0, 5000.0, 0.001, "MHz"),
    p("Power", "Güç", -30.0, -110.0, 10.0, 1.0, "dBm"),
];
const ADC: [Param; 3] = [
    p("Resolution", "Çözünürlük", 8.0, 2.0, 16.0, 1.0, "bit"),
    p("Sample rate", "Örnekleme hızı", 100.0, 1.0, 1000.0, 0.1, "MS/s"),
    p("Full scale", "Tam skala", 10.0, -30.0, 20.0, 1.0, "dBm"),
];
const PATH: [Param; 3] = [
    p("Distance", "Uzaklık", 10.0, 0.001, 400000.0, 0.0, "km"),
    p("Both antennas", "İki anten", 4.0, -20.0, 80.0, 1.0, "dBi"),
    p("Doppler shift", "Doppler kayması", 0.0, -10000.0, 10000.0, 10.0, "Hz"),
];
const ECHO: [Param; 3] = [
    p("Delay", "Gecikme", 2.0, 0.0, 10.0, 0.1, "÷bw"),
    p("Echo level", "Yansıma seviyesi", -3.0, -40.0, 0.0, 1.0, "dB"),
    p("Fading", "Sönümleme", 0.2, 0.0, 5.0, 0.1, "Hz"),
];

impl Type {
    pub const ALL: [Type; 12] = [
        Type::Lna,
        Type::Pa,
        Type::Att,
        Type::Coax,
        Type::Bpf,
        Type::Lpf,
        Type::Mixer,
        Type::Interferer,
        Type::Far,
        Type::Path,
        Type::Echo,
        Type::Adc,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Type::Lna => "LNA",
            Type::Pa => t("Power amplifier", "Güç yükselteci"),
            Type::Att => t("Attenuator", "Zayıflatıcı"),
            Type::Coax => t("RG-58 cable", "RG-58 kablo"),
            Type::Bpf => t("Band-pass filter", "Bant geçiren"),
            Type::Lpf => t("Low-pass filter", "Alçak geçiren"),
            Type::Mixer => t("Mixer", "Karıştırıcı"),
            Type::Interferer => t("Nearby signal", "Yakın parazit"),
            Type::Far => t("Distant signal", "Uzak sinyal"),
            Type::Adc => "ADC",
            Type::Path => t("Radio path", "Telsiz yolu"),
            Type::Echo => t("Echo", "Yansıma"),
        }
    }

    pub fn params(self) -> &'static [Param] {
        match self {
            Type::Lna => &LNA,
            Type::Pa => &PA,
            Type::Att => &ATT,
            Type::Coax => &COAX,
            Type::Bpf => &BPF,
            Type::Lpf => &LPF,
            Type::Mixer => &MIXER,
            Type::Interferer => &INTERFERER,
            Type::Far => &FAR,
            Type::Adc => &ADC,
            Type::Path => &PATH,
            Type::Echo => &ECHO,
        }
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Block {
    pub id: u64,
    pub ty: Type,
    pub on: bool,
    #[serde(deserialize_with = "settings")]
    pub p: [f64; 5],
}

/// Files from before 0.4 hold three settings; `tidy` fills in what is missing.
fn settings<'a, D: serde::Deserializer<'a>>(d: D) -> Result<[f64; 5], D::Error> {
    struct V;
    impl<'a> serde::de::Visitor<'a> for V {
        type Value = [f64; 5];
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("up to five numbers")
        }
        fn visit_seq<A: serde::de::SeqAccess<'a>>(self, mut s: A) -> Result<Self::Value, A::Error> {
            let mut v = [f64::NAN; 5];
            for x in &mut v {
                let Some(y) = s.next_element()? else { break };
                *x = y;
            }
            Ok(v)
        }
    }
    d.deserialize_tuple(5, V)
}

/// How an amplifier bends: softly as its IP3 says, then hard against its saturated output.
/// The second curve has no cubic part, so IM3 of small signals is left to the first. Its
/// steepness comes from a measured amplifier module, sold as TQP3M9037.
struct Bend {
    ip3: f64,
    /// Saturated output over gain, mW.
    top: f64,
}

impl Bend {
    /// Amplitude factor for a total input of `all` mW, and how much of a small signal next to
    /// `own` mW of it is mirrored to the other side.
    fn at(&self, own: f64, all: f64) -> (f64, f64) {
        let load = 1.0 + all * 2.0 / self.ip3;
        let u = all / load / self.top;
        let hard = 1.0 + u.powi(3);
        let m = own / self.ip3 / load + own * u * u / self.top / (load * load) / (2.0 * hard);
        (load.powf(-0.5) * hard.powf(-1.0 / 6.0), m)
    }
}

/// What a stage does on paper, in dB and dBm.
pub struct Spec {
    pub gain: f64,
    pub nf: f64,
    pub iip3: Option<f64>,
}

/// How far the input 1 dB compression point lies below the input IP3 where IP3 alone sets it.
pub const P1_BELOW_IP3: f64 = 8.9;
/// The input IP2 of every amplifier lies this far above its input IP3.
pub const IP2_ABOVE_IP3: f64 = 20.0;
/// LO power that leaks to the mixer output, dBm.
pub const LO_LEAK: f64 = -28.0;

/// Signals away from the channel the chain is tuned to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum What {
    Second,
    Third,
    Lo,
    Sum,
    Far,
}

impl What {
    pub fn name(self) -> &'static str {
        match self {
            What::Second => "2f",
            What::Third => "3f",
            What::Lo => "LO",
            What::Sum => "LO+f",
            What::Far => t("distant", "uzak"),
        }
    }

    /// Harmonics shape the carrier cycle; everything else adds to the envelope.
    pub fn harmonic(self) -> bool {
        matches!(self, What::Second | What::Third)
    }
}

#[derive(Clone)]
pub struct Zone {
    pub what: What,
    pub f_mhz: f64,
    pub iq: Arc<Vec<C>>,
}

/// Samples as the converter puts them out.
#[derive(Clone, Copy)]
pub struct Digital {
    pub rate_hz: f64,
    /// One step, and the largest value, in √mW.
    pub step: f64,
    pub max: f64,
}

/// The signal at one point of the chain.
#[derive(Clone)]
pub struct Node {
    pub iq: Arc<Vec<C>>,
    pub f_mhz: f64,
    /// A mixer has turned the band around.
    pub inv: bool,
    /// The stage in front of this point is past its 1 dB compression point, or clips.
    pub over: bool,
    /// Harmonics, mixer products and distant signals, strongest first.
    pub zones: Vec<Zone>,
    /// What the load on the stage in front of this point leaves of its power gain for noise.
    pub squeeze: f64,
    /// Set right behind a converter.
    pub adc: Option<Digital>,
}

fn mean(x: &[C]) -> f64 {
    x.iter().map(|z| z.norm_sqr()).sum::<f64>() / x.len() as f64
}

impl Zone {
    pub fn power(&self) -> f64 {
        mean(&self.iq)
    }
}

impl Node {
    /// Power of everything present, mW.
    pub fn total(&self) -> f64 {
        mean(&self.iq) + self.zones.iter().map(Zone::power).sum::<f64>()
    }

    /// Adds a signal: to the channel when it falls inside it, else as a zone of its own.
    fn put(&mut self, what: What, f_mhz: f64, iq: Vec<C>, fs: f64) {
        let off = (f_mhz - self.f_mhz) * 1e6;
        if off.abs() < 0.4 * fs {
            let k = (off * N as f64 / fs).round();
            for (i, (z, e)) in Arc::make_mut(&mut self.iq).iter_mut().zip(&iq).enumerate() {
                *z += e * C::from_polar(1.0, TAU * (k * i as f64 / N as f64).fract());
            }
        } else if let Some(z) = self.zones.iter_mut().find(|z| (z.f_mhz - f_mhz).abs() < 1e-6) {
            Arc::make_mut(&mut z.iq).iter_mut().zip(&iq).for_each(|(a, b)| *a += b);
        } else {
            self.zones.push(Zone { what, f_mhz, iq: Arc::new(iq) });
        }
    }

    /// Keeps the eight strongest zones above −150 dBm.
    fn tidy(&mut self) {
        let mut v: Vec<(f64, Zone)> = self.zones.drain(..).map(|z| (z.power(), z)).collect();
        v.retain(|(p, _)| *p > 1e-15);
        v.sort_by(|a, b| b.0.total_cmp(&a.0));
        self.zones = v.into_iter().take(8).map(|(_, z)| z).collect();
    }
}

impl Block {
    pub fn new(id: u64, ty: Type) -> Self {
        let mut v = [0.0; 5];
        for (a, b) in v.iter_mut().zip(ty.params()) {
            *a = b.def;
        }
        Block { id, ty, on: true, p: v }
    }

    /// Brings values from a file into the range of their sliders.
    pub fn tidy(&mut self) {
        let all = self.ty.params();
        if matches!(self.ty, Type::Lna | Type::Pa) && self.p[3].is_nan() {
            // without this setting the output stopped 3 dB below gain plus input IP3
            self.p[3] = self.p[0] + self.p[2];
        }
        for (v, p) in self.p.iter_mut().zip(all) {
            *v = if v.is_finite() { v.clamp(p.min, p.max) } else { p.def };
        }
        self.p[all.len()..].fill(0.0);
    }

    /// Loss at `f` MHz while the chain is tuned to `f0`; amplifiers and sources have none.
    fn loss(&self, f: f64, f0: f64, bw: f64) -> f64 {
        match self.ty {
            Type::Att => self.p[0],
            // RG-58: about 0.16 dB/m at 100 MHz, growing with the square root of frequency
            Type::Coax => 0.16 * (f / 100.0).sqrt() * self.p[0],
            // Butterworth responses; a real filter leaks in the end
            Type::Bpf => self.p[1] + db(1.0 + (2e6 * (f - f0) / (self.p[0] * bw)).powi(8)).min(70.0),
            Type::Lpf => self.p[1] + db(1.0 + (f / (self.p[0] * f0)).powf(2.0 * self.p[2])).min(80.0),
            Type::Mixer => self.p[1],
            // free space between the antennas; they cannot hand over more than was sent
            Type::Path => (32.45 + 20.0 * (f.max(1e-3) * self.p[0]).log10() - self.p[1]).max(0.0),
            _ => 0.0,
        }
    }

    pub fn spec(&self, f_mhz: f64) -> Spec {
        match self.ty {
            Type::Lna | Type::Pa => Spec { gain: self.p[0], nf: self.p[1], iip3: Some(self.p[2]) },
            Type::Adc => Spec { gain: 0.0, nf: db(1.0 + self.step_noise() / kt()), iip3: None },
            _ => {
                let l = self.loss(f_mhz, f_mhz, 1.0);
                Spec { gain: -l, nf: l, iip3: None }
            }
        }
    }

    /// Quantisation noise of the converter, mW/Hz: 6.02 dB less per bit, spread up to half the sample rate.
    fn step_noise(&self) -> f64 {
        lin(self.p[2]) * 2.0 / 3.0 * 4f64.powf(-self.p[0]) / (self.p[1] * 5e5)
    }

    /// The input level this stage cannot take, dBm: 1 dB compression or full scale.
    pub fn limit(&self) -> Option<f64> {
        match self.ty {
            Type::Lna | Type::Pa => {
                let bend = self.bend();
                let (mut lo, mut hi) = (-100.0, self.p[2]);
                for _ in 0..40 {
                    let x = (lo + hi) / 2.0;
                    if 2.0 * db(bend.at(0.0, lin(x)).0) < -1.0 { hi = x } else { lo = x }
                }
                Some(lo)
            }
            Type::Adc => Some(self.p[2]),
            _ => None,
        }
    }

    fn bend(&self) -> Bend {
        Bend { ip3: lin(self.p[2]), top: lin(self.p[3] - self.p[0]) }
    }

    /// Where a signal at `f` MHz comes out.
    pub fn moves_to(&self, f: f64) -> f64 {
        match self.ty {
            Type::Mixer => (self.p[0] - f).abs(),
            Type::Adc => (f - (f / self.p[1]).round() * self.p[1]).abs(),
            _ => f,
        }
    }

    fn apply(&self, nd: &mut Node, sig: &Signal, d: &mut Dsp) {
        let (n, fs, f0) = (N as f64, sig.fs, nd.f_mhz);
        let spec = self.spec(f0);
        nd.over = false;
        nd.squeeze = 1.0;
        nd.adc = None;
        match self.ty {
            Type::Interferer => {
                let k = ((sig.ctr + self.p[1] * sig.bw).min(0.39 * fs) * n / fs).round();
                let a = lin(self.p[0]).sqrt();
                for (i, z) in Arc::make_mut(&mut nd.iq).iter_mut().enumerate() {
                    *z += C::from_polar(a, TAU * k * i as f64 / n);
                }
                return;
            }
            Type::Far => {
                nd.put(What::Far, self.p[0], vec![C::new(lin(self.p[1]).sqrt(), 0.0); N], fs);
                return;
            }
            Type::Lna | Type::Pa => {
                self.amplify(nd, &spec, fs, d);
                return;
            }
            Type::Adc => {
                self.digitise(nd, fs, d);
                return;
            }
            Type::Echo => {
                self.echo(nd, sig, d);
                return;
            }
            _ => {}
        }
        for z in &mut nd.zones {
            let a = lin(-self.loss(z.f_mhz, f0, sig.bw)).sqrt();
            Arc::make_mut(&mut z.iq).iter_mut().for_each(|v| *v *= a);
        }
        let x = Arc::make_mut(&mut nd.iq);
        if self.ty == Type::Bpf {
            // zero-phase shape inside the channel; thermal noise comes back where the filter absorbs
            let c = if nd.inv { -sig.ctr } else { sig.ctr };
            let q = (kt() * fs * n / 2.0).sqrt();
            d.fft(x);
            for (k, z) in x.iter_mut().enumerate() {
                let f = signed(k) * fs / n - c;
                let h2 = lin(spec.gain) / (1.0 + (2.0 * f / (self.p[0] * sig.bw)).powi(8));
                *z = *z * h2.sqrt() + d.rng.gauss() * (q * (1.0 - h2).sqrt());
            }
            d.ifft(x);
        } else {
            d.add_noise(x, kt() * fs * (lin(spec.nf) - 1.0));
            let a = lin(spec.gain).sqrt();
            x.iter_mut().for_each(|z| *z *= a);
        }
        if self.ty == Type::Mixer {
            self.convert(nd, fs, d);
        }
        if self.ty == Type::Path && self.p[2] != 0.0 {
            // what moves out of the band is gone; noise comes in from the other side
            let x = Arc::make_mut(&mut nd.iq);
            let k = (self.p[2] * n / fs).round() as i64;
            let q = (kt() * fs * n / 2.0).sqrt();
            d.fft(x);
            let half = N as i64 / 2;
            let y = (0..N as i64).map(|i| {
                let from = if i < half { i } else { i - N as i64 } - k;
                let inside = (-half..half).contains(&from);
                if inside { x[from.rem_euclid(N as i64) as usize] } else { d.rng.gauss() * q }
            });
            let y: Vec<C> = y.collect();
            x.copy_from_slice(&y);
            d.ifft(x);
        }
        nd.tidy();
    }

    /// Gain, soft compression by everything present, and harmonics of the channel.
    fn amplify(&self, nd: &mut Node, spec: &Spec, fs: f64, d: &mut Dsp) {
        let iip3 = spec.iip3.unwrap_or(99.0);
        let (g, ip3, ip2) = (lin(spec.gain).sqrt(), lin(iip3), lin(iip3 + IP2_ABOVE_IP3));
        let x = Arc::make_mut(&mut nd.iq);
        d.add_noise(x, kt() * fs * (lin(spec.nf) - 1.0));
        // a strong signal elsewhere presses twice as hard on this one as it does on itself
        let mut press = vec![0.0; N];
        for z in &nd.zones {
            press.iter_mut().zip(z.iq.iter()).for_each(|(p, e)| *p += 2.0 * e.norm_sqr());
        }
        let total = mean(x) + press.iter().sum::<f64>() / 2.0 / N as f64;
        nd.over = self.limit().is_some_and(|l| db(total) > l);
        let bend = self.bend();
        let mut kept = 0.0;
        let (mut h2, mut h3) = (Vec::with_capacity(N), Vec::with_capacity(N));
        for (z, p) in x.iter_mut().zip(&mut press) {
            // a strong signal in the channel also mirrors part of the noise to its other side
            let (s, m) = bend.at(z.norm_sqr(), z.norm_sqr() + *p);
            kept += s * s * ((1.0 - m).powi(2) + m * m);
            let v = *z * s;
            *z = v * g;
            *p = s * g;
            h2.push(v * v * (g / (2.0 * ip2.sqrt())));
            h3.push(v * v * v * (-g / (3.0 * ip3)));
        }
        nd.squeeze = kept / N as f64;
        for z in &mut nd.zones {
            Arc::make_mut(&mut z.iq).iter_mut().zip(&press).for_each(|(e, s)| *e *= *s);
        }
        nd.put(What::Second, 2.0 * nd.f_mhz, h2, fs);
        nd.put(What::Third, 3.0 * nd.f_mhz, h3, fs);
        nd.tidy();
    }

    /// A second, later copy of everything. Its phase turns with time, so the notches wander.
    fn echo(&self, nd: &mut Node, sig: &Signal, d: &mut Dsp) {
        let (tau, a) = (self.p[0] / sig.bw, lin(self.p[1]).sqrt());
        let turn = TAU * (self.p[2] * d.time).fract();
        // frequencies count from the carrier, whose own phase is part of `turn`
        let h = |f: f64| C::ONE + C::from_polar(a, turn - TAU * (f * tau).fract());
        let x = Arc::make_mut(&mut nd.iq);
        d.fft(x);
        for (k, z) in x.iter_mut().enumerate() {
            let f = signed(k) * sig.fs / N as f64;
            *z *= h(if nd.inv { -f } else { f });
        }
        d.ifft(x);
        for z in &mut nd.zones {
            let g = h((z.f_mhz - nd.f_mhz) * 1e6);
            Arc::make_mut(&mut z.iq).iter_mut().for_each(|v| *v *= g);
        }
    }

    /// Clipping, sampling and rounding. Rounding is treated as white noise.
    fn digitise(&self, nd: &mut Node, fs: f64, d: &mut Dsp) {
        let (rate, full) = (self.p[1], lin(self.p[2]));
        let mut all: Vec<f64> = nd.iq.iter().map(|z| z.norm_sqr()).collect();
        for z in &nd.zones {
            all.iter_mut().zip(z.iq.iter()).for_each(|(p, e)| *p += 2.0 * e.norm_sqr());
        }
        nd.over = all.iter().filter(|p| **p > full).count() > N / 1000;
        // what is left of the fundamental when a sine is cut off at full scale
        for p in &mut all {
            let r = (full / *p).sqrt();
            *p = if r < 1.0 { FRAC_2_PI * (r.asin() + r * (1.0 - r * r).sqrt()) } else { 1.0 };
        }
        nd.squeeze = all.iter().map(|s| s * s).sum::<f64>() / N as f64;
        let old = std::mem::take(&mut nd.zones);
        let cut = |iq: &[C]| -> Vec<C> { iq.iter().zip(&all).map(|(z, s)| z * s).collect() };
        // a signal below the nearest multiple of the sample rate comes out reversed
        let fold = |f: f64, iq: &[C]| {
            let iq = cut(iq);
            if f < (f / rate).round() * rate { iq.iter().map(|z| z.conj()).collect() } else { iq }
        };
        let f = nd.f_mhz;
        if f < (f / rate).round() * rate {
            nd.inv = !nd.inv;
        }
        let x = fold(f, &nd.iq);
        nd.f_mhz = self.moves_to(f);
        // sampled spectra repeat; the copies that reach into this band add up here
        let mut sum = x.clone();
        let reach = (0.5 * fs / 1e6 / rate + 2.0 * nd.f_mhz / rate).ceil() as i32;
        for m in -reach..=reach {
            let m = f64::from(m) * rate;
            for (off, mirror) in [(m, false), (m - 2.0 * nd.f_mhz, true)] {
                if (m == 0.0 && !mirror) || off.abs() * 1e6 >= 0.45 * fs {
                    continue;
                }
                let k = (off * 1e6 * N as f64 / fs).round();
                for (i, (s, z)) in sum.iter_mut().zip(&x).enumerate() {
                    let z = if mirror { z.conj() } else { *z };
                    *s += z * C::from_polar(1.0, TAU * (k * i as f64 / N as f64).fract());
                }
            }
        }
        d.add_noise(&mut sum, self.step_noise() * fs);
        nd.iq = Arc::new(sum);
        for z in old {
            nd.put(z.what, self.moves_to(z.f_mhz), fold(z.f_mhz, &z.iq), fs);
        }
        nd.tidy();
        let max = full.sqrt();
        nd.adc = Some(Digital { rate_hz: rate * 1e6, step: 2.0 * max / 2f64.powf(self.p[0]), max });
    }

    /// Frequency conversion; the conversion loss has been applied already.
    fn convert(&self, nd: &mut Node, fs: f64, d: &mut Dsp) {
        let (lo, f, n) = (self.p[0], nd.f_mhz, N as f64);
        let old = std::mem::take(&mut nd.zones);
        let mut sum = nd.iq.to_vec();
        // with the LO on top, the band comes out reversed
        if lo > f {
            Arc::make_mut(&mut nd.iq).iter_mut().for_each(|z| *z = z.conj());
            nd.inv = !nd.inv;
        }
        nd.f_mhz = (lo - f).abs();
        for z in old {
            let flip = lo > z.f_mhz;
            let iq = z.iq.iter().map(|v| if flip { v.conj() } else { *v }).collect();
            nd.put(z.what, (lo - z.f_mhz).abs(), iq, fs);
        }
        // phase noise falling as 1/f²
        let l = lin(self.p[2]);
        let mut ph = vec![C::ZERO; N];
        for (k, z) in ph.iter_mut().enumerate().skip(1) {
            let f = signed(k) * fs / n;
            *z = d.rng.gauss() * (l * (1e4 / f).powi(2) * fs * n / 2.0).sqrt();
        }
        d.ifft(&mut ph);
        // everything the mixer puts out carries the flaws of its LO
        let spurs = self.spurs(fs);
        let osc: Vec<C> = ph.iter().zip(spurs).map(|(p, s)| s * C::from_polar(1.0, SQRT_2 * p.re)).collect();
        let with = |x: &mut Vec<C>| x.iter_mut().zip(&osc).for_each(|(z, o)| *z *= o);
        with(Arc::make_mut(&mut nd.iq));
        with(&mut sum);
        nd.put(What::Sum, lo + f, sum, fs);
        let a = lin(LO_LEAK).sqrt();
        nd.put(What::Lo, lo, osc.iter().map(|o| o * a).collect(), fs);
    }

    /// The LO of a mixer whose phase swings at one steady rate: pairs of lines around it.
    /// Pairs that do not fit into the calculated band are left out.
    fn spurs(&self, fs: f64) -> Vec<C> {
        if self.p[3] <= NO_SPURS {
            return vec![C::ONE; N];
        }
        // swing b with J1(b)/J0(b) at the wanted level, then the first Bessel functions of it
        let r = lin(self.p[3]).sqrt();
        let b = 2.0 * r / (1.0 + r * r / 2.0);
        let j0 = 1.0 - b.powi(2) / 4.0 + b.powi(4) / 64.0;
        let j1 = b / 2.0 - b.powi(3) / 16.0;
        let j2 = b.powi(2) / 8.0 - b.powi(4) / 96.0;
        let step = (self.p[4] * 1e3 * N as f64 / fs).round();
        let fits = |k: f64| k * step < 0.5 * N as f64;
        let wave = |i: usize, k: f64| if fits(k) { 2.0 * (TAU * (k * step * i as f64 / N as f64).fract()).cos() } else { 0.0 };
        (0..N).map(|i| C::new(j0 - j2 * wave(i, 2.0), j1 * wave(i, 1.0))).collect()
    }
}

/// Soft limiter: cubic for small signals (set by IP3), constant output for large ones.
pub fn saturate(x: &mut [C], gain: f64, iip3: f64) {
    let (a, k) = (lin(gain).sqrt(), 2.0 / lin(iip3));
    for z in x {
        *z *= a / (1.0 + z.norm_sqr() * k).sqrt();
    }
}

#[derive(Clone, Default)]
pub struct Frame {
    /// Its `iq` is empty: the modulator output is in `nodes[0]`.
    pub sig: Signal,
    /// `nodes[0]` is the modulator output, `nodes[i + 1]` the output of stage `i`.
    pub nodes: Vec<Node>,
}

pub fn run(src: &Source, chain: &[Block], d: &mut Dsp) -> Frame {
    let mut sig = src.generate(d);
    let iq = Arc::new(std::mem::take(&mut sig.iq));
    let mut nodes = vec![Node { iq, f_mhz: src.fc_mhz, inv: false, over: false, zones: vec![], squeeze: 1.0, adc: None }];
    for b in chain {
        let mut nd = nodes[nodes.len() - 1].clone();
        nd.over = false;
        nd.squeeze = 1.0;
        if b.on {
            b.apply(&mut nd, &sig, d);
        }
        nodes.push(nd);
    }
    Frame { sig, nodes }
}

/// The chain on paper.
pub struct Plan {
    pub gain: f64,
    /// Noise figure of the chain together with the analyser (Friis), dB.
    pub nf: f64,
}

pub fn plan(src: &Source, chain: &[Block]) -> Plan {
    let mut f_mhz = src.fc_mhz;
    let (mut gain, mut f) = (0.0, 1.0);
    for b in chain.iter().filter(|b| b.on) {
        let s = b.spec(f_mhz);
        f += (lin(s.nf) - 1.0) / lin(gain);
        gain += s.gain;
        f_mhz = b.moves_to(f_mhz);
    }
    Plan { gain, nf: db(f + (lin(SA_NF) - 1.0) / lin(gain)) }
}

/// Levels within the channel width at one point of the chain.
#[derive(Clone, Copy)]
pub struct Level {
    /// Powers in mW.
    pub signal: f64,
    pub noise: f64,
    /// Everything present, in the channel or not.
    pub total: f64,
    /// Where the output of this stage stops growing, dBm.
    pub limit: Option<f64>,
}

/// One entry for every point of the chain, and one for the analyser with its own noise.
pub fn levels(chain: &[Block], fr: &Frame, d: &mut Dsp) -> Vec<Level> {
    let (bw, fs) = (fr.sig.bw, fr.sig.fs);
    let (mut gain, mut f) = (0.0, 1.0);
    let mut out = vec![];
    for (i, nd) in fr.nodes.iter().enumerate() {
        let mut limit = None;
        if let Some(b) = i.checked_sub(1).and_then(|i| chain.get(i)).filter(|b| b.on) {
            let s = b.spec(fr.nodes[i - 1].f_mhz);
            f += (lin(s.nf) - 1.0) / lin(gain);
            gain += s.gain + db(nd.squeeze);
            limit = b.limit().map(|l| l + s.gain - if b.ty == Type::Adc { 0.0 } else { 1.0 });
        }
        let noise = kt() * bw * f * lin(gain);
        let mut x = nd.iq.to_vec();
        d.fft(&mut x);
        let c = if nd.inv { -fr.sig.ctr } else { fr.sig.ctr };
        let inside = |k: usize| (signed(k) * fs / N as f64 - c).abs() <= bw / 2.0;
        let sum: f64 = x.iter().enumerate().filter(|(k, _)| inside(*k)).map(|(_, z)| z.norm_sqr()).sum();
        let signal = sum / (N as f64).powi(2) - noise;
        out.push(Level { signal, noise, total: nd.total(), limit });
    }
    if let Some(end) = out.last().copied() {
        let noise = end.noise + kt() * bw * (lin(SA_NF) - 1.0);
        out.push(Level { noise, limit: Some(SA_IP3 - P1_BELOW_IP3), ..end });
    }
    out
}
