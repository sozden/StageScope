//! Setups, pictures and recordings on disk.

use std::path::{Path, PathBuf};

use eframe::egui::ColorImage;
use serde::{Deserialize, Serialize};
use stagescope::C;
use stagescope::chain::Block;
use stagescope::lang::t;
use stagescope::signal::Source;

/// Stages a file may hold.
const MOST: usize = 64;

/// A signal and its chain, as text that can also be edited by hand.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Setup {
    pub source: Source,
    pub chain: Vec<Block>,
}

impl Setup {
    pub fn to_text(&self) -> Result<String, String> {
        ron::ser::to_string_pretty(self, Default::default()).map_err(|e| e.to_string())
    }

    /// Values outside their range are brought back into it.
    pub fn from_text(s: &str) -> Result<Setup, String> {
        let mut v: Setup = ron::from_str(s).map_err(|e| e.to_string())?;
        v.source.tidy();
        v.chain.truncate(MOST);
        v.chain.iter_mut().for_each(Block::tidy);
        Ok(v)
    }
}

pub enum What {
    Setup,
    Picture,
    Recording,
}

impl What {
    fn dialog(&self) -> rfd::FileDialog {
        let (name, ext, file) = match self {
            What::Setup => ("StageScope", "stagescope", "setup.stagescope"),
            What::Picture => ("PNG", "png", "stagescope.png"),
            What::Recording => ("WAV", "wav", "stagescope-iq.wav"),
        };
        rfd::FileDialog::new().add_filter(name, &[ext]).set_file_name(file)
    }

    pub fn ask_save(&self) -> Option<PathBuf> {
        self.dialog().save_file()
    }
}

pub fn ask_open() -> Option<PathBuf> {
    rfd::FileDialog::new().add_filter("StageScope", &["stagescope"]).pick_file()
}

pub fn open(path: &Path) -> Result<Setup, String> {
    let s = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    Setup::from_text(&s).map_err(|e| format!("{}: {e}", t("Not a StageScope setup", "StageScope düzeneği değil")))
}

pub fn save_picture(path: &Path, img: &ColorImage) -> Result<(), String> {
    let f = std::fs::File::create(path).map_err(|e| e.to_string())?;
    let mut e = png::Encoder::new(std::io::BufWriter::new(f), img.size[0] as u32, img.size[1] as u32);
    e.set_color(png::ColorType::Rgb);
    e.set_depth(png::BitDepth::Eight);
    let data: Vec<u8> = img.pixels.iter().flat_map(|p| [p.r(), p.g(), p.b()]).collect();
    e.write_header().and_then(|mut w| w.write_image_data(&data)).map_err(|e| e.to_string())
}

/// I and Q as the two channels of a 32-bit float WAV file, which SDR programs open. The frame
/// joins onto itself, so it is repeated without a break until `seconds` are full.
pub fn wav(iq: &[C], fs: f64, seconds: f64) -> Vec<u8> {
    let top = iq.iter().map(|z| z.re.abs().max(z.im.abs())).fold(1e-30, f64::max);
    let times = (seconds * fs / iq.len() as f64).ceil().max(1.0) as usize;
    let size = (iq.len() * times * 8) as u32;
    let rate = fs.round() as u32;
    let mut b = Vec::with_capacity(size as usize + 58);
    b.extend(b"RIFF");
    b.extend((size + 50).to_le_bytes());
    b.extend(b"WAVEfmt ");
    b.extend(18u32.to_le_bytes());
    b.extend([3u16, 2].map(u16::to_le_bytes).concat()); // IEEE float, two channels
    b.extend([rate, rate * 8].map(u32::to_le_bytes).concat());
    b.extend([8u16, 32, 0].map(u16::to_le_bytes).concat());
    b.extend(b"fact");
    b.extend([4u32, size / 8].map(u32::to_le_bytes).concat());
    b.extend(b"data");
    b.extend(size.to_le_bytes());
    for z in std::iter::repeat_n(iq, times).flatten() {
        b.extend([z.re, z.im].map(|v| ((v * 0.7 / top) as f32).to_le_bytes()).concat());
    }
    b
}

/// A chain from a file may lean on stage numbers of its own; here every stage gets a new one.
pub fn renumber(chain: &mut [Block], next: &mut u64) {
    for b in chain {
        *next += 1;
        b.id = *next;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use stagescope::preset;

    #[test]
    fn every_experiment_survives_a_file() {
        for p in &preset::ALL {
            let mut id = 0;
            let (source, chain) = p.build(|| {
                id += 1;
                id
            });
            let a = Setup { source, chain };
            assert_eq!(Setup::from_text(&a.to_text().unwrap()).unwrap(), a);
        }
    }

    #[test]
    fn bad_values_and_bad_files_do_no_harm() {
        let text = "(source:(kind:Qpsk,dbm:NaN,rate_khz:0.0,fc_mhz:-5.0),chain:[(id:1,ty:Adc,on:true,p:(99.0,0.0,inf))])";
        let s = Setup::from_text(text).unwrap();
        assert_eq!((s.source.dbm, s.source.rate_khz, s.source.fc_mhz), (-30.0, 25.0, 1.0));
        assert_eq!(s.chain[0].p, [16.0, 1.0, 10.0, 0.0, 0.0]);
        assert!(Setup::from_text("hello").is_err());
    }

    #[test]
    fn files_from_before_the_saturation_setting_open() {
        let text = "(source:(kind:Cw),chain:[(id:1,ty:Lna,on:true,p:(20.0,2.0,-5.0)),(id:2,ty:Att,on:true,p:(10.0,0.0,0.0))])";
        let s = Setup::from_text(text).unwrap();
        assert_eq!((s.chain[0].p, s.chain[1].p), ([20.0, 2.0, -5.0, 15.0, 0.0], [10.0, 0.0, 0.0, 0.0, 0.0]));
    }

    #[test]
    fn mixers_from_before_the_spurs_have_a_clean_lo() {
        let text = "(source:(kind:Cw),chain:[(id:1,ty:Mixer,on:true,p:(425.0,7.0,-95.0))])";
        assert_eq!(Setup::from_text(text).unwrap().chain[0].p, [425.0, 7.0, -95.0, -80.0, 40.0]);
    }

    #[test]
    fn a_picture_can_be_read_back() {
        let p = std::env::temp_dir().join("stagescope-test.png");
        let red = eframe::egui::Color32::from_rgb(200, 10, 20);
        save_picture(&p, &ColorImage::filled([3, 2], red)).unwrap();
        let file = std::io::BufReader::new(std::fs::File::open(&p).unwrap());
        let mut r = png::Decoder::new(file).read_info().unwrap();
        let mut b = vec![0; 18];
        r.next_frame(&mut b).unwrap();
        assert_eq!((r.info().width, r.info().height, &b[..3]), (3, 2, &[200u8, 10, 20][..]));
        let _ = std::fs::remove_file(p);
    }

    #[test]
    fn a_recording_has_a_sound_header() {
        let b = wav(&vec![C::new(0.5, -1.0); 1000], 48000.4, 0.05);
        let u = |i: usize| u32::from_le_bytes(b[i..i + 4].try_into().unwrap()) as usize;
        assert_eq!((u(4) + 8, u(24), u(46), u(54)), (b.len(), 48000, 3000, 3000 * 8));
        assert_eq!(b.len(), 58 + 3000 * 8);
        assert_eq!(f32::from_le_bytes(b[62..66].try_into().unwrap()), -0.7);
    }
}
