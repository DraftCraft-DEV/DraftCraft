//! While HATCH runs, the Hatch Creation ribbon tab is shown when the workspace has a ribbon
//! (as in AutoCAD LT). Layouts without a ribbon keep the floating Hatch Creation window.

use draftcraft_engine::Session;
use draftcraft_engine::doc::Drawing;
use draftcraft_ui_egui::{CadApp, Services};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;

fn labels(h: &Harness<'_, CadApp>) -> Vec<String> {
    h.root()
        .children_recursive()
        .filter_map(|n| {
            let a = n.accesskit_node();
            let l = a.label().unwrap_or_default().to_string();
            let v = a.value().unwrap_or_default().to_string();
            let s = if l.is_empty() { v } else { l };
            (!s.is_empty()).then_some(s)
        })
        .collect()
}

fn app_with_rect() -> CadApp {
    let mut s = Session::new();
    s.open_drawing(Drawing::new_metric(), "Hatch", None);
    s.execute("rectang", &json!({ "p1": [0, 0], "p2": [100, 50] })).unwrap();
    CadApp::new(s, Services::default())
}

fn harness(app: CadApp) -> Harness<'static, CadApp> {
    Harness::builder().with_size(egui::vec2(1600.0, 900.0)).build_ui_state(
        |ui, app: &mut CadApp| {
            app.logic(ui.ctx());
            app.ui(ui);
        },
        app,
    )
}

#[test]
fn typed_hatch_shows_the_hatch_creation_ribbon_tab() {
    let mut app = app_with_rect();
    app.cmdline("hatch");
    assert!(app.session.running.is_some(), "HATCH is picking boundaries");
    let mut h = harness(app);
    h.run();
    assert_eq!(h.state().ui.ribbon_tab, "Hatch Creation");
    let all = labels(&h);
    let has = |want: &str| all.iter().any(|l| l == want || l.starts_with(want));
    for want in [
        "Hatch Creation",
        "Pick Points",
        "Select",
        "Remove",
        "Hatch Library",
        "Colour",
        "Scale",
        "Angle",
        "Origin",
        "Transparency",
        "Associative",
        "Annotative",
        "Match Properties",
        "Close Hatch Creation",
    ] {
        assert!(has(want), "{want} missing from the Hatch Creation tab: {all:?}");
    }
    // The floating window is replaced by the tab: its exclusive link is not shown.
    assert!(!all.iter().any(|l| l.contains("Hatch and Gradient dialog")), "floating window still shown: {all:?}");
}

#[test]
fn without_a_ribbon_the_floating_hatch_creation_window_is_kept() {
    let mut app = app_with_rect();
    app.ui.show_toolbar = false;
    app.cmdline("hatch");
    let mut h = harness(app);
    h.run();
    let all = labels(&h);
    let has = |want: &str| all.iter().any(|l| l == want || l.starts_with(want));
    for want in [
        "Hatch Creation",
        "Pick Points",
        "Select",
        "Remove",
        "Search for pattern",
        "ANSI31",
        "Colour",
        "Scale",
        "Angle",
        "Origin",
        "Island detection",
        "Transparency",
        "Background",
        "Associative",
        "Annotative",
        "Create separate hatches",
        "Match Properties",
        "Close",
        "Cancel",
        "Hatch and Gradient dialog",
    ] {
        assert!(has(want), "{want} missing from the Hatch Creation window: {all:?}");
    }
    // One window only: the pattern-only picker does not open beside it.
    assert!(!all.iter().any(|l| l == "Hatch Pattern"), "separate pattern-only window still shown: {all:?}");
}

#[test]
fn close_hatch_creation_commits_and_returns_to_the_previous_tab() {
    let mut app = app_with_rect();
    app.ui.ribbon_tab = "Home".into();
    app.cmdline("hatch");
    let mut h = harness(app);
    h.run();
    assert_eq!(h.state().ui.ribbon_tab, "Hatch Creation");
    // Pick the rectangle, then Close Hatch Creation.
    h.state_mut().session.input(draftcraft_engine::Input::Point(draftcraft_engine::geom::Vec2::new(50.0, 25.0))).unwrap();
    h.get_by_label("Close Hatch Creation").click();
    h.run();
    assert!(h.state().session.running.is_none(), "command finished");
    let d = h.state().session.doc().unwrap();
    assert!(d.model.iter().any(|e| matches!(e.kind, draftcraft_engine::doc::EntityKind::Hatch(_))));
    assert_eq!(h.state().ui.ribbon_tab, "Home");
}
