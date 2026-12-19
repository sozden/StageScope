//! Writes the modulator output and the chain output of one experiment as raw complex f64,
//! for tools/bench.py, which sends them through a real transmitter.
//! Usage: bench_iq <am|fm|qpsk|pa> <folder>

use std::io::Write;

use stagescope::chain::{Block, Type, run};
use stagescope::dsp::Dsp;
use stagescope::preset;
use stagescope::signal::{Kind, Source};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (src, chain): (Source, Vec<Block>) = match a[1].as_str() {
        "am" => preset::ALL[0].build(|| 0),
        "fm" => preset::ALL[1].build(|| 0),
        "qpsk" => (Source { kind: Kind::Qpsk, dbm: 0.0, ..Default::default() }, vec![]),
        "pa" => preset::ALL[4].build(|| 0),
        s => panic!("unknown experiment {s}"),
    };
    assert!(chain.iter().all(|b| b.ty != Type::Mixer), "the mixer moves the carrier");
    let fr = run(&src, &chain, &mut Dsp::default());
    for (name, nd) in [("in", &fr.nodes[0]), ("out", fr.nodes.last().unwrap())] {
        let mut f = std::fs::File::create(format!("{}/{}-{name}.iq", a[2], a[1])).unwrap();
        for z in nd.iq.iter() {
            f.write_all(&[z.re.to_le_bytes(), z.im.to_le_bytes()].concat()).unwrap();
        }
    }
    println!("{}", fr.sig.fs);
}
