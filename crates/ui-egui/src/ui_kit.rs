//! The pieces DraftCraft's windows are built from, so they look alike: an on/off switch, a card
//! that groups settings under a heading, tabs, a note in small type, a status pill and the
//! accent button a window's main action takes. Colours come from [`Tokens`].

use egui::{Color32, CornerRadius, Margin, Rect, Response, RichText, Sense, Stroke, Ui, Vec2, pos2, vec2};

use crate::theme::Tokens;

/// The round corners of cards and of the controls in them.
pub const RADIUS: u8 = 8;

/// An on/off switch: a pill with a knob that slides to the accent side when on. Reads as a
/// checkbox to screen readers. The response is `changed` when clicked.
pub fn switch(ui: &mut Ui, on: &mut bool, label: &str) -> Response {
    let size = vec2(34.0, 19.0);
    let (rect, mut resp) = ui.allocate_exact_size(size, Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let enabled = ui.is_enabled();
    let value = *on;
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Switch, enabled, value, label));
    if ui.is_rect_visible(rect) {
        let t = Tokens::get();
        let how = ui.ctx().animate_bool_responsive(resp.id, *on);
        let fill = if *on { t.accent } else { t.control };
        let fill = if enabled { fill } else { fill.gamma_multiply(0.5) };
        let r = rect.height() / 2.0;
        let p = ui.painter();
        p.rect_filled(rect, r, fill);
        if resp.hovered() && enabled {
            p.rect_stroke(rect, r, Stroke::new(1.0, t.hover.gamma_multiply(0.6)), egui::StrokeKind::Inside);
        }
        let x = egui::lerp((rect.left() + r)..=(rect.right() - r), how);
        let knob = if enabled { Color32::WHITE } else { Color32::from_gray(200) };
        p.circle_filled(pos2(x, rect.center().y + 0.5), r - 2.5, Color32::from_black_alpha(40));
        p.circle_filled(pos2(x, rect.center().y), r - 2.5, knob);
    }
    resp
}

/// A switch and its label on one row; clicking the label flips it too.
pub fn toggle(ui: &mut Ui, on: &mut bool, label: &str) -> Response {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let mut resp = switch(ui, on, label);
        let text = ui.add(egui::Label::new(label).sense(Sense::click()).selectable(false));
        if text.clicked() && ui.is_enabled() {
            *on = !*on;
            resp.mark_changed();
        }
        resp | text
    })
    .inner
}

/// A heading in small capitals' place: the title of a group of settings.
pub fn heading(ui: &mut Ui, text: &str) {
    let t = Tokens::get();
    ui.label(RichText::new(text).size(13.0).strong().color(t.text_dim));
}

/// A card: a rounded, slightly darker panel holding a group of settings, with `title` above it
/// when there is one. Fills the width it is given.
pub fn section<R>(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    let t = Tokens::get();
    if !title.is_empty() {
        ui.add_space(4.0);
        heading(ui, title);
        ui.add_space(2.0);
    }
    let r = card_frame(&t)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 6.0;
            add(ui)
        })
        .inner;
    ui.add_space(4.0);
    r
}

/// The frame of a [`section`].
pub fn card_frame(t: &Tokens) -> egui::Frame {
    egui::Frame::new()
        .fill(t.chrome_dark)
        .stroke(Stroke::new(1.0, t.border.gamma_multiply(0.7)))
        .corner_radius(CornerRadius::same(RADIUS))
        .inner_margin(Margin::symmetric(12, 10))
}

/// A note in small, faint type that wraps.
pub fn hint(ui: &mut Ui, text: &str) {
    let t = Tokens::get();
    ui.add(egui::Label::new(RichText::new(text).small().color(t.text_faint)).wrap());
}

/// A small rounded label in `color`, such as "On" beside a switch.
pub fn pill(ui: &mut Ui, text: &str, color: Color32) -> Response {
    let font = crate::theme::small();
    let galley = ui.painter().layout_no_wrap(text.to_string(), font, color);
    let size = galley.size() + vec2(14.0, 4.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, rect.height() / 2.0, color.gamma_multiply(0.18));
    p.rect_stroke(rect, rect.height() / 2.0, Stroke::new(1.0, color.gamma_multiply(0.6)), egui::StrokeKind::Inside);
    p.galley(rect.center() - galley.size() / 2.0, galley, color);
    resp
}

/// The button of a window's main action, filled with the accent colour.
pub fn primary(ui: &mut Ui, text: &str) -> Response {
    let t = Tokens::get();
    ui.add(egui::Button::new(RichText::new(text).color(Color32::WHITE)).fill(t.accent).corner_radius(6).min_size(vec2(88.0, 26.0)))
}

/// An ordinary button the same size as [`primary`].
pub fn secondary(ui: &mut Ui, text: &str) -> Response {
    ui.add(egui::Button::new(text).corner_radius(6).min_size(vec2(88.0, 26.0)))
}

/// Tabs as a segmented strip: the chosen one is filled. `selected` is the index of the chosen tab.
pub fn tabs(ui: &mut Ui, selected: &mut usize, labels: &[&str]) {
    let t = Tokens::get();
    let font = crate::theme::body();
    let pad = vec2(14.0, 6.0);
    let galleys: Vec<_> = labels.iter().map(|l| ui.painter().layout_no_wrap((*l).to_string(), font.clone(), t.text)).collect();
    let width: f32 = galleys.iter().map(|g| g.size().x + 2.0 * pad.x).sum::<f32>() + 6.0;
    let height = galleys.iter().map(|g| g.size().y).fold(0.0, f32::max) + 2.0 * pad.y + 6.0;
    let (outer, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    ui.painter().rect_filled(outer, RADIUS, t.chrome_dark);
    ui.painter().rect_stroke(outer, RADIUS, Stroke::new(1.0, t.border.gamma_multiply(0.7)), egui::StrokeKind::Inside);
    let mut x = outer.left() + 3.0;
    for (i, galley) in galleys.into_iter().enumerate() {
        let w = galley.size().x + 2.0 * pad.x;
        let rect = Rect::from_min_size(pos2(x, outer.top() + 3.0), vec2(w, outer.height() - 6.0));
        let id = ui.scope_id().with(("tab", i));
        let resp = ui.interact(rect, id, Sense::click());
        let chosen = *selected == i;
        let label = labels.get(i).copied().unwrap_or_default();
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, chosen, label));
        if resp.clicked() {
            *selected = i;
        }
        let p = ui.painter();
        if chosen {
            p.rect_filled(rect, RADIUS - 2, t.tab_active);
        } else if resp.hovered() {
            p.rect_filled(rect, RADIUS - 2, t.control_hover.gamma_multiply(0.4));
        }
        let color = if chosen { t.text } else { t.text_dim };
        p.galley(rect.center() - galley.size() / 2.0, galley, color);
        x += w;
    }
}

/// The tab a window shows, kept between frames under `id`.
pub fn tab_state(ui: &Ui, id: egui::Id) -> usize {
    ui.data(|d| d.get_temp::<usize>(id)).unwrap_or(0)
}

/// Remember the tab a window shows.
pub fn set_tab_state(ui: &Ui, id: egui::Id, tab: usize) {
    ui.data_mut(|d| d.insert_temp(id, tab));
}

/// A row with `label` on the left and the control `add` puts on the right, as settings lists
/// lay them out.
pub fn row<R>(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.horizontal(|ui| {
        ui.label(label);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), add).inner
    })
    .inner
}

/// A thin line between groups inside a card.
pub fn divider(ui: &mut Ui) {
    let t = Tokens::get();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 7.0), Sense::hover());
    ui.painter().hline(rect.x_range(), rect.center().y, Stroke::new(1.0, t.border.gamma_multiply(0.6)));
}

/// The symbol an object snap mode is marked with on the drawing area (a square for Endpoint, a
/// triangle for Midpoint, ...), `s` half its size.
pub fn snap_symbol(p: &egui::Painter, at: egui::Pos2, mode: u32, s: f32, st: Stroke) {
    use draftcraft_engine::snap::mode;
    use egui::Shape;
    match mode {
        mode::END => {
            p.rect_stroke(Rect::from_center_size(at, vec2(2.0 * s, 2.0 * s)), 0.0, st, egui::StrokeKind::Middle);
        }
        mode::MID => {
            p.add(Shape::closed_line(vec![at + vec2(0.0, -s), at + vec2(s, s * 0.8), at + vec2(-s, s * 0.8)], st));
        }
        mode::CEN => {
            p.circle_stroke(at, s, st);
        }
        mode::GCEN => {
            p.circle_stroke(at, s, st);
            p.line_segment([at + vec2(-s * 0.45, 0.0), at + vec2(s * 0.45, 0.0)], st);
            p.line_segment([at + vec2(0.0, -s * 0.45), at + vec2(0.0, s * 0.45)], st);
        }
        mode::QUA => {
            p.add(Shape::closed_line(vec![at + vec2(0.0, -s), at + vec2(s, 0.0), at + vec2(0.0, s), at + vec2(-s, 0.0)], st));
        }
        mode::INT | mode::APP => {
            p.line_segment([at + vec2(-s, -s), at + vec2(s, s)], st);
            p.line_segment([at + vec2(s, -s), at + vec2(-s, s)], st);
            if mode == mode::APP {
                p.rect_stroke(Rect::from_center_size(at, vec2(2.0 * s, 2.0 * s)), 0.0, st, egui::StrokeKind::Middle);
            }
        }
        mode::PER => {
            p.line(vec![at + vec2(-s, -s), at + vec2(-s, s), at + vec2(s, s)], st);
            p.line(vec![at + vec2(-s, 0.0), at + vec2(0.0, 0.0), at + vec2(0.0, s)], st);
        }
        mode::TAN => {
            p.circle_stroke(at, s * 0.8, st);
            p.line_segment([at + vec2(-s, -s), at + vec2(s, -s)], st);
        }
        mode::NOD => {
            p.circle_stroke(at, s, st);
            p.line_segment([at + vec2(-s, -s), at + vec2(s, s)], st);
            p.line_segment([at + vec2(s, -s), at + vec2(-s, s)], st);
        }
        mode::INS => {
            p.line(
                vec![
                    at + vec2(-s, -s),
                    at + vec2(0.0, -s),
                    at + vec2(0.0, 0.0),
                    at + vec2(s, 0.0),
                    at + vec2(s, s),
                    at + vec2(-s, s),
                    at + vec2(-s, -s),
                ],
                st,
            );
        }
        mode::EXT => {
            for i in 0..3 {
                let x = -s + i as f32 * s;
                p.circle_filled(at + vec2(x, 0.0), st.width * 0.75, st.color);
            }
        }
        mode::PAR => {
            p.line_segment([at + vec2(-s, s * 0.4), at + vec2(-s * 0.1, -s)], st);
            p.line_segment([at + vec2(s * 0.1, s), at + vec2(s, -s * 0.4)], st);
        }
        _ => {
            p.line(vec![at + vec2(-s, -s), at + vec2(s, -s), at + vec2(-s, s), at + vec2(s, s), at + vec2(-s, -s)], st);
        }
    }
}
