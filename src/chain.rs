//! The equipment in the measurement chain.

use std::f64::consts::{SQRT_2, TAU};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::dsp::{Dsp, signed};
use crate::lang::t;
use crate::measure::SA_NF;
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
}

/// An adjustable value. Unit `×bw` is a multiple of the channel width, `×f` of the signal frequency.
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

const LNA: [Param; 3] = [
    p("Gain", "Kazanç", 20.0, 0.0, 40.0, 1.0, "dB"),
    p("Noise figure", "Gürültü sayısı", 0.8, 0.2, 8.0, 0.1, "dB"),
    p("Input IP3", "Giriş IP3", -5.0, -30.0, 30.0, 1.0, "dBm"),
];
const PA: [Param; 3] = [
    p("Gain", "Kazanç", 30.0, 0.0, 45.0, 1.0, "dB"),
    p("Noise figure", "Gürültü sayısı", 6.0, 1.0, 12.0, 0.5, "dB"),
    p("Input IP3", "Giriş IP3", 8.0, -20.0, 30.0, 1.0, "dBm"),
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
const MIXER: [Param; 3] = [
    p("LO frequency", "LO frekansı", 425.0, 1.0, 2500.0, 1.0, "MHz"),
    p("Conversion loss", "Çevrim kaybı", 7.0, 0.0, 12.0, 0.5, "dB"),
    p("Phase noise at 10 kHz", "Faz gürültüsü, 10 kHz", -95.0, -130.0, -50.0, 1.0, "dBc/Hz"),
];
const INTERFERER: [Param; 2] = [
    p("Power", "Güç", -30.0, -110.0, 10.0, 1.0, "dBm"),
    p("Offset", "Uzaklık", 1.6, 0.8, 2.3, 0.1, "×bw"),
];
const FAR: [Param; 2] = [
    p("Frequency", "Frekans", 415.1, 1.0, 5000.0, 0.1, "MHz"),
    p("Power", "Güç", -30.0, -110.0, 10.0, 1.0, "dBm"),
];

impl Type {
    pub const ALL: [Type; 9] = [
        Type::Lna,
        Type::Pa,
        Type::Att,
        Type::Coax,
        Type::Bpf,
        Type::Lpf,
        Type::Mixer,
        Type::Interferer,
        Type::Far,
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
        }
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Block {
    pub id: u64,
    pub ty: Type,
    pub on: bool,
    pub p: [f64; 3],
}

/// What a stage does on paper, in dB and dBm.
pub struct Spec {
    pub gain: f64,
    pub nf: f64,
    pub iip3: Option<f64>,
}

/// How far the input 1 dB compression point lies below the input IP3 in this model.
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

/// The signal at one point of the chain.
#[derive(Clone)]
pub struct Node {
    pub iq: Arc<Vec<C>>,
    pub f_mhz: f64,
    /// A mixer has turned the band around.
    pub inv: bool,
    /// The stage in front of this point is past its 1 dB compression point.
    pub over: bool,
    /// Harmonics, mixer products and distant signals, strongest first.
    pub zones: Vec<Zone>,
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
        let mut v = [0.0; 3];
        for (a, b) in v.iter_mut().zip(ty.params()) {
            *a = b.def;
        }
        Block { id, ty, on: true, p: v }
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
            _ => 0.0,
        }
    }

    pub fn spec(&self, f_mhz: f64) -> Spec {
        match self.ty {
            Type::Lna | Type::Pa => Spec { gain: self.p[0], nf: self.p[1], iip3: Some(self.p[2]) },
            _ => {
                let l = self.loss(f_mhz, f_mhz, 1.0);
                Spec { gain: -l, nf: l, iip3: None }
            }
        }
    }

    fn apply(&self, nd: &mut Node, sig: &Signal, d: &mut Dsp) {
        let (n, fs, f0) = (N as f64, sig.fs, nd.f_mhz);
        let spec = self.spec(f0);
        nd.over = false;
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
        nd.over = db(total) > iip3 - P1_BELOW_IP3;
        let (mut h2, mut h3) = (Vec::with_capacity(N), Vec::with_capacity(N));
        for (z, p) in x.iter_mut().zip(&mut press) {
            let s = 1.0 / (1.0 + (z.norm_sqr() + *p) * 2.0 / ip3).sqrt();
            let v = *z * s;
            *z = v * g;
            *p = s * g;
            h2.push(v * v * (g / (2.0 * ip2.sqrt())));
            h3.push(v * v * v * (-g / (3.0 * ip3)));
        }
        for z in &mut nd.zones {
            Arc::make_mut(&mut z.iq).iter_mut().zip(&press).for_each(|(e, s)| *e *= *s);
        }
        nd.put(What::Second, 2.0 * nd.f_mhz, h2, fs);
        nd.put(What::Third, 3.0 * nd.f_mhz, h3, fs);
        nd.tidy();
    }

    /// Frequency conversion; the conversion loss has been applied already.
    fn convert(&self, nd: &mut Node, fs: f64, d: &mut Dsp) {
        let (lo, f, n) = (self.p[0], nd.f_mhz, N as f64);
        let old = std::mem::take(&mut nd.zones);
        let sum = nd.iq.to_vec();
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
        for (z, p) in Arc::make_mut(&mut nd.iq).iter_mut().zip(&ph) {
            *z *= C::from_polar(1.0, SQRT_2 * p.re);
        }
        nd.put(What::Sum, lo + f, sum, fs);
        nd.put(What::Lo, lo, vec![C::new(lin(LO_LEAK).sqrt(), 0.0); N], fs);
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
    let mut nodes = vec![Node { iq, f_mhz: src.fc_mhz, inv: false, over: false, zones: vec![] }];
    for b in chain {
        let mut nd = nodes[nodes.len() - 1].clone();
        nd.over = false;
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
        if b.ty == Type::Mixer {
            f_mhz = (b.p[0] - f_mhz).abs();
        }
    }
    Plan { gain, nf: db(f + (lin(SA_NF) - 1.0) / lin(gain)) }
}
