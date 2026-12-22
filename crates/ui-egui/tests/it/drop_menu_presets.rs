//! Drop-down presets: a Classic toolbar flyout opens the list the ribbon's split button for the
//! same tool opens, runs the tool picked and shows it from then on (unless it uses its own
//! button); a ribbon split button's behaviour (Split Follow, Split, Drop Down) is the user's to
//! choose; the remembered picks can be cleared.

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
    app.ui.in_window_menu = false;
    app
}

/// An app in Classic, with its toolbars.
fn classic() -> CadApp {
    let mut app = new_app();
    app.run("workspace", json!({ "name": "Classic" })).unwrap();
    // Classic turns its menu bar on: its Draw menu is not the toolbar the tests look at.
    app.ui.in_window_menu = false;
    app
}

fn running(h: &Harness<'static, CadApp>) -> String {
    h.state().session.running.as_ref().map(|r| r.id.to_string()).unwrap_or_default()
}

fn has(h: &Harness<'static, CadApp>, label: &str) -> bool {
    h.query_all_by_label_contains(label).next().is_some()
}

/// Open the Circle flyout from its corner triangle and pick 2-Point.
fn pick_two_point(h: &mut Harness<'static, CadApp>) {
    h.get_by_label("Circle flyout").click();
    h.run_steps(4);
    h.get_by_label_contains("2-Point").click();
    h.run_steps(4);
}

#[test]
fn a_toolbar_flyout_opens_picks_and_its_face_runs_the_pick_after_a_restart() {
    let mut h = harness(classic());
    assert!(has(&h, "Circle"), "the Draw toolbar's Circle flyout");
    assert!(!has(&h, "2-Point"), "its list is closed");
    pick_two_point(&mut h);
    assert_eq!(running(&h), "circle.2p", "the picked tool runs");
    assert_eq!(h.state().ui.toolbar_picks.get("Draw/circle").map(String::as_str), Some("circle.2p"));

    // The face is now 2-Point, and clicking it runs that tool again.
    h.state_mut().session.cancel();
    h.run();
    assert_eq!(running(&h), "");
    h.get_by_label("2-Point").click();
    h.run();
    assert_eq!(running(&h), "circle.2p", "the face repeats the pick");

    // Kept with the preferences: a restarted app shows and runs it.
    let prefs = h.state().prefs_json();
    let mut b = new_app();
    b.load_prefs(&prefs);
    assert_eq!(b.ui.toolbar_picks.get("Draw/circle").map(String::as_str), Some("circle.2p"));
    b.run("workspace", json!({ "name": "Classic" })).unwrap();
    b.ui.in_window_menu = false;
    let mut h = harness(b);
    h.get_by_label("2-Point").click();
    h.run();
    assert_eq!(running(&h), "circle.2p");
}

/// Pressing and holding the face opens the list instead of running the tool.
#[test]
fn pressing_and_holding_a_flyout_opens_its_list() {
    let mut h = harness(classic());
    let at = h.get_by_label("Circle").rect().center();
    h.hover_at(at);
    h.drag_at(at);
    h.run_steps(4);
    h.drop_at(at);
    h.run_steps(2);
    assert!(has(&h, "2-Point"), "the list is open");
    assert_eq!(running(&h), "", "the hold ran nothing");
    h.get_by_label_contains("3-Point").click();
    h.run_steps(4);
    assert_eq!(running(&h), "circle.3p");
}

/// A flyout that uses its own button runs the picked tool once and keeps its own face.
#[test]
fn a_flyout_with_use_own_button_keeps_its_face() {
    let mut app = classic();
    app.run("ui.cui", json!({ "toolbars": { "Draw": { "commands": ["line", { "flyout": "circle", "ownButton": true }] } } })).unwrap();
    let mut h = harness(app);
    pick_two_point(&mut h);
    assert_eq!(running(&h), "circle.2p", "the picked tool runs");
    assert!(h.state().ui.toolbar_picks.is_empty(), "nothing is remembered");
    h.state_mut().session.cancel();
    h.run();
    assert!(!has(&h, "2-Point"));
    h.get_by_label("Circle").click();
    h.run();
    assert_eq!(running(&h), "circle", "the face still runs its own tool");
}

/// A ribbon split button set to Split keeps its own tool after a pick from its list.
#[test]
fn a_ribbon_split_button_set_to_split_keeps_its_tool() {
    let mut app = new_app();
    let r = app.run("ui.cui", json!({ "splitButtons": { "circle": "split" } })).unwrap();
    assert_eq!(r["splitButtons"]["circle"], "split");
    assert_eq!(r["splitButtons"]["dim"], "split", "Dimension's default");
    assert_eq!(r["splitButtons"]["arc"], "follow");
    let mut h = harness(app);
    let lower = h.get_all_by_label_contains("Circle").max_by(|a, b| a.rect().top().total_cmp(&b.rect().top())).unwrap();
    lower.click();
    h.run_steps(4);
    h.get_by_label_contains("2-Point").click();
    h.run_steps(4);
    assert_eq!(running(&h), "circle.2p", "the picked tool runs");
    assert!(h.state().ui.ribbon_picks.is_empty(), "Split remembers nothing");
    h.state_mut().session.cancel();
    h.run();
    assert!(!has(&h, "2-Point"), "the button keeps its own tool");
    let main = h.get_all_by_label_contains("Circle").min_by(|a, b| a.rect().top().total_cmp(&b.rect().top())).unwrap();
    main.click();
    h.run();
    assert_eq!(running(&h), "circle");

    // Reset to default: Split Follow again, the custom choice gone.
    let r = h.state_mut().run("ui.cui", json!({ "splitButtons": { "circle": null } })).unwrap();
    assert_eq!(r["splitButtons"]["circle"], "follow");
    assert_eq!(r["customSplitButtons"], json!({}));
    assert!(h.state_mut().run("ui.cui", json!({ "splitButtons": { "line": "split" } })).is_err(), "Line is no split button");
    assert!(h.state_mut().run("ui.cui", json!({ "splitButtons": { "circle": "sideways" } })).is_err());
}

/// A ribbon split button set to Drop Down opens its list from anywhere on it and runs nothing
/// until a tool is picked.
#[test]
fn a_ribbon_split_button_set_to_drop_down_opens_its_list() {
    let mut app = new_app();
    app.run("ui.cui", json!({ "splitButtons": { "circle": "dropDown" } })).unwrap();
    let mut h = harness(app);
    let upper = h.get_all_by_label_contains("Circle").min_by(|a, b| a.rect().top().total_cmp(&b.rect().top())).unwrap();
    upper.click();
    h.run_steps(4);
    assert_eq!(running(&h), "", "the button runs nothing itself");
    assert!(has(&h, "2-Point"), "its list is open");
    h.get_by_label_contains("Tan, Tan, Radius").click();
    h.run_steps(4);
    assert_eq!(running(&h), "circle.ttr");
    assert!(h.state().ui.ribbon_picks.is_empty(), "Drop Down shows its own tool");
    // Saved with the preferences.
    let mut b = new_app();
    b.load_prefs(&h.state().prefs_json());
    assert_eq!(b.ui.ribbon_split.get("circle").map(|m| m.as_str()), Some("dropDown"));
}

/// Clearing the remembered picks brings the split buttons' and the flyouts' own tools back.
#[test]
fn clearing_the_picks_brings_the_own_tools_back() {
    let mut app = classic();
    app.ui.ribbon_picks.insert("arc".into(), "arc.sce".into());
    app.ui.toolbar_picks.insert("Draw/circle".into(), "circle.2p".into());
    let mut h = harness(app);
    assert!(has(&h, "2-Point"));
    let r = h.state_mut().run("ui.cui", json!({ "clearPicks": true })).unwrap();
    assert_eq!((r["ribbonPicks"].clone(), r["toolbarPicks"].clone()), (json!({}), json!({})));
    h.run();
    assert!(!has(&h, "2-Point"), "the flyout shows Circle again");
    assert!(h.state().ui.ribbon_picks.is_empty());
    assert!(h.state_mut().run("ui.cui", json!({ "clearPicks": "yes" })).is_err());
}

/// Reset Palettes keeps the flyouts' picks and the split buttons' behaviours, as it keeps the
/// ribbon's picks.
#[test]
fn reset_palettes_keeps_flyout_picks_and_split_behaviours() {
    let mut app = classic();
    app.ui.toolbar_picks.insert("Draw/circle".into(), "circle.2p".into());
    app.run("ui.cui", json!({ "splitButtons": { "trim": "split" } })).unwrap();
    app.run("ui.resetpalettes", json!({})).unwrap();
    assert_eq!(app.ui.toolbar_picks.get("Draw/circle").map(String::as_str), Some("circle.2p"));
    assert_eq!(app.ui.ribbon_split.get("trim").map(|m| m.as_str()), Some("split"));
}

/// Every flyout preset is the same list the ribbon offers for that tool.
#[test]
fn the_presets_are_listed_for_automation() {
    let mut app = new_app();
    let r = app.run("ui.cui", json!({})).unwrap();
    let presets = r["presets"].as_array().unwrap();
    let circle = presets.iter().find(|p| p["id"] == "circle").unwrap();
    assert_eq!(circle["tools"], json!(["circle", "circle.cd", "circle.2p", "circle.3p", "circle.ttr", "circle.ttt"]));
    assert!(presets.iter().any(|p| p["id"] == "revcloud"));
    assert_eq!(draftcraft_ui_egui::presets::find("trim").map(|p| p.commands().collect::<Vec<_>>()), Some(vec!["trim", "extend"]));
}
