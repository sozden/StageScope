//! The calculations against textbook formulas.

use stagescope::chain::{Block, Frame, IP2_ABOVE_IP3, P1_BELOW_IP3, Type, What, levels, plan, run};
use stagescope::demod::demodulate;
use stagescope::dsp::Dsp;
use stagescope::measure::{SA_NF, Scope, WIDE, band, lines, linearity, rbw, spectrum, sweep_step, symbols, wide};
use stagescope::signal::{Kind, Source};
use stagescope::{db, kt, preset};

fn src(kind: Kind, dbm: f64) -> Source {
    Source { kind, dbm, ..Default::default() }
}

fn block(ty: Type, p: &[f64]) -> Block {
    let mut b = Block::new(0, ty);
    b.p[..p.len()].copy_from_slice(p);
    b
}

/// Chain output averaged over eight frames.
fn measure(s: &Source, c: &[Block], nfft: usize, d: &mut Dsp) -> (Frame, Vec<f64>) {
    let mut acc = vec![0.0; nfft];
    let mut fr = Frame::default();
    for _ in 0..8 {
        fr = run(s, c, d);
        let p = spectrum(fr.nodes.last().unwrap(), fr.sig.fs, nfft, d);
        acc.iter_mut().zip(p).for_each(|(a, p)| *a += p / 8.0);
    }
    (fr, acc)
}

/// Total power of a line, dBm.
fn line(fr: &Frame, p: &[f64], f: f64, d: &mut Dsp) -> f64 {
    let w = 9.0 * fr.sig.fs / p.len() as f64;
    db(band(p, fr.sig.fs, f, w, d))
}

#[track_caller]
fn near(a: f64, b: f64, tol: f64, what: &str) {
    assert!((a - b).abs() <= tol, "{what}: {a:.3}, expected {b:.3}");
}

#[test]
fn every_signal_has_its_set_power() {
    let mut d = Dsp::default();
    for k in Kind::ALL {
        let (fr, p) = measure(&src(k, -30.0), &[], 2048, &mut d);
        let want = match k {
            Kind::Am => -30.0 + db(1.0 + 0.7 * 0.7 / 2.0),
            Kind::TwoTone => -30.0 + db(2.0),
            // the key is down for 22 of 50 units; the edges take a little of that
            Kind::Morse => -30.0 + db(22.0 / 50.0) - 0.15,
            Kind::Ft8 => -30.0 + db(79.0 * 200.0 / 16384.0),
            _ => -30.0,
        };
        near(db(band(&p, fr.sig.fs, fr.sig.ctr, 1.3 * fr.sig.bw, &mut d)), want, 0.2, k.name());
    }
}

#[test]
fn noise_floor_matches_ktb() {
    let mut d = Dsp::default();
    let (fr, p) = measure(&src(Kind::Cw, -30.0), &[], 2048, &mut d);
    let mean = p[100..600].iter().sum::<f64>() / 500.0;
    near(db(mean), db(kt()) + SA_NF + db(rbw(fr.sig.fs, 2048, &mut d)), 0.3, "floor");
}

#[test]
fn am_and_fm_sidebands() {
    let mut d = Dsp::default();
    let (fr, p) = measure(&Source { depth_pct: 100.0, ..src(Kind::Am, -30.0) }, &[], 4096, &mut d);
    near(line(&fr, &p, 0.0, &mut d), -30.0, 0.1, "AM carrier");
    near(line(&fr, &p, 1000.0, &mut d), -36.02, 0.1, "AM sideband");
    let (fr, p) = measure(&Source { dev_khz: 2.405, ..src(Kind::Fm, -30.0) }, &[], 4096, &mut d);
    assert!(line(&fr, &p, 0.0, &mut d) < -80.0, "J0 null");
    near(line(&fr, &p, 1000.0, &mut d), -30.0 + 20.0 * 0.5191f64.log10(), 0.1, "J1");
}

#[test]
fn third_order_products_follow_ip3() {
    let mut d = Dsp::default();
    let amp = [block(Type::Lna, &[20.0, 1.0, -5.0])];
    let mut im = |dbm: f64| {
        let (fr, p) = measure(&src(Kind::TwoTone, dbm), &amp, 4096, &mut d);
        line(&fr, &p, 15e3, &mut d)
    };
    let (a, b) = (im(-35.0), im(-30.0));
    near(a, 3.0 * -35.0 - 2.0 * -5.0 + 20.0, 0.5, "IM3");
    near(b - a, 15.0, 0.5, "IM3 slope");
}

#[test]
fn one_db_compression_point() {
    let mut d = Dsp::default();
    let amp = [block(Type::Pa, &[10.0, 3.0, 0.0])];
    let (fr, p) = measure(&src(Kind::Cw, -P1_BELOW_IP3), &amp, 2048, &mut d);
    near(line(&fr, &p, 0.0, &mut d), -P1_BELOW_IP3 + 10.0 - 1.0, 0.05, "P1dB");
}

#[test]
fn friis_predicts_the_error_vector() {
    let mut d = Dsp::default();
    let lna = || block(Type::Lna, &[25.0, 0.8, 10.0]);
    let coax = || block(Type::Coax, &[30.0]);
    let s = src(Kind::Qpsk, -85.0);
    let mut nfs = vec![];
    for c in [vec![], vec![coax(), lna()], vec![lna(), coax()]] {
        let fr = run(&s, &c, &mut d);
        let evm = symbols(&s, &fr, fr.nodes.last().unwrap(), &mut d).unwrap().evm;
        let pl = plan(&s, &c);
        near(-20.0 * (evm / 100.0).log10(), -85.0 - db(kt() * 250e3) - pl.nf, 0.5, "EVM");
        nfs.push(pl.nf);
    }
    near(nfs[0], SA_NF, 0.01, "analyser alone");
    assert!(nfs[2] < nfs[1] - 3.0, "the LNA should do better in front: {nfs:?}");
}

#[test]
fn high_side_mixing_flips_the_band() {
    let mut d = Dsp::default();
    let s = Source { fc_mhz: 14.2, ..src(Kind::Ssb, -30.0) };
    for (lo, side) in [(23.0, -1500.0), (5.0, 1500.0)] {
        let (fr, p) = measure(&s, &[block(Type::Mixer, &[lo, 7.0, -110.0])], 2048, &mut d);
        near(fr.nodes[1].f_mhz, (lo - 14.2f64).abs(), 1e-9, "IF");
        near(db(band(&p, fr.sig.fs, side, 3000.0, &mut d)), -37.0, 0.3, "IF power");
        assert!(db(band(&p, fr.sig.fs, -side, 2400.0, &mut d)) < -70.0);
    }
}

#[test]
fn filter_then_lna_floor_matches_friis() {
    let mut d = Dsp::default();
    let s = src(Kind::Cw, -200.0);
    let c = [block(Type::Bpf, &[1.0, 3.0]), block(Type::Lna, &[40.0, 0.2, 30.0])];
    let (fr, p) = measure(&s, &c, 2048, &mut d);
    let pl = plan(&s, &c);
    let mean = p[960..1088].iter().sum::<f64>() / 128.0;
    near(db(mean), db(kt()) + pl.nf + pl.gain + db(rbw(fr.sig.fs, 2048, &mut d)), 0.6, "filter and LNA floor");
}

#[test]
fn scope_reads_volts_in_50_ohm() {
    let mut d = Dsp::default();
    let fr = run(&src(Kind::Cw, 0.0), &[], &mut d);
    let sc = Scope::new(&fr, &fr.nodes[0]);
    near(sc.peak(1e-4), 0.3162, 1e-3, "0 dBm peak");
    let t = 1.0 / 435e6;
    near(sc.rf(0.0), 0.3162, 1e-3, "t = 0");
    near(sc.rf(t / 2.0), -0.3162, 1e-3, "half a cycle");
    near(sc.rf(t), 0.3162, 1e-3, "one cycle");
}

#[test]
fn scope_picture_stands_still() {
    let mut d = Dsp::default();
    for k in Kind::ALL {
        let s = src(k, 0.0);
        let (a, b) = (run(&s, &[], &mut d), run(&s, &[], &mut d));
        let (x, y) = (Scope::new(&a, &a.nodes[0]), Scope::new(&b, &b.nodes[0]));
        let pk = x.peak(a.sig.span);
        assert!(a.sig.span <= x.max_span(), "{}", k.name());
        for i in 0..=200 {
            let t = a.sig.span * f64::from(i) / 200.0;
            let e = (x.envelope(t) - y.envelope(t)).norm() / pk;
            assert!(e < 0.12, "{} t={t}: {e}", k.name());
        }
    }
}

#[test]
fn presets_run_at_every_node() {
    let mut d = Dsp::default();
    for p in &preset::ALL {
        let mut id = 0;
        let (s, c) = p.build(|| {
            id += 1;
            id
        });
        let fr = run(&s, &c, &mut d);
        assert_eq!(fr.nodes.len(), c.len() + 1);
        for nd in &fr.nodes {
            assert!(spectrum(nd, fr.sig.fs, 1024, &mut d).iter().all(|v| v.is_finite()), "{}", p.name());
        }
    }
}

/// Power of a zone at the end of the chain, dBm.
fn zone(fr: &Frame, what: What) -> Option<(f64, f64)> {
    let z = fr.nodes.last()?.zones.iter().find(|z| z.what == what)?;
    Some((z.f_mhz, db(z.power())))
}

#[test]
fn harmonics_follow_the_intercept_points() {
    let mut d = Dsp::default();
    let lna = block(Type::Lna, &[20.0, 1.0, -5.0]);
    let fr = run(&src(Kind::Cw, -30.0), &[lna.clone()], &mut d);
    let (f2, p2) = zone(&fr, What::Second).unwrap();
    let (f3, p3) = zone(&fr, What::Third).unwrap();
    near(f2, 870.0, 1e-9, "2f");
    near(f3, 1305.0, 1e-9, "3f");
    near(p2, 2.0 * -30.0 - (-5.0 + IP2_ABOVE_IP3) - 6.02 + 20.0, 0.1, "second harmonic");
    near(p3, 3.0 * -30.0 - 2.0 * -5.0 - 9.54 + 20.0, 0.1, "third harmonic");
    // fifth-order Butterworth, cut-off at 1.4 f
    let fr = run(&src(Kind::Cw, -30.0), &[lna, block(Type::Lpf, &[1.4, 0.0, 5.0])], &mut d);
    near(zone(&fr, What::Second).unwrap().1, p2 - db(1.0 + (2.0f64 / 1.4).powi(10)), 0.1, "filtered");
}

#[test]
fn compression_flattens_the_cycle() {
    let mut d = Dsp::default();
    let fr = run(&src(Kind::Cw, 0.0), &[block(Type::Pa, &[10.0, 3.0, 0.0])], &mut d);
    let sc = Scope::new(&fr, &fr.nodes[1]);
    let at = |deg: f64| sc.rf(deg / 360.0 / 435e6);
    // a flattened cosine stays closer to its peak at 45 degrees than a pure one
    let (top, side) = ((at(0.0) - at(180.0)) / 2.0, (at(45.0) - at(135.0)) / 2.0);
    assert!(side / top > 0.75, "{}", side / top);
}

#[test]
fn image_lands_in_the_channel_until_filtered() {
    let mut d = Dsp::default();
    let s = src(Kind::Cw, -40.0);
    // 435 and 415.02 MHz with the LO at 425: 10 and 9.98 MHz
    let far = block(Type::Far, &[415.02, -50.0]);
    let mix = block(Type::Mixer, &[425.0, 7.0, -130.0]);
    let (fr, p) = measure(&s, &[far.clone(), mix.clone()], 2048, &mut d);
    near(line(&fr, &p, -20e3, &mut d), -57.0, 0.2, "image");
    let (fr, p) = measure(&s, &[far, block(Type::Bpf, &[3.0, 0.0]), mix], 2048, &mut d);
    assert!(line(&fr, &p, -20e3, &mut d) < -100.0, "filtered image");
    near(line(&fr, &p, 0.0, &mut d), -47.0, 0.2, "wanted signal");
    near(zone(&fr, What::Sum).unwrap().0, 860.0, 1e-9, "sum product");
}

/// A HackRF One used as LO, measured with a tinySA Ultra: 40 kHz to either side of its carrier
/// lie spurs of -10 dBc at 2400 MHz, and the mixer (HMC213) hands them on.
#[test]
fn a_dirty_lo_soils_every_signal() {
    let mut d = Dsp::default();
    let s = Source { fc_mhz: 1965.0, ..src(Kind::Cw, -20.0) };
    for level in [-6.0, -10.0, -14.5, -26.0] {
        let (fr, p) = measure(&s, &[block(Type::Mixer, &[2400.0, 9.0, -130.0, level, 40.0])], 2048, &mut d);
        let mid = line(&fr, &p, 0.0, &mut d);
        for f in [-40e3, 40e3] {
            near(line(&fr, &p, f, &mut d) - mid, level, 0.2, "spur");
        }
        // the second pair at 80 kHz is out of the band and must not fold back to 20 kHz
        assert!(line(&fr, &p, 20e3, &mut d) < -80.0);
    }
    let (fr, p) = measure(&s, &[block(Type::Mixer, &[2400.0, 9.0, -130.0])], 2048, &mut d);
    near(line(&fr, &p, 0.0, &mut d), -29.0, 0.1, "clean carrier");
    assert!(line(&fr, &p, 40e3, &mut d) < -80.0, "clean LO");
}

#[test]
fn wideband_lines_read_their_power() {
    let mut d = Dsp::default();
    let fr = run(&src(Kind::Qpsk, -20.0), &[block(Type::Lna, &[20.0, 1.0, 10.0])], &mut d);
    let l = lines(fr.nodes.last().unwrap());
    let v = wide(&l, 1500.0, 1e-17, &mut d);
    near(db(v.iter().copied().fold(0.0, f64::max)), 0.0, 0.2, "channel");
    let at = (870.0 / 1500.0 * (WIDE - 1) as f64).round() as usize;
    near(db(v[at]), zone(&fr, What::Second).unwrap().1, 0.5, "second harmonic");
}

#[test]
fn every_bit_lowers_the_rounding_noise_by_six_db() {
    let mut d = Dsp::default();
    for bits in [4.0, 8.0, 10.0] {
        let s = Source { fc_mhz: 14.0, ..src(Kind::Cw, -3.0) };
        let (_, p) = measure(&s, &[block(Type::Adc, &[bits, 50.0, 0.0])], 2048, &mut d);
        let floor = p[200..700].iter().sum::<f64>() / 500.0 / rbw(1e5, 2048, &mut d);
        // 6.02 n + 1.76 dB below a full-scale sine, spread over half the sample rate
        near(db(floor), -(6.02 * bits + 1.76) - db(25e6), 0.3, "quantisation noise");
        let pl = plan(&s, &[block(Type::Adc, &[bits, 50.0, 0.0])]);
        near(pl.nf + db(kt()), db(floor), 0.5, "noise figure of the converter");
    }
}

#[test]
fn sampling_folds_and_reverses_the_band() {
    let mut d = Dsp::default();
    let s = Source { fc_mhz: 72.0, ..src(Kind::Ssb, -10.0) };
    for (rate, f, inv) in [(100.0, 28.0, true), (70.0, 2.0, false), (200.0, 72.0, false)] {
        let (fr, p) = measure(&s, &[block(Type::Adc, &[14.0, rate, 10.0])], 2048, &mut d);
        let nd = &fr.nodes[1];
        near(nd.f_mhz, f, 1e-9, "alias");
        assert_eq!(nd.inv, inv);
        let side = if inv { -1500.0 } else { 1500.0 };
        near(db(band(&p, fr.sig.fs, side, 2800.0, &mut d)), -10.0, 0.2, "voice band");
    }
}

#[test]
fn an_alias_lands_in_the_channel_unless_filtered() {
    let mut d = Dsp::default();
    let s = Source { fc_mhz: 14.2, ..src(Kind::Qpsk, -20.0) };
    let far = block(Type::Far, &[25.82, -20.0]);
    let adc = block(Type::Adc, &[12.0, 40.0, 0.0]);
    let (fr, p) = measure(&s, &[far.clone(), adc.clone()], 2048, &mut d);
    let at = -20e3;
    let with = line(&fr, &p, at, &mut d);
    let (fr, p) = measure(&s, &[far, block(Type::Lpf, &[1.2, 0.0, 9.0]), adc], 2048, &mut d);
    assert!(with > -21.0 && line(&fr, &p, at, &mut d) < with - 8.0);
}

#[test]
fn a_converter_clips_at_full_scale() {
    let mut d = Dsp::default();
    for (dbm, over) in [(-1.0, false), (6.0, true)] {
        let s = Source { fc_mhz: 3.0, ..src(Kind::Cw, dbm) };
        let fr = run(&s, &[block(Type::Adc, &[8.0, 50.0, 0.0])], &mut d);
        assert_eq!(fr.nodes[1].over, over);
        let sc = Scope::new(&fr, &fr.nodes[1]);
        let top = (0..400).map(|i| sc.rf(i as f64 * 5e-9).abs()).fold(0.0, f64::max);
        // 0 dBm is 316 mV peak across 50 ohms
        assert!(top <= 0.3163, "{top}");
    }
    // a sine 6 dB over full scale keeps 60.9% of its fundamental
    let s = Source { fc_mhz: 3.0, ..src(Kind::Cw, 6.0206) };
    let (fr, p) = measure(&s, &[block(Type::Adc, &[12.0, 50.0, 0.0])], 2048, &mut d);
    near(line(&fr, &p, 0.0, &mut d), 6.0206 + 2.0 * db(0.609), 0.1, "clipped fundamental");
}

#[test]
fn levels_follow_gain_noise_figure_and_limits() {
    let mut d = Dsp::default();
    let s = src(Kind::Qpsk, -70.0);
    let c = [block(Type::Att, &[10.0]), block(Type::Lna, &[20.0, 2.0, -5.0, 60.0])];
    let fr = run(&s, &c, &mut d);
    let v = levels(&c, &fr, &mut d);
    let ktb = db(kt() * fr.sig.bw);
    for (l, (sig, noise)) in v.iter().zip([(-70.0, 0.0), (-80.0, 0.0), (-60.0, 22.0)]) {
        near(db(l.signal), sig, 0.2, "signal");
        near(db(l.noise) - ktb, noise, 0.01, "noise");
    }
    near(v[2].limit.unwrap(), -5.0 - P1_BELOW_IP3 + 19.0, 0.05, "output limit");
    assert!(v[1].limit.is_none());
    // the last entry is what the analyser makes of it
    near(db(v[3].signal / v[3].noise), -70.0 - ktb - plan(&s, &c).nf, 0.2, "SNR at the analyser");
    // a strong neighbour takes gain from signal and noise alike
    let c = [block(Type::Interferer, &[-18.0, 1.6]), block(Type::Lna, &[25.0, 0.8, -20.0])];
    let fr = run(&src(Kind::Qpsk, -62.0), &c, &mut d);
    let v = levels(&c, &fr, &mut d);
    assert!(db(v[2].signal) < -62.0 + 25.0 - 5.0);
    // the limiter of `amplify`, linearised around the neighbour: gain for the signal, mirror for noise
    let u = 2.0 * 10f64.powf(0.2);
    let m = 0.5 * u / (1.0 + u);
    let mirror = db(1.0 + (m / (1.0 - m)).powi(2));
    near(db(v[2].signal / v[2].noise), -62.0 - ktb - 0.8 - mirror, 0.3, "SNR under compression");
}

#[test]
fn clean_signals_sound_clean_and_weak_ones_do_not() {
    let mut d = Dsp::default();
    let mut sinad = |s: &Source, c: &[Block]| {
        let fr = run(s, c, &mut d);
        demodulate(s, &fr, fr.nodes.last().unwrap(), &mut d).map(|a| a.sinad)
    };
    for k in [Kind::Cw, Kind::Am, Kind::Fm, Kind::Ssb, Kind::Morse, Kind::Rtty, Kind::Ft8] {
        let clean = sinad(&src(k, -40.0), &[]).unwrap();
        assert!(clean > 35.0, "{k:?} {clean}");
        let weak = sinad(&src(k, -115.0), &[]).unwrap();
        assert!(weak < 20.0, "{k:?} {weak}");
        // the LO above the signal turns the band around; the receiver follows
        let turned = sinad(&src(k, -40.0), &[block(Type::Mixer, &[500.0, 7.0, -130.0])]).unwrap();
        assert!(turned > 30.0, "{k:?} {turned}");
    }
    let (weak, lna) = (src(Kind::Ssb, -112.0), block(Type::Lna, &[25.0, 0.8, -5.0]));
    let (a, b) = (sinad(&weak, &[]).unwrap(), sinad(&weak, &[lna]).unwrap());
    assert!(b > a + 10.0, "{a} {b}");
    assert!(sinad(&src(Kind::Qpsk, -40.0), &[]).is_none());
}

#[test]
fn free_space_takes_what_the_formula_says() {
    let mut d = Dsp::default();
    // 38 600 km at 2.4 GHz: 191.8 dB
    let s = Source { fc_mhz: 2400.0, ..src(Kind::Cw, 0.0) };
    let c = [block(Type::Path, &[38600.0, 60.0, 500.0])];
    let fr = run(&s, &c, &mut d);
    let v = levels(&c, &fr, &mut d);
    near(db(v[1].signal), -131.8, 0.3, "received level");
    // the noise stays at room temperature
    near(db(v[1].noise), db(kt() * fr.sig.bw), 0.05, "noise");
    // Doppler moves the line
    let (fr, p) = measure(&s, &[block(Type::Path, &[0.1, 0.0, 5000.0])], 2048, &mut d);
    near(line(&fr, &p, 5000.0, &mut d), -(32.45 + 20.0 * (2400.0f64 * 0.1).log10()), 0.2, "shifted line");
    // next to each other, antennas cannot gain power
    assert!(block(Type::Path, &[0.001, 80.0, 0.0]).spec(435.0).gain <= 0.0);
}

#[test]
fn an_echo_spoils_qpsk_but_not_ofdm() {
    let mut d = Dsp::default();
    let mut evm = |k: Kind| {
        let (s, c) = (src(k, -20.0), [block(Type::Echo, &[2.0, -3.0, 0.0])]);
        let fr = run(&s, &c, &mut d);
        symbols(&s, &fr, &fr.nodes[1], &mut d).unwrap().evm
    };
    let (ofdm, qpsk) = (evm(Kind::Ofdm), evm(Kind::Qpsk));
    assert!(ofdm < 5.0 && qpsk > 30.0, "{ofdm} {qpsk}");
}

#[test]
fn an_echo_cuts_notches_where_it_should() {
    let mut d = Dsp::default();
    let s = Source { spacing_khz: 10.0, ..src(Kind::TwoTone, -20.0) };
    for delay in [0.75, 1.5, 3.0] {
        let (fr, p) = measure(&s, &[block(Type::Echo, &[delay, 0.0, 0.0])], 2048, &mut d);
        let (lo, hi) = (line(&fr, &p, -5e3, &mut d), line(&fr, &p, 5e3, &mut d));
        // |1 + exp(-j 2 pi f t)|^2 with f = 5 kHz
        let want = |f: f64| 4.0 * (std::f64::consts::PI * f * delay / 15e3).cos().powi(2);
        for (m, f) in [(lo, -5e3), (hi, 5e3)] {
            let w = -20.0 + db(want(f));
            if w > -60.0 { near(m, w, 0.1, "echo") } else { assert!(m < -60.0, "{m}") }
        }
    }
}

#[test]
fn a_power_sweep_finds_the_data_sheet_values() {
    let mut d = Dsp::default();
    let c = [block(Type::Interferer, &[0.0, 1.6]), block(Type::Lna, &[20.0, 2.0, -5.0, 60.0])];
    let v: Vec<_> = (0..56).map(|i| sweep_step(&src(Kind::Qpsk, 0.0), &c, -90.0 + 2.0 * i as f64, &mut d)).collect();
    let l = linearity(&v);
    near(l.gain, 20.0, 0.1, "gain");
    near(l.iip3.unwrap(), -5.0, 0.4, "IP3");
    near(l.p1db.unwrap(), -5.0 - P1_BELOW_IP3, 0.3, "P1dB");
    // nothing bends in a cable
    let v: Vec<_> = (0..56).map(|i| sweep_step(&src(Kind::Cw, 0.0), &[block(Type::Att, &[10.0])], -90.0 + 2.0 * i as f64, &mut d)).collect();
    let l = linearity(&v);
    assert!(l.iip3.is_none() && l.p1db.is_none());
}

/// HTOOL HT004 (sold as TQP3M9037) at 435 MHz, measured with a tinySA Ultra: gain 25.2 dB, input IP3
/// 2.6 dBm, saturated output 18.6 dBm. From battery and from USB it behaves the same.
#[test]
fn a_real_amplifier_is_followed_into_saturation() {
    let mut d = Dsp::default();
    let amp = [block(Type::Lna, &[25.2, 0.8, 2.6, 18.6])];
    let mut at = |dbm: f64| sweep_step(&src(Kind::Cw, 0.0), &amp, dbm, &mut d);
    for (input, out) in [(-35.5, -10.2), (-19.5, 5.8), (-11.5, 13.2), (-7.5, 16.2), (-4.5, 17.8), (-1.5, 18.8), (2.5, 18.2)] {
        near(at(input).out, out, 0.7, "output");
    }
    for (input, im3) in [(-21.5, -50.6), (-17.5, -40.5), (-13.5, -31.6), (-9.5, -20.6)] {
        // `input` is the level of one tone
        let s = at(input);
        near(s.im3 - s.tone, im3, 3.2, "IM3");
    }
    // the limit shown is the real compression point
    let l = amp[0].limit().unwrap();
    near(at(l).out - l, 24.2, 0.05, "P1dB");
}

#[test]
fn soft_keying_is_narrower() {
    let mut d = Dsp::default();
    let mut far = |rise_ms: f64| {
        let (fr, p) = measure(&Source { rise_ms, ..src(Kind::Morse, -30.0) }, &[], 1024, &mut d);
        db(band(&p, fr.sig.fs, 1000.0, 200.0, &mut d))
    };
    let (hard, soft) = (far(0.0), far(5.0));
    assert!(hard > soft + 20.0, "{hard} {soft}");
}

#[test]
fn slow_modes_have_their_real_timing() {
    let mut d = Dsp::default();
    let g = |k: Kind, d: &mut Dsp| Source { wpm: 20.0, ..src(k, -30.0) }.generate(d);
    // PARIS at 20 words a minute takes three seconds; an FT8 transmission 12.64 s
    near(16384.0 / g(Kind::Morse, &mut d).fs, 3.0, 1e-9, "word");
    near(g(Kind::Ft8, &mut d).span, 12.64, 1e-9, "FT8");
    near(g(Kind::Rtty, &mut d).fs / 64.0, 45.45, 1e-9, "baud");
    // the points of every constellation have unit power
    for k in [Kind::Psk8, Kind::Apsk16, Kind::Qam64] {
        let s = g(k, &mut d);
        let p = s.syms.iter().map(|z| z.norm_sqr()).sum::<f64>() / s.syms.len() as f64;
        near(p, 1.0, 0.04, k.name());
    }
}
