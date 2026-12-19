<p align="center"><img src="assets/icon.png" width="128" alt="StageScope icon"></p>

<p align="center"><b>English</b> · <a href="README.tr.md">Türkçe</a></p>

# StageScope

Makes synthetic RF signals, passes them through a virtual measurement chain and shows the output of
every stage on a spectrum analyser and an oscilloscope. No hardware needed. Open source,
written in Rust (egui). By TA4SO.

![Main window: the chain with the signal after every stage, spectrum, oscilloscope and measurements](docs/main.png)

- **Signals:** CW, Morse keying, AM, FM, SSB, two-tone, RTTY, FT8, GFSK, BPSK, QPSK, 8PSK and 16APSK as in DVB-S2, 16/64-QAM, OFDM, LoRa-like
- **Equipment:** LNA, power amplifier, attenuator, RG-58 cable, band-pass and low-pass filters, mixer, ADC, nearby and distant signals, radio path (distance, antennas, Doppler shift), echo with fading
- **Measurements:** channel spectrum, a wideband view with harmonics and mixer products, waterfall, oscilloscope (RF and I/Q), signal and noise levels from stage to stage, two markers, power sweep with 1 dB compression point and IP3, constellation, EVM, channel power, adjacent channel, IM3, noise figure
- **Sound:** AM, FM, SSB, CW, Morse, RTTY and FT8 are received at the probe and played through the output you choose, with the SINAD of the sound
- **Files:** the File menu saves and opens setups (readable text), saves the window as PNG and the signal at the probe as I/Q WAV for SDR programs
- Seventeen ready-made experiments, each about one effect

Click a stage to put the probe on its output. Drag stages to reorder them. Delete removes the selected
stage, the space bar stops the picture, Ctrl+S and Ctrl+O save and open a setup. The interface is in English; TR at the top right switches it to Turkish.

![Power sweep of an amplifier with its 1 dB compression point and IP3](docs/sweep.png)

## Download

From the [Releases](../../releases) page:

| System | File |
|---|---|
| Windows 10/11, 64 bit | `StageScope-<version>-windows-x64.zip` |
| Windows 10, 32 bit | `StageScope-<version>-windows-x86.zip` |
| Linux, 64 bit (glibc 2.35+) | `StageScope-<version>-linux-x64.tar.gz` |
| Linux, 32 bit (glibc 2.35+) | `StageScope-<version>-linux-x86.tar.gz` |

**Windows:** unzip into any folder and double-click `stagescope.exe`. There is nothing to install. The
program is not code-signed, so SmartScreen may ask once: *More info*, then *Run anyway*.

**Linux:** unpack and run `./stagescope`. `INSTALL-linux.txt` in the package tells how to add it to the menu.

Start with an experiment from the list on the left. To hear a signal, choose one that carries sound,
click a stage and press **Listen** at the lower right.

## Feedback

Found a mistake, or miss a signal or a piece of equipment? Open an [issue](../../issues), in English or
Turkish. A setup file (*File*, *Save setup*) helps to show what you saw.

## Building

    cargo run --release
    cargo test

On Linux the sound output needs the ALSA headers (`libasound2-dev` on Debian and Ubuntu).

## Limits of the model

- The channel is calculated in complex baseband around its carrier. Harmonics, mixer products and distant signals travel as separate bands and make no new products with each other.
- Amplifiers compress along a soft curve set by IP3. The 1 dB compression point lies 8.9 dB below the input IP3 and the input IP2 20 dB above it. There are no harmonics beyond the third.
- Signals at the image frequency land in the channel, but the extra noise from the image is left out.
- The ADC treats rounding as white noise. Clipping makes no harmonics of its own, and noise from far outside the channel does not fold in.
- Sound is received with the noise figure of the analyser, 24 dB. A reversed sideband is tuned in automatically.
- The oscilloscope is ideal: no noise of its own and no bandwidth limit.
- The radio path is free space: no ground, weather or noise picked up by the antennas beyond room temperature. An echo is one delayed copy whose phase turns steadily. The receiver corrects every OFDM subcarrier on its own, as real ones do, and knows the symbols sent; the single-carrier kinds get no equaliser.
- FT8 has the real timing, tones and sync patterns, but a random message without its error-correcting code. A frame lasts 13.1 s instead of a 15 s slot. The DVB-S2 kinds are constellations only, without framing or coding.
- The power sweep leaves out added signals, echoes and Doppler shift.
- The first symbols of every frame are the same, so that the oscilloscope picture stands still; the rest are random.

License: GPL-3.0-or-later
