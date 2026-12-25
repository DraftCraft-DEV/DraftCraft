//! The in-place text editor. While MTEXT asks for its text, a text box opens on the canvas at
//! the text's location and width with a formatting toolbar (font, height, bold, italic,
//! underline, overline, colour, alignment, lists, tabs) and a ruler for the paragraph's indents
//! and tab stops; TEXTEDIT (a double-click) opens it the same way on an MTEXT or a multileader's
//! text.
//!
//! One line of plain text, a TEXT, an attribute definition or a dimension's text, is edited in
//! the same editor's one-line box, over the text as drawn and without toolbar or ruler: it opens
//! with its whole text selected, so typing replaces it; Enter or a click on the drawing outside
//! the box keeps what was typed and Esc cancels; unchanged text is kept as it is, with no undo
//! step; an emptied box keeps a text's old value and gives a dimension back its measured value
//! (`<>`), which the box shows under a dimension's text. A draft stays with its object and
//! drawing, and each box starts with no undo history. These one-line behaviours are adapted from
//! storytold/cadcraft#3345's `line_editor.rs` (MIT OR Apache-2.0, "ArtCraft Team and the
//! CADCraft contributors"), changed for DraftCraft: they are this editor's one-line mode, not a
//! second editor, and a click outside counts on the drawing only, when it is let go.
//!
//! What the box edits comes from the engine ([`draftcraft_engine::Session::text_editor`]); the
//! text and its formats live in the engine's [`draftcraft_engine::mtext_edit::Formatted`]; the
//! new text goes back through the running command, so undo, scripts and the command line work as
//! they do without the box. This file only draws and forwards edits.

use std::sync::Arc;

use draftcraft_engine::mtext_edit::{CharFmt, Flag, Formatted, ListStyle, MTextColor, ParaAlign, TabKind};
use draftcraft_engine::{EditorKind, Input, TextEditor};
use egui::text::{CCursor, CCursorRange, LayoutJob};
use egui::{Align2, Color32, FontId, Pos2, Rect, RichText, Sense, Shape, Stroke, TextFormat, pos2, vec2};

use crate::CadApp;
use crate::canvas::Xf;
use crate::theme::Tokens;

/// Smallest and largest size of the text in the box, in points: the box stays readable at any zoom.
const MIN_PX: f32 = 13.0;
const MAX_PX: f32 = 36.0;
/// The one-line box's narrowest width, in points: its OK and Cancel buttons fit.
const LINE_MIN_W: f32 = 240.0;
/// The text field's margin around its text, in points.
const TEXT_MARGIN: f32 = 4.0;
/// Families the font list offers besides the one set in the text.
const FAMILIES: [&str; 6] = ["Arial", "Times New Roman", "Courier New", "Verdana", "Georgia", "Calibri"];
/// The standard colours (ACI 1..=7) of the colour menu.
const SWATCHES: [u16; 7] = [1, 2, 3, 4, 5, 6, 7];
/// Ruler snap, in text heights.
const SNAP: f64 = 0.25;

/// Keep the actual diameter character in editable text even without optional fonts.
/// This original circle-and-slash rasterizer is a last fallback, after installed fonts.
pub(crate) fn install_diameter_glyph(ctx: &egui::Context) {
    ctx.add_glyph_rasterizer(egui::GlyphRasterizer::new("draftcraft::diameter", |request| {
        if request.cluster != "⌀" || !request.font_size_px.is_finite() || !(1.0..=1024.0).contains(&request.font_size_px) {
            return None;
        }
        let size = request.font_size_px;
        let side = (size * 0.8).ceil() as usize + 2;
        let center = vec2(1.0 + size * 0.4, 1.0 + size * 0.4);
        let radius = size * 0.3;
        let half_stroke = (size * 0.05).max(1.0) * 0.5;
        let start = center + vec2(-radius, radius);
        let segment = vec2(2.0 * radius, -2.0 * radius);
        let mut pixels = Vec::with_capacity(side * side);
        for y in 0..side {
            for x in 0..side {
                let point = vec2(x as f32 + 0.5, y as f32 + 0.5);
                let ring_distance = ((point - center).length() - radius).abs();
                let along = ((point - start).dot(segment) / segment.length_sq()).clamp(0.0, 1.0);
                let slash_distance = (point - (start + segment * along)).length();
                let alpha = ((half_stroke + 0.5 - ring_distance.min(slash_distance)).clamp(0.0, 1.0) * 255.0).round() as u8;
                pixels.push(Color32::from_white_alpha(alpha));
            }
        }
        Some(egui::RasterizedGlyph {
            bitmap: egui::GlyphBitmap {
                image: egui::ColorImage::new([side, side], pixels),
                offset_px: vec2(0.0, -size * 0.8 - 1.0),
                is_color: false,
            },
            advance_px: size * 0.85 + 2.0,
        })
    }));
}

#[derive(Clone)]
struct State {
    /// The object being edited ([`TextEditor::key`]; empty for new MTEXT) and the drawing that
    /// holds it ([`draftcraft_engine::DocState::uid`]): handles repeat across drawings, so another
    /// object or drawing starts afresh and a draft never goes to another object.
    key: String,
    drawing: Option<u64>,
    fmt: Formatted,
    /// Format of the next typed character when nothing is selected.
    typing: CharFmt,
    /// Caret the `typing` format was set for.
    typing_at: usize,
    /// Height of the toolbar and ruler above the text box (last frame).
    top: f32,
    /// Selection (characters) of the last frame, for toolbar actions of this one.
    sel: (usize, usize),
    /// A caret position to set on the text box in the next frame (after a toolbar insertion).
    caret: Option<usize>,
    /// How far the box has been dragged from where the text is (screen points).
    offset: egui::Vec2,
    /// The text box has had the keyboard focus once (it takes it when it opens).
    focused: bool,
    /// Characters to select in the text box once it has the focus (an unfocused field keeps only
    /// its caret): all of one line when it opens, or what the shortcut menu asked for.
    select: Option<(usize, usize)>,
    /// Height of the text field (last frame), 0 before it is first shown.
    field_h: f32,
    /// One line: the pointer was pressed on the drawing outside the box; letting it go keeps what
    /// was typed.
    pressed_outside: bool,
}

/// The editor settings of its shortcut menu, kept while the app runs.
#[derive(Clone, Copy)]
struct Settings {
    toolbar: bool,
    ruler: bool,
    /// The box hides the drawing behind it (Show Background).
    opaque: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { toolbar: true, ruler: true, opaque: true }
    }
}

fn settings_id() -> egui::Id {
    egui::Id::unique("mtext_editor_settings")
}

/// What the text box's shortcut menu asked for.
#[derive(Clone, Copy, PartialEq)]
enum MenuAction {
    SelectAll,
    Upper,
    Lower,
    RemoveFormatting,
    Insert(&'static str),
    Field,
}

fn state_id() -> egui::Id {
    egui::Id::unique("mtext_editor_state")
}

fn edit_id() -> egui::Id {
    egui::Id::unique("mtext_editor_text")
}

/// The ACI index or true colour as a screen colour.
fn color32(c: MTextColor) -> Color32 {
    let rgb = match c {
        MTextColor::Aci(v) => draftcraft_color::aci_rgb(u8::try_from(v).unwrap_or(7)),
        MTextColor::Rgb(v) => draftcraft_color::Rgb((v >> 16) as u8, (v >> 8) as u8, v as u8),
    };
    Color32::from_rgb(rgb.0, rgb.1, rgb.2)
}

/// The Text Editor ribbon tab's buttons (`ui.mtext.<action>`), applied on the editor's next frame.
pub(crate) const ACTIONS: &[&str] = &[
    "bold",
    "italic",
    "underline",
    "overline",
    "left",
    "center",
    "right",
    "justify",
    "bullets",
    "numbers",
    "degree",
    "plusminus",
    "diameter",
    "tab",
    "field",
    "ok",
    "cancel",
];

/// What the editor edits: the text the running command asks for now, MTEXT's new text or the
/// text TEXTEDIT edits.
fn editing(app: &CadApp) -> Option<TextEditor> {
    let asking = app.session.current_prompt().is_some_and(|p| p.accept.text && !p.accept.point);
    if asking { app.session.text_editor() } else { None }
}

/// Whether the editor is open: MTEXT is collecting its text, or TEXTEDIT an object's new text.
pub(crate) fn is_open(app: &CadApp) -> bool {
    editing(app).is_some()
}

/// One line of plain text (TEXT, an attribute definition, a dimension's text): the one-line box.
fn is_line(kind: &EditorKind) -> bool {
    matches!(kind, EditorKind::Line | EditorKind::Dimension { .. })
}

/// A new box's state for `ed`, in drawing `drawing`: TEXTEDIT's text (one line as plain text) or
/// MTEXT's new, empty one. One line opens with its whole text selected, as AutoCAD's does, so
/// typing replaces it; multiline text with the caret at its end.
fn fresh(app: &CadApp, ed: &TextEditor, drawing: Option<u64>) -> State {
    let mt = &ed.mtext;
    let single = is_line(&ed.kind);
    let mut fmt = if single {
        let mut f = Formatted::default();
        f.set_text(&mt.contents, &CharFmt::default());
        f
    } else {
        Formatted::from_contents(&mt.contents)
    };
    if let Some(f) = app.session.doc().ok().and_then(|d| d.text_style(&mt.style).map(|s| s.font.clone())) {
        // A family name, not a font file (`txt.shx`, `arial.ttf`).
        if !f.is_empty() && !f.contains('.') {
            fmt.base_font = f;
        }
    }
    let end = fmt.len();
    State {
        key: ed.key.clone(),
        drawing,
        fmt,
        typing: CharFmt::default(),
        typing_at: end,
        top: if single { 12.0 } else { 70.0 },
        sel: if single { (0, end) } else { (end, end) },
        caret: (!single && end > 0).then_some(end),
        offset: egui::Vec2::ZERO,
        focused: false,
        select: (single && end > 0).then_some((0, end)),
        field_h: 0.0,
        pressed_outside: false,
    }
}

/// What OK sends back for `ed`, edited into `fmt`: the new text, or `None` to keep the text as it
/// is (Enter: no edit and no undo step, so a dimension read from a file keeps the block it was
/// read with). An emptied box keeps a text's old value, and gives a dimension back its measured
/// value (`<>`) unless it already shows it; new MTEXT left empty makes none.
fn answer(ed: &TextEditor, fmt: &Formatted) -> Option<String> {
    if fmt.is_empty() {
        let dimension = matches!(ed.kind, EditorKind::Dimension { .. });
        return (dimension && ed.mtext.contents != "<>").then(|| "<>".to_string());
    }
    // One line goes back as plain text.
    let new = if is_line(&ed.kind) { fmt.text().replace(['\r', '\n'], " ") } else { fmt.to_contents() };
    (ed.kind == EditorKind::NewMText || new != ed.mtext.contents).then_some(new)
}

/// One line of text as drawn, on screen: its extents' corners through the view; `None` without
/// extents, a view or a usable rectangle.
fn drawn_rect(ed: &TextEditor, xf: Option<Xf>) -> Option<Rect> {
    let (b, x) = ed.extents.zip(xf)?;
    let corners = [(b.min.x, b.min.y), (b.max.x, b.min.y), (b.max.x, b.max.y), (b.min.x, b.max.y)];
    let r = Rect::from_points(&corners.map(|(cx, cy)| x.to_screen(draftcraft_geom::Vec2::new(cx, cy))));
    (r.is_finite() && r.is_positive()).then_some(r)
}

/// The top-left corner on screen of the one-line text field, `width` wide and `field_h` high:
/// from the left edge of the text as drawn (`drawn`) and centred on it, or else at the text's
/// insertion point by its attachment (left, centre or right; top, middle or bottom).
fn line_corner(ed: &TextEditor, drawn: Option<Rect>, xf: Option<Xf>, rect: Rect, width: f32, field_h: f32) -> Pos2 {
    if let Some(r) = drawn {
        return pos2(r.left() - TEXT_MARGIN, r.center().y - field_h / 2.0);
    }
    let mt = &ed.mtext;
    let (anchor, text_px) = xf.map_or((rect.center(), 0.0), |x| (x.to_screen(mt.insert.xy()), (mt.height * x.scale) as f32));
    let text_px = if text_px.is_finite() { text_px.clamp(0.0, 10_000.0) } else { 0.0 };
    let code = mt.attach.clamp(1, 9) - 1;
    let (col, row) = (f32::from(code % 3), code / 3);
    let middle = match row {
        0 => anchor.y + text_px / 2.0,
        1 => anchor.y,
        _ => anchor.y - text_px / 2.0,
    };
    pos2(anchor.x - col * width / 2.0, middle - field_h / 2.0)
}

/// Whether point `p` is on the drawing: in the drawing area, under no window, menu or panel.
fn on_drawing(app: &CadApp, ctx: &egui::Context, p: Pos2) -> bool {
    app.canvas.xf.is_some_and(|x| x.rect.contains(p)) && ctx.layer_id_at(p) == Some(egui::LayerId::background())
}

/// Apply a Text Editor ribbon button to the editor's selection (or the next typed text).
/// `Some` when it ends the editor.
fn ribbon_action(st: &mut State, action: &str, base_h: f64) -> Option<Done> {
    let range = st.sel.0.min(st.sel.1)..st.sel.0.max(st.sel.1);
    let align = |st: &mut State, al: ParaAlign| {
        let on = st.fmt.para(st.fmt.paragraph_of(range.start)).align == al;
        st.fmt.edit_paras(range.clone(), |p| p.align = if on { ParaAlign::Default } else { al });
    };
    match action {
        "bold" => toggle(st, Flag::Bold),
        "italic" => toggle(st, Flag::Italic),
        "underline" => toggle(st, Flag::Underline),
        "overline" => toggle(st, Flag::Overline),
        "left" => align(st, ParaAlign::Left),
        "center" => align(st, ParaAlign::Center),
        "right" => align(st, ParaAlign::Right),
        "justify" => align(st, ParaAlign::Justify),
        "bullets" => st.fmt.make_list(range.clone(), ListStyle::Bullet, 3.0 * base_h),
        "numbers" => st.fmt.make_list(range.clone(), ListStyle::Number, 3.0 * base_h),
        "degree" => insert(st, "°"),
        "plusminus" => insert(st, "±"),
        "diameter" => insert(st, "⌀"),
        "tab" => insert(st, "\t"),
        "ok" => return Some(Done::Ok),
        "cancel" => return Some(Done::Cancel),
        _ => {}
    }
    None
}

/// Show the editor while MTEXT collects its text or TEXTEDIT an object's new text; clears its
/// state otherwise.
pub fn show(app: &mut CadApp, ctx: &egui::Context) {
    let Some(ed) = editing(app) else {
        ctx.data_mut(|d| d.remove::<State>(state_id()));
        app.ribbon_context.text_action = None;
        return;
    };
    let mt = &ed.mtext;
    let single = is_line(&ed.kind);
    let t = Tokens::get();
    let (rect, scale) = app.canvas.xf.map_or((ctx.content_rect(), 20.0), |x| (x.rect, x.scale.max(1e-6)));
    let mut settings: Settings = ctx.data_mut(|d| d.get_temp(settings_id())).unwrap_or_default();
    let drawing = app.session.state().ok().map(|s| s.uid);
    // This object's draft in this drawing: another object, or one with the same handle in another
    // drawing, starts afresh.
    let kept = ctx.data_mut(|d| d.get_temp::<State>(state_id())).filter(|st| st.key == ed.key && st.drawing == drawing);
    // A click outside counts from the frame after the box opened, not the double-click itself.
    let armed = kept.is_some();
    let mut st = kept.unwrap_or_else(|| {
        // Every box shares one text field: a new one starts with no undo history, so Undo in it
        // can't bring back another object's text.
        let mut s = egui::TextEdit::load_state(ctx, edit_id()).unwrap_or_default();
        s.clear_undoer();
        s.store(ctx, edit_id());
        fresh(app, &ed, drawing)
    });
    let base_h = if mt.height > 0.0 { mt.height } else { 0.2 };
    let px = ((base_h * scale) as f32).clamp(MIN_PX, MAX_PX);
    // One line covers the text as drawn (its extents on screen), whatever its justification, and
    // is as wide as the longer of that and the text typed.
    let drawn = if single { drawn_rect(&ed, app.canvas.xf) } else { None };
    let width = if single {
        let typed = ctx.fonts_mut(|f| f.layout_no_wrap(st.fmt.text().to_string(), FontId::proportional(px), t.text).size().x);
        (typed.max(drawn.map_or(0.0, |r| r.width())) + 2.0 * px).clamp(LINE_MIN_W, (rect.width() * 0.9).max(LINE_MIN_W))
    } else if mt.width > 0.0 {
        ((mt.width * scale) as f32).clamp(280.0, rect.width().max(280.0) * 0.9)
    } else {
        380.0
    };
    let field_h = if st.field_h > 0.0 { st.field_h } else { px * 1.4 + 2.0 * TEXT_MARGIN };
    // Room above and below one line, so that the box also hides text drawn taller than it.
    let pad = drawn.map_or(0.0, |r| ((r.height() - field_h) / 2.0).clamp(0.0, 120.0));
    // The text box's top-left corner on screen (rotation is ignored while editing).
    let at = if single {
        line_corner(&ed, drawn, app.canvas.xf, rect, width, field_h)
    } else {
        let code = usize::from(mt.attach.clamp(1, 9) - 1);
        let (col, row) = ((code % 3) as f64, (code / 3) as f64);
        let ww = f64::from(width) / scale;
        let corner = draftcraft_geom::Vec2::new(mt.insert.x - col * ww / 2.0, mt.insert.y + row * base_h * 2.0);
        app.canvas.xf.map_or(rect.center(), |x| x.to_screen(corner))
    };
    let max_x = (rect.right() - width - 8.0).max(rect.left());
    let at = at + st.offset;
    let pos = pos2(at.x.clamp(rect.left(), max_x), at.y.clamp(rect.top() + st.top, (rect.bottom() - 120.0).max(rect.top() + st.top)));

    let mut done = Done::No;
    let mut menu = None;
    if let Some(action) = app.ribbon_context.text_action.take() {
        if action == "field" {
            menu = Some(MenuAction::Field);
        } else if let Some(d) = ribbon_action(&mut st, action, base_h) {
            done = d;
        }
        ctx.memory_mut(|m| m.request_focus(edit_id()));
    }
    let top_start = pos.y - st.top;
    let fill = if settings.opaque { t.panel } else { t.panel.gamma_multiply(0.55) };
    let area = egui::Area::new(egui::Id::unique("mtext_editor_area")).order(egui::Order::Foreground).fixed_pos(pos2(pos.x, top_start));
    let shown = area.show(ctx, |ui| {
        egui::Frame::NONE.fill(fill).stroke(Stroke::new(1.0, t.accent)).inner_margin(egui::Margin::same(0)).show(ui, |ui| {
            ui.set_width(width);
            let y0 = ui.cursor().top();
            // The grip strip along the top moves the box out of the way of the drawing.
            let (grip, resp) = ui.allocate_exact_size(vec2(width, 8.0), Sense::drag());
            let dots = if resp.hovered() || resp.dragged() { t.text } else { t.text_dim };
            for i in -2..=2 {
                ui.painter().circle_filled(grip.center() + vec2(i as f32 * 6.0, 0.0), 1.2, dots);
            }
            let resp = resp.on_hover_text(crate::tl!("Drag to move the text editor")).on_hover_cursor(egui::CursorIcon::Grab);
            if resp.dragged() {
                st.offset += resp.drag_delta();
            }
            if !single {
                if settings.toolbar {
                    toolbar(ui, &mut st, base_h);
                }
                if settings.ruler {
                    ruler(ui, &mut st, px, width, base_h);
                }
            }
            if pad > 0.0 {
                ui.add_space(pad);
            }
            st.top = ui.cursor().top() - y0;
            if let Some(m) = text_box(ui, &mut st, (base_h, px, width, single), &t, &mut settings) {
                menu = Some(m);
            }
            if let EditorKind::Dimension { measured } = &ed.kind {
                // What `<>` stands for: the measured value, as the dimension's style writes it.
                ui.label(RichText::new(format!("<> = {measured}")).small().color(t.text_dim));
            }
            if pad > 0.0 {
                ui.add_space(pad);
            }
            ui.horizontal(|ui| {
                ui.add_space(4.0);
                if ui.button(crate::tl!("OK")).clicked() {
                    done = Done::Ok;
                }
                if ui.button(crate::tl!("Cancel")).clicked() {
                    done = Done::Cancel;
                }
                let finish = if single {
                    crate::tl!("Enter to finish")
                } else if ui.ctx().os().is_mac() {
                    crate::tl!("⌘↩ to finish")
                } else {
                    crate::tl!("Ctrl+Enter to finish")
                };
                ui.label(RichText::new(finish).small().color(t.text_dim));
            });
        });
    });
    ctx.data_mut(|d| d.insert_temp(settings_id(), settings));
    match menu {
        Some(MenuAction::Field) => {
            // FIELD hands back the field's code; it goes in at the caret when the dialog closes.
            crate::fielddlg::open(app, crate::fielddlg::Target::Editor);
        }
        Some(m) => menu_action(&mut st, m),
        None => {}
    }
    if let Some(code) = app.field_insert.take() {
        insert(&mut st, &code);
    }
    // One line: a press on the drawing outside the box (from the frame after it opened), once let
    // go, keeps what was typed. The click is spent there: the drawing gets it while the box still
    // asks for text, which ignores a point.
    if single
        && armed
        && let Some(p) = ctx.input(|i| i.pointer.interact_pos().filter(|_| i.pointer.primary_pressed()))
    {
        st.pressed_outside = !shown.response.rect.contains(p) && on_drawing(app, ctx, p);
    }
    if done != Done::No {
        // A button or the ribbon ended the editor.
    } else if app.ui.dialog.as_deref() == Some("field") {
        // Keys belong to the Field dialog while it is open over the editor.
    } else if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        done = Done::Cancel;
    } else if ctx.input(|i| (i.modifiers.command || single) && i.key_pressed(egui::Key::Enter))
        || (st.pressed_outside && ctx.input(|i| i.pointer.primary_released()))
    {
        // Enter (Ctrl+Enter in multiline text), or a click on the drawing outside one line.
        done = Done::Ok;
    }
    match done {
        Done::No => {
            ctx.data_mut(|d| d.insert_temp(state_id(), st));
        }
        Done::Ok => {
            ctx.data_mut(|d| d.remove::<State>(state_id()));
            // The editor holds the whole contents: one input (or Enter to keep the text as it
            // is), then Enter ends MTEXT's text entry.
            let input = match answer(&ed, &st.fmt) {
                Some(text) => Some(Input::Text(text)),
                None if ed.kind == EditorKind::NewMText => None,
                None => Some(Input::Enter),
            };
            if let Some(input) = input
                && let Err(e) = app.session.input(input)
            {
                app.session.echo(e.to_string());
            }
            if app.session.running.as_ref().is_some_and(|r| r.id == "mtext") {
                let _ = app.session.input(Input::Enter);
            }
        }
        Done::Cancel => {
            ctx.data_mut(|d| d.remove::<State>(state_id()));
            app.session.cancel();
        }
    }
}

#[derive(PartialEq)]
enum Done {
    No,
    Ok,
    Cancel,
}

/// Change the selected characters' format, or the next typed ones' when nothing is selected.
fn change(st: &mut State, f: impl Fn(&mut CharFmt)) {
    let (a, b) = st.sel;
    if a == b {
        f(&mut st.typing);
    } else {
        st.fmt.edit(a.min(b)..a.max(b), f);
    }
}

fn current(st: &State) -> CharFmt {
    let (a, b) = st.sel;
    if a == b { st.typing.clone() } else { st.fmt.fmt_at(a.min(b)) }
}

fn toggle(st: &mut State, flag: Flag) {
    let (a, b) = st.sel;
    if a == b {
        let on = !flag_of(&st.typing, flag);
        change(st, |c| set_flag(c, flag, on));
    } else {
        st.fmt.toggle(a.min(b)..a.max(b), flag);
    }
}

fn flag_of(c: &CharFmt, f: Flag) -> bool {
    match f {
        Flag::Bold => c.bold,
        Flag::Italic => c.italic,
        Flag::Underline => c.underline,
        Flag::Overline => c.overline,
    }
}

fn set_flag(c: &mut CharFmt, f: Flag, on: bool) {
    match f {
        Flag::Bold => c.bold = on,
        Flag::Italic => c.italic = on,
        Flag::Underline => c.underline = on,
        Flag::Overline => c.overline = on,
    }
}

/// MTEXT formatting toolbar for the current selection: font, height, bold/italic/underline/overline, colour, alignment, lists, tab, degree/plus-minus and Diameter. Font, bold/italic/underline/overline, ByLayer/palette colour, alignment, list, tab and special-character changes refocus the editor; height and custom RGB colour changes do not.
fn toolbar(ui: &mut egui::Ui, st: &mut State, base_h: f64) {
    let cur = current(st);
    let range = st.sel.0.min(st.sel.1)..st.sel.0.max(st.sel.1);
    let mut refocus = false;
    ui.horizontal_wrapped(|ui| {
        ui.add_space(4.0);
        // Font
        let shown = cur.font.clone().unwrap_or_else(|| st.fmt.base_font.clone());
        craft_ui::ComboBox::from_id_salt("mtext_font")
            .width(120.0)
            .selected_text(shown.clone())
            .show_ui(ui, |ui| {
                for fam in FAMILIES.iter().map(ToString::to_string).chain(cur.font.clone().filter(|f| !FAMILIES.contains(&f.as_str()))) {
                    if ui.selectable_label(shown == fam, &fam).clicked() {
                        change(st, |c| c.font = Some(fam.clone()));
                        refocus = true;
                    }
                }
            })
            .response
            .accessible_name(crate::tl!("Font"));
        // Height
        let mut h = cur.height.unwrap_or(base_h);
        if height_field(ui, &mut h, base_h) {
            let none = (h - base_h).abs() < 1e-9;
            change(st, |c| c.height = (!none).then_some(h));
        }
        ui.separator();
        for (flag, label, tip) in [
            (Flag::Bold, RichText::new("B").strong(), crate::tl!("Bold")),
            (Flag::Italic, RichText::new("I").italics(), crate::tl!("Italic")),
            (Flag::Underline, RichText::new("U").underline(), crate::tl!("Underline")),
            (Flag::Overline, RichText::new("O").strikethrough(), crate::tl!("Overline")),
        ] {
            if ui.selectable_label(flag_of(&cur, flag), label).on_hover_text(tip).clicked() {
                toggle(st, flag);
                refocus = true;
            }
        }
        // Colour
        let swatch = cur.color.map_or(ui.visuals().text_color(), color32);
        ui.menu_button(RichText::new("A").color(swatch).strong(), |ui| {
            if ui.button(crate::tl!("ByLayer")).clicked() {
                change(st, |c| c.color = None);
                refocus = true;
                ui.close();
            }
            ui.horizontal(|ui| {
                for v in SWATCHES {
                    let (r, resp) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::click());
                    ui.painter().rect_filled(r, 2.0, color32(MTextColor::Aci(v)));
                    if resp.clicked() {
                        change(st, |c| c.color = Some(MTextColor::Aci(v)));
                        refocus = true;
                        ui.close();
                    }
                }
            });
            let mut rgb = cur.color.map_or([255, 255, 255], |c| {
                let k = color32(c);
                [k.r(), k.g(), k.b()]
            });
            if ui.color_edit_button_srgb(&mut rgb).changed() {
                let v = (u32::from(rgb[0]) << 16) | (u32::from(rgb[1]) << 8) | u32::from(rgb[2]);
                change(st, |c| c.color = Some(MTextColor::Rgb(v)));
            }
        })
        .response
        .accessible_name(crate::tl!("Text color"))
        .on_hover_text(crate::tl!("Text color"));
        ui.separator();
        // Paragraph alignment
        let para = st.fmt.para(st.fmt.paragraph_of(range.start));
        for (al, tip) in [
            (ParaAlign::Left, crate::tl!("Left")),
            (ParaAlign::Center, crate::tl!("Center")),
            (ParaAlign::Right, crate::tl!("Right")),
            (ParaAlign::Justify, crate::tl!("Justify")),
        ] {
            let on = para.align == al;
            if formatting_button(ui, FormattingIcon::Align(al), tip, on) {
                st.fmt.edit_paras(range.clone(), |p| p.align = if on { ParaAlign::Default } else { al });
                refocus = true;
            }
        }
        ui.separator();
        // Lists and special characters
        if formatting_button(ui, FormattingIcon::Bullets, crate::tl!("Bulleted list"), false) {
            st.fmt.make_list(range.clone(), ListStyle::Bullet, 3.0 * base_h);
            refocus = true;
        }
        if formatting_button(ui, FormattingIcon::Numbers, crate::tl!("Numbered list"), false) {
            st.fmt.make_list(range.clone(), ListStyle::Number, 3.0 * base_h);
            refocus = true;
        }
        if formatting_button(ui, FormattingIcon::Tab, crate::tl!("Insert tab"), false) {
            insert(st, "\t");
            refocus = true;
        }
        for (glyph, tip, code) in [("°", crate::tl!("Degree"), "°"), ("±", crate::tl!("Plus/minus"), "±")] {
            if ui.button(glyph).on_hover_text(tip).clicked() {
                insert(st, code);
                refocus = true;
            }
        }
        if diameter_button(ui) {
            insert(st, "⌀");
            refocus = true;
        }
    });
    if refocus {
        ui.ctx().memory_mut(|m| m.request_focus(edit_id()));
    }
}

/// Formatting marks use geometry so the toolbar works with the bundled font stack on web too.
enum FormattingIcon {
    Align(ParaAlign),
    Bullets,
    Numbers,
    Tab,
}

/// Glyph-only MTEXT toolbar button: paints `icon`, exposes `label` as its accessible name and tooltip, and returns whether it was clicked.
fn formatting_button(ui: &mut egui::Ui, icon: FormattingIcon, label: &str, selected: bool) -> bool {
    let response = ui
        .add(egui::Button::new(" ").selected(selected).min_size(vec2(22.0, ui.spacing().interact_size.y)))
        .accessible_name(label)
        .on_hover_text(label);
    let painter = ui.painter();
    let c = response.rect.center();
    let color = if response.enabled() { ui.visuals().text_color() } else { ui.visuals().weak_text_color() };
    let stroke = Stroke::new(1.2, color);
    match icon {
        FormattingIcon::Align(align) => {
            for row in 0..3 {
                let width = if row == 1 && align != ParaAlign::Justify { 8.0 } else { 14.0 };
                let x = match align {
                    ParaAlign::Center => -width / 2.0,
                    ParaAlign::Right => 7.0 - width,
                    _ => -7.0,
                };
                let y = (row as f32 - 1.0) * 4.0;
                painter.line_segment([c + vec2(x, y), c + vec2(x + width, y)], stroke);
            }
        }
        FormattingIcon::Bullets | FormattingIcon::Numbers => {
            for row in 0..3 {
                let y = (row as f32 - 1.0) * 5.0;
                if matches!(icon, FormattingIcon::Bullets) {
                    painter.circle_filled(c + vec2(-6.0, y), 1.2, color);
                } else {
                    painter.text(c + vec2(-6.0, y), Align2::CENTER_CENTER, (row + 1).to_string(), FontId::proportional(7.0), color);
                }
                painter.line_segment([c + vec2(-2.0, y), c + vec2(7.0, y)], stroke);
            }
        }
        FormattingIcon::Tab => {
            for [a, b] in [
                [vec2(-7.0, 0.0), vec2(4.0, 0.0)],
                [vec2(0.0, -4.0), vec2(4.0, 0.0)],
                [vec2(0.0, 4.0), vec2(4.0, 0.0)],
                [vec2(7.0, -5.0), vec2(7.0, 5.0)],
            ] {
                painter.line_segment([c + a, c + b], stroke);
            }
        }
    }
    response.clicked()
}

/// The MTEXT toolbar's height field. It has no visible caption, so the AccessKit label carries
/// the meaning of its hover tooltip; a tooltip alone leaves an unnamed spin button.
fn height_field(ui: &mut egui::Ui, height: &mut f64, base_h: f64) -> bool {
    ui.add(egui::DragValue::new(height).speed(base_h * 0.02).range(base_h * 0.05..=base_h * 50.0).max_decimals(4))
        .on_hover_text(crate::tl!("Text height"))
        .accessible_name(crate::tl!("Text height"))
        .changed()
}

/// The MTEXT Diameter button. U+2300 is absent from every bundled face (including the
/// monochrome and emoji fallbacks) and the web build has no system fonts, so the sign is painted
/// rather than shaped from text. The semantic button name keeps the glyph-only control
/// discoverable to accessibility tools.
fn diameter_button(ui: &mut egui::Ui) -> bool {
    let min_size = vec2(22.0, ui.spacing().interact_size.y);
    let resp = ui.add(egui::Button::new(" ").min_size(min_size)).on_hover_text(crate::tl!("Diameter"));
    let color = if resp.enabled() { ui.visuals().text_color() } else { ui.visuals().weak_text_color() };
    let stroke = Stroke::new(1.4, color);
    let center = resp.rect.center();
    let radius = resp.rect.height() * 0.3;
    let diagonal = radius * std::f32::consts::FRAC_1_SQRT_2;
    let painter = ui.painter();
    painter.circle_stroke(center, radius, stroke);
    painter.line_segment([center + vec2(-diagonal, diagonal), center + vec2(diagonal, -diagonal)], stroke);
    // Name the node directly as well as through `WidgetInfo`: on a clicked frame `widget_info`
    // emits an output event and does not update the AccessKit node, which would leave the
    // glyph-only button unnamed for that frame.
    let resp = resp.accessible_name(crate::tl!("Diameter"));
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, resp.enabled(), crate::tl!("Diameter")));
    resp.clicked()
}

/// Insert `s` at the caret (over the selection).
fn insert(st: &mut State, s: &str) {
    let (a, b) = (st.sel.0.min(st.sel.1), st.sel.0.max(st.sel.1));
    let chars: Vec<char> = st.fmt.text().chars().collect();
    let new: String = chars.iter().take(a).chain(s.chars().collect::<Vec<_>>().iter()).chain(chars.iter().skip(b)).collect();
    if st.fmt.set_text(&new, &st.typing.clone()) {
        let at = a + s.chars().count();
        st.sel = (at, at);
        st.typing_at = at;
        st.caret = Some(at);
    }
}

/// The ruler: `px` points per text height (`base_h` drawing units); paragraph indents and tab
/// stops are in drawing units, as `\p` codes are.
fn ruler(ui: &mut egui::Ui, st: &mut State, px: f32, width: f32, base_h: f64) {
    let t = Tokens::get();
    let range = st.sel.0.min(st.sel.1)..st.sel.0.max(st.sel.1);
    let p = st.fmt.para(st.fmt.paragraph_of(range.start));
    let (rect, bg) = ui.allocate_exact_size(vec2(width, 20.0), Sense::click());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, t.control);
    let tick = |u: f64| rect.left() + (u as f32) * px;
    let x_of = |v: f64| tick(v / base_h);
    let units = (f64::from(width) / f64::from(px)).floor() as i32;
    for u in 0..=units.clamp(0, 400) {
        let x = tick(f64::from(u));
        let major = u % 5 == 0;
        painter.line_segment([pos2(x, rect.bottom() - if major { 7.0 } else { 3.0 }), pos2(x, rect.bottom())], Stroke::new(1.0, t.text_faint));
        if major && u > 0 {
            painter.text(pos2(x + 2.0, rect.top() + 1.0), Align2::LEFT_TOP, u.to_string(), FontId::proportional(8.0), t.text_faint);
        }
    }
    let to_units = |x: f32| ((f64::from(x - rect.left()) / f64::from(px) / SNAP).round() * SNAP).clamp(0.0, 400.0) * base_h;
    // Tab stops: an L at the stop; a right-click removes one.
    for (pos, _kind) in &p.tabs {
        let x = x_of(*pos);
        painter.add(Shape::line(
            vec![pos2(x, rect.bottom() - 9.0), pos2(x, rect.bottom() - 2.0), pos2(x + 4.0, rect.bottom() - 2.0)],
            Stroke::new(1.5, t.accent),
        ));
    }
    let hover = bg.hover_pos();
    // Indent markers: the first line's above, the left indent's below.
    let first_abs = p.left + p.first;
    let mut drag = None;
    for (k, (u, up)) in [(first_abs, false), (p.left, true)].into_iter().enumerate() {
        let x = x_of(u);
        let y = if up { rect.bottom() - 1.0 } else { rect.top() + 1.0 };
        let dir = if up { -1.0 } else { 1.0 };
        let hit = Rect::from_center_size(pos2(x, y + dir * 4.0), vec2(10.0, 10.0));
        let r = ui.interact(hit, ui.scope_id().with(("mtext_indent", k)), Sense::drag());
        let col = if r.hovered() || r.dragged() { t.accent } else { t.icon };
        painter.add(Shape::convex_polygon(vec![pos2(x - 4.0, y), pos2(x + 4.0, y), pos2(x, y + dir * 8.0)], col, Stroke::NONE));
        if r.dragged()
            && let Some(m) = r.interact_pointer_pos()
        {
            drag = Some((k, to_units(m.x)));
        }
    }
    if let Some((k, u)) = drag {
        if k == 0 {
            st.fmt.set_indents(range.clone(), u - p.left, p.left);
        } else {
            st.fmt.set_indents(range.clone(), p.first, u);
        }
    } else if bg.clicked()
        && let Some(m) = hover
    {
        st.fmt.add_tab(range.clone(), to_units(m.x), TabKind::Left);
    } else if bg.secondary_clicked()
        && let Some(m) = hover
    {
        st.fmt.remove_tab(range, to_units(m.x), 0.6 * base_h);
    }
    bg.on_hover_text(crate::tl!("Click the ruler to add a tab stop, right-click to remove one"));
}

/// MTEXT editor area with the formatted preview; restores a pending caret position before laying text out with `base_h`, `px`, `width` and the theme tokens.
/// The text box; returns what its shortcut menu (right-click) asked for. `single`: single-line
/// text, one row, Enter finishes.
fn text_box(ui: &mut egui::Ui, st: &mut State, size: (f64, f32, f32, bool), t: &Tokens, settings: &mut Settings) -> Option<MenuAction> {
    let (base_h, px, width, single) = size;
    let id = edit_id();
    // A selection holds only in a focused field (an unfocused one keeps just its caret), so it
    // waits for the focus; a caret is set at once.
    let focused = ui.memory(|m| m.has_focus(id));
    let select = if focused { st.select.take() } else { None };
    let range = match (st.caret.take(), select) {
        (_, Some((a, b))) => Some(CCursorRange::two(CCursor::new(a), CCursor::new(b))),
        (Some(at), None) => Some(CCursorRange::one(CCursor::new(at))),
        (None, None) => None,
    };
    if let Some(r) = range {
        let mut s = egui::TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
        s.cursor.set_char_range(Some(r));
        s.store(ui.ctx(), id);
    }
    let fmt = st.fmt.clone();
    let default_color = t.text;
    let mut layouter = move |ui: &egui::Ui, text: &dyn egui::TextBuffer, wrap: f32| -> Arc<egui::Galley> {
        let mut job = LayoutJob::default();
        job.wrap.max_width = wrap;
        let s = text.as_str();
        let mut run = String::new();
        let mut cur: Option<CharFmt> = None;
        let flush = |job: &mut LayoutJob, run: &mut String, f: &CharFmt| {
            if run.is_empty() {
                return;
            }
            let size = f.height.map_or(px, |h| (px * (h / base_h) as f32).clamp(6.0, 120.0));
            let color = f.color.map_or(default_color, color32);
            job.append(
                run,
                0.0,
                TextFormat {
                    font_id: FontId::proportional(size),
                    color,
                    italics: f.italic,
                    underline: if f.underline { Stroke::new(1.0, color) } else { Stroke::NONE },
                    // The editor has one weight of each font: bold is shown wider.
                    extra_letter_spacing: if f.bold { size * 0.06 } else { 0.0 },
                    ..TextFormat::default()
                },
            );
            run.clear();
        };
        for (i, c) in s.chars().enumerate() {
            let f = fmt.fmt_at(i);
            if cur.as_ref() != Some(&f) {
                if let Some(p) = &cur {
                    flush(&mut job, &mut run, p);
                }
                cur = Some(f);
            }
            run.push(c);
        }
        if let Some(p) = &cur {
            flush(&mut job, &mut run, p);
        }
        ui.fonts_mut(|f| f.layout_job(job))
    };
    let mut buf = st.fmt.text().to_string();
    let edit = if single { egui::TextEdit::singleline(&mut buf) } else { egui::TextEdit::multiline(&mut buf).desired_rows(5) };
    let out = edit
        .id(id)
        .desired_width(width)
        .margin(egui::Margin::symmetric(4, 4))
        .lock_focus(true)
        .char_limit(draftcraft_engine::mtext_edit::MAX_CHARS)
        .layouter(&mut layouter)
        .show(ui);
    out.response.response.clone().accessible_name(crate::tl!("Text"));
    // It takes the keyboard when it opens, and again for a selection waiting for it.
    if (!st.focused || st.select.is_some()) && !out.response.has_focus() {
        out.response.request_focus();
    }
    st.focused |= out.response.has_focus();
    st.field_h = out.response.response.rect.height();
    let mut action = None;
    out.response.response.context_menu(|ui| {
        let mut item = |ui: &mut egui::Ui, label: &str, a: MenuAction| {
            if ui.button(crate::i18n::t(label)).clicked() {
                action = Some(a);
                ui.close();
            }
        };
        item(ui, "Select All", MenuAction::SelectAll);
        ui.separator();
        item(ui, "Insert Field...", MenuAction::Field);
        ui.menu_button(crate::tl!("Symbol"), |ui| {
            for (label, sym) in [("Degree", "°"), ("Plus/minus", "±"), ("Diameter", "⌀"), ("Not equal", "≠"), ("Almost equal", "≈")] {
                item(ui, label, MenuAction::Insert(sym));
            }
        });
        ui.separator();
        ui.menu_button(crate::tl!("Change Case"), |ui| {
            item(ui, "UPPERCASE", MenuAction::Upper);
            item(ui, "lowercase", MenuAction::Lower);
        });
        if !single {
            item(ui, "Remove Formatting", MenuAction::RemoveFormatting);
            ui.separator();
            ui.menu_button(crate::tl!("Editor Settings"), |ui| {
                ui.checkbox(&mut settings.toolbar, crate::tl!("Show Toolbar"));
                ui.checkbox(&mut settings.ruler, crate::tl!("Show Ruler"));
                ui.checkbox(&mut settings.opaque, crate::tl!("Show Background"));
            });
        } else {
            ui.separator();
            ui.menu_button(crate::tl!("Editor Settings"), |ui| {
                ui.checkbox(&mut settings.opaque, crate::tl!("Show Background"));
            });
        }
    });
    if out.response.changed() {
        let typing = st.typing.clone();
        st.fmt.set_text(&buf, &typing);
    }
    if let Some(r) = out.cursor_range {
        let (a, b) = (r.primary.index.0, r.secondary.index.0);
        st.sel = (a, b);
        if a == b {
            if out.response.changed() {
                st.typing_at = a;
            } else if a != st.typing_at {
                // The caret moved: typing continues the formatting of the character before it.
                st.typing = st.fmt.fmt_at(a.saturating_sub(1));
                st.typing_at = a;
            }
        }
    }
    action
}

/// Apply a shortcut menu choice to the editor's selection (all the text when nothing is selected
/// for the case and formatting changes).
fn menu_action(st: &mut State, a: MenuAction) {
    let (x, y) = (st.sel.0.min(st.sel.1), st.sel.0.max(st.sel.1));
    let range = if x == y { 0..st.fmt.len() } else { x..y };
    match a {
        MenuAction::SelectAll => st.select = Some((0, st.fmt.len())),
        MenuAction::Upper | MenuAction::Lower => {
            let text: String = st
                .fmt
                .text()
                .chars()
                .enumerate()
                .map(|(i, c)| {
                    // Characters whose case change is not one character (ß → SS) stay as they are.
                    let changed: Vec<char> = if a == MenuAction::Upper { c.to_uppercase().collect() } else { c.to_lowercase().collect() };
                    match (range.contains(&i), changed.first().copied(), changed.get(1)) {
                        (true, Some(one), None) => one,
                        _ => c,
                    }
                })
                .collect();
            let typing = st.typing.clone();
            st.fmt.set_text(&text, &typing);
            st.select = Some((range.start, range.end));
        }
        MenuAction::RemoveFormatting => {
            st.fmt.edit(range.clone(), |c| *c = CharFmt::default());
            st.select = Some((range.start, range.end));
        }
        MenuAction::Insert(sym) => insert(st, sym),
        // Opened by the caller.
        MenuAction::Field => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use draftcraft_engine::Session;
    use egui::accesskit::Role;
    use egui_kittest::Harness;
    use egui_kittest::kittest::{NodeT, Queryable};

    use crate::Services;

    /// Clicking Diameter inserts U+2300 into both the formatted text and `to_contents()`, selects it, and leaves no unnamed widget.
    #[test]
    fn diameter_insertion_keeps_real_text_and_renders_without_optional_fonts() {
        let state = State {
            key: String::new(),
            drawing: None,
            fmt: Formatted::default(),
            typing: CharFmt::default(),
            typing_at: 0,
            top: 70.0,
            sel: (0, 0),
            caret: None,
            offset: egui::Vec2::ZERO,
            focused: false,
            select: None,
            field_h: 0.0,
            pressed_outside: false,
        };
        let mut harness = Harness::builder().with_size(vec2(1100.0, 300.0)).with_context_setup(install_diameter_glyph).build_ui_state(
            |ui, state| {
                toolbar(ui, state, 2.5);
                text_box(ui, state, (2.5, 20.0, 1000.0, false), &Tokens::get(), &mut Settings::default());
            },
            state,
        );
        harness.run();
        harness.get_by_role_and_label(Role::Button, "Diameter").click();
        harness.run();
        assert_eq!(harness.state().fmt.text(), "⌀");
        assert_eq!(harness.state().fmt.to_contents(), "⌀");
        assert_eq!(harness.state().sel, (1, 1));
        assert!(harness.unnamed_widgets().is_empty());
    }

    /// The ten toolbar controls listed in the test are found by semantic name under the harness's default bundled fonts, and no toolbar widget is unnamed.
    #[test]
    fn the_whole_toolbar_uses_bundled_glyphs_and_names_its_controls() {
        let mut state = State {
            key: String::new(),
            drawing: None,
            fmt: Formatted::default(),
            typing: CharFmt::default(),
            typing_at: 0,
            top: 70.0,
            sel: (0, 0),
            caret: None,
            offset: egui::Vec2::ZERO,
            focused: false,
            select: None,
            field_h: 0.0,
            pressed_outside: false,
        };
        let mut harness = Harness::builder().with_size(vec2(1100.0, 120.0)).build_ui(move |ui| toolbar(ui, &mut state, 2.5));
        harness.run();
        for name in ["Left", "Center", "Right", "Justify", "Bulleted list", "Numbered list", "Insert tab", "Diameter", "Text color", "Font"] {
            assert!(harness.query_by_label(name).is_some(), "missing semantic control {name}");
        }
        assert!(harness.unnamed_widgets().is_empty(), "unnamed controls: {:?}", harness.unnamed_widgets());
    }

    /// Strict bundled-font and accessibility regression for the glyph-only Diameter button: the
    /// test context uses egui's bundled faces only (no `theme::install_fonts` system prepend),
    /// and the harness panics on a missing glyph by default. The sign must be painted, not
    /// shaped from U+2300.
    #[test]
    fn diameter_button_is_painted_and_named_under_bundled_fonts() {
        let ctx = egui::Context::default();
        ctx.set_missing_glyph_policy(egui::MissingGlyphPolicy::Panic);
        let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(120.0, 60.0))), ..Default::default() };
        let mut out = ctx.run_ui(raw, |ui| {
            diameter_button(ui);
        });
        out.textures_delta.clear();
        let mut text = String::new();
        let (mut circle, mut slash) = (false, false);
        for shape in &out.shapes {
            match &shape.shape {
                Shape::Circle(_) => circle = true,
                Shape::LineSegment { .. } => slash = true,
                Shape::Text(t) => text.push_str(&t.galley.job.text),
                _ => {}
            }
        }
        assert!(circle, "the diameter sign's circle is painted");
        assert!(slash, "the diameter sign's slash is painted");
        assert!(!text.contains('\u{2300}'), "U+2300 must not be shaped from a font: {text:?}");

        let mut harness = Harness::builder().with_size(vec2(240.0, 80.0)).build_ui(|ui| {
            diameter_button(ui);
        });
        harness.run();
        let button = harness.get_by_label("Diameter");
        assert_eq!(button.accesskit_node().role(), Role::Button);
        assert!(harness.unnamed_widgets().is_empty(), "unnamed controls: {:?}", harness.unnamed_widgets());
    }

    /// The height DragValue has no visible caption, so its AccessKit label must be set explicitly.
    /// Bundled fonts only: no system face can mask a missing glyph in the harness.
    #[test]
    fn height_field_is_named_for_accessibility_under_bundled_fonts() {
        let mut harness = Harness::builder().with_size(vec2(360.0, 80.0)).build_ui(|ui| {
            let mut height = 2.5;
            height_field(ui, &mut height, 2.5);
        });
        harness.run();
        let field = harness.get_by_role_and_label(Role::SpinButton, "Text height");
        assert_eq!(field.accesskit_node().label().as_deref(), Some("Text height"));
        assert!(harness.unnamed_widgets().is_empty(), "unnamed controls: {:?}", harness.unnamed_widgets());
    }

    #[test]
    fn editor_opens_only_for_mtext_text_entry_and_finishes_with_formatted_contents() {
        let ctx = egui::Context::default();
        let mut app = CadApp::new(Session::new(), Services::default());
        let frame = |app: &mut CadApp| {
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1200.0, 800.0))), ..Default::default() };
            for _ in 0..2 {
                let mut out = ctx.run_ui(input.clone(), |ui| show(app, ui.ctx()));
                out.textures_delta.clear();
            }
        };
        frame(&mut app);
        assert!(ctx.data_mut(|d| d.get_temp::<State>(state_id())).is_none());
        app.start("mtext");
        assert!(app.session.editing_mtext().is_none(), "no box yet");
        app.session.input(draftcraft_engine::Input::Point(draftcraft_geom::Vec2::new(1.0, 1.0))).unwrap();
        app.session.input(draftcraft_engine::Input::Point(draftcraft_geom::Vec2::new(6.0, 0.0))).unwrap();
        let m = app.session.editing_mtext().expect("box known");
        assert!((m.width - 5.0).abs() < 1e-9, "{}", m.width);
        frame(&mut app);
        let mut st = ctx.data_mut(|d| d.get_temp::<State>(state_id())).expect("editor open");
        st.fmt.set_text("hello", &CharFmt::default());
        st.fmt.toggle(0..5, Flag::Bold);
        let contents = st.fmt.to_contents();
        app.session.input(draftcraft_engine::Input::Text(contents.clone())).unwrap();
        app.session.input(draftcraft_engine::Input::Enter).unwrap();
        let d = app.session.doc().unwrap();
        let found = d.model.iter().any(|e| matches!(&e.kind, draftcraft_engine::doc::EntityKind::MText(m) if m.contents == contents));
        assert!(found, "{contents}");
    }

    fn frame(app: &mut CadApp, ctx: &egui::Context) {
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| show(app, ui.ctx()));
        out.textures_delta.clear();
    }

    /// TEXTEDIT on the text at the origin: the key of the object its box edits.
    fn edit_text_at_origin(app: &mut CadApp) -> String {
        app.start("textedit");
        app.session.input(draftcraft_engine::Input::Point(draftcraft_geom::Vec2::new(0.5, 0.5))).unwrap();
        app.session.text_editor().expect("a one-line editor").key
    }

    /// A draft typed for one drawing's object is never shown or kept for an object of another
    /// drawing with the same handle. (After storytold/cadcraft#3345, MIT OR Apache-2.0.)
    #[test]
    fn a_draft_stays_with_its_drawing() {
        let mut app = CadApp::new(Session::new(), Services::default());
        let ctx = egui::Context::default();
        app.run("text", serde_json::json!({ "at": [0, 0], "text": "FIRST", "height": 2.5 })).unwrap();
        let first = edit_text_at_origin(&mut app);
        frame(&mut app, &ctx);
        // Something typed into the first drawing's box.
        ctx.data_mut(|d| {
            let mut st = d.get_temp::<State>(state_id()).unwrap();
            st.fmt.set_text("DRAFT", &CharFmt::default());
            d.insert_temp(state_id(), st);
        });
        // Another drawing, with an object of the same handle, edited before any frame without a box.
        app.session.cancel();
        app.session.execute("new", &serde_json::json!({})).unwrap();
        app.run("text", serde_json::json!({ "at": [0, 0], "text": "SECOND", "height": 2.5 })).unwrap();
        assert_eq!(edit_text_at_origin(&mut app), first, "the same handle in both drawings");
        frame(&mut app, &ctx);
        let st = ctx.data_mut(|d| d.get_temp::<State>(state_id())).unwrap();
        assert_eq!(st.fmt.text(), "SECOND", "the box shows the second drawing's text, not the draft");
    }

    /// What OK sends back: unchanged or emptied text keeps the object as it is, an emptied
    /// dimension gets its measured value back, one line goes back as plain text.
    #[test]
    fn ok_answers_with_the_new_text_or_keeps_the_old() {
        let editor = |kind: EditorKind, contents: &str| TextEditor {
            mtext: draftcraft_engine::doc::MText {
                insert: draftcraft_geom::Vec3::new(0.0, 0.0, 0.0),
                height: 2.5,
                width: 0.0,
                attach: 5,
                rotation: 0.0,
                style: "Standard".into(),
                contents: contents.into(),
                line_spacing: 1.0,
                line_spacing_exact: false,
                columns: None,
                background: None,
            },
            kind,
            key: "2A".into(),
            extents: None,
        };
        let typed = |s: &str| {
            let mut f = Formatted::default();
            f.set_text(s, &CharFmt::default());
            f
        };
        let dim = || EditorKind::Dimension { measured: "100.0000".into() };
        assert_eq!(answer(&editor(EditorKind::Line, "HELLO"), &typed("HELLO")), None, "unchanged");
        assert_eq!(answer(&editor(EditorKind::Line, "HELLO"), &typed("")), None, "an emptied text keeps its value");
        assert_eq!(answer(&editor(EditorKind::Line, "HELLO"), &typed("BYE")), Some("BYE".into()));
        assert_eq!(answer(&editor(EditorKind::Line, "A"), &typed("A\nB")), Some("A B".into()), "one line");
        assert_eq!(answer(&editor(dim(), "<>"), &typed("")), None, "it already shows its value");
        assert_eq!(answer(&editor(dim(), "<> TYP"), &typed("")), Some("<>".into()), "an emptied dimension shows its value");
        assert_eq!(answer(&editor(dim(), "<>"), &typed("<>")), None);
        assert_eq!(answer(&editor(dim(), "<>"), &typed("<> TYP")), Some("<> TYP".into()));
        assert_eq!(answer(&editor(EditorKind::MText, "hi"), &typed("hi")), None);
        assert_eq!(answer(&editor(EditorKind::NewMText, ""), &typed("")), None, "no empty MTEXT");
        assert_eq!(answer(&editor(EditorKind::NewMText, ""), &typed("hi")), Some("hi".into()));
    }
}
