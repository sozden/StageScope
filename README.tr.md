<p align="center"><img src="assets/icon.png" width="128" alt="StageScope simgesi"></p>

<p align="center"><a href="README.md">English</a> · <b>Türkçe</b></p>

# StageScope

Sentetik RF sinyallerini üretir, sanal bir ölçüm zincirinden geçirir ve her katın çıkışını spektrum
analizörü ile osiloskopta gösterir. Donanım gerekmez.
Açık kaynaktır, Rust (egui) ile yazıldı. TA4SO.

![Ana pencere: her kattan sonraki sinyaliyle zincir, spektrum, osiloskop ve ölçümler](docs/main.tr.png)

- **Sinyaller:** CW, Mors, AM, FM, SSB, iki ton, RTTY, FT8, GFSK, BPSK, QPSK, DVB-S2'deki 8PSK ve 16APSK, 16/64-QAM, OFDM, LoRa benzeri
- **Ekipman:** LNA, güç yükselteci, zayıflatıcı, RG-58 kablo, bant geçiren ve alçak geçiren süzgeç, karıştırıcı, ADC, yakın parazit, uzak sinyal, telsiz yolu (uzaklık, antenler, Doppler kayması), sönümlemeli yansıma
- **Ölçümler:** kanal spektrumu, harmonikleri ve karıştırıcı ürünlerini gösteren geniş bant görünümü, şelale, osiloskop (RF ve I/Q), kattan kata sinyal ve gürültü seviyeleri, iki işaretçi, 1 dB sıkışma noktasını ve IP3'ü veren güç taraması, takımyıldız, EVM, kanal gücü, komşu kanal, IM3, gürültü sayısı
- **Ses:** AM, FM, SSB, CW, Mors, RTTY ve FT8 probda alınıp seçilen ses çıkışından çalınır, sesin SINAD değeri gösterilir
- **Dosyalar:** Dosya menüsü düzeneği okunabilir metin olarak kaydeder ve açar, pencereyi PNG, probdaki sinyali SDR programları için I/Q WAV olarak kaydeder
- Her biri tek bir etkiyi anlatan on sekiz hazır deney

Bir kata tıklamak probu onun çıkışına koyar. Katlar sürüklenerek yer değiştirir. Delete seçili katı
çıkarır, boşluk tuşu durdurur, Ctrl+S ve Ctrl+O düzeneği kaydeder ve açar. Arayüz İngilizcedir, sağ üstteki TR ile Türkçeye geçer.

![Bir yükseltecin güç taraması, 1 dB sıkışma noktası ve IP3](docs/sweep.tr.png)

## İndirme

[Releases](../../releases) sayfasından:

| Sistem | Dosya |
|---|---|
| Windows 10/11, 64 bit | `StageScope-<sürüm>-windows-x64.zip` |
| Windows 10, 32 bit | `StageScope-<sürüm>-windows-x86.zip` |
| Linux, 64 bit (glibc 2.35+) | `StageScope-<sürüm>-linux-x64.tar.gz` |
| Linux, 32 bit (glibc 2.35+) | `StageScope-<sürüm>-linux-x86.tar.gz` |

**Windows:** herhangi bir klasöre açıp `stagescope.exe` dosyasına çift tıklayın, kurulum yoktur. Program
kod imzalı olmadığı için SmartScreen bir kez sorabilir: *Ek bilgi*, sonra *Yine de çalıştır*.

**Linux:** paketi açıp `./stagescope` ile çalıştırın. Menüye ekleme adımları paketteki `INSTALL-linux.txt` dosyasındadır.

Soldaki listeden bir hazır deneyle başlayın. Sinyali duymak için ses taşıyan bir tür seçin, bir kata
tıklayın ve sağ alttaki **Dinle** düğmesine basın.

## Geri bildirim

Hata gördüyseniz ya da eklenmesini istediğiniz bir sinyal veya ekipman varsa Türkçe ya da İngilizce bir
[issue](../../issues) açın. Düzenek dosyası eklemek (*Dosya*, *Düzeneği kaydet*) gördüğünüzü göstermeye yardım eder.

## Derleme

    cargo run --release
    cargo test

Linux'ta ses çıkışı için ALSA başlık dosyaları gerekir (Debian ve Ubuntu'da `libasound2-dev`).

## Hesapların dayanağı

Formüller RF ve haberleşme mühendisliğinin standart formülleridir, bilinen hâlleriyle yazıldı:

| Konu | Dayanak |
|---|---|
| Gürültü tabanı | 290 K'de kTB, -174 dBm/Hz |
| Zincirin gürültü sayısı | Friis gürültü formülü (1944) |
| Telsiz yolu | Friis iletim denklemi (1946), boş uzay |
| IM3 ve sıkışma | üçüncü derece kesişim noktasının tanımı; sert doyum için Rapp (1991) |
| FM yan bantları, kirli LO'nun izleri | Bessel fonksiyonları |
| ADC | kuantalama gürültüsü, bit başına 6,02 dB + 1,76 dB |
| FT8 | protokolün yayımlanmış zamanlaması, tonları ve eşleme desenleri |
| Sert doyumun biçimi | bir LNA modülünde yaptığımız ölçüm |

Bazı değerler belli bir ürünün değil, tipik değerlerdir: RG-58 kaybı, giriş IP2'nin IP3'ten 20 dB yukarıda
olması, karıştırıcıdan sızan LO gücü.

`cargo test` sonuçları denetler, çoğunu bu formüllerle karşılaştırır ([tests/physics.rs](tests/physics.rs)).
Daha çok okumak için: Pozar, *Microwave Engineering*; Razavi, *RF Microelectronics*; Proakis, *Digital
Communications*. StageScope öğrenmek için yapıldı, profesyonel tasarım programlarının yerini tutmaz.

## Gerçek donanımla karşılaştırma

StageScope'un sinyalleri AD9361'li bir telsizle kabloya verildi ve tinySA Ultra ile okundu. Seviye bir kez
düz taşıyıcıyla ayarlandı, başka hiçbir şey uydurulmadı.

| 435 MHz'te | Ölçülen eksi hesaplanan |
|---|---|
| AM, 1 kHz ton, %70 | -0,1 dB |
| FM, 1 kHz ton, 2,4 kHz sapma | -0,5 dB |
| QPSK, 250 kBd | +0,6 dB |
| Aşırı sürülen yükselteçten çıktığı hâliyle 16-QAM | 0,1 dB'den az, omuzlarında da |
| Gerçek bir LNA modülünün doyuma kadar güç taraması | 0,2 dB rms |
| Aynı LNA'nın iki tonda IM3'ü | 2 dB rms |

![Aşırı sürülen yükselteçten önce ve sonra 16-QAM: hesaplanan ve ölçülen spektrum](docs/bench.png)

İlk dört satır sinyalin gücünü karşılaştırır: spektrumun tepeden en çok 20 dB aşağıdaki bölümünün toplamı.
Resimdeki düz taban tinySA'nın kendi gürültüsüdür. LNA için ölçülen kazanç, IP3 ve doyum gücü
StageScope'a girildi.

Gerçek bir karıştırıcı da (HMC213, LO 2400 MHz) deneylerin gösterdiğini yaptı: 2835 ve 1965 MHz aynı
seviyede 435 MHz'e indi, alttakinin bandı ters döndü. LO olarak kullanılan vericinin izleri her sinyalin
yanında belirdi; *Kirli LO* deneyi buradan çıktı.

`tools/bench.py` ilk dört sinyalin karşılaştırmasını kendi telsiziniz ve tinySA Ultra'nızla yineler.
Yayın yapar; telsizi antenle değil, kablo ve zayıflatıcıyla bağlayın.

## Modelin sınırları

- Kanal, taşıyıcı çevresinde karmaşık taban bantta hesaplanır. Harmonikler, karıştırıcı ürünleri ve uzak sinyaller ayrı bantlar olarak taşınır; birbirleriyle yeni ürünler oluşturmazlar.
- Yükselteç önce giriş IP3'ünün belirlediği yumuşak eğriyle sıkışır, sonra doyum gücünde sertçe durur. Sert kısmın biçimi 435 MHz'te ölçülen, TQP3M9037 diye satılan bir modülden alındı. Giriş IP2, giriş IP3'ün 20 dB üstündedir. Dördüncü ve sonraki harmonikler yoktur.
- Ayna frekansındaki sinyaller kanala düşer, ama aynadan gelen ek gürültü hesaba katılmaz.
- Karıştırıcının LO izleri, fazın tek bir düzgün salınımıdır: en çok iki çift çizgi, o da yalnız hesaplanan banda sığanlar.
- ADC'de yuvarlama beyaz gürültü sayılır. Kırpılma kendi harmoniklerini üretmez, kanalın çok dışındaki gürültü katlanmaz.
- Ses, analizörün 24 dB'lik gürültü sayısıyla alınır. Ters dönen yan bant kendiliğinden ayarlanır.
- Osiloskop idealdir: kendi gürültüsü ve bant sınırı yoktur.
- Telsiz yolu boş uzaydır: yer, hava ve antenlerin oda sıcaklığı dışında topladığı gürültü yoktur. Yansıma, fazı düzgün dönen tek bir gecikmiş kopyadır. Alıcı gerçek alıcılar gibi her OFDM alt taşıyıcısını ayrı düzeltir ve gönderilen sembolleri bilir; tek taşıyıcılı türlerde kanal denkleştirici yoktur.
- FT8'in zamanlaması, tonları ve eşleme desenleri gerçektir, mesajı rastgeledir ve hata düzeltme kodu taşımaz. Kare 15 s'lik dilim yerine 13,1 s sürer. DVB-S2 türleri yalnız takımyıldızdır; çerçeve ve kodlama yoktur.
- Güç taraması eklenen sinyalleri, yansımayı ve Doppler kaymasını dışarıda bırakır.
- Osiloskop görüntüsü dursun diye her karenin ilk sembolleri aynıdır, kalanı rastgeledir.

Lisans: GPL-3.0-or-later
