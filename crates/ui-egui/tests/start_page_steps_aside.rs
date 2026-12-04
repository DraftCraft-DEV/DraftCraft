//! A drawing made or opened by any route brings the drawing area forward from the Start page:
//! NEW typed at the command line used to make the drawing behind the Start page, where nothing
//! showed it. Going back to the Start page by its tab stays there.

use draftcraft_engine::Session;
use draftcraft_ui_egui::{CadApp, Services};
use egui::vec2;
use egui_kittest::Harness;

#[test]
fn new_at_the_command_line_leaves_the_start_page() {
    let mut app = CadApp::new(Session::empty(), Services::default());
    app.ui.start_tab = true;
    let mut h = Harness::builder().with_size(vec2(1200.0, 760.0)).build_ui_state(
        |ui, app: &mut CadApp| {
            app.logic(&ui.ctx().clone());
            app.ui(ui);
        },
        app,
    );
    h.run_steps(3);
    assert!(h.state().ui.start_tab, "it starts on the Start page");
    h.state_mut().cmdline("new");
    h.run_steps(3);
    assert_eq!(h.state().session.docs.len(), 1);
    assert!(!h.state().ui.start_tab, "the new drawing is shown");
    // Back to the Start page by its tab: it stays there while nothing is opened.
    h.state_mut().ui.start_tab = true;
    h.run_steps(3);
    assert!(h.state().ui.start_tab);
    // A second drawing, made by a command: shown.
    h.state_mut().run("new", serde_json::json!({})).unwrap();
    h.run_steps(3);
    assert!(!h.state().ui.start_tab);
}
