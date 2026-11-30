//! The Field dialog (FIELD, and Insert Field in the text editor's shortcut menu): pick a field by
//! category and name, its format (or the object and property it shows), see its value, and put it
//! in the drawing or in the text being edited. The fields are the engine's
//! ([`draftcraft_engine::fields`]).

use draftcraft_engine::fields::{self, Category, FIELDS, Kind, OBJECT_PROPERTIES};
use egui::vec2;

use crate::CadApp;

/// Where the field goes when the dialog's OK is pressed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Target {
    /// A new multiline text placed in the drawing (FIELD).
    #[default]
    Insert,
    /// The text open in the in-place editor, at its caret.
    Editor,
}

/// The dialog's choices.
#[derive(Clone, Debug, Default)]
pub struct FieldDlgState {
    pub target: Target,
    /// The category listed (`None`: All).
    pub category: Option<Category>,
    /// The field chosen (index into [`FIELDS`]).
    pub field: usize,
    /// The format chosen (index into the field's formats).
    pub format: usize,
    /// The system variable a SystemVariable field shows.
    pub sysvar: String,
    /// The object an Object field shows, and its property (index into [`OBJECT_PROPERTIES`]).
    pub object: Option<draftcraft_doc::Handle>,
    pub property: usize,
    /// Hidden while an object is picked in the drawing ([`resume`] brings it back).
    picking: bool,
    /// The drawing it was opened on.
    uid: u64,
}

/// Open the dialog for `target`.
pub fn open(app: &mut CadApp, target: Target) {
    let uid = app.session.state().map(|s| s.uid).unwrap_or_default();
    let date = FIELDS.iter().position(|f| f.name == "Date").unwrap_or(0);
    app.field_dlg = Some(FieldDlgState { target, field: date, sysvar: "CLAYER".into(), uid, ..FieldDlgState::default() });
    app.ui.dialog = Some("field".into());
}

/// The field's kind of value and formats for the current choices.
fn kind_of(st: &FieldDlgState) -> Kind {
    let f = FIELDS.get(st.field).map(|f| (f.name, f.kind));
    match f {
        Some(("Object", _)) => OBJECT_PROPERTIES.get(st.property).map_or(Kind::Text, |p| p.1),
        Some((_, k)) => k,
        None => Kind::Text,
    }
}

/// The field code of the current choices; `None` while an Object field has no object.
pub fn code(st: &FieldDlgState) -> Option<String> {
    let f = FIELDS.get(st.field)?;
    let format = fields::formats(kind_of(st)).get(st.format).map_or("", |f| f.1);
    match f.name {
        "Object" => Some(fields::object_code(st.object?, OBJECT_PROPERTIES.get(st.property)?.0, format)),
        "SystemVariable" => {
            let v = st.sysvar.trim();
            (!v.is_empty()).then(|| fields::var_code(v, format))
        }
        n => Some(fields::var_code(n, format)),
    }
}

/// Hide the dialog and pick the object of an Object field.
fn start_pick(app: &mut CadApp) {
    let Some(st) = app.field_dlg.as_mut() else { return };
    st.picking = true;
    app.session.dialog_pick = None;
    app.ui.dialog = None;
    app.start("dlgpick");
    if app.session.running.is_some()
        && let Err(e) = app.session.input(draftcraft_engine::Input::Keyword("objecT".into()))
    {
        app.session.echo(e.to_string());
    }
}

/// Every frame: once the object pick has ended, take the object and bring the dialog back.
pub fn resume(app: &mut CadApp) {
    if !app.field_dlg.as_ref().is_some_and(|s| s.picking) || app.session.running.is_some() {
        return;
    }
    let picked = app.session.dialog_pick.take().and_then(|p| p.handles.first().copied());
    let Some(st) = app.field_dlg.as_mut() else { return };
    st.picking = false;
    if picked.is_some() {
        st.object = picked;
    }
    app.ui.dialog = Some("field".into());
}

/// OK: the field goes in the drawing (FIELD asks where) or in the edited text.
fn ok(app: &mut CadApp, st: &FieldDlgState) {
    let Some(code) = code(st) else { return };
    match st.target {
        Target::Editor => app.field_insert = Some(code),
        Target::Insert => {
            // Straight to the engine's FIELD: `app.start` would route "field" back to this dialog.
            if let Err(e) = app.session.start("field") {
                app.session.echo(e.to_string());
            }
            if app.session.running.is_some()
                && let Err(e) = app.session.input(draftcraft_engine::Input::Text(code))
            {
                app.session.echo(e.to_string());
            }
        }
    }
}

pub fn dialog(app: &mut CadApp, ctx: &egui::Context, open: &mut bool) {
    if app.field_dlg.is_none() {
        self::open(app, Target::Insert);
    }
    let here = app.session.state().map(|s| s.uid).ok();
    let Some(mut st) = app.field_dlg.take().filter(|s| Some(s.uid) == here) else {
        *open = false;
        return;
    };
    let t = crate::theme::Tokens::get();
    let (mut pressed_ok, mut cancel, mut pick) = (false, false, false);
    egui::Window::new(crate::tl!("Field")).id(egui::Id::unique("field_dialog")).open(open).collapsible(false).resizable(false).show(ctx, |ui| {
        crate::rtl::body(ui, |ui| {
            ui.horizontal_top(|ui| {
                // Category and names.
                ui.vertical(|ui| {
                    ui.set_width(200.0);
                    ui.label(crate::tl!("Field category:"));
                    let shown = st.category.map_or_else(|| crate::tl!("All"), |c| crate::i18n::t(c.label()));
                    craft_ui::ComboBox::from_id_salt("field_category").selected_text(shown).width(200.0).show_ui(ui, |ui| {
                        ui.selectable_value(&mut st.category, None, crate::tl!("All"));
                        for c in Category::ALL {
                            ui.selectable_value(&mut st.category, Some(c), crate::i18n::t(c.label()));
                        }
                    });
                    ui.add_space(4.0);
                    ui.label(crate::tl!("Field names:"));
                    egui::Frame::NONE.stroke(egui::Stroke::new(1.0, t.border)).show(ui, |ui| {
                        egui::ScrollArea::vertical().id_salt("field_names").max_height(260.0).min_scrolled_height(260.0).show(ui, |ui| {
                            ui.set_width(196.0);
                            for (i, f) in FIELDS.iter().enumerate() {
                                if st.category.is_some_and(|c| c != f.category) {
                                    continue;
                                }
                                if ui.selectable_label(st.field == i, f.name).clicked() && st.field != i {
                                    st.field = i;
                                    st.format = 0;
                                }
                            }
                        });
                    });
                });
                ui.add_space(12.0);
                // What the field shows and how.
                ui.vertical(|ui| {
                    ui.set_width(260.0);
                    let name = FIELDS.get(st.field).map_or("", |f| f.name);
                    match name {
                        "Object" => {
                            ui.label(crate::tl!("Object:"));
                            ui.horizontal(|ui| {
                                let editor = st.target == Target::Editor;
                                let b = ui
                                    .add_enabled(!editor, egui::Button::new(crate::tl!("Select object")))
                                    .on_disabled_hover_text(crate::tl!("Close the text editor to pick an object for a field."));
                                pick |= b.clicked();
                                let what = st
                                    .object
                                    .and_then(|h| {
                                        app.session.doc().ok().and_then(|d| d.entity(h)).map(|e| format!("{} ({})", e.kind.type_name(), h.hex()))
                                    })
                                    .unwrap_or_else(|| crate::tl!("none").to_string());
                                ui.label(what);
                            });
                            ui.add_space(4.0);
                            ui.label(crate::tl!("Property:"));
                            egui::ScrollArea::vertical().id_salt("field_props").max_height(120.0).show(ui, |ui| {
                                for (i, (p, _)) in OBJECT_PROPERTIES.iter().enumerate() {
                                    if ui.selectable_label(st.property == i, *p).clicked() && st.property != i {
                                        st.property = i;
                                        st.format = 0;
                                    }
                                }
                            });
                        }
                        "SystemVariable" => {
                            ui.label(crate::tl!("System variable:"));
                            ui.add(egui::TextEdit::singleline(&mut st.sysvar).desired_width(240.0));
                        }
                        _ => {}
                    }
                    ui.add_space(4.0);
                    ui.label(crate::tl!("Format:"));
                    egui::ScrollArea::vertical().id_salt("field_formats").max_height(150.0).show(ui, |ui| {
                        for (i, (label, _)) in fields::formats(kind_of(&st)).iter().enumerate() {
                            let shown = if label.contains(['d', 'M', 'y', 'h', 'H']) && kind_of(&st) == Kind::Date {
                                (*label).to_string()
                            } else {
                                crate::i18n::t(label).to_string()
                            };
                            if ui.selectable_label(st.format == i, shown).clicked() {
                                st.format = i;
                            }
                        }
                    });
                    ui.add_space(6.0);
                    ui.label(crate::tl!("Preview:"));
                    let value = code(&st)
                        .map(|c| {
                            fields::value_of(&app.session, &c, 0)
                                .map_or_else(|| fields::INVALID.to_string(), |v| if v.is_empty() { fields::EMPTY.into() } else { v })
                        })
                        .unwrap_or_default();
                    egui::Frame::NONE.fill(t.field).inner_margin(egui::Margin::same(4)).show(ui, |ui| {
                        ui.set_width(250.0);
                        ui.label(value);
                    });
                });
            });
            ui.add_space(6.0);
            ui.label(crate::tl!("Field expression:"));
            let mut expr = code(&st).unwrap_or_default();
            ui.add(egui::TextEdit::singleline(&mut expr).desired_width(472.0).interactive(false).font(egui::TextStyle::Monospace));
            ui.add_space(6.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                cancel |= ui.add(egui::Button::new(crate::tl!("Cancel")).min_size(vec2(80.0, 0.0))).clicked();
                let ready = code(&st).is_some();
                pressed_ok |= ui.add_enabled(ready, egui::Button::new(crate::tl!("OK")).min_size(vec2(80.0, 0.0))).clicked();
            });
        })
    });
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        cancel = true;
    }
    if pick {
        app.field_dlg = Some(st);
        start_pick(app);
        return;
    }
    if pressed_ok {
        *open = false;
        ok(app, &st);
        return;
    }
    if cancel {
        *open = false;
        return;
    }
    if *open {
        app.field_dlg = Some(st);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// OK puts the field in the drawing: it starts the engine's FIELD with the code, which then asks
    /// where (it must not route "field" back to the dialog, as `CadApp::start` would).
    #[test]
    fn ok_starts_field_with_the_code() {
        let mut app = CadApp::new(draftcraft_engine::Session::new(), crate::Services::default());
        app.session.execute("new", &serde_json::Value::Null).ok();
        open(&mut app, Target::Insert);
        let st = app.field_dlg.clone().unwrap();
        ok(&mut app, &st);
        assert_eq!(app.session.running.as_ref().map(|r| r.id.as_str()), Some("field"), "FIELD waits for the point");
        app.session.input(draftcraft_engine::Input::Point(draftcraft_geom::Vec2::new(1.0, 1.0))).unwrap();
        assert!(app.session.running.is_none());
        let d = app.session.doc().unwrap();
        assert!(d.model.iter().any(|e| matches!(&e.kind, draftcraft_doc::EntityKind::MText(_))), "the field's text is placed");
    }

    #[test]
    fn codes_follow_the_choices() {
        let mut st = FieldDlgState { field: FIELDS.iter().position(|f| f.name == "Date").unwrap(), ..FieldDlgState::default() };
        assert_eq!(code(&st).as_deref(), Some("%<\\AcVar Date \\f \"d/M/yyyy\">%"));
        st.field = FIELDS.iter().position(|f| f.name == "SystemVariable").unwrap();
        st.format = 0;
        st.sysvar = "CLAYER".into();
        assert_eq!(code(&st).as_deref(), Some("%<\\AcVar CLAYER>%"));
        st.sysvar = " ".into();
        assert_eq!(code(&st), None);
        st.field = FIELDS.iter().position(|f| f.name == "Object").unwrap();
        assert_eq!(code(&st), None, "no object yet");
        st.object = Some(draftcraft_doc::Handle(0x1F));
        st.property = OBJECT_PROPERTIES.iter().position(|p| p.0 == "Area").unwrap();
        st.format = 3;
        assert_eq!(code(&st).as_deref(), Some("%<\\AcObjProp Object(%<\\_ObjId 1F>%).Area \\f \"%lu2%pr2\">%"));
    }
}
