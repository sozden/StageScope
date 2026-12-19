//! Drawing: spectrum, oscilloscope, constellation and circuit symbols.

use eframe::egui::{Align2, Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, pos2, vec2};
use stagescope::chain::{Type, What};
use stagescope::lang::t;
use stagescope::measure::{Line, Scope};
use stagescope::signal::Signal;
use stagescope::{C, db};

use crate::theme::{self, BLUE, DIM, GRID, INK, LINE, PAPER, RED, num, si};

/// Share of the sample rate shown at full span.
pub const SPAN: f64 = 0.8;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Wave {
    Rf,
    Iq,
}

/// The plotting area inside the axis labels.
pub fn field(r: Rect) -> Rect {
    Rect::from_min_max(pos2(r.left() + 58.0, r.top() + 4.0), pos2(r.right() - 8.0, r.bottom() - 24.0))
}

fn grid(p: &Painter, f: Rect, nx: usize, ny: usize) {
    let s = Stroke::new(1.0, GRID);
    for i in 0..=nx {
        let x = f.left() + f.width() * i as f32 / nx as f32;
        p.line_segment([pos2(x, f.top()), pos2(x, f.bottom())], s);
    }
    for i in 0..=ny {
        let y = f.top() + f.height() * i as f32 / ny as f32;
        p.line_segment([pos2(f.left(), y), pos2(f.right(), y)], s);
    }
}

/// Peak value of the spectrum in every pixel column.
pub fn spectrum_points(v: &[f64], f: Rect, zoom: f64, top: f64, range: f64, shift: f64) -> Vec<Pos2> {
    let n = v.len();
    let half = SPAN / 2.0 / zoom * n as f64;
    let a = n as f64 / 2.0 - half;
    let y = |m: f64| f.top() + ((top - db(m) - shift) / range).clamp(0.0, 1.0) as f32 * f.height();
    let bins = 2.0 * half / f64::from(f.width());
    if bins > 1.0 {
        (0..=f.width() as usize)
            .map(|i| {
                let lo = (a + i as f64 * bins) as usize;
                let hi = ((a + (i + 1) as f64 * bins) as usize).clamp(lo + 1, n.max(lo + 1));
                let m = v.get(lo..hi.min(n)).unwrap_or(&[]).iter().copied().fold(0.0, f64::max);
                pos2(f.left() + i as f32, y(m))
            })
            .collect()
    } else {
        let (lo, hi) = (a.floor() as usize, ((a + 2.0 * half).ceil() as usize).min(n - 1));
        (lo..=hi).map(|j| pos2(f.left() + ((j as f64 - a) / bins) as f32, y(v[j]))).collect()
    }
}

pub struct Spectrum<'a> {
    pub fs: f64,
    pub f_mhz: f64,
    pub zoom: f64,
    /// Top line and height of the screen, dB.
    pub top: f64,
    pub range: f64,
    pub hover: Option<Pos2>,
    /// Values, colour, shift in dB. The last one is the measured trace.
    pub traces: Vec<(&'a [f64], Color32, f64)>,
}

impl Spectrum<'_> {
    pub fn draw(&self, p: &Painter, r: Rect) {
        let f = field(r);
        grid(p, f, 8, 10);
        for i in (0..=10).step_by(2) {
            let y = f.top() + f.height() * i as f32 / 10.0;
            let s = num(self.top - f64::from(i) * self.range / 10.0, 0);
            p.text(pos2(f.left() - 8.0, y), Align2::RIGHT_CENTER, s, theme::text(13.0), DIM);
        }
        let span = SPAN * self.fs / self.zoom;
        for i in 0..=8 {
            let o = (f64::from(i) / 8.0 - 0.5) * span;
            let (a, s) = match i {
                0 => (Align2::LEFT_TOP, "dBm".into()),
                4 => (Align2::CENTER_TOP, format!("{} MHz", num(self.f_mhz, 3))),
                8 => (Align2::RIGHT_TOP, String::new()),
                _ => (Align2::CENTER_TOP, offset(o)),
            };
            let x = if i == 0 { r.left() + 22.0 } else { f.left() + f.width() * i as f32 / 8.0 };
            p.text(pos2(x, f.bottom() + 5.0), a, s, theme::text(13.0), DIM);
        }
        let clip = p.with_clip_rect(f.expand(1.0));
        for (v, c, shift) in &self.traces {
            let pts = spectrum_points(v, f, self.zoom, self.top, self.range, *shift);
            clip.add(Shape::line(pts, Stroke::new(1.5, *c)));
        }
        let Some((v, ..)) = self.traces.last() else { return };
        let n = v.len();
        let x = |j: usize| f.left() + (((j as f64 / n as f64 - 0.5) * self.fs / span + 0.5) as f32) * f.width();
        let y = |m: f64| f.top() + ((self.top - db(m)) / self.range).clamp(0.0, 1.0) as f32 * f.height();
        if let Some(h) = self.hover.filter(|h| f.contains(*h)) {
            let o = (f64::from((h.x - f.left()) / f.width()) - 0.5) * span;
            let j = ((o / self.fs + 0.5) * n as f64).round() as usize;
            let m = v[j.saturating_sub(2)..(j + 3).min(n)].iter().copied().fold(0.0, f64::max);
            p.line_segment([pos2(h.x, f.top()), pos2(h.x, f.bottom())], Stroke::new(1.0, INK));
            tag(p, f, pos2(h.x, y(m)), &format!("{}   {} dBm", offset(o), num(db(m), 1)));
        } else {
            let lo = ((0.5 - SPAN / 2.0 / self.zoom) * n as f64).ceil() as usize;
            let (j, m) = (lo..n - lo).map(|j| (j, v[j])).fold((lo, 0.0), |a, b| if b.1 > a.1 { b } else { a });
            tag(p, f, pos2(x(j), y(m)), &format!("{} {} dBm", t("Peak", "Tepe"), num(db(m), 1)));
        }
    }
}

/// The wideband view: channel, harmonics, mixer products and distant signals.
pub struct Wide<'a> {
    pub trace: &'a [f64],
    pub lines: &'a [Line],
    pub span_mhz: f64,
    pub top: f64,
    pub range: f64,
}

impl Wide<'_> {
    pub fn draw(&self, p: &Painter, r: Rect) {
        let f = field(r);
        grid(p, f, 8, 10);
        for i in (0..=10).step_by(2) {
            let y = f.top() + f.height() * i as f32 / 10.0;
            let s = num(self.top - f64::from(i) * self.range / 10.0, 0);
            p.text(pos2(f.left() - 8.0, y), Align2::RIGHT_CENTER, s, theme::text(13.0), DIM);
        }
        p.text(pos2(r.left() + 22.0, f.bottom() + 5.0), Align2::LEFT_TOP, "dBm", theme::text(13.0), DIM);
        for i in 1..8 {
            let x = f.left() + f.width() * i as f32 / 8.0;
            let s = si(self.span_mhz * 1e6 * f64::from(i) / 8.0, "Hz");
            p.text(pos2(x, f.bottom() + 5.0), Align2::CENTER_TOP, s, theme::text(13.0), DIM);
        }
        let y = |v: f64| f.top() + ((self.top - v) / self.range).clamp(0.0, 1.0) as f32 * f.height();
        let n = self.trace.len().max(2) - 1;
        let at = |(i, v): (usize, &f64)| pos2(f.left() + f.width() * i as f32 / n as f32, y(db(*v)));
        p.add(Shape::line(self.trace.iter().enumerate().map(at).collect(), Stroke::new(1.5, RED)));
        // the strongest keep their labels; those that would collide or drown in noise go without
        let mut used: Vec<Rect> = vec![];
        let mut lines: Vec<&Line> = self.lines.iter().collect();
        lines.sort_by(|a, b| (a.what.is_some(), -a.dbm).partial_cmp(&(b.what.is_some(), -b.dbm)).unwrap());
        for l in lines {
            let x = f.left() + (l.f_mhz / self.span_mhz) as f32 * f.width();
            let k = ((l.f_mhz / self.span_mhz * n as f64) as usize).min(n);
            if db(self.trace[k]) > l.dbm + 2.0 || l.dbm < self.top - self.range {
                continue;
            }
            let name = l.what.map_or("f", What::name);
            let g = p.layout_no_wrap(format!("{name}  {} dBm", num(l.dbm, 1)), theme::bold(13.0), INK);
            let mut b = Rect::from_min_size(pos2(x + 6.0, y(l.dbm) - 9.0), g.size());
            if b.right() > f.right() {
                b = b.translate(vec2(-b.width() - 12.0, 0.0));
            }
            if b.top() < f.top() || used.iter().any(|u| u.intersects(b)) {
                continue;
            }
            p.rect_filled(b.expand2(vec2(2.0, 0.0)), 0.0, PAPER.gamma_multiply(0.85));
            p.galley(b.min, g, INK);
            used.push(b);
        }
    }
}

fn offset(o: f64) -> String {
    format!("{}{}", if o > 0.0 { "+" } else { "" }, si(o, "Hz"))
}

/// An arrow and a label that stay inside the plot.
fn tag(p: &Painter, f: Rect, at: Pos2, s: &str) {
    let g = p.layout_no_wrap(s.into(), theme::bold(14.0), INK);
    let size = g.size() + vec2(12.0, 4.0);
    let x = (at.x + 10.0).clamp(f.left() + 2.0, (f.right() - size.x - 2.0).max(f.left() + 2.0));
    let y = (at.y - size.y - 8.0).max(f.top() + 2.0);
    let b = Rect::from_min_size(pos2(x, y), size);
    let tri = vec![at, at + vec2(-5.0, -9.0), at + vec2(5.0, -9.0)];
    p.add(Shape::convex_polygon(tri, RED, Stroke::NONE));
    p.rect(b, 0.0, PAPER, Stroke::new(1.0, RED), StrokeKind::Inside);
    p.galley(b.min + vec2(6.0, 2.0), g, INK);
}

/// An oscilloscope trace. `full` is the voltage at half the height.
pub fn wave(p: &Painter, f: Rect, sc: &Scope, span: f64, full: f64, mode: Wave, color: Color32) {
    let p = p.with_clip_rect(f.expand(1.0));
    let w = f.width().max(2.0) as usize;
    let y = |v: f64| f.center().y - (v / full).clamp(-1.2, 1.2) as f32 * f.height() / 2.0;
    let x = |i: f32| f.left() + i;
    let fine = 4; // samples per pixel
    let t = |k: usize| span * k as f64 / (w * fine) as f64;
    let line = |g: &dyn Fn(f64) -> f64, c: Color32| {
        let pts = (0..=w * fine).map(|k| pos2(x(k as f32 / fine as f32), y(g(t(k))))).collect();
        p.add(Shape::line(pts, Stroke::new(1.5, c)));
    };
    match mode {
        Wave::Iq => {
            line(&|t| sc.envelope(t).im, if color == RED { BLUE } else { color.gamma_multiply(0.6) });
            line(&|t| sc.envelope(t).re, color);
        }
        // the actual wave where single cycles can be told apart, else a filled envelope
        Wave::Rf if sc.f_max() * span < w as f64 / 6.0 => line(&|t| sc.rf(t), color),
        Wave::Rf => {
            let env: Vec<f32> = (0..=w)
                .map(|i| (0..fine).map(|j| sc.outline(t(i * fine + j))).fold(0.0, f64::max))
                .map(|e| f.center().y - y(e))
                .collect();
            let mut m = Mesh::default();
            let fill = color.gamma_multiply(0.28);
            for (i, e) in env.iter().enumerate() {
                m.colored_vertex(pos2(x(i as f32), f.center().y - e), fill);
                m.colored_vertex(pos2(x(i as f32), f.center().y + e), fill);
                if i > 0 {
                    let k = 2 * i as u32;
                    m.add_triangle(k - 2, k - 1, k);
                    m.add_triangle(k - 1, k, k + 1);
                }
            }
            p.add(Shape::mesh(m));
            for s in [-1.0, 1.0] {
                let pts = env.iter().enumerate().map(|(i, e)| pos2(x(i as f32), f.center().y + s * e)).collect();
                p.add(Shape::line(pts, Stroke::new(1.5, color)));
            }
        }
    }
}

/// The message; ±1 fills 80% of the height. With `steps` it jumps between samples.
pub fn message(p: &Painter, f: Rect, sig: &Signal, span: f64, steps: bool) {
    let w = f.width().max(2.0) as usize * 2;
    let at = |k: usize| {
        let x = sig.t0 as f64 + span * k as f64 / w as f64 * sig.fs;
        let i = (x as usize).min(sig.msg.len() - 2);
        let t = if steps { 0.0 } else { x - i as f64 };
        sig.msg[i] * (1.0 - t) + sig.msg[i + 1] * t
    };
    let pts = (0..=w)
        .map(|k| pos2(f.left() + k as f32 / 2.0, f.center().y - at(k) as f32 * f.height() * 0.4))
        .collect();
    p.with_clip_rect(f).add(Shape::line(pts, Stroke::new(1.5, RED)));
}

pub struct ScopeAxes {
    pub span: f64,
    /// Volts per division; the message has none.
    pub vdiv: Option<f64>,
    pub hover: Option<Pos2>,
}

impl ScopeAxes {
    pub fn draw(&self, p: &Painter, r: Rect) {
        let f = field(r);
        grid(p, f, 10, 8);
        p.line_segment([f.left_center(), f.right_center()], Stroke::new(1.0, LINE));
        if let Some(v) = self.vdiv {
            for i in [0, 2, 4, 6, 8] {
                let y = f.top() + f.height() * i as f32 / 8.0;
                let s = si(v * f64::from(4 - i), "V");
                p.text(pos2(f.left() - 6.0, y), Align2::RIGHT_CENTER, s, theme::text(12.5), DIM);
            }
        }
        for i in (0..=10).step_by(2) {
            let x = f.left() + f.width() * i as f32 / 10.0;
            let a = if i == 10 { Align2::RIGHT_TOP } else { Align2::CENTER_TOP };
            p.text(pos2(x, f.bottom() + 5.0), a, si(self.span * f64::from(i) / 10.0, "s"), theme::text(13.0), DIM);
        }
    }

    /// Time and voltage under the pointer.
    pub fn readout(&self, p: &Painter, r: Rect) {
        let f = field(r);
        let (Some(v), Some(h)) = (self.vdiv, self.hover.filter(|h| f.contains(*h))) else { return };
        let s = Stroke::new(1.0, INK);
        p.line_segment([pos2(h.x, f.top()), pos2(h.x, f.bottom())], s);
        p.line_segment([pos2(f.left(), h.y), pos2(f.right(), h.y)], s);
        let t = self.span * f64::from((h.x - f.left()) / f.width());
        let u = v * 4.0 * f64::from((f.center().y - h.y) / (f.height() / 2.0));
        tag(p, f, h, &format!("{}   {}", si(t, "s"), si(u, "V")));
    }
}

pub fn constellation(p: &Painter, r: Rect, pts: Option<&[C]>) {
    p.rect_stroke(r, 0.0, Stroke::new(1.0, LINE), StrokeKind::Inside);
    let Some(pts) = pts else {
        let s = t("No constellation\nfor this modulation", "Bu modülasyonun\ntakımyıldızı yok");
        p.text(r.center(), Align2::CENTER_CENTER, s, theme::text(14.0), DIM);
        return;
    };
    let c = r.center();
    p.line_segment([pos2(r.left(), c.y), pos2(r.right(), c.y)], Stroke::new(1.0, GRID));
    p.line_segment([pos2(c.x, r.top()), pos2(c.x, r.bottom())], Stroke::new(1.0, GRID));
    let k = r.height() / 2.0 * 0.62;
    let mut m = Mesh::default();
    for z in pts.iter().take(1500) {
        let at = c + vec2(z.re as f32, -z.im as f32) * k;
        if r.shrink(2.0).contains(at) {
            m.add_colored_rect(Rect::from_center_size(at, vec2(2.0, 2.0)), RED);
        }
    }
    p.add(Shape::mesh(m));
}

#[derive(Clone, Copy)]
pub enum Symbol {
    Message,
    Modulator,
    Equipment(Type),
}

pub fn symbol(p: &Painter, c: Pos2, s: Symbol, col: Color32) {
    let st = Stroke::new(1.8, col);
    let at = |x: f32, y: f32| c + vec2(x, y);
    let line = |v: &[(f32, f32)]| {
        p.add(Shape::line(v.iter().map(|(x, y)| at(*x, *y)).collect(), st));
    };
    let square = || p.rect(Rect::from_center_size(c, vec2(44.0, 36.0)), 0.0, PAPER, st, StrokeKind::Middle);
    let circle = || p.circle(c, 19.0, PAPER, st);
    let sine = |x0: f32, x1: f32, y: f32, a: f32| {
        let pts = (0..=16).map(|i| {
            let t = i as f32 / 16.0;
            at(x0 + (x1 - x0) * t, y - a * (t * std::f32::consts::TAU).sin())
        });
        p.add(Shape::line(pts.collect(), st));
    };
    match s {
        Symbol::Message => {
            circle();
            sine(-11.0, 11.0, 0.0, 7.0);
        }
        Symbol::Modulator => {
            square();
            line(&[(-10.0, -9.0), (10.0, 9.0)]);
            line(&[(10.0, -9.0), (-10.0, 9.0)]);
        }
        Symbol::Equipment(t) => match t {
            Type::Lna | Type::Pa => {
                let k = if t == Type::Pa { 1.2 } else { 1.0 };
                let tri = vec![at(-19.0 * k, -20.0 * k), at(21.0 * k, 0.0), at(-19.0 * k, 20.0 * k)];
                p.add(Shape::convex_polygon(tri, PAPER, st));
                if t == Type::Pa {
                    line(&[(-14.0, -10.0), (-14.0, 10.0)]);
                    line(&[(-7.0, -7.0), (-7.0, 7.0)]);
                }
            }
            Type::Att => {
                square();
                line(&[(-17.0, 0.0), (-12.0, 0.0), (-9.0, -8.0), (-3.0, 8.0), (3.0, -8.0), (9.0, 8.0), (12.0, 0.0), (17.0, 0.0)]);
            }
            Type::Coax => {
                p.rect(Rect::from_center_size(c, vec2(64.0, 15.0)), 7.0, PAPER, st, StrokeKind::Middle);
                for x in [-18.0, -9.0, 0.0, 9.0, 18.0] {
                    line(&[(x - 3.0, 7.0), (x + 3.0, -7.0)]);
                }
            }
            Type::Bpf => {
                square();
                for y in [-10.0, 0.0, 10.0] {
                    sine(-13.0, 13.0, y, 4.0);
                }
                line(&[(-4.0, -5.0), (4.0, -15.0)]);
                line(&[(-4.0, 15.0), (4.0, 5.0)]);
            }
            Type::Lpf => {
                square();
                for y in [-10.0, 0.0, 10.0] {
                    sine(-13.0, 13.0, y, 4.0);
                }
                line(&[(-4.0, -5.0), (4.0, -15.0)]);
                line(&[(-4.0, 5.0), (4.0, -5.0)]);
            }
            Type::Far => {
                circle();
                line(&[(0.0, 12.0), (0.0, -6.0)]);
                line(&[(-9.0, -11.0), (0.0, -1.0), (9.0, -11.0)]);
            }
            Type::Mixer => {
                circle();
                line(&[(-13.4, -13.4), (13.4, 13.4)]);
                line(&[(13.4, -13.4), (-13.4, 13.4)]);
            }
            Type::Interferer => {
                circle();
                line(&[(0.0, -11.0), (0.0, 11.0)]);
                line(&[(-11.0, 0.0), (11.0, 0.0)]);
            }
        },
    }
}
