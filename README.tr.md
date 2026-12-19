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
- Her biri tek bir etkiyi anlatan on yedi hazır deney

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

## Modelin sınırları

- Kanal, taşıyıcı çevresinde karmaşık taban bantta hesaplanır. Harmonikler, karıştırıcı ürünleri ve uzak sinyaller ayrı bantlar olarak taşınır; birbirleriyle yeni ürünler oluşturmazlar.
- Yükselteç doyumu IP3 ile ayarlanan yumuşak bir eğridir. 1 dB sıkışma noktası giriş IP3'ün 8,9 dB altında, giriş IP2 ise 20 dB üstündedir. Dördüncü ve sonraki harmonikler yoktur.
- Ayna frekansındaki sinyaller kanala düşer, ama aynadan gelen ek gürültü hesaba katılmaz.
- ADC'de yuvarlama beyaz gürültü sayılır. Kırpılma kendi harmoniklerini üretmez, kanalın çok dışındaki gürültü katlanmaz.
- Ses, analizörün 24 dB'lik gürültü sayısıyla alınır. Ters dönen yan bant kendiliğinden ayarlanır.
- Osiloskop idealdir: kendi gürültüsü ve bant sınırı yoktur.
- Telsiz yolu boş uzaydır: yer, hava ve antenlerin oda sıcaklığı dışında topladığı gürültü yoktur. Yansıma, fazı düzgün dönen tek bir gecikmiş kopyadır. Alıcı gerçek alıcılar gibi her OFDM alt taşıyıcısını ayrı düzeltir ve gönderilen sembolleri bilir; tek taşıyıcılı türlerde kanal denkleştirici yoktur.
- FT8'in zamanlaması, tonları ve eşleme desenleri gerçektir, mesajı rastgeledir ve hata düzeltme kodu taşımaz. Kare 15 s'lik dilim yerine 13,1 s sürer. DVB-S2 türleri yalnız takımyıldızdır; çerçeve ve kodlama yoktur.
- Güç taraması eklenen sinyalleri, yansımayı ve Doppler kaymasını dışarıda bırakır.
- Osiloskop görüntüsü dursun diye her karenin ilk sembolleri aynıdır, kalanı rastgeledir.

Lisans: GPL-3.0-or-later
