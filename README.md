# StageScope

[Türkçe](README.tr.md)

Makes synthetic RF signals, passes them through a virtual measurement chain and shows the output of
every stage on a spectrum analyser and an oscilloscope. No hardware needed.

- **Signals:** CW, AM, FM, SSB, two-tone, GFSK, BPSK, QPSK, 16/64-QAM, OFDM, LoRa-like
- **Equipment:** LNA, power amplifier, attenuator, RG-58 cable, band-pass and low-pass filters, mixer, nearby and distant signals
- **Measurements:** channel spectrum, a wideband view with harmonics and mixer products, waterfall, oscilloscope (RF and I/Q), constellation, EVM, channel power, adjacent channel, IM3, noise figure
- Ten ready-made experiments, each about one effect

Click a stage to put the probe on its output. Drag stages to reorder them. Delete removes the selected
stage, the space bar stops the picture. The interface is in English; TR at the top right switches it to Turkish.

## Building

    cargo run --release
    cargo test

## Limits of the model

- The channel is calculated in complex baseband around its carrier. Harmonics, mixer products and distant signals travel as separate bands and make no new products with each other.
- Amplifiers compress along a soft curve set by IP3. The 1 dB compression point lies 8.9 dB below the input IP3 and the input IP2 20 dB above it. There are no harmonics beyond the third.
- Signals at the image frequency land in the channel, but the extra noise from the image is left out.
- The oscilloscope is ideal: no noise of its own and no bandwidth limit.
- The first symbols of every frame are the same, so that the oscilloscope picture stands still; the rest are random.

License: GPL-3.0-or-later
