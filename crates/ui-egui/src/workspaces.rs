//! Workspaces (WORKSPACE, WSCURRENT, WSSAVE) and interface customization (CUI).
//!
//! A workspace is a named arrangement of the interface: the palettes and where they dock, which
//! bars show (application bar, ribbon, file tabs, status bar, command line), the Quick Access Toolbar's commands,
//! which ribbon tabs show and the Classic toolbars. Four are built in, the workspace modes
//! ([`Mode`]): "2D Drafting" (the ribbon; the default), "Classic" (a menu bar and docked toolbars,
//! black by default), "3D Modeling" (with solids) and "Command Line" (the drawing, the command
//! line and the status bar only). The others are saved with the preferences and remember the mode
//! they were saved from. Every mode uses the same icons; modes differ only in their bars and in
//! their colours, which the user can change per mode ([`crate::theme::COLOR_KEYS`]).
//!
//! The JSON forms never open a dialog: `workspace {operation, name, to, make_default}`,
//! `wscurrent {name}`, `wssave {name}`, `ui.cui {qat, hiddenTabs, appBar, toolbars, splitButtons,
//! clearPicks}`. How the ribbon's split buttons behave and the tools the split buttons and the
//! toolbars' flyouts last ran are kept with the preferences, not in a workspace.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::CadApp;
use crate::theme::{ThemePref, Tokens};

/// The default workspace: the ribbon, as DraftCraft has always shown it.
pub const DRAFTING_2D: &str = "2D Drafting";
/// The menu-bar-and-toolbars workspace.
pub const CLASSIC: &str = "Classic";
/// The minimal workspace: the drawing, the command line and the status bar.
pub const COMMAND_LINE: &str = "Command Line";
/// The built-in workspace DraftCraft starts in, which can't be renamed or deleted.
pub const BUILT_IN: &str = DRAFTING_2D;

/// The workspace modes: which bars show and which default colours apply.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Drafting2D,
    Classic,
    Modeling3D,
    CommandLine,
}

impl Mode {
    pub fn name(self) -> &'static str {
        match self {
            Mode::Drafting2D => DRAFTING_2D,
            Mode::Classic => CLASSIC,
            Mode::Modeling3D => crate::ribbon::WORKSPACE_3D,
            Mode::CommandLine => COMMAND_LINE,
        }
    }

    pub fn parse(name: &str) -> Option<Mode> {
        [Mode::Drafting2D, Mode::Classic, Mode::Modeling3D, Mode::CommandLine].into_iter().find(|m| m.name().eq_ignore_ascii_case(name.trim()))
    }

    /// The modes whose colours can be customized, in menu order.
    pub fn all() -> &'static [Mode] {
        if cfg!(feature = "solids") {
            &[Mode::Drafting2D, Mode::Classic, Mode::Modeling3D, Mode::CommandLine]
        } else {
            &[Mode::Drafting2D, Mode::Classic, Mode::CommandLine]
        }
    }
}

/// The built-in workspaces, in menu order: 2D Drafting, Classic, 3D Modeling when DraftCraft is
/// built with solids (its ribbon puts the 3D tabs first, as AutoCAD's does), Command Line.
pub fn built_ins() -> &'static [&'static str] {
    if cfg!(feature = "solids") { &[DRAFTING_2D, CLASSIC, crate::ribbon::WORKSPACE_3D, COMMAND_LINE] } else { &[DRAFTING_2D, CLASSIC, COMMAND_LINE] }
}

/// The built-in workspace named `name` (any case), as it is spelled.
pub fn built_in(name: &str) -> Option<&'static str> {
    built_ins().iter().copied().find(|b| b.eq_ignore_ascii_case(name))
}

/// The mode the current workspace is in: a built-in one's own, a saved one's base.
pub fn mode(app: &CadApp) -> Mode {
    mode_of(app, &current(app))
}

fn mode_of(app: &CadApp, name: &str) -> Mode {
    if let Some(m) = built_in(name).and_then(Mode::parse) {
        return m;
    }
    find(app, name).and_then(|i| app.ui.workspaces.get(i)).and_then(|w| Mode::parse(&w.base)).unwrap_or(Mode::Drafting2D)
}

/// Whether the ribbon shows (2D Drafting and 3D Modeling).
pub fn shows_ribbon(app: &CadApp) -> bool {
    matches!(mode(app), Mode::Drafting2D | Mode::Modeling3D)
}

/// Whether the menu bar and the docked toolbars show (Classic).
pub fn shows_toolbars(app: &CadApp) -> bool {
    mode(app) == Mode::Classic
}

/// Whether the menu bar (File … Help) shows: always in Classic, never in Command Line, and in
/// 2D Drafting and 3D Modeling as the user chose (Window ▸ Menu Bar), or while the application
/// bar is hidden: its File menu then holds the Application Menu's items.
pub fn shows_menu_bar(app: &CadApp) -> bool {
    match mode(app) {
        Mode::Classic => true,
        Mode::CommandLine => false,
        Mode::Drafting2D | Mode::Modeling3D => app.ui.in_window_menu || hides_app_bar(app),
    }
}

/// Whether the application bar (application button, Quick Access Toolbar, workspace list, search
/// box and title) shows: never in Command Line, otherwise as the user chose (Window ▸ Application
/// Bar).
pub fn shows_app_bar(app: &CadApp) -> bool {
    mode(app) != Mode::CommandLine && app.ui.show_app_bar
}

/// Whether the user hid the application bar in a workspace that has one (Window ▸ Application
/// Bar). Its contents are then elsewhere: the title in the window's title bar, the Application
/// Menu's items in the menu bar's File menu, the workspace list at the top of Tools ▸ Workspaces
/// and the search box in Tools ▸ Search. Command Line, which never has one, is unchanged.
pub fn hides_app_bar(app: &CadApp) -> bool {
    mode(app) != Mode::CommandLine && !app.ui.show_app_bar
}

/// Whether the status bar shows: always in Command Line (its Workspace button is the way back),
/// otherwise as the user chose.
pub fn shows_status_bar(app: &CadApp) -> bool {
    mode(app) == Mode::CommandLine || app.ui.show_status_bar
}

/// Whether the command line shows: always in Command Line, otherwise as the user chose.
pub fn shows_command_line(app: &CadApp) -> bool {
    mode(app) == Mode::CommandLine || app.ui.show_command_line
}

/// Whether the file tabs (Start and the drawings) show: never in Command Line.
pub fn shows_file_tabs(app: &CadApp) -> bool {
    mode(app) != Mode::CommandLine && app.ui.show_file_tabs
}

/// Whether the ViewCube and the navigation bar show: never in Command Line.
pub fn shows_navigation(app: &CadApp) -> bool {
    mode(app) != Mode::CommandLine
}

/// Put on or take off the theme `mode` brings: Classic shows the black theme, and leaving it
/// gives back the theme the user had (unless they chose another one meanwhile).
fn enter_mode(app: &mut CadApp, mode: Mode) {
    if mode == Mode::CommandLine {
        // Command Line hides the menus and the workspace list: the status bar's workspace button
        // must stay as the way back, whatever a saved workspace says.
        app.ui.show_status_bar = true;
        app.ui.show_command_line = true;
    }
    if mode == Mode::Classic {
        if app.ui.theme != ThemePref::Black {
            app.ui.theme_before = Some(app.ui.theme);
            app.ui.theme = ThemePref::Black;
        }
    } else if let Some(t) = app.ui.theme_before.take()
        && app.ui.theme == ThemePref::Black
    {
        app.ui.theme = t;
    }
}

/// The default workspace (the one DraftCraft starts in).
pub fn default_name(app: &CadApp) -> String {
    let d = &app.ui.default_workspace;
    if d.is_empty() || (built_in(d).is_none() && find(app, d).is_none()) { DRAFTING_2D.to_string() } else { d.clone() }
}

/// Make `name` (a workspace) the one DraftCraft starts in.
pub fn make_default(app: &mut CadApp, name: &str) -> Result<Value, String> {
    let n = built_in(name).map(str::to_string).or_else(|| find(app, name).and_then(|i| app.ui.workspaces.get(i)).map(|w| w.name.clone()));
    app.ui.default_workspace = n.ok_or_else(|| format!("no workspace \"{name}\""))?;
    Ok(listing(app))
}

/// Start in the default workspace (from the preferences). When DraftCraft was closed in that same
/// workspace, the layout restored with the preferences (palettes, docking, bars) is kept and only
/// the mode's theme is put on; otherwise the default workspace's own layout is applied, since the
/// restored one belonged to another workspace.
pub fn start_in_default(app: &mut CadApp) {
    let d = default_name(app);
    // Same workspace (or a default that can't be made current): only its theme goes on.
    if d.eq_ignore_ascii_case(&current(app)) || set_current(app, &d).is_err() {
        enter_mode(app, mode(app));
    }
}

/// Put the current workspace mode's own palette layout and bars back (Reset Palettes): the
/// docking and which bars show, as the mode starts; the theme the mode brings stays as it is.
pub fn reset_layout(app: &mut CadApp) {
    let m = mode(app);
    let d = SavedWorkspace::built_in_default(m);
    app.ui.docking = d.docking;
    app.ui.show_toolsets = d.show_toolsets;
    app.ui.show_palettes = d.show_palettes;
    app.ui.show_command_line = d.show_command_line;
    app.ui.show_status_bar = d.show_status_bar;
    app.ui.show_file_tabs = d.show_file_tabs;
    app.ui.show_app_bar = d.show_app_bar;
    enter_mode(app, m);
}

/// The saved workspaces as the preferences keep them.
pub fn prefs(app: &CadApp) -> Value {
    json!(app.ui.workspaces.iter().take(MAX_WORKSPACES).collect::<Vec<_>>())
}

/// Restore the saved workspaces from the preferences, leniently: a workspace that doesn't read,
/// or has no name is dropped alone (one named as a built-in one is that one's layout), and its toolbars and Quick Access Toolbar are
/// checked as `ui.cui` checks them (what doesn't pass goes back to the standard ones).
pub fn load_prefs(app: &mut CadApp, v: &Value) {
    let Some(a) = v.as_array() else { return };
    let mut out: Vec<SavedWorkspace> = Vec::new();
    for item in a.iter().take(MAX_WORKSPACES) {
        let Ok(mut w) = serde_json::from_value::<SavedWorkspace>(item.clone()) else { continue };
        w.name = clip(&w.name);
        // Older saved workspaces (no base) are 2D Drafting.
        if Mode::parse(&w.base).is_none() {
            w.base = DRAFTING_2D.into();
        }
        if w.name.is_empty() || out.iter().any(|o| o.name.eq_ignore_ascii_case(&w.name)) {
            continue;
        }
        if crate::docking::validate(&w.docking).is_err() {
            w.docking = SavedWorkspace::built_in_default(Mode::parse(&w.base).unwrap_or(Mode::Drafting2D)).docking;
        }
        if let Some(t) = w.toolbars.take() {
            w.toolbars = crate::toolbars::parse(app, &json!(t)).ok().flatten();
        }
        if let Some(q) = w.qat.take() {
            w.qat = Some(
                q.into_iter().take(MAX_QAT).filter(|id| draftcraft_engine::find_command(id).is_some() || crate::menus::is_ui_command(id)).collect(),
            );
        }
        let tabs = crate::ribbon::tab_names();
        w.hidden_tabs.retain(|h| tabs.iter().any(|t| t == h));
        w.hidden_tabs.truncate(tabs.len().saturating_sub(1));
        out.push(w);
    }
    app.ui.workspaces = out;
}

/// Most saved workspaces, and most Quick Access Toolbar commands.
const MAX_WORKSPACES: usize = 50;
pub(crate) const MAX_QAT: usize = 40;
/// Longest workspace name kept.
const MAX_NAME: usize = 100;

/// A saved workspace.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SavedWorkspace {
    pub name: String,
    /// The mode it was saved from ([`Mode`]); older saved workspaces have none and are 2D Drafting.
    pub base: String,
    pub docking: crate::docking::Workspace,
    pub show_toolbar: bool,
    pub ribbon_minimized: bool,
    pub show_file_tabs: bool,
    pub show_status_bar: bool,
    pub show_command_line: bool,
    pub show_toolsets: bool,
    pub show_palettes: bool,
    /// The application bar shows (Window ▸ Application Bar); a workspace saved before it could
    /// be hidden shows it.
    pub show_app_bar: bool,
    /// The Quick Access Toolbar's commands; `None`: the standard ones.
    pub qat: Option<Vec<String>>,
    pub hidden_tabs: Vec<String>,
    /// The Classic toolbars; `None`: the standard ones.
    pub toolbars: Option<Vec<crate::toolbars::Toolbar>>,
}

impl Default for SavedWorkspace {
    fn default() -> Self {
        let ui = crate::UiState::default();
        SavedWorkspace::capture(BUILT_IN, Mode::Drafting2D, &ui)
    }
}

impl SavedWorkspace {
    /// The layout a built-in mode starts with: 2D Drafting and 3D Modeling DraftCraft's default one;
    /// Classic the Properties palette docked right (the Draw toolbar takes Tool Sets' place);
    /// Command Line the drawing alone, with the command line and the status bar (its file tabs
    /// flag stays on but the mode never shows them).
    pub fn built_in_default(mode: Mode) -> Self {
        let ui = crate::UiState::default();
        let mut w = SavedWorkspace::capture(mode.name(), mode, &ui);
        match mode {
            Mode::Drafting2D | Mode::Modeling3D => {}
            Mode::Classic => {
                w.docking = crate::docking::drafting_workspace();
                w.show_toolsets = false;
                w.show_palettes = true;
            }
            Mode::CommandLine => {
                w.docking = crate::docking::drawing_only_workspace();
                w.show_toolsets = false;
                w.show_palettes = false;
                w.show_command_line = true;
                w.show_status_bar = true;
                w.show_file_tabs = true;
            }
        }
        w
    }

    fn capture(name: &str, base: Mode, ui: &crate::UiState) -> Self {
        SavedWorkspace {
            name: name.to_string(),
            base: base.name().to_string(),
            docking: ui.docking.clone(),
            show_toolbar: ui.show_toolbar,
            ribbon_minimized: ui.ribbon_minimized,
            show_file_tabs: ui.show_file_tabs,
            show_status_bar: ui.show_status_bar,
            show_command_line: ui.show_command_line,
            show_toolsets: ui.show_toolsets,
            show_palettes: ui.show_palettes,
            show_app_bar: ui.show_app_bar,
            qat: ui.qat.clone(),
            hidden_tabs: ui.hidden_tabs.clone(),
            toolbars: ui.toolbars.clone(),
        }
    }

    fn apply(&self, ui: &mut crate::UiState) {
        // A saved layout that no longer validates gives way to the default one.
        ui.docking = if crate::docking::validate(&self.docking).is_ok() { self.docking.clone() } else { crate::docking::default_workspace() };
        ui.show_toolbar = self.show_toolbar;
        ui.ribbon_minimized = self.ribbon_minimized;
        ui.show_file_tabs = self.show_file_tabs;
        ui.show_status_bar = self.show_status_bar;
        ui.show_command_line = self.show_command_line;
        ui.show_toolsets = self.show_toolsets;
        ui.show_palettes = self.show_palettes;
        ui.show_app_bar = self.show_app_bar;
        ui.qat = self.qat.clone();
        ui.hidden_tabs = self.hidden_tabs.clone();
        ui.toolbars = self.toolbars.clone();
    }
}

fn clip(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).take(MAX_NAME).collect::<String>().trim().to_string()
}

/// The workspaces' names, the built-in ones first. A saved workspace named as a built-in one (a
/// "3D Modeling" saved by a DraftCraft built without solids) is that built-in one's layout, listed
/// once.
pub fn names(app: &CadApp) -> Vec<String> {
    built_ins()
        .iter()
        .map(|b| b.to_string())
        .chain(app.ui.workspaces.iter().filter(|w| built_in(&w.name).is_none()).map(|w| w.name.clone()))
        .collect()
}

/// The 3D Modeling workspace when this build has no 3D solids (the browser build) and no saved
/// workspace of that name: the workspace menus show it greyed out, saying why.
pub fn unavailable(app: &CadApp) -> Option<&'static str> {
    (!cfg!(feature = "solids") && find(app, crate::ribbon::WORKSPACE_3D).is_none()).then_some(crate::ribbon::WORKSPACE_3D)
}

/// Show [`unavailable`]'s workspace, if any, greyed out in a workspace menu.
pub fn show_unavailable(app: &CadApp, ui: &mut egui::Ui) {
    if let Some(n) = unavailable(app) {
        ui.add_enabled(false, egui::Button::selectable(false, crate::i18n::t(n)))
            .on_disabled_hover_text(crate::tl!("3D solids are not available in this build."));
    }
}

/// The current workspace's name.
pub fn current(app: &CadApp) -> String {
    if app.ui.current_workspace.is_empty() { BUILT_IN.to_string() } else { app.ui.current_workspace.clone() }
}

/// The name a workspace list shows for `name`: a built-in one's translated, a saved one's own.
pub fn label(name: &str) -> String {
    match built_in(name) {
        Some(b) => crate::i18n::t(b).to_string(),
        None => name.to_string(),
    }
}

fn find(app: &CadApp, name: &str) -> Option<usize> {
    app.ui.workspaces.iter().position(|w| w.name.eq_ignore_ascii_case(name))
}

fn listing(app: &CadApp) -> Value {
    let names = names(app);
    json!({
        "workspaces": names,
        "available": names,
        "current": current(app),
        "default": default_name(app),
        "mode": mode(app).name(),
    })
}

/// Make `name` current: lay the interface out as it was saved, in its mode.
pub fn set_current(app: &mut CadApp, name: &str) -> Result<Value, String> {
    if let Some(b) = built_in(name) {
        // A saved workspace of that name is its layout; otherwise the default one.
        let saved = find(app, b).and_then(|i| app.ui.workspaces.get(i).cloned());
        let m = Mode::parse(b).unwrap_or(Mode::Drafting2D);
        saved.unwrap_or_else(|| SavedWorkspace::built_in_default(m)).apply(&mut app.ui);
        app.ui.current_workspace = b.into();
    } else {
        let i = find(app, name).ok_or_else(|| format!("no workspace \"{name}\""))?;
        let w = app.ui.workspaces.get(i).cloned().ok_or("no such workspace")?;
        w.apply(&mut app.ui);
        app.ui.current_workspace = w.name;
    }
    enter_mode(app, mode(app));
    app.set_info(format!("{} {}", crate::i18n::t("Workspace:"), label(&current(app))));
    if mode(app) == Mode::CommandLine {
        // However it was reached, the history says how to get back.
        app.session.echo(way_back());
    }
    Ok(listing(app))
}

/// How to leave Command Line mode, in the user's language (the confirmation's text, and the line
/// the command history shows on entering it).
pub fn way_back() -> String {
    if cfg!(feature = "solids") {
        crate::tl!("Command Line shows only the drawing, the command line and the status bar. To bring the toolbars back, type WORKSPACE at the command line, press Enter, and enter 2D Drafting, Classic or 3D Modeling. You can also click Workspace in the status bar.").to_string()
    } else {
        crate::tl!("Command Line shows only the drawing, the command line and the status bar. To bring the toolbars back, type WORKSPACE at the command line, press Enter, and enter 2D Drafting or Classic. You can also click Workspace in the status bar.").to_string()
    }
}

/// The user chose workspace `name` in the interface (a list, a menu or the status bar): switch to
/// it, but ask first when it would leave the toolbars behind for Command Line. Typed commands, the
/// JSON forms and the start-up restore call [`set_current`] and never ask.
pub fn request_switch(app: &mut CadApp, name: &str) {
    let target = built_in(name).map(str::to_string).or_else(|| find(app, name).and_then(|i| app.ui.workspaces.get(i)).map(|w| w.name.clone()));
    if let Some(t) = target
        && mode_of(app, &t) == Mode::CommandLine
        && mode(app) != Mode::CommandLine
    {
        app.ui.pending_workspace = Some(t);
        return;
    }
    if let Err(e) = set_current(app, name) {
        app.set_status(e);
    }
}

/// The confirmation a [`request_switch`] into Command Line waits for: Switch (or Enter) goes,
/// Cancel (or Escape) leaves everything as it was.
pub fn confirm_prompt(app: &mut CadApp, ctx: &egui::Context) {
    let Some(name) = app.ui.pending_workspace.clone() else { return };
    let t = Tokens::get();
    let mut go: Option<bool> = None;
    let frame = egui::Frame::popup(&ctx.global_style()).inner_margin(egui::Margin::ZERO).corner_radius(12);
    crate::modal::instant(ctx, egui::Id::unique("cc_workspace_confirm")).frame(frame).show(ctx, |ui| {
        ui.set_width(420.0);
        ui.spacing_mut().item_spacing = egui::vec2(8.0, 6.0);
        egui::Frame::new().inner_margin(egui::Margin { left: 20, right: 20, top: 20, bottom: 16 }).show(ui, |ui| {
            crate::rtl::body(ui, |ui| {
                ui.add(egui::Label::new(egui::RichText::new(crate::tl!("Switch to Command Line?")).size(15.0).strong().color(t.text)).wrap());
                ui.add(egui::Label::new(egui::RichText::new(way_back()).color(t.text_dim)).wrap());
            });
        });
        let footer = egui::Frame::new()
            .fill(t.chrome_dark)
            .corner_radius(egui::CornerRadius { nw: 0, ne: 0, sw: 12, se: 12 })
            .inner_margin(egui::Margin::symmetric(16, 12));
        footer.show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let ok = egui::Button::new(egui::RichText::new(crate::tl!("Switch")).strong().color(egui::Color32::WHITE))
                    .fill(t.accent)
                    .corner_radius(6)
                    .min_size(egui::vec2(96.0, 28.0));
                if ui.add(ok).clicked() {
                    go = Some(true);
                }
                if ui.add(egui::Button::new(crate::tl!("Cancel")).corner_radius(6).min_size(egui::vec2(96.0, 28.0))).clicked() {
                    go = Some(false);
                }
                if ui.input(|i| i.key_pressed(egui::Key::Enter)) && !ui.ctx().egui_wants_keyboard_input() {
                    go = Some(true);
                }
            });
        });
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            go = Some(false);
        }
    });
    if let Some(yes) = go {
        app.ui.pending_workspace = None;
        if yes && let Err(e) = set_current(app, &name) {
            app.set_status(e);
        }
        ctx.request_repaint();
    }
}

/// The workspace a typed name means: in full or as a unique prefix, in any case, in English or as
/// the interface shows it.
pub fn resolve(app: &CadApp, text: &str) -> Result<String, String> {
    let q = text.trim();
    let all = names(app);
    let same = |n: &str| n.eq_ignore_ascii_case(q) || label(n).to_lowercase() == q.to_lowercase();
    if let Some(n) = all.iter().find(|n| same(n)) {
        return Ok(n.clone());
    }
    if q.is_empty() {
        return Err("no workspace named".into());
    }
    let lq = q.to_lowercase();
    let hits: Vec<&String> = all.iter().filter(|n| n.to_lowercase().starts_with(&lq) || label(n).to_lowercase().starts_with(&lq)).collect();
    match hits.as_slice() {
        [one] => Ok((*one).clone()),
        [] if !cfg!(feature = "solids") && crate::ribbon::WORKSPACE_3D.to_lowercase().starts_with(&lq) => {
            Err(format!("\"{}\": 3D solids are not available in this build", crate::ribbon::WORKSPACE_3D))
        }
        [] => Err(format!("no workspace \"{q}\"")),
        many => Err(format!(
            "\"{q}\" matches more than one workspace ({}): type more of the name",
            many.iter().map(|n| n.as_str()).collect::<Vec<_>>().join(", ")
        )),
    }
}

/// WORKSPACE or WSCURRENT typed at the command line: with a name after it, switch to it; without,
/// list the workspaces and ask for the name (the next line typed answers). Typing never asks for
/// confirmation.
pub fn typed(app: &mut CadApp, command: &str, rest: &str) -> Result<(), String> {
    app.session.echo(format!("Command: {}", command.to_ascii_uppercase()));
    if rest.trim().is_empty() {
        app.ui.workspace_prompt = true;
        let list = names(app).join(", ");
        app.session.echo(format!("{} [{list}] <{}>:", crate::tl!("Enter workspace name"), current(app)));
        return Ok(());
    }
    answer(app, rest)
}

/// The line typed after [`typed`]'s prompt: a workspace name switches to it, an empty line keeps
/// the current one, an unknown name is refused and leaves the mode as it is.
pub fn answer(app: &mut CadApp, text: &str) -> Result<(), String> {
    app.ui.workspace_prompt = false;
    if text.trim().is_empty() {
        return Ok(());
    }
    match resolve(app, text).and_then(|n| set_current(app, &n)) {
        Ok(_) => Ok(()),
        Err(e) => {
            app.session.echo(e.clone());
            Err(e)
        }
    }
}

/// The workspace switching menu under `resp`, the same from the Quick Access Toolbar's list and
/// from the status bar's Workspace Switching button: the workspaces (choosing one makes it
/// current), then Save Current As, Make This My Default, Workspace Settings, Customize and Reset
/// Palettes. Returns the command a menu entry asks for, to run once the frame's drawing is done.
pub fn switch_menu(app: &mut CadApp, resp: &egui::Response) -> Option<&'static str> {
    let current = current(app);
    let names = names(app);
    let mut switch_to: Option<String> = None;
    let mut default_to = false;
    let mut command = None;
    egui::Popup::menu(resp).show(|ui| {
        ui.label(egui::RichText::new(crate::tl!("Workspace")).strong());
        for n in &names {
            if ui.selectable_label(*n == current, label(n)).clicked() && *n != current {
                switch_to = Some(n.clone());
                ui.close();
            }
            if n == CLASSIC {
                // 3D Modeling's place, greyed out when this build has no solids.
                show_unavailable(app, ui);
            }
        }
        ui.separator();
        if ui.button(crate::tl!("Save Current As...")).clicked() {
            command = Some("wssave");
            ui.close();
        }
        let is_default = default_name(app).eq_ignore_ascii_case(&current);
        if ui.add_enabled(!is_default, egui::Button::new(crate::tl!("Make This My Default"))).clicked() {
            default_to = true;
            ui.close();
        }
        for (label, cmd) in [("Workspace Settings...", "wssettings"), ("Customize...", "cui"), ("Reset Palettes", "ui.dock.reset")] {
            if ui.button(crate::i18n::t(label)).clicked() {
                command = Some(cmd);
                ui.close();
            }
        }
    });
    if let Some(n) = switch_to {
        request_switch(app, &n);
    }
    if default_to && let Err(e) = make_default(app, &current) {
        app.set_status(e);
    }
    command
}

/// The command id of Tools ▸ Workspaces' item for a workspace: this, then its place in [`names`].
pub const MENU_ITEM: &str = "ui.workspace.";

/// The workspace list at the top of Tools ▸ Workspaces, as AutoCAD has it: every workspace (the
/// current one checked, 3D Modeling greyed out where this build has no solids). Choosing one
/// switches to it as the application bar's list does (Command Line asks first).
pub fn menu_entries(app: &CadApp) -> Vec<crate::menus::Entry> {
    let current = current(app);
    let mut out = Vec::new();
    for (i, n) in names(app).iter().enumerate() {
        // The menus translate a built-in workspace's English name; a checked one is shown as it is.
        let label = if *n == current { format!("{}  ✓", self::label(n)) } else { n.clone() };
        out.push(crate::menus::Entry::Item { label, id: format!("{MENU_ITEM}{i}"), shortcut: None, enabled: true });
        if n == CLASSIC
            && let Some(u) = unavailable(app)
        {
            out.push(crate::menus::Entry::Item { label: u.to_string(), id: "ui.noop".into(), shortcut: None, enabled: false });
        }
    }
    out
}

/// Tools ▸ Workspaces' item `id` ([`MENU_ITEM`] and a number): switch to that workspace. Chosen
/// from the menu (no parameters) it asks first before Command Line, as the lists do; a
/// programmatic call (`engine.execute`, MCP or a script, which always pass parameters) switches
/// without a dialog. `None` when `id` isn't one.
fn menu_item(app: &mut CadApp, id: &str, params: &Value) -> Option<Result<Value, String>> {
    let i = id.strip_prefix(MENU_ITEM)?.parse::<usize>().ok()?;
    let Some(name) = names(app).into_iter().nth(i) else { return Some(Err(format!("no workspace {i}"))) };
    if !params.is_null() {
        return Some(set_current(app, &name));
    }
    request_switch(app, &name);
    Some(Ok(listing(app)))
}

/// Save the interface as it is now as workspace `name` (replacing one of that name) and make it
/// current.
pub fn save_as(app: &mut CadApp, name: &str) -> Result<Value, String> {
    let name = clip(name);
    if name.is_empty() {
        return Err("a workspace needs a name".into());
    }
    if let Some(b) = built_in(&name) {
        return Err(format!("\"{b}\" is a built-in workspace: save under another name"));
    }
    let w = SavedWorkspace::capture(&name, mode(app), &app.ui);
    match find(app, &name) {
        Some(i) => {
            if let Some(slot) = app.ui.workspaces.get_mut(i) {
                *slot = w;
            }
        }
        None if app.ui.workspaces.len() >= MAX_WORKSPACES => return Err(format!("at most {MAX_WORKSPACES} workspaces")),
        None => app.ui.workspaces.push(w),
    }
    app.ui.current_workspace = name;
    Ok(listing(app))
}

/// `workspace {operation: list|setCurrent|saveAs|rename|delete, name, to, make_default}` and its
/// relatives. `workspace {name}` (no operation) makes `name` current; `make_default: true` also
/// makes it (or, without a name, the current one) the one DraftCraft starts in; no parameters
/// list `{current, default, available}`.
pub fn command(app: &mut CadApp, id: &str, p: &Value) -> Result<Value, String> {
    if id == "workspace" && p.get("operation").is_none() {
        if let Some(v) = p.get("name").filter(|v| !v.is_string()) {
            return Err(format!("`name` must be a workspace name, not {v}"));
        }
        let make = match p.get("make_default").or_else(|| p.get("makeDefault")) {
            None => false,
            Some(v) => v.as_bool().ok_or("`make_default` must be true or false")?,
        };
        let name = p.get("name").and_then(Value::as_str).map(clip).filter(|n| !n.is_empty());
        let mut r = match &name {
            Some(n) => set_current(app, n)?,
            None => listing(app),
        };
        if make {
            r = make_default(app, &current(app))?;
        }
        return Ok(r);
    }
    let s = |k: &str| p.get(k).and_then(Value::as_str).map(clip);
    let op = match id {
        "wscurrent" => {
            if s("name").is_none() {
                return Ok(listing(app));
            }
            "setcurrent".to_string()
        }
        "wssave" => "saveas".to_string(),
        _ => s("operation").unwrap_or_else(|| "list".into()).to_ascii_lowercase(),
    };
    let name = || s("name").filter(|n| !n.is_empty()).ok_or_else(|| "`name` is the workspace".to_string());
    match op.as_str() {
        "list" => Ok(listing(app)),
        "setcurrent" | "set" => set_current(app, &name()?),
        "saveas" | "save" => save_as(app, &name()?),
        "rename" => {
            let from = name()?;
            let to = s("to").filter(|n| !n.is_empty()).ok_or("`to` is the new name")?;
            if let Some(b) = built_in(&from).or_else(|| built_in(&to)) {
                return Err(format!("\"{b}\" is a built-in workspace"));
            }
            if find(app, &to).is_some_and(|j| Some(j) != find(app, &from)) {
                return Err(format!("a workspace is already named \"{to}\""));
            }
            let i = find(app, &from).ok_or_else(|| format!("no workspace \"{from}\""))?;
            if let Some(w) = app.ui.workspaces.get_mut(i) {
                w.name = to.clone();
            }
            if app.ui.default_workspace.eq_ignore_ascii_case(&from) {
                app.ui.default_workspace = to.clone();
            }
            if app.ui.current_workspace.eq_ignore_ascii_case(&from) {
                app.ui.current_workspace = to;
            }
            Ok(listing(app))
        }
        "delete" => {
            let n = name()?;
            // A built-in workspace stays; a saved layout of its name can go.
            if let Some(b) = built_in(&n).filter(|_| find(app, &n).is_none()) {
                return Err(format!("\"{b}\" is a built-in workspace"));
            }
            if n.eq_ignore_ascii_case(&current(app)) {
                return Err("the current workspace can't be deleted: make another current first".into());
            }
            let i = find(app, &n).ok_or_else(|| format!("no workspace \"{n}\""))?;
            app.ui.workspaces.remove(i);
            if app.ui.default_workspace.eq_ignore_ascii_case(&n) && built_in(&n).is_none() {
                app.ui.default_workspace.clear();
            }
            Ok(listing(app))
        }
        other => Err(format!("unknown operation \"{other}\" (list, setCurrent, saveAs, rename, delete)")),
    }
}

/// `ui.cui {qat?: [command ids] | null (the standard ones), hiddenTabs?: [tab names], appBar?:
/// bool, toolbars?, splitButtons?: {command: follow | split | dropDown | null} | null,
/// clearPicks?: true}` → the customization, with the split buttons' behaviours and the drop-down
/// presets.
pub fn cui_command(app: &mut CadApp, p: &Value) -> Result<Value, String> {
    // Whether the application bar shows (Window ▸ Application Bar), checked first like the others.
    let app_bar = match p.get("appBar") {
        None => None,
        Some(v) => Some(v.as_bool().ok_or("`appBar` is true or false")?),
    };
    // The Classic toolbars (`toolbars`: a list replaces them all, an object keyed by toolbar
    // name changes those, `null` brings the standard ones back), checked before anything changes.
    let toolbars = match p.get("toolbars") {
        None => None,
        Some(v) => Some(crate::toolbars::parse(app, v)?),
    };
    // How the ribbon's split buttons behave (`splitButtons`: an object keyed by the button's own
    // command, a value of follow, split, dropDown or null for its default; `null` resets them all).
    let split = match p.get("splitButtons") {
        None => None,
        Some(v) => Some(parse_split_buttons(app, v)?),
    };
    let clear_picks = match p.get("clearPicks") {
        None | Some(Value::Null) => false,
        Some(v) => v.as_bool().ok_or("`clearPicks` is true or false")?,
    };
    if let Some(q) = p.get("qat") {
        app.ui.qat = match q {
            Value::Null => None,
            Value::Array(a) => {
                let mut ids = Vec::new();
                for v in a.iter().take(MAX_QAT) {
                    let id = v.as_str().map(|x| x.trim().to_ascii_lowercase()).ok_or("`qat` lists command ids")?;
                    if draftcraft_engine::find_command(&id).is_none() && !crate::menus::is_ui_command(&id) {
                        return Err(format!("unknown command \"{id}\""));
                    }
                    ids.push(id);
                }
                Some(ids)
            }
            _ => return Err("`qat` lists command ids".into()),
        };
    }
    if let Some(h) = p.get("hiddenTabs") {
        let a = h.as_array().ok_or("`hiddenTabs` lists ribbon tab names")?;
        let tabs = crate::ribbon::tab_names();
        let mut hidden = Vec::new();
        for v in a {
            let n = v.as_str().ok_or("`hiddenTabs` lists ribbon tab names")?;
            let tab = tabs.iter().find(|t| t.eq_ignore_ascii_case(n)).ok_or_else(|| format!("no ribbon tab \"{n}\""))?;
            hidden.push(tab.to_string());
        }
        if hidden.len() >= tabs.len() {
            return Err("at least one ribbon tab must show".into());
        }
        app.ui.hidden_tabs = hidden;
    }
    if let Some(on) = app_bar {
        app.ui.show_app_bar = on;
    }
    if let Some(t) = toolbars {
        app.ui.toolbars = t;
    }
    if let Some(s) = split {
        app.ui.ribbon_split = s;
    }
    if clear_picks {
        app.ui.ribbon_picks.clear();
        app.ui.toolbar_picks.clear();
    }
    let split_buttons: serde_json::Map<String, Value> =
        crate::ribbon::split_buttons().iter().map(|b| (b.cmd.to_string(), json!(crate::ribbon::mode(b, &app.ui.ribbon_split).as_str()))).collect();
    let presets: Vec<Value> =
        crate::presets::all().map(|p| json!({ "id": p.id, "name": p.name, "tools": p.commands().collect::<Vec<_>>() })).collect();
    Ok(json!({
        "qat": crate::ribbon::qat_ids(app),
        "hiddenTabs": app.ui.hidden_tabs,
        "appBar": app.ui.show_app_bar,
        "custom": app.ui.qat.is_some(),
        "toolbars": crate::toolbars::current(app),
        "customToolbars": app.ui.toolbars.is_some(),
        "splitButtons": split_buttons,
        "customSplitButtons": app.ui.ribbon_split,
        "ribbonPicks": app.ui.ribbon_picks,
        "toolbarPicks": app.ui.toolbar_picks,
        "presets": presets,
    }))
}

/// Parse `ui.cui`'s `splitButtons` into the behaviours that will be kept: `null` (every button at
/// its default) or an object keyed by a split button's own command (any case), whose value is
/// follow, split, dropDown (AutoCAD's Split Follow, Split and Drop Down) or null (the default).
fn parse_split_buttons(app: &CadApp, v: &Value) -> Result<crate::ribbon::SplitModes, String> {
    let m = match v {
        Value::Null => return Ok(crate::ribbon::SplitModes::new()),
        Value::Object(m) => m,
        _ => return Err("`splitButtons` is an object keyed by a split button's command, or null".into()),
    };
    let mut out = app.ui.ribbon_split.clone();
    for (cmd, mode) in m {
        let short: String = cmd.chars().take(MAX_NAME).collect();
        let b = crate::ribbon::split_button(cmd).ok_or_else(|| format!("no ribbon split button \"{short}\""))?;
        match mode {
            Value::Null => {
                out.remove(b.cmd);
            }
            _ => {
                let m =
                    mode.as_str().and_then(crate::ribbon::SplitMode::parse).ok_or("a split button's behaviour is follow, split, dropDown or null")?;
                // The default isn't kept: a later change of the default reaches it.
                if m == crate::ribbon::default_mode(&b) {
                    out.remove(b.cmd);
                } else {
                    out.insert(b.cmd.to_string(), m);
                }
            }
        }
    }
    Ok(out)
}

/// Route WORKSPACE, WSCURRENT, WSSAVE, WSSETTINGS, CUI and `ui.cui`: typed or chosen without
/// parameters, they open the Customize User Interface dialog (WSSAVE asks for a name there).
pub fn route(app: &mut CadApp, id: &str, params: &Value) -> Option<Result<Value, String>> {
    if let Some(r) = menu_item(app, id, params) {
        return Some(r);
    }
    match id {
        "ui.cui" => Some(cui_command(app, params)),
        "cui" | "workspace" | "-workspace" | "wssave" | "wssettings" if params.is_null() => {
            app.ui.dialog = Some("cui".into());
            Some(Ok(Value::Null))
        }
        "wscurrent" if params.is_null() => {
            let r = listing(app);
            app.session.echo(format!("WSCURRENT = \"{}\"", current(app)));
            Some(Ok(r))
        }
        "workspace" | "-workspace" | "wscurrent" | "wssave" => Some(command(app, id.trim_start_matches('-'), params)),
        _ => None,
    }
}

/// The dialog's state while it is open.
#[derive(Clone, Default)]
struct Cui {
    selected: Option<String>,
    new_name: String,
    add_command: String,
    toolbar_commands: String,
    error: Option<String>,
}

/// The Customize User Interface dialog: workspaces, the Quick Access Toolbar and the ribbon tabs.
pub fn dialog(app: &mut CadApp, ctx: &egui::Context, open: &mut bool) {
    let key = egui::Id::unique("cui-state");
    let mut st: Cui = ctx.data_mut(|d| d.get_temp(key)).unwrap_or_default();
    let t = Tokens::get();
    let mut todo: Vec<(&str, Value)> = Vec::new();
    egui::Window::new(crate::tl!("Customize User Interface")).open(open).collapsible(false).resizable(true).default_width(560.0).show(ctx, |ui| {
        crate::rtl::body(ui, |ui| {
            ui.columns(3, |cols| {
                // Workspaces.
                cols[0].strong(crate::tl!("Workspaces"));
                let cur = current(app);
                for n in names(app) {
                    let label = if n == cur { format!("{n}  ✓") } else { n.clone() };
                    if cols[0].selectable_label(st.selected.as_deref() == Some(&n), label).clicked() {
                        st.selected = Some(n.clone());
                    }
                }
                cols[0].add_space(4.0);
                let sel = st.selected.clone();
                cols[0].horizontal_wrapped(|ui| {
                    if ui.add_enabled(sel.is_some(), egui::Button::new(crate::tl!("Set Current"))).clicked()
                        && let Some(n) = &sel
                    {
                        todo.push(("workspace", json!({ "operation": "setCurrent", "name": n })));
                    }
                    if ui.add_enabled(sel.is_some(), egui::Button::new(crate::tl!("Make This My Default"))).clicked()
                        && let Some(n) = &sel
                    {
                        todo.push(("workspace", json!({ "name": n, "make_default": true })));
                    }
                    let deletable = sel.as_deref().is_some_and(|n| (built_in(n).is_none() || find(app, n).is_some()) && n != cur);
                    if ui.add_enabled(deletable, egui::Button::new(crate::tl!("Delete"))).clicked()
                        && let Some(n) = &sel
                    {
                        todo.push(("workspace", json!({ "operation": "delete", "name": n })));
                        st.selected = None;
                    }
                });
                cols[0].add(egui::TextEdit::singleline(&mut st.new_name).hint_text(crate::tl!("Workspace name")));
                cols[0].horizontal_wrapped(|ui| {
                    let named = !st.new_name.trim().is_empty();
                    if ui.add_enabled(named, egui::Button::new(crate::tl!("Save Current As"))).clicked() {
                        todo.push(("workspace", json!({ "operation": "saveAs", "name": st.new_name.trim() })));
                    }
                    let renamable = named && sel.as_deref().is_some_and(|n| built_in(n).is_none());
                    if ui.add_enabled(renamable, egui::Button::new(crate::tl!("Rename"))).clicked()
                        && let Some(n) = &sel
                    {
                        todo.push(("workspace", json!({ "operation": "rename", "name": n, "to": st.new_name.trim() })));
                        st.selected = Some(st.new_name.trim().to_string());
                    }
                });
                // The application bar, kept with the workspace like the other bars (Command Line
                // never has one).
                cols[0].add_space(6.0);
                let mut bar = app.ui.show_app_bar;
                let has_bar = mode(app) != Mode::CommandLine;
                if cols[0].add_enabled(has_bar, egui::Checkbox::new(&mut bar, crate::tl!("Application Bar"))).changed() {
                    todo.push(("ui.cui", json!({ "appBar": bar })));
                }

                // Quick Access Toolbar.
                cols[1].strong(crate::tl!("Quick Access Toolbar"));
                let qat = crate::ribbon::qat_ids(app);
                let mut changed: Option<Vec<String>> = None;
                for (i, id) in qat.iter().enumerate() {
                    cols[1].horizontal(|ui| {
                        let label = draftcraft_engine::find_command(id).map(|c| crate::i18n::t(c.label).to_string()).unwrap_or_else(|| id.clone());
                        ui.label(label);
                        if ui.small_button("▲").on_hover_text(crate::tl!("Move Up")).clicked() && i > 0 {
                            let mut q = qat.clone();
                            q.swap(i, i - 1);
                            changed = Some(q);
                        }
                        if ui.small_button("×").on_hover_text(crate::tl!("Remove")).clicked() {
                            let mut q = qat.clone();
                            q.remove(i);
                            changed = Some(q);
                        }
                    });
                }
                cols[1].horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut st.add_command).hint_text(crate::tl!("Command")).desired_width(90.0));
                    if ui.button(crate::tl!("Add")).clicked() && !st.add_command.trim().is_empty() {
                        let mut q = qat.clone();
                        q.push(st.add_command.trim().to_ascii_lowercase());
                        changed = Some(q);
                    }
                });
                if cols[1].button(crate::tl!("Reset to Standard")).clicked() {
                    todo.push(("ui.cui", json!({ "qat": null })));
                }
                if let Some(q) = changed {
                    todo.push(("ui.cui", json!({ "qat": q })));
                }

                // Ribbon tabs.
                cols[2].strong(crate::tl!("Ribbon Tabs"));
                let hidden = app.ui.hidden_tabs.clone();
                for tab in crate::ribbon::tab_names() {
                    let mut shown = !hidden.iter().any(|h| h == tab);
                    if cols[2].checkbox(&mut shown, crate::i18n::t(tab)).changed() {
                        let mut h: Vec<String> = hidden.iter().filter(|x| *x != tab).cloned().collect();
                        if !shown {
                            h.push(tab.to_string());
                        }
                        todo.push(("ui.cui", json!({ "hiddenTabs": h })));
                    }
                }
                cols[2].add_space(6.0);
                if cols[2].button(crate::tl!("Edit Aliases...")).clicked() {
                    todo.push(("aliasedit", Value::Null));
                }
            });
            ui.separator();
            crate::toolbars::cui_section(app, ui, &mut st.toolbar_commands, &mut todo);
            ui.separator();
            crate::ribbon::cui_split_section(app, ui, &mut todo);
            if let Some(e) = &st.error {
                ui.colored_label(t.warn, e);
            }
            ui.label(egui::RichText::new(crate::tl!("Changes apply at once; Save Current As keeps them in a workspace.")).color(t.text_dim));
        })
    });
    for (cmd, p) in todo {
        let r = if p.is_null() {
            app.start(cmd);
            Ok(Value::Null)
        } else {
            app.run(cmd, p)
        };
        st.error = r.err();
        if cmd == "workspace" && st.error.is_none() {
            st.new_name.clear();
        }
        if cmd == "ui.cui" && st.error.is_none() {
            st.add_command.clear();
        }
    }
    if *open {
        ctx.data_mut(|d| d.insert_temp(key, st));
    } else {
        ctx.data_mut(|d| d.remove::<Cui>(key));
    }
}
