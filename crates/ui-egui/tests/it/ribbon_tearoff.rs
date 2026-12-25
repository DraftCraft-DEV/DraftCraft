use draftcraft_ui_egui::{CadApp, Services};
use serde_json::json;

#[test]
fn tearoff_ribbon_panel_floats_and_persists() {
    let mut app = CadApp::new(draftcraft_engine::Session::new(), Services::default());
    // Open and float the Home/Draw panel.
    let id = "ribbon:Home:Draw";
    draftcraft_ui_egui::docking::command(&mut app, false, &json!({"operation":"open","panel": id})).unwrap();
    draftcraft_ui_egui::docking::command(&mut app, false, &json!({"operation":"float","panel": id, "rect":[200.0,120.0,280.0,180.0]})).unwrap();
    // Saved and reloaded workspace keeps it.
    let saved = serde_json::to_string(&app.ui).unwrap();
    let restored: draftcraft_ui_egui::UiState = serde_json::from_str(&saved).unwrap();
    assert!(restored.docking.layout.floating.iter().any(|w| {
        w.panels().any(|p| matches!(p, draftcraft_ui_egui::docking::Panel::Ribbon { tab: t, panel: pn } if (*t == "Home") && (*pn == "Draw")))
    }));
}

#[test]
fn return_ribbon_panels_closes_all_tearoffs() {
    let mut app = CadApp::new(draftcraft_engine::Session::new(), Services::default());
    for (tab, panel) in [("Home", "Draw"), ("Home", "Modify")] {
        let id = format!("ribbon:{tab}:{panel}");
        draftcraft_ui_egui::docking::command(&mut app, false, &json!({"operation":"open","panel": id})).unwrap();
        draftcraft_ui_egui::docking::command(&mut app, false, &json!({"operation":"float","panel": id, "rect":[160.0,140.0,260.0,160.0]})).unwrap();
    }
    // Close them through the UI command.
    draftcraft_ui_egui::menus::activate(&mut app, "ui.ribbon.returnpanels");
    assert!(!app.ui.docking.layout.panels().iter().any(|p| matches!(p, draftcraft_ui_egui::docking::Panel::Ribbon { .. })));
    assert!(app.ui.docking.hidden.iter().all(|(p, _)| !matches!(p, draftcraft_ui_egui::docking::Panel::Ribbon { .. })));
}

#[test]
fn per_panel_return_closes_only_that_panel() {
    let mut app = CadApp::new(draftcraft_engine::Session::new(), Services::default());
    for (tab, panel) in [("Home", "Draw"), ("Home", "Modify")] {
        let id = format!("ribbon:{tab}:{panel}");
        draftcraft_ui_egui::docking::command(&mut app, false, &json!({"operation":"open","panel": id})).unwrap();
        draftcraft_ui_egui::docking::command(&mut app, false, &json!({"operation":"float","panel": id, "rect":[280.0,180.0,260.0,160.0]})).unwrap();
    }
    // Close only Draw.
    draftcraft_ui_egui::docking::command(&mut app, false, &json!({"operation":"close","panel":"ribbon:Home:Draw"})).unwrap();
    // Modify remains.
    assert!(
        app.ui
            .docking
            .layout
            .panels()
            .iter()
            .any(|p| matches!(p, draftcraft_ui_egui::docking::Panel::Ribbon { tab, panel } if *tab == "Home" && *panel == "Modify"))
    );
    assert!(
        !app.ui
            .docking
            .layout
            .panels()
            .iter()
            .any(|p| matches!(p, draftcraft_ui_egui::docking::Panel::Ribbon { tab, panel } if *tab == "Home" && *panel == "Draw"))
    );
}

#[test]
fn unknown_ribbon_id_opens_nothing_special_and_is_dropped() {
    let mut app = CadApp::new(draftcraft_engine::Session::new(), Services::default());
    // Operation with an unknown ribbon id resolves to a safe built-in (Properties) rather than leaking or erroring.
    let _ = draftcraft_ui_egui::docking::command(&mut app, false, &json!({"operation":"open","panel":"ribbon:Unknown:Foo"})).unwrap();
    assert!(app.ui.docking.layout.contains(&draftcraft_ui_egui::docking::Panel::Properties));
}

/// Where a torn-off ribbon panel's pointer docks it: by the left or right edge, at or below
/// the bottom edge (the command line and the status bar), and nowhere over the ribbon or in the
/// middle; each edge's moves dock it there.
#[test]
fn tearoff_let_go_by_an_edge_docks_there() {
    use draftcraft_ui_egui::docking::{Panel, RIBBON_SNAP, RibbonEdge, ribbon_drop_edge, ribbon_snap_actions};
    use egui::pos2;
    let area = egui::Rect::from_min_size(pos2(0.0, 100.0), egui::vec2(1400.0, 774.0));
    const { assert!(RIBBON_SNAP >= 48.0) };
    assert_eq!(ribbon_drop_edge(pos2(2.0, 400.0), area), Some(RibbonEdge::Left));
    assert_eq!(ribbon_drop_edge(pos2(50.0, 400.0), area), Some(RibbonEdge::Left));
    assert_eq!(ribbon_drop_edge(pos2(1397.0, 400.0), area), Some(RibbonEdge::Right));
    assert_eq!(ribbon_drop_edge(pos2(640.0, 850.0), area), Some(RibbonEdge::Bottom), "over the command line");
    assert_eq!(ribbon_drop_edge(pos2(640.0, 890.0), area), Some(RibbonEdge::Bottom), "over the status bar, below the area");
    assert_eq!(ribbon_drop_edge(pos2(640.0, 400.0), area), None);
    assert_eq!(ribbon_drop_edge(pos2(2.0, 60.0), area), None, "over the ribbon");
    let draw = Panel::Ribbon { tab: "Home", panel: "Draw" };
    for edge in [RibbonEdge::Left, RibbonEdge::Right, RibbonEdge::Bottom] {
        let mut app = CadApp::new(draftcraft_engine::Session::new(), Services::default());
        draftcraft_ui_egui::docking::command(&mut app, false, &json!({"operation":"open","panel":"ribbon:Home:Draw"})).unwrap();
        draftcraft_ui_egui::docking::command(
            &mut app,
            false,
            &json!({"operation":"float","panel":"ribbon:Home:Draw","rect": [500.0, 300.0, 280.0, 160.0]}),
        )
        .unwrap();
        let id = app.ui.docking.layout.floating.iter().find(|w| w.panels().any(|p| *p == draw)).expect("floats").id;
        for action in ribbon_snap_actions(&app.ui.docking.layout, id, edge) {
            draftcraft_ui_egui::docking::command(&mut app, false, &json!({"action": action})).unwrap();
        }
        assert!(app.ui.docking.layout.contains(&draw), "{edge:?}: still open");
        assert!(!app.ui.docking.layout.floating.iter().any(|w| w.panels().any(|p| *p == draw)), "{edge:?}: docked");
    }
}

/// Real pointer input: dragging a torn-off ribbon panel's title bar to the left, right or bottom
/// edge and letting go docks it there; let go in the middle it still floats.
#[test]
fn dragging_a_tearoff_title_to_an_edge_docks_it() {
    use draftcraft_ui_egui::docking::Panel;
    use egui::{Event, Modifiers, PointerButton, pos2};
    let draw = Panel::Ribbon { tab: "Home", panel: "Draw" };
    for edge in ["right", "left", "bottom", "middle"] {
        let mut s = draftcraft_engine::Session::new();
        s.open_drawing(draftcraft_engine::doc::Drawing::new_metric(), "T", None);
        let mut app = CadApp::new(s, Services::default());
        draftcraft_ui_egui::docking::command(&mut app, false, &json!({"operation":"open","panel":"ribbon:Home:Draw"})).unwrap();
        draftcraft_ui_egui::docking::command(
            &mut app,
            false,
            &json!({"operation":"float","panel":"ribbon:Home:Draw","rect":[500.0, 400.0, 280.0, 160.0]}),
        )
        .unwrap();
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1400.0, 900.0)).with_accessibility_check(false).build_ui_state(
            |ui, app: &mut CadApp| {
                app.logic(ui.ctx());
                app.ui(ui);
            },
            app,
        );
        h.run();
        let r = h.state().ui.docking.layout.floating.iter().find(|w| w.panels().any(|p| *p == draw)).expect("floats").rect;
        let from = pos2(r[0] + r[2] / 2.0, r[1] + 7.0);
        let to = match edge {
            "right" => pos2(1400.0 - 3.0, 400.0),
            "left" => pos2(2.0, 400.0),
            "bottom" => pos2(640.0, 900.0 - 25.0),
            _ => pos2(640.0, 380.0),
        };
        let press = |pos, pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        h.event(Event::PointerMoved(from));
        h.event(press(from, true));
        h.step();
        for k in 1..=10 {
            h.event(Event::PointerMoved(from + (to - from) * (k as f32 / 10.0)));
            h.step();
        }
        let preview = draftcraft_ui_egui::docking::ribbon_drop_preview(&h.ctx);
        assert_eq!(preview.as_deref(), (edge != "middle").then_some(edge), "{edge}: the drop highlight while dragging");
        h.event(press(to, false));
        h.run_steps(10);
        let layout = &h.state().ui.docking.layout;
        let floating = layout.floating.iter().any(|w| w.panels().any(|p| *p == draw));
        assert!(layout.contains(&draw), "{edge}: still open");
        assert_eq!(floating, edge == "middle", "{edge}: {:?}", layout.floating.iter().map(|w| w.rect).collect::<Vec<_>>());
    }
}

/// Narrowing a torn-off panel's window wraps its tools onto new rows instead of cutting them off
/// at the right, and widening it flows them back: at any width every tool of the Draw panel
/// sits inside the window.
#[test]
fn tearoff_tools_reflow_inside_the_window_at_any_width() {
    use draftcraft_ui_egui::docking::Panel;
    use egui::{Rect, pos2, vec2};
    use egui_kittest::kittest::Queryable;
    let draw = Panel::Ribbon { tab: "Home", panel: "Draw" };
    let tools = ["Line", "Polyline", "Circle", "Arc", "Rectangle", "Ellipse", "Hatch", "Spline Fit", "Conic"];
    let mut tops = Vec::new();
    for width in [220.0_f32, 250.0, 280.0, 330.0, 420.0, 640.0] {
        let mut s = draftcraft_engine::Session::new();
        s.open_drawing(draftcraft_engine::doc::Drawing::new_metric(), "T", None);
        let mut app = CadApp::new(s, Services::default());
        draftcraft_ui_egui::docking::command(&mut app, false, &json!({"operation":"open","panel":"ribbon:Home:Draw"})).unwrap();
        draftcraft_ui_egui::docking::command(
            &mut app,
            false,
            &json!({"operation":"float","panel":"ribbon:Home:Draw","rect":[500.0, 300.0, width, 260.0]}),
        )
        .unwrap();
        let mut h = egui_kittest::Harness::builder().with_size(vec2(1400.0, 900.0)).with_accessibility_check(false).build_ui_state(
            |ui, app: &mut CadApp| {
                app.logic(ui.ctx());
                app.ui(ui);
            },
            app,
        );
        h.run();
        let r = h.state().ui.docking.layout.floating.iter().find(|w| w.panels().any(|p| *p == draw)).expect("floats").rect;
        let win = Rect::from_min_size(pos2(r[0], r[1]), vec2(r[2], r[3]));
        let mut top_of = std::collections::HashMap::new();
        for tool in tools {
            let node = h
                .get_all_by_label(tool)
                .map(|n| n.rect())
                .find(|n| win.contains_rect(*n))
                .unwrap_or_else(|| panic!("{tool} at width {width}: not inside the window {win:?}"));
            top_of.insert(tool, node.top());
        }
        tops.push((width, top_of["Spline Fit"] - top_of["Line"]));
    }
    // The small-button columns sit below the large buttons when narrow, beside them when wide.
    assert!(tops[0].1 > 20.0, "{tops:?}");
    assert!(tops.last().unwrap().1 < 20.0, "{tops:?}");
}
