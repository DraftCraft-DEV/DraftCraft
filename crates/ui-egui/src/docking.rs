//! Application panel identities and persistence around the shared docking renderer.
//! Document contents remain owned by their existing view implementations.

use craft_ui::docking::{
    Action, Column, DockArea, DockCommand, DockContent, DockHeights, DockOperation, DockStyle, FloatSpace, Group, Layout, Location, Node,
    PanelLimits, Permissions, Placement, Side, Sides, Target, UiDock, Zone,
};
use craft_ui::layout::{SplitAxis, SplitSize};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Panel {
    Canvas,
    ToolSets,
    QuickCalc,
    Layers,
    Properties,
    /// Blocks palette
    #[serde(alias = "blocksPalette")]
    Blocks,
    #[serde(rename = "externalReferences")]
    ExternalRefs,
    DesignCenter,
    ToolPalettes,
    SheetSet,
    Help,
}

impl Panel {
    pub const ALL: &[Self] = &[Self::Canvas, Self::ToolSets, Self::Layers, Self::Properties, Self::ExternalRefs];
    pub fn id(self) -> &'static str {
        match self {
            Self::Canvas => "canvas",
            Self::ToolSets => "toolSets",
            Self::QuickCalc => "quickCalc",
            Self::Layers => "layers",
            Self::Properties => "properties",
            Self::Blocks => "blocks",
            Self::ExternalRefs => "externalReferences",
            Self::DesignCenter => "designCenter",
            Self::ToolPalettes => "toolPalettes",
            Self::SheetSet => "sheetSet",
            Self::Help => "help",
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Canvas => "Drawing",
            Self::ToolSets => "Tool Sets",
            Self::QuickCalc => "QuickCalc",
            Self::Layers => "Layers",
            Self::Properties => "Properties",
            Self::Blocks => "Blocks",
            Self::ExternalRefs => "External References",
            Self::DesignCenter => "DesignCenter",
            Self::ToolPalettes => "Tool Palettes",
            Self::SheetSet => "Sheet Set Manager",
            Self::Help => "Help",
        }
    }
    /// The icon a palette shows in a column collapsed to icons.
    pub fn icon(self) -> Option<crate::icons::Icon> {
        use crate::icons::Icon;
        match self {
            Self::Canvas => None,
            Self::ToolSets => Some(Icon::Switcher),
            Self::QuickCalc => Some(Icon::Table),
            Self::Layers => Some(Icon::Layers),
            Self::Properties => Some(Icon::Properties),
            Self::Blocks => Some(Icon::Blocks),
            Self::ExternalRefs => Some(Icon::Attach),
            Self::DesignCenter => Some(Icon::DesignCenter),
            Self::ToolPalettes => Some(Icon::ToolPalette),
            Self::SheetSet => Some(Icon::SheetSet),
            Self::Help => Some(Icon::Help),
        }
    }
    /// Palettes outside the default arrangement, opened on request (QUICKCALC).
    pub const ON_DEMAND: &[Self] = &[Self::QuickCalc, Self::Blocks, Self::DesignCenter, Self::ToolPalettes, Self::SheetSet, Self::Help];
}

/// The drawing view never moves, floats, closes or takes tabs; palettes dock beside it.
pub fn permissions(panel: &Panel) -> Permissions {
    if *panel == Panel::Canvas { Permissions { accepts_splits: true, ..Permissions::PROTECTED } } else { Permissions::default() }
}

/// Palettes opened on demand (BLOCKSPALETTE, QUICKCALC, ADCENTER, TOOLPALETTES, SHEETSET): they
/// are not part of the default workspace, and each has a visible close control and a *CLOSE command.
fn on_demand_closable(panel: &Panel) -> bool {
    matches!(panel, Panel::Blocks | Panel::QuickCalc | Panel::DesignCenter | Panel::ToolPalettes | Panel::SheetSet)
}

fn close_button_label(panel: &Panel) -> &'static str {
    match panel {
        Panel::Blocks => "Close Blocks Palette",
        Panel::QuickCalc => "Close QuickCalc",
        Panel::DesignCenter => "Close DesignCenter",
        Panel::ToolPalettes => "Close Tool Palettes",
        Panel::SheetSet => "Close Sheet Set Manager",
        _ => "Close",
    }
}

fn tabs(panel: Panel) -> Node<Panel> {
    Node::Tabs { panels: vec![panel], active: 0 }
}

fn split(axis: SplitAxis, size: SplitSize, first: Node<Panel>, second: Node<Panel>) -> Node<Panel> {
    Node::Split { axis, size, first: Box::new(first), second: Box::new(second) }
}

/// The saved panel arrangement: craft-ui's workspace over DraftCraft's panels.
pub type Workspace = craft_ui::docking::Workspace<Panel>;

/// The panel layout's shape version, saved beside it. Layouts saved without it, or with an
/// older one, are the split frames from before the dock columns and give way to the default.
pub const LAYOUT_VERSION: u32 = 2;

/// Width of the left dock's Tool Sets column.
pub const TOOL_SETS_WIDTH: f32 = 220.0;
/// Width of the right dock's palettes column.
pub const PALETTES_WIDTH: f32 = 300.0;
/// Layers' body height above Properties in a dock column.
const LAYERS_HEIGHT: f32 = 280.0;

fn dock(side: Side, width: f32, groups: &[Panel]) -> Node<Panel> {
    let groups = groups.iter().map(|panel| Group::new(vec![*panel], 0)).collect();
    Node::Dock { side, columns: vec![Column::new(groups, width)] }
}

/// Tool Sets in the left dock, the drawing, and Layers above Properties in the right dock.
pub fn default_workspace() -> Workspace {
    Workspace::new(Layout {
        root: Some(split(
            SplitAxis::Horizontal,
            SplitSize::FixedFirst(TOOL_SETS_WIDTH),
            dock(Side::Start, TOOL_SETS_WIDTH, &[Panel::ToolSets]),
            split(
                SplitAxis::Horizontal,
                SplitSize::FixedSecond(PALETTES_WIDTH),
                tabs(Panel::Canvas),
                dock(Side::End, PALETTES_WIDTH, &[Panel::Layers, Panel::Properties]),
            ),
        )),
        floating: Vec::new(),
    })
}

/// The Classic workspace's layout: the drawing, and Properties alone in the right dock (its
/// Draw and Object Snap toolbars stand where Tool Sets would).
pub fn drafting_workspace() -> Workspace {
    Workspace::new(Layout {
        root: Some(split(
            SplitAxis::Horizontal,
            SplitSize::FixedSecond(PALETTES_WIDTH),
            tabs(Panel::Canvas),
            dock(Side::End, PALETTES_WIDTH, &[Panel::Properties]),
        )),
        floating: Vec::new(),
    })
}

/// The Command Line workspace's layout: the drawing alone.
pub fn drawing_only_workspace() -> Workspace {
    Workspace::new(Layout { root: Some(tabs(Panel::Canvas)), floating: Vec::new() })
}

/// Whether `panel` is open (docked or floating).
pub fn is_open(app: &crate::CadApp, panel: Panel) -> bool {
    app.ui.docking.layout.contains(&panel)
}

/// The dock a panel belongs in: Tool Sets on the left, the palettes on the right.
fn home_side(panel: Panel) -> (Side, f32) {
    if panel == Panel::ToolSets { (Side::Start, TOOL_SETS_WIDTH) } else { (Side::End, PALETTES_WIDTH) }
}

/// The panels of every dock group on `side`: columns from the window edge inwards, groups from
/// top to bottom.
fn dock_groups(layout: &Layout<Panel>, side: Side) -> Vec<Vec<Vec<Panel>>> {
    let mut nodes: Vec<&Node<Panel>> = layout.root.iter().collect();
    let mut seen = 0usize;
    while let Some(node) = nodes.pop() {
        seen = seen.saturating_add(1);
        if seen > 4 * craft_ui::docking::MAX_PANELS {
            break;
        }
        match node {
            Node::Split { first, second, .. } => nodes.extend([&**first, &**second]),
            Node::Dock { side: s, columns } if *s == side => {
                return columns.iter().map(|column| column.groups.iter().map(|group| group.panels.clone()).collect()).collect();
            }
            _ => {}
        }
    }
    Vec::new()
}

fn docked(layout: &Layout<Panel>, panel: Panel) -> bool {
    [Side::Start, Side::End].into_iter().any(|side| dock_groups(layout, side).iter().flatten().flatten().any(|p| *p == panel))
}

/// The docked neighbour a panel with no recorded place opens beside, as a new group above
/// (`false`) or below (`true`) it: Layers above Properties, External References and QuickCalc
/// below them, Tool Sets at the top of the left dock.
fn home_anchor(layout: &Layout<Panel>, panel: Panel) -> Option<(Panel, bool)> {
    let neighbours: &[(Panel, bool)] = match panel {
        Panel::Canvas | Panel::ToolSets => &[],
        Panel::Layers => &[(Panel::Properties, false), (Panel::Blocks, false), (Panel::ExternalRefs, false)],
        Panel::Properties => &[(Panel::Layers, true), (Panel::Blocks, true), (Panel::ExternalRefs, false)],
        Panel::Blocks => &[(Panel::Properties, true), (Panel::Layers, true)],
        Panel::ExternalRefs => &[(Panel::Properties, true), (Panel::Layers, true)],
        Panel::QuickCalc | Panel::DesignCenter | Panel::ToolPalettes | Panel::SheetSet | Panel::Help => {
            &[(Panel::ExternalRefs, true), (Panel::Properties, true), (Panel::Layers, true)]
        }
    };
    if let Some(found) = neighbours.iter().copied().find(|(neighbour, _)| docked(layout, *neighbour)) {
        return Some(found);
    }
    let (side, _) = home_side(panel);
    let columns = dock_groups(layout, side);
    let column = columns.first()?;
    if panel == Panel::ToolSets {
        column.first().and_then(|group| group.first()).map(|anchor| (*anchor, false))
    } else {
        column.last().and_then(|group| group.first()).map(|anchor| (*anchor, true))
    }
}

/// The actions that open a panel with no recorded place in its dock: a new group beside its
/// docked neighbour, else a new dock on its side at its default width.
fn home(layout: &Layout<Panel>, panel: Panel) -> Vec<Action<Panel>> {
    if let Some((anchor, below)) = home_anchor(layout, panel) {
        return vec![Action::OpenAt { panel, anchor, placement: Placement::Group { below, height: None } }];
    }
    let (side, width) = home_side(panel);
    vec![Action::Open { panel, anchor: None }, Action::MovePanel { panel, to: Target::NewDock { side } }, Action::ResizeColumn { panel, width }]
}

/// craft-ui's checks plus the drawing view's: a saved or hand-edited file cannot hide, float,
/// group, collapse or dock it, or restore a palette over it.
pub fn validate(workspace: &Workspace) -> Result<(), String> {
    workspace.validate().map_err(|error| error.to_string())?;
    if !workspace.layout.contains(&Panel::Canvas) {
        return Err("The panel layout must contain its document view".into());
    }
    if workspace.layout.floating.iter().any(|window| window.contains(&Panel::Canvas)) {
        return Err("The document view cannot float".into());
    }
    let mut nodes: Vec<_> = workspace.layout.root.iter().collect();
    while let Some(node) = nodes.pop() {
        match node {
            Node::Split { first, second, .. } => {
                nodes.push(first);
                nodes.push(second);
            }
            Node::Tabs { panels, .. } if panels.contains(&Panel::Canvas) && panels.len() != 1 => {
                return Err("The document view cannot share a tab group".into());
            }
            Node::Stack { entries } if entries.iter().any(|entry| entry.panel == Panel::Canvas) => {
                return Err("The document view cannot be collapsed".into());
            }
            Node::Dock { columns, .. } if columns.iter().flat_map(|column| &column.groups).any(|group| group.panels.contains(&Panel::Canvas)) => {
                return Err("The document view cannot be in a dock".into());
            }
            _ => {}
        }
    }
    let over_canvas = |location: &Location<Panel>| {
        location.anchor == Some(Panel::Canvas) && matches!(location.placement, Placement::Tab { .. } | Placement::Split(Zone::Center))
    };
    if workspace.hidden.iter().any(|(_, location)| over_canvas(location)) {
        return Err("A hidden panel cannot restore over the document view".into());
    }
    Ok(())
}

/// Show a panel and select it at its recorded place, keeping the drawing view's rules. A panel
/// with no recorded place opens in its dock ([`home`]); one whose recorded place is gone joins
/// its docked neighbour's group.
pub fn reveal_panel(workspace: &mut Workspace, panel: Panel) -> Result<(), String> {
    let mut next = workspace.clone();
    if next.layout.contains(&panel) || next.hidden.iter().any(|(id, _)| *id == panel) {
        let fallback = home_anchor(&next.layout, panel).map(|(anchor, _)| anchor);
        next.set_visible(panel, true, fallback, permissions).map_err(|error| error.to_string())?;
    } else {
        next.apply_all(home(&next.layout, panel).into_iter().chain([Action::Activate { panel }]), permissions).map_err(|error| error.to_string())?;
    }
    validate(&next)?;
    *workspace = next;
    Ok(())
}

/// Show or hide a panel for the Tool Sets and palette switches. Showing a panel whose recorded
/// anchor is shown restores it there without changing which tab is selected or which accordion
/// entries are open. Otherwise it goes through [`reveal_panel`], which regroups it with hidden
/// panels it was beside, and selects it.
fn set_visible(workspace: &mut Workspace, panel: Panel, visible: bool) -> Result<(), String> {
    if workspace.layout.contains(&panel) == visible {
        return Ok(());
    }
    if !visible {
        return workspace.set_visible(panel, false, None, permissions).map_err(|error| error.to_string());
    }
    let mut next = workspace.clone();
    let location = next.hidden.iter().find(|(id, _)| *id == panel).map(|(_, location)| location.clone());
    // A direct restore against a hidden anchor would open a window of its own.
    let direct = location.filter(|location| location.anchor.is_none_or(|anchor| next.layout.contains(&anchor)));
    if direct.is_some_and(|location| next.layout.restore(panel, &location).is_ok()) {
        next.hidden.retain(|(id, _)| *id != panel);
        validate(&next)?;
        *workspace = next;
        return Ok(());
    }
    reveal_panel(workspace, panel)
}

/// `ui.dock` params: `{action}` or `{operation, …}` in craft-ui's shared grammar.
/// `right_to_left` is the direction the docks are drawn in, so a zone such as the left edge means
/// the same side the user sees.
fn apply_command(workspace: &mut Workspace, params: &Value, right_to_left: bool) -> Result<(), String> {
    validate(workspace)?;
    let operation = if let Some(action) = params.get("action") {
        UiDock::Action { action: serde_json::from_value(action.clone()).map_err(|error| error.to_string())? }
    } else {
        UiDock::Operation(serde_json::from_value(params.clone()).map_err(|error| error.to_string())?)
    };
    let mut next = workspace.clone();
    match operation {
        UiDock::Operation(DockOperation::Open { panel } | DockOperation::Activate { panel }) if !next.layout.contains(&panel) => {
            reveal_panel(&mut next, panel)?;
        }
        operation => {
            // Every ui.dock operation carries its own rect, so the float space is never consulted.
            let space = FloatSpace::new(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 800.0)));
            DockCommand::UiDock(operation).apply(&mut next, right_to_left, &space, permissions).map_err(|error| error.to_string())?;
        }
    }
    validate(&next)?;
    *workspace = next;
    Ok(())
}

fn sync(workspace: &mut Workspace, app: &crate::CadApp) -> Result<(), String> {
    set_visible(workspace, Panel::ToolSets, app.ui.show_toolsets)?;
    if !app.ui.show_palettes {
        set_visible(workspace, Panel::Layers, false)?;
        set_visible(workspace, Panel::Properties, false)?;
    } else if !workspace.layout.contains(&Panel::Layers) && !workspace.layout.contains(&Panel::Properties) {
        // Reopen the palette that closed last before the one recorded beside it.
        set_visible(workspace, Panel::Properties, true)?;
        set_visible(workspace, Panel::Layers, true)?;
    }
    Ok(())
}

fn publish_visibility(app: &mut crate::CadApp, workspace: &Workspace) {
    app.ui.show_toolsets = workspace.layout.contains(&Panel::ToolSets);
    app.ui.show_palettes = workspace.layout.contains(&Panel::Layers) || workspace.layout.contains(&Panel::Properties);
}

pub fn command(app: &mut crate::CadApp, reset: bool, params: &Value) -> Result<Value, String> {
    let mut workspace = app.ui.docking.clone();
    if reset {
        // The current workspace mode's own layout (Classic: Properties docked right; Command
        // Line: no palettes).
        workspace = crate::workspaces::SavedWorkspace::built_in_default(crate::workspaces::mode(app)).docking;
    } else {
        sync(&mut workspace, app)?;
        apply_command(&mut workspace, params, crate::rtl::is_rtl(app.language()))?;
        // An opened panel's floating window comes to the front, in its own OS window too.
        if matches!(params.get("operation").and_then(Value::as_str), Some("open" | "activate")) {
            app.raise_panel = params.get("panel").and_then(|panel| serde_json::from_value(panel.clone()).ok());
        }
    }
    publish_visibility(app, &workspace);
    app.ui.docking = workspace;
    Ok(json!({"docking": app.ui.docking}))
}

/// Validate and repair the stored workspace, sync it with the app, and render the dock panels; a failed restore falls back to the default layout with a status message.
pub fn show(app: &mut crate::CadApp, ui: &mut egui::Ui) {
    let t = crate::theme::Tokens::get();
    let mut workspace = app.ui.docking.clone();
    if let Err(error) = validate(&workspace).and_then(|()| sync(&mut workspace, app)) {
        app.set_status(format!("Panel layout could not be restored: {error}"));
        workspace = default_workspace();
        let _ = sync(&mut workspace, app);
    }
    // Bodies can dispatch commands (including the drawing's typed command line).
    // Keep the canonical workspace accessible while rendering an immutable snapshot.
    app.ui.docking = workspace.clone();
    let mut style = DockStyle::from_ui(ui);
    style.min_pane = 96.0;
    // Right to left, Start is the right edge: the palettes (End) dock at the left.
    style.right_to_left = ui.style().right_to_left;
    style.background = t.panel;
    style.tab_background = t.chrome;
    style.active_background = t.tab_active;
    style.text = t.text;
    style.inactive_text = t.text_dim;
    style.border = egui::Stroke::new(1.0, t.border);
    style.accent = t.accent;
    style.font = crate::theme::body();
    // AutoCAD's palettes dock only in the left and right dock columns: a window edge without a
    // dock makes one, and neither the drawing nor the top and bottom edges take a drop.
    // Floating title bars only move windows.
    style.side_edge_zones = false;
    style.new_dock_zones = true;
    style.drop_edges = Sides::NONE;
    style.title_bar_docks = false;
    let mut area = DockArea::new(egui::Id::unique("draftcraft-docking")).input_blocked(native_input_blocked(app, ui.ctx()));
    if let Some(panel) = app.raise_panel.take() {
        area = area.raise_panel(panel);
    }
    let mut output = area.show_content(ui, &workspace.layout, &style, &mut Panels { app });
    // Keys typed in a floating panel's own OS window run the main window's shortcuts and
    // command line; files dropped on one open like files dropped on the main window.
    app.forward_native_input(ui.ctx(), std::mem::take(&mut output.forwarded_events), output.forwarded_modifiers);
    #[cfg(not(target_arch = "wasm32"))]
    for files in std::mem::take(&mut output.window_files) {
        for file in files.dropped {
            let path = file.path();
            if !path.as_os_str().is_empty() {
                app.open_path(path);
            }
        }
    }
    // Existing panel close buttons and commands still own their visibility switches.
    let rendered = workspace;
    let mut workspace = app.ui.docking.clone();
    let _ = sync(&mut workspace, app);
    let stale = workspace != rendered;
    if stale {
        craft_ui::docking::cancel_drag::<Panel>(ui.ctx(), egui::Id::unique("draftcraft-docking"));
    }
    publish_visibility(app, &workspace);
    app.ui.docking = workspace;
    let pending_close = app.pending_palette_close.take();
    if stale {
        if let Some(panel) = pending_close
            && let Err(error) = command(app, false, &json!({ "operation": "close", "panel": panel.id() }))
        {
            app.set_status(format!("Panel close was not applied: {error}"));
        }
        return;
    }
    if let Some(panel) = pending_close {
        output.actions.push(Action::Close { panel });
    }
    for action in output.actions {
        if let Err(error) =
            serde_json::to_value(action).map_err(|error| error.to_string()).and_then(|action| command(app, false, &json!({"action": action})))
        {
            app.set_status(format!("Panel move was not applied: {error}"));
        }
    }
}

/// Whether the floating panels' own OS windows ignore input: while a modal dialog is up, since
/// egui's `Modal` blocks only the main window. egui's modal layer is last frame's; the app's
/// state covers the frame a modal opens in.
pub fn native_input_blocked(app: &crate::CadApp, ctx: &egui::Context) -> bool {
    app.shows_modal() || ctx.memory(|memory| memory.top_modal_layer()).is_some()
}

/// The panels' contents, names, size limits and icons for the dock area.
pub struct Panels<'a> {
    pub app: &'a mut crate::CadApp,
}

impl DockContent<Panel> for Panels<'_> {
    fn body(&mut self, ui: &mut egui::Ui, panel: &Panel) {
        let app = &mut *self.app;
        match panel {
            Panel::Canvas => {
                ui.painter().rect_filled(ui.max_rect(), 0.0, crate::theme::Tokens::get().canvas);
                crate::canvas::show(app, ui);
            }
            Panel::ToolSets => crate::palettes::toolsets(app, ui),
            Panel::QuickCalc => crate::palettes::quickcalc::show(app, ui),
            Panel::Help => crate::help::show(app, ui),
            Panel::Layers => {
                egui::ScrollArea::vertical()
                    .id_salt("dock-layers")
                    .auto_shrink([false, false])
                    .show(ui, |ui| crate::palettes::layers_section(app, ui));
            }
            Panel::Properties => {
                egui::ScrollArea::vertical().id_salt("dock-properties").auto_shrink([false, false]).show(ui, |ui| {
                    crate::shortcut_menus::palette(app, ui, crate::palettes::properties_section, crate::shortcut_menus::properties_entries)
                });
            }
            Panel::ExternalRefs => {
                egui::ScrollArea::both().id_salt("dock-xrefs").auto_shrink([false, false]).show(ui, |ui| crate::xrefs::section(app, ui));
            }
            Panel::Blocks => crate::palettes::blocks::show(app, ui),
            Panel::DesignCenter => crate::palettes::designcenter::show(app, ui),
            Panel::ToolPalettes => crate::palettes::toolpalettes::show(app, ui),
            Panel::SheetSet => crate::palettes::sheetset::show(app, ui),
        }
    }
    fn logical_label(&self, panel: &Panel) -> String {
        crate::i18n::t(panel.label()).into()
    }
    fn permissions(&self, panel: &Panel) -> Permissions {
        permissions(panel)
    }
    fn limits(&self, panel: &Panel) -> PanelLimits {
        panel_limits(panel)
    }
    fn dock_heights(&self, panel: &Panel) -> Option<DockHeights> {
        // Layers keeps its list's height above Properties, which takes the rest of the column.
        (*panel == Panel::Layers).then(|| DockHeights::new(LAYERS_HEIGHT))
    }
    fn paint_icon(&mut self, painter: &egui::Painter, rect: egui::Rect, panel: &Panel, _color: egui::Color32) -> bool {
        let Some(icon) = panel.icon() else { return false };
        crate::icons::paint(painter, rect, icon, false);
        true
    }
    fn group_header_width(&self, _panels: &[Panel], active: &Panel, _floating: bool, _strip_width: f32) -> f32 {
        if on_demand_closable(active) { 22.0 } else { 0.0 }
    }
    fn group_header(&mut self, ui: &mut egui::Ui, _panels: &[Panel], active: &Panel, _floating: bool) {
        if !on_demand_closable(active) {
            return;
        }
        let label = close_button_label(active);
        let rect = ui.max_rect();
        let icon = egui::Rect::from_center_size(rect.center(), egui::vec2(18.0, 18.0));
        let resp = ui.allocate_rect(icon, egui::Sense::click());
        if resp.hovered() {
            ui.painter().rect_filled(icon.expand(2.0), 2.0, crate::theme::Tokens::get().control_hover.gamma_multiply(0.6));
        }
        crate::icons::paint(ui.painter(), icon, crate::icons::Icon::Close, false);
        crate::icons::describe_control(ui, &resp, label, None, false);
        resp.clone().on_hover_text(crate::i18n::t(label));
        if resp.clicked() {
            self.app.pending_palette_close = Some(*active);
        }
    }
}

fn panel_limits(panel: &Panel) -> PanelLimits {
    let (min, max_width) = match panel {
        Panel::Canvas => (egui::vec2(300.0, 180.0), 1_000_000.0),
        Panel::QuickCalc => (egui::vec2(240.0, 160.0), 600.0),
        Panel::Help => (egui::vec2(260.0, 240.0), 720.0),
        Panel::ToolSets => (egui::vec2(220.0, 150.0), 480.0),
        Panel::Layers | Panel::Properties | Panel::ExternalRefs => (egui::vec2(220.0, 100.0), 720.0),
        Panel::Blocks | Panel::DesignCenter | Panel::ToolPalettes | Panel::SheetSet => (egui::vec2(220.0, 160.0), 900.0),
    };
    PanelLimits { min, max: egui::vec2(max_width, 1_000_000.0) }
}

/// Open an on-demand palette (Blocks, QuickCalc, DesignCenter, Tool Palettes, Sheet Set Manager)
/// and make it visible. The Blocks palette opens docked by Properties; the others first float by
/// the right edge of the drawing, beside the ViewCube and the navigation bar rather than over
/// them; one that is already floating stays floating, moved onto the drawing if its window would
/// sit off-screen, or moved beside the ViewCube, keeping its size and its group, the first time it
/// is opened in a session over it (one saved there by an earlier version), and is raised. An already-open palette is
/// brought forward, never closed.
pub(crate) fn open_on_demand(app: &mut crate::CadApp, panel: Panel, width: f32) -> Result<Value, String> {
    let first = !app.ui.docking.layout.contains(&panel) && !app.ui.docking.hidden.iter().any(|(p, _)| *p == panel);
    let r = command(app, false, &json!({ "operation": "open", "panel": panel.id() }))?;
    // The Blocks palette docks by Properties; the others (QuickCalc, DesignCenter, Tool
    // Palettes, Sheet Set Manager) first float by the right edge of the drawing, as in LT.
    if first && panel != Panel::Blocks {
        let rect = visible_float_rect(app, width, PALETTE_HEIGHT);
        command(app, false, &json!({ "operation": "float", "panel": panel.id(), "rect": rect }))?;
    } else if let Some(window) = app.ui.docking.layout.floating.iter().find(|w| w.contains(&panel)).cloned() {
        let cur = egui::Rect::from_min_size(egui::pos2(window.rect[0], window.rect[1]), egui::vec2(window.rect[2], window.rect[3]));
        if !float_is_on_screen(app, cur) {
            let rect = visible_float_rect(app, width, PALETTE_HEIGHT);
            command(app, false, &json!({ "operation": "float", "panel": panel.id(), "rect": rect }))?;
        } else if covers_navigation(app, cur) && !app.palettes_placed.contains(&panel) {
            // Move the whole window, its other palettes and its size with it. Only once a
            // session, so a palette the user puts back over the ViewCube stays there.
            let [x, y, _, _] = visible_float_rect(app, cur.width(), cur.height());
            command(app, false, &json!({ "operation": "moveFloating", "panel": panel.id(), "rect": [x, y, cur.width(), cur.height()] }))?;
        }
    }
    if !app.palettes_placed.contains(&panel) {
        app.palettes_placed.push(panel);
    }
    app.raise_panel = Some(panel);
    Ok(r)
}

fn visible_area(app: &crate::CadApp) -> egui::Rect {
    app.canvas.rect.unwrap_or(egui::Rect::from_min_size(egui::pos2(220.0, 80.0), egui::vec2(1000.0, 800.0)))
}

/// How far the ViewCube (its bounds reach 185 px in from the drawing's right edge) and the
/// navigation bar under it (to about 340 px below the top in the 3D view) reach into the drawing,
/// with a margin.
const NAVIGATION_CORNER: egui::Vec2 = egui::vec2(200.0, 372.0);

/// The top-right corner of the drawing that the ViewCube, its WCS/UCS button and the navigation bar
/// use, in the plan and the 3D view alike.
fn navigation_corner(area: egui::Rect) -> egui::Rect {
    egui::Rect::from_min_max(egui::pos2(area.right() - NAVIGATION_CORNER.x, area.top()), egui::pos2(area.right(), area.top() + NAVIGATION_CORNER.y))
}

/// Whether a floating window would hide the ViewCube or the navigation bar. Floating palettes are
/// windows of their own, above the drawing, so one placed there hides them completely.
fn covers_navigation(app: &crate::CadApp, rect: egui::Rect) -> bool {
    app.ui.show_viewcube && crate::workspaces::shows_navigation(app) && navigation_corner(visible_area(app)).intersects(rect)
}

/// The tallest an on-demand palette opens.
const PALETTE_HEIGHT: f32 = 560.0;

/// A rectangle over the drawing, `width` wide and at most `max_height` tall, for a palette that
/// opens floating, or one that would otherwise sit off-screen or behind the main window: by the
/// right edge, left of the ViewCube and the navigation bar, or under them when the drawing is too
/// narrow for that.
pub(crate) fn visible_float_rect(app: &crate::CadApp, width: f32, max_height: f32) -> [f32; 4] {
    let area = visible_area(app);
    let corner = navigation_corner(area);
    let w = width.min(area.width().max(160.0) - 24.0).max(160.0);
    let beside = corner.left() - w - 8.0;
    let (x, top) = if beside >= area.left() + 8.0 {
        (beside, area.top() + 24.0)
    } else {
        ((area.right() - w - 16.0).max(area.left() + 8.0), corner.bottom() + 8.0)
    };
    let room = area.bottom() - top - 16.0;
    let h = room.clamp(120.0, max_height.max(120.0));
    let y = if room < 120.0 { (area.bottom() - h - 8.0).max(area.top()) } else { top };
    [x, y, w, h]
}

fn float_is_on_screen(app: &crate::CadApp, rect: egui::Rect) -> bool {
    let hit = visible_area(app).intersect(rect);
    hit.width() >= 80.0 && hit.height() >= 80.0
}

/// Close an open palette, or open it.
pub(crate) fn toggle_on_demand(app: &mut crate::CadApp, panel: Panel, width: f32) -> Result<Value, String> {
    if app.ui.docking.layout.contains(&panel) {
        command(app, false, &json!({ "operation": "close", "panel": panel.id() }))
    } else {
        open_on_demand(app, panel, width)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app_with_drawing(rect: egui::Rect) -> crate::CadApp {
        let mut app = crate::CadApp::new(draftcraft_engine::Session::default(), crate::Services::default());
        app.canvas.rect = Some(rect);
        app
    }

    fn floating_rect(app: &crate::CadApp, panel: Panel) -> egui::Rect {
        let window = app.ui.docking.layout.floating.iter().find(|w| w.contains(&panel));
        let r = window.map(|w| w.rect).unwrap_or_default();
        egui::Rect::from_min_size(egui::pos2(r[0], r[1]), egui::vec2(r[2], r[3]))
    }

    /// The on-demand palettes float in windows of their own, above the drawing. They used to open
    /// on its top-right corner, right over the ViewCube and the navigation bar, so the cube seemed
    /// to vanish whenever Tool Palettes, QuickCalc, DesignCenter or the Sheet Set Manager opened.
    #[test]
    fn a_floating_palette_opens_beside_the_viewcube_not_over_it() {
        for area in [
            egui::Rect::from_min_size(egui::pos2(0.0, 214.0), egui::vec2(2560.0, 800.0)),
            egui::Rect::from_min_size(egui::pos2(220.0, 120.0), egui::vec2(900.0, 600.0)),
        ] {
            for (panel, width) in [(Panel::ToolPalettes, 240.0), (Panel::QuickCalc, 300.0), (Panel::DesignCenter, 340.0), (Panel::SheetSet, 320.0)] {
                let mut app = app_with_drawing(area);
                assert!(open_on_demand(&mut app, panel, width).is_ok());
                let rect = floating_rect(&app, panel);
                assert!(rect.width() > 0.0, "{panel:?} floats");
                assert!(!navigation_corner(area).intersects(rect), "{panel:?} at {rect:?} covers the ViewCube in {area:?}");
                assert!(area.contains_rect(rect), "{panel:?} at {rect:?} is on the drawing {area:?}");
            }
        }
    }

    /// A narrow drawing has no room beside the cube: the palette goes under the navigation bar.
    #[test]
    fn in_a_narrow_drawing_a_floating_palette_opens_under_the_navigation_bar() {
        let area = egui::Rect::from_min_size(egui::pos2(0.0, 100.0), egui::vec2(380.0, 900.0));
        let mut app = app_with_drawing(area);
        assert!(open_on_demand(&mut app, Panel::ToolPalettes, 240.0).is_ok());
        let rect = floating_rect(&app, Panel::ToolPalettes);
        assert!(!navigation_corner(area).intersects(rect), "{rect:?}");
    }

    /// A palette saved over the cube by an earlier version is moved beside it, keeping its size,
    /// the first time it is opened; put back there, it stays.
    #[test]
    fn reopening_a_palette_saved_over_the_viewcube_moves_it_aside_once() {
        let area = egui::Rect::from_min_size(egui::pos2(0.0, 214.0), egui::vec2(2560.0, 800.0));
        let mut app = app_with_drawing(area);
        let old = [area.right() - 316.0, area.top() + 24.0, 300.0, 500.0];
        assert!(command(&mut app, false, &json!({ "operation": "open", "panel": Panel::ToolPalettes.id() })).is_ok());
        assert!(command(&mut app, false, &json!({ "operation": "float", "panel": Panel::ToolPalettes.id(), "rect": old })).is_ok());
        assert!(navigation_corner(area).intersects(floating_rect(&app, Panel::ToolPalettes)));
        assert!(open_on_demand(&mut app, Panel::ToolPalettes, 240.0).is_ok());
        let moved = floating_rect(&app, Panel::ToolPalettes);
        assert!(!navigation_corner(area).intersects(moved), "{moved:?}");
        assert_eq!((moved.width(), moved.height()), (300.0, 500.0), "the size is kept");
        assert!(command(&mut app, false, &json!({ "operation": "moveFloating", "panel": Panel::ToolPalettes.id(), "rect": old })).is_ok());
        assert!(open_on_demand(&mut app, Panel::ToolPalettes, 240.0).is_ok());
        assert_eq!(floating_rect(&app, Panel::ToolPalettes).min, egui::pos2(old[0], old[1]), "put back by the user, it stays");
    }

    /// Help opens floating beside the ViewCube too.
    #[test]
    fn help_opens_beside_the_viewcube() {
        let area = egui::Rect::from_min_size(egui::pos2(0.0, 214.0), egui::vec2(2560.0, 800.0));
        let mut app = app_with_drawing(area);
        assert!(crate::help::open(&mut app, None).is_ok());
        let rect = floating_rect(&app, Panel::Help);
        assert!(rect.width() > 0.0 && !navigation_corner(area).intersects(rect), "{rect:?}");
    }
}
