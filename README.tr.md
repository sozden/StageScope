# StageScope

[English](README.md)

Sentetik RF sinyallerini üretir, sanal bir ölçüm zincirinden geçirir ve her katın çıkışını spektrum
analizörü ile osiloskopta gösterir. Donanım gerekmez.

- **Sinyaller:** CW, AM, FM, SSB, iki ton, GFSK, BPSK, QPSK, 16/64-QAM, OFDM, LoRa benzeri
- **Ekipman:** LNA, güç yükselteci, zayıflatıcı, RG-58 kablo, bant geçiren ve alçak geçiren süzgeç, karıştırıcı, yakın parazit, uzak sinyal
- **Ölçümler:** kanal spektrumu, harmonikleri ve karıştırıcı ürünlerini gösteren geniş bant görünümü, şelale, osiloskop (RF ve I/Q), takımyıldız, EVM, kanal gücü, komşu kanal, IM3, gürültü sayısı
- Her biri tek bir etkiyi anlatan on hazır deney

Bir kata tıklamak probu onun çıkışına koyar. Katlar sürüklenerek yer değiştirir. Delete seçili katı
çıkarır, boşluk tuşu durdurur. Arayüz İngilizcedir, sağ üstteki TR ile Türkçeye geçer.

## Derleme

    cargo run --release
    cargo test

## Modelin sınırları

- Kanal, taşıyıcı çevresinde karmaşık taban bantta hesaplanır. Harmonikler, karıştırıcı ürünleri ve uzak sinyaller ayrı bantlar olarak taşınır; birbirleriyle yeni ürünler oluşturmazlar.
- Yükselteç doyumu IP3 ile ayarlanan yumuşak bir eğridir. 1 dB sıkışma noktası giriş IP3'ün 8,9 dB altında, giriş IP2 ise 20 dB üstündedir. Dördüncü ve sonraki harmonikler yoktur.
- Ayna frekansındaki sinyaller kanala düşer, ama aynadan gelen ek gürültü hesaba katılmaz.
- Osiloskop idealdir: kendi gürültüsü ve bant sınırı yoktur.
- Osiloskop görüntüsü dursun diye her karenin ilk sembolleri aynıdır, kalanı rastgeledir.

Lisans: GPL-3.0-or-later
