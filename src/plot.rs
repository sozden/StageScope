//! Drawing: spectrum, oscilloscope, constellation and circuit symbols.

use eframe::egui::{Align2, Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, pos2, vec2};
use stagescope::chain::{Level, Type, What};
use stagescope::demod::Audio;
use stagescope::lang::t;
use stagescope::measure::{Line, Linearity, Scope, Sweep};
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
    /// Offsets from the carrier, Hz.
    pub marks: Marks,
    /// Values, colour, shift in dB. The last one is the measured trace.
    pub traces: Vec<(&'a [f64], Color32, f64)>,
}

/// Marker positions in Hz, counted from the left or from the carrier.
pub type Marks = [Option<f64>; 2];

/// Draws the markers and their table. `at` turns a position into a point on the trace and a level.
fn markers(p: &Painter, f: Rect, marks: Marks, at: impl Fn(f64) -> (Pos2, f64), name: impl Fn(f64) -> String) {
    let mut rows = vec![];
    let mut read = [None; 2];
    let mut spots = vec![];
    for (i, m) in marks.iter().enumerate() {
        let Some(m) = *m else { continue };
        let (pos, dbm) = at(m);
        read[i] = Some((m, dbm));
        rows.push((format!("M{}", i + 1), name(m), format!("{} dBm", num(dbm, 1))));
        if !f.expand(1.0).contains(pos) {
            continue;
        }
        let d = vec![pos, pos + vec2(-6.0, -8.0), pos + vec2(0.0, -16.0), pos + vec2(6.0, -8.0)];
        p.add(Shape::convex_polygon(d, INK, Stroke::new(1.0, PAPER)));
        let (off, a) = if pos.y - 32.0 > f.top() { (vec2(0.0, -17.0), Align2::CENTER_BOTTOM) } else { (vec2(9.0, -8.0), Align2::LEFT_CENTER) };
        spots.push(pos);
        p.text(pos + off, a, (i + 1).to_string(), theme::bold(14.0), INK);
    }
    if let [Some(a), Some(b)] = read {
        rows.push(("Δ".into(), offset(b.0 - a.0), format!("{} dB", num(b.1 - a.1, 1))));
    }
    if rows.is_empty() {
        return;
    }
    let size = vec2(232.0, 8.0 + 19.0 * rows.len() as f32);
    // right, left or middle: the first place that hides no marker
    let place = |x: f32| Rect::from_min_size(pos2(f.left() + 6.0 + x * (f.width() - size.x - 12.0), f.top() + 6.0), size);
    let free = |b: &Rect| !spots.iter().any(|s| b.expand(24.0).contains(*s));
    let b = [1.0, 0.0, 0.5, 0.75].map(place).into_iter().find(free).unwrap_or(place(1.0));
    p.rect(b, 0.0, PAPER.gamma_multiply(0.92), Stroke::new(1.0, LINE), StrokeKind::Inside);
    for (i, (a, m, c)) in rows.into_iter().enumerate() {
        let y = b.top() + 4.0 + 19.0 * i as f32;
        p.text(pos2(b.left() + 8.0, y), Align2::LEFT_TOP, a, theme::bold(14.0), INK);
        p.text(pos2(b.left() + 136.0, y), Align2::RIGHT_TOP, m, theme::text(14.0), INK);
        p.text(pos2(b.right() - 8.0, y), Align2::RIGHT_TOP, c, theme::bold(14.0), INK);
    }
}

impl Spectrum<'_> {
    /// The frequency under `x`, Hz from the carrier, moved to the strongest point within a few pixels.
    pub fn pick(&self, r: Rect, x: f32) -> f64 {
        let f = field(r);
        let o = |x: f32| (f64::from((x - f.left()) / f.width()) - 0.5) * SPAN * self.fs / self.zoom;
        let x = x.clamp(f.left(), f.right());
        let Some((v, ..)) = self.traces.last() else { return o(x) };
        let n = v.len() as f64;
        let bin = |x: f32| ((o(x) / self.fs + 0.5) * n).round() as usize;
        let j = (bin(x - 4.0)..=bin(x + 4.0)).filter(|j| *j < v.len()).max_by(|a, b| v[*a].total_cmp(&v[*b]));
        j.map_or(o(x), |j| (j as f64 / n - 0.5) * self.fs)
    }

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
        } else if self.marks == [None; 2] {
            let lo = ((0.5 - SPAN / 2.0 / self.zoom) * n as f64).ceil() as usize;
            let (j, m) = (lo..n - lo).map(|j| (j, v[j])).fold((lo, 0.0), |a, b| if b.1 > a.1 { b } else { a });
            tag(p, f, pos2(x(j), y(m)), &format!("{} {} dBm", t("Peak", "Tepe"), num(db(m), 1)));
        }
        let at = |o: f64| {
            let j = ((o / self.fs + 0.5) * n as f64).round().clamp(0.0, (n - 1) as f64) as usize;
            (pos2(x(j), y(v[j])), db(v[j]))
        };
        markers(p, f, self.marks, at, |o| if o.abs() < 0.5 { si(0.0, "Hz") } else { offset(o) });
    }
}

/// The wideband view: channel, harmonics, mixer products and distant signals.
pub struct Wide<'a> {
    pub trace: &'a [f64],
    pub lines: &'a [Line],
    pub span_mhz: f64,
    pub top: f64,
    pub range: f64,
    /// Frequencies in Hz.
    pub marks: Marks,
}

impl Wide<'_> {
    pub fn pick(&self, r: Rect, x: f32) -> f64 {
        let f = field(r);
        let n = self.trace.len() - 1;
        let bin = |x: f32| (((x - f.left()) / f.width()).clamp(0.0, 1.0) * n as f32).round() as usize;
        let j = (bin(x - 4.0)..=bin(x + 4.0)).max_by(|a, b| self.trace[*a].total_cmp(&self.trace[*b]));
        j.unwrap_or(0) as f64 / n as f64 * self.span_mhz * 1e6
    }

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
        let at = |hz: f64| {
            let x = hz / 1e6 / self.span_mhz;
            let v = db(self.trace[((x * n as f64).round() as usize).min(n)]);
            (pos2(f.left() + x as f32 * f.width(), y(v)), v)
        };
        markers(p, f, self.marks, at, |hz| si(hz, "Hz"));
    }
}

/// Signal, noise and limits from stage to stage. `on` is the column of the probe.
pub fn levels(p: &Painter, r: Rect, v: &[Level], names: &[&str], on: usize) {
    let f = Rect::from_min_max(pos2(r.left() + 58.0, r.top() + 22.0), pos2(r.right() - 8.0, r.bottom() - 42.0));
    let most = v.iter().map(|l| db(l.total.max(l.noise))).fold(f64::MIN, f64::max);
    // limits far above everything would only flatten the picture
    let near = v.iter().filter_map(|l| l.limit).filter(|m| *m < most + 40.0).fold(most, f64::max);
    // the others are written along the top edge, which needs some room
    let room = if v.iter().any(|l| l.limit.is_some_and(|m| m >= most + 40.0)) { 8.0 } else { 0.0 };
    let top = (near.max(most + room) / 20.0).ceil() * 20.0;
    // a signal far under the noise does not stretch the scale
    let low = v.iter().map(|l| db(l.noise).min(db(l.signal.max(l.noise / 100.0)))).fold(f64::MAX, f64::min);
    let low = (low / 20.0).floor() * 20.0;
    let rows = ((top - low) / 20.0).round().max(1.0) as usize;
    grid(p, f, 0, rows);
    for i in 0..=rows {
        let y = f.top() + f.height() * i as f32 / rows as f32;
        let s = num(top - 20.0 * i as f64, 0);
        p.text(pos2(f.left() - 8.0, y), Align2::RIGHT_CENTER, s, theme::text(13.0), DIM);
    }
    p.text(pos2(r.left() + 22.0, f.bottom() + 5.0), Align2::LEFT_TOP, "dBm", theme::text(13.0), DIM);
    let y = |dbm: f64| f.top() + ((top - dbm) / (top - low)).clamp(0.0, 1.0) as f32 * f.height();
    let w = f.width() / v.len().max(1) as f32;
    let col = |i: usize| (f.left() + w * (i as f32 + 0.22), f.left() + w * (i as f32 + 0.78));
    // flat across a stage, sloping to the next
    let trace = |g: &dyn Fn(&Level) -> f64, s: Stroke, dash: bool| {
        let pts: Vec<Pos2> = v.iter().enumerate().flat_map(|(i, l)| [col(i).0, col(i).1].map(|x| pos2(x, y(g(l))))).collect();
        p.extend(if dash { Shape::dashed_line(&pts, s, 5.0, 4.0) } else { vec![Shape::line(pts, s)] });
    };
    for (i, l) in v.iter().enumerate() {
        let (a, b) = col(i);
        let (s, n) = (db(l.signal.max(0.0)), db(l.noise));
        let gap = Rect::from_min_max(pos2(a, y(s.max(n))), pos2(b, y(s.min(n))));
        if s > n {
            p.rect_filled(gap, 0.0, RED.gamma_multiply(0.08));
        }
        if let Some(m) = l.limit {
            if m <= top {
                p.line_segment([pos2(a - 6.0, y(m)), pos2(b + 6.0, y(m))], Stroke::new(2.5, INK));
            } else {
                let s = format!("↑ {} dBm", num(m, 0));
                p.text(pos2((a + b) / 2.0, f.top() + 3.0), Align2::CENTER_TOP, s, theme::bold(13.0), INK);
            }
        }
        let c = if i == on { RED } else { INK };
        let x = (a + b) / 2.0;
        let name = p.layout_no_wrap(names.get(i).copied().unwrap_or("").into(), theme::text(13.0), c);
        let q = p.with_clip_rect(Rect::from_x_y_ranges((x - w / 2.0 + 2.0)..=(x + w / 2.0 - 2.0), r.y_range()));
        q.galley(pos2((x - name.size().x / 2.0).max(x - w / 2.0 + 2.0), f.bottom() + 4.0), name, c);
        let snr = if s > n - 20.0 { format!("{} dB", num(s - n, 1)) } else { "—".into() };
        q.text(pos2(x, f.bottom() + 21.0), Align2::CENTER_TOP, snr, theme::bold(14.0), c);
    }
    p.text(pos2(r.left() + 22.0, f.bottom() + 22.0), Align2::LEFT_TOP, "SNR", theme::text(13.0), DIM);
    trace(&|l| db(l.total), Stroke::new(1.5, theme::REF), true);
    trace(&|l| db(l.noise), Stroke::new(2.0, BLUE), false);
    trace(&|l| db(l.signal.max(0.0)), Stroke::new(2.5, RED), false);
    let mut x = f.left();
    for (c, s) in [
        (RED, t("signal", "sinyal")),
        (BLUE, t("noise in the channel", "kanaldaki gürültü")),
        (theme::REF, t("everything", "toplam")),
        (INK, t("limit of the stage", "katın sınırı")),
    ] {
        p.hline(x..=x + 16.0, r.top() + 10.0, Stroke::new(2.5, c));
        x = p.text(pos2(x + 22.0, r.top() + 10.0), Align2::LEFT_CENTER, s, theme::text(13.0), DIM).right() + 18.0;
    }
}

/// Output against input level, with the straight lines that meet at the IP3.
pub fn sweep(p: &Painter, r: Rect, v: &[Sweep], l: &Linearity, now: f64) {
    let f = Rect::from_min_max(pos2(r.left() + 58.0, r.top() + 22.0), pos2(r.right() - 8.0, r.bottom() - 24.0));
    let last = v.last().map_or(20.0, |s| s.input);
    let right = [l.p1db.map(|x| x + 10.0), l.iip3.map(|x| x + 5.0), Some(now + 5.0)];
    let right = right.into_iter().flatten().fold(f64::MIN, f64::max);
    let right = (if l.p1db.is_some() { right } else { last } / 10.0).ceil() * 10.0;
    let left = right - 80.0;
    let tops = v.iter().filter(|s| s.input <= right).map(|s| s.out).chain(l.iip3.map(|x| x + l.gain + 8.0));
    let top = (tops.fold(-100.0, f64::max) / 20.0).ceil() * 20.0;
    let range = 120.0;
    grid(p, f, 8, 6);
    for i in 0..=6 {
        let s = num(top - 20.0 * f64::from(i), 0);
        let at = pos2(f.left() - 8.0, f.top() + f.height() * i as f32 / 6.0);
        p.text(at, Align2::RIGHT_CENTER, s, theme::text(13.0), DIM);
    }
    for i in 1..8 {
        let at = pos2(f.left() + f.width() * i as f32 / 8.0, f.bottom() + 5.0);
        p.text(at, Align2::CENTER_TOP, num(left + 10.0 * f64::from(i), 0), theme::text(13.0), DIM);
    }
    let unit = t("input, dBm", "giriş, dBm");
    p.text(pos2(f.right(), f.bottom() + 5.0), Align2::RIGHT_TOP, unit, theme::text(13.0), DIM);
    p.text(pos2(r.left() + 22.0, f.bottom() + 5.0), Align2::LEFT_TOP, "dBm", theme::text(13.0), DIM);
    let at = |x: f64, y: f64| {
        pos2(f.left() + ((x - left) / 80.0) as f32 * f.width(), f.top() + ((top - y) / range) as f32 * f.height())
    };
    let clip = p.with_clip_rect(f.expand(1.0));
    clip.vline(at(now, 0.0).x, f.y_range(), Stroke::new(1.0, DIM));
    let dash = |a: Pos2, b: Pos2| clip.extend(Shape::dashed_line(&[a, b], Stroke::new(1.5, theme::REF), 5.0, 4.0));
    dash(at(left, left + l.gain), at(right, right + l.gain));
    if let Some(x) = l.iip3 {
        let y = x + l.gain;
        dash(at(x - 60.0, y - 180.0), at(x + 10.0, y + 30.0));
        clip.circle(at(x, y), 5.0, PAPER, Stroke::new(2.0, INK));
        clip.text(at(x, y) + vec2(-10.0, -2.0), Align2::RIGHT_CENTER, "IP3", theme::bold(14.0), INK);
    }
    for (g, c) in [(&(|s: &Sweep| s.im3) as &dyn Fn(&Sweep) -> f64, BLUE), (&|s: &Sweep| s.out, RED)] {
        clip.add(Shape::line(v.iter().map(|s| at(s.input, g(s))).collect(), Stroke::new(2.5, c)));
    }
    if let Some(x) = l.p1db {
        let m = at(x, x + l.gain - 1.0);
        clip.circle(m, 5.0, INK, Stroke::new(1.5, PAPER));
        clip.text(m + vec2(8.0, 12.0), Align2::LEFT_CENTER, "P1dB", theme::bold(14.0), INK);
    }
    let none = || "—".to_string();
    let value = |x: Option<f64>| x.map_or_else(none, |x| format!("{} dBm", num(x, 1)));
    let mut x = f.left();
    for (c, s) in [
        (Some(RED), t("output", "çıkış").to_string()),
        (Some(BLUE), "IM3".into()),
        (None, format!("{} {} dB", t("gain", "kazanç"), num(l.gain, 1))),
        (None, format!("{} P1dB {}", t("input", "giriş"), value(l.p1db))),
        (None, format!("{} IP3 {}", t("input", "giriş"), value(l.iip3))),
    ] {
        if let Some(c) = c {
            p.hline(x..=x + 16.0, r.top() + 10.0, Stroke::new(2.5, c));
            x += 22.0;
        }
        let (font, ink) = if c.is_some() { (theme::text(13.0), DIM) } else { (theme::bold(13.0), INK) };
        x = p.text(pos2(x, r.top() + 10.0), Align2::LEFT_CENTER, s, font, ink).right() + 18.0;
    }
}

/// A few cycles of the received sound over what was sent.
pub fn sound(p: &Painter, r: Rect, a: &Audio, span: f64) {
    p.rect_stroke(r, 0.0, Stroke::new(1.0, LINE), StrokeKind::Inside);
    p.line_segment([r.left_center(), r.right_center()], Stroke::new(1.0, GRID));
    let w = r.width() * 2.0;
    let k = |v: &[f64]| v.iter().take((span * a.fs) as usize + 2).fold(0.0, |m: f64, v| m.max(v.abs()));
    let full = k(&a.sent).max(k(&a.wave)).max(1e-9);
    let p = p.with_clip_rect(r.shrink(1.0));
    for (v, c, s) in [(&a.sent, theme::REF, 2.5), (&a.wave, RED, 1.5)] {
        let at = |i: usize| {
            let x = span * a.fs * i as f64 / f64::from(w);
            let (j, t) = (x as usize, x.fract());
            let u = v[j % v.len()] * (1.0 - t) + v[(j + 1) % v.len()] * t;
            pos2(r.left() + i as f32 / 2.0, r.center().y - (u / full) as f32 * r.height() * 0.44)
        };
        p.add(Shape::line((0..=w as usize).map(at).collect(), Stroke::new(s, c)));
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
            Type::Adc => {
                square();
                line(&[(-14.0, 10.0), (-14.0, 4.0), (-6.0, 4.0), (-6.0, -3.0), (2.0, -3.0), (2.0, -10.0), (14.0, -10.0)]);
            }
            Type::Path => {
                for x in [-22.0, 22.0] {
                    p.rect_filled(Rect::from_center_size(at(x, 0.0), vec2(18.0, 8.0)), 0.0, PAPER);
                    line(&[(x, 16.0), (x, -6.0)]);
                    line(&[(x - 8.0, -14.0), (x, -4.0), (x + 8.0, -14.0)]);
                }
                p.rect_filled(Rect::from_center_size(c, vec2(26.0, 8.0)), 0.0, PAPER);
                for x in [-7.0, 0.0, 7.0] {
                    line(&[(x - 2.0, -8.0), (x + 2.0, 0.0), (x - 2.0, 8.0)]);
                }
            }
            Type::Echo => {
                square();
                line(&[(-16.0, 9.0), (16.0, 9.0)]);
                line(&[(-16.0, 9.0), (0.0, -10.0), (16.0, 9.0)]);
                line(&[(-8.0, -12.0), (8.0, -12.0)]);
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
