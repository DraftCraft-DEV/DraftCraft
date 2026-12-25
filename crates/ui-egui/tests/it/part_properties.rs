//! The Properties palette's Part section: the selected parts' data, `*VARIES*` where they differ,
//! and a typed field set through PARTDATA.

use draftcraft_engine::Session;
use draftcraft_ui_egui::{CadApp, Services, theme};
use egui::{Key, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{Queryable, by};
use serde_json::{Value, json};

/// Two parts, `m1` and `m2`, each a square with its own grade; the handles of their copies.
fn app() -> (CadApp, Vec<String>) {
    let mut app = CadApp::new(Session::default(), Services::default());
    app.ui.show_palettes = true;
    let mut copies = Vec::new();
    for (i, grade) in [(1, "S355"), (2, "S275")] {
        let x = f64::from(i) * 20.0;
        let r = app.run("pline", json!({ "vertices": [[x, 0], [x + 10.0, 0], [x + 10.0, 10], [x, 10]], "closed": true })).unwrap();
        let h = r["handles"].get(0).or_else(|| r.get("handle")).cloned().unwrap_or(Value::Null);
        let p = json!({ "handles": [h], "mark": format!("m{i}"), "grade": grade, "order": "J1", "quantity": 2 });
        copies.push(app.run("makepart", p).unwrap()["insert"].as_str().unwrap().to_string());
    }
    (app, copies)
}

fn palettes(mut app: CadApp, select: &[String]) -> Harness<'static, CadApp> {
    app.run("select", json!({ "handles": select })).unwrap();
    let mut h = Harness::builder().with_size(vec2(400.0, 1800.0)).with_context_setup(|ctx| theme::install_fonts(ctx, "en")).build_ui_state(
        |ui, app: &mut CadApp| {
            app.logic(&ui.ctx().clone());
            draftcraft_ui_egui::palettes::right_palettes(app, ui);
        },
        app,
    );
    h.run_steps(4);
    h
}

fn data(app: &mut CadApp, copies: &[String]) -> Value {
    app.run("partdata", json!({ "handles": copies })).unwrap()
}

fn type_into(h: &mut Harness<'static, CadApp>, shown: &str, text: &str) {
    h.get(by().role(egui::accesskit::Role::TextInput).value(shown)).focus();
    h.run_steps(2);
    h.key_press_modifiers(egui::Modifiers::COMMAND, Key::A);
    h.run_steps(1);
    h.get(by().role(egui::accesskit::Role::TextInput).value(shown)).type_text(text);
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(3);
}

#[test]
fn a_part_shows_its_data_and_a_typed_field_is_set() {
    let (app, copies) = app();
    let one = &copies[..1];
    let mut h = palettes(app, one);
    h.get_by_label("Mark");
    h.get_by_label("May mirror");
    type_into(&mut h, "S355", "S460");
    assert_eq!(data(h.state_mut(), one)["common"]["grade"], "S460");
    // The mark names the block too, and the section shows the new value.
    type_into(&mut h, "m1", "m9");
    assert_eq!(data(h.state_mut(), one)["parts"][0]["block"], "m9");
    h.get(by().role(egui::accesskit::Role::TextInput).value("m9"));
    type_into(&mut h, "2", "7");
    assert_eq!(data(h.state_mut(), one)["common"]["quantity"], 7);
}

#[test]
fn several_parts_show_what_they_share_and_are_set_together() {
    let (app, copies) = app();
    let mut h = palettes(app, &copies);
    // The grades differ, and so do the marks, which can't be set together.
    type_into(&mut h, "*VARIES*", "S690");
    let r = data(h.state_mut(), &copies);
    assert_eq!((&r["common"]["grade"], &r["common"]["order"]), (&json!("S690"), &json!("J1")), "{r}");
    assert_eq!(r["varies"], json!(["mark"]));
}

#[test]
fn a_refused_value_is_reported_and_changes_nothing() {
    let (app, copies) = app();
    let mut h = palettes(app, &copies[..1]);
    let log = h.state().session.log.len();
    type_into(&mut h, "2", "lots");
    assert_eq!(data(h.state_mut(), &copies[..1])["common"]["quantity"], 2);
    let said = &h.state().session.log[log..];
    assert!(said.iter().any(|l| l.contains("quantity")), "{said:?}");
}

#[test]
fn other_objects_have_no_part_section() {
    let (mut app, mut copies) = app();
    let l = app.run("line", json!({ "points": [[0, 0], [10, 0]] })).unwrap();
    copies.push(l["handles"][0].as_str().unwrap().to_string());
    let h = palettes(app, &copies);
    assert!(h.query_by_label("May mirror").is_none());
}
