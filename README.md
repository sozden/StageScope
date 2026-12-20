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
- Eighteen ready-made experiments, each about one effect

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

## Where the calculations come from

The formulas are the standard ones of RF and communications engineering, written in their usual form:

| Subject | Basis |
|---|---|
| Noise floor | kTB at 290 K, -174 dBm/Hz |
| Noise figure of the chain | Friis formula for noise (1944) |
| Radio path | Friis transmission equation (1946), free space |
| IM3 and compression | definition of the third-order intercept point; hard saturation after Rapp (1991) |
| Sidebands of FM, spurs of a dirty LO | Bessel functions |
| ADC | quantisation noise, 6.02 dB per bit + 1.76 dB |
| FT8 | published timing, tones and sync patterns of the protocol |
| Shape of the hard saturation | our own measurement of an LNA module |

Some values are typical figures, not those of a certain product: the loss of RG-58, the input IP2 of 20 dB
above the IP3, the LO power that leaks through the mixer.

`cargo test` checks the results, most of them against these formulas ([tests/physics.rs](tests/physics.rs)).
For further reading: Pozar, *Microwave Engineering*; Razavi, *RF Microelectronics*; Proakis, *Digital
Communications*. StageScope is made for learning and does not replace professional design software.

## Compared with real hardware

Signals from StageScope were sent into a cable with an AD9361 radio and read with a tinySA Ultra. The
level was set once with a plain carrier; nothing else was fitted.

| At 435 MHz | Measured minus calculated |
|---|---|
| AM, 1 kHz tone, 70 % | -0.1 dB |
| FM, 1 kHz tone, 2.4 kHz deviation | -0.5 dB |
| QPSK, 250 kBd | +0.6 dB |
| 16-QAM as it leaves the overdriven amplifier | below 0.1 dB, its shoulders too |
| Power sweep of a real LNA module, far into saturation | 0.2 dB rms |
| IM3 of the same LNA with two tones | 2 dB rms |

![16-QAM before and after an overdriven amplifier: calculated and measured spectrum](docs/bench.png)

The first four lines compare the power of the signal, summed over the part of the spectrum within 20 dB
of the top. The flat floor in the picture is the noise of the tinySA. For the LNA, its measured gain, IP3 and
saturated output were entered in StageScope.

A real mixer (HMC213, LO at 2400 MHz) also did what the experiments show: 2835 and 1965 MHz both came
out at 435 MHz at the same level, the lower one with its band reversed. The spurs of the transmitter
used as LO turned up on every signal, which gave us the experiment *A dirty LO*.

`tools/bench.py` repeats the comparison of the first four signals with your own radio and tinySA Ultra.
It transmits, so connect the radio with a cable and an attenuator, never with an antenna.

## Limits of the model

- The channel is calculated in complex baseband around its carrier. Harmonics, mixer products and distant signals travel as separate bands and make no new products with each other.
- Amplifiers bend softly as their input IP3 says, then stop hard at their saturated output. The shape of the hard part comes from an amplifier module sold as TQP3M9037, measured at 435 MHz. The input IP2 lies 20 dB above the input IP3. There are no harmonics beyond the third.
- Signals at the image frequency land in the channel, but the extra noise from the image is left out.
- The spurs of a mixer's LO are one steady swing of its phase: at most two pairs of lines, and only those that fit into the calculated band.
- The ADC treats rounding as white noise. Clipping makes no harmonics of its own, and noise from far outside the channel does not fold in.
- Sound is received with the noise figure of the analyser, 24 dB. A reversed sideband is tuned in automatically.
- The oscilloscope is ideal: no noise of its own and no bandwidth limit.
- The radio path is free space: no ground, weather or noise picked up by the antennas beyond room temperature. An echo is one delayed copy whose phase turns steadily. The receiver corrects every OFDM subcarrier on its own, as real ones do, and knows the symbols sent; the single-carrier kinds get no equaliser.
- FT8 has the real timing, tones and sync patterns, but a random message without its error-correcting code. A frame lasts 13.1 s instead of a 15 s slot. The DVB-S2 kinds are constellations only, without framing or coding.
- The power sweep leaves out added signals, echoes and Doppler shift.
- The first symbols of every frame are the same, so that the oscilloscope picture stands still; the rest are random.

License: GPL-3.0-or-later
