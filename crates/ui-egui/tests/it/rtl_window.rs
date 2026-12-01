//! The window in a right-to-left language with macOS's integrated title bar: the application bar
//! is mirrored, and the window buttons (at the left, where macOS keeps them) keep their room.

use draftcraft_engine::Session;
use draftcraft_ui_egui::{CadApp, Services};
use egui::accesskit::Role;
use egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

/// Room macOS's window buttons take at the left of an integrated title bar.
const WINDOW_BUTTONS: f32 = 70.0;
const WIDTH: f32 = 1280.0;

fn harness(language: &str) -> Harness<'static, CadApp> {
    let mut app = CadApp::new(Session::default(), Services::default());
    app.ui.interface_language = draftcraft_ui_egui::i18n::Preference::parse(language).unwrap();
    app.integrated_titlebar = true;
    let mut harness = Harness::builder().with_size(vec2(WIDTH, 760.0)).build_ui_state(
        |ui, app: &mut CadApp| {
            app.logic(&ui.ctx().clone());
            app.ui(ui);
        },
        app,
    );
    harness.run_steps(5);
    harness
}

#[test]
fn the_application_bar_mirrors_and_leaves_the_window_buttons_their_room() {
    for (language, rtl) in [("en", false), ("he", true)] {
        let h = harness(language);
        // The controls are named in the interface language.
        let name = |source| draftcraft_ui_egui::i18n::tr(language, source);
        let app_button = h.get_by_role_and_label(Role::Button, name("Application Menu")).rect();
        let search = h.get_by_role_and_label(Role::TextInput, name("Type a keyword or phrase")).rect();
        if rtl {
            assert!(app_button.left() > WIDTH / 2.0 && search.right() < WIDTH / 2.0, "{language}: {app_button:?} {search:?}");
            assert!(search.left() >= WINDOW_BUTTONS, "{language}: the search box covers the window buttons: {search:?}");
        } else {
            assert!(app_button.right() < WIDTH / 2.0 && search.left() > WIDTH / 2.0, "{language}: {app_button:?} {search:?}");
            assert!(app_button.left() >= WINDOW_BUTTONS, "{language}: {app_button:?}");
        }
    }
}
