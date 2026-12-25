//! A torn-off ribbon panel names every tool, never scrolls, and is as big as its tools need: its
//! floating window grows (moving up or left rather than past the screen's edge), and a docked
//! card keeps room for all of them, whatever size it was given. Every test draws real frames.
//! With DRAFTCRAFT_TEAROFF_SHOTS=<dir> the frames are saved as PNG files.

use draftcraft_ui_egui::docking::{Panel, RibbonEdge, ribbon_snap_actions};
use draftcraft_ui_egui::{CadApp, Services};
use egui::{Rect, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;

const SCREEN: egui::Vec2 = egui::Vec2::new(1400.0, 900.0);
const DRAW: [&str; 9] = ["Line", "Polyline", "Circle", "Arc", "Rectangle", "Ellipse", "Hatch", "Spline Fit", "Conic"];
const MODIFY: [&str; 12] = ["Move", "Copy", "Stretch", "Rotate", "Mirror", "Scale", "Trim", "Fillet", "Array", "Erase", "Explode", "Offset"];

fn shots() -> Option<std::path::PathBuf> {
    std::env::var_os("DRAFTCRAFT_TEAROFF_SHOTS").map(std::path::PathBuf::from)
}

fn harness_with(panels: &[(&str, [f32; 4])]) -> Harness<'static, CadApp> {
    let mut s = draftcraft_engine::Session::new();
    s.open_drawing(draftcraft_engine::doc::Drawing::new_metric(), "T", None);
    let mut app = CadApp::new(s, Services::default());
    for (panel, rect) in panels {
        let id = format!("ribbon:Home:{panel}");
        draftcraft_ui_egui::docking::command(&mut app, false, &json!({"operation":"open","panel": id})).unwrap();
        draftcraft_ui_egui::docking::command(&mut app, false, &json!({"operation":"float","panel": id,"rect": rect})).unwrap();
    }
    let builder = Harness::builder().with_size(SCREEN).with_accessibility_check(false);
    let builder = if shots().is_some() { builder.wgpu() } else { builder };
    let mut h = builder.build_ui_state(
        |ui, app: &mut CadApp| {
            app.logic(ui.ctx());
            app.ui(ui);
        },
        app,
    );
    h.run_steps(10);
    h
}

fn harness(rect: [f32; 4]) -> Harness<'static, CadApp> {
    harness_with(&[("Draw", rect)])
}

fn panel(name: &'static str) -> Panel {
    Panel::Ribbon { tab: "Home", panel: name }
}

fn window(h: &Harness<'static, CadApp>, name: &'static str) -> Rect {
    let p = panel(name);
    let r = h.state().ui.docking.layout.floating.iter().find(|w| w.panels().any(|q| *q == p)).expect("floats").rect;
    Rect::from_min_size(pos2(r[0], r[1]), vec2(r[2], r[3]))
}

fn save(h: &mut Harness<'static, CadApp>, name: &str) {
    if let Some(dir) = shots() {
        std::fs::create_dir_all(&dir).unwrap();
        h.render().unwrap().save(dir.join(name)).unwrap();
    }
}

/// Every tool has a button inside the panel's visible body, and the panel has no scroll bar.
fn assert_all_visible(h: &Harness<'static, CadApp>, name: &'static str, tools: &[&str], what: &str) {
    let body = h.state().torn_off_rect("Home", name).unwrap_or_else(|| panic!("{what}: {name} is not shown"));
    for tool in tools {
        let found = h.get_all_by_label_contains(tool).any(|n| body.expand(1.0).contains_rect(n.rect()));
        assert!(found, "{what}: {tool} is not inside the visible {name} panel {body:?}");
    }
    let over = h.state().torn_off_overflow("Home", name).expect("shown");
    assert!(over < 1.0, "{what}: the {name} tools stand {over} points past the panel");
    let bars = h
        .query_all(egui_kittest::kittest::by().role(egui::accesskit::Role::ScrollBar))
        .chain(h.query_all(egui_kittest::kittest::by().role(egui::accesskit::Role::ScrollView)))
        .filter(|n| body.intersects(n.rect()))
        .count();
    assert_eq!(bars, 0, "{what}: the {name} panel has a scroll area");
}

/// The window holds the whole body: nothing is drawn past its edge.
fn assert_window_holds_body(h: &Harness<'static, CadApp>, name: &'static str, what: &str) {
    let (win, body) = (window(h, name), h.state().torn_off_rect("Home", name).expect("shown"));
    let needed = body.height() + h.state().torn_off_overflow("Home", name).expect("shown");
    assert!(
        win.expand(1.0).contains(egui::pos2(body.right(), body.top() + needed)),
        "{what}: the {name} tools (body {body:?}, {needed} tall) spill out of the window {win:?}"
    );
}

#[test]
fn every_tool_of_a_torn_off_panel_shows_its_name() {
    let h = harness([300.0, 200.0, 640.0, 300.0]);
    for tool in ["Rectangle", "Ellipse", "Hatch", "Spline Fit", "Conic"] {
        let widest = h.get_all_by_label_contains(tool).map(|n| n.rect().width()).fold(0.0, f32::max);
        assert!(widest > 45.0, "{tool} has no room for its name ({widest} wide)");
    }
}

#[test]
fn a_small_torn_off_window_grows_to_show_every_tool_with_no_scrolling() {
    for (name, tools) in [("Draw", &DRAW[..]), ("Modify", &MODIFY[..])] {
        for (width, height) in [(250.0, 100.0), (330.0, 90.0), (420.0, 400.0), (700.0, 100.0), (60.0, 60.0)] {
            let mut h = harness_with(&[(name, [300.0, 200.0, width, height])]);
            let win = window(&h, name);
            assert!(
                SCREEN.x >= win.right() && SCREEN.y >= win.bottom() && win.left() >= 0.0 && win.top() >= 0.0,
                "{name} {width}x{height}: window {win:?} leaves the screen"
            );
            assert_all_visible(&h, name, tools, &format!("{name} {width}x{height}"));
            assert_window_holds_body(&h, name, &format!("{name} {width}x{height}"));
            // Settled: more frames change nothing.
            h.run_steps(6);
            assert_eq!(window(&h, name), win, "{name} {width}x{height}: the size keeps changing");
            if (name, width as i32) == ("Draw", 250) {
                save(&mut h, "torn-off-draw-floating.png");
            }
        }
    }
}

#[test]
fn a_torn_off_window_moves_up_rather_than_past_the_bottom_of_the_screen() {
    let mut h = harness([300.0, 800.0, 250.0, 90.0]);
    let win = window(&h, "Draw");
    assert!(win.bottom() <= SCREEN.y, "{win:?}");
    assert!(win.top() < 800.0, "the window moved up to make room: {win:?}");
    assert_all_visible(&h, "Draw", &DRAW, "at the bottom edge");
    assert_window_holds_body(&h, "Draw", "at the bottom edge");
    save(&mut h, "torn-off-draw-bottom.png");
    // The same at the right edge.
    let h = harness([1350.0, 200.0, 100.0, 90.0]);
    let win = window(&h, "Draw");
    assert!(win.right() <= SCREEN.x, "{win:?}");
    assert_all_visible(&h, "Draw", &DRAW, "at the right edge");
    assert_window_holds_body(&h, "Draw", "at the right edge");
}

#[test]
fn a_torn_off_window_is_wide_enough_for_its_widest_column() {
    // Modify's widest column is its Layers-free list of labelled tools; the window starts far narrower.
    let h = harness([300.0, 200.0, 40.0, 300.0]);
    let win = window(&h, "Draw");
    assert!(win.width() > 100.0, "{win:?}");
    assert_all_visible(&h, "Draw", &DRAW, "a very narrow window");
    assert_window_holds_body(&h, "Draw", "a very narrow window");
}

#[test]
fn torn_off_windows_are_never_operating_system_windows() {
    let h = harness([300.0, 200.0, 250.0, 100.0]);
    assert!(h.state().ui.docking.layout.floating.iter().all(|w| w.native.is_none()), "a tear-off is drawn inside the main window");
}

#[test]
fn a_joined_pair_of_windows_grows_to_show_both_panels() {
    let mut h = harness_with(&[("Draw", [300.0, 150.0, 260.0, 90.0]), ("Modify", [700.0, 150.0, 260.0, 90.0])]);
    let target = h.state().ui.docking.layout.floating.iter().find(|w| w.panels().any(|q| *q == panel("Draw"))).unwrap().id;
    let id = h.state().ui.docking.layout.floating.iter().find(|w| w.panels().any(|q| *q == panel("Modify"))).unwrap().id;
    for action in draftcraft_ui_egui::docking::ribbon_join_actions(&h.state().ui.docking.layout, id, target) {
        draftcraft_ui_egui::docking::command(h.state_mut(), false, &json!({"action": action})).unwrap();
    }
    h.run_steps(14);
    assert_all_visible(&h, "Draw", &DRAW, "joined");
    assert_all_visible(&h, "Modify", &MODIFY, "joined");
    for name in ["Draw", "Modify"] {
        assert_window_holds_body(&h, name, "joined");
    }
    save(&mut h, "torn-off-joined.png");
}

/// Docked in cards at the window's edge, each card keeps room for all its tools, even when a
/// card was given a small height (the card's minimum is what its tools need).
#[test]
fn docked_torn_off_cards_keep_room_for_every_tool() {
    let mut h = harness_with(&[
        ("Draw", [500.0, 300.0, 280.0, 160.0]),
        ("Modify", [600.0, 300.0, 280.0, 160.0]),
        ("Annotation", [700.0, 300.0, 280.0, 160.0]),
    ]);
    for name in ["Draw", "Modify", "Annotation"] {
        let id = h.state().ui.docking.layout.floating.iter().find(|w| w.panels().any(|q| *q == panel(name))).expect("floats").id;
        for action in ribbon_snap_actions(&h.state().ui.docking.layout, id, RibbonEdge::Left) {
            draftcraft_ui_egui::docking::command(h.state_mut(), false, &json!({"action": action})).unwrap();
        }
    }
    h.run_steps(14);
    assert!(h.state().ui.docking.layout.floating.is_empty(), "all docked");
    assert_all_visible(&h, "Draw", &DRAW, "docked");
    assert_all_visible(&h, "Modify", &MODIFY, "docked");
    save(&mut h, "torn-off-docked.png");
    // Cards the user (or an older layout) gave tiny heights still keep room.
    for name in ["Draw", "Modify"] {
        let action = json!({"ResizeGroup": {"panel": format!("ribbon:Home:{name}"), "height": 30.0}});
        let _ = draftcraft_ui_egui::docking::command(h.state_mut(), false, &json!({"action": action}));
    }
    h.run_steps(14);
    assert_all_visible(&h, "Draw", &DRAW, "docked with a small saved height");
    assert_all_visible(&h, "Modify", &MODIFY, "docked with a small saved height");
}
