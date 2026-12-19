//! The calculations against textbook formulas.

use stagescope::chain::{Block, Frame, IP2_ABOVE_IP3, P1_BELOW_IP3, Type, What, plan, run};
use stagescope::dsp::Dsp;
use stagescope::measure::{SA_NF, Scope, WIDE, band, lines, rbw, spectrum, symbols, wide};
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
