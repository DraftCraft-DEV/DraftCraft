//! A new layer's name opens for editing with all of it selected, as in AutoCAD: typing replaces
//! it (#215).

use draftcraft_engine::Session;
use draftcraft_ui_egui::{CadApp, Services};
use egui::accesskit::Role;
use egui::{Event, Modifiers, PointerButton, Pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

fn harness() -> Harness<'static, CadApp> {
    let mut app = CadApp::new(Session::default(), Services::default());
    app.ui.dialog = Some("layers".into());
    // 60 frames a second: the default step (0.25 s) spreads two clicks past the double-click delay.
    let mut h = Harness::builder().with_size(vec2(1400.0, 800.0)).with_step_dt(1.0 / 60.0).build_ui_state(
        |ui, app: &mut CadApp| {
            app.logic(&ui.ctx().clone());
            app.ui(ui);
        },
        app,
    );
    h.run_steps(5);
    h
}

fn click(h: &mut Harness<'_, CadApp>, pos: Pos2) {
    h.event(Event::PointerMoved(pos));
    for pressed in [true, false] {
        h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
        h.run_steps(1);
    }
}

fn new_layer(h: &mut Harness<'_, CadApp>, typed: &str) {
    let plus = h.get_by_role_and_label(Role::Button, "New Layer").rect().center();
    click(h, plus);
    h.run_steps(3);
    assert!(h.get_by_role_and_label(Role::TextInput, "Name").is_focused());
    // A key at a time, as they are typed.
    for c in typed.chars() {
        h.event(Event::Text(c.to_string()));
        h.run_steps(1);
    }
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
}

fn layers(h: &Harness<'_, CadApp>) -> Vec<String> {
    h.state().session.doc().unwrap().layers.iter().map(|l| l.name.clone()).collect()
}

#[test]
fn typing_replaces_the_new_layers_name() {
    let mut h = harness();
    let before = layers(&h);
    new_layer(&mut h, "DIM");
    // The second one is offered the same name, whose field was open before.
    new_layer(&mut h, "HOLES");
    let new: Vec<String> = layers(&h).into_iter().filter(|n| !before.contains(n)).collect();
    assert_eq!(new, ["DIM", "HOLES"]);
    assert!(h.state().cmd.buffer.is_empty(), "the command line got the keys");
}

#[test]
fn enter_alone_keeps_the_name_offered() {
    let mut h = harness();
    new_layer(&mut h, "");
    assert!(layers(&h).contains(&"Layer1".to_string()));
}
