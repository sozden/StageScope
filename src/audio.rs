//! The demodulated sound on the sound card.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};
use stagescope::demod::Audio;
use stagescope::lang::t;

/// Blend from one frame to the next, s.
const BLEND: f64 = 0.006;

fn name(d: &cpal::Device) -> Option<String> {
    d.description().ok().map(|d| d.name().to_string())
}

/// The names of all sound outputs.
pub fn outputs() -> Vec<String> {
    let all = cpal::default_host().output_devices();
    all.map(|d| d.filter_map(|d| name(&d)).collect()).unwrap_or_default()
}

/// What the sound card should be playing now.
#[derive(Default)]
struct Wanted {
    /// `None` is silence.
    sound: Option<Arc<Audio>>,
    volume: f64,
}

/// Plays the newest frame over and over, on the thread of the sound card: a slow picture does not
/// interrupt it. Playing stops when this is dropped.
pub struct Player {
    /// The output in use.
    pub output: String,
    _stream: cpal::Stream,
    wanted: Arc<Mutex<Wanted>>,
    lost: Arc<AtomicBool>,
}

impl Player {
    /// Opens the output called `want`, or the default one when there is no such output.
    pub fn open(want: Option<&str>) -> Result<Player, String> {
        let host = cpal::default_host();
        let named = want.and_then(|w| host.output_devices().ok()?.find(|d| name(d).as_deref() == Some(w)));
        let device = named
            .or_else(|| host.default_output_device())
            .ok_or(t("No sound card found", "Ses kartı bulunamadı"))?;
        let supported = device.default_output_config().map_err(|e| e.to_string())?;
        let config = supported.config();
        let (wanted, lost) = (Arc::default(), Arc::default());
        let stream = match supported.sample_format() {
            SampleFormat::F32 => build::<f32>(&device, config, &wanted, &lost),
            SampleFormat::I16 => build::<i16>(&device, config, &wanted, &lost),
            SampleFormat::U16 => build::<u16>(&device, config, &wanted, &lost),
            SampleFormat::I32 => build::<i32>(&device, config, &wanted, &lost),
            f => Err(format!("{f:?}")),
        }?;
        stream.play().map_err(|e| e.to_string())?;
        Ok(Player { output: name(&device).unwrap_or_default(), _stream: stream, wanted, lost })
    }

    pub fn set(&self, sound: Option<Arc<Audio>>, volume: f64) {
        if let Ok(mut w) = self.wanted.lock() {
            *w = Wanted { sound, volume };
        }
    }

    /// The output has gone, for example because Windows set it up anew.
    pub fn lost(&self) -> bool {
        self.lost.load(Ordering::Relaxed)
    }
}

fn build<T: SizedSample + FromSample<f32>>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    wanted: &Arc<Mutex<Wanted>>,
    lost: &Arc<AtomicBool>,
) -> Result<cpal::Stream, String> {
    let channels = config.channels.max(1) as usize;
    let (wanted, lost) = (wanted.clone(), lost.clone());
    let mut joiner = Joiner::new(f64::from(config.sample_rate));
    device
        .build_output_stream(
            config,
            move |data: &mut [T], _| {
                if let Ok(w) = wanted.try_lock() {
                    joiner.want(&w.sound, w.volume);
                }
                for frame in data.chunks_exact_mut(channels) {
                    frame.fill(T::from_sample(joiner.next()));
                }
            },
            move |e| {
                eprintln!("audio: {e}");
                // these pass by themselves
                if !matches!(e.kind(), cpal::ErrorKind::Xrun | cpal::ErrorKind::RealtimeDenied) {
                    lost.store(true, Ordering::Relaxed);
                }
            },
            None,
        )
        .map_err(|e| e.to_string())
}

/// Turns separate frames into one unbroken sound. The signal runs through the end of a frame into
/// its beginning, so every frame can take over from the one before at the same place.
struct Joiner {
    rate: f64,
    old: Option<Arc<Audio>>,
    new: Option<Arc<Audio>>,
    /// The frame to blend to after this one.
    next: Option<Arc<Audio>>,
    /// How much of `new` is heard, up to one.
    k: f64,
    /// s since the beginning of the frame.
    pos: f64,
    volume: f64,
    target: f64,
}

impl Joiner {
    fn new(rate: f64) -> Joiner {
        Joiner { rate, old: None, new: None, next: None, k: 1.0, pos: 0.0, volume: 0.0, target: 0.0 }
    }

    fn want(&mut self, a: &Option<Arc<Audio>>, volume: f64) {
        self.next.clone_from(a);
        self.target = volume;
    }

    fn next(&mut self) -> f32 {
        let same = |a: &Option<Arc<Audio>>, b: &Option<Arc<Audio>>| match (a, b) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (a, b) => a.is_none() && b.is_none(),
        };
        if self.k >= 1.0 && !same(&self.new, &self.next) {
            self.old = std::mem::replace(&mut self.new, self.next.clone());
            self.k = 0.0;
        }
        let step = 1.0 / (BLEND * self.rate);
        self.k = (self.k + step).min(1.0);
        self.volume += (self.target - self.volume) * step;
        let at = |a: &Option<Arc<Audio>>| match a {
            Some(a) if !a.wave.is_empty() => cubic(&a.wave, self.pos * a.fs % a.wave.len() as f64),
            _ => 0.0,
        };
        let v = if self.k < 1.0 { at(&self.old) * (1.0 - self.k) } else { 0.0 } + at(&self.new) * self.k;
        self.pos += 1.0 / self.rate;
        if let Some(a) = self.new.as_ref().filter(|_| self.k >= 1.0) {
            self.pos %= a.wave.len().max(1) as f64 / a.fs;
        }
        (v * self.volume).clamp(-1.0, 1.0) as f32
    }
}

/// Catmull-Rom interpolation in a circular record.
fn cubic(v: &[f64], p: f64) -> f64 {
    let (n, i) = (v.len(), p as usize);
    let f = p - i as f64;
    let [a, b, c, d] = [i + n - 1, i, i + 1, i + 2].map(|k| v[k % n]);
    b + 0.5 * f * (c - a + f * (2.0 * a - 5.0 * b + 4.0 * c - d + f * (3.0 * (b - c) + d - a)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    fn sine(n: usize, fs: f64, k: f64) -> Option<Arc<Audio>> {
        let wave = (0..n).map(|i| (TAU * k * i as f64 / n as f64).sin()).collect();
        Some(Arc::new(Audio { wave, sent: vec![], fs, sinad: 0.0 }))
    }

    /// Silent, but needs a sound card: `cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn the_sound_card_plays_without_the_picture() {
        let p = Player::open(None).unwrap();
        let a = sine(16384, 40e3, 410.0);
        p.set(a.clone(), 0.0);
        // the window does nothing for a second, yet the sound card has taken the frame
        std::thread::sleep(std::time::Duration::from_secs(1));
        assert!(!p.lost());
        assert!(Arc::strong_count(a.as_ref().unwrap()) > 2);
    }

    #[test]
    fn frames_join_without_a_break() {
        let (n, fs, k) = (16384, 40e3, 410.0);
        let mut j = Joiner::new(48e3);
        let mut sound = vec![];
        for i in 0..40 {
            // a new frame every time, and blocks shorter than the blend
            j.want(&sine(n, fs, k), 1.0);
            sound.extend((0..100 + 57 * i).map(|_| j.next()));
        }
        let w = TAU * k * fs / n as f64 / 48e3;
        for (i, v) in sound.iter().enumerate().skip(6000) {
            assert!((f64::from(*v) - (w * i as f64).sin()).abs() < 2e-3, "{i}: {v}");
        }
    }

    #[test]
    fn sound_goes_on_and_ends_softly() {
        let mut j = Joiner::new(48e3);
        j.want(&sine(16384, 40e3, 410.0), 1.0);
        // ten seconds with no word from the picture
        let v: Vec<f32> = (0..480_000).map(|_| j.next()).collect();
        assert!(v[470_000..].iter().fold(0.0f32, |m, x| m.max(x.abs())) > 0.99);
        // another kind of signal, then silence: no jumps
        let mut last = v[479_999];
        for a in [sine(131_072, 10e3, 5000.0), None] {
            j.want(&a, 1.0);
            for _ in 0..5000 {
                let x = j.next();
                assert!((x - last).abs() < 0.15, "{last} {x}");
                last = x;
            }
        }
        assert_eq!(last, 0.0);
    }
}
