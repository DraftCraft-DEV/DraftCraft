//! Workspace modes: 2D Drafting (the ribbon, the default), Classic (menu bar and toolbars, black
//! by default), 3D Modeling and Command Line; their colours and toolbars are the user's to change,
//! and the default one survives a restart.

use draftcraft_engine::Session;
use draftcraft_ui_egui::theme::{self, ThemePref, Tokens};
use draftcraft_ui_egui::workspaces::{self, Mode};
use draftcraft_ui_egui::{CadApp, Services, UiState};
use egui::accesskit::Role;
use egui::{Color32, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;

fn app() -> CadApp {
    let mut app = CadApp::new(Session::default(), Services::default());
    app.run("new", json!({})).unwrap();
    app.ui.start_tab = false;
    app
}

fn harness(app: CadApp) -> Harness<'static, CadApp> {
    let mut h = Harness::builder().with_size(vec2(1600.0, 900.0)).build_ui_state(
        |ui, app: &mut CadApp| {
            app.logic(&ui.ctx().clone());
            app.ui(ui);
        },
        app,
    );
    h.run_steps(4);
    h
}

#[test]
fn classic_is_the_default_and_workspace_reports_the_modes() {
    let mut app = app();
    let r = app.run("workspace", json!({})).unwrap();
    assert_eq!(r["current"], "2D Drafting");
    assert_eq!(r["default"], "2D Drafting");
    let mut want = vec!["2D Drafting", "Classic"];
    if cfg!(feature = "solids") {
        want.push("3D Modeling");
    }
    want.push("Command Line");
    assert_eq!(r["available"], json!(want));
    assert!(app.run("workspace", json!({"name": "Nowhere"})).is_err());
    assert!(app.run("workspace", json!({"name": 3})).is_err());
    assert!(app.run("workspace", json!({"make_default": "yes"})).is_err());
    assert!(app.run("ribbonlayout", json!({})).is_err(), "no RIBBONLAYOUT command");
}

#[test]
fn switching_by_command_and_making_a_default_that_survives_a_restart() {
    let mut app = app();
    let r = app.run("workspace", json!({"name": "Classic", "make_default": true})).unwrap();
    assert_eq!((r["current"].as_str(), r["default"].as_str()), (Some("Classic"), Some("Classic")));
    assert_eq!(workspaces::mode(&app), Mode::Classic);
    let prefs = app.prefs_json();
    let mut b = CadApp::new(Session::default(), Services::default());
    b.load_prefs(&prefs);
    assert_eq!(workspaces::current(&b), "Classic");
    assert_eq!(b.ui.theme, ThemePref::Black);
    b.run("workspace", json!({"name": "command line"})).unwrap();
    assert_eq!(workspaces::mode(&b), Mode::CommandLine);
}

#[test]
fn settings_naming_a_mode_keep_that_mode() {
    // "2D Drafting" is the ribbon (as it always was), "Classic" the menu bar and toolbars.
    let mut a = CadApp::new(Session::default(), Services::default());
    a.load_prefs(r#"{"defaultWorkspace": "2D Drafting"}"#);
    assert_eq!(workspaces::default_name(&a), "2D Drafting");
    assert_eq!(workspaces::mode(&a), Mode::Drafting2D);
    a.load_prefs(r#"{"currentWorkspace": "Classic", "defaultWorkspace": "Classic"}"#);
    assert_eq!(workspaces::default_name(&a), "Classic");
    assert_eq!(workspaces::mode(&a), Mode::Classic);
    // A saved workspace without a base is the ribbon one.
    let mut b = CadApp::new(Session::default(), Services::default());
    b.load_prefs(r#"{"workspaces": [{"name": "Mine", "showStatusBar": false}, {"name": "Old", "base": "Classic"}]}"#);
    let names = workspaces::names(&b);
    assert!(names.iter().any(|n| n == "Mine") && names.iter().any(|n| n == "Old"));
    b.run("workspace", json!({"name": "Mine"})).unwrap();
    assert_eq!(workspaces::mode(&b), Mode::Drafting2D, "a saved workspace without a base is 2D Drafting");
    b.run("workspace", json!({"name": "Old"})).unwrap();
    assert_eq!(workspaces::mode(&b), Mode::Classic);
}

#[test]
fn drafting_puts_the_black_theme_on_and_leaving_gives_the_users_back() {
    let mut app = app();
    app.run("ui.theme", json!({"theme": "light"})).unwrap();
    app.run("workspace", json!({"name": "Classic"})).unwrap();
    assert_eq!(app.ui.theme, ThemePref::Black);
    app.run("workspace", json!({"name": "2D Drafting"})).unwrap();
    assert_eq!(app.ui.theme, ThemePref::Light);
    // A theme chosen in Classic is the user's: leaving keeps it.
    app.run("workspace", json!({"name": "Classic"})).unwrap();
    app.run("ui.theme", json!({"theme": "dark"})).unwrap();
    app.run("workspace", json!({"name": "2D Drafting"})).unwrap();
    assert_eq!(app.ui.theme, ThemePref::Dark);
}

#[test]
fn the_black_theme_has_a_black_drawing_area_and_a_white_grid() {
    let b = Tokens::BLACK;
    assert_eq!(b.canvas, Color32::BLACK);
    assert_eq!((b.chrome, b.chrome_dark), (Color32::BLACK, Color32::BLACK));
    assert_eq!(b.text, Color32::WHITE);
    let grey = |c: Color32| c.r() == c.g() && c.g() == c.b();
    assert!(grey(b.grid_minor) && grey(b.grid_major), "a white (neutral) grid");
    // Low enough that the drawing reads over it (about 22 % and 45 % white), still clearly there.
    assert!(
        b.grid_major.r() > b.grid_minor.r() && (0x30..=0x48).contains(&b.grid_minor.r()) && (0x60..=0x80).contains(&b.grid_major.r()),
        "minor visible, major stronger, neither swamping the drawing"
    );
    assert!(b.accent.b() > b.accent.r(), "a cool blue accent");
}

#[test]
fn colours_are_customizable_per_mode_and_reset_to_default() {
    let mut app = app();
    let r = app.run("options", json!({"colors": {"Classic": {"gridMinor": "#ffffff40", "text": "#eeeeee"}}})).unwrap();
    let minor = &r["colors"]["Classic"]["gridMinor"];
    assert_eq!((minor["color"].as_str(), minor["custom"].as_bool()), (Some("#ffffff40"), Some(true)));
    assert_eq!(r["colors"]["Classic"]["modelBackground"]["default"], "#000000");
    assert_eq!(r["colors"]["2D Drafting"]["text"]["custom"], false, "other modes keep theirs");
    assert!(app.run("options", json!({"colors": {"Nowhere": {}}})).is_err());
    assert!(app.run("options", json!({"colors": {"2D Drafting": {"sparkle": "#fff"}}})).is_err());
    assert!(app.run("options", json!({"colors": {"2D Drafting": {"text": "blue"}}})).is_err());
    // Kept across restarts.
    let prefs = app.prefs_json();
    let mut b = CadApp::new(Session::default(), Services::default());
    b.load_prefs(&prefs);
    assert_eq!(b.ui.mode_colors.get("Classic").and_then(|m| m.get("gridMinor")).map(String::as_str), Some("#ffffff40"));
    // Shown while that mode is current.
    b.run("workspace", json!({"name": "Classic"})).unwrap();
    let mut h = harness(b);
    h.run_steps(2);
    assert_eq!(Tokens::get().grid_minor, Color32::from_rgba_unmultiplied(0xff, 0xff, 0xff, 0x40));
    assert_eq!(Tokens::get().canvas, Color32::BLACK);
    // Reset one, then the mode.
    let r = h.state_mut().run("options", json!({"colors": {"Classic": {"text": null}}})).unwrap();
    assert_eq!(r["colors"]["Classic"]["text"]["custom"], false);
    h.state_mut().run("options", json!({"colors": {"Classic": null}})).unwrap();
    assert!(h.state().ui.mode_colors.is_empty());
    theme::set_mode_colors(theme::ModeColors::default());
}

#[test]
fn every_toolbar_button_is_a_real_command_with_its_icon_and_a_full_tooltip() {
    use draftcraft_ui_egui::toolbars;
    let mut no_icon = Vec::new();
    for bar in toolbars::standard() {
        // A flyout stands for its list's tools: its face is the first of them.
        let entries: Vec<String> = bar
            .commands
            .iter()
            .flat_map(|c| match toolbars::flyout(c) {
                Some(f) => f.preset.commands().map(str::to_string).take(1).collect::<Vec<_>>(),
                None => vec![c.clone()],
            })
            .collect();
        for c in entries.iter().filter(|c| *c != toolbars::SEPARATOR_ID) {
            let snap = c.starts_with('_');
            assert!(
                snap || draftcraft_engine::find_command(c).is_some() || draftcraft_ui_egui::menus::is_ui_command(c),
                "{} toolbar: {c} is not a command",
                bar.name
            );
            assert!(toolbars::known(c), "{c}");
            if snap {
                assert!(
                    draftcraft_engine::pointmod::parse_snap(c).is_some() || ["_from", "_tt", "_non"].contains(&c.as_str()),
                    "{c} is no snap override"
                );
            } else if toolbars::icon(c).is_none() {
                no_icon.push(c.clone());
            }
            assert!(toolbars::description(c).is_some(), "{} toolbar: {c} has no description", bar.name);
            assert!(toolbars::tooltip(c).lines().count() >= 2, "{c}: name and description at least");
        }
    }
    assert!(no_icon.is_empty(), "no icon: {no_icon:?}");
    assert_eq!(toolbars::tooltip("line"), "Line\nDraws straight line segments\nLINE");
    assert_eq!(toolbars::tooltip("_endp"), "Endpoint\nSnaps to the closest endpoint\nENDP");
}

#[test]
fn the_toolbars_stand_where_the_classic_layout_has_them() {
    use draftcraft_ui_egui::toolbars::{self, Dock};
    let bars = toolbars::standard();
    let side = |d: Dock| bars.iter().filter(|b| b.dock == d && b.visible).map(|b| b.name.as_str()).collect::<Vec<_>>();
    assert_eq!(side(Dock::Left), ["Draw", "Object Snap"], "Draw at the edge, Object Snap inside it");
    assert_eq!(side(Dock::Right), ["Modify", "Palettes"], "Modify at the edge, the palette launcher inside it");
    assert_eq!(side(Dock::Top), ["Standard", toolbars::PROPERTIES]);
    let draw = &bars.iter().find(|b| b.name == "Draw").unwrap().commands;
    assert_eq!(&draw[..3], ["line", "xline", "flyout:rectangle"]);
    let snaps = &bars.iter().find(|b| b.name == "Object Snap").unwrap().commands;
    assert_eq!(snaps.last().map(String::as_str), Some("osnap"), "the settings gear at the bottom");
    assert_eq!(draftcraft_ui_egui::menus::DRAFTING_MENUS.len(), draftcraft_ui_egui::menus::MENUS.len());
    for m in draftcraft_ui_egui::menus::MENUS {
        assert!(draftcraft_ui_egui::menus::DRAFTING_MENUS.contains(m), "{m}");
    }
}

#[test]
fn every_menu_item_is_a_real_command() {
    let mut app = app();
    fn walk(e: &draftcraft_ui_egui::menus::Entry) {
        match e {
            draftcraft_ui_egui::menus::Entry::Item { id, .. } => {
                // File ▸ Open Recent's items, and Tools ▸ Workspaces' workspaces, numbered.
                let workspace = id.strip_prefix(workspaces::MENU_ITEM).is_some_and(|n| n.parse::<usize>().is_ok());
                assert!(
                    id.starts_with("ui.recent.")
                        || workspace
                        || draftcraft_engine::find_command(id).is_some()
                        || draftcraft_ui_egui::menus::is_ui_command(id),
                    "{id}"
                );
            }
            draftcraft_ui_egui::menus::Entry::Sub { children, .. } => children.iter().for_each(walk),
        }
    }
    // With the application bar too, and without it (its items join the File menu).
    for shown in [true, false] {
        app.ui.show_app_bar = shown;
        for (_, entries) in draftcraft_ui_egui::menus::tree(&app) {
            entries.iter().for_each(walk);
        }
    }
}

#[test]
fn colour_presets_set_every_colour_and_default_brings_them_back() {
    let mut app = app();
    let r = app.run("options", json!({"colors": {"Classic": "ARES"}})).unwrap();
    assert_eq!(r["colors"]["Classic"]["accent"]["color"], "#f28a1e");
    assert_eq!(r["colors"]["Classic"]["modelBackground"]["color"], "#000000");
    let r = app.run("options", json!({"colors": {"Classic": "draftsight"}})).unwrap();
    assert_eq!(r["colors"]["Classic"]["ribbon"]["color"], "#4b4b4b");
    assert!(app.run("options", json!({"colors": {"Classic": "Nowhere"}})).is_err());
    app.run("options", json!({"colors": {"Classic": "Default"}})).unwrap();
    assert!(app.ui.mode_colors.is_empty());
}

#[test]
fn toolbars_are_customizable_and_saved_with_a_workspace() {
    let mut app = app();
    app.run("workspace", json!({"name": "Classic"})).unwrap();
    let r =
        app.run("ui.cui", json!({"toolbars": {"Draw": {"dock": "right", "commands": ["line", "circle"]}, "Dimension": {"visible": true}}})).unwrap();
    let draw = r["toolbars"].as_array().unwrap().iter().find(|t| t["name"] == "Draw").unwrap();
    assert_eq!((draw["dock"].as_str(), draw["commands"].clone()), (Some("right"), json!(["line", "circle"])));
    assert!(app.run("ui.cui", json!({"toolbars": {"Draw": {"commands": ["nosuch"]}}})).is_err());
    assert!(app.run("ui.cui", json!({"toolbars": {"Draw": {"dock": "middle"}}})).is_err());
    // A customized mode saved as a named workspace keeps the toolbars and its base mode.
    app.run("workspace", json!({"operation": "saveAs", "name": "My Drafting"})).unwrap();
    app.run("ui.cui", json!({"toolbars": null})).unwrap();
    assert_eq!(app.ui.toolbars, None, "reset to the standard toolbars");
    app.run("workspace", json!({"name": "2D Drafting"})).unwrap();
    app.run("workspace", json!({"name": "My Drafting"})).unwrap();
    assert_eq!(workspaces::mode(&app), Mode::Classic);
    let bars = app.ui.toolbars.clone().unwrap();
    assert!(bars.iter().any(|t| t.name == "Draw" && t.commands == ["line", "circle"]));
}

#[test]
fn a_toolbar_can_be_removed_and_separators_kept() {
    let mut app = app();
    let r = app.run("ui.cui", json!({"toolbars": {"Palettes": null, "Draw": {"commands": ["line", "-", "circle"]}}})).unwrap();
    let names: Vec<&str> = r["toolbars"].as_array().unwrap().iter().filter_map(|t| t["name"].as_str()).collect();
    assert!(!names.contains(&"Palettes"));
    assert_eq!(r["customToolbars"], true);
    // Saved with the interface settings.
    let saved = serde_json::to_value(&app.ui).unwrap();
    let ui: UiState = serde_json::from_value(saved).unwrap();
    assert!(ui.toolbars.as_ref().unwrap().iter().any(|t| t.name == "Draw" && t.commands == ["line", "-", "circle"]));
}

#[test]
fn command_line_mode_hides_the_ribbon_the_menus_and_the_toolbars() {
    let mut app = app();
    app.ui.in_window_menu = true;
    app.run("workspace", json!({"name": "Command Line"})).unwrap();
    let h = harness(app);
    assert!(h.query_by_role_and_label(Role::Tab, "Home").is_none(), "no ribbon");
    assert!(h.query_by_label("Line").is_none(), "no toolbars");
    assert!(h.query_by_label("Workspace").is_none(), "no application bar");
    assert!(h.query_by_label("File").is_none(), "no menu bar");
    let s = h.state();
    assert!(!workspaces::shows_app_bar(s) && !workspaces::shows_ribbon(s) && !workspaces::shows_toolbars(s) && !workspaces::shows_menu_bar(s));
    assert!(workspaces::shows_command_line(s) && workspaces::shows_status_bar(s));
    assert!(!workspaces::shows_file_tabs(s) && !workspaces::shows_navigation(s));
}

fn history(app: &CadApp) -> String {
    app.session.log.join("\n")
}

#[test]
fn command_line_mode_shows_only_the_drawing_the_command_line_and_the_status_bar() {
    // The probes find the file tab and the navigation bar where they show.
    let mut h = harness(app());
    assert!(h.query_all_by_label("Start").next().is_some(), "a file tab strip in 2D Drafting");
    assert!(h.query_all_by_label("Zoom Extents").next().is_some(), "a navigation bar in 2D Drafting");
    h.state_mut().run("workspace", json!({"name": "Command Line"})).unwrap();
    // Whatever a saved workspace says, the mode decides.
    h.state_mut().ui.show_command_line = false;
    h.state_mut().ui.show_status_bar = false;
    h.state_mut().ui.show_file_tabs = true;
    h.state_mut().ui.show_viewcube = true;
    h.run_steps(4);
    assert!(h.query_all_by_label("Start").next().is_none(), "no file tabs");
    assert!(h.query_all_by_label("Zoom Extents").next().is_none(), "no navigation bar");
    assert!(h.query_all_by_label("Pan").next().is_none(), "no navigation bar");
    assert!(h.query_all_by_label("Workspace").next().is_none(), "no title-bar workspace list");
    let s = h.state();
    assert!(workspaces::shows_command_line(s) && workspaces::shows_status_bar(s));
    // Back out: everything returns.
    h.state_mut().run("workspace", json!({"name": "2D Drafting"})).unwrap();
    h.run_steps(4);
    assert!(h.query_all_by_label("Start").next().is_some() && h.query_all_by_label("Zoom Extents").next().is_some());
    assert!(h.query_by_role_and_label(Role::Tab, "Home").is_some());
}

#[test]
fn choosing_command_line_in_the_interface_asks_first_and_cancel_changes_nothing() {
    let mut h = harness(app());
    h.get_by_label("Workspace").click();
    h.run_steps(3);
    let item = h.query_all_by_label("Command Line").find(|n| n.accesskit_node().role() != Role::Label);
    item.expect("Command Line in the list").click();
    h.run_steps(4);
    assert!(h.query_by_label("Switch to Command Line?").is_some(), "the confirmation");
    assert!(h.state().ui.pending_workspace.is_some());
    assert_eq!(workspaces::current(h.state()), "2D Drafting", "nothing changes yet");
    h.get_by_label("Cancel").click();
    h.run_steps(4);
    assert!(h.query_by_label("Switch to Command Line?").is_none());
    assert_eq!(workspaces::mode(h.state()), Mode::Drafting2D);
    assert!(h.query_by_role_and_label(Role::Tab, "Home").is_some(), "the ribbon stays");
    // Again, and Escape cancels too.
    h.state_mut().ui.pending_workspace = None;
    workspaces::request_switch(h.state_mut(), "command line");
    h.run_steps(3);
    assert!(h.query_by_label("Switch to Command Line?").is_some());
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert!(h.state().ui.pending_workspace.is_none());
    assert_eq!(workspaces::mode(h.state()), Mode::Drafting2D);
    // Confirm switches.
    workspaces::request_switch(h.state_mut(), "Command Line");
    h.run_steps(3);
    h.get_by_label("Switch").click();
    h.run_steps(4);
    assert_eq!(workspaces::mode(h.state()), Mode::CommandLine);
    assert!(h.query_by_label("Switch to Command Line?").is_none());
    assert!(history(h.state()).contains("type WORKSPACE"), "the history says how to get back");
    // From Command Line, choosing it again (and any other mode) asks nothing.
    workspaces::request_switch(h.state_mut(), "Command Line");
    assert!(h.state().ui.pending_workspace.is_none());
    workspaces::request_switch(h.state_mut(), "Classic");
    assert_eq!(workspaces::mode(h.state()), Mode::Classic);
    // A switch to another mode never asks.
    workspaces::request_switch(h.state_mut(), "2D Drafting");
    assert!(h.state().ui.pending_workspace.is_none());
    assert_eq!(workspaces::mode(h.state()), Mode::Drafting2D);
}

#[test]
fn typed_switches_into_command_line_need_no_confirmation_and_say_how_to_get_back() {
    let mut app = app();
    assert!(app.cmdline("workspace command line").is_none());
    assert_eq!(workspaces::mode(&app), Mode::CommandLine);
    assert!(app.ui.pending_workspace.is_none());
    assert!(history(&app).contains("type WORKSPACE"));
    // The JSON form and a script never ask either.
    let mut b = CadApp::new(Session::default(), Services::default());
    b.run("workspace", json!({"name": "Command Line"})).unwrap();
    assert!(b.ui.pending_workspace.is_none());
    assert_eq!(workspaces::mode(&b), Mode::CommandLine);
}

#[test]
fn typed_workspace_switches_by_name_prefix_or_prompt_from_every_mode() {
    let mut app = app();
    app.run("workspace", json!({"name": "Command Line"})).unwrap();
    // Name typed after the command, in full, any case.
    assert!(app.cmdline("WORKSPACE classic").is_none());
    assert_eq!(workspaces::mode(&app), Mode::Classic);
    assert!(workspaces::shows_toolbars(&app) && workspaces::shows_menu_bar(&app));
    // The prompt route, with a unique prefix, from Command Line.
    app.run("workspace", json!({"name": "Command Line"})).unwrap();
    assert!(app.cmdline("workspace").is_none());
    let h = history(&app);
    assert!(h.contains("Enter workspace name") && h.contains("2D Drafting, Classic"), "the prompt lists the choices: {h}");
    assert!(app.ui.workspace_prompt);
    assert!(app.cmdline("2d").is_none());
    assert!(!app.ui.workspace_prompt);
    assert_eq!(workspaces::mode(&app), Mode::Drafting2D);
    assert!(workspaces::shows_ribbon(&app));
    // WSCURRENT is the same.
    app.run("workspace", json!({"name": "Command Line"})).unwrap();
    assert!(app.cmdline("wscurrent").is_none());
    assert!(app.cmdline("cla").is_none());
    assert_eq!(workspaces::mode(&app), Mode::Classic);
    // Unknown and ambiguous names are refused and keep the mode.
    app.run("workspace", json!({"name": "Command Line"})).unwrap();
    assert!(app.cmdline("workspace nowhere").is_some());
    assert_eq!(workspaces::mode(&app), Mode::CommandLine);
    assert!(app.cmdline("workspace").is_none());
    assert!(app.cmdline("zzz").is_some());
    assert!(!app.ui.workspace_prompt);
    assert_eq!(workspaces::mode(&app), Mode::CommandLine);
    app.run("workspace", json!({"name": "Classic"})).unwrap();
    assert!(app.cmdline("workspace c").is_some(), "Classic and Command Line both start with C");
    assert_eq!(workspaces::mode(&app), Mode::Classic);
    // An empty answer keeps the workspace.
    assert!(app.cmdline("workspace").is_none());
    assert!(app.cmdline("").is_none());
    assert_eq!(workspaces::mode(&app), Mode::Classic);
}

#[test]
fn drafting_shows_the_menus_the_toolbars_and_properties_and_no_ribbon() {
    let mut app = app();
    app.ui.in_window_menu = false;
    app.run("workspace", json!({"name": "Classic"})).unwrap();
    let h = harness(app);
    assert!(h.query_by_role_and_label(Role::Tab, "Home").is_none(), "no ribbon");
    assert!(h.query_all_by_label("Line").next().is_some(), "the Draw toolbar");
    assert!(h.query_all_by_label("Endpoint").next().is_some(), "the Object Snap toolbar");
    assert!(h.query_all_by_label("Trim").next().is_some(), "the Modify toolbar");
    assert!(h.query_by_label("Workspace").is_some(), "the workspace list stays");
    assert!(workspaces::shows_menu_bar(h.state()), "the menu bar, whatever 2D Drafting's choice");
    assert!(draftcraft_ui_egui::docking::is_open(h.state(), draftcraft_ui_egui::docking::Panel::Properties));
    assert!(!h.state().ui.show_toolsets);
}

#[test]
fn a_palette_launcher_button_opens_and_closes_its_palette() {
    use draftcraft_ui_egui::docking::{self, Panel};
    let mut app = app();
    app.run("workspace", json!({"name": "Classic"})).unwrap();
    assert!(!docking::is_open(&app, Panel::Layers));
    draftcraft_ui_egui::toolbars::activate(&mut app, "ui.panel.layers");
    assert!(docking::is_open(&app, Panel::Layers));
    draftcraft_ui_egui::toolbars::activate(&mut app, "ui.panel.layers");
    assert!(!docking::is_open(&app, Panel::Layers));
    // A snap override away from a point prompt only says so.
    draftcraft_ui_egui::toolbars::activate(&mut app, "_endp");
}
#[test]
fn the_workspace_list_switches_modes() {
    let mut h = harness(app());
    assert!(h.query_by_role_and_label(Role::Tab, "Home").is_some());
    h.get_by_label("Workspace").click();
    h.run_steps(3);
    let item = h.query_all_by_label("Classic").find(|n| n.accesskit_node().role() != Role::Label);
    item.expect("Classic in the list").click();
    h.run_steps(4);
    assert_eq!(workspaces::current(h.state()), "Classic");
    assert!(h.query_by_role_and_label(Role::Tab, "Home").is_none());
}

fn restart(a: &CadApp) -> CadApp {
    let mut b = CadApp::new(Session::default(), Services::default());
    b.load_prefs(&a.prefs_json());
    b
}

#[test]
fn quitting_in_2d_drafting_gives_the_users_theme_back_after_a_restart() {
    // The default is 2D Drafting: the next start is 2D Drafting, in the user's own theme.
    let mut a = app();
    a.run("ui.theme", json!({"theme": "light"})).unwrap();
    a.run("workspace", json!({"name": "Classic"})).unwrap();
    assert_eq!(a.ui.theme, ThemePref::Black);
    let b = restart(&a);
    assert_eq!(workspaces::current(&b), "2D Drafting");
    assert_eq!(b.ui.theme, ThemePref::Light, "not left black");
    // The default is Classic: it starts black, and leaving it still gives Light back.
    a.run("workspace", json!({"make_default": true})).unwrap();
    let mut c = restart(&a);
    assert_eq!((workspaces::current(&c).as_str(), c.ui.theme), ("Classic", ThemePref::Black));
    c.run("workspace", json!({"name": "2D Drafting"})).unwrap();
    assert_eq!(c.ui.theme, ThemePref::Light);
}

#[test]
fn the_layout_restored_at_start_is_kept_when_it_is_the_default_workspaces() {
    let mut a = app();
    a.run("workspace", json!({"name": "Command Line", "make_default": true})).unwrap();
    // The user turned the file tabs off in Command Line; the restored layout keeps that.
    a.ui.show_file_tabs = false;
    let mut b = CadApp::new(Session::default(), Services::default());
    b.ui = a.ui.clone();
    b.ui.current_workspace.clear();
    b.load_prefs(&a.prefs_json());
    assert_eq!(workspaces::current(&b), "Command Line");
    assert!(!b.ui.show_file_tabs, "the restored layout was not reset to the built-in one");
}

#[test]
fn saved_workspaces_toolbars_and_the_qat_survive_a_restart() {
    let mut a = app();
    a.run("workspace", json!({"name": "Classic"})).unwrap();
    a.run("ui.cui", json!({"toolbars": {"Draw": {"commands": ["line", "-", "circle"]}}, "qat": ["new", "line"], "hiddenTabs": ["Output"]})).unwrap();
    a.run("workspace", json!({"operation": "saveAs", "name": "My Drafting"})).unwrap();
    a.run("workspace", json!({"name": "My Drafting", "make_default": true})).unwrap();
    let b = restart(&a);
    assert_eq!(workspaces::default_name(&b), "My Drafting");
    assert_eq!(workspaces::current(&b), "My Drafting");
    assert_eq!(workspaces::mode(&b), Mode::Classic, "the base mode is kept");
    let draw = draftcraft_ui_egui::toolbars::toolbars(&b).into_iter().find(|t| t.name == "Draw").unwrap();
    assert_eq!(draw.commands, ["line", "-", "circle"]);
    assert_eq!(b.ui.qat.as_deref(), Some(&["new".to_string(), "line".to_string()][..]));
    assert_eq!(b.ui.hidden_tabs, ["Output"]);
    // Hostile prefs: a bad workspace or toolbar drops alone.
    let mut c = CadApp::new(Session::default(), Services::default());
    c.load_prefs(r#"{"workspaces": [{"name": ""}, 7, {"name": "Ok", "base": "Nowhere", "toolbars": [{"name": "X", "commands": ["no-such"]}]}], "toolbars": [{"name": "Layers and Properties", "dock": "left"}]}"#);
    assert_eq!(workspaces::names(&c).last().map(String::as_str), Some("Ok"));
    c.run("workspace", json!({"name": "Ok"})).unwrap();
    assert_eq!(workspaces::mode(&c), Mode::Drafting2D);
    assert!(c.ui.toolbars.is_none());
}

#[test]
fn saved_colours_load_one_by_one() {
    let mut a = CadApp::new(Session::default(), Services::default());
    // A mode this build may lack, an unknown key and a bad value don't take the others with them.
    a.load_prefs(r##"{"colors": {"3D Modeling": {"accent": "#ff0000"}, "2D Drafting": {"gridMinor": "#123456", "nope": "#000000", "accent": "red"}, "Later Mode": {"accent": "#00ff00"}}}"##);
    assert_eq!(a.ui.mode_colors.get("2D Drafting").and_then(|m| m.get("gridMinor")).map(String::as_str), Some("#123456"));
    assert_eq!(a.ui.mode_colors.get("2D Drafting").map(|m| m.len()), Some(1));
    assert!(!a.ui.mode_colors.contains_key("Later Mode"));
    // The OPTIONS command keeps its all-or-nothing check.
    assert!(a.run("options", json!({"colors": {"Later Mode": {"accent": "#00ff00"}}})).is_err());
}

#[test]
fn reset_palettes_keeps_the_mode_its_colours_and_its_layout() {
    use draftcraft_ui_egui::docking::{self, Panel};
    let mut a = app();
    a.run("ui.theme", json!({"theme": "dark"})).unwrap();
    a.run("options", json!({"colors": {"Classic": {"gridMinor": "#ffffff40"}}})).unwrap();
    a.run("workspace", json!({"name": "Classic"})).unwrap();
    a.run("ui.resetpalettes", json!({})).unwrap();
    assert_eq!(workspaces::current(&a), "Classic");
    assert_eq!(a.ui.theme, ThemePref::Black);
    assert!(a.ui.mode_colors.contains_key("Classic"), "colours kept");
    assert!(docking::is_open(&a, Panel::Properties) && !docking::is_open(&a, Panel::Layers), "Classic's own layout");
    a.run("workspace", json!({"name": "2D Drafting"})).unwrap();
    assert_eq!(a.ui.theme, ThemePref::Dark, "the user's theme still comes back");
    // ui.dock.reset in Command Line keeps the drawing alone.
    a.run("workspace", json!({"name": "Command Line"})).unwrap();
    a.run("ui.dock.reset", json!({})).unwrap();
    assert!(!docking::is_open(&a, Panel::Properties) && !docking::is_open(&a, Panel::Layers));
}

#[test]
fn hatch_gets_its_options_without_a_ribbon() {
    let mut a = app();
    a.run("workspace", json!({"name": "Classic"})).unwrap();
    assert!(a.ui.show_toolbar, "the ribbon's own switch is untouched");
    assert!(!draftcraft_ui_egui::hatchbar::has_ribbon(&a), "but no ribbon shows");
}

#[test]
fn layers_and_properties_docks_at_the_top_only() {
    let mut a = app();
    let e = a.run("ui.cui", json!({"toolbars": {"Layers and Properties": {"dock": "left"}}})).unwrap_err();
    assert!(e.contains("top only"), "{e}");
    assert!(a.ui.toolbars.is_none(), "nothing changed");
}

#[test]
fn a_command_line_workspace_always_keeps_the_status_bar() {
    let mut a = app();
    a.run("workspace", json!({"name": "Command Line"})).unwrap();
    a.ui.show_status_bar = false;
    a.ui.show_command_line = false;
    a.run("workspace", json!({"operation": "saveAs", "name": "Bare"})).unwrap();
    a.run("workspace", json!({"name": "2D Drafting"})).unwrap();
    a.run("workspace", json!({"name": "Bare"})).unwrap();
    assert!(a.ui.show_status_bar, "the status bar's workspace button is the way back");
}

#[test]
fn drafting_docks_the_command_window_with_its_history() {
    let mut a = app();
    a.run("workspace", json!({"name": "Classic"})).unwrap();
    assert!(draftcraft_ui_egui::cmdline::docked(&a));
    a.run("workspace", json!({"name": "2D Drafting"})).unwrap();
    assert!(!draftcraft_ui_egui::cmdline::docked(&a), "2D Drafting keeps the floating bar");
}

#[test]
fn a_workspace_switch_is_information_not_a_warning() {
    let mut a = app();
    a.run("workspace", json!({"name": "Classic"})).unwrap();
    assert!(a.status_is_info);
    a.set_status("trouble");
    assert!(!a.status_is_info);
}
