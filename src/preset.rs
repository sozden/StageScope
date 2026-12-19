//! Ready-made experiments.

use crate::chain::{Block, Type};
use crate::lang::t;
use crate::signal::{Kind, Source};

type Stage = (Type, bool, &'static [(usize, f64)]);

pub struct Preset {
    pub name: (&'static str, &'static str),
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

pub const ALL: [Preset; 18] = [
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
    Preset {
        name: ("Listening to a weak voice", "Zayıf konuşmayı dinlemek"),
        text: (
            "An SSB voice at −112 dBm. Press Listen on the right: the voice is buried in hiss. Switch the LNA in and it comes out clearly. The Levels view shows why.",
            "−112 dBm’de SSB konuşma. Sağdaki Dinle’ye bas: ses hışırtıya gömülü. LNA’yı devreye al, ses ortaya çıkar. Nedenini Seviyeler görünümü gösterir.",
        ),
        src: || Source { fc_mhz: 14.2, ..src(Kind::Ssb, -112.0) },
        chain: &[(Type::Lna, false, &[(0, 25.0)])],
        wide: false,
    },
    Preset {
        name: ("Aliasing in the ADC", "ADC’de katlanma"),
        text: (
            "The ADC takes 40 million samples a second, so it cannot tell 25.82 MHz from 14.18 MHz. The distant signal folds into the channel. Switch in the low-pass filter ahead of the ADC and it goes away.",
            "ADC saniyede 40 milyon örnek alır, bu yüzden 25,82 MHz ile 14,18 MHz’i ayıramaz. Uzak sinyal katlanıp kanalın içine düşer. ADC’den önceki alçak geçiren süzgeci devreye al, kaybolur.",
        ),
        src: || Source { fc_mhz: 14.2, ..src(Kind::Qpsk, -20.0) },
        chain: &[
            (Type::Far, true, &[(0, 25.82), (1, -20.0)]),
            (Type::Lpf, false, &[(0, 1.2), (2, 9.0)]),
            (Type::Adc, true, &[(0, 12.0), (1, 40.0), (2, 0.0)]),
        ],
        wide: false,
    },
    Preset {
        name: ("How many bits are enough?", "Kaç bit yeter?"),
        text: (
            "With 4 bits the rounding noise of the ADC spoils a 64-QAM signal. Each extra bit lowers the noise by 6 dB. Then raise the modulator level until the ADC clips. Zoom to the carrier to see the steps.",
            "4 bitte ADC’nin yuvarlama gürültüsü 64-QAM sinyalini bozar. Her ek bit gürültüyü 6 dB düşürür. Sonra modülatör seviyesini ADC kırpana kadar yükselt. Basamakları görmek için taşıyıcıya yaklaş.",
        ),
        src: || Source { fc_mhz: 3.5, ..src(Kind::Qam64, -14.0) },
        chain: &[(Type::Adc, true, &[(0, 4.0), (1, 20.0), (2, 0.0)])],
        wide: false,
    },
    Preset {
        name: ("Key clicks", "Mors tıkırtısı"),
        text: (
            "The transmitter is keyed with hard edges, and the clicks spread far beyond the signal. Select the modulator and raise the rise time to 5 ms: the spectrum narrows at once. Listen to both.",
            "Verici sert kenarlarla anahtarlanıyor, tıkırtılar sinyalin çok ötesine yayılıyor. Modülatörü seçip yükselme süresini 5 ms yap: spektrum hemen daralır. İkisini de dinle.",
        ),
        src: || Source { fc_mhz: 7.03, rise_ms: 0.0, ..src(Kind::Morse, -40.0) },
        chain: &[],
        wide: false,
    },
    Preset {
        name: ("FT8 under the noise", "Gürültünün altında FT8"),
        text: (
            "In the 2500 Hz of a voice channel this signal lies 12 dB below the noise. Yet it is only 50 Hz wide, so a narrow RBW still finds it. Open the waterfall to see the tones step, and listen: the ear has a harder time.",
            "Bu sinyal 2500 Hz’lik ses kanalında gürültünün 12 dB altında. Ama yalnız 50 Hz geniş, bu yüzden dar RBW onu yine bulur. Tonların adımlarını görmek için şelaleyi aç, sonra dinle: kulağın işi daha zor.",
        ),
        src: || Source { fc_mhz: 14.074, ..src(Kind::Ft8, -128.0) },
        chain: &[],
        wide: false,
    },
    Preset {
        name: ("Echoes: OFDM against QPSK", "Yansıma: OFDM ve QPSK"),
        text: (
            "A reflection arrives a little later and cuts wandering notches into the channel. OFDM corrects each subcarrier on its own and stays readable. Select the modulator and change to QPSK: the constellation falls apart.",
            "Biraz geç gelen yansıma kanalda gezinen çukurlar açar. OFDM her alt taşıyıcıyı ayrı düzeltir ve okunur kalır. Modülatörü seçip QPSK’ya geç: takımyıldız dağılır.",
        ),
        src: || src(Kind::Ofdm, -20.0),
        chain: &[(Type::Echo, true, &[])],
        wide: false,
    },
    Preset {
        name: ("SSB up to QO-100", "QO-100’e SSB çıkışı"),
        text: (
            "Two watts on 2400.25 MHz, a dish with 24 dBi, and 38 600 km to the satellite: the path takes 192 dB. The Levels view follows the signal down to the receiver in orbit. Antenna figures are round numbers.",
            "2400,25 MHz’te iki watt, 24 dBi’lik çanak ve uyduya 38 600 km: yol 192 dB götürür. Seviyeler görünümü sinyali yörüngedeki alıcıya kadar izler. Anten değerleri yuvarlaktır.",
        ),
        src: || Source { fc_mhz: 2400.25, ..src(Kind::Ssb, -7.0) },
        chain: &[
            (Type::Pa, true, &[(0, 40.0), (2, 15.0), (3, 46.0)]),
            (Type::Path, true, &[(0, 38600.0), (1, 41.0)]),
            (Type::Lna, true, &[(0, 35.0), (1, 2.0)]),
        ],
        wide: false,
    },
    Preset {
        name: ("A dirty LO", "Kirli LO"),
        text: (
            "The carrier is clean, but the phase of the LO swings 15 000 times a second, and the mixer copies that onto everything. A real transmitter we used as LO at 2400 MHz had such spurs, also at −10 dBc but 40 kHz away. Turn LO spurs down to −80 and they are gone; a filter ahead of the mixer does not help.",
            "Taşıyıcı temiz, ama LO’nun fazı saniyede 15 000 kez sallanıyor ve karıştırıcı bunu her sinyale kopyalıyor. 2400 MHz’te LO olarak kullandığımız gerçek bir vericide de böyle izler vardı: yine −10 dBc, ama 40 kHz uzakta. LO izlerini −80’e indir, kaybolurlar; karıştırıcıdan önceki süzgeç işe yaramaz.",
        ),
        src: || Source { fc_mhz: 1965.0, ..src(Kind::Cw, -20.0) },
        chain: &[(Type::Mixer, true, &[(0, 2400.0), (1, 9.0), (3, -10.0), (4, 15.0)]), (Type::Lpf, true, &[(2, 9.0)])],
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
