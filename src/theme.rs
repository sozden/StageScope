//! Colours, fonts and number format.

use std::sync::Arc;

use stagescope::lang::turkish;

use eframe::egui::{self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle};

const fn hex(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

pub const PAPER: Color32 = hex(0xffffff);
pub const INK: Color32 = hex(0x141414);
pub const DIM: Color32 = hex(0x5c5c58);
pub const OFF: Color32 = hex(0xa3a39d);
pub const LINE: Color32 = hex(0xc9c9c4);
pub const GRID: Color32 = hex(0xe4e4df);
/// The probe and the chain output.
pub const RED: Color32 = hex(0xcf2418);
/// The comparison trace: modulator output.
pub const REF: Color32 = hex(0x8f8f89);
/// The Q channel on the oscilloscope, and noise in the level view.
pub const BLUE: Color32 = hex(0x1f6fb2);

pub fn text(size: f32) -> FontId {
    FontId::proportional(size)
}

pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

pub fn setup(ctx: &egui::Context) {
    let mut f = FontDefinitions::default();
    let win = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into()) + "\\Fonts\\";
    let read = |windows: &str, linux: &str| {
        let dirs = ["truetype/dejavu/", "TTF/", "dejavu-sans-fonts/"];
        let linux = dirs.iter().map(|d| format!("/usr/share/fonts/{d}{linux}"));
        std::iter::once(format!("{win}{windows}")).chain(linux).find_map(|p| std::fs::read(p).ok())
    };
    let base = f.families[&FontFamily::Proportional].clone();
    let faces = [
        (FontFamily::Proportional, "ui", "segoeui.ttf", "DejaVuSans.ttf"),
        (FontFamily::Name("bold".into()), "ui-bold", "seguisb.ttf", "DejaVuSans-Bold.ttf"),
    ];
    for (family, name, windows, linux) in faces {
        let mut list = base.clone();
        if let Some(b) = read(windows, linux) {
            f.font_data.insert(name.into(), Arc::new(FontData::from_owned(b)));
            list.insert(0, name.into());
        }
        f.families.insert(family, list);
    }
    ctx.set_fonts(f);
    ctx.set_theme(egui::Theme::Light);
    ctx.all_styles_mut(|s| {
        s.text_styles.insert(TextStyle::Body, text(15.0));
        s.text_styles.insert(TextStyle::Button, text(15.0));
        s.text_styles.insert(TextStyle::Heading, bold(17.0));
        s.text_styles.insert(TextStyle::Small, text(13.0));
        s.spacing.item_spacing = egui::vec2(8.0, 7.0);
        s.spacing.button_padding = egui::vec2(10.0, 5.0);
        s.spacing.interact_size.y = 28.0;
        let v = &mut s.visuals;
        v.panel_fill = PAPER;
        v.window_fill = PAPER;
        v.override_text_color = None;
        v.selection.bg_fill = INK;
        v.selection.stroke = Stroke::new(1.0, PAPER);
        v.slider_trailing_fill = true;
        v.extreme_bg_color = PAPER;
        for (w, fill, line) in [
            (&mut v.widgets.noninteractive, PAPER, LINE),
            (&mut v.widgets.inactive, PAPER, LINE),
            (&mut v.widgets.hovered, hex(0xf1f1ec), INK),
            (&mut v.widgets.active, hex(0xe4e4df), INK),
            (&mut v.widgets.open, hex(0xf1f1ec), INK),
        ] {
            w.weak_bg_fill = fill;
            w.bg_fill = hex(0xd9d9d3);
            w.bg_stroke = Stroke::new(1.0, line);
            w.fg_stroke = Stroke::new(1.0, INK);
            w.corner_radius = CornerRadius::same(4);
        }
    });
}

/// A true minus sign, and a decimal comma in Turkish.
pub fn num(x: f64, d: usize) -> String {
    let s = format!("{x:.d$}");
    let zero = s.trim_start_matches('-').chars().all(|c| c == '0' || c == '.');
    let s = if zero { s.trim_start_matches('-') } else { &s };
    let s = s.replace('-', "−");
    if turkish() { s.replace('.', ",") } else { s }
}

/// Three significant digits and an SI prefix.
pub fn si(x: f64, unit: &str) -> String {
    let a = x.abs();
    let (k, p) = match a {
        a if a >= 1e9 => (1e9, "G"),
        a if a >= 1e6 => (1e6, "M"),
        a if a >= 1e3 => (1e3, "k"),
        a if a >= 1.0 || a == 0.0 => (1.0, ""),
        a if a >= 0.9995e-3 => (1e-3, "m"),
        a if a >= 0.9995e-6 => (1e-6, "µ"),
        _ => (1e-9, "n"),
    };
    let v = a / k;
    let d = if v >= 99.95 { 0 } else if v >= 9.995 { 1 } else { 2 };
    let s = num(x / k, d);
    let s = if s.contains([',', '.']) { s.trim_end_matches('0').trim_end_matches([',', '.']) } else { &s };
    format!("{s} {p}{unit}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_follow_the_language() {
        assert_eq!(num(-3.25, 1), "−3.2");
        assert_eq!(si(1.6e6, "Hz"), "1.6 MHz");
        assert_eq!(si(200.0, "Hz"), "200 Hz");
        stagescope::lang::set_turkish(true);
        assert_eq!(num(-3.25, 1), "−3,2");
        assert_eq!(num(-0.01, 1), "0,0");
        assert_eq!(si(1.6e6, "Hz"), "1,6 MHz");
        assert_eq!(si(-200e3, "Hz"), "−200 kHz");
        assert_eq!(si(2e-6, "V"), "2 µV");
        assert_eq!(si(0.0, "s"), "0 s");
    }
}
