//! Window ▸ Application Bar hides the bar along the top of the window (the application button,
//! the Quick Access Toolbar, the workspace list, the search box and the title) in 2D Drafting,
//! Classic and 3D Modeling, and each workspace keeps the choice. While it is hidden its contents
//! are elsewhere: the title in the window's title bar, the Application Menu's items in the menu
//! bar's File menu (the menu bar shows), the workspaces at the top of Tools ▸ Workspaces, and the
//! search box in Tools ▸ Search's popup. Command Line, which never has the bar, is unchanged.
//! With DRAFTCRAFT_APPBAR_SHOTS=<dir> the frames are saved as PNG files.

use draftcraft_engine::Session;
use draftcraft_ui_egui::menus::{self, Entry};
use draftcraft_ui_egui::workspaces::{self, Mode, SavedWorkspace};
use draftcraft_ui_egui::{CadApp, Services};
use egui::accesskit::Role;
use egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;

fn shots() -> Option<std::path::PathBuf> {
    std::env::var_os("DRAFTCRAFT_APPBAR_SHOTS").map(std::path::PathBuf::from)
}

fn app() -> CadApp {
    let mut app = CadApp::new(Session::default(), Services::default());
    app.run("new", json!({})).unwrap();
    app.ui.start_tab = false;
    app
}

/// 3D Modeling, as a DraftCraft built with solids saved it: a build without them reaches the
/// mode through that saved layout.
fn with_3d(mut app: CadApp) -> CadApp {
    if workspaces::built_in(draftcraft_ui_egui::ribbon::WORKSPACE_3D).is_none() {
        let w = SavedWorkspace { name: "3D Modeling".into(), base: "3D Modeling".into(), ..Default::default() };
        app.ui.workspaces.push(w);
    }
    app
}

fn harness(app: CadApp) -> Harness<'static, CadApp> {
    let builder = Harness::builder().with_size(vec2(1400.0, 860.0)).with_accessibility_check(false);
    let builder = if shots().is_some() { builder.wgpu() } else { builder };
    let mut h = builder.build_ui_state(
        |ui, app: &mut CadApp| {
            app.logic(&ui.ctx().clone());
            app.ui(ui);
        },
        app,
    );
    h.run_steps(6);
    h
}

fn save(h: &mut Harness<'static, CadApp>, name: &str) {
    if let Some(dir) = shots() {
        std::fs::create_dir_all(&dir).unwrap();
        h.run_steps(2);
        h.render().unwrap().save(dir.join(name)).unwrap();
    }
}

/// Something labelled `label` shows.
fn has(h: &Harness<'static, CadApp>, label: &str) -> bool {
    h.query_all_by_label(label).next().is_some()
}

/// A button labelled `label` shows (a menu bar title).
fn has_button(h: &Harness<'static, CadApp>, label: &str) -> bool {
    h.query_all_by_label(label).any(|n| n.accesskit_node().role() == Role::Button)
}

fn hide(app: &mut CadApp) {
    let r = app.run("ui.toggle.appbar", json!({ "on": false })).unwrap();
    assert_eq!(r["on"], false);
}

/// The menu bar's File menu.
fn file_menu(app: &CadApp) -> Vec<Entry> {
    menus::tree(app).into_iter().find(|(m, _)| m == "File").map(|(_, e)| e).unwrap()
}

fn ids(entries: &[Entry]) -> Vec<String> {
    let mut out = Vec::new();
    for e in entries {
        match e {
            Entry::Item { id, .. } => out.push(id.clone()),
            Entry::Sub { children, .. } => out.extend(ids(children)),
        }
    }
    out
}

/// Tools ▸ Workspaces.
fn workspaces_menu(app: &CadApp) -> Vec<Entry> {
    let tools = menus::tree(app).into_iter().find(|(m, _)| m == "Tools").map(|(_, e)| e).unwrap();
    tools
        .into_iter()
        .find_map(|e| match e {
            Entry::Sub { label, children } if label == "Workspaces" => Some(children),
            _ => None,
        })
        .unwrap()
}

#[test]
fn the_bar_hides_in_2d_drafting_classic_and_3d_modeling_and_the_menus_take_its_place() {
    for (name, mode) in [("2D Drafting", Mode::Drafting2D), ("Classic", Mode::Classic), ("3D Modeling", Mode::Modeling3D)] {
        let mut app = with_3d(app());
        // The menu bar's own choice is off: hiding the application bar puts it on.
        app.ui.in_window_menu = false;
        app.run("workspace", json!({ "name": name })).unwrap();
        assert_eq!(workspaces::mode(&app), mode);
        assert!(workspaces::shows_app_bar(&app), "{name}: the bar shows at first");
        let mut h = harness(app);
        assert!(has(&h, "Application Menu"), "{name}: the application button");
        assert!(has(&h, "Workspace"), "{name}: the workspace list");
        hide(h.state_mut());
        h.run_steps(4);
        assert!(!has(&h, "Application Menu"), "{name}: no application button");
        assert!(!has(&h, "Workspace"), "{name}: no workspace list");
        assert!(!has(&h, "Type a keyword or phrase"), "{name}: no search box");
        assert!(workspaces::shows_menu_bar(h.state()), "{name}: the menu bar shows");
        assert!(has_button(&h, "File"), "{name}: File in the menu bar");
        assert_eq!(h.query_by_role_and_label(Role::Tab, "Home").is_some(), mode != Mode::Classic, "{name}: the ribbon stays");
        // The ribbon's View ▸ Interface button and the Window menu bring it back.
        let r = h.state_mut().run("ui.toggle.appbar", json!({})).unwrap();
        assert_eq!((r["on"].as_bool(), r["shown"].as_bool()), (Some(true), Some(true)));
        h.run_steps(4);
        assert!(has(&h, "Application Menu"), "{name}: the bar is back");
        assert!(!workspaces::shows_menu_bar(h.state()) || mode == Mode::Classic, "{name}: the menu bar as the user had it");
    }
}

#[test]
fn the_file_menu_holds_the_application_menus_items_while_the_bar_is_hidden() {
    let mut app = app();
    let shown = ids(&file_menu(&app));
    assert!(!shown.iter().any(|id| id == "ui.quit" || id == "options"), "File has no Options or Exit while the bar shows: {shown:?}");
    hide(&mut app);
    let hidden = ids(&file_menu(&app));
    for id in ["new", "open", "qsave", "saveas", "import", "export", "publish", "etransmit", "plot", "audit", "close", "ui.quit"] {
        assert!(hidden.iter().any(|i| i == id), "File has {id}: {hidden:?}");
    }
    // Exit last, as the Windows File menu has it; Options... stays at Tools ▸ Options..., once.
    assert_eq!(hidden.last().map(String::as_str), Some("ui.quit"));
    assert!(!hidden.iter().any(|i| i == "options"), "File has no Options: {hidden:?}");
    let everywhere: Vec<String> = menus::tree(&app).iter().flat_map(|(_, e)| ids(e)).collect();
    assert_eq!(everywhere.iter().filter(|i| *i == "options").count(), 1, "Options once in the menu bar");
    let tools = menus::tree(&app).into_iter().find(|(m, _)| m == "Tools").map(|(_, e)| e).unwrap();
    assert!(ids(&tools).iter().any(|i| i == "options"), "Tools has Options");
    for id in ["new", "open", "qsave", "saveas", "close", "ui.quit"] {
        assert_eq!(everywhere.iter().filter(|i| *i == id).count(), 1, "{id} once in the menu bar");
    }
    // Every item is a command that runs.
    for id in &hidden {
        assert!(id.starts_with("ui.recent.") || draftcraft_engine::find_command(id).is_some() || menus::is_ui_command(id), "{id}");
    }
}

#[test]
fn tools_workspaces_lists_the_workspaces_at_its_top() {
    let mut app = app();
    let names = workspaces::names(&app);
    let entries = workspaces_menu(&app);
    let labels: Vec<String> = entries
        .iter()
        .take(names.len())
        .map(|e| match e {
            Entry::Item { label, .. } => label.clone(),
            Entry::Sub { label, .. } => label.clone(),
        })
        .collect();
    assert_eq!(labels.first().map(String::as_str), Some("2D Drafting  ✓"), "the current one checked: {labels:?}");
    assert!(labels.iter().any(|l| l == "Classic"), "{labels:?}");
    // Then the menu's own items.
    let rest = ids(&entries);
    assert!(rest.iter().any(|id| id == "wssave") && rest.iter().any(|id| id == "workspace"), "{rest:?}");
    // Choosing one switches to it.
    let classic = names.iter().position(|n| n == "Classic").unwrap();
    menus::activate(&mut app, &format!("{}{classic}", workspaces::MENU_ITEM));
    assert_eq!(workspaces::current(&app), "Classic");
    // Command Line asks first, as from the application bar's list.
    let cl = names.iter().position(|n| n == "Command Line").unwrap();
    menus::activate(&mut app, &format!("{}{cl}", workspaces::MENU_ITEM));
    assert_eq!(workspaces::current(&app), "Classic");
    assert_eq!(app.ui.pending_workspace.as_deref(), Some("Command Line"));
    // A number past the list changes nothing.
    assert!(app.run(&format!("{}{}", workspaces::MENU_ITEM, names.len() + 5), json!({})).is_err());
    assert_eq!(workspaces::current(&app), "Classic");
}

/// `engine.execute`, MCP and scripts pass parameters: the menu item's command switches straight
/// into Command Line, with no dialog, as `workspace {name: "Command Line"}` does.
#[test]
fn a_programmatic_workspace_menu_item_switches_without_asking() {
    let mut app = app();
    let names = workspaces::names(&app);
    let cl = names.iter().position(|n| n == "Command Line").unwrap();
    app.run(&format!("{}{cl}", workspaces::MENU_ITEM), json!({})).unwrap();
    assert_eq!(workspaces::current(&app), "Command Line");
    assert_eq!(app.ui.pending_workspace, None, "no confirmation waits");
    assert!(!app.shows_modal());
    // And back out the same way.
    let classic = names.iter().position(|n| n == "Classic").unwrap();
    app.run(&format!("{}{classic}", workspaces::MENU_ITEM), json!({})).unwrap();
    assert_eq!(workspaces::current(&app), "Classic");
}

#[test]
fn tools_search_opens_the_search_box_in_a_popup_that_runs_what_is_typed() {
    let mut app = app();
    hide(&mut app);
    let mut h = harness(app);
    assert!(!has(&h, "Type a keyword or phrase"));
    menus::activate(h.state_mut(), "ui.search");
    h.run_steps(4);
    assert!(h.state().search_popup);
    save(&mut h, "search-popup.png");
    h.get_by_label("Type a keyword or phrase").type_text("circle");
    h.run_steps(1);
    h.key_press(egui::Key::Enter);
    h.run_steps(4);
    assert!(!h.state().search_popup, "Enter closes it");
    assert!(h.state().session.log.join("\n").to_ascii_uppercase().contains("CIRCLE"), "the typed command ran: {:?}", h.state().session.log);
    // Escape closes it without running anything.
    menus::activate(h.state_mut(), "ui.search");
    h.run_steps(4);
    assert!(h.state().search_popup);
    h.key_press(egui::Key::Escape);
    h.run_steps(4);
    assert!(!h.state().search_popup, "Escape closes it");
    assert!(!has(&h, "Type a keyword or phrase"));
}

#[test]
fn each_workspace_keeps_its_choice_and_older_workspaces_show_the_bar() {
    let mut app = app();
    hide(&mut app);
    app.run("wssave", json!({ "name": "Bare" })).unwrap();
    // A built-in workspace starts with the bar.
    app.run("workspace", json!({ "name": "Classic" })).unwrap();
    assert!(workspaces::shows_app_bar(&app));
    app.run("workspace", json!({ "name": "Bare" })).unwrap();
    assert!(!workspaces::shows_app_bar(&app) && workspaces::hides_app_bar(&app));
    // After a restart too.
    let mut b = CadApp::new(Session::default(), Services::default());
    b.load_prefs(&app.prefs_json());
    let saved = b.ui.workspaces.iter().find(|w| w.name == "Bare").unwrap();
    assert!(!saved.show_app_bar);
    b.run("workspace", json!({ "name": "Classic" })).unwrap();
    b.run("workspace", json!({ "name": "Bare" })).unwrap();
    assert!(!workspaces::shows_app_bar(&b));
    // A workspace saved before the bar could be hidden shows it.
    let mut old = serde_json::to_value(SavedWorkspace { name: "Old".into(), ..Default::default() }).unwrap();
    old.as_object_mut().unwrap().remove("showAppBar");
    workspaces::load_prefs(&mut b, &json!([old]));
    b.run("workspace", json!({ "name": "Old" })).unwrap();
    assert!(workspaces::shows_app_bar(&b));
    // Reset Palettes brings it back.
    hide(&mut b);
    b.run("ui.resetpalettes", json!({})).unwrap();
    assert!(workspaces::shows_app_bar(&b));
}

#[test]
fn customize_sets_the_application_bar() {
    let mut app = app();
    let r = app.run("ui.cui", json!({})).unwrap();
    assert_eq!(r["appBar"], true);
    let r = app.run("ui.cui", json!({ "appBar": false })).unwrap();
    assert_eq!(r["appBar"], false);
    assert!(workspaces::hides_app_bar(&app));
    assert!(app.run("ui.cui", json!({ "appBar": "no" })).is_err());
    assert!(app.run("ui.cui", json!({ "appBar": "no", "qat": null })).is_err());
    assert!(!app.ui.show_app_bar, "a refused change changes nothing");
    app.run("ui.cui", json!({ "appBar": true })).unwrap();
    assert!(workspaces::shows_app_bar(&app));
}

#[test]
fn command_line_is_unchanged() {
    let mut app = app();
    app.ui.in_window_menu = true;
    app.run("workspace", json!({ "name": "Command Line" })).unwrap();
    let before = ids(&file_menu(&app));
    let r = app.run("ui.toggle.appbar", json!({ "on": false })).unwrap();
    assert_eq!(r["shown"], false);
    assert!(!workspaces::hides_app_bar(&app) && !workspaces::shows_menu_bar(&app));
    assert_eq!(ids(&file_menu(&app)), before, "no Application Menu items in File");
    let mut h = harness(app);
    assert!(!has_button(&h, "File"), "no menu bar");
    assert!(!has(&h, "Workspace"), "no workspace list");
    save(&mut h, "command-line.png");
}

/// The frames of each mode with the bar hidden, in DraftCraft's own Windows title bar (the menus,
/// then the title) and in a macOS integrated title bar (the title row alone). Saved with
/// DRAFTCRAFT_APPBAR_SHOTS.
#[test]
fn each_mode_with_the_bar_hidden_draws() {
    for (name, file) in [("2D Drafting", "2d-drafting"), ("Classic", "classic"), ("3D Modeling", "3d-modeling")] {
        for (frame, suffix) in [("windows", "windows"), ("mac", "mac")] {
            let mut app = with_3d(app());
            app.own_window_frame = frame == "windows";
            app.integrated_titlebar = frame == "mac";
            app.run("workspace", json!({ "name": name })).unwrap();
            let mut h = harness(app);
            save(&mut h, &format!("{file}-shown-{suffix}.png"));
            hide(h.state_mut());
            h.run_steps(4);
            assert!(!has(&h, "Application Menu"), "{name} {frame}");
            assert!(has_button(&h, "File"), "{name} {frame}: the menus");
            save(&mut h, &format!("{file}-hidden-{suffix}.png"));
        }
    }
}
