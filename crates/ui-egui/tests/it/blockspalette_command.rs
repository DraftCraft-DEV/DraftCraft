use draftcraft_engine::Session;
use draftcraft_ui_egui::docking::Panel;
use draftcraft_ui_egui::palettes::DRAFTING;
use draftcraft_ui_egui::{CadApp, Services};
use egui::{accesskit::Role, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;

#[test]
fn typing_blockspalette_opens_the_palette() {
    let mut app = CadApp::new(Session::new(), Services::default());
    // Ensure palettes are visible and have a right dock to host Blocks.
    app.run("ui.toggle.palettes", json!({"on": true})).unwrap();
    assert!(app.cmdline("BLOCKSPALETTE").is_none());
    assert!(app.ui.docking.layout.contains(&Panel::Blocks), "BLOCKSPALETTE must add the palette to the layout");
    assert!(
        !app.ui.docking.layout.floating.iter().any(|w| w.contains(&Panel::Blocks)),
        "with Properties docked, Blocks should appear as a docked palette, not a floating OS window"
    );
    assert!(
        app.session.log.iter().any(|l| l.eq_ignore_ascii_case("Command: BLOCKSPALETTE")),
        "typed BLOCKSPALETTE should echo in the command history, got {:?}",
        app.session.log
    );
    // A second time brings the open palette forward; it must not toggle closed.
    assert!(app.cmdline("BLOCKSPALETTE").is_none());
    assert!(app.ui.docking.layout.contains(&Panel::Blocks));

    // The ui.panel.blocks id also works, including with an empty JSON object.
    app.run("ui.dock", json!({"operation":"close","panel":"blocks"})).unwrap();
    assert!(!app.ui.docking.layout.contains(&Panel::Blocks));
    app.run("ui.panel.blocks", json!({})).unwrap();
    assert!(app.ui.docking.layout.contains(&Panel::Blocks));
}

#[test]
fn the_insert_block_tool_set_button_opens_the_blocks_palette() {
    let block = DRAFTING.iter().find(|(name, _, _)| *name == "Block").expect("the Drafting Tool Sets have a Block group");
    assert!(
        block.1.iter().any(|(_, cmd, label)| *cmd == "blockspalette" && *label == "Insert Block"),
        "Tool Sets Insert Block must open the Blocks palette, got {:?}",
        block.1
    );
    // Typed INSERT stays the command-line command; it is not this button.
    assert!(block.1.iter().all(|(_, cmd, label)| *label != "Insert Block" || *cmd != "insert"));
}

#[test]
fn blockspaletteclose_closes_the_palette_without_the_open_command_toggling() {
    let mut app = CadApp::new(Session::new(), Services::default());
    app.run("ui.toggle.palettes", json!({"on": true})).unwrap();
    assert!(app.cmdline("BLOCKSPALETTE").is_none());
    assert!(app.ui.docking.layout.contains(&Panel::Blocks));
    assert!(app.cmdline("BLOCKSPALETTE").is_none());
    assert!(app.ui.docking.layout.contains(&Panel::Blocks), "BLOCKSPALETTE must bring an open palette forward, not close it");
    assert!(app.cmdline("BLOCKSPALETTECLOSE").is_none());
    assert!(!app.ui.docking.layout.contains(&Panel::Blocks), "BLOCKSPALETTECLOSE must close the palette");
    assert!(app.cmdline("BLOCKSPALETTE").is_none());
    assert!(app.ui.docking.layout.contains(&Panel::Blocks));
}

#[test]
fn on_demand_palette_close_commands_hide_the_palette() {
    let mut app = CadApp::new(Session::new(), Services::default());
    app.run("ui.toggle.palettes", json!({"on": true})).unwrap();
    for (open, close, panel) in [
        ("QUICKCALC", "QCCLOSE", Panel::QuickCalc),
        ("ADCENTER", "ADCCLOSE", Panel::DesignCenter),
        ("TOOLPALETTES", "TOOLPALETTESCLOSE", Panel::ToolPalettes),
        ("SHEETSET", "SHEETSETHIDE", Panel::SheetSet),
    ] {
        assert!(app.cmdline(open).is_none(), "{open} should run");
        assert!(app.ui.docking.layout.contains(&panel), "{open} must open the palette");
        assert!(app.cmdline(open).is_none(), "{open} again should run");
        assert!(app.ui.docking.layout.contains(&panel), "{open} must not toggle an open palette closed");
        assert!(app.cmdline(close).is_none(), "{close} should run");
        assert!(!app.ui.docking.layout.contains(&panel), "{close} must close the palette");
    }
    // Cmd+8 / the Window menu still toggles QuickCalc.
    assert!(app.cmdline("QUICKCALC").is_none());
    assert!(app.ui.docking.layout.contains(&Panel::QuickCalc));
    app.run("ui.toggle.quickcalc", json!({})).unwrap();
    assert!(!app.ui.docking.layout.contains(&Panel::QuickCalc));
}

fn palette_harness() -> Harness<'static, CadApp> {
    let mut app = CadApp::new(Session::new(), Services::default());
    app.ui.show_toolsets = true;
    app.ui.show_palettes = true;
    app.ui.start_tab = false;
    app.ui.in_window_menu = false;
    let mut h = Harness::builder().with_size(vec2(1280.0, 800.0)).build_ui_state(
        |ui, app: &mut CadApp| {
            app.logic(&ui.ctx().clone());
            app.ui(ui);
        },
        app,
    );
    h.run_steps(5);
    h
}

#[test]
fn a_docked_blocks_palette_has_a_close_button_that_closes_it() {
    let mut h = palette_harness();
    assert!(h.state_mut().cmdline("BLOCKSPALETTE").is_none());
    h.run_steps(5);
    assert!(h.state().ui.docking.layout.contains(&Panel::Blocks));
    h.get_by_role_and_label(Role::Button, "Close Blocks Palette").click();
    h.run_steps(5);
    assert!(!h.state().ui.docking.layout.contains(&Panel::Blocks), "the tab close button must close a docked Blocks palette");
}

#[test]
fn a_floating_blocks_palette_has_a_close_button_that_closes_it() {
    let mut h = palette_harness();
    assert!(h.state_mut().cmdline("BLOCKSPALETTE").is_none());
    h.state_mut().run("ui.dock", json!({"operation": "float", "panel": "blocks", "rect": [80, 120, 320, 480]})).unwrap();
    h.run_steps(5);
    assert!(h.state().ui.docking.layout.floating.iter().any(|w| w.contains(&Panel::Blocks)));
    h.get_by_role_and_label(Role::Button, "Close Blocks Palette").click();
    h.run_steps(5);
    assert!(!h.state().ui.docking.layout.contains(&Panel::Blocks), "the close button must close a floating Blocks palette");
}
