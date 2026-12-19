//! The window: block diagram on top, experiments and settings left, screens in the middle, readings right.

use std::sync::Arc;
use std::time::Duration;

use eframe::egui::{
    self, Align, Align2, ColorImage, ComboBox, Key, Layout, Pos2, Rect, RichText, ScrollArea, Sense, Slider, Stroke,
    StrokeKind, TextureHandle, TextureOptions, Ui, UiBuilder, pos2, vec2,
};
use stagescope::chain::{Block, Frame, Level, Node, P1_BELOW_IP3, Plan, Type, levels, plan, run};
use stagescope::demod::{Audio, demodulate};
use stagescope::dsp::Dsp;
use stagescope::lang::{set_turkish, t, turkish};
use stagescope::measure::{
    Line, SA_IP3, Scope, Sweep, Symbols, WIDE_RBW, band, linearity, lines, rbw, row, spectrum, sweep_step, symbols, wide,
};
use stagescope::signal::{Kind, Source};
use stagescope::{C, db, lin, preset};

use serde::{Deserialize, Serialize};

use crate::audio::{self, Player};
use crate::files::{self, Setup, What};
use crate::plot::{self, Marks, ScopeAxes, Symbol, Wave};
use crate::theme::{self, DIM, INK, LINE, OFF, PAPER, RED, REF, num, si};

#[derive(Clone, Copy, PartialEq)]
enum Sel {
    Message,
    Modulator,
    Block(u64),
}

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
enum Thumbs {
    Spectrum,
    Scope,
    Both,
}

#[derive(Clone, Copy, PartialEq)]
enum Lower {
    Scope,
    Waterfall,
    Levels,
    Sweep,
}

/// What is kept between sessions.
#[derive(Serialize, Deserialize)]
#[cfg_attr(feature = "shot", allow(dead_code))]
struct Saved {
    turkish: bool,
    src: Source,
    chain: Vec<Block>,
    preset: Option<usize>,
    thumbs: Thumbs,
    wide: bool,
    #[serde(default = "half")]
    volume: f64,
    /// Name of the sound output; none is the default one.
    #[serde(default)]
    output: Option<String>,
}

fn half() -> f64 {
    0.5
}

/// Running average and peak hold.
#[derive(Default)]
struct Trace {
    avg: Vec<f64>,
    max: Vec<f64>,
    count: u32,
}

impl Trace {
    fn add(&mut self, p: &[f64], average: bool) {
        if self.avg.len() != p.len() {
            *self = Trace { avg: p.to_vec(), max: p.to_vec(), count: 1 };
            return;
        }
        self.count += 1;
        let a = if average { (1.0 / f64::from(self.count)).max(0.08) } else { 1.0 };
        for ((v, m), p) in self.avg.iter_mut().zip(&mut self.max).zip(p) {
            *v += a * (p - *v);
            *m = m.max(*p);
        }
    }
}

const WF: [usize; 2] = [512, 160];
/// Input levels of the power sweep, dBm.
const SWEEP: (f64, f64, f64) = (-90.0, 20.0, 2.0);

pub struct App {
    src: Source,
    chain: Vec<Block>,
    next_id: u64,
    sel: Sel,
    /// The probe as an index into `Frame::nodes`; beyond the end means the last one.
    probe: usize,
    preset: Option<usize>,
    running: bool,
    thumbs: Thumbs,
    lower: Lower,
    wide: bool,
    wide_out: Trace,
    wide_span: f64,
    wide_top: f64,
    lines: Vec<Line>,
    compare: bool,
    normalise: bool,
    nfft: usize,
    zoom: f64,
    average: bool,
    hold: bool,
    wave: Wave,
    /// Oscilloscope time per division; `None` follows the signal.
    tdiv: Option<f64>,
    vdiv: f64,
    top: f64,

    dsp: Dsp,
    frame: Frame,
    plan: Plan,
    out: Trace,
    input: Trace,
    small: Vec<Vec<f64>>,
    syms: Option<Symbols>,
    wf: ColorImage,
    wf_tex: Option<TextureHandle>,
    /// The frame a slow waterfall is working through, and how far it has come.
    wf_node: Option<Node>,
    wf_at: usize,
    /// Levels drawn white and black, dB.
    wf_scale: Option<(f64, f64)>,
    sweep: Vec<Sweep>,
    /// Where the next screenshot goes.
    picture: Option<std::path::PathBuf>,
    /// How often a window that opened too small was asked to grow.
    grown: u8,
    /// A message about the last file, and when it disappears.
    notice: Option<(String, f64)>,
    last: f64,
    stale: bool,
    /// Markers of the channel view (Hz from the carrier) and of the wideband view (Hz).
    marks: [Marks; 2],
    /// The marker under the mouse button.
    held: Option<usize>,
    levels: Vec<Level>,
    sound: Option<Arc<Audio>>,
    player: Option<Player>,
    sound_error: Option<String>,
    volume: f64,
    output: Option<String>,
    /// Filled while the list is open.
    outputs: Vec<String>,
    drag: Option<u64>,
    #[cfg(feature = "shot")]
    shot: u32,
}

impl App {
    pub fn new(cc: &eframe::CreationContext) -> Self {
        theme::setup(&cc.egui_ctx);
        let src = Source::default();
        let mut a = App {
            plan: plan(&src, &[]),
            src,
            chain: vec![],
            next_id: 1,
            sel: Sel::Modulator,
            probe: usize::MAX,
            grown: 0,
            preset: None,
            running: true,
            thumbs: Thumbs::Both,
            lower: Lower::Scope,
            wide: false,
            wide_out: Trace::default(),
            wide_span: 1.0,
            wide_top: 0.0,
            lines: vec![],
            compare: true,
            normalise: false,
            nfft: 2048,
            zoom: 1.0,
            average: true,
            hold: false,
            wave: Wave::Rf,
            tdiv: None,
            vdiv: 1.0,
            top: 0.0,
            dsp: Dsp::default(),
            frame: Frame::default(),
            out: Trace::default(),
            input: Trace::default(),
            small: vec![],
            syms: None,
            wf: ColorImage::filled(WF, PAPER),
            wf_tex: None,
            wf_node: None,
            wf_at: 0,
            wf_scale: None,
            sweep: vec![],
            picture: None,
            notice: None,
            last: 0.0,
            stale: true,
            marks: [[None; 2]; 2],
            held: None,
            levels: vec![],
            sound: None,
            player: None,
            sound_error: None,
            volume: half(),
            output: None,
            outputs: vec![],
            drag: None,
            #[cfg(feature = "shot")]
            shot: 0,
        };
        a.load(4);
        #[cfg(not(feature = "shot"))]
        if let Some(s) = cc.storage.and_then(|s| eframe::get_value::<Saved>(s, "bench")) {
            set_turkish(s.turkish);
            a.next_id = s.chain.iter().map(|b| b.id).max().unwrap_or(0) + 1;
            a.sel = s.chain.last().map_or(Sel::Modulator, |b| Sel::Block(b.id));
            (a.src, a.chain, a.thumbs, a.wide) = (s.src, s.chain, s.thumbs, s.wide);
            a.src.tidy();
            a.chain.iter_mut().for_each(Block::tidy);
            (a.volume, a.output) = (s.volume, s.output);
            a.preset = s.preset.filter(|i| *i < preset::ALL.len());
        }
        #[cfg(feature = "shot")]
        a.shot_setup();
        a
    }

    fn load(&mut self, i: usize) {
        let mut id = self.next_id;
        (self.src, self.chain) = preset::ALL[i].build(|| {
            id += 1;
            id
        });
        self.next_id = id + 1;
        self.sel = self.chain.last().map_or(Sel::Modulator, |b| Sel::Block(b.id));
        self.probe = usize::MAX;
        self.preset = Some(i);
        // so narrow that its steps only show close up
        self.zoom = if self.src.kind == Kind::Ft8 { 4.0 } else { 1.0 };
        self.wide = preset::ALL[i].wide;
        self.tdiv = None;
        self.marks = [[None; 2]; 2];
        self.stale = true;
    }

    fn at(&self) -> usize {
        // right after a click the chain can be longer than the frame measured before it
        self.probe.min(self.chain.len()).min(self.frame.nodes.len() - 1)
    }

    fn select(&mut self, s: Sel) {
        self.sel = s;
        self.probe = match s {
            Sel::Message | Sel::Modulator => 0,
            Sel::Block(id) => self.chain.iter().position(|b| b.id == id).map_or(usize::MAX, |i| i + 1),
        };
        self.stale = true;
    }

    fn selected(&self) -> Option<usize> {
        let Sel::Block(id) = self.sel else { return None };
        self.chain.iter().position(|b| b.id == id)
    }

    fn add(&mut self, ty: Type) {
        let i = match self.sel {
            Sel::Message | Sel::Modulator => 0,
            Sel::Block(_) => self.selected().map_or(self.chain.len(), |i| i + 1),
        };
        self.next_id += 1;
        let mut b = Block::new(self.next_id, ty);
        if ty == Type::Far {
            // the most telling place: the image of the next mixer
            let f = self.frame.nodes.get(i).map_or(self.src.fc_mhz, |n| n.f_mhz);
            let mixer = self.chain[i..].iter().find(|b| b.ty == Type::Mixer);
            b.p[0] = mixer.map(|m| 2.0 * m.p[0] - f).filter(|x| *x >= 1.0).unwrap_or(1.2 * f);
        }
        self.chain.insert(i, b);
        self.select(Sel::Block(self.next_id));
    }

    fn remove(&mut self) {
        let Some(i) = self.selected() else { return };
        self.chain.remove(i);
        self.select(match i {
            0 => Sel::Modulator,
            i => Sel::Block(self.chain[i - 1].id),
        });
    }

    fn shift(&mut self, id: u64, to: usize) {
        let Some(i) = self.chain.iter().position(|b| b.id == id) else { return };
        let b = self.chain.remove(i);
        self.chain.insert(to.min(self.chain.len()), b);
        self.select(Sel::Block(id));
    }

    /// Makes a new frame and measures it.
    fn step(&mut self) {
        if std::mem::take(&mut self.stale) {
            self.out = Trace::default();
            self.input = Trace::default();
            self.wide_out = Trace::default();
            self.top = f64::NAN;
            self.vdiv = 0.0;
            self.levels.clear();
            self.sweep.clear();
            (self.wf_at, self.wf_node, self.wf_scale) = (0, None, None);
            self.wf = ColorImage::filled(WF, PAPER);
        }
        self.frame = run(&self.src, &self.chain, &mut self.dsp);
        self.plan = plan(&self.src, &self.chain[..self.at()]);
        let (fs, at) = (self.frame.sig.fs, self.at());
        let p = spectrum(&self.frame.nodes[at], fs, self.nfft, &mut self.dsp);
        self.out.add(&p, self.average);
        let q = spectrum(&self.frame.nodes[0], fs, self.nfft, &mut self.dsp);
        self.input.add(&q, self.average);
        self.small = self.frame.nodes.iter().map(|n| spectrum(n, fs, 1024, &mut self.dsp)).collect();
        self.syms = symbols(&self.src, &self.frame, &self.frame.nodes[at], &mut self.dsp);

        self.sound = demodulate(&self.src, &self.frame, &self.frame.nodes[at], &mut self.dsp).map(Arc::new);
        if self.lower == Lower::Levels {
            let new = levels(&self.chain, &self.frame, &mut self.dsp);
            if self.levels.len() == new.len() {
                for (l, n) in self.levels.iter_mut().zip(new) {
                    l.signal += 0.15 * (n.signal - l.signal);
                    l.total += 0.15 * (n.total - l.total);
                }
            } else {
                self.levels = new;
            }
        }

        let mut peak = db(self.out.avg.iter().copied().fold(0.0, f64::max));
        if self.compare && !self.normalise {
            peak = peak.max(db(self.input.avg.iter().copied().fold(0.0, f64::max)));
        }
        if !(self.top - 28.0..self.top - 3.0).contains(&peak) {
            self.top = (peak / 10.0).ceil() * 10.0 + 10.0;
        }
        let sc = Scope::new(&self.frame, &self.frame.nodes[at]);
        let mut v = sc.peak(self.span());
        if self.compare {
            // make room for the input trace, unless that would hide the output
            let g = if self.normalise { lin(self.plan.gain).sqrt() } else { 1.0 };
            let i = Scope::new(&self.frame, &self.frame.nodes[0]).peak(self.span()) * g;
            v = v.max(if i < 5.0 * v { i } else { 0.0 });
        }
        if !(1.4 * self.vdiv..3.95 * self.vdiv).contains(&v) {
            self.vdiv = round_up(v / 3.8);
        }
        self.slow_waterfall(&p);
        if self.lower == Lower::Sweep {
            let chain = &self.chain[..at];
            for _ in 0..2 {
                let x = self.sweep.last().map_or(SWEEP.0, |s| s.input + SWEEP.2);
                if x <= SWEEP.1 {
                    self.sweep.push(sweep_step(&self.src, chain, x, &mut self.dsp));
                }
            }
        }
        if self.wide {
            let nd = &self.frame.nodes[at];
            self.lines = lines(nd);
            let far = self.lines.iter().map(|l| l.f_mhz).fold(0.0, f64::max);
            // sampled signals have nothing above half the sample rate
            self.wide_span = nd.adc.map_or((1.14 * far).max(3.4 * nd.f_mhz).max(1e-3), |a| a.rate_hz / 2e6);
            let floor = stagescope::kt() * lin(self.plan.nf + self.plan.gain);
            let v = wide(&self.lines, self.wide_span, floor, &mut self.dsp);
            self.wide_out.add(&v, self.average);
            let peak = db(self.wide_out.avg.iter().copied().fold(0.0, f64::max));
            self.wide_top = (peak / 10.0).ceil() * 10.0 + 10.0;
        }
    }

    /// 5 dB divisions for weak signals, 10 dB for strong ones.
    fn range(&self) -> f64 {
        if self.top <= -70.0 { 50.0 } else { 100.0 }
    }

    fn span(&self) -> f64 {
        let sig = &self.frame.sig;
        let sc = Scope::new(&self.frame, &self.frame.nodes[self.at()]);
        self.tdiv.map_or(sig.span, |d| d * 10.0).min(sc.max_span())
    }

    /// Long frames fill several rows, so that keying and frequency steps show.
    fn slow_waterfall(&mut self, p: &[f64]) {
        let Some((len, hop)) = self.src.kind.rows() else {
            let (top, range) = (self.top, self.range());
            return self.waterfall(p, top - 0.95 * range, top - 0.1 * range);
        };
        for _ in 0..3 {
            let now = &self.frame.nodes[self.at()];
            let nd = self.wf_node.get_or_insert_with(|| now.clone());
            let v = row(nd, self.wf_at, len, 1024, self.frame.sig.fs, &mut self.dsp);
            // from just above the noise, or from 60 dB below the signal when there is none
            let mut s = v.clone();
            let mid = s.len() / 2;
            let noise = db(*s.select_nth_unstable_by(mid, f64::total_cmp).1);
            let peak = db(v.iter().copied().fold(0.0, f64::max)).max(noise + 12.0);
            let (lo, hi) = self.wf_scale.unwrap_or((noise, peak));
            let hi = if peak > hi { peak } else { hi + 0.01 * (peak - hi) };
            let lo = lo + 0.1 * (noise - lo);
            self.wf_scale = Some((lo, hi));
            self.waterfall(&v, (lo + 3.0).max(hi - 60.0), hi + 2.0);
            self.wf_at += hop;
            if self.wf_at >= stagescope::N {
                (self.wf_at, self.wf_node) = (0, None);
            }
        }
    }

    /// Adds a row; `white` and `black` are the levels in dB drawn in those colours.
    fn waterfall(&mut self, p: &[f64], white: f64, black: f64) {
        let [w, h] = WF;
        self.wf.pixels.copy_within(0..w * (h - 1), w);
        let n = p.len() as f64;
        for i in 0..w {
            let a = |i: usize| ((i as f64 / w as f64 - 0.5) * plot::SPAN / self.zoom + 0.5) * n;
            let (lo, hi) = (a(i) as usize, (a(i + 1) as usize).max(a(i) as usize + 1));
            let m = p[lo..hi.min(p.len())].iter().copied().fold(0.0, f64::max);
            let v = ((db(m) - white) / (black - white)).clamp(0.0, 1.0);
            self.wf.pixels[i] = heat(v as f32);
        }
    }
}

/// The first number of the 1-2-5 series that is not below `x`.
fn round_up(x: f64) -> f64 {
    let k = 10f64.powf(x.max(1e-12).log10().floor());
    [1.0, 2.0, 5.0, 10.0].into_iter().map(|m| m * k).find(|v| *v >= x * 0.999).unwrap_or(10.0 * k)
}

/// White to red to black.
fn heat(v: f32) -> egui::Color32 {
    let (a, b, t) = if v < 0.6 { (PAPER, RED, v / 0.6) } else { (RED, INK, (v - 0.6) / 0.4) };
    a.lerp_to_gamma(b, t)
}

impl eframe::App for App {
    #[cfg(not(feature = "shot"))]
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        let s = Saved {
            turkish: turkish(),
            src: self.src.clone(),
            chain: self.chain.clone(),
            preset: self.preset,
            thumbs: self.thumbs,
            wide: self.wide,
            volume: self.volume,
            output: self.output.clone(),
        };
        eframe::set_value(storage, "bench", &s);
    }

    /// `RFT_DRAG=x0,y0,x1,y1`: presses, drags and releases the mouse.
    #[cfg(feature = "shot")]
    fn raw_input_hook(&mut self, _: &egui::Context, raw: &mut egui::RawInput) {
        let v = std::env::var("RFT_DRAG").unwrap_or_default();
        let v: Vec<f32> = v.split(',').filter_map(|x| x.parse().ok()).collect();
        let [x0, y0, x1, y1] = v[..] else { return };
        let (a, b) = (pos2(x0, y0), pos2(x1, y1));
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        let mut e = |x| raw.events.push(x);
        match self.shot {
            5 => e(egui::Event::PointerMoved(a)),
            6 => e(button(a, true)),
            t @ 7..=14 => e(egui::Event::PointerMoved(a.lerp(b, (t - 6) as f32 / 8.0))),
            15 => e(button(b, false)),
            _ => {}
        }
    }

    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        // some Wayland desktops open the window at 640×480, whatever size was asked for
        let now = ui.ctx().viewport_rect().size();
        if self.grown < 5 && (now.x < SMALLEST[0] - 1.0 || now.y < SMALLEST[1] - 1.0) {
            self.grown += 1;
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::InnerSize(SIZE.into()));
        }
        self.draw(ui);
    }
}

/// The window at the first start, and the smallest one that still holds everything.
pub const SIZE: [f32; 2] = [1440.0, 920.0];
pub const SMALLEST: [f32; 2] = [1280.0, 700.0];

impl App {
    fn draw(&mut self, ui: &mut Ui) {
        let now = ui.input(|i| i.time);
        self.dsp.time = now;
        if self.stale || (self.running && now - self.last > 0.06) {
            self.last = now;
            self.step();
        }
        if self.player.as_ref().is_some_and(Player::lost) {
            self.listen(true);
        }
        if let Some(p) = &self.player {
            p.set(self.sound.clone().filter(|_| self.running), 2.0 * self.volume * self.volume);
        }
        if self.running {
            ui.ctx().request_repaint_after(Duration::from_millis(60));
        }
        if !ui.ctx().egui_wants_keyboard_input() {
            if ui.input(|i| i.key_pressed(Key::Delete)) {
                self.remove();
            }
            if ui.input(|i| i.key_pressed(Key::Space)) {
                self.running = !self.running;
            }
        }
        let key = |k| ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, k));
        if key(Key::O) {
            self.open(now);
        }
        if key(Key::S) {
            self.save_setup(now);
        }
        self.take_picture(ui.ctx(), now);

        let full = ui.max_rect();
        ui.painter().rect_filled(full, 0.0, PAPER);
        let inner = full.shrink2(vec2(18.0, 10.0));
        let thumbs = if self.thumbs == Thumbs::Both { 2.0 } else { 1.0 };
        let y1 = inner.top() + 34.0;
        let y2 = y1 + 122.0 + thumbs * 70.0 + 14.0;
        let row = |a: f32, b: f32| Rect::from_min_max(pos2(inner.left(), a), pos2(inner.right(), b));
        self.header(&mut sub(ui, row(inner.top(), y1)));
        for y in [y1 + 6.0, y2] {
            ui.painter().hline(inner.x_range(), y, Stroke::new(1.5, INK));
        }
        self.strip(&mut sub(ui, row(y1 + 12.0, y2 - 2.0)));

        let body = row(y2 + 12.0, inner.bottom());
        let left = Rect::from_min_size(body.min, vec2(268.0, body.height()));
        let right = Rect::from_min_max(pos2(body.right() - 238.0, body.top()), body.max);
        let mid = Rect::from_min_max(pos2(left.right() + 18.0, body.top()), pos2(right.left() - 18.0, body.bottom()));
        ScrollArea::vertical().id_salt("left").show(&mut sub(ui, left), |ui| self.settings(ui));
        self.screens(&mut sub(ui, mid));
        ScrollArea::vertical().id_salt("right").show(&mut sub(ui, right), |ui| self.readings(ui));
        if self.stale {
            ui.ctx().request_repaint();
        }
        #[cfg(feature = "shot")]
        self.shot_take(ui.ctx());
    }
}

fn sub(ui: &mut Ui, r: Rect) -> Ui {
    ui.new_child(UiBuilder::new().max_rect(r).layout(Layout::top_down(Align::Min)))
}

impl App {
    fn header(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("StageScope").font(theme::bold(23.0)).color(INK));
            ui.add_space(22.0);
            ui.label(RichText::new(t("At every stage", "Ara katlarda")).color(DIM));
            for (v, n) in [(Thumbs::Spectrum, t("Spectrum", "Spektrum")), (Thumbs::Scope, t("Oscilloscope", "Osiloskop")), (Thumbs::Both, t("Both", "İkisi"))] {
                ui.selectable_value(&mut self.thumbs, v, n);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button(if self.running { t("Stop", "Durdur") } else { t("Run", "Sürdür") }).on_hover_text(t("Space bar", "Boşluk tuşu")).clicked() {
                    self.running = !self.running;
                }
                ui.menu_button(t("+ Add equipment", "+ Ekipman ekle"), |ui| {
                    for t in Type::ALL {
                        if ui.button(t.name()).clicked() {
                            self.add(t);
                            ui.close();
                        }
                    }
                });
                ui.menu_button(t("File", "Dosya"), |ui| self.file_menu(ui));
                ui.add_space(10.0);
                for (tr, name) in [(true, "TR"), (false, "EN")] {
                    if ui.selectable_label(turkish() == tr, name).clicked() {
                        set_turkish(tr);
                    }
                }
                let now = ui.input(|i| i.time);
                self.notice.take_if(|(_, end)| *end < now);
                if let Some((s, _)) = &self.notice {
                    ui.add(egui::Label::new(RichText::new(s).color(RED)).truncate());
                }
            });
        });
    }

    fn file_menu(&mut self, ui: &mut Ui) {
        let now = ui.input(|i| i.time);
        if ui.button(t("Open setup…  Ctrl+O", "Düzenek aç…  Ctrl+O")).clicked() {
            ui.close();
            self.open(now);
        }
        if ui.button(t("Save setup…  Ctrl+S", "Düzeneği kaydet…  Ctrl+S")).clicked() {
            ui.close();
            self.save_setup(now);
        }
        ui.separator();
        if ui.button(t("Save picture…", "Resim kaydet…")).clicked() {
            ui.close();
            self.picture = What::Picture.ask_save();
            if self.picture.is_some() {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
            }
        }
        let tip = t("The signal at the probe, two seconds", "Probdaki sinyal, iki saniye");
        if ui.button(t("Save I/Q as WAV…", "I/Q’yu WAV kaydet…")).on_hover_text(tip).clicked() {
            ui.close();
            if let Some(p) = What::Recording.ask_save() {
                let b = files::wav(&self.frame.nodes[self.at()].iq, self.frame.sig.fs, 2.0);
                self.tell(std::fs::write(&p, b).map_err(|e| e.to_string()), &p, now);
            }
        }
    }

    fn tell(&mut self, r: Result<(), String>, p: &std::path::Path, now: f64) {
        let name = p.file_name().unwrap_or_default().to_string_lossy();
        let s = match r {
            Ok(()) => format!("{} {name}", t("Saved", "Kaydedildi:")),
            Err(e) => e,
        };
        self.notice = Some((s, now + 6.0));
    }

    fn save_setup(&mut self, now: f64) {
        let Some(p) = What::Setup.ask_save() else { return };
        let s = Setup { source: self.src.clone(), chain: self.chain.clone() };
        let r = s.to_text().and_then(|s| std::fs::write(&p, s).map_err(|e| e.to_string()));
        self.tell(r, &p, now);
    }

    fn open(&mut self, now: f64) {
        let Some(p) = files::ask_open() else { return };
        match files::open(&p) {
            Ok(s) => self.take(s),
            Err(e) => self.notice = Some((e, now + 10.0)),
        }
    }

    fn take(&mut self, s: Setup) {
        (self.src, self.chain) = (s.source, s.chain);
        files::renumber(&mut self.chain, &mut self.next_id);
        self.preset = None;
        self.sel = self.chain.last().map_or(Sel::Modulator, |b| Sel::Block(b.id));
        self.probe = usize::MAX;
        self.tdiv = None;
        self.marks = [[None; 2]; 2];
        self.stale = true;
    }

    fn take_picture(&mut self, ctx: &egui::Context, now: f64) {
        if self.picture.is_none() {
            return;
        }
        let img = ctx.input(|i| {
            i.raw.events.iter().find_map(|e| match e {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        });
        if let Some(img) = img {
            let p = self.picture.take().unwrap_or_default();
            self.tell(files::save_picture(&p, &img), &p, now);
        }
    }

    /// The block diagram, with small measurements under every stage.
    fn strip(&mut self, ui: &mut Ui) {
        const W: f32 = 158.0;
        let f_at: Vec<f64> = self.frame.nodes.iter().map(|n| n.f_mhz).collect();
        let mut pick = None;
        let mut drop = None;
        ScrollArea::horizontal()
            .id_salt("chain")
            .scroll_source(egui::scroll_area::ScrollSource::SCROLL_BAR | egui::scroll_area::ScrollSource::MOUSE_WHEEL)
            .show(ui, |ui| {
                let n = self.chain.len() + 2;
                let (area, _) = ui.allocate_exact_size(vec2(W * n as f32, ui.available_height() - 4.0), Sense::hover());
                for i in 0..n {
                    let r = Rect::from_min_size(area.min + vec2(W * i as f32, 0.0), vec2(W, area.height()));
                    let (sel, sym, name, note, on) = match i {
                        0 => (Sel::Message, Symbol::Message, t("Message", "Ham sinyal"), self.message_note(), true),
                        1 => {
                            let note = format!("{} dBm", num(self.src.dbm, 0));
                            (Sel::Modulator, Symbol::Modulator, self.src.kind.name(), note, true)
                        }
                        _ => {
                            let b = &self.chain[i - 2];
                            let f = f_at.get(i - 2).copied().unwrap_or(self.src.fc_mhz);
                            (Sel::Block(b.id), Symbol::Equipment(b.ty), b.ty.name(), block_note(b, f), b.on)
                        }
                    };
                    let resp = ui.interact(r, ui.id().with(("stage", i)), Sense::click_and_drag());
                    if resp.clicked() {
                        pick = Some(sel);
                    }
                    if let Sel::Block(id) = sel {
                        if resp.drag_started() {
                            self.drag = Some(id);
                        }
                        if self.drag == Some(id) && resp.drag_stopped() {
                            if let Some(p) = resp.interact_pointer_pos() {
                                drop = Some((id, ((p.x - area.left()) / W - 2.0).max(0.0) as usize));
                            }
                            self.drag = None;
                        }
                    }
                    let active = self.sel == sel;
                    let ink = if active { RED } else if on { INK } else { OFF };
                    let p = ui.painter();
                    if resp.hovered() || self.drag.is_some_and(|d| sel == Sel::Block(d)) {
                        p.rect_filled(r.shrink(2.0), 4.0, egui::Color32::from_rgb(0xf5, 0xf5, 0xf1));
                    }
                    let c = pos2(r.center().x, r.top() + 34.0);
                    let x0 = if i == 0 { c.x } else { r.left() };
                    let x1 = if i == n - 1 { c.x + 60.0 } else { r.right() };
                    p.line_segment([pos2(x0, c.y), pos2(x1, c.y)], Stroke::new(1.8, if on { INK } else { OFF }));
                    plot::symbol(p, c, sym, ink);
                    let x = r.left() + 7.0;
                    let at_y = |y: f32| pos2(x, r.top() + y);
                    p.text(at_y(62.0), Align2::LEFT_TOP, name, theme::bold(15.0), ink);
                    p.text(at_y(82.0), Align2::LEFT_TOP, note, theme::text(13.0), if on { DIM } else { OFF });
                    let mut y = r.top() + 102.0;
                    let mut next = || {
                        let b = Rect::from_min_size(pos2(x, y), vec2(W - 14.0, 64.0));
                        y += 70.0;
                        b
                    };
                    let k = i.saturating_sub(1);
                    let edge = if active { Stroke::new(2.0, RED) } else { Stroke::new(1.0, LINE) };
                    if self.thumbs != Thumbs::Scope {
                        let b = next();
                        if i > 0 {
                            self.small_spectrum(p, b.shrink(2.0), k, ink);
                            p.rect_stroke(b, 0.0, edge, StrokeKind::Inside);
                        }
                    }
                    if self.thumbs != Thumbs::Spectrum {
                        let b = next();
                        self.small_scope(p, b.shrink(2.0), if i == 0 { None } else { Some(k) }, ink);
                        p.rect_stroke(b, 0.0, edge, StrokeKind::Inside);
                    }
                    if i > 0 && self.frame.nodes.get(k).is_some_and(|n| n.over) {
                        let at = pos2(r.right() - 8.0, r.top() + 82.0);
                        let adc = i > 1 && self.chain[i - 2].ty == Type::Adc;
                        p.text(at, Align2::RIGHT_TOP, if adc { t("clipping", "kırpıyor") } else { t("compressing", "sıkışıyor") }, theme::bold(13.0), RED);
                    }
                }
            });
        if let Some((id, to)) = drop {
            self.shift(id, to);
        }
        if let Some(s) = pick {
            self.select(s);
        }
    }

    fn message_note(&self) -> String {
        let s = &self.src;
        match s.kind {
            Kind::Cw => t("constant", "sabit").into(),
            Kind::Am | Kind::Fm => format!("{} kHz {}", num(s.tone_khz, 1), t("tone", "ses")),
            Kind::Ssb => t("a vowel", "ünlü ses").into(),
            Kind::Morse => format!("PARIS, {} wpm", num(s.wpm, 0)),
            Kind::Rtty => "CQ CQ TEST".into(),
            Kind::Ft8 => t("79 symbols", "79 sembol").into(),
            Kind::TwoTone => format!("{} kHz {}", num(s.spacing_khz, 0), t("apart", "aralık")),
            _ => t("bits", "bit dizisi").into(),
        }
    }

    fn small_spectrum(&self, p: &egui::Painter, r: Rect, k: usize, c: egui::Color32) {
        let Some(v) = self.small.get(k) else { return };
        let peak = db(v.iter().copied().fold(0.0, f64::max));
        let range = if peak < -80.0 { 40.0 } else { 90.0 };
        let pts = plot::spectrum_points(v, r, 1.0, peak + range * 0.1, range, 0.0);
        p.add(egui::Shape::line(pts, Stroke::new(1.3, c)));
    }

    fn small_scope(&self, p: &egui::Painter, r: Rect, k: Option<usize>, c: egui::Color32) {
        let sig = &self.frame.sig;
        let Some(nd) = k.and_then(|k| self.frame.nodes.get(k)) else {
            return plot::message(p, r, sig, sig.span, self.src.kind.is_digital());
        };
        let sc = Scope::new(&self.frame, nd);
        let peak = sc.peak(sig.span);
        plot::wave(p, r, &sc, sig.span, peak * 1.12, self.wave, c);
        // the wave is scaled to fit, so its peak voltage is written out
        let g = p.layout_no_wrap(format!("{} {}", si(peak, "V"), t("peak", "tepe")), theme::text(12.0), INK);
        let b = Rect::from_min_size(r.right_bottom() - g.size() - vec2(5.0, 0.0), g.size() + vec2(5.0, 0.0));
        p.rect_filled(b, 0.0, PAPER.gamma_multiply(0.88));
        p.galley(b.min + vec2(3.0, 0.0), g, INK);
    }

    fn settings(&mut self, ui: &mut Ui) {
        let now = self.preset.map_or(t("None", "Serbest"), |i| preset::ALL[i].name());
        let mut load = None;
        ui.label(RichText::new(t("Experiment", "Hazır deney")).color(DIM));
        ComboBox::from_id_salt("preset").width(252.0).selected_text(now).height(400.0).show_ui(ui, |ui| {
            for (i, p) in preset::ALL.iter().enumerate() {
                if ui.selectable_label(self.preset == Some(i), p.name()).clicked() {
                    load = Some(i);
                }
            }
        });
        if let Some(i) = load {
            self.load(i);
        }
        ui.label(self.preset.map_or(self.src.kind.about(), |i| preset::ALL[i].text()));
        ui.add_space(4.0);
        ui.separator();
        if let Some(i) = self.selected() {
            self.block_settings(ui, i);
        } else {
            self.source_settings(ui);
        }
    }

    fn block_settings(&mut self, ui: &mut Ui, i: usize) {
        let before = self.chain[i].clone();
        let bw = self.frame.sig.bw;
        let f0 = self.frame.nodes.get(i).map_or(self.src.fc_mhz, |n| n.f_mhz);
        let b = &mut self.chain[i];
        ui.heading(b.ty.name());
        for (v, p) in b.p.iter_mut().zip(b.ty.params()) {
            let shown = match p.unit {
                "×bw" => si(*v * bw, "Hz"),
                "×f" => si(*v * f0 * 1e6, "Hz"),
                "÷bw" => si(*v / bw, "s"),
                "dBc/Hz" => "dBc/Hz".into(),
                u => u.into(),
            };
            if p.wide() {
                wide_slider(ui, p.name(), v, p.min, p.max, &shown);
            } else {
                slider(ui, p.name(), v, p.min, p.max, p.step, &shown);
            }
        }
        let (id, n) = (b.id, self.chain.len());
        let mut act = None;
        ui.horizontal(|ui| {
            let name = if before.on { t("In line", "Devrede") } else { t("Bypassed", "Devre dışı") };
            if ui.add(egui::Button::new(name).selected(before.on)).clicked() {
                self.chain[i].on = !before.on;
            }
            if ui.add_enabled(i > 0, egui::Button::new("◀")).on_hover_text(t("Move left", "Sola taşı")).clicked() {
                act = Some(i - 1);
            }
            if ui.add_enabled(i + 1 < n, egui::Button::new("▶")).on_hover_text(t("Move right", "Sağa taşı")).clicked() {
                act = Some(i + 1);
            }
            if ui.button(t("Remove", "Çıkar")).on_hover_text(t("Delete key", "Delete tuşu")).clicked() {
                act = Some(usize::MAX);
            }
        });
        if self.chain[i] != before {
            self.stale = true;
        }
        match act {
            Some(usize::MAX) => self.remove(),
            Some(to) => self.shift(id, to),
            None => {}
        }
    }

    fn source_settings(&mut self, ui: &mut Ui) {
        let before = self.src.clone();
        let s = &mut self.src;
        ui.heading(if self.sel == Sel::Message { t("Message", "Ham sinyal") } else { t("Modulator", "Modülatör") });
        ui.label(RichText::new(t("Modulation", "Modülasyon")).color(DIM));
        ComboBox::from_id_salt("mod").width(252.0).height(420.0).selected_text(s.kind.name()).show_ui(ui, |ui| {
            for k in Kind::ALL {
                ui.selectable_value(&mut s.kind, k, k.name());
            }
        });
        if s.kind.has_tone() {
            slider(ui, t("Tone", "Ses tonu"), &mut s.tone_khz, 0.3, 3.0, 0.1, "kHz");
        }
        if s.kind == Kind::Am {
            slider(ui, t("Modulation depth", "Modülasyon derinliği"), &mut s.depth_pct, 0.0, 120.0, 1.0, "%");
        }
        if s.kind == Kind::Fm {
            slider(ui, t("Deviation", "Frekans sapması"), &mut s.dev_khz, 0.0, 10.0, 0.1, "kHz");
        }
        if s.kind == Kind::Morse {
            slider(ui, t("Speed", "Hız"), &mut s.wpm, 5.0, 60.0, 1.0, "wpm");
            slider(ui, t("Rise time", "Yükselme süresi"), &mut s.rise_ms, 0.0, 20.0, 0.5, "ms");
        }
        if s.kind == Kind::Rtty {
            slider(ui, t("Shift", "Ton kayması"), &mut s.shift_hz, 85.0, 850.0, 5.0, "Hz");
        }
        if s.kind == Kind::TwoTone {
            slider(ui, t("Tone spacing", "Ton aralığı"), &mut s.spacing_khz, 1.0, 200.0, 1.0, "kHz");
        }
        if s.kind.has_rate() {
            let (name, unit) = if s.kind.rate_is_width() { (t("Bandwidth", "Bant genişliği"), "Hz") } else { (t("Symbol rate", "Sembol hızı"), "Bd") };
            ui.label(RichText::new(name).color(DIM));
            ComboBox::from_id_salt("rate").width(252.0).selected_text(si(s.rate_khz * 1e3, unit)).show_ui(ui, |ui| {
                for v in [25.0, 62.5, 125.0, 250.0, 500.0, 1000.0] {
                    ui.selectable_value(&mut s.rate_khz, v, si(v * 1e3, unit));
                }
            });
        }
        slider(ui, t("Output level", "Çıkış seviyesi"), &mut s.dbm, -130.0, 10.0, 1.0, "dBm");
        slider(ui, t("Carrier", "Taşıyıcı"), &mut s.fc_mhz, 1.0, 2500.0, 0.001, "MHz");
        slider(ui, t("IQ imbalance", "IQ dengesizliği"), &mut s.iq_pct, 0.0, 20.0, 1.0, "%");
        if *s != before {
            if s.kind != before.kind {
                self.preset = None;
                self.tdiv = None;
                self.marks = [[None; 2]; 2];
            }
            self.stale = true;
        }
    }

    fn screens(&mut self, ui: &mut Ui) {
        let name = match self.at() {
            0 => t("Modulator", "Modülatör"),
            i => self.chain[i - 1].ty.name(),
        };
        let r = ui.max_rect();
        let h = (r.height() - 2.0 * 36.0 - 10.0) / 2.0;
        let (sp_h, low_h) = (h * 1.08, h * 0.92);
        ui.horizontal(|ui| {
            ui.set_height(30.0);
            ui.heading(format!("{name} {}", t("output", "çıkışı")));
            ui.add_space(12.0);
            for (w, n) in [(false, t("Channel", "Kanal")), (true, t("Wideband", "Geniş bant"))] {
                self.stale |= ui.selectable_value(&mut self.wide, w, n).changed();
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let before = (self.compare, self.normalise);
                ui.add_enabled_ui(self.compare, |ui| {
                    let tip = t("Brings both traces to the same level", "İki izi aynı seviyeye getirir");
                    ui.toggle_value(&mut self.normalise, t("Remove gain", "Kazancı çıkar")).on_hover_text(tip);
                });
                ui.toggle_value(&mut self.compare, t("Compare with input", "Girişle karşılaştır"));
                self.stale |= before != (self.compare, self.normalise);
                if self.compare && self.at() > 0 {
                    let (b, _) = ui.allocate_exact_size(vec2(18.0, 12.0), Sense::hover());
                    ui.painter().hline(b.x_range(), b.center().y, Stroke::new(2.5, REF));
                    ui.label(RichText::new(t("Modulator output", "Modülatör çıkışı")).color(DIM));
                }
            });
        });
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), sp_h), Sense::click_and_drag());
        self.move_marks(r, &resp);
        let gain = if self.normalise { self.plan.gain } else { 0.0 };
        let compare = self.compare && self.at() > 0;
        let mut traces = vec![];
        if compare {
            traces.push((&self.input.avg[..], REF, gain));
        }
        if self.hold {
            traces.push((&self.out.max[..], theme::BLUE, 0.0));
        }
        traces.push((&self.out.avg[..], RED, 0.0));
        if self.wide && !self.wide_out.avg.is_empty() {
            self.wideband().draw(ui.painter(), r);
        } else {
            let hover = resp.hover_pos().filter(|_| self.held.is_none());
            self.channel(hover, traces).draw(ui.painter(), r);
        }
        self.lower_screen(ui, low_h, compare, gain);
    }

    /// A press takes hold of the nearest marker and the mouse carries it along.
    fn move_marks(&mut self, r: Rect, resp: &egui::Response) {
        if !resp.is_pointer_button_down_on() {
            self.held = None;
            return;
        }
        let Some(at) = resp.interact_pointer_pos() else { return };
        let hz = self.pick(r, at.x);
        let m = &mut self.marks[usize::from(self.wide)];
        let near = |i: &usize| m[*i].map(|v| (v - hz).abs());
        let held = self.held.or_else(|| (0..2).filter(|i| m[*i].is_some()).min_by(|a, b| near(a).partial_cmp(&near(b)).unwrap()));
        if let Some(i) = held {
            m[i] = Some(hz);
        }
        self.held = held;
    }

    fn pick(&self, r: Rect, x: f32) -> f64 {
        if self.wide && !self.wide_out.avg.is_empty() {
            self.wideband().pick(r, x)
        } else {
            self.channel(None, vec![(&self.out.avg[..], RED, 0.0)]).pick(r, x)
        }
    }

    /// Puts marker `i` on the strongest point that is clear of the other marker, or takes it away.
    fn toggle_mark(&mut self, i: usize) {
        let w = usize::from(self.wide);
        if self.marks[w][i].take().is_some() {
            return;
        }
        let other = self.marks[w][1 - i];
        let v = if self.wide { &self.wide_out.avg } else { &self.out.avg };
        let n = v.len() as f64;
        let hz = |j: usize| {
            if self.wide { j as f64 / (n - 1.0) * self.wide_span * 1e6 } else { (j as f64 / n - 0.5) * self.frame.sig.fs }
        };
        let width = if self.wide { self.wide_span * 1e6 } else { plot::SPAN * self.frame.sig.fs / self.zoom };
        let seen = |j: &usize| self.wide || hz(*j).abs() <= width / 2.0;
        // a peak of its own, not the flank of the one already marked
        let top = |j: &usize| v[j.saturating_sub(3)..(*j + 4).min(v.len())].iter().all(|x| *x <= v[*j]);
        let clear = |j: &usize| other.is_none_or(|o| (hz(*j) - o).abs() > width / 60.0 && top(j));
        let j = (0..v.len()).filter(|j| seen(j) && clear(j)).max_by(|a, b| v[*a].total_cmp(&v[*b]));
        self.marks[w][i] = j.map(hz);
    }

    fn wideband(&self) -> plot::Wide<'_> {
        plot::Wide {
            trace: &self.wide_out.avg,
            lines: &self.lines,
            span_mhz: self.wide_span,
            top: self.wide_top,
            range: 100.0,
            marks: self.marks[1],
        }
    }

    fn channel<'a>(&self, hover: Option<Pos2>, traces: Vec<(&'a [f64], egui::Color32, f64)>) -> plot::Spectrum<'a> {
        plot::Spectrum {
            fs: self.frame.sig.fs,
            f_mhz: self.frame.nodes[self.at()].f_mhz,
            zoom: self.zoom,
            top: self.top,
            range: self.range(),
            hover,
            marks: self.marks[0],
            traces,
        }
    }

    fn lower_screen(&mut self, ui: &mut Ui, low_h: f32, compare: bool, gain: f64) {
        ui.horizontal(|ui| {
            ui.set_height(30.0);
            ui.selectable_value(&mut self.lower, Lower::Scope, t("Oscilloscope", "Osiloskop"));
            ui.selectable_value(&mut self.lower, Lower::Waterfall, t("Waterfall", "Şelale"));
            self.stale |= ui.selectable_value(&mut self.lower, Lower::Levels, t("Levels", "Seviyeler")).changed();
            self.stale |= ui.selectable_value(&mut self.lower, Lower::Sweep, t("Power sweep", "Güç taraması")).changed();
            if self.lower == Lower::Scope {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| self.scope_controls(ui));
            }
        });
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), low_h), Sense::hover());
        match self.lower {
            Lower::Scope => self.scope(ui.painter(), r, resp.hover_pos(), compare, gain),
            Lower::Sweep => {
                plot::sweep(ui.painter(), r, &self.sweep, &linearity(&self.sweep), self.src.dbm);
            }
            Lower::Levels => {
                let names: Vec<&str> =
                    std::iter::once(self.src.kind.name())
                        .chain(self.chain.iter().map(|b| b.ty.name()))
                        .chain([t("Analyser", "Analizör")])
                        .collect();
                if self.levels.len() == names.len() {
                    plot::levels(ui.painter(), r, &self.levels, &names, self.at());
                }
            }
            Lower::Waterfall => {
                let tex = self.wf_tex.get_or_insert_with(|| {
                    ui.ctx().load_texture("waterfall", ColorImage::filled(WF, PAPER), TextureOptions::NEAREST)
                });
                tex.set(self.wf.clone(), TextureOptions::NEAREST);
                let f = plot::field(r);
                let uv = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
                ui.painter().image(tex.id(), f, uv, egui::Color32::WHITE);
                ui.painter().rect_stroke(f, 0.0, Stroke::new(1.0, LINE), StrokeKind::Inside);
            }
        }
    }

    fn scope_controls(&mut self, ui: &mut Ui) {
        let span = self.span();
        let nd = &self.frame.nodes[self.at()];
        let (f_hz, max) = ((nd.f_mhz * 1e6).max(1e3), Scope::new(&self.frame, nd).max_span());
        let now = match self.tdiv {
            None => format!("{}, {}/{}", t("Auto", "Otomatik"), si(span / 10.0, "s"), t("div", "böl")),
            Some(d) => per_div(d),
        };
        let mut zoom = false;
        ComboBox::from_id_salt("time").width(150.0).height(360.0).selected_text(now).show_ui(ui, |ui| {
            ui.selectable_value(&mut self.tdiv, None, t("Auto", "Otomatik"));
            let tip = t("Close enough to see single cycles", "Tek tek çevrimler görünecek kadar yakınlaşır");
            zoom = ui.selectable_label(false, t("Zoom to carrier", "Taşıyıcıya yaklaş")).on_hover_text(tip).clicked();
            let carrier = round_up(0.5 / f_hz);
            for e in -10..0 {
                for m in [1.0, 2.0, 5.0] {
                    let d = m * 10f64.powi(e);
                    if d >= carrier / 5.0 && d * 10.0 <= max {
                        ui.selectable_value(&mut self.tdiv, Some(d), per_div(d));
                    }
                }
            }
        });
        if zoom {
            self.tdiv = Some(round_up(0.5 / f_hz));
            self.wave = Wave::Rf;
        }
        ui.selectable_value(&mut self.wave, Wave::Iq, "I/Q");
        ui.selectable_value(&mut self.wave, Wave::Rf, "RF");
    }

    fn scope(&self, p: &egui::Painter, r: Rect, hover: Option<Pos2>, compare: bool, gain: f64) {
        let (sig, span, f) = (&self.frame.sig, self.span(), plot::field(r));
        if self.sel == Sel::Message {
            ScopeAxes { span, vdiv: None, hover: None }.draw(p, r);
            return plot::message(p, f, sig, span, self.src.kind.is_digital());
        }
        let ax = ScopeAxes { span, vdiv: Some(self.vdiv), hover };
        ax.draw(p, r);
        let full = 4.0 * self.vdiv;
        if compare {
            let sc = Scope::new(&self.frame, &self.frame.nodes[0]);
            plot::wave(p, f, &sc, span, full / lin(gain).sqrt(), self.wave, REF);
        }
        let sc = Scope::new(&self.frame, &self.frame.nodes[self.at()]);
        plot::wave(p, f, &sc, span, full, self.wave, RED);
        ax.readout(p, r);
    }

    fn readings(&mut self, ui: &mut Ui) {
        let fs = self.frame.sig.fs;
        let mut changed = false;
        if self.wide {
            let span = self.wide_span * 1e6;
            for (n, v) in [(t("Span", "Tarama"), span), ("RBW", span * WIDE_RBW)] {
                ui.horizontal(|ui| {
                    ui.set_height(30.0);
                    ui.label(RichText::new(n).color(DIM));
                    ui.label(si(v, "Hz"));
                });
            }
        } else {
            changed |= self.channel_controls(ui, fs);
        }
        ui.horizontal(|ui| {
            changed |= ui.toggle_value(&mut self.average, t("Average", "Ortalama")).changed();
            ui.add_enabled_ui(!self.wide, |ui| {
                changed |= ui.toggle_value(&mut self.hold, t("Peak hold", "Tepe tut")).changed();
            });
        });
        self.stale |= changed;
        ui.horizontal(|ui| {
            ui.label(RichText::new(t("Markers", "İşaretçiler")).color(DIM));
            for (i, n) in ["M1", "M2"].into_iter().enumerate() {
                let on = self.marks[usize::from(self.wide)][i].is_some();
                let tip = t("Starts on a peak; drag it in the spectrum", "Tepeye konur; spektrumda sürükle");
                if ui.selectable_label(on, n).on_hover_text(tip).clicked() {
                    self.toggle_mark(i);
                }
            }
        });
        ui.add_space(4.0);
        self.values_and_symbols(ui);
    }

    fn channel_controls(&mut self, ui: &mut Ui, fs: f64) -> bool {
        let mut changed = false;
        ui.horizontal(|ui| {
            ui.label(RichText::new(t("Span", "Tarama")).color(DIM));
            ComboBox::from_id_salt("span").width(140.0).selected_text(si(plot::SPAN * fs / self.zoom, "Hz")).show_ui(
                ui,
                |ui| {
                    for z in [1.0, 2.0, 4.0, 8.0] {
                        let n = si(plot::SPAN * fs / z, "Hz");
                        changed |= ui.selectable_value(&mut self.zoom, z, n).changed();
                    }
                },
            );
        });
        ui.horizontal(|ui| {
            ui.label(RichText::new("RBW").color(DIM));
            let now = si(rbw(fs, self.nfft, &mut self.dsp), "Hz");
            ComboBox::from_id_salt("rbw").width(140.0).selected_text(now).show_ui(ui, |ui| {
                for n in [512, 1024, 2048, 4096, 8192] {
                    let s = si(rbw(fs, n, &mut self.dsp), "Hz");
                    changed |= ui.selectable_value(&mut self.nfft, n, s).changed();
                }
            });
        });
        changed
    }

    fn values_and_symbols(&mut self, ui: &mut Ui) {
        for (n, v) in self.values() {
            ui.horizontal(|ui| {
                ui.label(RichText::new(n).color(DIM));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new(v).font(theme::bold(15.0)).color(INK));
                });
            });
        }
        if db(self.frame.nodes[self.at()].total()) > SA_IP3 - P1_BELOW_IP3 {
            let s = t(
                "Analyser input overloaded; put an attenuator in front.",
                "Analizör girişi aşırı yüklü; önüne zayıflatıcı koy.",
            );
            ui.label(RichText::new(s).font(theme::bold(14.0)).color(RED));
        }
        ui.add_space(4.0);
        if self.src.kind.has_sound() {
            return self.receiver(ui);
        }
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 176.0), Sense::hover());
        let pts: Option<&[C]> = self.syms.as_ref().map(|s| &s.pts[..]);
        plot::constellation(ui.painter(), r, pts);
    }

    fn listen(&mut self, on: bool) {
        (self.player, self.sound_error) = (None, None);
        if on {
            match Player::open(self.output.as_deref()) {
                Ok(p) => self.player = Some(p),
                Err(e) => self.sound_error = Some(e),
            }
        }
    }

    fn output_choice(&mut self, ui: &mut Ui) {
        let default = t("Default sound output", "Varsayılan ses çıkışı");
        // while playing, the name of the output that is really in use
        let now = self.player.as_ref().map(|p| p.output.clone()).or(self.output.clone());
        let before = self.output.clone();
        let w = ui.available_width();
        let list = ComboBox::from_id_salt("output").width(w).truncate().selected_text(now.unwrap_or(default.into()));
        let open = list.show_ui(ui, |ui| {
            if self.outputs.is_empty() {
                self.outputs = audio::outputs();
            }
            ui.selectable_value(&mut self.output, None, default);
            for n in &self.outputs {
                ui.selectable_value(&mut self.output, Some(n.clone()), n);
            }
        });
        if open.inner.is_none() {
            self.outputs.clear();
        }
        if self.output != before {
            // choosing an output means wanting to hear it
            self.listen(true);
        }
    }

    /// The demodulated sound at the probe.
    fn receiver(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let on = self.player.is_some();
            let tip = t("Demodulates the signal at the probe", "Probdaki sinyali demodüle eder");
            let name = format!("🔊 {}", t("Listen", "Dinle"));
            if ui.add(egui::Button::new(name).selected(on)).on_hover_text(tip).clicked() {
                self.listen(!on);
            }
            ui.spacing_mut().slider_width = 140.0;
            ui.add(Slider::new(&mut self.volume, 0.0..=1.0).show_value(false))
                .on_hover_text(t("Volume", "Ses düzeyi"));
        });
        self.output_choice(ui);
        if let Some(e) = &self.sound_error {
            ui.label(RichText::new(e).color(RED));
        }
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 101.0), Sense::hover());
        if let Some(a) = &self.sound {
            let span = if self.src.kind == Kind::Cw { 6e-3 } else { self.frame.sig.span };
            plot::sound(ui.painter(), r, a, span);
        }
    }

    /// Readings at the probe.
    fn values(&mut self) -> Vec<(&'static str, String)> {
        let (at, sig) = (self.at(), &self.frame.sig);
        let (fs, bw) = (sig.fs, sig.bw);
        let c = if self.frame.nodes[at].inv { -sig.ctr } else { sig.ctr };
        let d = &mut self.dsp;
        let p = &self.out.avg;
        let ch = band(p, fs, c, bw, d);
        let side = if self.src.kind == Kind::TwoTone {
            let sp = self.src.spacing_khz * 1e3;
            let r = band(p, fs, 1.5 * sp, 0.3 * sp, d) / band(p, fs, 0.5 * sp, 0.3 * sp, d);
            (t("IM3 below tone", "IM3, tona göre"), format!("{} dBc", num(db(r), 1)))
        } else {
            (t("Adjacent channel", "Komşu kanal"), format!("{} dB", num(db(band(p, fs, c + 1.15 * bw, bw, d) / ch), 1)))
        };
        let snr = self.src.dbm - db(stagescope::kt() * bw) - self.plan.nf;
        let quality = match &self.syms {
            None => match &self.sound {
                Some(a) => format!("{} dB", num(a.sinad.min(60.0), 1)),
                None => t("none", "yok").into(),
            },
            Some(s) if s.evm > 60.0 => t("unreadable", "çözülemiyor").into(),
            Some(s) => format!("{} %", num(s.evm, 1)),
        };
        let peak = Scope::new(&self.frame, &self.frame.nodes[at]).peak(self.span());
        vec![
            (t("Channel power", "Kanal gücü"), format!("{} dBm", num(db(ch), 1))),
            (t("Peak voltage", "Tepe gerilim"), si(peak, "V")),
            (t("Total gain", "Toplam kazanç"), format!("{} dB", num(self.plan.gain, 1))),
            (t("Noise figure", "Gürültü sayısı"), format!("{} dB", num(self.plan.nf, 1))),
            (t("Calculated SNR", "Hesaplanan SNR"), format!("{} dB", num(snr, 1))),
            side,
            (if self.sound.is_some() { t("SINAD of the sound", "Ses SINAD") } else { "EVM" }, quality),
        ]
    }
}

fn per_div(d: f64) -> String {
    format!("{}/{}", si(d, "s"), t("div", "böl"))
}

fn block_note(b: &Block, f_mhz: f64) -> String {
    let g = b.spec(f_mhz).gain;
    match b.ty {
        Type::Interferer => format!("{} dBm", num(b.p[0], 0)),
        Type::Coax => format!("{} m, {} dB", num(b.p[0], 0), num(g, 1)),
        Type::Far => format!("{} MHz, {} dBm", num(b.p[0], 1), num(b.p[1], 0)),
        Type::Lpf => format!("{}, {} dB", si(b.p[0] * f_mhz * 1e6, "Hz"), num(g, 1)),
        Type::Path => format!("{} km, {} dB", three(b.p[0]), num(g, 0)),
        Type::Echo => format!("{} dB", num(b.p[1], 0)),
        Type::Adc => format!("{} bit, {} MS/s", num(b.p[0], 0), num(b.p[1], 0)),
        Type::Mixer => format!("LO {} MHz", num(b.p[0], 0)),
        _ => format!("{}{} dB", if g > 0.0 { "+" } else { "" }, num(g, 1)),
    }
}

/// Three significant digits.
fn three(x: f64) -> String {
    num(x, (2 - x.abs().max(1e-3).log10().floor() as i32).clamp(0, 3) as usize)
}

/// For values that span many decades.
fn wide_slider(ui: &mut Ui, name: &str, v: &mut f64, min: f64, max: f64, unit: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(name).color(DIM));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.label(unit));
    });
    ui.spacing_mut().slider_width = 176.0;
    let s = Slider::new(v, min..=max).logarithmic(true).custom_formatter(|x, _| three(x));
    ui.add(s.custom_parser(|s| s.replace(',', ".").trim().parse().ok()));
}

/// Name and unit above, slider below; the value can be typed in as well.
fn slider(ui: &mut Ui, name: &str, v: &mut f64, min: f64, max: f64, step: f64, unit: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(name).color(DIM));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.label(unit));
    });
    ui.spacing_mut().slider_width = 176.0;
    let d = match step {
        ..0.01 => 3,
        ..1.0 => 1,
        _ => 0,
    };
    ui.add(
        Slider::new(v, min..=max)
            .step_by(step)
            .custom_formatter(move |x, _| num(x, d))
            .custom_parser(|s| s.replace(',', ".").replace('−', "-").trim().parse().ok()),
    );
}

#[cfg(feature = "shot")]
impl App {
    /// Starts with `RFT=experiment,stage,view,tr`; view: iq, near, waterfall, message, wide, narrow, levels, sweep, marks.
    fn shot_setup(&mut self) {
        let v = std::env::var("RFT").unwrap_or_default();
        let mut it = v.split(',');
        if let Some(i) = it.next().and_then(|x| x.parse().ok()) {
            self.load(i);
        }
        if let Some(i) = std::env::var("RFT_KIND").ok().and_then(|x| x.parse::<usize>().ok()) {
            self.src.kind = Kind::ALL[i];
        }
        match it.next().and_then(|x| x.parse::<usize>().ok()) {
            Some(0) => self.select(Sel::Modulator),
            Some(i) if i <= self.chain.len() => self.select(Sel::Block(self.chain[i - 1].id)),
            _ => {}
        }
        match it.next().unwrap_or("") {
            "iq" => self.wave = Wave::Iq,
            "near" => self.tdiv = Some(round_up(0.5 / self.src.fc_mhz / 1e6)),
            "waterfall" => self.lower = Lower::Waterfall,
            "message" => self.select(Sel::Message),
            "wide" => self.wide = true,
            "narrow" => self.wide = false,
            "levels" => self.lower = Lower::Levels,
            "sweep" => self.lower = Lower::Sweep,
            _ => {}
        }
        set_turkish(it.next() == Some("tr"));
    }

    fn shot_take(&mut self, ctx: &egui::Context) {
        self.shot += 1;
        ctx.request_repaint();
        if self.shot == 3 && std::env::var("RFT").is_ok_and(|v| v.contains("marks")) {
            self.toggle_mark(0);
            self.toggle_mark(1);
        }
        // everything the File menu does, without its dialogs
        if let (5, Ok(dir)) = (self.shot, std::env::var("RFT_FILES")) {
            let dir = std::path::PathBuf::from(dir);
            let s = Setup { source: self.src.clone(), chain: self.chain.clone() };
            std::fs::write(dir.join("t.stagescope"), s.to_text().unwrap()).unwrap();
            self.take(files::open(&dir.join("t.stagescope")).unwrap());
            std::fs::write(dir.join("t.wav"), files::wav(&self.frame.nodes[0].iq, self.frame.sig.fs, 2.0)).unwrap();
            self.picture = Some(dir.join("t.png"));
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
        }
        // long enough to measure the sound
        let end = if std::env::var("RFT_HOLD").is_ok() { 400 } else { 40 };
        if self.shot < end {
            self.step();
        }
        if self.shot == end {
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
        }
        let img = ctx.input(|i| {
            i.raw.events.iter().find_map(|e| match e {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        });
        if let Some(img) = img {
            let mut b = format!("P6 {} {} 255\n", img.size[0], img.size[1]).into_bytes();
            b.extend(img.pixels.iter().flat_map(|p| [p.r(), p.g(), p.b()]));
            let _ = std::fs::write(std::env::var("RFT_OUT").unwrap_or("rft.ppm".into()), b);
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

#[cfg(all(test, not(feature = "shot")))]
mod tests {
    use super::*;

    /// Finds a text, English or Turkish, and clicks it, as a user would: in the middle of drawing,
    /// while the frame measured before is still the latest.
    fn click(a: &mut App, ctx: &egui::Context, at: (&str, &str)) {
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(1440.0, 920.0));
        let mut point = None;
        for step in 0..4 {
            let mut events = vec![];
            if let Some(p) = point {
                events.push(egui::Event::PointerMoved(p));
                if step > 1 {
                    let modifiers = egui::Modifiers::NONE;
                    events.push(egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed: step == 2, modifiers });
                }
            }
            let out = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), events, ..Default::default() }, |ui| a.draw(ui));
            let texts = out.shapes.iter().filter_map(|s| match &s.shape {
                egui::Shape::Text(t) if [at.0, at.1].contains(&t.galley.text()) => Some(t.visual_bounding_rect().center()),
                _ => None,
            });
            point = point.or(texts.last());
        }
        assert!(point.is_some(), "no {at:?}");
    }

    #[test]
    fn choosing_a_longer_chain_does_no_harm() {
        let ctx = egui::Context::default();
        let mut a = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
        a.load(0);
        // those the open list shows without scrolling
        for p in [10, 5, 0, 7, 0, 9, 0, 4, 0, 10] {
            let name = a.preset.map_or(("None", "Serbest"), |i| preset::ALL[i].name);
            click(&mut a, &ctx, name);
            click(&mut a, &ctx, preset::ALL[p].name);
            assert_eq!(a.preset, Some(p));
        }
    }
}
