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

use draftcraft_engine::doc::{MTextBackground, MTextColumnType, MTextColumns};
use draftcraft_engine::mtext_edit::{CharFmt, Flag, Formatted, ListStyle, MTextColor, ParaAlign, TabKind};
use draftcraft_engine::{EditorKind, Input, TextEditor, TextProps};
use draftcraft_fonts::LINE_SPACING_RANGE;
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
    /// The text as an object (justification, line spacing, columns, mask, style, height,
    /// annotative), as the Text Editor tab and dialogs set it; given to the command with the text
    /// when `props_changed`.
    props: TextProps,
    props_changed: bool,
    /// The text is (or will be) annotative, as the Annotative button shows.
    annotative: bool,
    /// The dialog open over the editor.
    dialog: Option<Dialog>,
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

/// A run's screen colour: `default` (the theme's text) when it has no inline colour or is ByLayer
/// (`\C256;`) or ByBlock (`\C0;`), which the editor can't resolve. (After storytold/cadcraft@a4e71569
/// by jayzed80, MIT OR Apache-2.0.)
fn run_color32(c: Option<MTextColor>, default: Color32) -> Color32 {
    match c {
        None | Some(MTextColor::Aci(0 | 256)) => default,
        Some(c) => color32(c),
    }
}

/// The RGB picker's start value: the colour the run's swatch shows. (After
/// storytold/cadcraft@54ef9e0d by jayzed80, MIT OR Apache-2.0.)
fn picker_rgb(c: Option<MTextColor>, default: Color32) -> [u8; 3] {
    let k = run_color32(c, default);
    [k.r(), k.g(), k.b()]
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
    "distribute",
    "bullets",
    "numbers",
    "letters.lower",
    "letters.upper",
    "list.off",
    "lists",
    "degree",
    "plusminus",
    "diameter",
    "tab",
    "field",
    "ok",
    "cancel",
    "annotative",
    "mask",
    "style",
    "height",
    "font",
    "color",
    "justification",
    "attach.tl",
    "attach.tc",
    "attach.tr",
    "attach.ml",
    "attach.mc",
    "attach.mr",
    "attach.bl",
    "attach.bc",
    "attach.br",
    "linespacing",
    "spacing.1",
    "spacing.1.5",
    "spacing.2",
    "spacing.2.5",
    "spacing.clear",
    "paragraph",
    "columns",
    "columns.none",
    "columns.dynamic",
    "columns.static",
    "columns.break",
    "columns.settings",
    "symbol",
    "symbol.almostequal",
    "symbol.angle",
    "symbol.boundary",
    "symbol.centerline",
    "symbol.delta",
    "symbol.phase",
    "symbol.flowline",
    "symbol.identity",
    "symbol.initiallength",
    "symbol.monument",
    "symbol.notequal",
    "symbol.ohm",
    "symbol.omega",
    "symbol.propertyline",
    "symbol.subscript2",
    "symbol.squared",
    "symbol.cubed",
    "symbol.nbsp",
    "symbol.other",
];

/// The Symbol list's symbols: the character, or for the symbols of the drafting fonts' private
/// use area and the non-breaking space, the code AutoCAD writes (`\U+E100`, `\~`).
fn symbol(action: &str) -> Option<&'static str> {
    Some(match action {
        "degree" => "°",
        "plusminus" => "±",
        "diameter" => "⌀",
        "symbol.almostequal" => "\u{2248}",
        "symbol.angle" => "\u{2220}",
        "symbol.boundary" => "\\U+E100",
        "symbol.centerline" => "\u{2104}",
        "symbol.delta" => "\u{0394}",
        "symbol.phase" => "\u{0278}",
        "symbol.flowline" => "\\U+E101",
        "symbol.identity" => "\u{2261}",
        "symbol.initiallength" => "\\U+E200",
        "symbol.monument" => "\\U+E102",
        "symbol.notequal" => "\u{2260}",
        "symbol.ohm" => "\u{2126}",
        "symbol.omega" => "\u{03A9}",
        "symbol.propertyline" => "\\U+214A",
        "symbol.subscript2" => "\u{2082}",
        "symbol.squared" => "\u{00B2}",
        "symbol.cubed" => "\u{00B3}",
        "symbol.nbsp" => "\\~",
        _ => return None,
    })
}

/// What the open editor shows, for the Text Editor tab's lists and lit buttons
/// ([`crate::ribbon::context::State::text_view`]), written every frame the editor is open.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct View {
    pub style: String,
    /// The height shown: the selection's or the next typed text's, else the text's.
    pub height: f64,
    pub font: String,
    pub color: Option<MTextColor>,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub overline: bool,
    pub align: Option<ParaAlign>,
    pub annotative: bool,
    pub mask: bool,
    pub attach: u8,
    /// The drawing is metric (`MEASUREMENT` 1): the height presets are millimetres.
    pub metric: bool,
}

/// Whether the Text Editor tab's button for `cmd` shows lit.
pub(crate) fn lit(app: &CadApp, cmd: &str) -> bool {
    let Some(v) = &app.ribbon_context.text_view else { return false };
    match cmd.strip_prefix("ui.mtext.").unwrap_or(cmd) {
        "bold" => v.bold,
        "italic" => v.italic,
        "underline" => v.underline,
        "overline" => v.overline,
        "left" => v.align == Some(ParaAlign::Left),
        "center" => v.align == Some(ParaAlign::Center),
        "right" => v.align == Some(ParaAlign::Right),
        "justify" => v.align == Some(ParaAlign::Justify),
        "distribute" => v.align == Some(ParaAlign::Distributed),
        "annotative" => v.annotative,
        "mask" => v.mask,
        _ => false,
    }
}

/// Text heights the Style panel's height list offers: millimetres in a metric drawing, inches
/// otherwise.
const METRIC_HEIGHTS: [f64; 8] = [1.8, 2.0, 2.5, 3.5, 5.0, 7.0, 10.0, 14.0];
const INCH_HEIGHTS: [f64; 8] = [0.0625, 0.09375, 0.1, 0.125, 0.1875, 0.25, 0.375, 0.5];

/// The fonts the font lists offer: the shape fonts DraftCraft draws (its own stroke font stands
/// in for `txt`, `simplex` and `romans`; others from the user's SHX folders), then the families
/// of the installed and built-in fonts. The installed families are read once, on a thread of
/// their own; until then the common families are listed.
pub(crate) fn font_list() -> Arc<Vec<String>> {
    use std::sync::{Mutex, OnceLock};
    static LIST: OnceLock<Mutex<Option<Arc<Vec<String>>>>> = OnceLock::new();
    let cell = LIST.get_or_init(|| {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = std::thread::Builder::new().name("font-families".into()).spawn(|| {
                let families = draftcraft_engine::fonts::ttf::families();
                if let Some(cell) = LIST.get() {
                    let mut g = cell.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                    *g = Some(Arc::new(fonts_with(&families)));
                }
            });
            Mutex::new(None)
        }
        #[cfg(target_arch = "wasm32")]
        Mutex::new(Some(Arc::new(fonts_with(&draftcraft_engine::fonts::ttf::families()))))
    });
    let g = cell.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    g.clone().unwrap_or_else(|| Arc::new(fonts_with(&FAMILIES.map(String::from))))
}

/// The font list: the shape fonts, then `families`.
fn fonts_with(families: &[String]) -> Vec<String> {
    let mut shapes: Vec<String> = ["txt", "simplex", "romans"].into_iter().map(String::from).collect();
    shapes.extend(draftcraft_engine::fonts::shx::installed());
    let mut shapes: Vec<String> = shapes.into_iter().map(|s| format!("{}.shx", s.to_lowercase())).collect();
    shapes.sort();
    shapes.dedup();
    shapes.into_iter().chain(families.iter().cloned()).take(5000).collect()
}

/// One row of the Text Editor tab's Style or Formatting lists in `r`: what the editor shows, and
/// on a pick the command with its parameters (`ui.mtext.style`, `height`, `font` or `color`).
pub(crate) fn ribbon_list(
    app: &CadApp,
    ui: &mut egui::Ui,
    r: Rect,
    col: crate::ribbon::TextCol,
    row: usize,
    id: egui::Id,
) -> Option<(&'static str, serde_json::Value)> {
    use crate::ribbon::TextCol;
    use serde_json::json;
    let t = Tokens::get();
    let v = app.ribbon_context.text_view.clone().unwrap_or_default();
    let (tip, shown) = match (col, row) {
        (TextCol::Style, 0) => ("Text Style", v.style.clone()),
        (TextCol::Style, _) => ("Text Height", trim_num(v.height)),
        (TextCol::Font, 0) => ("Font", v.font.clone()),
        (TextCol::Font, _) => ("Text color", color_name(v.color)),
    };
    let resp = ui.interact(r, id, Sense::click());
    let p = ui.painter();
    p.rect_filled(r, 2.0, t.chrome_dark);
    p.rect_stroke(r, 2.0, Stroke::new(1.0, if resp.hovered() { t.accent } else { t.border }), egui::StrokeKind::Inside);
    let mut x = r.left() + 5.0;
    if (col, row) == (TextCol::Font, 1) {
        let sw = Rect::from_min_size(pos2(x, r.center().y - 6.0), vec2(14.0, 12.0));
        p.rect_filled(sw, 1.0, run_color32(v.color, t.text));
        p.rect_stroke(sw, 1.0, Stroke::new(1.0, t.border), egui::StrokeKind::Inside);
        x = sw.right() + 6.0;
    }
    p.with_clip_rect(r.shrink(2.0)).text(pos2(x, r.center().y), Align2::LEFT_CENTER, shown, FontId::proportional(12.0), t.text);
    p.add(Shape::convex_polygon(
        vec![pos2(r.right() - 12.0, r.center().y - 1.5), pos2(r.right() - 6.0, r.center().y - 1.5), pos2(r.right() - 9.0, r.center().y + 2.0)],
        t.text,
        Stroke::NONE,
    ));
    crate::icons::describe_control(ui, &resp, tip, None, false);
    let resp = resp.on_hover_text(crate::i18n::t(tip));
    let mut picked = None;
    egui::Popup::menu(&resp).width(r.width()).show(|ui| {
        egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| match (col, row) {
            (TextCol::Style, 0) => {
                let styles: Vec<String> = app.session.doc().map(|d| d.text_styles.iter().map(|s| s.name.clone()).collect()).unwrap_or_default();
                for s in styles {
                    if ui.selectable_label(s.eq_ignore_ascii_case(&v.style), &s).clicked() {
                        picked = Some(("ui.mtext.style", json!({ "style": s })));
                        ui.close();
                    }
                }
            }
            (TextCol::Style, _) => {
                let presets = if v.metric { METRIC_HEIGHTS } else { INCH_HEIGHTS };
                for h in presets {
                    if ui.selectable_label((h - v.height).abs() < 1e-9, trim_num(h)).clicked() {
                        picked = Some(("ui.mtext.height", json!({ "height": h })));
                        ui.close();
                    }
                }
                ui.separator();
                let mut h = v.height;
                let field = ui.add(egui::DragValue::new(&mut h).speed(0.01).range(1e-4..=1e5).max_decimals(4));
                if field.accessible_name(crate::tl!("Text height")).changed() {
                    picked = Some(("ui.mtext.height", json!({ "height": h })));
                }
            }
            (TextCol::Font, 0) => {
                for f in font_list().iter() {
                    if ui.selectable_label(f.eq_ignore_ascii_case(&v.font), f).clicked() {
                        picked = Some(("ui.mtext.font", json!({ "font": f })));
                        ui.close();
                    }
                }
            }
            (TextCol::Font, _) => {
                if let Some(c) = color_menu(ui, v.color, t.text) {
                    picked = Some(("ui.mtext.color", color_param(c)));
                }
            }
        });
    });
    picked
}

/// A colour's name in the Text Editor's colour list: ByLayer, ByBlock, an index colour's name or
/// number, or R,G,B; no inline colour is the object's own.
fn color_name(c: Option<MTextColor>) -> String {
    match c {
        None => crate::tl!("Object color").to_string(),
        Some(MTextColor::Aci(256)) => crate::tl!("ByLayer").to_string(),
        Some(MTextColor::Aci(0)) => crate::tl!("ByBlock").to_string(),
        Some(MTextColor::Aci(i)) => draftcraft_color::Color::Index(u8::try_from(i).unwrap_or(7)).name(),
        Some(MTextColor::Rgb(v)) => format!("{},{},{}", (v >> 16) & 0xFF, (v >> 8) & 0xFF, v & 0xFF),
    }
}

/// `ui.mtext.color`'s parameters for `c`: `{"color": "ByLayer" | "ByBlock" | "Object"}`,
/// `{"aci": n}` or `{"rgb": [r, g, b]}`.
fn color_param(c: Option<MTextColor>) -> serde_json::Value {
    use serde_json::json;
    match c {
        None => json!({ "color": "Object" }),
        Some(MTextColor::Aci(256)) => json!({ "color": "ByLayer" }),
        Some(MTextColor::Aci(0)) => json!({ "color": "ByBlock" }),
        Some(MTextColor::Aci(i)) => json!({ "aci": i }),
        Some(MTextColor::Rgb(v)) => json!({ "rgb": [(v >> 16) & 0xFF, (v >> 8) & 0xFF, v & 0xFF] }),
    }
}

/// The colour `ui.mtext.color`'s parameters ask for (see [`color_param`]); `None` when they ask
/// for none: `Some(None)` is the object's own colour. Values from outside are hostile.
fn parse_color(p: &serde_json::Value) -> Option<Option<MTextColor>> {
    if let Some(name) = p.get("color").and_then(|v| v.as_str()) {
        return match name.trim().to_ascii_lowercase().as_str() {
            "bylayer" => Some(Some(MTextColor::Aci(256))),
            "byblock" => Some(Some(MTextColor::Aci(0))),
            "object" => Some(None),
            _ => None,
        };
    }
    if let Some(i) = p.get("aci").and_then(serde_json::Value::as_u64) {
        return u16::try_from(i).ok().filter(|i| *i <= 256).map(|i| Some(MTextColor::Aci(i)));
    }
    let rgb = p.get("rgb")?.as_array()?;
    let c: Vec<u32> = rgb.iter().take(3).filter_map(serde_json::Value::as_u64).filter_map(|v| u8::try_from(v).ok()).map(u32::from).collect();
    match c.as_slice() {
        [r, g, b] => Some(Some(MTextColor::Rgb((r << 16) | (g << 8) | b))),
        _ => None,
    }
}

/// The colour list (the ribbon's and the toolbar's): ByLayer (`\C256;`), ByBlock (`\C0;`), the
/// object's own colour (no inline colour), the standard colours and any RGB colour. `Some` with
/// the colour picked. (ByLayer and the RGB picker after storytold/cadcraft@54ef9e0d, the object's
/// colour after storytold/cadcraft@e6a8d1f4 and @ad1c9d9d, by jayzed80, MIT OR Apache-2.0.)
fn color_menu(ui: &mut egui::Ui, cur: Option<MTextColor>, text: Color32) -> Option<Option<MTextColor>> {
    let mut picked = None;
    if ui.button(crate::tl!("ByLayer")).clicked() {
        picked = Some(Some(MTextColor::Aci(256)));
        ui.close();
    }
    if ui.button(crate::tl!("ByBlock")).clicked() {
        picked = Some(Some(MTextColor::Aci(0)));
        ui.close();
    }
    // No inline colour: the run is drawn in the MTEXT's own colour, which is not ByBlock (the
    // block reference's colour).
    if ui.button(crate::tl!("Object color")).clicked() {
        picked = Some(None);
        ui.close();
    }
    ui.horizontal(|ui| {
        for v in SWATCHES {
            let (r, resp) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::click());
            ui.painter().rect_filled(r, 2.0, color32(MTextColor::Aci(v)));
            let name = draftcraft_color::Color::Index(u8::try_from(v).unwrap_or(7)).name();
            if resp.on_hover_text(name).clicked() {
                picked = Some(Some(MTextColor::Aci(v)));
                ui.close();
            }
        }
    });
    let mut rgb = picker_rgb(cur, text);
    if ui.color_edit_button_srgb(&mut rgb).on_hover_text(crate::tl!("More Colors...")).changed() {
        let v = (u32::from(rgb[0]) << 16) | (u32::from(rgb[1]) << 8) | u32::from(rgb[2]);
        picked = Some(Some(MTextColor::Rgb(v)));
    }
    picked
}

/// A number as the lists show it: at most four decimals, no trailing zeros.
fn trim_num(v: f64) -> String {
    let s = format!("{v:.4}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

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
        props: TextProps::of(mt),
        props_changed: false,
        annotative: annotative_now(app, ed),
        dialog: None,
    }
}

/// Whether the text the editor edits is annotative: the object's own, or for new text its text
/// style's.
fn annotative_now(app: &CadApp, ed: &TextEditor) -> bool {
    let Ok(d) = app.session.doc() else { return false };
    if ed.kind == EditorKind::NewMText {
        return d.text_style(&ed.mtext.style).is_some_and(|s| s.annotative);
    }
    draftcraft_engine::doc::Handle::parse_hex(&ed.key).and_then(|h| d.entity(h)).is_some_and(|e| draftcraft_engine::doc::is_annotative(e))
}

/// What OK sends back for `ed`, edited into `fmt`: the new text, or `None` to keep the text as it
/// is (Enter: no edit and no undo step, so a dimension read from a file keeps the block it was
/// read with). An emptied box keeps a text's old value, and gives a dimension back its measured
/// value (`<>`) unless it already shows it; new MTEXT left empty makes none. Multiline text whose
/// object properties changed (`props_changed`) answers with its text even when it is unchanged, so
/// that they are applied.
fn answer(ed: &TextEditor, fmt: &Formatted, props_changed: bool) -> Option<String> {
    if fmt.is_empty() {
        let dimension = matches!(ed.kind, EditorKind::Dimension { .. });
        return (dimension && ed.mtext.contents != "<>").then(|| "<>".to_string());
    }
    // One line goes back as plain text.
    let new = if is_line(&ed.kind) { fmt.text().replace(['\r', '\n'], " ") } else { fmt.to_contents() };
    (ed.kind == EditorKind::NewMText || new != ed.mtext.contents || (props_changed && !is_line(&ed.kind))).then_some(new)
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

/// What a Text Editor ribbon button needs from the drawing besides the editor's state.
struct Ctx<'a> {
    app: &'a CadApp,
    ed: &'a TextEditor,
    base_h: f64,
}

/// Apply a Text Editor ribbon button (with `params` for a picked style, height, font or colour)
/// to the editor's selection, the next typed text or the text as an object. `Some` when it ends
/// the editor.
fn ribbon_action(st: &mut State, action: &str, params: &serde_json::Value, cx: &Ctx<'_>) -> Option<Done> {
    let base_h = cx.base_h;
    let range = st.sel.0.min(st.sel.1)..st.sel.0.max(st.sel.1);
    let align = |st: &mut State, al: ParaAlign| {
        let on = st.fmt.para(st.fmt.paragraph_of(range.start)).align == al;
        st.fmt.edit_paras(range.clone(), |p| p.align = if on { ParaAlign::Default } else { al });
    };
    if let Some(code) = symbol(action) {
        insert_code(st, code);
        return None;
    }
    if let Some(a) = action.strip_prefix("attach.") {
        let n = ["tl", "tc", "tr", "ml", "mc", "mr", "bl", "bc", "br"].iter().position(|k| *k == a)?;
        st.props.attach = u8::try_from(n + 1).unwrap_or(1);
        st.props_changed = true;
        return None;
    }
    match action {
        "bold" => toggle(st, Flag::Bold),
        "italic" => toggle(st, Flag::Italic),
        "underline" => toggle(st, Flag::Underline),
        "overline" => toggle(st, Flag::Overline),
        "left" => align(st, ParaAlign::Left),
        "center" => align(st, ParaAlign::Center),
        "right" => align(st, ParaAlign::Right),
        "justify" => align(st, ParaAlign::Justify),
        "distribute" => align(st, ParaAlign::Distributed),
        "bullets" => st.fmt.make_list(range.clone(), ListStyle::Bullet, 3.0 * base_h),
        "numbers" => st.fmt.make_list(range.clone(), ListStyle::Number, 3.0 * base_h),
        "letters.lower" => st.fmt.make_list(range.clone(), ListStyle::LowerLetter, 3.0 * base_h),
        "letters.upper" => st.fmt.make_list(range.clone(), ListStyle::UpperLetter, 3.0 * base_h),
        "list.off" => st.fmt.remove_list(range.clone()),
        "tab" => insert(st, "\t"),
        "annotative" => {
            st.annotative = !st.annotative;
            st.props.annotative = Some(st.annotative);
            st.props_changed = true;
        }
        "style" => {
            let name = params.get("style").and_then(|v| v.as_str())?;
            let d = cx.app.session.doc().ok()?;
            let style = d.text_style(name)?;
            st.props.style = style.name.clone();
            if style.height.is_finite() && style.height > 0.0 {
                st.props.height = style.height;
            }
            st.fmt.base_font = family_of(&style.font).unwrap_or_else(|| Formatted::default().base_font);
            st.annotative = style.annotative;
            st.props.annotative = Some(style.annotative);
            st.props_changed = true;
        }
        "height" => {
            let h = params.get("height").and_then(serde_json::Value::as_f64).filter(|h| h.is_finite() && *h > 0.0 && *h < 1e5)?;
            if range.is_empty() && st.fmt.is_empty() {
                // Nothing typed yet: the text's own height (DXF 40).
                st.props.height = h;
                st.props_changed = true;
            } else {
                let none = (h - st.props.height).abs() < 1e-9;
                change(st, |c| c.height = (!none).then_some(h));
            }
        }
        "font" => {
            let f: String = params.get("font").and_then(|v| v.as_str())?.chars().filter(|c| !c.is_control()).take(255).collect();
            if !f.trim().is_empty() {
                change(st, |c| c.font = Some(f.trim().to_string()));
            }
        }
        "color" => {
            let c = parse_color(params)?;
            change(st, |f| f.color = c);
        }
        // As in AutoCAD, the list sets the line spacing of the paragraphs the selection touches
        // (`\p…sm`), not the whole text's (DXF 44, which the Properties palette sets).
        "spacing.1" | "spacing.1.5" | "spacing.2" | "spacing.2.5" => {
            let f = action.trim_start_matches("spacing.").parse::<f64>().unwrap_or(1.0);
            st.fmt.edit_paras(range.clone(), |p| p.set_line_spacing(Some((f, false))));
        }
        "spacing.clear" => st.fmt.edit_paras(range.clone(), |p| {
            p.before = 0.0;
            p.after = 0.0;
            p.spacing = None;
        }),
        "paragraph" => st.dialog = Some(Dialog::Paragraph(ParaDlg::of(st, base_h))),
        "columns.none" => {
            st.props.columns = None;
            st.props_changed = true;
        }
        "columns.static" | "columns.dynamic" => {
            let dynamic = action == "columns.dynamic";
            let content = content_height(cx, st);
            let height = (content / 2.0).max(2.0 * base_h);
            st.props.columns = Some(MTextColumns {
                kind: if dynamic { MTextColumnType::Dynamic } else { MTextColumnType::Static },
                count: 2,
                gutter: 5.0 * base_h,
                height,
                auto_height: dynamic,
                heights: Vec::new(),
                flow_reversed: false,
            });
            st.props_changed = true;
        }
        "columns.break" => insert_code(st, "\\N"),
        "columns.settings" => st.dialog = Some(Dialog::Columns(ColDlg::of(st, base_h))),
        "mask" => st.dialog = Some(Dialog::Mask(MaskDlg::of(st))),
        "symbol.other" => st.dialog = Some(Dialog::Chars(CharDlg::default())),
        "ok" => return Some(Done::Ok),
        "cancel" => return Some(Done::Cancel),
        // The drop-down buttons themselves (Justification, Bullets and Numbering, Line Spacing,
        // Columns, Symbol) only open their lists.
        _ => {}
    }
    None
}

/// The family to write bold and italic runs with for a text style's font: a family name, not a
/// font file (`txt.shx`, `arial.ttf`).
fn family_of(font: &str) -> Option<String> {
    let f = font.trim();
    (!f.is_empty() && !f.contains('.')).then(|| f.to_string())
}

/// The height of the text as laid out now (one column), in drawing units: what new columns share.
fn content_height(cx: &Ctx<'_>, st: &State) -> f64 {
    let Ok(d) = cx.app.session.doc() else { return 0.0 };
    let mut m = cx.ed.mtext.clone();
    st.props.apply_to(&mut m);
    m.columns = None;
    m.rotation = 0.0;
    m.contents = st.fmt.to_contents();
    let l = draftcraft_engine::render::layout_mtext_entity(d, &m);
    let h = l.bounds.max.y - l.bounds.min.y;
    if h.is_finite() { h.clamp(0.0, 1e6) } else { 0.0 }
}

/// Insert `code` at the caret: a character, or a code the editor keeps as it is (`\U+E100`, `\~`,
/// `\N`) when it starts with a backslash.
fn insert_code(st: &mut State, code: &str) {
    if code.starts_with('\\') {
        if let Some(c) = st.fmt.atom(code) {
            insert(st, &c.to_string());
        }
    } else {
        insert(st, code);
    }
}

/// Show the editor while MTEXT collects its text or TEXTEDIT an object's new text; clears its
/// state otherwise.
pub fn show(app: &mut CadApp, ctx: &egui::Context) {
    let Some(ed) = editing(app) else {
        ctx.data_mut(|d| d.remove::<State>(state_id()));
        app.ribbon_context.text_action = None;
        app.ribbon_context.text_view = None;
        return;
    };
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
    // The text as the Text Editor tab has set it so far (justification, height, style …).
    let mut shown_mt = ed.mtext.clone();
    if !single {
        st.props.apply_to(&mut shown_mt);
    }
    let mt = &shown_mt;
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
    if let Some((action, params)) = app.ribbon_context.text_action.take() {
        if action == "field" {
            menu = Some(MenuAction::Field);
        } else if let Some(d) = ribbon_action(&mut st, action, &params, &Ctx { app, ed: &ed, base_h }) {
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
    // Escape that closes a dialog this frame leaves the editor open.
    let had_dialog = st.dialog.is_some();
    if !single {
        dialogs(ctx, &mut st, base_h);
    }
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
    } else if had_dialog {
        // Keys belong to the dialog open over the editor.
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
            // New text: MTEXT holds the box where it was picked and places the insertion point
            // in it by the justification, so the box doesn't jump when Justification changes.
            if st.props_changed && ed.kind == EditorKind::NewMText {
                app.session.set_text_props(&st.props);
            }
            app.ribbon_context.text_view = Some(view(app, &st, base_h));
            ctx.data_mut(|d| d.insert_temp(state_id(), st));
        }
        Done::Ok => {
            ctx.data_mut(|d| d.remove::<State>(state_id()));
            // The editor holds the whole contents: one input (or Enter to keep the text as it
            // is), then Enter ends MTEXT's text entry.
            // The text as an object goes to the command first, applied with the text.
            if st.props_changed && !single {
                app.session.set_text_props(&st.props);
            }
            let input = match answer(&ed, &st.fmt, st.props_changed) {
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

/// What the Text Editor tab shows for the editor's state ([`View`]).
fn view(app: &CadApp, st: &State, base_h: f64) -> View {
    let cur = current(st);
    let align = st.fmt.para(st.fmt.paragraph_of(st.sel.0.min(st.sel.1))).align;
    View {
        style: st.props.style.clone(),
        height: cur.height.unwrap_or(base_h),
        font: cur.font.clone().unwrap_or_else(|| st.fmt.base_font.clone()),
        color: cur.color,
        bold: cur.bold,
        italic: cur.italic,
        underline: cur.underline,
        overline: cur.overline,
        align: (align != ParaAlign::Default).then_some(align),
        annotative: st.annotative,
        mask: st.props.background.as_ref().is_some_and(|b| b.mask & 3 != 0),
        attach: st.props.attach,
        metric: app.session.doc().is_ok_and(|d| d.header.i64("MEASUREMENT", 0) == 1),
    }
}

/// Largest indent, tab stop or spacing the dialogs take, in drawing units (as `\p` codes keep).
const MAX_UNITS: f64 = 10_000.0;
/// Most tab stops the Paragraph dialog keeps for a paragraph.
const MAX_TABS: usize = 32;

/// A dialog open over the editor (the Text Editor tab's Paragraph, Columns, Mask and Other…).
#[derive(Clone, Debug)]
enum Dialog {
    Paragraph(ParaDlg),
    Columns(ColDlg),
    Mask(MaskDlg),
    Chars(CharDlg),
}

/// The Paragraph dialog: tab stops, indents, alignment and spacing of the paragraphs the selection
/// touches (`\p`: `t`, `i`, `l`, `r`, `q`, `b`, `a`, and the line spacing `s`).
#[derive(Clone, Debug, PartialEq)]
struct ParaDlg {
    /// The first line's indent from the left edge.
    first: f64,
    /// The other lines' indent from the left edge.
    hanging: f64,
    right: f64,
    align: ParaAlign,
    /// Space before and after, in drawing units.
    before: f64,
    after: f64,
    tabs: Vec<(f64, TabKind)>,
    tab_at: f64,
    tab_kind: TabKind,
    /// Line spacing factor and whether it is exact: the paragraph's own (`\p…s`), or the text's
    /// when the paragraph has none.
    spacing: f64,
    exact: bool,
    /// What the dialog opened with: the line spacing is set on the paragraphs only when changed.
    shown: (f64, bool),
}

impl ParaDlg {
    fn of(st: &State, base_h: f64) -> ParaDlg {
        let p = st.fmt.para(st.fmt.paragraph_of(st.sel.0.min(st.sel.1)));
        let tab_at = p.tabs.last().map_or(4.0 * base_h, |t| t.0 + 4.0 * base_h);
        let (spacing, exact) = p.line_spacing().unwrap_or((st.props.line_spacing, st.props.line_spacing_exact));
        ParaDlg {
            first: p.left + p.first,
            hanging: p.left,
            right: p.right,
            align: p.align,
            before: p.before * base_h,
            after: p.after * base_h,
            tabs: p.tabs.clone(),
            tab_at,
            tab_kind: TabKind::Left,
            spacing,
            exact,
            shown: (spacing, exact),
        }
    }

    /// Set these on the paragraphs the selection touches, the line spacing too when it was
    /// changed (as AutoCAD's Paragraph dialog, not the whole text's DXF 44).
    fn apply(&self, st: &mut State, base_h: f64) {
        let ok = |v: f64| if v.is_finite() { v.clamp(0.0, MAX_UNITS) } else { 0.0 };
        let (first, hanging, right) = (ok(self.first), ok(self.hanging), ok(self.right));
        let h = if base_h.is_finite() && base_h > 0.0 { base_h } else { 1.0 };
        let (before, after) = (ok(self.before) / h, ok(self.after) / h);
        let mut tabs: Vec<(f64, TabKind)> = self.tabs.iter().filter(|t| t.0.is_finite() && t.0 > 0.0).map(|t| (t.0.min(MAX_UNITS), t.1)).collect();
        tabs.sort_by(|a, b| a.0.total_cmp(&b.0));
        tabs.dedup_by(|a, b| (a.0 - b.0).abs() < 1e-9);
        tabs.truncate(MAX_TABS);
        let range = st.sel.0.min(st.sel.1)..st.sel.0.max(st.sel.1);
        let align = self.align;
        let (lo, hi) = (*LINE_SPACING_RANGE.start(), *LINE_SPACING_RANGE.end());
        let spacing = if self.spacing.is_finite() { self.spacing.clamp(lo, hi) } else { 1.0 };
        let changed = (spacing - self.shown.0).abs() > 1e-12 || self.exact != self.shown.1;
        let exact = self.exact;
        st.fmt.edit_paras(range, |p| {
            p.first = first - hanging;
            p.left = hanging;
            p.right = right;
            p.align = align;
            p.before = before;
            p.after = after;
            p.tabs = tabs.clone();
            if changed {
                p.set_line_spacing(Some((spacing, exact)));
            }
        });
    }
}

/// The Column Settings dialog: the text's columns (DXF 75…, 48–50).
#[derive(Clone, Debug, PartialEq)]
struct ColDlg {
    kind: Option<MTextColumnType>,
    count: u16,
    auto_height: bool,
    height: f64,
    gutter: f64,
}

impl ColDlg {
    fn of(st: &State, base_h: f64) -> ColDlg {
        match &st.props.columns {
            Some(c) => ColDlg { kind: Some(c.kind), count: c.count.max(1), auto_height: c.auto_height, height: c.height, gutter: c.gutter },
            None => ColDlg { kind: None, count: 2, auto_height: true, height: 10.0 * base_h, gutter: 5.0 * base_h },
        }
    }

    fn apply(&self, st: &mut State) {
        st.props.columns = self.kind.map(|kind| MTextColumns {
            kind,
            count: self.count.clamp(1, 100),
            gutter: if self.gutter.is_finite() { self.gutter.clamp(0.0, MAX_UNITS) } else { 0.0 },
            height: if self.height.is_finite() { self.height.clamp(1e-6, 1e6) } else { 1.0 },
            auto_height: kind == MTextColumnType::Dynamic && self.auto_height,
            heights: Vec::new(),
            flow_reversed: st.props.columns.as_ref().is_some_and(|c| c.flow_reversed),
        });
        st.props_changed = true;
    }
}

/// The Background Mask dialog: the text's mask (DXF 90, 63/421, 45).
#[derive(Clone, Debug, PartialEq)]
struct MaskDlg {
    on: bool,
    offset: f64,
    use_background: bool,
    color: draftcraft_color::Color,
}

impl MaskDlg {
    fn of(st: &State) -> MaskDlg {
        match &st.props.background {
            Some(b) => MaskDlg {
                on: b.mask & 3 != 0,
                offset: b.scale,
                use_background: b.mask & 2 != 0,
                color: b.color.unwrap_or(draftcraft_color::Color::Index(1)),
            },
            None => MaskDlg { on: true, offset: 1.5, use_background: true, color: draftcraft_color::Color::Index(1) },
        }
    }

    /// As AutoCAD writes it: group 90 is 1 with a fill colour, 3 with the drawing's background.
    fn apply(&self, st: &mut State) {
        st.props.background = self.on.then(|| MTextBackground {
            mask: if self.use_background { 3 } else { 1 },
            color: (!self.use_background).then_some(self.color),
            scale: if self.offset.is_finite() { self.offset.clamp(1.0, 5.0) } else { 1.5 },
        });
        st.props_changed = true;
    }
}

/// Other…: any character, from a table of the common blocks or by its code.
#[derive(Clone, Debug, Default, PartialEq)]
struct CharDlg {
    block: usize,
    code: String,
}

/// The Other… table's blocks: Latin-1, Latin Extended-A, Greek, Cyrillic, punctuation, super- and
/// subscripts, currency, letterlike symbols, arrows, mathematical operators, technical symbols and
/// geometric shapes.
const CHAR_BLOCKS: [(u32, u32); 12] = [
    (0x00A1, 0x0100),
    (0x0100, 0x0180),
    (0x0391, 0x03D0),
    (0x0401, 0x0460),
    (0x2010, 0x2060),
    (0x2070, 0x20A0),
    (0x20A0, 0x20C0),
    (0x2100, 0x2150),
    (0x2190, 0x2200),
    (0x2200, 0x2300),
    (0x2300, 0x2380),
    (0x25A0, 0x2600),
];

/// The code to insert for character `c`: the character, or a private use character's `\U+` code
/// (the editor keeps those codes as they are).
fn char_code(c: char) -> Option<String> {
    let v = c as u32;
    if c.is_control() || v == 0xFEFF {
        return None;
    }
    Some(if (0xE000..=0xF8FF).contains(&v) { format!("\\U+{v:04X}") } else { c.to_string() })
}

/// A character from what the user typed: `U+2300`, `2300` (hexadecimal) or the character itself.
fn parse_char(s: &str) -> Option<char> {
    let s = s.trim();
    let hex = s.strip_prefix("U+").or_else(|| s.strip_prefix("u+")).unwrap_or(s);
    if hex.len() >= 2 && hex.len() <= 6 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return u32::from_str_radix(hex, 16).ok().and_then(char::from_u32);
    }
    let mut cs = s.chars();
    match (cs.next(), cs.next()) {
        (Some(c), None) => Some(c),
        _ => None,
    }
}

/// The open dialog, over the editor; it applies to the editor's state when its OK is clicked.
fn dialogs(ctx: &egui::Context, st: &mut State, base_h: f64) {
    let Some(mut dlg) = st.dialog.take() else { return };
    let mut open = true;
    let (mut ok, mut cancel) = (false, false);
    let escape = ctx.input(|i| i.key_pressed(egui::Key::Escape));
    let title = match &dlg {
        Dialog::Paragraph(_) => crate::tl!("Paragraph"),
        Dialog::Columns(_) => crate::tl!("Column Settings"),
        Dialog::Mask(_) => crate::tl!("Background Mask"),
        Dialog::Chars(_) => crate::tl!("Character Map"),
    };
    let mut chars: Vec<String> = Vec::new();
    egui::Window::new(title)
        .id(egui::Id::unique("mtext_editor_dialog"))
        .order(egui::Order::Foreground)
        .collapsible(false)
        .resizable(false)
        .open(&mut open)
        .show(ctx, |ui| {
            match &mut dlg {
                Dialog::Paragraph(p) => paragraph_ui(ui, p, base_h),
                Dialog::Columns(c) => columns_ui(ui, c, base_h),
                Dialog::Mask(m) => mask_ui(ui, m),
                Dialog::Chars(c) => chars = chars_ui(ui, c),
            }
            if !matches!(dlg, Dialog::Chars(_)) {
                ui.separator();
                ui.horizontal(|ui| {
                    ok = ui.button(crate::tl!("OK")).clicked();
                    cancel = ui.button(crate::tl!("Cancel")).clicked();
                });
            }
        });
    open &= !cancel;
    for code in chars {
        insert_code(st, &code);
    }
    if ok {
        match &dlg {
            Dialog::Paragraph(p) => p.apply(st, base_h),
            Dialog::Columns(c) => c.apply(st),
            Dialog::Mask(m) => m.apply(st),
            Dialog::Chars(_) => {}
        }
        open = false;
    }
    if open && !escape {
        st.dialog = Some(dlg);
    } else {
        ctx.memory_mut(|m| m.request_focus(edit_id()));
    }
}

/// A length field in drawing units.
fn length(ui: &mut egui::Ui, label: &str, v: &mut f64, base_h: f64) {
    ui.label(label);
    ui.add(egui::DragValue::new(v).speed(base_h * 0.05).range(0.0..=MAX_UNITS).max_decimals(4)).accessible_name(label);
    ui.end_row();
}

fn paragraph_ui(ui: &mut egui::Ui, p: &mut ParaDlg, base_h: f64) {
    ui.heading(crate::tl!("Tab"));
    let mut remove = None;
    for (i, (at, kind)) in p.tabs.iter().enumerate() {
        ui.horizontal(|ui| {
            ui.label(format!("{} {}", trim_num(*at), tab_name(*kind)));
            if ui.small_button(crate::tl!("Remove")).clicked() {
                remove = Some(i);
            }
        });
    }
    if let Some(i) = remove {
        p.tabs.remove(i);
    }
    ui.horizontal(|ui| {
        ui.add(egui::DragValue::new(&mut p.tab_at).speed(base_h * 0.05).range(0.0..=MAX_UNITS).max_decimals(4)).accessible_name(crate::tl!("Tab"));
        for k in [TabKind::Left, TabKind::Center, TabKind::Right, TabKind::Decimal] {
            ui.radio_value(&mut p.tab_kind, k, tab_name(k));
        }
        if ui.button(crate::tl!("Add")).clicked() && p.tabs.len() < MAX_TABS && p.tab_at > 0.0 {
            p.tabs.push((p.tab_at, p.tab_kind));
            p.tabs.sort_by(|a, b| a.0.total_cmp(&b.0));
            p.tab_at += 4.0 * base_h;
        }
    });
    ui.separator();
    egui::Grid::new("mtext_para_grid").num_columns(2).show(ui, |ui| {
        ui.strong(crate::tl!("Left Indent"));
        ui.end_row();
        length(ui, crate::tl!("First line"), &mut p.first, base_h);
        length(ui, crate::tl!("Hanging"), &mut p.hanging, base_h);
        ui.strong(crate::tl!("Right Indent"));
        ui.end_row();
        length(ui, crate::tl!("Right"), &mut p.right, base_h);
        ui.strong(crate::tl!("Paragraph Spacing"));
        ui.end_row();
        length(ui, crate::tl!("Before"), &mut p.before, base_h);
        length(ui, crate::tl!("After"), &mut p.after, base_h);
        ui.strong(crate::tl!("Line Spacing"));
        ui.end_row();
        ui.label(crate::tl!("Spacing factor"));
        ui.add(egui::DragValue::new(&mut p.spacing).speed(0.05).range(0.25..=4.0).max_decimals(2).suffix("x"))
            .accessible_name(crate::tl!("Spacing factor"));
        ui.end_row();
        ui.label("");
        ui.checkbox(&mut p.exact, crate::tl!("Exactly"));
        ui.end_row();
    });
    ui.separator();
    ui.strong(crate::tl!("Paragraph Alignment"));
    ui.horizontal_wrapped(|ui| {
        for (al, name) in [
            (ParaAlign::Left, crate::tl!("Left")),
            (ParaAlign::Center, crate::tl!("Center")),
            (ParaAlign::Right, crate::tl!("Right")),
            (ParaAlign::Justify, crate::tl!("Justify")),
            (ParaAlign::Distributed, crate::tl!("Distribute")),
        ] {
            ui.radio_value(&mut p.align, al, name);
        }
    });
}

fn tab_name(k: TabKind) -> &'static str {
    match k {
        TabKind::Left => crate::tl!("Left"),
        TabKind::Center => crate::tl!("Center"),
        TabKind::Right => crate::tl!("Right"),
        TabKind::Decimal => crate::tl!("Decimal"),
    }
}

fn columns_ui(ui: &mut egui::Ui, c: &mut ColDlg, base_h: f64) {
    ui.strong(crate::tl!("Column Type"));
    ui.radio_value(&mut c.kind, Some(MTextColumnType::Dynamic), crate::tl!("Dynamic Columns"));
    ui.add_enabled_ui(c.kind == Some(MTextColumnType::Dynamic), |ui| {
        ui.horizontal(|ui| {
            ui.add_space(16.0);
            ui.radio_value(&mut c.auto_height, true, crate::tl!("Auto Height"));
            ui.radio_value(&mut c.auto_height, false, crate::tl!("Manual Height"));
        });
    });
    ui.radio_value(&mut c.kind, Some(MTextColumnType::Static), crate::tl!("Static Columns"));
    ui.radio_value(&mut c.kind, None, crate::tl!("No Columns"));
    ui.separator();
    ui.add_enabled_ui(c.kind.is_some(), |ui| {
        egui::Grid::new("mtext_col_grid").num_columns(2).show(ui, |ui| {
            ui.label(crate::tl!("Column Number"));
            ui.add_enabled(c.kind == Some(MTextColumnType::Static), egui::DragValue::new(&mut c.count).range(1..=100))
                .accessible_name(crate::tl!("Column Number"));
            ui.end_row();
            length(ui, crate::tl!("Height"), &mut c.height, base_h);
            length(ui, crate::tl!("Gutter"), &mut c.gutter, base_h);
        });
    });
}

fn mask_ui(ui: &mut egui::Ui, m: &mut MaskDlg) {
    ui.checkbox(&mut m.on, crate::tl!("Use background mask"));
    ui.add_enabled_ui(m.on, |ui| {
        ui.horizontal(|ui| {
            ui.label(crate::tl!("Border offset factor"));
            ui.add(egui::DragValue::new(&mut m.offset).speed(0.05).range(1.0..=5.0).max_decimals(3))
                .accessible_name(crate::tl!("Border offset factor"));
        });
        ui.strong(crate::tl!("Fill Color"));
        ui.checkbox(&mut m.use_background, crate::tl!("Use drawing background color"));
        ui.add_enabled_ui(!m.use_background, |ui| {
            ui.horizontal(|ui| {
                for v in 1..=7u8 {
                    let c = draftcraft_color::Color::Index(v);
                    let rgb = draftcraft_color::aci_rgb(v);
                    let (r, resp) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::click());
                    ui.painter().rect_filled(r, 2.0, Color32::from_rgb(rgb.0, rgb.1, rgb.2));
                    if m.color == c {
                        ui.painter().rect_stroke(r, 2.0, Stroke::new(2.0, Tokens::get().accent), egui::StrokeKind::Outside);
                    }
                    if resp.on_hover_text(c.name()).clicked() {
                        m.color = c;
                    }
                }
                let k = m.color.resolve(draftcraft_color::Color::Index(7), draftcraft_color::Color::Index(7));
                let mut rgb = [k.0, k.1, k.2];
                if ui.color_edit_button_srgb(&mut rgb).on_hover_text(crate::tl!("More Colors...")).changed() {
                    m.color = draftcraft_color::Color::True(draftcraft_color::Rgb(rgb[0], rgb[1], rgb[2]));
                }
            });
        });
    });
}

/// The Other… table; returns the codes of the characters picked this frame.
fn chars_ui(ui: &mut egui::Ui, c: &mut CharDlg) -> Vec<String> {
    let mut out = Vec::new();
    let block = CHAR_BLOCKS.get(c.block).copied().unwrap_or((0x00A1, 0x0100));
    craft_ui::ComboBox::from_id_salt("mtext_char_block")
        .selected_text(format!("U+{:04X}–U+{:04X}", block.0, block.1 - 1))
        .show_ui(ui, |ui| {
            for (i, (a, b)) in CHAR_BLOCKS.iter().enumerate() {
                ui.selectable_value(&mut c.block, i, format!("U+{a:04X}–U+{:04X}", b - 1));
            }
        })
        .response
        .accessible_name(crate::tl!("Character Map"));
    egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
        egui::Grid::new("mtext_char_grid").spacing(vec2(2.0, 2.0)).show(ui, |ui| {
            let mut n = 0;
            for v in block.0..block.1 {
                let Some(ch) = char::from_u32(v) else { continue };
                if ui.add(egui::Button::new(ch.to_string()).min_size(vec2(26.0, 26.0))).on_hover_text(format!("U+{v:04X}")).clicked()
                    && let Some(code) = char_code(ch)
                {
                    out.push(code);
                }
                n += 1;
                if n % 16 == 0 {
                    ui.end_row();
                }
            }
        });
    });
    ui.horizontal(|ui| {
        ui.label(crate::tl!("Character code"));
        ui.add(egui::TextEdit::singleline(&mut c.code).desired_width(90.0).hint_text("U+2300")).accessible_name(crate::tl!("Character code"));
        if ui.button(crate::tl!("Insert")).clicked()
            && let Some(code) = parse_char(&c.code).and_then(char_code)
        {
            out.push(code);
        }
    });
    out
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
                // The shape fonts and the installed families, and a font set in the text that is
                // neither.
                let list = font_list();
                let extra = cur.font.clone().filter(|f| !list.iter().any(|l| l.eq_ignore_ascii_case(f)));
                egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                    for fam in list.iter().cloned().chain(extra) {
                        if ui.selectable_label(shown.eq_ignore_ascii_case(&fam), &fam).clicked() {
                            change(st, |c| c.font = Some(fam.clone()));
                            refocus = true;
                        }
                    }
                });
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
        let text = ui.visuals().text_color();
        let swatch = run_color32(cur.color, text);
        ui.menu_button(RichText::new("A").color(swatch).strong(), |ui| {
            if let Some(c) = color_menu(ui, cur.color, text) {
                change(st, |f| f.color = c);
                // The RGB picker stays open while its colour is dragged.
                refocus = !matches!(c, Some(MTextColor::Rgb(_)));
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
            let color = run_color32(f.color, default_color);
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

    fn mtext(contents: &str) -> draftcraft_engine::doc::MText {
        draftcraft_engine::doc::MText {
            insert: draftcraft_geom::Vec3::new(0.0, 0.0, 0.0),
            height: 2.5,
            width: 20.0,
            attach: 1,
            rotation: 0.0,
            style: "Standard".into(),
            contents: contents.into(),
            line_spacing: 1.0,
            line_spacing_exact: false,
            columns: None,
            background: None,
        }
    }

    fn state(contents: &str, sel: (usize, usize)) -> State {
        State {
            key: String::new(),
            drawing: None,
            fmt: Formatted::from_contents(contents),
            typing: CharFmt::default(),
            typing_at: 0,
            top: 70.0,
            sel,
            caret: None,
            offset: egui::Vec2::ZERO,
            focused: true,
            select: None,
            field_h: 0.0,
            pressed_outside: false,
            props: TextProps::of(&mtext(contents)),
            props_changed: false,
            annotative: false,
            dialog: None,
        }
    }

    /// The colour list's ByLayer writes `\C256;`, ByBlock `\C0;`, and Object color clears the
    /// run's inline colour. (After storytold/cadcraft@54ef9e0d, @e6a8d1f4 and @ad1c9d9d by
    /// jayzed80, MIT OR Apache-2.0.)
    #[test]
    fn the_colour_list_writes_bylayer_byblock_and_the_objects_colour() {
        for (button, contents, want, code) in [
            ("ByLayer", r"{\C5;A}B", Some(MTextColor::Aci(256)), Some(r"\C256;")),
            ("ByBlock", r"{\C5;A}B", Some(MTextColor::Aci(0)), Some(r"\C0;")),
            ("Object color", r"{\C1;A}B", None, None),
        ] {
            let mut harness =
                Harness::builder().with_size(vec2(1100.0, 300.0)).build_ui_state(|ui, state| toolbar(ui, state, 2.5), state(contents, (0, 1)));
            harness.run();
            harness.get_by_role_and_label(Role::Button, "Text color").click();
            harness.run();
            harness.get_by_role_and_label(Role::Button, button).click();
            harness.run();
            assert_eq!(harness.state().fmt.fmt_at(0).color, want, "{button}");
            let c = harness.state().fmt.to_contents();
            match code {
                Some(code) => assert!(c.contains(code), "{button}: {c}"),
                None => assert!(!c.contains(r"\C"), "{button}: {c}"),
            }
        }
    }

    /// A ByLayer or ByBlock run shows in the text colour, and the RGB picker starts from the
    /// colour shown. (After storytold/cadcraft@a4e71569 and @54ef9e0d by jayzed80.)
    #[test]
    fn bylayer_and_byblock_runs_show_in_the_text_colour() {
        let text = Color32::from_rgb(0x1d, 0x23, 0x2b);
        assert_eq!(run_color32(Some(MTextColor::Aci(256)), text), text);
        assert_eq!(run_color32(Some(MTextColor::Aci(0)), text), text);
        assert_ne!(run_color32(Some(MTextColor::Aci(1)), text), text);
        assert_eq!(picker_rgb(Some(MTextColor::Aci(256)), text), [0x1d, 0x23, 0x2b]);
        assert_eq!(picker_rgb(None, text), [0x1d, 0x23, 0x2b]);
        assert_eq!(picker_rgb(Some(MTextColor::Rgb(0x10_20_30)), text), [0x10, 0x20, 0x30]);
    }

    /// `ui.mtext.color`'s parameters: hostile values ask for nothing.
    #[test]
    fn colour_parameters_round_trip_and_refuse_nonsense() {
        for c in [None, Some(MTextColor::Aci(256)), Some(MTextColor::Aci(0)), Some(MTextColor::Aci(3)), Some(MTextColor::Rgb(0x12_34_56))] {
            assert_eq!(parse_color(&color_param(c)), Some(c));
        }
        for bad in [
            serde_json::json!({ "aci": 999 }),
            serde_json::json!({ "aci": -1 }),
            serde_json::json!({ "rgb": [1, 2] }),
            serde_json::json!({ "rgb": [1, 2, 300] }),
            serde_json::json!({ "color": "pink" }),
            serde_json::json!(null),
        ] {
            assert_eq!(parse_color(&bad), None, "{bad}");
        }
    }

    /// Other…: a character by its code or itself; private use characters go in as their code.
    #[test]
    fn other_characters_by_code() {
        assert_eq!(parse_char("U+2300"), Some('\u{2300}'));
        assert_eq!(parse_char("00b0"), Some('°'));
        assert_eq!(parse_char("Ω"), Some('Ω'));
        assert_eq!(parse_char("U+110000"), None);
        assert_eq!(parse_char("U+D800"), None);
        assert_eq!(parse_char("hello"), None);
        assert_eq!(char_code('\u{E100}').as_deref(), Some("\\U+E100"));
        assert_eq!(char_code('\u{0007}'), None);
        let mut st = state("ab", (1, 1));
        insert_code(&mut st, &char_code('\u{E101}').unwrap());
        insert_code(&mut st, "\u{2248}");
        assert_eq!(st.fmt.to_contents(), "a\\U+E101\u{2248}b");
    }

    /// The Paragraph dialog sets the paragraph's indents, tabs, alignment and spacing as `\p`
    /// codes, line spacing included (`\p…s`, as AutoCAD: not the whole text's DXF 44); hostile
    /// values are kept in range.
    #[test]
    fn the_paragraph_dialog_writes_paragraph_codes() {
        let mut st = state("one\\Ptwo", (0, 0));
        let mut p = ParaDlg::of(&st, 2.5);
        p.first = 0.0;
        p.hanging = 5.0;
        p.right = 1.0;
        p.align = ParaAlign::Distributed;
        p.before = 2.5;
        p.after = f64::NAN;
        p.tabs = vec![(10.0, TabKind::Center), (5.0, TabKind::Left), (f64::INFINITY, TabKind::Left)];
        p.spacing = 2.0;
        p.exact = true;
        p.apply(&mut st, 2.5);
        let c = st.fmt.to_contents();
        assert!(c.starts_with("\\pxi-5,l5,r1,b1,qd,se2,t5,c10;one\\P"), "{c}");
        assert!(c.contains("s*"), "the second paragraph keeps the text's spacing: {c}");
        assert!((st.props.line_spacing - 1.0).abs() < 1e-12 && !st.props.line_spacing_exact && !st.props_changed);
        // Opened again, it shows what it set.
        let again = ParaDlg::of(&st, 2.5);
        assert_eq!((again.first, again.hanging, again.before, again.after), (0.0, 5.0, 2.5, 0.0));
        assert_eq!((again.spacing, again.exact), (2.0, true));
        // On the second paragraph it shows the text's spacing, and leaves it alone unless changed.
        st.sel = (5, 5);
        let mut second = ParaDlg::of(&st, 2.5);
        assert_eq!((second.spacing, second.exact), (1.0, false));
        second.right = 2.0;
        second.apply(&mut st, 2.5);
        assert_eq!(st.fmt.para(1).line_spacing(), None);
        second.spacing = f64::NAN;
        second.apply(&mut st, 2.5);
        assert_eq!(st.fmt.para(1).line_spacing(), None, "not a number: unchanged");
        second.spacing = 9.0;
        second.apply(&mut st, 2.5);
        assert_eq!(st.fmt.para(1).line_spacing(), Some((4.0, false)));
        assert_eq!(st.fmt.para(0).line_spacing(), Some((2.0, true)));
    }

    /// The Line Spacing list sets the spacing of the paragraphs the selection touches only, and
    /// Clear Paragraph Spacing takes it away again.
    #[test]
    fn line_spacing_is_set_per_paragraph() {
        let ctx = egui::Context::default();
        let mut app = CadApp::new(Session::new(), Services::default());
        let frame = |app: &mut CadApp| {
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1200.0, 800.0))), ..Default::default() };
            let mut out = ctx.run_ui(input, |ui| show(app, ui.ctx()));
            out.textures_delta.clear();
        };
        app.start("mtext");
        app.session.input(Input::Point(draftcraft_geom::Vec2::new(0.0, 10.0))).unwrap();
        app.session.input(Input::Point(draftcraft_geom::Vec2::new(40.0, 0.0))).unwrap();
        frame(&mut app);
        let set = |sel: (usize, usize)| {
            ctx.data_mut(|d| {
                let mut st = d.get_temp::<State>(state_id()).unwrap();
                if st.fmt.is_empty() {
                    st.fmt.set_text("one\ntwo\nthree", &CharFmt::default());
                }
                st.sel = sel;
                st.select = Some(sel);
                d.insert_temp(state_id(), st);
            })
        };
        let st = || ctx.data(|d| d.get_temp::<State>(state_id()).unwrap());
        set((5, 6));
        app.run("ui.mtext.spacing.1.5", serde_json::Value::Null).unwrap();
        frame(&mut app);
        let s = st();
        let spacing: Vec<_> = (0..3).map(|i| s.fmt.para(i).line_spacing()).collect();
        assert_eq!(spacing, vec![None, Some((1.5, false)), None]);
        assert!((s.props.line_spacing - 1.0).abs() < 1e-12, "the text's own spacing stays");
        set((0, 13));
        app.run("ui.mtext.spacing.2.5", serde_json::Value::Null).unwrap();
        frame(&mut app);
        assert!((0..3).all(|i| st().fmt.para(i).line_spacing() == Some((2.5, false))));
        set((5, 5));
        app.run("ui.mtext.spacing.clear", serde_json::Value::Null).unwrap();
        frame(&mut app);
        let s = st();
        let spacing: Vec<_> = (0..3).map(|i| s.fmt.para(i).line_spacing()).collect();
        assert_eq!(spacing, vec![Some((2.5, false)), None, Some((2.5, false))]);
    }

    /// Column Settings and Background Mask set the text's columns and mask as AutoCAD writes
    /// them; turning them off takes them away.
    #[test]
    fn columns_and_mask_dialogs() {
        let mut st = state("x", (0, 0));
        let mut c = ColDlg::of(&st, 2.5);
        assert_eq!(c.kind, None);
        c.kind = Some(MTextColumnType::Static);
        c.count = 500;
        c.gutter = -4.0;
        c.apply(&mut st);
        let cols = st.props.columns.clone().unwrap();
        assert_eq!((cols.kind, cols.count, cols.gutter, cols.auto_height), (MTextColumnType::Static, 100, 0.0, false));
        let mut m = MaskDlg::of(&st);
        m.use_background = false;
        m.color = draftcraft_color::Color::Index(3);
        m.offset = 9.0;
        m.apply(&mut st);
        assert_eq!(st.props.background, Some(MTextBackground { mask: 1, color: Some(draftcraft_color::Color::Index(3)), scale: 5.0 }));
        let mut m = MaskDlg::of(&st);
        m.use_background = true;
        m.apply(&mut st);
        assert_eq!(st.props.background.as_ref().map(|b| (b.mask, b.color)), Some((3, None)));
        m.on = false;
        m.apply(&mut st);
        assert!(st.props.background.is_none());
        let mut c = ColDlg::of(&st, 2.5);
        c.kind = None;
        c.apply(&mut st);
        assert!(st.props.columns.is_none());
    }

    /// The Text Editor tab's buttons and lists, end to end: MTEXT made with them carries the
    /// justification, line spacing, columns, mask, annotative and the formatting codes.
    #[test]
    fn the_text_editor_tab_sets_the_text_and_its_object_properties() {
        use serde_json::json;
        let ctx = egui::Context::default();
        let mut app = CadApp::new(Session::new(), Services::default());
        let frame = |app: &mut CadApp| {
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1200.0, 800.0))), ..Default::default() };
            let mut out = ctx.run_ui(input, |ui| show(app, ui.ctx()));
            out.textures_delta.clear();
        };
        app.start("mtext");
        app.session.input(Input::Point(draftcraft_geom::Vec2::new(0.0, 10.0))).unwrap();
        app.session.input(Input::Point(draftcraft_geom::Vec2::new(40.0, 0.0))).unwrap();
        frame(&mut app);
        ctx.data_mut(|d| {
            let mut st = d.get_temp::<State>(state_id()).unwrap();
            st.fmt.set_text("one\ntwo", &CharFmt::default());
            st.sel = (0, 7);
            st.select = Some((0, 7));
            d.insert_temp(state_id(), st);
        });
        for (id, params) in [
            ("ui.mtext.attach.mc", json!(null)),
            ("ui.mtext.spacing.1.5", json!(null)),
            ("ui.mtext.letters.lower", json!(null)),
            ("ui.mtext.distribute", json!(null)),
            ("ui.mtext.font", json!({ "font": "romans.shx" })),
            ("ui.mtext.color", json!({ "color": "ByLayer" })),
            ("ui.mtext.columns.static", json!(null)),
            ("ui.mtext.annotative", json!(null)),
            ("ui.mtext.height", json!({ "height": f64::NAN })),
            ("ui.mtext.style", json!({ "style": "no such style" })),
        ] {
            app.run(id, params).unwrap();
            frame(&mut app);
        }
        // The Text Editor tab shows what the editor holds.
        let v = app.ribbon_context.text_view.clone().unwrap();
        assert_eq!((v.attach, v.annotative, v.font.as_str(), v.align), (5, true, "romans.shx", Some(ParaAlign::Distributed)));
        assert!(crate::ribbon::lit(&app, "ui.mtext.distribute") && crate::ribbon::lit(&app, "ui.mtext.annotative"));
        // A mask, and a boundary line symbol at the end.
        ctx.data_mut(|d| {
            let mut st = d.get_temp::<State>(state_id()).unwrap();
            MaskDlg { on: true, offset: 1.5, use_background: true, color: draftcraft_color::Color::Index(1) }.apply(&mut st);
            let end = st.fmt.len();
            st.sel = (end, end);
            d.insert_temp(state_id(), st);
        });
        app.run("ui.mtext.symbol.boundary", json!(null)).unwrap();
        frame(&mut app);
        app.run("ui.mtext.ok", json!(null)).unwrap();
        frame(&mut app);
        assert!(app.session.running.is_none(), "MTEXT finished");
        let d = app.session.doc().unwrap();
        let (e, m) = d
            .model
            .iter()
            .find_map(|e| match &e.kind {
                draftcraft_engine::doc::EntityKind::MText(m) => Some((e, m)),
                _ => None,
            })
            .expect("the MTEXT");
        assert_eq!(m.attach, 5);
        assert!((m.line_spacing - 1.0).abs() < 1e-12, "line spacing is the paragraphs', not the text's");
        assert!(m.contents.contains("sm1.5"), "{}", m.contents);
        assert_eq!(m.columns.as_ref().map(|c| (c.kind, c.count)), Some((MTextColumnType::Static, 2)));
        assert_eq!(m.background.as_ref().map(|b| b.mask), Some(3));
        assert!(draftcraft_engine::doc::is_annotative(e));
        for code in ["a.\t", "b.\t", "qd", "\\Fromans.shx;", "\\C256;", "\\U+E100"] {
            assert!(m.contents.contains(code), "{code} in {}", m.contents);
        }
    }

    /// Every Text Editor tab command is a known UI command with a label, and its drop-down
    /// buttons open their lists from the whole button.
    #[test]
    fn every_text_editor_command_is_known() {
        for a in ACTIONS {
            let id = format!("ui.mtext.{a}");
            assert!(crate::menus::is_ui_command(&id), "{id}");
        }
        let tab = crate::ribbon::context::CONTEXT_TABS.iter().find(|t| t.name == crate::ribbon::context::TEXT_EDITOR).unwrap();
        for panel in tab.panels {
            for (_, cmd, _) in crate::ribbon::all_tools(panel) {
                assert!(crate::menus::is_ui_command(cmd), "{cmd}");
                if let Some(btn) = crate::ribbon::split_button(cmd) {
                    assert_eq!(crate::ribbon::default_mode(&btn), crate::ribbon::SplitMode::DropDown, "{cmd}");
                }
            }
        }
    }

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
            props: TextProps::of(&mtext("")),
            props_changed: false,
            annotative: false,
            dialog: None,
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
            props: TextProps::of(&mtext("")),
            props_changed: false,
            annotative: false,
            dialog: None,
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
        assert_eq!(answer(&editor(EditorKind::Line, "HELLO"), &typed("HELLO"), false), None, "unchanged");
        assert_eq!(answer(&editor(EditorKind::Line, "HELLO"), &typed(""), false), None, "an emptied text keeps its value");
        assert_eq!(answer(&editor(EditorKind::Line, "HELLO"), &typed("BYE"), false), Some("BYE".into()));
        assert_eq!(answer(&editor(EditorKind::Line, "A"), &typed("A\nB"), false), Some("A B".into()), "one line");
        assert_eq!(answer(&editor(dim(), "<>"), &typed(""), false), None, "it already shows its value");
        assert_eq!(answer(&editor(dim(), "<> TYP"), &typed(""), false), Some("<>".into()), "an emptied dimension shows its value");
        assert_eq!(answer(&editor(dim(), "<>"), &typed("<>"), false), None);
        assert_eq!(answer(&editor(dim(), "<>"), &typed("<> TYP"), false), Some("<> TYP".into()));
        assert_eq!(answer(&editor(EditorKind::MText, "hi"), &typed("hi"), false), None);
        assert_eq!(answer(&editor(EditorKind::MText, "hi"), &typed("hi"), true), Some("hi".into()), "new object properties go with the text");
        assert_eq!(answer(&editor(EditorKind::Line, "hi"), &typed("hi"), true), None, "one line has none");
        assert_eq!(answer(&editor(EditorKind::NewMText, ""), &typed(""), false), None, "no empty MTEXT");
        assert_eq!(answer(&editor(EditorKind::NewMText, ""), &typed("hi"), false), Some("hi".into()));
    }
}
