//! A split ribbon button (Circle, Arc, Rectangle ...) shows the tool last picked from its list,
//! and clicking its main part runs that tool again; the pick is kept with the preferences.

use draftcraft_ui_egui::{CadApp, Services};
use egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;

fn harness(app: CadApp) -> Harness<'static, CadApp> {
    let mut h = Harness::builder().with_size(vec2(1400.0, 900.0)).with_accessibility_check(false).build_ui_state(
        |ui, app: &mut CadApp| {
            app.logic(ui.ctx());
            app.ui(ui);
        },
        app,
    );
    h.run();
    h
}

fn new_app() -> CadApp {
    let mut s = draftcraft_engine::Session::new();
    s.open_drawing(draftcraft_engine::doc::Drawing::new_metric(), "T", None);
    let mut app = CadApp::new(s, Services::default());
    // No menu bar (on by default off macOS): its Dimension menu is not the ribbon's Dimension
    // button, which the tests find by its label.
    app.ui.in_window_menu = false;
    app
}

/// Whether a ribbon button (or two, for a split one) carries `label`.
fn has(h: &Harness<'static, CadApp>, label: &str) -> bool {
    h.query_all_by_label_contains(label).next().is_some()
}

/// The prompt a started command shows, once any earlier command is cancelled.
fn running(h: &Harness<'static, CadApp>) -> String {
    h.state().session.running.as_ref().map(|r| r.id.to_string()).unwrap_or_default()
}

#[test]
fn a_split_button_shows_and_runs_the_tool_last_picked() {
    let mut h = harness(new_app());
    // Before any pick: the button's own name.
    assert!(has(&h, "Circle"));
    assert!(!has(&h, "2-Point"));

    // Open the Circle list (the lower part of the button) and pick 2-Point.
    let lower = h.get_all_by_label_contains("Circle").max_by(|a, b| a.rect().top().total_cmp(&b.rect().top())).unwrap();
    lower.click();
    h.run_steps(4);
    h.get_by_label_contains("2-Point").click();
    h.run_steps(4);
    assert_eq!(running(&h), "circle.2p", "the picked tool runs");
    assert_eq!(h.state().ui.ribbon_picks.get("circle").map(String::as_str), Some("circle.2p"));

    // The button is now called 2-Point, and its main part runs that tool again.
    h.state_mut().session.cancel();
    h.run();
    assert!(has(&h, "2-Point"), "the button names the picked tool");
    assert!(!has(&h, "Circle"), "its own name is gone");
    assert_eq!(running(&h), "");
    let main = h.get_all_by_label_contains("2-Point").min_by(|a, b| a.rect().top().total_cmp(&b.rect().top())).unwrap();
    main.click();
    h.run();
    assert_eq!(running(&h), "circle.2p", "the main part repeats the pick");
}

/// Dimension runs DIM and lists only the dimension types, not DIM: a tool picked from its list
/// runs once, and the button stays Dimension, still running DIM.
#[test]
fn dimension_keeps_running_dim_after_a_pick_from_its_list() {
    let mut h = harness(new_app());
    let lower = h.get_all_by_label("Dimension").max_by(|a, b| a.rect().top().total_cmp(&b.rect().top())).unwrap();
    lower.click();
    h.run_steps(4);
    // A list entry is named with its command too ("Aligned\nDIMALIGNED").
    h.get_by_label_contains("Aligned").click();
    h.run_steps(4);
    assert_eq!(running(&h), "dimaligned", "the picked tool runs");
    assert!(h.state().ui.ribbon_picks.is_empty(), "nothing is remembered for Dimension");

    h.state_mut().session.cancel();
    h.run();
    assert!(!has(&h, "Aligned"), "the button keeps its own name");
    let main = h.get_all_by_label("Dimension").min_by(|a, b| a.rect().top().total_cmp(&b.rect().top())).unwrap();
    main.click();
    h.run();
    assert_eq!(running(&h), "dim", "the button still runs DIM");
}

/// The picks belong to the ribbon: Classic and Command Line, which show no ribbon, leave them as
/// they are, and the modes with the ribbon show them again: 3D Modeling (built with solids), whose
/// Home tab has the same Draw panel, and 2D Drafting.
#[test]
fn the_picks_come_back_with_the_ribbon_after_the_other_modes() {
    let mut app = new_app();
    app.ui.ribbon_picks.insert("circle".into(), "circle.2p".into());
    let mut h = harness(app);
    assert!(has(&h, "2-Point"));
    for mode in ["Classic", "Command Line"] {
        h.state_mut().run("workspace", json!({ "name": mode })).unwrap();
        h.run();
        assert!(!has(&h, "2-Point"), "{mode} shows no ribbon");
        assert_eq!(h.state().ui.ribbon_picks.get("circle").map(String::as_str), Some("circle.2p"), "{mode} keeps the pick");
    }
    let with_ribbon: &[&str] = if cfg!(feature = "solids") { &["3D Modeling", "2D Drafting"] } else { &["2D Drafting"] };
    for mode in with_ribbon {
        h.state_mut().run("workspace", json!({ "name": mode })).unwrap();
        h.run();
        assert!(has(&h, "2-Point"), "{mode} shows the pick again");
    }
}

/// Reset Palettes, and Reset Panel Layout, put the palettes and bars back, not the tools the split
/// buttons show: those are the user's choice, as the Quick Access Toolbar is.
#[test]
fn reset_palettes_keeps_the_picks() {
    let mut app = new_app();
    app.ui.ribbon_picks.insert("circle".into(), "circle.2p".into());
    let mut h = harness(app);
    for reset in ["ui.resetpalettes", "ui.dock.reset"] {
        h.state_mut().run(reset, json!({})).unwrap();
        h.run();
        assert_eq!(h.state().ui.ribbon_picks.get("circle").map(String::as_str), Some("circle.2p"), "{reset} keeps the pick");
        assert!(has(&h, "2-Point"), "{reset}: the button still shows it");
    }
}

#[test]
fn the_pick_is_kept_with_the_preferences_and_each_button_has_its_own() {
    let mut a = new_app();
    a.ui.ribbon_picks.insert("circle".into(), "circle.3p".into());
    a.ui.ribbon_picks.insert("rectang".into(), "polygon".into());
    let mut b = new_app();
    b.load_prefs(&a.prefs_json());
    assert_eq!(b.ui.ribbon_picks, a.ui.ribbon_picks);
    // A restarted app shows them.
    let h = harness(b);
    assert!(has(&h, "3-Point"));
    assert!(!has(&h, "Circle"));
    // Nothing picked: nothing saved, and bad entries are ignored.
    assert!(!new_app().prefs_json().contains("ribbonPicks"));
    let mut c = new_app();
    c.load_prefs(r#"{"ribbonPicks": {"circle": "nosuchtool", "line": "circle", "arc": 5}}"#);
    let h = harness(c);
    assert!(has(&h, "Circle"), "a pick the list doesn't offer is ignored");
}
