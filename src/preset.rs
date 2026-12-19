//! Ready-made experiments.

use crate::chain::{Block, Type};
use crate::lang::t;
use crate::signal::{Kind, Source};

type Stage = (Type, bool, &'static [(usize, f64)]);

pub struct Preset {
    name: (&'static str, &'static str),
    text: (&'static str, &'static str),
    src: fn() -> Source,
    /// Equipment, whether it is in line, and settings that differ from the defaults.
    chain: &'static [Stage],
    /// Opens with the wideband view.
    pub wide: bool,
}

fn src(kind: Kind, dbm: f64) -> Source {
    Source { kind, dbm, ..Default::default() }
}

pub const ALL: [Preset; 10] = [
    Preset {
        name: ("The AM envelope", "AM zarfı"),
        text: (
            "On the oscilloscope the envelope follows the sound; the spectrum shows two sidebands. Select the modulator and set the depth to 100%: the envelope touches zero and the sidebands rise to 6 dB below the carrier.",
            "Osiloskopta zarf sesin şeklini izler, spektrumda iki yan bant vardır. Modülatörü seçip derinliği %100 yap: zarf sıfıra değer, yan bantlar taşıyıcının 6 dB altına çıkar.",
        ),
        src: || src(Kind::Am, -20.0),
        chain: &[],
        wide: false,
    },
    Preset {
        name: ("The vanishing FM carrier", "FM’de kaybolan taşıyıcı"),
        text: (
            "With a 1 kHz tone and 2.4 kHz deviation the modulation index is very close to 2.405, and the carrier all but disappears. The envelope stays flat. Change the deviation and the carrier returns.",
            "Ses 1 kHz, sapma 2,4 kHz: modülasyon indeksi 2,405’e çok yakın, taşıyıcı neredeyse yok. Osiloskopta zarf düz kalır. Sapmayı değiştir, taşıyıcı geri gelir.",
        ),
        src: || src(Kind::Fm, -30.0),
        chain: &[],
        wide: false,
    },
    Preset {
        name: ("Lifting a weak signal with an LNA", "Zayıf sinyali LNA ile çıkarmak"),
        text: (
            "A QPSK signal at −105 dBm. Without the LNA it lies under the analyser’s own noise. Switch the LNA out and in, and watch the signal rise from the floor.",
            "QPSK sinyali −105 dBm. LNA kapalıyken analizörün kendi gürültüsünün altında kalır. LNA’yı aç/kapa yap: sinyal tabandan çıkar.",
        ),
        src: || src(Kind::Qpsk, -105.0),
        chain: &[(Type::Lna, true, &[(0, 25.0)])],
        wide: false,
    },
    Preset {
        name: ("LNA before or after the cable?", "LNA önde mi, kabloda mı?"),
        text: (
            "Cable loss ahead of the LNA adds directly to the noise figure. Drag the LNA in front of the cable, then click the last stage and compare the noise figure.",
            "Kablo kaybı LNA’dan önce gelince doğrudan gürültü sayısına eklenir. LNA’yı sürükleyip kablonun önüne al, sonra son kata tıklayıp gürültü sayısını karşılaştır.",
        ),
        src: || src(Kind::Qpsk, -100.0),
        chain: &[(Type::Coax, true, &[(0, 30.0)]), (Type::Lna, true, &[(0, 25.0)])],
        wide: false,
    },
    Preset {
        name: ("An overdriven amplifier", "Aşırı sürülen yükselteç"),
        text: (
            "Compression flattens the peaks on the oscilloscope and raises shoulders that spill into the neighbouring channels. Lower the modulator level by 10 dB and both recover.",
            "Yükselteç sıkışınca osiloskopta tepeler ezilir, spektrumda komşu kanallara yayılan omuzlar çıkar. Modülatör seviyesini 10 dB düşür, ikisi de düzelir.",
        ),
        src: || src(Kind::Qam16, 0.0),
        chain: &[(Type::Pa, true, &[]), (Type::Att, true, &[(0, 30.0)])],
        wide: false,
    },
    Preset {
        name: ("IM3 with two tones", "İki tonda IM3"),
        text: (
            "Raise the level by 1 dB: the tones grow by 1 dB, the IM3 products by 3 dB. An attenuator in front does the opposite.",
            "Seviyeyi 1 dB artırınca tonlar 1 dB, IM3 ürünleri 3 dB yükselir. Önüne zayıflatıcı koymak tersini yapar.",
        ),
        src: || src(Kind::TwoTone, -30.0),
        chain: &[(Type::Lna, true, &[(2, -12.0)])],
        wide: false,
    },
    Preset {
        name: ("Harmonics and the low-pass filter", "Harmonikler ve alçak geçiren süzgeç"),
        text: (
            "A transmitter output stage. The amplifier bends the sine, which puts lines at 2f and 3f. Switch the low-pass filter in: the harmonics drop and the carrier cycle turns back into a clean sine.",
            "Bir verici çıkış katı. Yükselteç sinüsü bozar, 2f ve 3f’te çizgiler belirir. Alçak geçiren süzgeci devreye al: harmonikler düşer, taşıyıcı çevrimi yeniden düzgün sinüs olur.",
        ),
        src: || Source { fc_mhz: 14.2, ..src(Kind::Cw, 4.0) },
        chain: &[(Type::Pa, true, &[]), (Type::Att, true, &[(0, 30.0)]), (Type::Lpf, false, &[(2, 7.0)])],
        wide: true,
    },
    Preset {
        name: ("A band reversed by the mixer", "Karıştırıcıda ters dönen bant"),
        text: (
            "The LO is above the signal, so USB comes out as LSB at the intermediate frequency. The envelope keeps its shape; only the carrier slows down. Move the LO below the signal and the band turns back.",
            "LO sinyalin üstünde olduğu için USB, ara frekansta LSB’ye döner. Osiloskopta zarf aynı kalır, yalnız taşıyıcı yavaşlar. LO’yu sinyalin altına al, bant düzelir.",
        ),
        src: || Source { fc_mhz: 14.2, ..src(Kind::Ssb, -20.0) },
        chain: &[(Type::Mixer, true, &[(0, 23.0), (2, -100.0)]), (Type::Lpf, true, &[(2, 9.0)])],
        wide: false,
    },
    Preset {
        name: ("The image frequency", "Ayna frekansı"),
        text: (
            "The LO is at 425 MHz. The wanted 435 MHz and a distant signal at 415.1 MHz both land near 10 MHz, so the distant one appears inside the channel. Switch in the band-pass filter ahead of the mixer and it goes away.",
            "LO 425 MHz’te. İstenen 435 MHz ile 415,1 MHz’teki uzak sinyalin ikisi de 10 MHz’in yanına düşer, uzak sinyal kanalın içinde belirir. Karıştırıcıdan önceki bant geçiren süzgeci devreye al, kaybolur.",
        ),
        src: || src(Kind::Qpsk, -50.0),
        chain: &[
            (Type::Far, true, &[(0, 415.1), (1, -50.0)]),
            (Type::Bpf, false, &[(0, 3.0)]),
            (Type::Mixer, true, &[]),
            (Type::Lpf, true, &[(2, 9.0)]),
        ],
        wide: false,
    },
    Preset {
        name: ("A strong neighbour and a filter", "Güçlü komşu ve süzgeç"),
        text: (
            "The neighbour drives the LNA into compression, and the weak signal in the middle loses gain with it. Select the band-pass filter and switch it in: the neighbour shrinks and the signal rises.",
            "Komşu sinyal LNA’yı sıkıştırır, ortadaki zayıf sinyalin kazancı da düşer. Kapalı duran süzgeci seçip devreye al: komşu zayıflar, sinyal yükselir.",
        ),
        src: || src(Kind::Qpsk, -62.0),
        chain: &[
            (Type::Interferer, true, &[(0, -18.0)]),
            (Type::Bpf, false, &[]),
            (Type::Lna, true, &[(0, 25.0), (2, -20.0)]),
        ],
        wide: false,
    },
];

impl Preset {
    pub fn name(&self) -> &'static str {
        t(self.name.0, self.name.1)
    }

    pub fn text(&self) -> &'static str {
        t(self.text.0, self.text.1)
    }

    pub fn build(&self, mut id: impl FnMut() -> u64) -> (Source, Vec<Block>) {
        let chain = self.chain.iter().map(|(ty, on, set)| {
            let mut b = Block::new(id(), *ty);
            b.on = *on;
            set.iter().for_each(|(i, v)| b.p[*i] = *v);
            b
        });
        ((self.src)(), chain.collect())
    }
}
