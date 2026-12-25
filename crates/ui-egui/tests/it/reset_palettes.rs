//! Window ▸ Reset Palettes (`ui.resetpalettes`) puts the palettes and the panels back as the
//! workspace starts, and nothing else: the recent and pinned drawings, the user's customizations
//! and the preferences stay.

use draftcraft_ui_egui::{CadApp, Services};
use serde_json::json;

/// What Reset Palettes puts back (the preferences' names).
const LAYOUT: [&str; 16] = [
    "docking",
    "showToolsets",
    "showPalettes",
    "showToolbar",
    "ribbonTab",
    "ribbonMinimized",
    "showFileTabs",
    "showStatusBar",
    "showCommandLine",
    "showViewcube",
    "showLayerList",
    "toolsetTab",
    "collapsedGroups",
    "hiddenTools",
    "propertiesAll",
    "historyLines",
];

#[test]
fn reset_palettes_keeps_the_recent_and_pinned_drawings_and_the_preferences() {
    let mut a = CadApp::new(draftcraft_engine::Session::new(), Services::default());
    // The user's drawings, customizations and preferences.
    a.ui.recent_files = vec!["C:/work/plan.dwg".into(), "C:/work/site.dxf".into()];
    a.ui.pinned_files = vec!["C:/work/site.dxf".into()];
    a.ui.start_list_view = true;
    a.ui.last_lisp_dir = Some("C:/work/lisp".into());
    a.ui.agents = true;
    a.ui.interface_fallback.insert("uk".into(), "en".into());
    a.ui.blocks_explode = true;
    a.ui.system_cursor = true;
    a.ui.ribbon_picks.insert("circle".into(), "circle.2p".into());
    a.ui.toolbar_picks.insert("Draw/circle".into(), "circle.3p".into());
    a.run("ui.cui", json!({ "splitButtons": { "trim": "split" } })).unwrap();
    a.run("options", json!({ "colors": { "2D Drafting": { "gridMinor": "#ffffff40" } } })).unwrap();
    // The palettes and panels moved about.
    a.ui.show_palettes = true;
    a.ui.show_toolsets = true;
    a.ui.show_viewcube = false;
    a.ui.ribbon_minimized = true;
    a.ui.ribbon_tab = "Insert".into();
    a.ui.hidden_tools = vec!["line".into()];
    let before = serde_json::to_value(&a.ui).unwrap();

    a.run("ui.resetpalettes", json!({})).unwrap();
    assert!(!a.ui.show_palettes && !a.ui.show_toolsets && a.ui.show_viewcube && !a.ui.ribbon_minimized, "the layout is back");
    assert_eq!(a.ui.ribbon_tab, "Home");
    assert!(a.ui.hidden_tools.is_empty());
    assert_eq!(a.ui.recent_files, ["C:/work/plan.dwg", "C:/work/site.dxf"], "the recent drawings stay");
    assert_eq!(a.ui.pinned_files, ["C:/work/site.dxf"], "the pinned ones too");
    let after = serde_json::to_value(&a.ui).unwrap();
    for (key, was) in before.as_object().unwrap() {
        if !LAYOUT.contains(&key.as_str()) {
            assert_eq!(after.get(key), Some(was), "{key} is no palette: it stays");
        }
    }
}
