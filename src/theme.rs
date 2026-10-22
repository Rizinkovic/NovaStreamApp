//! Colour system. Every colour in the app comes from `Colors`, which is
//! eased toward its target each frame so theme/palette changes glide.

use crate::settings::Palette;
use eframe::egui::{self, Color32, CornerRadius, FontFamily, FontId, TextStyle};

#[derive(Clone, Copy, PartialEq)]
pub struct Colors {
    pub accent: Color32,
    pub accent_hover: Color32,
    pub accent_dark: Color32,
    pub wave: [Color32; 3],
    pub canvas: Color32,
    pub bg: Color32,
    pub sidebar: Color32,
    pub card: Color32,
    pub card_hi: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub stroke: Color32,
}

fn hex(h: u32) -> Color32 {
    Color32::from_rgb((h >> 16) as u8, (h >> 8) as u8, h as u8)
}

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgba_unmultiplied(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()), f(a.a(), b.a()))
}

impl Colors {
    pub fn target(dark: bool, p: Palette) -> Self {
        let (accent, hover, deep, w3, canvas_dark) = match p {
            Palette::Blue => (0x3B8ED0, 0x5AAEE8, 0x1F538D, 0x5AAEE8, 0x0D1B2A),
            Palette::Green => (0x1DB954, 0x52C985, 0x1A6B3A, 0x52C985, 0x0B1C10),
            Palette::Pink => (0xE91E63, 0xF06292, 0x880E4F, 0xF48FB1, 0x1A0010),
            Palette::Orange => (0xF57C00, 0xFFAB40, 0x8B4500, 0xFFCC80, 0x1A0D00),
        };
        let a = hex(accent);
        let canvas = if dark { hex(canvas_dark) } else { mix(Color32::WHITE, a, 0.10) };
        if dark {
            Self {
                accent: a,
                accent_hover: hex(hover),
                accent_dark: hex(deep),
                wave: [a, hex(deep), hex(w3)],
                canvas,
                bg: hex(0x121212),
                sidebar: hex(0x000000),
                card: hex(0x1C1C1E),
                card_hi: hex(0x2A2A2D),
                text: hex(0xFFFFFF),
                muted: hex(0xA7A7AD),
                stroke: hex(0x2E2E32),
            }
        } else {
            Self {
                accent: a,
                accent_hover: hex(hover),
                accent_dark: hex(deep),
                wave: [a, hex(deep), hex(w3)],
                canvas,
                bg: hex(0xF5F5F7),
                sidebar: hex(0xFFFFFF),
                card: hex(0xFFFFFF),
                card_hi: hex(0xEDEDF2),
                text: hex(0x1D1D1F),
                muted: hex(0x6E6E73),
                stroke: hex(0xD8D8DE),
            }
        }
    }

    /// Move `self` toward `to`; returns true while still animating.
    pub fn ease_to(&mut self, to: &Colors, k: f32) -> bool {
        if *self == *to {
            return false;
        }
        let m = |a: Color32, b: Color32| {
            let n = mix(a, b, k);
            // snap when close so we terminate
            let close = |x: u8, y: u8| (x as i16 - y as i16).abs() <= 1;
            if close(n.r(), b.r()) && close(n.g(), b.g()) && close(n.b(), b.b()) { b } else { n }
        };
        self.accent = m(self.accent, to.accent);
        self.accent_hover = m(self.accent_hover, to.accent_hover);
        self.accent_dark = m(self.accent_dark, to.accent_dark);
        for i in 0..3 {
            self.wave[i] = m(self.wave[i], to.wave[i]);
        }
        self.canvas = m(self.canvas, to.canvas);
        self.bg = m(self.bg, to.bg);
        self.sidebar = m(self.sidebar, to.sidebar);
        self.card = m(self.card, to.card);
        self.card_hi = m(self.card_hi, to.card_hi);
        self.text = m(self.text, to.text);
        self.muted = m(self.muted, to.muted);
        self.stroke = m(self.stroke, to.stroke);
        true
    }
}

pub fn setup_style(ctx: &egui::Context) {
    ctx.style_mut(|s| {
        let f = |sz: f32, fam: FontFamily| FontId::new(sz, fam);
        s.text_styles = [
            (TextStyle::Heading, f(32.0, FontFamily::Proportional)),
            (TextStyle::Body, f(18.0, FontFamily::Proportional)),
            (TextStyle::Button, f(18.0, FontFamily::Proportional)),
            (TextStyle::Small, f(14.5, FontFamily::Proportional)),
            (TextStyle::Monospace, f(15.5, FontFamily::Monospace)),
        ]
        .into();
        s.spacing.item_spacing = egui::vec2(12.0, 12.0);
        s.spacing.button_padding = egui::vec2(18.0, 10.0);
        s.spacing.interact_size.y = 38.0;
        s.spacing.scroll.floating = true;
        s.animation_time = 0.15;
    });
}

/// Push the current colours into egui's visuals (called every frame).
pub fn apply(ctx: &egui::Context, c: &Colors, dark: bool) {
    let mut v = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    v.panel_fill = c.bg;
    v.window_fill = c.card;
    v.extreme_bg_color = c.card_hi;
    v.faint_bg_color = c.card;
    v.override_text_color = Some(c.text);
    v.hyperlink_color = c.accent;
    v.selection.bg_fill = mix(c.accent, c.bg, 0.55);
    v.selection.stroke = egui::Stroke::new(1.0_f32, c.accent);
    let r = CornerRadius::same(12);
    for w in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.corner_radius = r;
    }
    v.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, c.stroke);
    v.widgets.inactive.bg_fill = c.card_hi;
    v.widgets.inactive.weak_bg_fill = c.card_hi;
    v.widgets.inactive.bg_stroke = egui::Stroke::new(1.0_f32, c.stroke);
    v.widgets.hovered.bg_fill = mix(c.card_hi, c.accent, 0.18);
    v.widgets.hovered.weak_bg_fill = mix(c.card_hi, c.accent, 0.18);
    v.widgets.hovered.bg_stroke = egui::Stroke::new(1.0_f32, c.accent);
    v.widgets.active.bg_fill = c.accent_dark;
    v.widgets.active.weak_bg_fill = c.accent_dark;
    v.widgets.active.bg_stroke = egui::Stroke::new(1.0_f32, c.accent);
    v.window_corner_radius = CornerRadius::same(18);
    v.menu_corner_radius = CornerRadius::same(14);
    ctx.set_visuals(v);
}
