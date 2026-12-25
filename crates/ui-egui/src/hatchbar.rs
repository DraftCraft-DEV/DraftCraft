//! Hatch Creation: the contextual ribbon tab while HATCH or GRADIENT runs (as in AutoCAD LT),
//! or the floating Hatch Creation window when the layout has no ribbon (classic / Tool Sets).
//! Either form updates the drawing's HP* variables (pattern/scale/angle, associative, separate,
//! island detection, origin mode) and current colour for new objects (CECOLOR),
//! so the interactive hatch preview reflects choices and the created hatch uses them.
//! The tab and the window disappear when the command ends.

use draftcraft_engine::Input;
use egui::{Color32, Sense, Stroke, vec2};
use serde_json::{Value, json};

use crate::CadApp;
use crate::theme::Tokens;

/// Basic colour choices offered for hatch colour (set through CECOLOR).
pub const COLORS: [(&str, &str); 10] = [
    (".", "Use Current"),
    ("ByLayer", "ByLayer"),
    ("ByBlock", "ByBlock"),
    ("1", "Red"),
    ("2", "Yellow"),
    ("3", "Green"),
    ("4", "Cyan"),
    ("5", "Blue"),
    ("6", "Magenta"),
    ("7", "White"),
];

/// Island detection styles (HPISLANDDETECTION).
pub const ISLANDS: [&str; 3] = ["Normal", "Outer", "Ignore"];
/// Origin modes in HPORIGINMODE order (0=current, 1..5 as listed).
pub const ORIGINS: [&str; 6] = ["Use Current", "Bottom Left", "Bottom Right", "Top Right", "Top Left", "Center"];

/// Whether Hatch Creation should be up: HATCH or GRADIENT is running.
pub fn shown(app: &CadApp) -> bool {
    is_hatch_like_running(app)
}

/// The workspace shows the ribbon, so Hatch Creation is a contextual tab rather than a window.
pub fn has_ribbon(app: &CadApp) -> bool {
    app.ui.show_toolbar && crate::workspaces::shows_ribbon(app)
}

/// The floating Hatch Creation window: only when the command is running and there is no ribbon.
pub fn floating(app: &CadApp) -> bool {
    shown(app) && !has_ribbon(app)
}

fn is_hatch_like_running(app: &CadApp) -> bool {
    app.session.running.as_ref().is_some_and(|r| matches!(r.id.as_str(), "hatch" | "gradient"))
}

/// Boundary prompt mode: Some(false)=Pick internal point, Some(true)=Select objects, None otherwise.
pub fn boundary_prompt(app: &CadApp) -> Option<bool> {
    let p = app.session.current_prompt()?;
    match p.message.as_str() {
        "Pick internal point" => Some(false),
        // HATCH's object mode exposes a keyword to switch back to point-picking
        "Select objects" if p.keywords.iter().any(|k| k == "picK internal point") => Some(true),
        _ => None,
    }
}

/// The values shown by the bar, pulled from the drawing header.
#[derive(Clone, Debug, PartialEq)]
pub struct Values {
    pub pattern: String,
    pub color: String,
    pub angle_deg: f64,
    pub scale: f64,
    pub associative: bool,
    pub separate: bool,
    pub island: i64,
    pub origin: i64,
    pub annotative: bool,
    pub trans: i64,
    pub bg_index: i64,
}

pub fn values(app: &CadApp) -> Values {
    let Ok(d) = app.session.doc() else {
        return Values {
            pattern: "ANSI31".into(),
            color: ".".into(),
            angle_deg: 0.0,
            scale: 1.0,
            associative: true,
            separate: false,
            island: 0,
            origin: 0,
            annotative: false,
            trans: -1,
            bg_index: -1,
        };
    };
    let h = &d.header;
    // Present CECOLOR as a friendly token when possible
    let color = match h.get("CECOLOR") {
        Some(draftcraft_engine::doc::HVal::Int(256)) => "ByLayer".to_string(),
        Some(draftcraft_engine::doc::HVal::Int(0)) => "ByBlock".to_string(),
        Some(draftcraft_engine::doc::HVal::Int(i)) => i.to_string(),
        // True colour kept in CECOLOR_RGB is shown as "Use Current" here
        _ => ".".into(),
    };
    Values {
        pattern: h.str("HPNAME", "ANSI31"),
        color,
        angle_deg: h.f64("HPANG", 0.0).to_degrees(),
        scale: h.f64("HPSCALE", 1.0),
        associative: h.i64("HPASSOC", 1) != 0,
        separate: h.i64("HPSEPARATE", 0) != 0,
        island: h.i64("HPISLANDDETECTION", 0),
        origin: h.i64("HPORIGINMODE", 0),
        annotative: h.i64("HPANNOTATIVE", 0) != 0,
        // CETRANSPARENCY reads back as "BYLAYER", "BYBLOCK" or a percentage.
        trans: match draftcraft_engine::sysvars::get(&app.session, "CETRANSPARENCY") {
            Some(Value::Number(n)) => n.as_i64().unwrap_or(-1),
            Some(Value::String(t)) if t.eq_ignore_ascii_case("BYBLOCK") => -2,
            _ => -1,
        },
        bg_index: h.i64("HPBACKGROUNDCOLOR", -1),
    }
}

/// A label for a colour value.
pub fn color_label(v: &str) -> String {
    COLORS.iter().find(|(k, _)| k.eq_ignore_ascii_case(v)).map_or_else(|| v.to_string(), |(_, n)| (*n).to_string())
}

/// Apply one change. Errors are echoed on the command line.
pub fn set(app: &mut CadApp, name: &str, value: Value) {
    if let Err(e) = app.session.execute("setvar", &json!({ "name": name, "value": value })) {
        app.session.echo(e.to_string());
    }
}

/// What the bar asked for this frame.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    /// Set one header/system variable (e.g. HPNAME, HPSCALE, HPANG, HPASSOC, …).
    Set(&'static str, Value),
    /// Switch boundary mode: true=Select objects, false=Pick internal point.
    Mode(bool),
    /// Finish (Enter).
    Done,
    /// Cancel (Esc).
    Cancel,
    /// Open the full Hatch/Gradient dialog; the running command is cancelled first.
    Dialog,
    /// Remove a previously picked boundary (click the area, or drop the last one).
    Remove,
    /// Copy pattern, scale, angle and colour from an existing hatch.
    MatchProp,
}

pub fn apply(app: &mut CadApp, a: Action) {
    match a {
        Action::Set("HPCOLOR", v) => {
            // Map HPCOLOR to CECOLOR in this implementation.
            set(app, "CECOLOR", v);
        }
        Action::Set(n, v) => set(app, n, v),
        Action::Mode(selecting) => {
            if boundary_prompt(app) != Some(selecting) {
                let k = if selecting { "Select objects" } else { "picK internal point" };
                if let Err(e) = app.session.input(Input::Keyword(k.into())) {
                    app.session.echo(e.to_string());
                }
            }
        }
        Action::Done => {
            app.cmd.buffer.clear();
            if let Err(e) = app.session.input(Input::Enter) {
                app.session.echo(e.to_string());
            }
        }
        Action::Cancel => app.session.cancel(),
        Action::Dialog => {
            let g = app.session.running.as_ref().is_some_and(|r| r.id == "gradient");
            app.session.cancel();
            crate::hatchdlg::open_create(app, g);
        }
        Action::Remove => {
            if let Err(e) = app.session.input(Input::Keyword("Remove".into())) {
                app.session.echo(e.to_string());
            }
        }
        Action::MatchProp => {
            if let Err(e) = app.session.input(Input::Keyword("Match properties".into())) {
                app.session.echo(e.to_string());
            }
        }
    }
}

/// A numeric text field committing on Enter or focus loss; returns the parsed value when changed.
fn num_field(ui: &mut egui::Ui, id: &str, value: f64, width: f32, label: egui::Id) -> Option<f64> {
    let key = egui::Id::unique(("hatchbar_field", id));
    let mut text: String = ui.data_mut(|d| d.get_temp(key)).unwrap_or_else(|| fmt(value));
    let r = ui.add(egui::TextEdit::singleline(&mut text).desired_width(width).id(key.with("edit"))).labelled_by(label);
    let mut out = None;
    if r.has_focus() || r.lost_focus() {
        ui.data_mut(|d| d.insert_temp(key, text.clone()));
    }
    if r.lost_focus() {
        ui.data_mut(|d| d.remove::<String>(key));
        out = text.trim().parse::<f64>().ok().filter(|v| v.is_finite() && (v - value).abs() > 1e-12);
    } else if !r.has_focus() {
        ui.data_mut(|d| d.remove::<String>(key));
    }
    out
}

pub fn fmt(v: f64) -> String {
    let s = format!("{v:.4}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s.is_empty() || s == "-0" { "0".into() } else { s.to_string() }
}

fn swatch(ui: &mut egui::Ui, c: Color32) {
    let (r, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
    ui.painter().rect_filled(r, 2.0, c);
    ui.painter().rect_stroke(r, 2.0, Stroke::new(1.0, Color32::from_gray(90)), egui::StrokeKind::Inside);
}

fn color32(app: &CadApp, v: &str) -> Color32 {
    use draftcraft_color::Color;
    let Ok(d) = app.session.doc() else { return Color32::GRAY };
    let layer = d.header.str("CLAYER", "0");
    let chosen = match v {
        "." => Color::from_aci(d.header.i64("CECOLOR", 256) as i16),
        _ => Color::parse(v).or_else(|| v.parse::<i16>().ok().map(Color::from_aci)).unwrap_or(Color::ByLayer),
    };
    let layer_color = d.layer(&layer).map(|l| l.color).unwrap_or(Color::Index(7));
    let rgb = chosen.resolve(layer_color, Color::Index(7));
    Color32::from_rgb(rgb.0, rgb.1, rgb.2)
}

/// Draw the Hatch Creation window while HATCH or GRADIENT picks boundaries: the pattern picker
/// together with every creation setting (boundaries, pattern, colour, scale, angle, origin,
/// islands, associativity, annotative, transparency, background), so they can be set before the
/// hatch is placed. A no-op when it shouldn't show now. `area` is the drawing area it opens beside.
pub fn show(app: &mut CadApp, ctx: &egui::Context, area: egui::Rect) {
    if !floating(app) {
        return;
    }
    let t = Tokens::get();
    let v = values(app);
    let selecting = boundary_prompt(app) == Some(true);
    let grad = app.session.running.as_ref().is_some_and(|r| r.id == "gradient");
    let mut actions = Vec::new();
    let width = 6.0 * 62.0;
    egui::Window::new(crate::tl!("Hatch Creation"))
        .id(egui::Id::unique("hatch_creation"))
        .collapsible(true)
        .resizable(false)
        .default_width(width)
        .default_pos(egui::pos2(area.max.x - width - 340.0, area.min.y + 120.0))
        .show(ctx, |ui| {
            ui.set_width(width);
            // Boundaries
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(crate::tl!("Boundaries")).color(t.text_dim));
                if ui
                    .selectable_label(!selecting, crate::tl!("Pick Points"))
                    .on_hover_text(crate::tl!("Pick an internal point of each area"))
                    .clicked()
                {
                    actions.push(Action::Mode(false));
                }
                if ui.selectable_label(selecting, crate::tl!("Select")).on_hover_text(crate::tl!("Select boundary objects")).clicked() {
                    actions.push(Action::Mode(true));
                }
                if ui.button(crate::tl!("Remove")).on_hover_text(crate::tl!("Remove a picked boundary")).clicked() {
                    actions.push(Action::Remove);
                }
            });
            ui.separator();
            if !grad {
                // Pattern: the swatch grid with its search, always shown.
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(crate::tl!("Pattern")).color(t.text_dim));
                    ui.strong(&v.pattern);
                });
                let fid = egui::Id::unique("hatch_bar_filter");
                let mut filter: String = ui.data_mut(|d| d.get_temp(fid)).unwrap_or_default();
                ui.add(egui::TextEdit::singleline(&mut filter).hint_text(crate::tl!("Search for pattern")).desired_width(f32::INFINITY))
                    .on_hover_text(crate::tl!("Search for pattern"));
                ui.data_mut(|d| d.insert_temp(fid, filter.clone()));
                let chosen = egui::ScrollArea::vertical()
                    .id_salt("hatch_creation_patterns")
                    .max_height(180.0)
                    .show(ui, |ui| crate::palettes::patterns::grid(ui, &v.pattern, &filter))
                    .inner;
                if let Some(n) = chosen {
                    actions.push(Action::Set("HPNAME", json!(n)));
                }
                ui.separator();
            }
            egui::Grid::new("hatch_creation_settings").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                if !grad {
                    // Colour (maps to CECOLOR)
                    ui.label(egui::RichText::new(crate::tl!("Colour")).color(t.text_dim));
                    ui.horizontal(|ui| {
                        swatch(ui, color32(app, &v.color));
                        ui.menu_button(format!("{} ▾", crate::i18n::t(&color_label(&v.color))), |ui| {
                            for (k, n) in COLORS {
                                ui.horizontal(|ui| {
                                    swatch(ui, color32(app, k));
                                    if ui.selectable_label(v.color.eq_ignore_ascii_case(k), crate::i18n::t(n)).clicked() {
                                        actions.push(Action::Set("HPCOLOR", json!(k)));
                                        ui.close();
                                    }
                                });
                            }
                        })
                        .response
                        .on_hover_text(crate::tl!("Hatch colour"));
                    });
                    ui.end_row();
                    let l = ui.label(egui::RichText::new(crate::tl!("Scale")).color(t.text_dim));
                    if let Some(s) = num_field(ui, "scale", v.scale, 80.0, l.id).filter(|s| *s > 0.0) {
                        actions.push(Action::Set("HPSCALE", json!(s)));
                    }
                    ui.end_row();
                    let l = ui.label(egui::RichText::new(crate::tl!("Angle")).color(t.text_dim));
                    if let Some(a) = num_field(ui, "angle", v.angle_deg, 80.0, l.id) {
                        actions.push(Action::Set("HPANG", json!(a)));
                    }
                    ui.end_row();
                }
                // Origin
                let l = ui.label(egui::RichText::new(crate::tl!("Origin")).color(t.text_dim));
                let origin = usize::try_from(v.origin).ok().and_then(|i| ORIGINS.get(i)).copied().unwrap_or(ORIGINS[0]);
                craft_ui::ComboBox::from_id_salt("hatch_creation_origin")
                    .selected_text(crate::i18n::t(origin))
                    .show_ui(ui, |ui| {
                        for (i, n) in ORIGINS.iter().enumerate() {
                            if ui.selectable_label(v.origin == i as i64, crate::i18n::t(n)).clicked() {
                                actions.push(Action::Set("HPORIGINMODE", json!(i)));
                            }
                        }
                    })
                    .response
                    .labelled_by(l.id);
                ui.end_row();
                // Island detection
                let l = ui.label(egui::RichText::new(crate::tl!("Island detection")).color(t.text_dim));
                let island = usize::try_from(v.island).ok().and_then(|i| ISLANDS.get(i)).copied().unwrap_or(ISLANDS[0]);
                craft_ui::ComboBox::from_id_salt("hatch_creation_islands")
                    .selected_text(crate::i18n::t(island))
                    .show_ui(ui, |ui| {
                        for (i, n) in ISLANDS.iter().enumerate() {
                            if ui.selectable_label(v.island == i as i64, crate::i18n::t(n)).clicked() {
                                actions.push(Action::Set("HPISLANDDETECTION", json!(i)));
                            }
                        }
                    })
                    .response
                    .labelled_by(l.id);
                ui.end_row();
                // Transparency
                ui.label(egui::RichText::new(crate::tl!("Transparency")).color(t.text_dim));
                ui.horizontal(|ui| {
                    let bylayer = v.trans == -1;
                    let byblock = v.trans == -2;
                    if ui.radio(bylayer, crate::tl!("ByLayer")).clicked() {
                        actions.push(Action::Set("CETRANSPARENCY", json!("ByLayer")));
                    }
                    if ui.radio(byblock, crate::tl!("ByBlock")).clicked() {
                        actions.push(Action::Set("CETRANSPARENCY", json!("ByBlock")));
                    }
                    if ui.radio(!bylayer && !byblock, crate::tl!("Value")).clicked() && (bylayer || byblock) {
                        actions.push(Action::Set("CETRANSPARENCY", json!(0)));
                    }
                });
                ui.end_row();
                ui.label("");
                let mut pct = if v.trans >= 0 { v.trans as f64 } else { 0.0 };
                ui.add_enabled_ui(v.trans >= 0, |ui| {
                    if ui.add(egui::Slider::new(&mut pct, 0.0..=90.0).text("%")).changed() {
                        actions.push(Action::Set("CETRANSPARENCY", json!(pct.round() as i64)));
                    }
                });
                ui.end_row();
                // Background colour
                ui.label(egui::RichText::new(crate::tl!("Background")).color(t.text_dim));
                let bg_label =
                    if v.bg_index < 0 { crate::tl!("None").to_string() } else { crate::i18n::t(&color_label(&v.bg_index.to_string())).to_string() };
                ui.menu_button(format!("{bg_label} ▾"), |ui| {
                    if ui.selectable_label(v.bg_index < 0, crate::tl!("None")).clicked() {
                        actions.push(Action::Set("HPBACKGROUNDCOLOR", json!(-1)));
                        ui.close();
                    }
                    for (k, n) in COLORS {
                        if let Ok(aci) = k.parse::<i64>() {
                            ui.horizontal(|ui| {
                                swatch(ui, color32(app, k));
                                if ui.selectable_label(v.bg_index == aci, crate::i18n::t(n)).clicked() {
                                    actions.push(Action::Set("HPBACKGROUNDCOLOR", json!(aci)));
                                    ui.close();
                                }
                            });
                        }
                    }
                })
                .response
                .on_hover_text(crate::tl!("Background colour"));
                ui.end_row();
            });
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                let mut assoc = v.associative;
                if ui.checkbox(&mut assoc, crate::tl!("Associative")).changed() {
                    actions.push(Action::Set("HPASSOC", json!(i64::from(assoc))));
                }
                let mut ann = v.annotative;
                if ui.checkbox(&mut ann, crate::tl!("Annotative")).changed() {
                    actions.push(Action::Set("HPANNOTATIVE", json!(i64::from(ann))));
                }
                let mut sep = v.separate;
                if ui.checkbox(&mut sep, crate::tl!("Create separate hatches")).changed() {
                    actions.push(Action::Set("HPSEPARATE", json!(i64::from(sep))));
                }
                if ui.button(crate::tl!("Match Properties")).on_hover_text(crate::tl!("Copy properties from an existing hatch")).clicked() {
                    actions.push(Action::MatchProp);
                }
            });
            ui.separator();
            ui.horizontal(|ui| {
                if ui.link(crate::tl!("Hatch and Gradient dialog…")).clicked() {
                    actions.push(Action::Dialog);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button(crate::tl!("Cancel")).on_hover_text(crate::tl!("Cancel (Esc)")).clicked() {
                        actions.push(Action::Cancel);
                    }
                    let done = ui
                        .add(egui::Button::new(egui::RichText::new(crate::tl!("Close")).strong().color(Color32::WHITE)).fill(t.accent))
                        .on_hover_text(crate::tl!("Close Hatch Creation (Enter)"));
                    if done.clicked() {
                        actions.push(Action::Done);
                    }
                });
            });
        });
    for a in actions {
        apply(app, a);
    }
}

/// The Hatch Creation ribbon tab's body: Boundaries, Pattern (gallery + Hatch Library), Properties,
/// Origin, Options and Close Hatch Creation. Drawn in the ribbon's panel area.
pub fn ribbon_body(app: &mut CadApp, ui: &mut egui::Ui, body: egui::Rect) {
    if !shown(app) {
        return;
    }
    let t = Tokens::get();
    let v = values(app);
    let selecting = boundary_prompt(app) == Some(true);
    let grad = app.session.running.as_ref().is_some_and(|r| r.id == "gradient");
    let mut actions = Vec::new();
    let title_h = 18.0;
    ui.scope_builder(egui::UiBuilder::new().max_rect(body), |ui| {
        ui.set_clip_rect(body);
        ui.spacing_mut().item_spacing = vec2(6.0, 2.0);
        ui.horizontal(|ui| {
            ui.set_min_height(body.height());
            // Boundaries
            ribbon_panel(
                ui,
                "Boundaries",
                200.0,
                title_h,
                |ui, actions| {
                    ui.horizontal(|ui| {
                        if ui
                            .selectable_label(!selecting, crate::tl!("Pick Points"))
                            .on_hover_text(crate::tl!("Pick an internal point of each area"))
                            .clicked()
                        {
                            actions.push(Action::Mode(false));
                        }
                        if ui.selectable_label(selecting, crate::tl!("Select")).on_hover_text(crate::tl!("Select boundary objects")).clicked() {
                            actions.push(Action::Mode(true));
                        }
                        if ui.button(crate::tl!("Remove")).on_hover_text(crate::tl!("Remove a picked boundary")).clicked() {
                            actions.push(Action::Remove);
                        }
                    });
                },
                &mut actions,
            );
            // Pattern
            if !grad {
                ribbon_panel(
                    ui,
                    "Pattern",
                    280.0,
                    title_h,
                    |ui, actions| {
                        ui.horizontal(|ui| {
                            if let Some(n) = crate::palettes::patterns::strip(ui, &v.pattern, 44.0) {
                                actions.push(Action::Set("HPNAME", json!(n)));
                            }
                            ui.menu_button(crate::tl!("Hatch Library"), |ui| {
                                ui.set_min_width(6.0 * 62.0);
                                let fid = egui::Id::unique("hatch_ribbon_library_filter");
                                let mut filter: String = ui.data_mut(|d| d.get_temp(fid)).unwrap_or_default();
                                ui.add(
                                    egui::TextEdit::singleline(&mut filter).hint_text(crate::tl!("Search for pattern")).desired_width(f32::INFINITY),
                                )
                                .on_hover_text(crate::tl!("Search for pattern"));
                                ui.data_mut(|d| d.insert_temp(fid, filter.clone()));
                                let chosen = egui::ScrollArea::vertical()
                                    .max_height(240.0)
                                    .show(ui, |ui| crate::palettes::patterns::grid(ui, &v.pattern, &filter))
                                    .inner;
                                if let Some(n) = chosen {
                                    actions.push(Action::Set("HPNAME", json!(n)));
                                    ui.close();
                                }
                            });
                        });
                    },
                    &mut actions,
                );
            }
            // Properties
            ribbon_panel(
                ui,
                "Properties",
                280.0,
                title_h,
                |ui, actions| {
                    if !grad {
                        ui.horizontal(|ui| {
                            let typ_l = ui.label(egui::RichText::new(crate::tl!("Type")).color(t.text_dim));
                            let typ = if v.pattern.eq_ignore_ascii_case("SOLID") { "Solid" } else { "Hatch Pattern" };
                            craft_ui::ComboBox::from_id_salt("hatch_ribbon_type")
                                .selected_text(crate::i18n::t(typ))
                                .width(110.0)
                                .show_ui(ui, |ui| {
                                    if ui.selectable_label(!v.pattern.eq_ignore_ascii_case("SOLID"), crate::tl!("Hatch Pattern")).clicked()
                                        && v.pattern.eq_ignore_ascii_case("SOLID")
                                    {
                                        actions.push(Action::Set("HPNAME", json!("ANSI31")));
                                    }
                                    if ui.selectable_label(v.pattern.eq_ignore_ascii_case("SOLID"), crate::tl!("Solid")).clicked() {
                                        actions.push(Action::Set("HPNAME", json!("SOLID")));
                                    }
                                })
                                .response
                                .labelled_by(typ_l.id);
                            ui.label(egui::RichText::new(crate::tl!("Colour")).color(t.text_dim));
                            swatch(ui, color32(app, &v.color));
                            ui.menu_button(format!("{} ▾", crate::i18n::t(&color_label(&v.color))), |ui| {
                                for (k, n) in COLORS {
                                    ui.horizontal(|ui| {
                                        swatch(ui, color32(app, k));
                                        if ui.selectable_label(v.color.eq_ignore_ascii_case(k), crate::i18n::t(n)).clicked() {
                                            actions.push(Action::Set("HPCOLOR", json!(k)));
                                            ui.close();
                                        }
                                    });
                                }
                            })
                            .response
                            .on_hover_text(crate::tl!("Hatch colour"));
                        });
                        ui.horizontal(|ui| {
                            let l = ui.label(egui::RichText::new(crate::tl!("Angle")).color(t.text_dim));
                            if let Some(a) = num_field(ui, "ribbon_angle", v.angle_deg, 56.0, l.id) {
                                actions.push(Action::Set("HPANG", json!(a)));
                            }
                            let l = ui.label(egui::RichText::new(crate::tl!("Scale")).color(t.text_dim));
                            if let Some(s) = num_field(ui, "ribbon_scale", v.scale, 56.0, l.id).filter(|s| *s > 0.0) {
                                actions.push(Action::Set("HPSCALE", json!(s)));
                            }
                            let trans_l = ui.label(egui::RichText::new(crate::tl!("Transparency")).color(t.text_dim));
                            let mut pct = if v.trans >= 0 { v.trans as f64 } else { 0.0 };
                            if ui
                                .add(egui::DragValue::new(&mut pct).range(0.0..=90.0).speed(1.0).suffix("%").max_decimals(0))
                                .labelled_by(trans_l.id)
                                .changed()
                            {
                                actions.push(Action::Set("CETRANSPARENCY", json!(pct.round() as i64)));
                            }
                        });
                    }
                },
                &mut actions,
            );
            // Origin
            ribbon_panel(
                ui,
                "Origin",
                130.0,
                title_h,
                |ui, actions| {
                    let origin_l = ui.label(egui::RichText::new(crate::tl!("Origin")).color(t.text_dim));
                    let origin = usize::try_from(v.origin).ok().and_then(|i| ORIGINS.get(i)).copied().unwrap_or(ORIGINS[0]);
                    craft_ui::ComboBox::from_id_salt("hatch_ribbon_origin")
                        .selected_text(crate::i18n::t(origin))
                        .width(118.0)
                        .show_ui(ui, |ui| {
                            for (i, n) in ORIGINS.iter().enumerate() {
                                if ui.selectable_label(v.origin == i as i64, crate::i18n::t(n)).clicked() {
                                    actions.push(Action::Set("HPORIGINMODE", json!(i)));
                                }
                            }
                        })
                        .response
                        .labelled_by(origin_l.id);
                },
                &mut actions,
            );
            // Options
            ribbon_panel(
                ui,
                "Options",
                220.0,
                title_h,
                |ui, actions| {
                    ui.horizontal(|ui| {
                        let mut ann = v.annotative;
                        if ui.checkbox(&mut ann, crate::tl!("Annotative")).changed() {
                            actions.push(Action::Set("HPANNOTATIVE", json!(i64::from(ann))));
                        }
                        let mut assoc = v.associative;
                        if ui.checkbox(&mut assoc, crate::tl!("Associative")).changed() {
                            actions.push(Action::Set("HPASSOC", json!(i64::from(assoc))));
                        }
                    });
                    if ui.button(crate::tl!("Match Properties")).on_hover_text(crate::tl!("Copy properties from an existing hatch")).clicked() {
                        actions.push(Action::MatchProp);
                    }
                },
                &mut actions,
            );
            // Close
            ribbon_panel(
                ui,
                "Close",
                150.0,
                title_h,
                |ui, actions| {
                    let done = ui
                        .add(egui::Button::new(egui::RichText::new(crate::tl!("Close Hatch Creation")).strong().color(Color32::WHITE)).fill(t.accent))
                        .on_hover_text(crate::tl!("Close Hatch Creation (Enter)"));
                    if done.clicked() {
                        actions.push(Action::Done);
                    }
                },
                &mut actions,
            );
        });
    });
    for a in actions {
        apply(app, a);
    }
}

fn ribbon_panel(
    ui: &mut egui::Ui,
    title: &str,
    width: f32,
    title_h: f32,
    add: impl FnOnce(&mut egui::Ui, &mut Vec<Action>),
    actions: &mut Vec<Action>,
) {
    let t = Tokens::get();
    let h = ui.available_height();
    ui.allocate_ui_with_layout(vec2(width, h), egui::Layout::top_down(egui::Align::Min), |ui| {
        let tools = (h - title_h).max(20.0);
        ui.allocate_ui_with_layout(vec2(width, tools), egui::Layout::top_down(egui::Align::Min), |ui| {
            add(ui, actions);
        });
        ui.with_layout(egui::Layout::bottom_up(egui::Align::Center), |ui| {
            ui.label(egui::RichText::new(crate::i18n::t(title)).small().color(t.text_dim));
        });
    });
    let (r, _) = ui.allocate_exact_size(vec2(8.0, h), egui::Sense::hover());
    ui.painter().vline(r.center().x, r.y_range().shrink(4.0), egui::Stroke::new(1.0, t.border));
}

#[cfg(test)]
mod tests;
