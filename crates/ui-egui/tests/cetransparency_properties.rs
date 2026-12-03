//! Properties shows CETRANSPARENCY (no selection) and an object's own transparency when selected.
#![allow(clippy::unwrap_used)]

use draftcraft_engine::Session;
use draftcraft_ui_egui::{CadApp, Services, theme};
use egui_kittest::Harness;
use egui_kittest::kittest::NodeT;
use serde_json::json;

fn palettes(app: CadApp) -> Harness<'static, CadApp> {
    Harness::builder().with_size(egui::vec2(900.0, 700.0)).with_context_setup(|ctx| theme::install_fonts(ctx, "en")).build_ui_state(
        |ui, app: &mut CadApp| {
            let ctx = ui.ctx().clone();
            app.logic(&ctx);
            draftcraft_ui_egui::dialogs::show(app, &ctx);
            draftcraft_ui_egui::palettes::right_palettes(app, ui);
        },
        app,
    )
}

/// The menu button immediately after the Transparency row label.
fn transparency_value(h: &Harness<'_, CadApp>) -> String {
    let mut after_label = false;
    for n in h.root().children_recursive() {
        let a = n.accesskit_node();
        let role = format!("{:?}", a.role());
        let label = a.label().unwrap_or_default().to_string();
        let value = a.value().unwrap_or_default().to_string();
        if role.contains("Label") && (label == "Transparency" || value == "Transparency") {
            after_label = true;
            continue;
        }
        if after_label && role.contains("Button") && !label.is_empty() {
            return label;
        }
    }
    panic!("no Transparency control");
}

#[test]
fn properties_shows_cetransparency_with_nothing_selected_and_the_value_on_a_new_line() {
    let mut app = CadApp::new(Session::default(), Services::default());
    app.ui.show_toolsets = true;
    app.ui.show_palettes = true;
    let mut h = palettes(app);
    h.run_steps(2);
    assert_eq!(transparency_value(&h), "ByLayer", "default");

    h.state_mut().session.cmdline("CETRANSPARENCY").unwrap();
    h.state_mut().session.cmdline("50").unwrap();
    h.run_steps(4);
    assert!(h.state().session.selection().is_empty());
    assert_eq!(transparency_value(&h), "50", "no selection follows CETRANSPARENCY");

    let r = h.state_mut().run("line", json!({ "points": [[0, 0], [10, 0]] })).unwrap();
    let hx = r["handles"][0].as_str().unwrap().to_string();
    h.state_mut().run("select", json!({ "handles": [hx] })).unwrap();
    h.run_steps(4);
    assert_eq!(transparency_value(&h), "50", "a selected line keeps the stamped transparency");
}
