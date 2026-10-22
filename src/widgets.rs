//! Custom, animated widgets (iOS-style toggles, segmented control, pill buttons…).

use crate::theme::{mix, Colors};
use eframe::egui::{
    self, pos2, vec2, Align2, Color32, CornerRadius, CursorIcon, FontId, Frame, Margin, Rect,
    Response, Sense, Stroke, StrokeKind, TextStyle, Ui,
};

pub fn card<R>(ui: &mut Ui, c: &Colors, add: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::new()
        .fill(c.card)
        .stroke(Stroke::new(1.0_f32, c.stroke))
        .corner_radius(CornerRadius::same(20))
        .inner_margin(Margin::same(22))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

pub fn section_title(ui: &mut Ui, c: &Colors, text: &str) {
    ui.add_space(6.0);
    ui.label(egui::RichText::new(text).size(20.0).strong().color(c.text));
}

pub fn muted(ui: &mut Ui, c: &Colors, text: &str) {
    ui.label(egui::RichText::new(text).size(15.0).color(c.muted));
}

/// iOS-style switch.
pub fn toggle(ui: &mut Ui, c: &Colors, on: &mut bool) -> Response {
    let (rect, mut resp) = ui.allocate_exact_size(vec2(54.0, 31.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let t = ui.ctx().animate_bool_with_time(resp.id, *on, 0.2);
    let bg = mix(c.card_hi, c.accent, t);
    ui.painter().rect_filled(rect, CornerRadius::same(16), bg);
    let x = egui::lerp((rect.left() + 15.5)..=(rect.right() - 15.5), t);
    ui.painter().circle_filled(pos2(x, rect.center().y + 0.5), 12.0, Color32::from_black_alpha(40));
    ui.painter().circle_filled(pos2(x, rect.center().y), 12.0, Color32::WHITE);
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

/// label on the left, control on the right
pub fn row(ui: &mut Ui, label: &str, c: &Colors, add: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(label).size(18.0).color(c.text));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| add(ui));
    });
}

/// Sliding-pill segmented control. Returns true if selection changed.
pub fn segmented(ui: &mut Ui, c: &Colors, salt: &str, sel: &mut usize, labels: &[String]) -> bool {
    let n = labels.len().max(1) as f32;
    let w = ui.available_width().min(n * 190.0);
    let (rect, _) = ui.allocate_exact_size(vec2(w, 46.0), Sense::hover());
    let id = ui.id().with(salt);
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(23), c.card_hi);
    let seg_w = rect.width() / n;
    let anim = ui.ctx().animate_value_with_time(id, *sel as f32, 0.22);
    let pill = Rect::from_min_size(
        pos2(rect.left() + anim * seg_w + 3.0, rect.top() + 3.0),
        vec2(seg_w - 6.0, rect.height() - 6.0),
    );
    ui.painter().rect_filled(pill, CornerRadius::same(20), c.accent);
    let mut changed = false;
    for (i, label) in labels.iter().enumerate() {
        let r = Rect::from_min_size(pos2(rect.left() + i as f32 * seg_w, rect.top()), vec2(seg_w, rect.height()));
        let resp = ui.interact(r, id.with(i), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        if resp.clicked() && *sel != i {
            *sel = i;
            changed = true;
        }
        let closeness = (1.0 - (anim - i as f32).abs()).clamp(0.0, 1.0);
        let col = mix(c.muted, Color32::WHITE, closeness);
        ui.painter().text(r.center(), Align2::CENTER_CENTER, label, FontId::proportional(17.0), col);
    }
    changed
}

/// Large pill button with hover/press animation.
pub fn accent_button(ui: &mut Ui, c: &Colors, text: &str, enabled: bool, height: f32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(
        vec2(ui.available_width(), height),
        if enabled { Sense::click() } else { Sense::hover() },
    );
    let hover = ui.ctx().animate_bool_with_time(resp.id.with("h"), resp.hovered() && enabled, 0.15);
    let down = ui.ctx().animate_bool_with_time(resp.id.with("d"), resp.is_pointer_button_down_on(), 0.08);
    let r = rect.shrink(down * 3.0);
    let base = if enabled { mix(c.accent, c.accent_hover, hover) } else { mix(c.card_hi, c.bg, 0.0) };
    let p = ui.painter();
    if enabled {
        p.rect_filled(r.translate(vec2(0.0, 4.0)).expand(hover * 2.0), CornerRadius::same((height / 2.0) as u8), mix(c.bg, c.accent, 0.22 + 0.15 * hover));
    }
    p.rect_filled(r, CornerRadius::same((height / 2.0) as u8), base);
    let tc = if enabled { Color32::WHITE } else { c.muted };
    p.text(r.center(), Align2::CENTER_CENTER, text, FontId::proportional(21.0), tc);
    if enabled { resp.on_hover_cursor(CursorIcon::PointingHand) } else { resp }
}

/// Outlined secondary button.
pub fn ghost_button(ui: &mut Ui, c: &Colors, text: &str) -> Response {
    let font = TextStyle::Button.resolve(ui.style());
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font.clone(), c.accent);
    let size = galley.size() + vec2(36.0, 20.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let hover = ui.ctx().animate_bool_with_time(resp.id.with("h"), resp.hovered(), 0.15);
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(18), mix(Color32::TRANSPARENT, c.accent, 0.16 * hover));
    p.rect_stroke(rect, CornerRadius::same(18), Stroke::new(1.5_f32, c.accent), StrokeKind::Inside);
    p.text(rect.center(), Align2::CENTER_CENTER, text, font, c.accent);
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

/// Sidebar navigation row with an animated accent bar.
pub fn nav_item(ui: &mut Ui, c: &Colors, text: &str, selected: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 48.0), Sense::click());
    let sel = ui.ctx().animate_bool_with_time(resp.id.with("s"), selected, 0.2);
    let hov = ui.ctx().animate_bool_with_time(resp.id.with("h"), resp.hovered(), 0.12);
    let p = ui.painter();
    let bg = mix(mix(Color32::TRANSPARENT, c.card_hi, hov * 0.7), c.card_hi, sel);
    p.rect_filled(rect, CornerRadius::same(14), bg);
    let bar = Rect::from_min_size(pos2(rect.left() + 6.0, rect.center().y - 11.0 * sel), vec2(4.0, 22.0 * sel));
    p.rect_filled(bar, CornerRadius::same(2), c.accent);
    let col = mix(mix(c.muted, c.text, hov), c.text, sel);
    p.text(pos2(rect.left() + 22.0 + 4.0 * sel, rect.center().y), Align2::LEFT_CENTER, text, FontId::proportional(18.5), col);
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

/// Rounded progress bar whose fill eases toward the value.
pub fn progress_bar(ui: &mut Ui, c: &Colors, id: &str, value: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 16.0), Sense::hover());
    let v = ui.ctx().animate_value_with_time(ui.id().with(id), value.clamp(0.0, 1.0), 0.35);
    ui.painter().rect_filled(rect, CornerRadius::same(8), c.card_hi);
    if v > 0.001 {
        let fill = Rect::from_min_size(rect.min, vec2((rect.width() * v).max(16.0), rect.height()));
        ui.painter().rect_filled(fill, CornerRadius::same(8), c.accent);
    }
}

/// Clickable colour swatch for palette selection.
pub fn swatch(ui: &mut Ui, c: &Colors, color: Color32, selected: bool, label: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(96.0, 74.0), Sense::click());
    let sel = ui.ctx().animate_bool_with_time(resp.id.with("s"), selected, 0.2);
    let hov = ui.ctx().animate_bool_with_time(resp.id.with("h"), resp.hovered(), 0.12);
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(16), mix(c.card_hi, c.card, 0.0));
    p.rect_stroke(rect, CornerRadius::same(16), Stroke::new(1.0 + 1.5 * sel, mix(c.stroke, color, sel.max(hov * 0.6))), StrokeKind::Inside);
    p.circle_filled(pos2(rect.center().x, rect.top() + 26.0), 13.0 + 2.0 * hov, color);
    p.text(pos2(rect.center().x, rect.bottom() - 15.0), Align2::CENTER_CENTER, label, FontId::proportional(14.5), c.text);
    resp.on_hover_cursor(CursorIcon::PointingHand)
}
