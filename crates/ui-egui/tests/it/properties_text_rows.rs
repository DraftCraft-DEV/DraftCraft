//! The Properties palette's Text rows: Style and Justify for TEXT and MTEXT, Obliquing for TEXT,
//! for one text or several of one type, with *VARIES* where they differ. A choice goes to every
//! selected text, and Justify keeps the point each text is placed by.

use draftcraft_engine::Session;
use draftcraft_engine::doc::{EntityKind, HAlign, Handle, VAlign};
use draftcraft_geom::Vec2;
use draftcraft_ui_egui::{CadApp, Services, theme};
use egui::accesskit::Role;
use egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable, by};
use serde_json::json;

fn palettes(app: CadApp) -> Harness<'static, CadApp> {
    let mut h = Harness::builder().with_size(vec2(420.0, 1400.0)).with_context_setup(|ctx| theme::install_fonts(ctx, "en")).build_ui_state(
        |ui, app: &mut CadApp| {
            app.logic(&ui.ctx().clone());
            draftcraft_ui_egui::palettes::right_palettes(app, ui);
        },
        app,
    );
    h.run_steps(4);
    h
}

fn app() -> CadApp {
    let mut app = CadApp::new(Session::default(), Services::default());
    // The Windows layout keeps the docked palettes closed; these tests use them.
    app.ui.show_toolsets = true;
    app.ui.show_palettes = true;
    app
}

fn add(app: &mut CadApp, command: &str, params: serde_json::Value) -> Handle {
    let r = app.run(command, params).unwrap();
    Handle::parse_hex(r["handle"].as_str().unwrap()).unwrap()
}

fn select(h: &mut Harness<'static, CadApp>, hs: &[Handle]) {
    let ids: Vec<String> = hs.iter().map(|h| h.hex()).collect();
    h.state_mut().run("select", json!({ "handles": ids })).unwrap();
    h.run_steps(4);
}

/// What the row labelled `row` shows: its menu button's label or its text box's value. `None`
/// when there is no such row.
fn row(h: &Harness<'static, CadApp>, row: &str) -> Option<String> {
    let mut after_label = false;
    for n in h.root().children_recursive() {
        let a = n.accesskit_node();
        let role = format!("{:?}", a.role());
        let label = a.label().unwrap_or_default().to_string();
        let value = a.value().unwrap_or_default().to_string();
        if role.contains("Label") && (label == row || value == row) {
            after_label = true;
            continue;
        }
        if after_label && role.contains("Button") && !label.is_empty() {
            return Some(label);
        }
        if after_label && role.contains("TextInput") {
            return Some(value);
        }
    }
    None
}

fn text(app: &CadApp, h: Handle) -> draftcraft_engine::doc::Text {
    match &app.session.doc().unwrap().entity(h).unwrap().kind {
        EntityKind::Text(t) => t.clone(),
        k => panic!("not text: {k:?}"),
    }
}

fn attach(app: &CadApp, h: Handle) -> u8 {
    match &app.session.doc().unwrap().entity(h).unwrap().kind {
        EntityKind::MText(m) => m.attach,
        k => panic!("not mtext: {k:?}"),
    }
}

/// Open the menu of the row showing `shown` and choose `item` in it.
fn choose(h: &mut Harness<'static, CadApp>, shown: &str, item: &str) {
    h.get(by().role(Role::Button).label(shown)).click();
    h.run_steps(3);
    h.get(by().role(Role::Button).label(item)).click();
    h.run_steps(4);
}

/// The text box showing `shown`.
fn field<'h>(h: &'h Harness<'static, CadApp>, shown: &'h str) -> egui_kittest::Node<'h> {
    h.get(by().role(Role::TextInput).value(shown))
}

#[test]
fn several_texts_show_their_style_justify_and_obliquing_and_take_a_new_justification() {
    let mut app = app();
    let a = add(&mut app, "text", json!({ "at": [0, 0], "text": "Upper right", "height": 2.5, "justify": "TR" }));
    let b = add(&mut app, "text", json!({ "at": [0, 10], "text": "Left", "height": 2.5 }));
    // A second style (STYLE makes it current, so after the texts).
    app.run("style", json!({ "name": "Notes", "font": "txt" })).unwrap();
    let mut h = palettes(app);
    select(&mut h, &[a, b]);
    assert_eq!(row(&h, "Style").as_deref(), Some("Standard"));
    assert_eq!(row(&h, "Justify").as_deref(), Some("*VARIES*"), "TR and Left");
    assert_eq!(row(&h, "Obliquing").as_deref(), Some("0.0000"));

    // Middle center for both: each keeps the point it is placed by.
    choose(&mut h, "*VARIES*", "Middle center");
    for (t, at) in [(a, Vec2::new(0.0, 0.0)), (b, Vec2::new(0.0, 10.0))] {
        let t = text(h.state(), t);
        assert_eq!((t.halign, t.valign), (HAlign::Center, VAlign::Middle));
        assert!(t.justify_point().dist(at) < 1e-12, "{:?}", t.justify_point());
    }
    assert_eq!(row(&h, "Justify").as_deref(), Some("Middle center"));

    // Another style for both.
    choose(&mut h, "Standard", "Notes");
    assert!([a, b].iter().all(|t| text(h.state(), *t).style == "Notes"));
    assert_eq!(row(&h, "Style").as_deref(), Some("Notes"));

    // One text's own: its justification by name.
    select(&mut h, &[a]);
    assert_eq!(row(&h, "Justify").as_deref(), Some("Middle center"));
    choose(&mut h, "Middle center", "Fit");
    assert_eq!(text(h.state(), a).halign, HAlign::Fit);
    assert_eq!(row(&h, "Justify").as_deref(), Some("Fit"));
}

#[test]
fn texts_with_different_obliquing_show_varies_and_take_a_typed_angle() {
    let mut app = app();
    let a = add(&mut app, "text", json!({ "at": [0, 0], "text": "A", "height": 2 }));
    let b = add(&mut app, "text", json!({ "at": [0, 10], "text": "B", "height": 2 }));
    app.run("properties.set", json!({ "handles": [a.hex()], "oblique": 10 })).unwrap();
    let mut h = palettes(app);
    select(&mut h, &[a, b]);
    assert_eq!(row(&h, "Obliquing").as_deref(), Some("*VARIES*"));
    field(&h, "*VARIES*").focus();
    h.run_steps(2);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.run_steps(1);
    field(&h, "*VARIES*").type_text("-20");
    h.run_steps(2);
    h.key_press(egui::Key::Enter);
    h.run_steps(4);
    for t in [a, b] {
        assert!((text(h.state(), t).oblique - (-20f64).to_radians()).abs() < 1e-12);
    }
    assert_eq!(row(&h, "Obliquing").as_deref(), Some("-20.0000"));
}

#[test]
fn mtext_shows_style_and_justify_and_no_obliquing() {
    let mut app = app();
    let a = add(&mut app, "mtext", json!({ "at": [0, 0], "text": "First", "height": 2 }));
    let b = add(&mut app, "mtext", json!({ "at": [0, 10], "text": "Second", "height": 2, "justify": "BR" }));
    let mut h = palettes(app);
    select(&mut h, &[a]);
    assert_eq!(row(&h, "Style").as_deref(), Some("Standard"));
    assert_eq!(row(&h, "Justify").as_deref(), Some("Top left"));
    assert_eq!(row(&h, "Obliquing"), None);
    select(&mut h, &[a, b]);
    assert_eq!(row(&h, "Justify").as_deref(), Some("*VARIES*"));
    choose(&mut h, "*VARIES*", "Bottom center");
    assert_eq!((attach(h.state(), a), attach(h.state(), b)), (8, 8));
    assert_eq!(row(&h, "Justify").as_deref(), Some("Bottom center"));
}

#[test]
fn text_and_mtext_together_have_no_text_rows() {
    let mut app = app();
    let a = add(&mut app, "text", json!({ "at": [0, 0], "text": "Single", "height": 2 }));
    let b = add(&mut app, "mtext", json!({ "at": [0, 10], "text": "Multi", "height": 2 }));
    let mut h = palettes(app);
    select(&mut h, &[a, b]);
    assert!(h.query_by_label("Color").is_some(), "the General rows are there");
    for label in ["Style", "Justify", "Obliquing"] {
        assert_eq!(row(&h, label), None, "{label}");
    }
}
