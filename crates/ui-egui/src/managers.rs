//! Style and settings dialogs opened from the menus: Linetype Manager, Point Style, Text Style,
//! Table Style, Multileader Style, Page Setup Manager, Plot, Constraint Settings and Named
//! Viewports.
//!
//! Typed or chosen from a menu (no parameters) these commands open their dialog; JSON calls run
//! the command. The dialogs read the drawing and change it only through the same commands
//! (`app.run`), so every change is undoable and scriptable.

use std::sync::atomic::{AtomicU32, Ordering};

use draftcraft_color::Color as DcColor;
use egui::{RichText, Sense, Stroke, vec2};
use serde_json::{Value, json};

use crate::CadApp;
use crate::parametric::expr_field;
use crate::theme::Tokens;

/// The Block Attribute Manager (BATTMAN).
mod battman;
mod dimtabs;
/// Layer Translator, Layer Walk and Geographic Location.
mod layertools;
/// Named Viewports (View > Viewports > Named Viewports...).
mod named_vports;

/// Open the dialog for a typed or menu-invoked command. `None` if `id` has no dialog here or the
/// call carries parameters.
pub fn route(app: &mut CadApp, id: &str, params: &Value) -> Option<Result<Value, String>> {
    if !params.is_null() {
        return None;
    }
    let dialog = match id {
        // Styles, linetype and settings managers reachable from menus or typed commands
        "battman" => "battman",
        "linetype" | "lt" | "ltype" => "linetype",
        "ddptype" | "ptype" => "ptype",
        "style" | "st" => "textstyle",
        "dimstyle" | "dst" | "ddim" | "d" | "dimstyle.dimension" => "dimstyle",
        "tablestyle" | "ts" => "tablestyle",
        "mleaderstyle" | "mls" => "mleaderstyle",
        "pagesetup" => "pagesetup",
        "constraintsettings" | "csettings" => "csettings",
        "vports.named" => "namedvports",
        "laytrans" => "laytrans",
        "laywalk" => "laywalk",
        "geographiclocation" | "geo" => "geo",
        "plot" | "print" => {
            PLOT_GEN.fetch_add(1, Ordering::Relaxed);
            "plot"
        }
        _ => return None,
    };
    app.ui.dialog = Some(dialog.into());
    Some(Ok(Value::Null))
}

/// Show the dialog named `name`; closes it (`open = false`) if it isn't one of these.
pub fn dialog(app: &mut CadApp, ctx: &egui::Context, name: &str, open: &mut bool) {
    let action = match name {
        "battman" => battman::dialog(app, ctx, open),
        "linetype" => linetype(app, ctx, open),
        "ptype" => point_style(app, ctx, open),
        "textstyle" => text_style(app, ctx, open),
        "dimstyle" => dim_style(app, ctx, open),
        "tablestyle" => table_style(app, ctx, open),
        "mleaderstyle" => mleader_style(app, ctx, open),
        "pagesetup" => page_setup(app, ctx, open),
        "csettings" => constraint_settings(app, ctx, open),
        "namedvports" => named_vports::dialog(app, ctx, open),
        "laytrans" => layertools::laytrans(app, ctx, open),
        "laywalk" => layertools::laywalk(app, ctx, open),
        "geo" => layertools::geo(app, ctx, open),
        "plot" => plot(app, ctx, open),
        _ => {
            *open = false;
            None
        }
    };
    if let Some((cmd, p)) = action {
        // Errors are echoed on the command line by `run`.
        let _ = app.run(cmd, p);
    }
}

/// A command to run after the dialog is drawn.
type Action = Option<(&'static str, Value)>;

fn fmt_num(v: f64) -> String {
    let s = format!("{v:.4}");
    if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s }
}

/// A number field that commits on Enter or focus loss.
///
/// `label` is the visible label's widget id (see [`expr_field`]).
fn num_field(ui: &mut egui::Ui, id: impl egui::AsIdSalt, v: f64, label: Option<egui::Id>) -> Option<f64> {
    expr_field(ui, ui.make_persistent_id(id), &fmt_num(v), label).and_then(|t| t.parse::<f64>().ok()).filter(|v| v.is_finite())
}

fn temp<T: Clone + Send + Sync + 'static>(ctx: &egui::Context, id: &str) -> Option<T> {
    ctx.data_mut(|d| d.get_temp::<T>(egui::Id::unique(id)))
}

fn set_temp<T: Clone + Send + Sync + 'static>(ctx: &egui::Context, id: &str, v: T) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique(id), v));
}

/// Forget a stored value, so a finished dialog does not come back on the next frame.
fn clear_temp<T: Clone + Send + Sync + 'static>(ctx: &egui::Context, id: &str) {
    ctx.data_mut(|d| d.remove::<T>(egui::Id::unique(id)));
}

fn no_drawing(ctx: &egui::Context, title: &str, open: &mut bool) {
    egui::Window::new(title).open(open).collapsible(false).resizable(false).show(ctx, |ui| {
        crate::rtl::body(ui, |ui| {
            ui.label("Open a drawing first.");
        })
    });
}

// ---------- Linetype Manager ----------

/// Linetype Manager: current linetype and global scale, loaded linetypes, and load/current actions; returns the command to run after drawing.
fn linetype(app: &mut CadApp, ctx: &egui::Context, open: &mut bool) -> Action {
    let t = Tokens::get();
    let Ok(d) = app.session.doc() else {
        no_drawing(ctx, "Linetype Manager", open);
        return None;
    };
    let current = d.header.str("CELTYPE", "ByLayer");
    let ltscale = d.header.f64("LTSCALE", 1.0);
    let mut rows: Vec<(String, String, Vec<f64>)> =
        vec![("ByLayer".into(), String::new(), Vec::new()), ("ByBlock".into(), String::new(), Vec::new())];
    rows.extend(
        d.linetypes
            .iter()
            .filter(|l| !l.name.eq_ignore_ascii_case("ByLayer") && !l.name.eq_ignore_ascii_case("ByBlock"))
            .map(|l| (l.name.clone(), l.description.clone(), l.pattern.iter().map(|e| e.length).collect())),
    );
    let library: Vec<String> =
        draftcraft_doc::library::standard_linetypes().into_iter().map(|l| l.name).filter(|n| d.linetype(n).is_none()).collect();
    let mut sel = temp::<String>(ctx, "ltmgr_sel").filter(|s| rows.iter().any(|r| r.0.eq_ignore_ascii_case(s))).unwrap_or_else(|| current.clone());
    let mut action = None;
    egui::Window::new("Linetype Manager").open(open).default_size(vec2(520.0, 360.0)).resizable(true).show(ctx, |ui| {
        crate::rtl::body(ui, |ui| {
            ui.horizontal(|ui| {
                craft_ui::ComboBox::from_id_salt("ltmgr_load").selected_text("Load...").width(110.0).show_ui(ui, |ui| {
                    if library.is_empty() {
                        ui.label("Every library linetype is loaded.");
                    } else if ui.selectable_label(false, "All").clicked() {
                        action = Some(("linetype", json!({ "load": "*" })));
                    }
                    for n in &library {
                        if ui.selectable_label(false, n).clicked() {
                            action = Some(("linetype", json!({ "load": n })));
                        }
                    }
                    // The user's own .lin file (where the host has a file picker).
                    if let Some(pick) = app.services.pick_open.as_ref() {
                        ui.separator();
                        if ui.selectable_label(false, "From File...").clicked()
                            && let Some(path) = pick()
                        {
                            action = Some(("linetype", json!({ "load": "*", "file": path })));
                        }
                    }
                });
                let is_current = sel.eq_ignore_ascii_case(&current);
                if ui.add_enabled(!is_current, egui::Button::new("Current")).on_hover_text("Draw new objects with the selected linetype").clicked() {
                    action = Some(("linetype", json!({ "current": sel })));
                }
            });
            ui.label(RichText::new(format!("Current linetype: {current}")).color(t.text_dim));
            ui.separator();
            egui::ScrollArea::vertical().max_height(240.0).auto_shrink([false, true]).show(ui, |ui| {
                crate::rtl::grid(ui, |ui| {
                    egui::Grid::new("ltmgr_grid").striped(true).num_columns(3).spacing(vec2(16.0, 4.0)).show(ui, |ui| {
                        for h in ["Linetype", "Appearance", "Description"] {
                            ui.label(RichText::new(h).strong());
                        }
                        ui.end_row();
                        for (name, desc, pattern) in &rows {
                            let mut label = RichText::new(name);
                            if name.eq_ignore_ascii_case(&current) {
                                label = label.strong();
                            }
                            let r = ui.selectable_label(sel.eq_ignore_ascii_case(name), label);
                            if r.clicked() {
                                sel = name.clone();
                            }
                            if r.double_clicked() {
                                action = Some(("linetype", json!({ "current": name })));
                            }
                            let (rect, _) = ui.allocate_exact_size(vec2(120.0, 14.0), Sense::hover());
                            if !matches!(name.as_str(), "ByLayer" | "ByBlock") {
                                draw_pattern(ui.painter(), rect, pattern, Stroke::new(1.5, t.text));
                            }
                            ui.label(RichText::new(desc).color(t.text_dim));
                            ui.end_row();
                        }
                    })
                });
            });
            ui.separator();
            ui.horizontal(|ui| {
                let label = ui.label("Global scale factor");
                if let Some(v) = num_field(ui, "ltmgr_scale", ltscale, Some(label.id)).filter(|v| *v > 0.0) {
                    action = Some(("ltscale", json!({ "scale": v })));
                }
            });
        })
    });
    set_temp(ctx, "ltmgr_sel", sel);
    action
}

/// A linetype sample: dashes (positive lengths), gaps (negative) and dots (zero), two repeats.
fn draw_pattern(p: &egui::Painter, rect: egui::Rect, pattern: &[f64], stroke: Stroke) {
    let y = rect.center().y;
    let total: f64 = pattern.iter().map(|l| l.abs()).sum();
    if pattern.is_empty() || !total.is_finite() || total <= 0.0 {
        p.line_segment([egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)], stroke);
        return;
    }
    let k = f64::from(rect.width()) / (total * 2.0);
    let mut x = f64::from(rect.left());
    for l in pattern.iter().cycle().take(400) {
        if x >= f64::from(rect.right()) {
            break;
        }
        let len = l.abs() * k;
        if *l > 0.0 {
            let end = (x + len).min(f64::from(rect.right()));
            p.line_segment([egui::pos2(x as f32, y), egui::pos2(end as f32, y)], stroke);
        } else if *l == 0.0 {
            p.circle_filled(egui::pos2(x as f32, y), stroke.width, stroke.color);
        }
        x += len.max(1.0);
    }
}

// ---------- Point Style ----------

/// PDMODE values in dialog order: four rows of five.
const PDMODES: [i64; 20] = [0, 1, 2, 3, 4, 32, 33, 34, 35, 36, 64, 65, 66, 67, 68, 96, 97, 98, 99, 100];

/// The point glyph for a PDMODE, as drawn by the point style tiles.
fn draw_point(p: &egui::Painter, c: egui::Pos2, r: f32, mode: i64, stroke: Stroke) {
    let line = |a: egui::Vec2, b: egui::Vec2| p.line_segment([c + a, c + b], stroke);
    match mode & 7 {
        0 => {
            p.circle_filled(c, stroke.width, stroke.color);
        }
        2 => {
            line(vec2(-r, 0.0), vec2(r, 0.0));
            line(vec2(0.0, -r), vec2(0.0, r));
        }
        3 => {
            line(vec2(-r, -r), vec2(r, r));
            line(vec2(-r, r), vec2(r, -r));
        }
        4 => {
            line(vec2(0.0, 0.0), vec2(0.0, -r));
        }
        _ => {}
    }
    if mode & 32 != 0 {
        p.circle_stroke(c, r * 0.7, stroke);
    }
    if mode & 64 != 0 {
        p.rect_stroke(egui::Rect::from_center_size(c, vec2(r * 1.4, r * 1.4)), 0.0, stroke, egui::StrokeKind::Middle);
    }
}

/// Point Style dialog for the PDMODE/PDSIZE presets; returns the `ddptype` action.
fn point_style(app: &mut CadApp, ctx: &egui::Context, open: &mut bool) -> Action {
    let t = Tokens::get();
    let Ok(d) = app.session.doc() else {
        no_drawing(ctx, "Point Style", open);
        return None;
    };
    let (mode, pdsize) = (d.header.i64("PDMODE", 0), d.header.f64("PDSIZE", 0.0));
    // PDSIZE 0 is 5% of the screen, negative a percentage of the screen, positive drawing units.
    let rel = pdsize <= 0.0;
    let size = if pdsize == 0.0 { 5.0 } else { pdsize.abs() };
    let set = |m: i64, size: f64, rel: bool| Some(("ddptype", json!({ "pdmode": m, "pdsize": if rel { -size } else { size } })));
    let mut action = None;
    egui::Window::new("Point Style").open(open).collapsible(false).resizable(false).show(ctx, |ui| {
        crate::rtl::body(ui, |ui| {
            crate::rtl::grid(ui, |ui| {
                egui::Grid::new("ptype_grid").spacing(vec2(6.0, 6.0)).show(ui, |ui| {
                    for (i, v) in PDMODES.iter().enumerate() {
                        let (rect, r) = ui.allocate_exact_size(vec2(44.0, 36.0), Sense::click());
                        let fill = if *v == mode {
                            t.accent
                        } else if r.hovered() {
                            t.control_hover
                        } else {
                            t.control
                        };
                        ui.painter().rect_filled(rect, 3.0, fill);
                        draw_point(ui.painter(), rect.center(), 9.0, *v, Stroke::new(1.5, t.text));
                        if r.on_hover_text(format!("PDMODE {v}")).clicked() && *v != mode {
                            action = set(*v, size, rel);
                        }
                        if i % 5 == 4 {
                            ui.end_row();
                        }
                    }
                })
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let label = ui.label("Point Size");
                if let Some(v) = num_field(ui, "ptype_size", size, Some(label.id)).filter(|v| *v > 0.0) {
                    action = set(mode, v, rel);
                }
                ui.label(if rel { "%" } else { "units" });
            });
            if ui.radio(rel, "Set Size Relative to Screen").clicked() && !rel {
                action = set(mode, size, true);
            }
            if ui.radio(!rel, "Set Size in Absolute Units").clicked() && rel {
                action = set(mode, size, false);
            }
        })
    });
    action
}

// ---------- Text Style, Table Style and Multileader Style ----------

/// One editable style property.
enum Field {
    Num(&'static str, &'static str, f64),
    Bool(&'static str, &'static str, bool),
    Choice(&'static str, &'static str, String, std::sync::Arc<[String]>),
}

struct Style {
    name: String,
    fields: Vec<Field>,
}

#[derive(Clone)]
enum EditKind {
    New(String),
    Modify(String),
    Override(String),
}

#[derive(Clone)]
struct DimEdit {
    kind: EditKind,
    working: draftcraft_doc::DimStyle,
    tab: usize,
}

/// Commit a style edit (Modify/New) by sending the staged fields through the `dimstyle` command.
pub fn commit_style_edit(app: &mut CadApp, working: &draftcraft_doc::DimStyle) {
    let v = serde_json::to_value(working).unwrap_or(json!({}));
    if let Some(mut o) = v.as_object().cloned() {
        o.remove("name");
        let mut body = o;
        body.insert("name".into(), json!(working.name.clone()));
        body.insert("current".into(), json!(false));
        let _ = app.run("dimstyle", serde_json::Value::Object(body));
    }
}

/// Commit an Override edit: compare original and staged and SETVAR changed DIM* variables.
pub fn commit_override_edit(app: &mut CadApp, original: &draftcraft_doc::DimStyle, working: &draftcraft_doc::DimStyle) {
    let a = serde_json::to_value(original).unwrap_or(json!({}));
    let b = serde_json::to_value(working).unwrap_or(json!({}));
    if let (Some(ao), Some(bo)) = (a.as_object(), b.as_object()) {
        for (k, vb) in bo {
            if k == "name" {
                continue;
            }
            if let Some(va) = ao.get(k)
                && va != vb
                && let Some(var) = dim_field_to_var(k)
            {
                let _ = app.run("setvar", json!({ "name": var, "value": vb.clone() }));
            }
        }
    }
}

// ---------- Dimension Style ----------

/// Built-in arrowhead names the renderer accepts (DIMBLK/DIMBLK1/2 and DIMLDRBLK).
fn arrow_choices() -> Vec<&'static str> {
    // Use canonical parser names (case-insensitive); "" = closed filled
    vec![
        "closedfilled",
        "closedblank",
        "closed",
        "dot",
        "dotsmall",
        "dotblank",
        "oblique",
        "archtick",
        "open",
        "open90",
        "open30",
        "origin",
        "origin2",
        "small",
        "boxfilled",
        "boxblank",
        "datumfilled",
        "datumblank",
        "none",
    ]
}

/// Reverse map: style field name → DIM* variable.
fn dim_field_to_var(field: &str) -> Option<&'static str> {
    for (var, f) in draftcraft_doc::DIMVARS {
        if *f == field {
            return Some(var);
        }
    }
    None
}

/// Colour picker for ByLayer, ByBlock or ACI index.
fn color_picker(ui: &mut egui::Ui, label: &str, cur: &DcColor) -> Option<DcColor> {
    ui.label(label);
    let mut change: Option<DcColor> = None;
    let kind_index = matches!(cur, DcColor::Index(_));
    let kind_bylayer = matches!(cur, DcColor::ByLayer);
    let kind_byblock = matches!(cur, DcColor::ByBlock);
    ui.horizontal(|ui| {
        if ui.radio(kind_bylayer, "ByLayer").clicked() {
            change = Some(DcColor::ByLayer);
        }
        if ui.radio(kind_byblock, "ByBlock").clicked() {
            change = Some(DcColor::ByBlock);
        }
        if ui.radio(kind_index, "Index").clicked() {
            let aci = match cur {
                DcColor::Index(i) if *i > 0 => *i,
                _ => 7,
            };
            change = Some(DcColor::Index(aci));
        }
    });
    // Number for ACI
    let mut idx = match change.as_ref().unwrap_or(cur) {
        DcColor::Index(i) => *i as f64,
        _ => 7.0,
    };
    if ui.add_enabled(matches!(change.as_ref().unwrap_or(cur), DcColor::Index(_)), egui::DragValue::new(&mut idx)).changed() {
        if !idx.is_finite() {
            idx = 7.0;
        }
        idx = idx.clamp(1.0, 255.0);
        change = Some(DcColor::Index(idx.round() as u8));
    }
    change
}

/// Linetype picker that offers ByLayer and ByBlock plus loaded linetypes; empty string = ByBlock.
fn linetype_picker(ui: &mut egui::Ui, id: impl egui::AsIdSalt, label: &str, cur: &str, choices: &[String]) -> Option<String> {
    ui.label(label);
    let mut pick = None;
    craft_ui::ComboBox::from_id_salt(id).selected_text(if cur.is_empty() { "(ByBlock)" } else { cur }).show_ui(ui, |ui| {
        if ui.selectable_label(cur.is_empty(), "(ByBlock)").clicked() {
            pick = Some(String::new());
        }
        if ui.selectable_label(cur.eq_ignore_ascii_case("ByLayer"), "ByLayer").clicked() {
            pick = Some("ByLayer".into());
        }
        for n in choices {
            if ui.selectable_label(n.eq_ignore_ascii_case(cur), n).clicked() {
                pick = Some(n.clone());
            }
        }
    });
    pick
}

/// DraftCraft lineweight codes offered in UI pickers.
const LWEIGHTS: &[i64] = &[-1, -2, -3, 0, 5, 9, 13, 15, 18, 20, 25, 30, 35, 40, 50, 53, 60, 70, 80, 90, 100, 106, 120, 140, 158, 200, 211];

fn lweight_name(code: i64) -> String {
    match code {
        -1 => "ByLayer".into(),
        -2 => "ByBlock".into(),
        -3 => "Default".into(),
        0 => "0.00 mm".into(),
        n => format!("{:.2} mm", (n as f64) / 100.0),
    }
}

/// Draw a small live preview of the selected dimension style.
fn dimstyle_preview(ui: &mut egui::Ui, st: &draftcraft_doc::DimStyle) {
    use draftcraft_geom::{Vec2, Vec3};
    let (r, _) = ui.allocate_exact_size(vec2(260.0, 120.0), Sense::hover());
    let p = ui.painter().with_clip_rect(r);
    let t = Tokens::get();
    // Sample linear dimension along X between (10, 50) and (210, 50)
    let p13 = Vec3::new(10.0, 50.0, 0.0);
    let p14 = Vec3::new(210.0, 50.0, 0.0);
    // Place the dimension line above
    let defpt = Vec3::new(110.0, 80.0, 0.0);
    let dm = draftcraft_doc::Dimension {
        kind: draftcraft_doc::DimKind::Linear { rotation: 0.0 },
        defpt,
        text_mid: defpt,
        p13,
        p14,
        p15: Vec3::ZERO,
        p16: Vec3::ZERO,
        text: "<>".into(),
        style: st.name.clone(),
        measurement: 0.0,
        text_rotation: 0.0,
        user_text_pos: false,
        block: None,
        insertion_point: Vec3::ZERO,
        overrides: serde_json::Map::new(),
        assoc: Vec::new(),
        marks: Default::default(),
    };
    let k = 1.0; // drawing scale is abstract in this preview
    let g = draftcraft_render::dimension_geometry(&dm, st, k);
    // Fit into the available rect with small margins
    let mut all = draftcraft_geom::Bounds2::EMPTY;
    for seg in &g.lines {
        for v in seg {
            all.add(*v);
        }
    }
    for tri in &g.fills {
        for v in tri {
            all.add(*v);
        }
    }
    if all.is_empty() {
        return;
    }
    let margin = 8.0;
    let sx = ((r.width() - 2.0 * margin) / (all.width().max(1.0) as f32)) as f64;
    let sy = ((r.height() - 2.0 * margin) / (all.height().max(1.0) as f32)) as f64;
    let s = sx.min(sy).max(0.5);
    let to_screen = |v: Vec2| -> egui::Pos2 {
        let x = (v.x - all.min.x) * s + margin as f64 + r.left() as f64;
        let y = (v.y - all.min.y) * s + margin as f64 + r.top() as f64;
        egui::pos2(x as f32, y as f32)
    };
    // Filled triangles
    for tri in &g.fills {
        if tri.len() == 3 {
            let pts: Vec<egui::Pos2> = tri.iter().copied().map(to_screen).collect();
            p.add(egui::Shape::convex_polygon(pts, t.text, Stroke::NONE));
        }
    }
    // Lines
    let stroke = Stroke::new(1.5, t.text);
    for seg in &g.lines {
        let pts: Vec<egui::Pos2> = seg.iter().copied().map(to_screen).collect();
        p.add(egui::Shape::line(pts, stroke));
    }
    // Text (approximate): center at g.text_pos
    if let Some(val) = (!g.value.is_empty()).then_some(g.value.clone()) {
        let tp = to_screen(g.text_pos);
        p.text(tp, egui::Align2::CENTER_CENTER, val, egui::FontId::proportional(12.0), t.text);
    }
}

/// Dimension Style Manager: list of styles, editing across tabs, set current, new/rename/delete, compare and live preview.
fn dim_style(app: &mut CadApp, ctx: &egui::Context, open: &mut bool) -> Action {
    let t = Tokens::get();
    let Ok(d) = app.session.doc() else {
        no_drawing(ctx, "Dimension Style", open);
        return None;
    };
    // Input/state
    let current = d.header.str("DIMSTYLE", "Standard");
    let mut styles: Vec<draftcraft_doc::DimStyle> = d.dim_styles.clone();
    if styles.is_empty() {
        styles.push(draftcraft_doc::DimStyle::default());
    }
    let sel_key = "dimstyle_sel";
    let cmp_key = "dimstyle_cmp";
    let new_key = "dimstyle_new";
    let tab_key = "dimstyle_tab";
    let edit_key = "dimstyle_edit";
    let mut sel = temp::<String>(ctx, sel_key).filter(|s| styles.iter().any(|x| x.name == *s)).unwrap_or_else(|| current.clone());
    let mut cmp_with = temp::<String>(ctx, cmp_key).unwrap_or_default();
    let mut new_name = temp::<String>(ctx, new_key).unwrap_or_default();
    let mut tab: usize = temp::<usize>(ctx, tab_key).unwrap_or(0);
    let mut staged: Option<DimEdit> = temp::<DimEdit>(ctx, edit_key);
    let mut action: Action = None;
    let lists = dimtabs::Lists {
        linetypes: std::iter::once("ByLayer".to_string()).chain(d.linetypes.iter().map(|l| l.name.clone())).collect(),
        text_styles: d.text_styles.iter().map(|s| s.name.clone()).collect(),
    };
    // The selected dimensions, which "Apply to Selected Dimensions" gives the style.
    let picked: Vec<String> = app
        .session
        .selection()
        .into_iter()
        .filter(|h| d.entity(*h).is_some_and(|e| matches!(e.kind, draftcraft_doc::EntityKind::Dimension(_))))
        .map(|h| h.hex())
        .collect();

    // Build UI
    egui::Window::new("Dimension Style").open(open).default_size(vec2(720.0, 480.0)).resizable(true).show(ctx, |ui| {
        ui.label(RichText::new(format!("Current style: {current}")).color(t.text_dim));
        ui.separator();
        ui.columns(2, |cols| {
            let [left, right] = cols else { return };
            // Left: list and actions
            left.label(RichText::new("Styles").strong());
            egui::ScrollArea::vertical().id_salt(("dimstyle", "list")).max_height(220.0).auto_shrink([false, true]).show(left, |ui| {
                for s in &styles {
                    let mut label = RichText::new(&s.name);
                    if s.name.eq_ignore_ascii_case(&current) {
                        label = label.strong();
                    }
                    if ui.selectable_label(s.name == sel, label).clicked() {
                        sel = s.name.clone();
                    }
                }
            });
            left.horizontal(|ui| {
                let is_current = sel.eq_ignore_ascii_case(&current);
                if ui.add_enabled(!is_current, egui::Button::new("Set Current")).clicked() {
                    action = Some(("dimstyle.current", json!({ "name": sel })));
                }
                if ui.add_enabled(!sel.eq_ignore_ascii_case("Standard"), egui::Button::new("Delete")).clicked() {
                    action = Some(("dimstyle.delete", json!({ "name": sel })));
                }
            });
            // Assign the style: the selected dimensions take it and are redrawn from it.
            let apply = left
                .add_enabled(!picked.is_empty(), egui::Button::new(crate::tl!("Apply to Selected Dimensions")))
                .on_hover_text(crate::tl!("The selected dimensions take this style and show its units"))
                .on_disabled_hover_text(crate::tl!("Select dimensions in the drawing first"));
            if apply.clicked() {
                action = Some(("dimstyle.update", json!({ "name": sel, "handles": picked })));
            }
            left.horizontal(|ui| {
                // New (buffered from selected style)
                ui.add(egui::TextEdit::singleline(&mut new_name).hint_text("New style name").desired_width(150.0)).on_hover_text("New style name");
                let name = new_name.trim().to_string();
                let ok = !name.is_empty() && !styles.iter().any(|s| s.name.eq_ignore_ascii_case(&name));
                if ui.add_enabled(ok, egui::Button::new("New…")).clicked() {
                    let mut w = styles.iter().find(|s| s.name == sel).cloned().unwrap_or_default();
                    w.name = name.clone();
                    staged = Some(DimEdit { kind: EditKind::New(name.clone()), working: w, tab: 0 });
                    new_name.clear();
                }
            });
            left.horizontal(|ui| {
                if ui.button("Modify…").clicked()
                    && let Some(cur) = styles.iter().find(|s| s.name == sel).cloned()
                {
                    staged = Some(DimEdit { kind: EditKind::Modify(sel.clone()), working: cur, tab: 0 });
                }
            });
            left.horizontal(|ui| {
                if ui.button("Override…").clicked()
                    && let Some(cur) = styles.iter().find(|s| s.name == sel).cloned()
                {
                    staged = Some(DimEdit { kind: EditKind::Override(sel.clone()), working: cur, tab: 0 });
                }
            });
            left.horizontal(|ui| {
                // Rename
                let mut rename_to = String::new();
                let edited = expr_field(ui, ui.make_persistent_id(("dimstyle", "rename_to")), "", None);
                if edited.is_some() {
                    rename_to = edited.unwrap_or_default();
                }
                let allow = !sel.eq_ignore_ascii_case("Standard") && !rename_to.trim().is_empty();
                if ui.add_enabled(allow, egui::Button::new("Rename to")).clicked() {
                    action = Some(("dimstyle.rename", json!({ "from": sel, "to": rename_to.trim() })));
                    sel = rename_to.trim().to_string();
                }
            });

            // Right: tabs, properties and live preview
            right.label(RichText::new(format!("Properties of {sel}")).strong());
            // Tab bar
            let tabs = ["Lines", "Symbols & Arrows", "Text", "Fit", "Primary Units", "Alternate Units", "Tolerances", "Compare", "Preview"];
            right.horizontal_wrapped(|ui| {
                for (i, label) in tabs.iter().enumerate() {
                    let on = tab == i;
                    if ui.selectable_label(on, *label).clicked() {
                        tab = i;
                    }
                }
            });
            right.separator();
            let Some(cur) = styles.iter().find(|s| s.name == sel).cloned() else { return };
            match tab {
                // Lines, Symbols & Arrows, Text, Fit, Primary Units, Alternate Units, Tolerances:
                // edited on a copy, and what changed goes to the style.
                0..dimtabs::EDIT_TABS => {
                    let mut w = cur.clone();
                    egui::ScrollArea::vertical().id_salt(("dimstyle", "tab")).max_height(360.0).auto_shrink([false, true]).show(right, |ui| {
                        dimtabs::tab(ui, tab, &mut w, "dimstyle", &lists);
                    });
                    let mut body = dimtabs::changes(&cur, &w);
                    if !body.is_empty() {
                        body.insert("name".into(), json!(sel));
                        body.insert("current".into(), json!(false));
                        action = Some(("dimstyle", Value::Object(body)));
                    }
                }
                // Compare
                7 => {
                    right.horizontal(|ui| {
                        ui.label("Compare with");
                        let mut pick = None;
                        craft_ui::ComboBox::from_id_salt(("dimstyle", "compare"))
                            .selected_text(if cmp_with.is_empty() { "(none)" } else { cmp_with.as_str() })
                            .show_ui(ui, |ui| {
                                if ui.selectable_label(cmp_with.is_empty(), "(none)").clicked() {
                                    pick = Some(String::new());
                                }
                                for s in &styles {
                                    if s.name != sel && ui.selectable_label(cmp_with == s.name, &s.name).clicked() {
                                        pick = Some(s.name.clone());
                                    }
                                }
                            });
                        if let Some(v) = pick {
                            cmp_with = v;
                        }
                    });
                    right.separator();
                    if let Some(other) = styles.iter().find(|s| s.name == cmp_with) {
                        // Compare JSON of the two styles, list differing fields
                        let a = serde_json::to_value(&cur).unwrap_or(json!({}));
                        let b = serde_json::to_value(other).unwrap_or(json!({}));
                        let mut diffs: Vec<(String, String, String)> = Vec::new();
                        if let (Some(ao), Some(bo)) = (a.as_object(), b.as_object()) {
                            for (k, va) in ao {
                                if k == "name" {
                                    continue;
                                }
                                if let Some(vb) = bo.get(k)
                                    && va != vb
                                {
                                    diffs.push((k.clone(), va.to_string().chars().take(40).collect(), vb.to_string().chars().take(40).collect()));
                                }
                            }
                        }
                        egui::ScrollArea::vertical().max_height(220.0).show(right, |ui| {
                            egui::Grid::new(("dimstyle", "diffs")).num_columns(3).striped(true).show(ui, |ui| {
                                ui.label(RichText::new("Field").strong());
                                ui.label(RichText::new(sel.clone()).strong());
                                ui.label(RichText::new(cmp_with.clone()).strong());
                                ui.end_row();
                                for (k, va, vb) in diffs {
                                    ui.label(k);
                                    ui.label(va);
                                    ui.label(vb);
                                    ui.end_row();
                                }
                            });
                        });
                    } else {
                        right.label("Pick another style to compare.");
                    }
                }
                // Preview
                _ => {
                    dimstyle_preview(right, &cur);
                }
            }
        });
    });
    set_temp(ctx, sel_key, sel.clone());
    set_temp(ctx, cmp_key, cmp_with);
    set_temp(ctx, new_key, new_name);
    set_temp(ctx, tab_key, tab);
    // Staged edit dialog
    if let Some(mut ed) = staged.clone() {
        let title = match &ed.kind {
            EditKind::New(n) => format!("New Dimension Style: {n}"),
            EditKind::Modify(n) => format!("Modify Dimension Style: {n}"),
            EditKind::Override(n) => format!("Override From Style: {n}"),
        };
        let mut ok = false;
        let mut cancel = false;
        egui::Window::new(title).collapsible(false).resizable(true).show(ctx, |ui| {
            // tabs
            let tabs = ["Lines", "Symbols & Arrows", "Text", "Fit", "Primary Units", "Alternate Units", "Tolerances", "Preview"];
            ui.horizontal_wrapped(|ui| {
                for (i, label) in tabs.iter().enumerate() {
                    if ui.selectable_label(ed.tab == i, *label).clicked() {
                        ed.tab = i;
                    }
                }
            });
            ui.separator();
            if ed.tab < dimtabs::EDIT_TABS {
                egui::ScrollArea::vertical().id_salt(("dimstyle_edit", "tab")).max_height(420.0).auto_shrink([false, true]).show(ui, |ui| {
                    dimtabs::tab(ui, ed.tab, &mut ed.working, "dimstyle_edit", &lists);
                });
            } else {
                dimstyle_preview(ui, &ed.working);
            }
            ui.separator();
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                cancel = ui.button("Cancel").clicked();
                ok = ui.button("OK").clicked();
            });
        });
        if ok {
            match &ed.kind {
                EditKind::New(_) | EditKind::Modify(_) => {
                    commit_style_edit(app, &ed.working);
                    app.session.echo("Style changes applied.");
                }
                EditKind::Override(base_name) => {
                    if let Some(orig) = d.dim_style(base_name).cloned() {
                        commit_override_edit(app, &orig, &ed.working);
                        app.session.echo("Dimension variables set from staged overrides.");
                    }
                }
            }
            clear_temp::<DimEdit>(ctx, edit_key);
        } else if cancel {
            app.session.echo("Edit cancelled.");
            clear_temp::<DimEdit>(ctx, edit_key);
        } else {
            set_temp(ctx, edit_key, ed);
        }
    }
    // After a "New (from selected)", if the new style exists and the source was not current, copy fields
    if let Some((cmd, p)) = &action {
        // Run the immediate action; the dialog will re-open next frame
        return Some((*cmd, p.clone()));
    }
    None
}

fn text_style(app: &mut CadApp, ctx: &egui::Context, open: &mut bool) -> Action {
    let Ok(d) = app.session.doc() else {
        no_drawing(ctx, "Text Style", open);
        return None;
    };
    let fonts = style_fonts(ctx, d);
    let mut styles: Vec<Style> = d
        .text_styles
        .iter()
        .map(|s| Style {
            name: s.name.clone(),
            fields: vec![
                Field::Choice("font", "Font", s.font.clone(), std::sync::Arc::clone(&fonts)),
                Field::Num("height", "Height (0 = ask)", s.height),
                Field::Num("widthFactor", "Width factor", s.width_factor),
                Field::Bool("backwards", "Backwards", s.backwards),
                Field::Bool("upsideDown", "Upside down", s.upside_down),
            ],
        })
        .collect();
    if styles.is_empty() {
        let s = draftcraft_doc::TextStyle::default();
        styles.push(Style { name: s.name, fields: Vec::new() });
    }
    let current = d.header.str("TEXTSTYLE", "Standard");
    let action = style_manager(ctx, open, "Text Style", "style", &current, &styles);
    if !*open {
        // Closed: the next time it opens, it looks for fonts again.
        clear_temp::<(u64, std::sync::Arc<[String]>)>(ctx, INSTALLED_FONTS);
        clear_temp::<String>(ctx, "style_font_filter");
    }
    action
}

/// Where the Text Style dialog keeps the fonts it found while it is open, with the frame it was
/// last drawn in.
const INSTALLED_FONTS: &str = "textstyle_fonts";

/// The fonts the Text Style dialog offers: DraftCraft's stroke font, the TrueType fonts found
/// (by the file name a style stores) and the SHX fonts found, then any other font the drawing's
/// styles name, so each style's own font is in the list. The fonts found are kept while the
/// dialog stays open; one that was closed, however, looks again.
fn style_fonts(ctx: &egui::Context, d: &draftcraft_doc::Drawing) -> std::sync::Arc<[String]> {
    let frame = ctx.cumulative_frame_nr();
    let kept = temp::<(u64, std::sync::Arc<[String]>)>(ctx, INSTALLED_FONTS).filter(|(seen, _)| frame <= seen.saturating_add(1)).map(|(_, f)| f);
    let installed = kept.unwrap_or_else(|| installed_fonts().into());
    set_temp(ctx, INSTALLED_FONTS, (frame, std::sync::Arc::clone(&installed)));
    font_list(&installed, d.text_styles.iter().map(|s| s.font.as_str()))
}

/// A drop-down of more entries than this has a box to filter them (the Text Style dialog's fonts).
const FILTERED_LIST: usize = 20;

/// DraftCraft's stroke font, then the TrueType and SHX fonts found on this computer.
fn installed_fonts() -> Vec<String> {
    let mut out = vec![draftcraft_fonts::BUILTIN_FONT.to_string()];
    out.extend(draftcraft_fonts::ttf::installed().into_iter().map(|f| f.name));
    out.extend(draftcraft_fonts::shx::installed().into_iter().map(|n| format!("{n}.shx")));
    out
}

/// `installed` followed by the fonts `used` that it lacks, each once whatever its case, without
/// empty names.
fn font_list<'a>(installed: &'a [String], used: impl IntoIterator<Item = &'a str>) -> std::sync::Arc<[String]> {
    let mut seen = std::collections::HashSet::new();
    installed
        .iter()
        .map(String::as_str)
        .chain(used)
        .map(str::trim)
        .filter(|f| !f.is_empty() && seen.insert(f.to_lowercase()))
        .map(str::to_string)
        .collect()
}

fn table_style(app: &mut CadApp, ctx: &egui::Context, open: &mut bool) -> Action {
    let Ok(d) = app.session.doc() else {
        no_drawing(ctx, "Table Style", open);
        return None;
    };
    let mut styles: Vec<Style> = d
        .table_styles
        .iter()
        .map(|s| Style {
            name: s.name.clone(),
            fields: vec![
                Field::Num("textHeight", "Text height", s.text_height),
                Field::Num("margin", "Cell margin", s.margin),
                Field::Bool("title", "Title row", s.title),
                Field::Bool("header", "Header row", s.header),
            ],
        })
        .collect();
    if styles.is_empty() {
        let s = draftcraft_doc::TableStyle::default();
        styles.push(Style { name: s.name, fields: Vec::new() });
    }
    let current = d.header.str("CTABLESTYLE", "Standard");
    style_manager(ctx, open, "Table Style", "tablestyle", &current, &styles)
}

fn mleader_style(app: &mut CadApp, ctx: &egui::Context, open: &mut bool) -> Action {
    let Ok(d) = app.session.doc() else {
        no_drawing(ctx, "Multileader Style", open);
        return None;
    };
    // One list shared by every row: a copy per style multiplied the two counts.
    let text_styles: std::sync::Arc<[String]> = d.text_styles.iter().map(|s| s.name.clone()).collect();
    let mut styles: Vec<Style> = d
        .mleader_styles
        .iter()
        .map(|s| Style {
            name: s.name.clone(),
            fields: vec![
                Field::Num("arrowSize", "Arrowhead size", s.arrow_size),
                Field::Num("textHeight", "Text height", s.text_height),
                Field::Num("landingGap", "Landing gap", s.landing_gap),
                Field::Num("dogleg", "Landing length", s.dogleg),
                Field::Choice("textStyle", "Text style", s.text_style.clone(), std::sync::Arc::clone(&text_styles)),
            ],
        })
        .collect();
    if styles.is_empty() {
        let s = draftcraft_doc::MLeaderStyle::default();
        styles.push(Style { name: s.name, fields: Vec::new() });
    }
    let current = d.header.str("CMLEADERSTYLE", "Standard");
    style_manager(ctx, open, "Multileader Style", "mleaderstyle", &current, &styles)
}

/// A style list (set current, new) beside the selected style's properties. `cmd` takes
/// `{name, <field>: value, current?}`.
fn style_manager(ctx: &egui::Context, open: &mut bool, title: &str, cmd: &'static str, current: &str, styles: &[Style]) -> Action {
    let t = Tokens::get();
    let sel_key = format!("{cmd}_sel");
    let new_key = format!("{cmd}_new");
    let mut sel = temp::<String>(ctx, &sel_key).filter(|s| styles.iter().any(|x| x.name == *s)).unwrap_or_else(|| current.to_string());
    let mut new_name = temp::<String>(ctx, &new_key).unwrap_or_default();
    let mut action = None;
    egui::Window::new(title).open(open).default_size(vec2(520.0, 280.0)).resizable(true).show(ctx, |ui| {
        crate::rtl::body(ui, |ui| {
            ui.label(RichText::new(format!("Current style: {current}")).color(t.text_dim));
            ui.separator();
            ui.columns(2, |cols| {
                let [left, right] = cols else { return };
                left.label(RichText::new("Styles").strong());
                egui::ScrollArea::vertical().id_salt((cmd, "list")).max_height(160.0).auto_shrink([false, true]).show(left, |ui| {
                    for s in styles {
                        let mut label = RichText::new(&s.name);
                        if s.name.eq_ignore_ascii_case(current) {
                            label = label.strong();
                        }
                        if ui.selectable_label(s.name == sel, label).clicked() {
                            sel = s.name.clone();
                        }
                    }
                });
                if left.add_enabled(!sel.eq_ignore_ascii_case(current), egui::Button::new("Set Current")).clicked() {
                    action = Some((cmd, json!({ "name": sel })));
                }
                left.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut new_name).hint_text("New style name").desired_width(120.0))
                        .on_hover_text("New style name");
                    let name = new_name.trim().to_string();
                    let ok = !name.is_empty() && !styles.iter().any(|s| s.name.eq_ignore_ascii_case(&name));
                    if ui.add_enabled(ok, egui::Button::new("New")).clicked() {
                        action = Some((cmd, json!({ "name": name, "current": false })));
                        sel = name;
                        new_name.clear();
                    }
                });
                right.label(RichText::new(format!("Properties of {sel}")).strong());
                let Some(style) = styles.iter().find(|s| s.name == sel) else { return };
                crate::rtl::grid(right, |right| {
                    egui::Grid::new((cmd, "props")).num_columns(2).spacing(vec2(10.0, 6.0)).show(right, |ui| {
                        for f in &style.fields {
                            let change = match f {
                                Field::Num(key, label, v) => {
                                    let field_label = ui.label(crate::i18n::t(label));
                                    num_field(ui, (cmd, &style.name, *key), *v, Some(field_label.id)).filter(|v| *v >= 0.0).map(|v| (*key, json!(v)))
                                }
                                Field::Bool(key, label, v) => {
                                    ui.label("");
                                    let mut b = *v;
                                    ui.checkbox(&mut b, crate::i18n::t(label)).changed().then(|| (*key, json!(b)))
                                }
                                Field::Choice(key, label, v, choices) => {
                                    let label = crate::i18n::t(label);
                                    ui.label(label);
                                    let mut picked = None;
                                    // A long list (fonts) has a box that narrows it to the entries
                                    // holding what is typed, whatever its case.
                                    let filter_key = format!("{cmd}_{key}_filter");
                                    craft_ui::ComboBox::from_id_salt((cmd, *key))
                                        .selected_text(v.as_str())
                                        .show_ui(ui, |ui| {
                                            let mut filter = String::new();
                                            if choices.len() > FILTERED_LIST {
                                                filter = temp::<String>(ctx, &filter_key).unwrap_or_default();
                                                let edit = ui.add(egui::TextEdit::singleline(&mut filter).hint_text(crate::i18n::t("Search")));
                                                if ui.memory(|m| m.focused().is_none()) {
                                                    edit.request_focus();
                                                }
                                                set_temp(ctx, &filter_key, filter.clone());
                                            }
                                            let filter = filter.trim().to_lowercase();
                                            for c in choices.iter().filter(|c| filter.is_empty() || c.to_lowercase().contains(&filter)) {
                                                // Font file names are the same font whatever their case.
                                                let same = c.eq_ignore_ascii_case(v);
                                                if ui.selectable_label(same, c).clicked() && !same {
                                                    picked = Some(c.clone());
                                                }
                                            }
                                        })
                                        .response
                                        .accessible_name(label);
                                    picked.map(|c| (*key, json!(c)))
                                }
                            };
                            if let Some((key, v)) = change {
                                action = Some((cmd, json!({ "name": style.name, key: v, "current": false })));
                            }
                            ui.end_row();
                        }
                    })
                });
            });
        })
    });
    set_temp(ctx, &sel_key, sel);
    set_temp(ctx, &new_key, new_name);
    action
}

// ---------- Page Setup Manager ----------

/// Page Setup Manager over layouts sorted by tab order; returns the selected setup command.
fn page_setup(app: &mut CadApp, ctx: &egui::Context, open: &mut bool) -> Action {
    let t = Tokens::get();
    let Ok(d) = app.session.doc() else {
        no_drawing(ctx, "Page Setup Manager", open);
        return None;
    };
    let mut layouts: Vec<(u32, String, draftcraft_doc::PageSetup)> =
        d.layouts.iter().map(|l| (l.tab_order, l.name.clone(), l.page.clone())).collect();
    layouts.sort_by_key(|l| l.0);
    let shown = app.session.layout_space().layout().map(str::to_string);
    let mut sel = temp::<String>(ctx, "pagesetup_sel")
        .filter(|s| layouts.iter().any(|l| l.1 == *s))
        .or(shown)
        .or_else(|| layouts.first().map(|l| l.1.clone()))
        .unwrap_or_default();
    let (mut action, mut pick) = (None, false);
    let choices = PageChoices::new(ctx, d);
    egui::Window::new("Page Setup Manager").open(open).default_size(vec2(560.0, 300.0)).resizable(true).show(ctx, |ui| {
        crate::rtl::body(ui, |ui| {
            if layouts.is_empty() {
                ui.label("This drawing has no layouts.");
                return;
            }
            ui.columns(2, |cols| {
                let [left, right] = cols else { return };
                left.label(RichText::new("Layouts").strong());
                egui::ScrollArea::vertical().id_salt("pagesetup_list").max_height(200.0).auto_shrink([false, true]).show(left, |ui| {
                    for (_, name, _) in &layouts {
                        if ui.selectable_label(*name == sel, name).clicked() {
                            sel = name.clone();
                        }
                    }
                });
                let Some((_, name, page)) = layouts.iter().find(|l| l.1 == sel) else { return };
                right.label(RichText::new(format!("Page setup of {name}")).strong());
                // A layout plots its sheet, its extents, the display or a window, as AutoCAD's do.
                let rows = PageRows { areas: LAYOUT_AREAS, scale: true };
                let (mut center, mut offset) = (page.center, page.plot_offset_mm);
                let placement = Placement::of_layout(page, &choices);
                crate::rtl::grid(right, |right| {
                    egui::Grid::new("pagesetup_grid").num_columns(2).spacing(vec2(10.0, 6.0)).show(right, |ui| {
                        let placement = Some((&mut center, &mut offset, placement));
                        match page_rows(ui, egui::Id::unique(("pagesetup", name)), page, &rows, &choices, placement) {
                            // Window with no window saved yet: pick one, as AutoCAD asks for it.
                            Some(("plotArea", v)) if v == json!("window") && saved_window(page).is_none() => pick = true,
                            Some((k, v)) => action = Some(("pagesetup", json!({ "layout": name, k: v }))),
                            None => {}
                        }
                        if page.plot_area == "window" {
                            ui.label("Window");
                            ui.horizontal(|ui| {
                                let [x1, y1, x2, y2] = page.plot_window;
                                ui.label(format!("{}, {} – {}, {}", fmt_num(x1), fmt_num(y1), fmt_num(x2), fmt_num(y2)));
                                pick |= ui.button("Window <").on_hover_text("Pick the window's corners in the drawing").clicked();
                            });
                            ui.end_row();
                        }
                    })
                });
                if action.is_none() && !pick {
                    if center != page.center {
                        action = Some(("pagesetup", json!({ "layout": name, "center": center })));
                    } else if offset != page.plot_offset_mm
                        && offset.iter().all(|v| v.is_finite() && v.abs() <= draftcraft_render::paper::MAX_PLOT_OFFSET_MM)
                    {
                        action = Some(("pagesetup", json!({ "layout": name, "offset": offset })));
                    }
                }
                let (w, h) = if page.landscape { (page.height_mm, page.width_mm) } else { (page.width_mm, page.height_mm) };
                right.label(RichText::new(format!("{w:.1} × {h:.1} mm")).color(t.text_dim));
            });
        })
    });
    if pick && !sel.is_empty() {
        // The dialog comes back once the window is picked, in paper space on the layout
        // (`plot_window_resume`).
        set_temp(ctx, PICKING_PAGE_WINDOW, Some(sel.clone()));
        set_temp(ctx, "pagesetup_sel", sel.clone());
        *open = false;
        start_window_pick(app, &sel);
        return action;
    }
    set_temp(ctx, "pagesetup_sel", sel);
    action
}

/// The plot areas a layout plots (AutoCAD's: a layout has no Limits).
const LAYOUT_AREAS: &[&str] = &["layout", "extents", "display", "window"];

/// Set to the layout whose page setup window PLOTWINDOW picks (the Page Setup Manager's
/// "Window <").
const PICKING_PAGE_WINDOW: &str = "pagesetup_picking_window";

/// A page setup's saved window, when it has one with a width and a height.
fn saved_window(page: &draftcraft_doc::PageSetup) -> Option<draftcraft_geom::Bounds2> {
    draftcraft_render::paper::saved_plot(&draftcraft_doc::PageSetup { plot_area: "window".into(), ..page.clone() }).window
}

/// What a dialog's "Plot offset" rows can change for a plot, as AutoCAD's Plot dialog enables
/// them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Placement {
    /// "Center the plot", or the X and Y offsets when it is off: model space, and a layout's
    /// extents, display or window.
    CenterOrOffset,
    /// The X and Y offsets only: a layout's Layout plot area, which AutoCAD never centres; the
    /// offsets move its sheet.
    OffsetOnly,
    /// Neither: an SVG device draws a layout's sheet, or model space centred.
    Fixed,
}

impl Placement {
    /// The rows for a plot of model space (`layout` false) or a layout with `page`.
    fn of(page: &draftcraft_doc::PageSetup, choices: &PageChoices, layout: bool) -> Placement {
        let svg = choices.devices.iter().find(|dev| dev.name.eq_ignore_ascii_case(&page.device)).is_some_and(|dev| dev.output.as_str() == "svg");
        if svg {
            Placement::Fixed
        } else if layout && page.plot_area == "layout" {
            Placement::OffsetOnly
        } else {
            Placement::CenterOrOffset
        }
    }

    /// [`Placement::of`] a layout's page setup.
    fn of_layout(page: &draftcraft_doc::PageSetup, choices: &PageChoices) -> Placement {
        Placement::of(page, choices, true)
    }

    /// Whether the X and Y offsets apply, with "Center the plot" set to `center`.
    fn offsets(self, center: bool) -> bool {
        match self {
            Placement::CenterOrOffset => !center,
            Placement::OffsetOnly => true,
            Placement::Fixed => false,
        }
    }
}

/// Start PLOTWINDOW for a plot of `target` ("Model" or a layout) on that tab, so a layout's
/// window is picked in its paper space.
fn start_window_pick(app: &mut CadApp, target: &str) {
    if app.session.layout_space().tab_name() != target {
        let _ = app.run("layout.set", json!({ "name": target }));
    }
    // A cancelled pick leaves no window, not one picked before.
    app.session.plot_window = None;
    app.start("plotwindow");
}

/// Which page-setup rows a dialog shows.
struct PageRows {
    /// Plot area choices (`plotArea` values).
    areas: &'static [&'static str],
    scale: bool,
}

/// The devices and plot style tables the page-setup rows offer.
struct PageChoices {
    devices: std::sync::Arc<Vec<draftcraft_doc::PlotterConfig>>,
    styles: Vec<String>,
}

impl PageChoices {
    fn new(ctx: &egui::Context, d: &draftcraft_doc::Drawing) -> Self {
        PageChoices { devices: device_choices(ctx), styles: draftcraft_doc::plot_style_table_names(d) }
    }
}

/// The plotter devices (built-in, then the user's files), read again at most every 2 s: the
/// dialogs ask every frame and user devices are files.
fn device_choices(ctx: &egui::Context) -> std::sync::Arc<Vec<draftcraft_doc::PlotterConfig>> {
    type Cached = (f64, std::sync::Arc<Vec<draftcraft_doc::PlotterConfig>>);
    let now = crate::now_ms();
    if let Some((at, list)) = temp::<Cached>(ctx, "plot_devices")
        && now - at < 2000.0
    {
        return list;
    }
    let list = std::sync::Arc::new(draftcraft_engine::cmd::plotters::devices());
    set_temp::<Cached>(ctx, "plot_devices", (now, list.clone()));
    list
}

/// A page setup's device, or `"None"` (plot to PDF on the page's paper).
fn device_label(page: &draftcraft_doc::PageSetup) -> &str {
    if page.device.trim().is_empty() { "None" } else { page.device.as_str() }
}

/// A page setup's plot style table, or `"None"`.
fn style_label(page: &draftcraft_doc::PageSetup) -> &str {
    if draftcraft_doc::no_plot_style_table(&page.plot_style_table) { "None" } else { page.plot_style_table.as_str() }
}

fn area_label(a: &str) -> &str {
    match a {
        "layout" => "Layout",
        "extents" => "Extents",
        "display" => "Display",
        "limits" => "Limits",
        "window" => "Window",
        other => other,
    }
}

/// A plot scale typed as a number (paper units per drawing unit) or a ratio such as `1:50`.
fn parse_ratio(t: &str) -> Option<f64> {
    let v = match t.trim().split_once([':', '/']) {
        Some((a, b)) => a.trim().parse::<f64>().ok()? / b.trim().parse::<f64>().ok()?,
        None => t.trim().trim_end_matches(['x', 'X']).parse().ok()?,
    };
    (v.is_finite() && v > 0.0).then_some(v)
}

/// The page-setup rows (device, paper, orientation, plot area, fit, centring and plot offset,
/// scale, lineweights, transparency, plot style table) shared by the Page Setup Manager and the
/// Plot dialog, inside a two-column grid. Returns the setting the user changed as a `pagesetup`
/// parameter (`device`, `paper`, `landscape`, `plotArea`, `scaleToFit`, `scale`, `lineweights`,
/// `plotTransparency` or `plotStyleTable`). `placement` edits the centring and the plot offset
/// (mm) in place, each enabled when it applies to the plot ([`Placement`]).
fn page_rows(
    ui: &mut egui::Ui,
    salt: egui::Id,
    page: &draftcraft_doc::PageSetup,
    rows: &PageRows,
    choices: &PageChoices,
    placement: Option<(&mut bool, &mut [f64; 2], Placement)>,
) -> Option<(&'static str, Value)> {
    let mut change = None;
    ui.label("Printer/plotter");
    craft_ui::ComboBox::from_id_salt(salt.with("device")).selected_text(device_label(page)).width(190.0).show_ui(ui, |ui| {
        if ui.selectable_label(device_label(page) == "None", "None").on_hover_text("PDF on the paper chosen below").clicked()
            && device_label(page) != "None"
        {
            change = Some(("device", json!("None")));
        }
        for dev in choices.devices.iter() {
            let on = dev.name.eq_ignore_ascii_case(&page.device);
            if ui.selectable_label(on, &dev.name).on_hover_text(format!("{} ({})", dev.description, dev.output.as_str().to_uppercase())).clicked()
                && !on
            {
                change = Some(("device", json!(dev.name)));
            }
        }
    });
    ui.end_row();
    // The device's papers, else the standard sizes.
    let device = choices.devices.iter().find(|dv| dv.name.eq_ignore_ascii_case(&page.device));
    ui.label("Paper size");
    craft_ui::ComboBox::from_id_salt(salt.with("paper")).selected_text(page.paper.as_str()).width(190.0).show_ui(ui, |ui| match device {
        Some(dev) => {
            for p in &dev.papers {
                if ui.selectable_label(p.name == page.paper, &p.name).clicked() && p.name != page.paper {
                    change = Some(("paper", json!(p.name)));
                }
            }
        }
        None => {
            for p in draftcraft_render::PAPER_SIZES {
                if ui.selectable_label(p.name == page.paper, p.name).clicked() && p.name != page.paper {
                    change = Some(("paper", json!(p.name)));
                }
            }
        }
    });
    ui.end_row();
    ui.label("Orientation");
    ui.horizontal(|ui| {
        if ui.radio(!page.landscape, "Portrait").clicked() && page.landscape {
            change = Some(("landscape", json!(false)));
        }
        if ui.radio(page.landscape, "Landscape").clicked() && !page.landscape {
            change = Some(("landscape", json!(true)));
        }
    });
    ui.end_row();
    ui.label("Plot area");
    ui.add_enabled_ui(rows.areas.len() > 1, |ui| {
        craft_ui::ComboBox::from_id_salt(salt.with("area")).selected_text(area_label(&page.plot_area)).show_ui(ui, |ui| {
            for a in rows.areas {
                if ui.selectable_label(page.plot_area == *a, area_label(a)).clicked() && page.plot_area != *a {
                    change = Some(("plotArea", json!(a)));
                }
            }
        });
    });
    ui.end_row();
    ui.label("");
    let mut fit = page.scale_to_fit;
    if ui.checkbox(&mut fit, "Fit to paper").changed() {
        change = Some(("scaleToFit", json!(fit)));
    }
    ui.end_row();
    if let Some((center, offset_mm, how)) = placement {
        let layout = rows.areas.contains(&"layout");
        ui.label("Plot offset");
        // A Layout plot area is never centred: the box shows off, and the setting is kept for
        // the other plot areas.
        let mut shown = *center && how != Placement::OffsetOnly;
        let r = ui.add_enabled_ui(how == Placement::CenterOrOffset, |ui| ui.checkbox(&mut shown, "Center the plot")).response;
        if how == Placement::CenterOrOffset {
            *center = shown;
        }
        let tip = match (how, layout) {
            (Placement::CenterOrOffset, false) => "Center the plotted model bounds on the printable area",
            (Placement::CenterOrOffset, true) => "Center the plot area on the printable area",
            (Placement::OffsetOnly, _) => "A Layout plot area is not centered: the X and Y offsets move the sheet",
            (Placement::Fixed, _) => "Model-space offset placement is not supported by SVG",
        };
        // The box is disabled but for CenterOrOffset: its tip says why.
        r.on_hover_text(tip).on_disabled_hover_text(tip);
        ui.end_row();
        let offsets = how.offsets(*center);
        for (i, label) in [(0, "X offset (mm)"), (1, "Y offset (mm)")] {
            let field_label = ui.label(label);
            ui.add_enabled_ui(offsets, |ui| {
                if let Some(v) = num_field(ui, ("plot_offset", i), offset_mm[i], Some(field_label.id)) {
                    offset_mm[i] = v;
                }
            })
            .response
            .on_hover_text("Distance from the printable area's lower-left corner; values range from −100000 to 100000 mm");
            ui.end_row();
        }
        if offsets && offset_mm.iter().any(|v| !v.is_finite() || v.abs() > draftcraft_render::paper::MAX_PLOT_OFFSET_MM) {
            ui.label("");
            ui.colored_label(Tokens::get().warn, "Offsets must be within ±100000 mm");
            ui.end_row();
        }
    }
    if rows.scale {
        let label = ui.label("Scale");
        ui.add_enabled_ui(!page.scale_to_fit, |ui| {
            if let Some(v) = expr_field(ui, salt.with("scale"), &fmt_num(page.scale), Some(label.id)).and_then(|t| parse_ratio(&t)) {
                change = Some(("scale", json!(v)));
            }
        })
        .response
        .on_hover_text("Paper units per drawing unit, or a ratio such as 1:50");
        ui.end_row();
    }
    ui.label("");
    let mut lw = page.lineweights;
    if ui.checkbox(&mut lw, "Plot object lineweights").changed() {
        change = Some(("lineweights", json!(lw)));
    }
    ui.end_row();
    ui.label("");
    let mut transparency = page.plot_transparency;
    if ui
        .checkbox(&mut transparency, "Plot transparency")
        .on_hover_text("Plot objects with their transparency (PLOTTRANSPARENCYOVERRIDE can override it)")
        .changed()
    {
        change = Some(("plotTransparency", json!(transparency)));
    }
    ui.end_row();
    ui.label("Plot style table");
    craft_ui::ComboBox::from_id_salt(salt.with("styles")).selected_text(style_label(page)).width(190.0).show_ui(ui, |ui| {
        if ui.selectable_label(style_label(page) == "None", "None").clicked() && style_label(page) != "None" {
            change = Some(("plotStyleTable", json!("None")));
        }
        for name in &choices.styles {
            let on = name.eq_ignore_ascii_case(&page.plot_style_table);
            if ui.selectable_label(on, name).clicked() && !on {
                change = Some(("plotStyleTable", json!(name)));
            }
        }
    });
    ui.end_row();
    change
}

/// Apply a [`page_rows`] change to a page setup held by a dialog.
/// Device and paper changes follow PAGESETUP's rules (`plotters::page_device`): a device brings
/// its papers, orientation and printable areas.
fn apply_page_change(page: &mut draftcraft_doc::PageSetup, key: &str, v: &Value) {
    use draftcraft_engine::cmd::plotters::page_device;
    match key {
        "device" => {
            let _ = page_device("plot", &json!({ "device": v }), page);
        }
        "paper" => {
            // A device's paper, else a standard size (no device).
            if !page_device("plot", &json!({ "paper": v }), page).unwrap_or(false)
                && let Some(ps) = v.as_str().and_then(draftcraft_render::paper_size)
            {
                page.paper = ps.name.into();
                page.width_mm = ps.width_mm;
                page.height_mm = ps.height_mm;
            }
        }
        "plotStyleTable" => page.plot_style_table = v.as_str().unwrap_or_default().chars().take(260).collect(),
        "plotArea" => page.plot_area = v.as_str().unwrap_or("extents").into(),
        "scale" => page.scale = v.as_f64().filter(|s| s.is_finite() && *s > 0.0).unwrap_or(page.scale),
        _ => {
            let b = v.as_bool().unwrap_or_default();
            match key {
                "landscape" => page.landscape = b,
                "scaleToFit" => page.scale_to_fit = b,
                "center" => page.center = b,
                "lineweights" => page.lineweights = b,
                "plotTransparency" => page.plot_transparency = b,
                _ => {}
            }
        }
    }
}

// ---------- Plot ----------

/// Bumped each time PLOT opens its dialog, so it starts again from the page setup.
static PLOT_GEN: AtomicU32 = AtomicU32::new(0);

/// Set while PLOTWINDOW picks the Plot dialog's window ("Window <").
const PICKING_WINDOW: &str = "plot_picking_window";
/// Set by Print... in a preview opened from the Plot dialog: plot as soon as the dialog is back.
pub(crate) const PLOT_NOW: &str = "plot_now";

/// Every frame: once PLOTWINDOW (started by the Plot dialog's "Window <") ends, bring the dialog
/// back with its settings, plotting the picked window (unchanged if the pick was cancelled).
pub fn plot_window_resume(app: &mut CadApp, ctx: &egui::Context) {
    if app.session.running.is_some() {
        return;
    }
    // The Page Setup Manager's "Window <": the picked window becomes the layout's plot window.
    if let Some(layout) = temp::<Option<String>>(ctx, PICKING_PAGE_WINDOW).flatten() {
        set_temp::<Option<String>>(ctx, PICKING_PAGE_WINDOW, None);
        if let Some(w) = app.session.plot_window.take() {
            let _ = app.run("pagesetup", json!({ "layout": layout, "plotArea": "window", "window": [[w.min.x, w.min.y], [w.max.x, w.max.y]] }));
        }
        app.ui.dialog = Some("pagesetup".into());
        return;
    }
    if temp::<bool>(ctx, PICKING_WINDOW) != Some(true) {
        return;
    }
    set_temp(ctx, PICKING_WINDOW, false);
    if let (Some(w), Some(mut st)) = (app.session.plot_window.take(), temp::<PlotState>(ctx, "plot_state")) {
        st.window = [w.min.x, w.min.y, w.max.x, w.max.y];
        st.page.plot_area = "window".into();
        set_temp(ctx, "plot_state", st);
    }
    app.ui.dialog = Some("plot".into());
}

/// Set a flag the Plot dialog reads (see [`PLOT_NOW`]).
pub(crate) fn set_flag(ctx: &egui::Context, id: &str, on: bool) {
    set_temp(ctx, id, on);
}

/// Plot areas for model space (a layout's are [`LAYOUT_AREAS`]).
const MODEL_AREAS: &[&str] = &["extents", "display", "limits", "window"];

/// The Plot dialog's settings until OK.
#[derive(Clone)]
struct PlotState {
    generation: u32,
    /// "Model" or a layout name.
    target: String,
    page: draftcraft_doc::PageSetup,
    /// Plot area "window" corners: [x1, y1, x2, y2], in drawing units (paper units on a layout).
    window: [f64; 4],
    /// Centre the plot, else place it at `offset_mm`: model space, and a layout plotting its
    /// extents, the display or a window (from its page setup).
    center: bool,
    offset_mm: [f64; 2],
}

impl PlotState {
    /// The dialog's settings for a plot of `target`: its page setup (model space: centred), and
    /// for the window the saved one, else the model extents or the layout's sheet.
    fn new(d: &draftcraft_doc::Drawing, target: &str, generation: u32) -> PlotState {
        let page = plot_page(d, target);
        let fallback = match draftcraft_render::paper::sheet(d, target) {
            Some(sheet) => sheet.bounds(),
            None => {
                let ext = d.extents(&draftcraft_doc::Space::Model);
                if ext.is_empty() { draftcraft_geom::Bounds2::new(draftcraft_geom::Vec2::ZERO, draftcraft_geom::Vec2::new(12.0, 9.0)) } else { ext }
            }
        };
        let layout = target != "Model";
        let w = saved_window(&page).filter(|_| layout).unwrap_or(fallback);
        PlotState {
            generation,
            target: target.into(),
            window: [w.min.x, w.min.y, w.max.x, w.max.y],
            center: !layout || page.center,
            offset_mm: if layout { draftcraft_render::paper::sane_offset(page.plot_offset_mm) } else { [0.0; 2] },
            page,
        }
    }
}

/// The page setup a plot of `target` starts from: the layout's (Limits, which a layout does not
/// plot, and a window that is not a box read as Layout), or model-space defaults (fitted extents
/// on A4 in metric drawings, ANSI A otherwise).
fn plot_page(d: &draftcraft_doc::Drawing, target: &str) -> draftcraft_doc::PageSetup {
    if let Some(l) = d.layouts.iter().find(|l| l.name == target) {
        let mut page = l.page.clone();
        page.plot_area = page.plot_area.to_ascii_lowercase();
        if !LAYOUT_AREAS.contains(&page.plot_area.as_str()) || (page.plot_area == "window" && saved_window(&page).is_none()) {
            page.plot_area = "layout".into();
        }
        return page;
    }
    let mut page = draftcraft_doc::PageSetup { plot_area: "extents".into(), scale_to_fit: true, ..Default::default() };
    if draftcraft_render::paper::paper_unit_mm(d) == 1.0
        && let Some(a4) = draftcraft_render::paper_size("A4")
    {
        page.paper = a4.name.into();
        page.width_mm = a4.width_mm;
        page.height_mm = a4.height_mm;
    }
    page
}

/// The `plot` parameters for the dialog's settings (without the output path). `preview_dpi`
/// asks for a PNG at that resolution instead of the device's output, on the same sheet.
fn plot_params(st: &PlotState, preview_dpi: Option<f64>) -> Value {
    let page = &st.page;
    let mut p = json!({
        "layout": st.target,
        "landscape": page.landscape,
        "fit": page.scale_to_fit,
        "lineweights": page.lineweights,
        "plotTransparency": page.plot_transparency,
    });
    if let Some(o) = p.as_object_mut() {
        let device = device_label(page) != "None";
        let output = draftcraft_engine::cmd::plotters::find_device(&page.device).map_or("pdf", |d| d.output.as_str());
        match preview_dpi {
            // The page's own sheet, so a device's paper and printable area show as they plot.
            Some(dpi) => {
                o.insert("device".into(), json!("None"));
                o.insert("output".into(), json!("png"));
                o.insert("resolution".into(), json!(dpi));
                o.insert("width".into(), json!(page.width_mm));
                o.insert("height".into(), json!(page.height_mm));
                o.insert("margins".into(), json!(page.margins_mm));
            }
            None if device => {
                o.insert("device".into(), json!(page.device));
                o.insert("paper".into(), json!(page.paper));
            }
            None if draftcraft_render::paper_size(&page.paper).is_some() => {
                o.insert("device".into(), json!("None"));
                o.insert("paper".into(), json!(page.paper));
            }
            None => {
                o.insert("device".into(), json!("None"));
                o.insert("width".into(), json!(page.width_mm));
                o.insert("height".into(), json!(page.height_mm));
            }
        }
        if style_label(page) != "None" {
            o.insert("plotStyleTable".into(), json!(page.plot_style_table));
        }
        // A layout plotting its sheet: fitted, or at its scale from the printable corner, moved by
        // the plot offset.
        let sheet = st.target != "Model" && page.plot_area == "layout";
        if sheet {
            o.insert("plotArea".into(), json!("layout"));
            // The Scale field and the X and Y offsets apply to a Layout plot area too, which is
            // never centred, as AutoCAD's does (an SVG device draws the sheet as it is).
            if output != "svg" {
                o.insert("offset".into(), json!(st.offset_mm));
            }
            if !page.scale_to_fit {
                o.insert("scale".into(), json!(page.scale));
            }
        } else {
            o.insert("plotArea".into(), json!(page.plot_area));
            if output != "svg" {
                o.insert("center".into(), json!(st.center));
                if !st.center {
                    o.insert("offset".into(), json!(st.offset_mm));
                }
            }
            if !page.scale_to_fit {
                o.insert("scale".into(), json!(page.scale));
            }
            if page.plot_area == "window" {
                let [x1, y1, x2, y2] = st.window;
                o.insert("window".into(), json!([[x1, y1], [x2, y2]]));
            }
        }
    }
    p
}

/// The Plot dialog: what to plot, on which paper and at what scale; OK asks where to save the PDF
/// (where the host has a file dialog) and runs `plot` with those settings.
fn plot(app: &mut CadApp, ctx: &egui::Context, open: &mut bool) -> Action {
    let t = Tokens::get();
    let Ok(d) = app.session.doc() else {
        no_drawing(ctx, "Plot", open);
        return None;
    };
    let mut targets = vec!["Model".to_string()];
    let mut layouts: Vec<(u32, String)> = d.layouts.iter().map(|l| (l.tab_order, l.name.clone())).collect();
    layouts.sort_by_key(|l| l.0);
    targets.extend(layouts.into_iter().map(|l| l.1));
    let generation = PLOT_GEN.load(Ordering::Relaxed);
    let mut st = temp::<PlotState>(ctx, "plot_state")
        .filter(|s| s.generation == generation && targets.contains(&s.target))
        .unwrap_or_else(|| PlotState::new(d, app.session.layout_space().tab_name(), generation));
    let model = st.target == "Model";
    let choices = PageChoices::new(ctx, d);
    let placement = Placement::of(&st.page, &choices, !model);
    // Print... in a preview opened from here plots with these settings.
    let mut ok = temp::<bool>(ctx, PLOT_NOW) == Some(true);
    set_temp(ctx, PLOT_NOW, false);
    let (mut cancel, mut action, mut pick, mut preview) = (false, None, false, false);
    let center = ctx.content_rect().center();
    egui::Window::new("Plot").open(open).collapsible(false).resizable(false).pivot(egui::Align2::CENTER_CENTER).default_pos(center).show(ctx, |ui| {
        crate::rtl::body(ui, |ui| {
            crate::rtl::grid(ui, |ui| {
                egui::Grid::new("plot_target").num_columns(2).spacing(vec2(10.0, 6.0)).show(ui, |ui| {
                    ui.label("Layout");
                    craft_ui::ComboBox::from_id_salt("plot_layout").selected_text(st.target.as_str()).width(190.0).show_ui(ui, |ui| {
                        for n in &targets {
                            if ui.selectable_label(*n == st.target, n).clicked() && *n != st.target {
                                st = PlotState::new(d, n, generation);
                            }
                        }
                    });
                    ui.end_row();
                })
            });
            ui.separator();
            ui.horizontal_top(|ui| {
                crate::rtl::grid(ui, |ui| {
                    egui::Grid::new("plot_grid").num_columns(2).spacing(vec2(10.0, 6.0)).show(ui, |ui| {
                        let rows = PageRows { areas: if model { MODEL_AREAS } else { LAYOUT_AREAS }, scale: true };
                        let placement = Some((&mut st.center, &mut st.offset_mm, placement));
                        if let Some((k, v)) = page_rows(ui, egui::Id::unique(("plot", st.target.as_str())), &st.page, &rows, &choices, placement) {
                            apply_page_change(&mut st.page, k, &v);
                        }
                        if st.page.plot_area == "window" {
                            for (i, label) in [(0, "First corner"), (2, "Opposite corner")] {
                                ui.label(label);
                                ui.horizontal(|ui| {
                                    for (j, axis) in ["X", "Y"].iter().enumerate() {
                                        let axis_label = ui.label(*axis);
                                        let k = i + j;
                                        if let Some(slot) = st.window.get_mut(k)
                                            && let Some(v) = num_field(ui, ("plot_window", k), *slot, Some(axis_label.id))
                                        {
                                            *slot = v;
                                        }
                                    }
                                });
                                ui.end_row();
                            }
                            ui.label("");
                            pick = ui.button("Window <").on_hover_text("Pick the window's corners in the drawing").clicked();
                            ui.end_row();
                        }
                    })
                });
                sheet_sketch(ui, &st.page, &t);
            });
            ui.separator();
            ui.horizontal(|ui| {
                if !model && ui.button("Apply to Layout").on_hover_text("Save these settings in the layout's page setup").clicked() {
                    action = Some(("pagesetup", apply_to_layout_params(&st)));
                }
                preview = ui.button("Preview").on_hover_text("The sheet as these settings plot it").clicked();
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    cancel = ui.button("Cancel").clicked();
                    ok |= ui.button("OK").clicked();
                });
            });
        })
    });
    // The output file type follows the device.
    let ext = choices.devices.iter().find(|dv| dv.name.eq_ignore_ascii_case(&st.page.device)).map_or("pdf", |dv| dv.output.as_str());
    set_temp(ctx, "plot_state", st.clone());
    if cancel {
        *open = false;
    }
    if pick {
        // The dialog comes back with these settings and the picked window (`plot_window_resume`),
        // picked in paper space for a layout.
        set_temp(ctx, PICKING_WINDOW, true);
        *open = false;
        start_window_pick(app, &st.target);
        return action;
    }
    plot_finish(app, ctx, open, &st, ext, ok, preview, action)
}

/// The `pagesetup` parameters of the Plot dialog's "Apply to Layout": every setting it shows,
/// the plot area with its window, centring and the plot offset included.
fn apply_to_layout_params(st: &PlotState) -> Value {
    let page = &st.page;
    let mut p = json!({
                            "layout": st.target,
                            // Carry the chosen device (or \"None\") so the layout keeps its plotter/printer.
                            "device": device_label(page),
                            "paper": page.paper,
                            "landscape": page.landscape,
                            "scaleToFit": page.scale_to_fit,
                            // Retain a non-default numeric scale too when fit is off.
                            "scale": page.scale,
                            // Plot options saved on the layout's page setup.
                            "lineweights": page.lineweights,
                            "plotTransparency": page.plot_transparency,
                            "plotStyleTable": if draftcraft_doc::no_plot_style_table(&page.plot_style_table) { Value::String("None".into()) } else { Value::String(page.plot_style_table.clone()) },
                            "plotArea": page.plot_area,
                            "center": st.center,
    });
    if let Some(o) = p.as_object_mut() {
        if st.offset_mm.iter().all(|v| v.is_finite() && v.abs() <= draftcraft_render::paper::MAX_PLOT_OFFSET_MM) {
            o.insert("offset".into(), json!(st.offset_mm));
        }
        if page.plot_area == "window" {
            let [x1, y1, x2, y2] = st.window;
            o.insert("window".into(), json!([[x1, y1], [x2, y2]]));
        }
    }
    p
}

/// What the Plot dialog does once drawn: show the preview, or plot on OK (asking where to save
/// it where the host has a file dialog). Returns the dialog's `action`.
#[allow(clippy::too_many_arguments)]
fn plot_finish(app: &mut CadApp, ctx: &egui::Context, open: &mut bool, st: &PlotState, ext: &str, ok: bool, preview: bool, action: Action) -> Action {
    if preview {
        // A sheet about 1600 pixels on its long side.
        let long_in = st.page.width_mm.max(st.page.height_mm).max(1.0) / 25.4;
        let mut info = format!("{} · {}", st.target, st.page.paper);
        if st.page.landscape {
            info.push_str(" · landscape");
        }
        crate::exchange::preview_plot(app, ctx, plot_params(st, Some((1600.0 / long_in).clamp(50.0, 300.0))), info);
        return action;
    }
    if ok {
        let mut params = plot_params(st, None);
        if let Some(pick) = app.services.pick_save.as_ref() {
            let title = app.session.state().map(|s| s.title.clone()).unwrap_or_default();
            let stem = std::path::Path::new(&title).file_stem().map(|s| s.to_string_lossy().to_string()).filter(|s| !s.is_empty());
            let suggested = format!("{}-{}.{ext}", stem.unwrap_or_else(|| "Drawing".into()), st.target);
            // Cancelling the file dialog keeps the Plot dialog open with its settings.
            let Some(path) = pick(&suggested) else { return action };
            if let Some(o) = params.as_object_mut() {
                o.insert("path".into(), json!(path));
            }
        }
        *open = false;
        match app.run("plot", params) {
            Ok(r) => {
                let msg = match r.get("path").and_then(Value::as_str) {
                    Some(path) => format!("Plotted {} to {path}", st.target),
                    None => format!("Plotted {} ({} bytes of PDF; there is no file dialog here)", st.target, r["bytes"]),
                };
                app.session.echo(msg);
            }
            // `run` already echoed the error; keep the dialog open to fix the settings.
            Err(_) => *open = true,
        }
    }
    action
}

/// The sheet in the chosen orientation with its printable area, and its size.
fn sheet_sketch(ui: &mut egui::Ui, page: &draftcraft_doc::PageSetup, t: &Tokens) {
    let (w, h) = if page.landscape { (page.height_mm, page.width_mm) } else { (page.width_mm, page.height_mm) };
    ui.vertical(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(120.0, 120.0), Sense::hover());
        let k = (110.0 / w.max(h).max(1.0)) as f32;
        let sheet = egui::Rect::from_center_size(rect.center(), vec2(w as f32 * k, h as f32 * k));
        ui.painter().rect_filled(sheet, 0.0, t.field);
        ui.painter().rect_stroke(sheet, 0.0, Stroke::new(1.0, t.border), egui::StrokeKind::Inside);
        let [l, b, r, top] = page.margins_mm.map(|m| m as f32 * k);
        let printable = egui::Rect::from_min_max(sheet.min + vec2(l, top), sheet.max - vec2(r, b));
        if printable.is_positive() {
            ui.painter().rect_stroke(printable, 0.0, Stroke::new(1.0, t.accent), egui::StrokeKind::Inside);
        }
        ui.label(RichText::new(format!("{w:.1} × {h:.1} mm")).color(t.text_dim));
    });
}

// ---------- Constraint Settings ----------

/// Constraint Settings dialog editing the drawing's parametric settings; returns the `constraintsettings` action.
fn constraint_settings(app: &mut CadApp, ctx: &egui::Context, open: &mut bool) -> Action {
    let t = Tokens::get();
    let Ok(d) = app.session.doc() else {
        no_drawing(ctx, "Constraint Settings", open);
        return None;
    };
    let s = d.parametric.settings.clone();
    let types = draftcraft_doc::ParametricSettings::default().auto_types;
    let mut action = None;
    let set = |k: &str, v: Value| Some(("constraintsettings", json!({ k: v })));
    egui::Window::new("Constraint Settings").open(open).collapsible(false).resizable(false).show(ctx, |ui| {
        crate::rtl::body(ui, |ui| {
            ui.heading("Geometric");
            let mut infer = s.infer;
            if ui.checkbox(&mut infer, "Infer geometric constraints").changed() {
                action = set("infer", json!(infer));
            }
            let mut bars = s.bars_visible;
            if ui.checkbox(&mut bars, "Show constraint bars").changed() {
                action = set("barsVisible", json!(bars));
            }
            ui.horizontal(|ui| {
                let label = ui.label("Constraint bar transparency (%)");
                if let Some(v) = num_field(ui, "csettings_transp", f64::from(s.bar_transparency), Some(label.id)) {
                    action = set("barTransparency", json!(v));
                }
            });
            ui.separator();
            ui.heading("Dimensional");
            let mut dims = s.dims_visible;
            if ui.checkbox(&mut dims, "Show dynamic constraints").changed() {
                action = set("dimsVisible", json!(dims));
            }
            ui.separator();
            ui.heading("AutoConstrain");
            ui.label(RichText::new("Constraint types AUTOCONSTRAIN applies").color(t.text_dim));
            crate::rtl::grid(ui, |ui| {
                egui::Grid::new("csettings_types").num_columns(3).show(ui, |ui| {
                    for (i, ty) in types.iter().enumerate() {
                        let mut on = s.auto_types.iter().any(|a| a.eq_ignore_ascii_case(ty));
                        if ui.checkbox(&mut on, ty.as_str()).changed() {
                            let list: Vec<&String> =
                                types.iter().filter(|x| if *x == ty { on } else { s.auto_types.iter().any(|a| a.eq_ignore_ascii_case(x)) }).collect();
                            action = set("autoTypes", json!(list));
                        }
                        if i % 3 == 2 {
                            ui.end_row();
                        }
                    }
                })
            });
            crate::rtl::grid(ui, |ui| {
                egui::Grid::new("csettings_tol").num_columns(2).show(ui, |ui| {
                    let label = ui.label("Distance tolerance");
                    if let Some(v) = num_field(ui, "csettings_dist", s.distance_tolerance, Some(label.id)) {
                        action = set("distanceTolerance", json!(v));
                    }
                    ui.end_row();
                    let label = ui.label("Angle tolerance (degrees)");
                    if let Some(v) = num_field(ui, "csettings_angle", s.angle_tolerance, Some(label.id)) {
                        action = set("angleTolerance", json!(v));
                    }
                    ui.end_row();
                })
            });
        })
    });
    action
}

#[cfg(test)]
mod plot_dialog_tests {
    use super::*;
    use draftcraft_engine::Session;

    fn state(target: &str) -> PlotState {
        let d = draftcraft_doc::Drawing::new_metric();
        PlotState {
            generation: 0,
            page: plot_page(&d, target),
            target: target.into(),
            window: [0.0, 0.0, 10.0, 10.0],
            center: true,
            offset_mm: [0.0, 0.0],
        }
    }

    #[test]
    fn a_device_brings_its_papers_and_the_plot_names_them() {
        let mut st = state("Model");
        apply_page_change(&mut st.page, "device", &json!("DraftCraft PNG"));
        assert_eq!(st.page.device, "DraftCraft PNG");
        let dev = draftcraft_engine::cmd::plotters::find_device("DraftCraft PNG").unwrap();
        assert!(dev.papers.iter().any(|p| p.name == st.page.paper), "a paper of the device: {}", st.page.paper);
        assert!(st.page.margins_mm.iter().any(|m| *m > 0.0), "the paper's printable area");
        apply_page_change(&mut st.page, "plotStyleTable", &json!("monochrome.ctb"));
        let p = plot_params(&st, None);
        assert_eq!((p["device"].as_str(), p["paper"].as_str()), (Some("DraftCraft PNG"), Some(st.page.paper.as_str())));
        assert_eq!(p["plotStyleTable"], json!("monochrome.ctb"));
        // The preview plots the same sheet to PNG, whatever the device.
        let q = plot_params(&st, Some(150.0));
        assert_eq!((q["output"].as_str(), q["device"].as_str()), (Some("png"), Some("None")));
        assert_eq!(q["width"].as_f64(), Some(st.page.width_mm));
        assert_eq!(q["margins"], json!(st.page.margins_mm));
        // Back to no device: a standard paper, no device sent.
        apply_page_change(&mut st.page, "device", &json!("None"));
        apply_page_change(&mut st.page, "paper", &json!("A3"));
        let p = plot_params(&st, None);
        let a3 = draftcraft_render::paper_size("A3").unwrap().name;
        assert_eq!((p["device"].as_str(), p["paper"].as_str()), (Some("None"), Some(a3)));
        apply_page_change(&mut st.page, "plotStyleTable", &json!("None"));
        assert!(plot_params(&st, None).get("plotStyleTable").is_none());
    }

    #[test]
    fn plot_transparency_checkbox_reaches_the_plot() {
        let mut st = state("Model");
        assert!(!st.page.plot_transparency, "off by default");
        assert_eq!(plot_params(&st, None)["plotTransparency"], json!(false));
        apply_page_change(&mut st.page, "plotTransparency", &json!(true));
        assert!(st.page.plot_transparency);
        assert_eq!(plot_params(&st, None)["plotTransparency"], json!(true));
        // The preview plots it the same way.
        assert_eq!(plot_params(&st, Some(150.0))["plotTransparency"], json!(true));
        // Into a layout's page setup and back out to its Plot dialog.
        let mut s = Session::new();
        s.execute("pagesetup", &json!({ "layout": "Layout1", "plotTransparency": true })).unwrap();
        let page = plot_page(s.doc().unwrap(), "Layout1");
        assert!(page.plot_transparency);
        apply_page_change(&mut st.page, "plotTransparency", &json!(false));
        assert_eq!(plot_params(&st, None)["plotTransparency"], json!(false));
    }

    #[test]
    fn plot_center_and_offsets_reach_the_plot_and_are_omitted_for_svg() {
        let mut st = state("Model");
        assert_eq!(plot_params(&st, None)["center"], json!(true));
        st.center = false;
        st.offset_mm = [12.5, -7.0];
        let params = plot_params(&st, None);
        assert_eq!(params["center"], json!(false));
        assert_eq!(params["offset"], json!([12.5, -7.0]));
        let preview = plot_params(&st, Some(150.0));
        assert_eq!(preview["output"], json!("png"));
        assert_eq!(preview["offset"], json!([12.5, -7.0]));

        let svg = draftcraft_engine::cmd::plotters::devices().into_iter().find(|dev| dev.output.as_str() == "svg").expect("built-in SVG device");
        apply_page_change(&mut st.page, "device", &json!(svg.name));
        let params = plot_params(&st, None);
        assert!(params.get("center").is_none() && params.get("offset").is_none(), "SVG does not receive unsupported placement options: {params}");
        let preview = plot_params(&st, Some(150.0));
        assert!(
            preview.get("center").is_none() && preview.get("offset").is_none(),
            "disabled SVG placement controls cannot affect preview output either"
        );

        // A layout's Layout plot area is never centred, but its X and Y offsets move the sheet, as
        // AutoCAD's do, whatever "Center the plot" said for the other plot areas.
        st.target = "Layout1".into();
        st.page = plot_page(&draftcraft_doc::Drawing::new_metric(), "Layout1");
        assert_eq!(st.page.plot_area, "layout");
        for center in [false, true] {
            st.center = center;
            for p in [plot_params(&st, None), plot_params(&st, Some(150.0))] {
                assert!(p.get("center").is_none(), "a Layout plot area is never centred: {p}");
                assert_eq!(p["offset"], json!([12.5, -7.0]), "{p}");
            }
        }
        // An SVG device draws the sheet as it is.
        apply_page_change(&mut st.page, "device", &json!(svg.name));
        let params = plot_params(&st, None);
        assert!(params.get("center").is_none() && params.get("offset").is_none(), "{params}");
    }

    /// The Plot offset rows as AutoCAD enables them: "Center the plot" or the offsets for model
    /// space and a layout's extents, display or window; only the offsets for a layout's Layout
    /// plot area; neither for an SVG device.
    #[test]
    fn the_plot_offset_rows_follow_the_plot_area() {
        let choices = PageChoices { devices: std::sync::Arc::new(draftcraft_engine::cmd::plotters::devices()), styles: Vec::new() };
        let mut page = plot_page(&draftcraft_doc::Drawing::new_metric(), "Layout1");
        assert_eq!(Placement::of(&page, &choices, true), Placement::OffsetOnly);
        assert!(Placement::OffsetOnly.offsets(true) && Placement::OffsetOnly.offsets(false), "offsets whatever the box says");
        for area in ["extents", "display", "window"] {
            page.plot_area = area.into();
            assert_eq!(Placement::of_layout(&page, &choices), Placement::CenterOrOffset, "{area}");
        }
        assert!(Placement::CenterOrOffset.offsets(false) && !Placement::CenterOrOffset.offsets(true));
        let model = plot_page(&draftcraft_doc::Drawing::new_metric(), "Model");
        assert_eq!(Placement::of(&model, &choices, false), Placement::CenterOrOffset);
        let svg = choices.devices.iter().find(|dev| dev.output.as_str() == "svg").map(|dev| dev.name.clone()).unwrap_or_default();
        for (mut p, layout) in [(page, true), (model, false)] {
            p.device = svg.clone();
            p.plot_area = "layout".into();
            assert_eq!(Placement::of(&p, &choices, layout), Placement::Fixed, "{layout}");
        }
        assert!(!Placement::Fixed.offsets(false));
    }

    /// The Scale field the Plot dialog shows for a Layout plot area reaches the plot (and its
    /// preview) when Fit to paper is off, so 1:2 plots the sheet at half its size.
    #[test]
    fn a_layout_plot_area_plots_at_the_scale_typed() {
        let mut st = state("Layout1");
        st.page = plot_page(&draftcraft_doc::Drawing::new_metric(), "Layout1");
        assert_eq!(st.page.plot_area, "layout");
        apply_page_change(&mut st.page, "scaleToFit", &json!(false));
        apply_page_change(&mut st.page, "scale", &json!(0.5));
        for p in [plot_params(&st, None), plot_params(&st, Some(150.0))] {
            assert_eq!((&p["plotArea"], &p["fit"], &p["scale"]), (&json!("layout"), &json!(false), &json!(0.5)), "{p}");
        }
        apply_page_change(&mut st.page, "scaleToFit", &json!(true));
        assert!(plot_params(&st, None).get("scale").is_none(), "fitted: no scale");
    }

    #[test]
    fn window_pick_brings_the_dialog_back_with_the_picked_window() {
        let ctx = egui::Context::default();
        let mut app = CadApp::new(Session::new(), crate::Services::default());
        set_temp(&ctx, "plot_state", state("Model"));
        set_temp(&ctx, PICKING_WINDOW, true);
        app.start("plotwindow");
        plot_window_resume(&mut app, &ctx);
        assert_eq!(app.ui.dialog, None, "still picking");
        app.session.cmdline("2,3").unwrap();
        app.session.cmdline("12,9").unwrap();
        plot_window_resume(&mut app, &ctx);
        assert_eq!(app.ui.dialog.as_deref(), Some("plot"));
        let st = temp::<PlotState>(&ctx, "plot_state").unwrap();
        assert_eq!((st.page.plot_area.as_str(), st.window), ("window", [2.0, 3.0, 12.0, 9.0]));
        // A cancelled pick brings the dialog back unchanged.
        app.ui.dialog = None;
        set_temp(&ctx, PICKING_WINDOW, true);
        app.start("plotwindow");
        app.session.input(draftcraft_engine::Input::Cancel).ok();
        plot_window_resume(&mut app, &ctx);
        assert_eq!(app.ui.dialog.as_deref(), Some("plot"));
        assert_eq!(temp::<PlotState>(&ctx, "plot_state").unwrap().window, [2.0, 3.0, 12.0, 9.0]);
    }

    /// A layout plotting a window: the Plot dialog starts from its page setup (the window in paper
    /// units, centring and the offset) and sends them to PLOT; Apply to Layout saves them.
    #[test]
    fn a_layout_window_plot_starts_from_and_goes_back_to_the_page_setup() {
        let mut s = Session::new();
        s.execute("pagesetup", &json!({ "layout": "Layout1", "window": [[1, 2], [5, 6]], "center": false, "offset": [3, 4] })).unwrap();
        let st = PlotState::new(s.doc().unwrap(), "Layout1", 0);
        assert_eq!((st.page.plot_area.as_str(), st.window, st.center, st.offset_mm), ("window", [1.0, 2.0, 5.0, 6.0], false, [3.0, 4.0]));
        let p = plot_params(&st, None);
        assert_eq!((&p["plotArea"], &p["window"]), (&json!("window"), &json!([[1.0, 2.0], [5.0, 6.0]])));
        assert_eq!((&p["center"], &p["offset"]), (&json!(false), &json!([3.0, 4.0])));
        // Apply to Layout keeps them all, and they read back the same.
        let mut st = st;
        st.center = true;
        s.execute("pagesetup", &apply_to_layout_params(&st)).unwrap();
        let page = &s.doc().unwrap().layout("Layout1").unwrap().page;
        assert_eq!((page.plot_area.as_str(), page.plot_window, page.center), ("window", [1.0, 2.0, 5.0, 6.0], true));
        // The Layout plot area plots the sheet where it is: no centring sent.
        apply_page_change(&mut st.page, "plotArea", &json!("layout"));
        let p = plot_params(&st, None);
        assert_eq!(p["plotArea"], json!("layout"));
        assert!(p.get("center").is_none() && p.get("window").is_none(), "{p}");
        // A layout's Limits, which a layout does not plot, starts as Layout.
        s.doc_mut().unwrap().layouts.iter_mut().find(|l| l.name == "Layout1").unwrap().page.plot_area = "limits".into();
        assert_eq!(plot_page(s.doc().unwrap(), "Layout1").plot_area, "layout");
    }

    /// The Page Setup Manager's "Window <": the pick happens on the layout's tab, in paper space,
    /// and the picked window becomes the layout's plot window; the dialog comes back.
    #[test]
    fn page_setup_window_pick_saves_the_window_on_the_layout() {
        let ctx = egui::Context::default();
        let mut app = CadApp::new(Session::new(), crate::Services::default());
        set_temp(&ctx, PICKING_PAGE_WINDOW, Some("Layout1".to_string()));
        start_window_pick(&mut app, "Layout1");
        assert_eq!(app.session.layout_space(), draftcraft_doc::Space::Paper("Layout1".into()), "picked on the layout");
        plot_window_resume(&mut app, &ctx);
        assert_eq!(app.ui.dialog, None, "still picking");
        app.session.cmdline("10,20").unwrap();
        app.session.cmdline("110,70").unwrap();
        plot_window_resume(&mut app, &ctx);
        assert_eq!(app.ui.dialog.as_deref(), Some("pagesetup"));
        let page = &app.session.doc().unwrap().layout("Layout1").unwrap().page;
        assert_eq!((page.plot_area.as_str(), page.plot_window), ("window", [10.0, 20.0, 110.0, 70.0]));
        // A cancelled pick changes nothing, even with a window picked before.
        app.ui.dialog = None;
        set_temp(&ctx, PICKING_PAGE_WINDOW, Some("Layout1".to_string()));
        start_window_pick(&mut app, "Layout1");
        app.session.input(draftcraft_engine::Input::Cancel).ok();
        plot_window_resume(&mut app, &ctx);
        assert_eq!(app.ui.dialog.as_deref(), Some("pagesetup"));
        assert_eq!(app.session.doc().unwrap().layout("Layout1").unwrap().page.plot_window, [10.0, 20.0, 110.0, 70.0]);
    }
}

#[cfg(test)]
mod text_style_font_tests {
    use super::*;

    #[test]
    fn the_font_list_holds_each_font_once_and_every_style_font() {
        let installed = ["DraftCraft Stroke".to_string(), "arial.ttf".into(), "romans.shx".into()];
        let list = font_list(&installed, ["Arial.TTF", "txt.shx", "", "  ", "draftcraft stroke", "txt.shx"]);
        assert_eq!(list.to_vec(), ["DraftCraft Stroke", "arial.ttf", "romans.shx", "txt.shx"]);
        assert_eq!(installed_fonts().first().map(String::as_str), Some(draftcraft_fonts::BUILTIN_FONT), "the stroke font comes first");
    }
}
