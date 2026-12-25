//! Application panel identities and persistence around the shared docking renderer.
//! Document contents remain owned by their existing view implementations.

use craft_ui::docking::{
    Action, Column, DockArea, DockCommand, DockContent, DockHeights, DockOperation, DockStyle, FloatSpace, Group, Layout, Location, Node,
    PanelLimits, Permissions, Placement, Side, Sides, Target, UiDock, Zone,
};
use craft_ui::layout::{SplitAxis, SplitSize};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::borrow::Cow;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Panel {
    Canvas,
    ToolSets,
    QuickCalc,
    Layers,
    Properties,
    /// Blocks palette
    Blocks,
    ExternalRefs,
    DesignCenter,
    ToolPalettes,
    SheetSet,
    Help,
    /// A torn-off ribbon panel, named by its ribbon tab and its panel's title.
    Ribbon {
        tab: &'static str,
        panel: &'static str,
    },
}

/// The longest saved ribbon panel id read back (`ribbon:<tab>:<panel>`; the ribbon's names are
/// short). A longer one is input that no version wrote.
const RIBBON_ID_LEN: usize = 128;

impl Serialize for Panel {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(&self.id())
    }
}

impl<'de> Deserialize<'de> for Panel {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let s = String::deserialize(deserializer)?;
        Panel::parse(&s)
            .ok_or_else(|| serde::de::Error::custom(format!("unknown panel id \"{}\"", s.chars().take(RIBBON_ID_LEN).collect::<String>())))
    }
}

impl Panel {
    pub const ALL: &[Self] = &[Self::Canvas, Self::ToolSets, Self::Layers, Self::Properties, Self::ExternalRefs];
    /// The panel's id in saved layouts and in `ui.dock` params. A torn-off ribbon panel's is
    /// `ribbon:<tab>:<panel>`, such as `ribbon:Home:Draw`.
    pub fn id(self) -> Cow<'static, str> {
        Cow::Borrowed(match self {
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
            Self::Ribbon { tab, panel } => return Cow::Owned(format!("ribbon:{tab}:{panel}")),
        })
    }
    /// The panel an id names ([`Panel::id`]; `blocksPalette` is the Blocks palette's older id), or
    /// None for an id that names no panel. A ribbon id resolves against the ribbon's own tabs and
    /// panels ([`crate::ribbon::find_panel`]), so a saved or typed name never makes a panel the ribbon
    /// does not have; one the ribbon no longer has (renamed in a later version, or hand-edited)
    /// reads as Properties, a palette every workspace may hold.
    pub fn parse(id: &str) -> Option<Self> {
        Some(match id {
            "canvas" => Self::Canvas,
            "toolSets" => Self::ToolSets,
            "quickCalc" => Self::QuickCalc,
            "layers" => Self::Layers,
            "properties" => Self::Properties,
            "blocks" | "blocksPalette" => Self::Blocks,
            "externalReferences" => Self::ExternalRefs,
            "designCenter" => Self::DesignCenter,
            "toolPalettes" => Self::ToolPalettes,
            "sheetSet" => Self::SheetSet,
            "help" => Self::Help,
            _ => {
                let rest = id.strip_prefix("ribbon:")?;
                if rest.len() > RIBBON_ID_LEN {
                    return Some(Self::Properties);
                }
                let (want_tab, want_panel) = rest.split_once(':').unwrap_or((rest, ""));
                crate::ribbon::find_panel(want_tab, want_panel)
                    .map_or(Self::Properties, |(tab, panel)| Self::Ribbon { tab: tab.name, panel: panel.title })
            }
        })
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
            Self::Ribbon { panel, .. } => panel,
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
            Self::Ribbon { tab, panel } => crate::ribbon::panel_icon(tab, panel),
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
        Panel::QuickCalc | Panel::DesignCenter | Panel::ToolPalettes | Panel::SheetSet | Panel::Help | Panel::Ribbon { .. } => {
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
    // Keep palette behaviour: do not expose top/bottom edge zones globally. Ribbon tear‑offs
    // reach bottom docking explicitly from their drag start.
    style.drop_edges = Sides::NONE;
    style.title_bar_docks = false;
    // A torn-off ribbon panel's window being dragged: where it would dock, shown now.
    let dock_area = ui.max_rect();
    let ribbon_drag = track_ribbon_drag(ui.ctx(), &workspace.layout, dock_area);
    if let Some(drag) = &ribbon_drag {
        paint_ribbon_drop_preview(ui.ctx(), dock_area, drag.edge);
        if let Some(target) = drag.join.and_then(|id| workspace.layout.floating.iter().find(|w| w.id == id)) {
            let [x, y, w, h] = target.rect;
            paint_ribbon_join_preview(ui.ctx(), egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(w, h)));
        }
    }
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
    // Where each floating window was drawn this frame: its panels measured themselves there,
    // before this frame's moves (a title-bar drag moves the window from next frame on).
    let drawn: Vec<(u64, [f32; 4], Vec<Panel>)> = rendered.layout.floating.iter().map(|w| (w.id, w.rect, w.panels().copied().collect())).collect();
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
    // The drop that ends a ribbon window drag must not close it: on macOS the window system
    // moves the window under the pointer, so egui sees the press and the release at the same
    // spot of the window and counts a click on the title bar's × when the grab was by it.
    let dragged = ribbon_drag.as_ref().map(|d| d.window).or_else(|| ui.ctx().data(|d| d.get_temp::<RibbonDrag>(ribbon_drag_id())).map(|d| d.window));
    if let Some(window) = dragged.and_then(|id| app.ui.docking.layout.floating.iter().find(|w| w.id == id)) {
        output.actions.retain(|a| !matches!(a, Action::CloseWindow { panel } if window.contains(panel)));
    }
    let ended = finish_ribbon_drag(ui.ctx(), ribbon_drag);
    if let Some(panel) = pending_close {
        output.actions.push(Action::Close { panel });
    }
    for mut action in output.actions {
        // Palettes never dock at the top or bottom of the drawing: a drop there floats them by
        // the bottom of the drawing. Torn-off ribbon panels dock at the bottom.
        if let Action::Move { panel, placement: Placement::Split(zone @ (Zone::Top | Zone::Bottom)), .. } = action
            && (zone == Zone::Top || !matches!(panel, Panel::Ribbon { .. }))
        {
            let area = visible_area(app);
            let (w, h) = (300.0, 200.0);
            action = Action::Float { panel, rect: [area.center().x - w / 2.0, area.bottom() - h - 16.0, w, h] };
        }
        if let Err(error) =
            serde_json::to_value(action).map_err(|error| error.to_string()).and_then(|action| command(app, false, &json!({"action": action})))
        {
            app.set_status(format!("Panel move was not applied: {error}"));
        }
    }
    // Let go by an edge: dock there.
    match ended {
        Some(RibbonDrag { window, join: Some(target), .. }) => join_ribbon_window(app, window, target),
        Some(RibbonDrag { window, edge: Some(edge), .. }) => snap_ribbon_window(app, window, edge),
        _ => {}
    }
    fit_ribbon_windows(app, ui.ctx(), dock_area, &drawn);
}

/// Make each floating torn-off ribbon panel's window big enough for its tools, so nothing is cut
/// off or scrolls: as tall as they need at the window's width (it shrinks back when they need
/// less) and wide enough for the widest column. Where that would pass the bottom or right edge of
/// the window area, the window moves up or left instead; only a window bigger than the whole
/// area is cut to it. A window of several joined panels grows by what each is short of. These
/// windows are never OS windows (`allow_native` is false for them), so the layout rectangle is the
/// whole story. The panels of docked cards get their room from `DockContent::limits` and
/// `DockContent::dock_heights`.
fn fit_ribbon_windows(app: &mut crate::CadApp, ctx: &egui::Context, area: egui::Rect, drawn: &[(u64, [f32; 4], Vec<Panel>)]) {
    let fits: Vec<_> = app.ribbon_fit.iter().map(|(key, fit)| (*key, *fit)).collect();
    app.ribbon_fit.retain(|_, fit| std::mem::take(&mut fit.seen));
    let mut done: Vec<u64> = Vec::new();
    for ((tab, panel), fit) in &fits {
        if !fit.seen || fit.body < 20.0 {
            continue;
        }
        let panel = Panel::Ribbon { tab, panel };
        let Some(window) = app.ui.docking.layout.floating.iter().find(|w| w.panels().any(|p| *p == panel)) else { continue };
        if window.minimized || done.contains(&window.id) {
            continue;
        }
        done.push(window.id);
        let measured: Vec<crate::ribbon::Fit> = window
            .panels()
            .filter_map(|p| match p {
                Panel::Ribbon { tab, panel } => fits.iter().find(|(key, _)| *key == (*tab, *panel)).map(|(_, f)| *f),
                _ => None,
            })
            .filter(|f| f.seen)
            .collect();
        // The bodies measured themselves where the window was drawn; a window that was not drawn
        // as it is now (just made or joined) is fitted next frame, once they have.
        let members: Vec<Panel> = window.panels().copied().collect();
        let Some((_, at, _)) = drawn.iter().find(|(id, _, panels)| *id == window.id && *panels == members) else { continue };
        let single = members.len() == 1;
        let Some(rect) = fitted_ribbon_rect(*at, window.rect, &measured, single, area) else { continue };
        let action = Action::MoveFloating { panel, rect };
        match serde_json::to_value(action).map_err(|error| error.to_string()).and_then(|action| command(app, false, &json!({"action": action}))) {
            Ok(_) => {}
            Err(error) => app.set_status(format!("Panel size was not applied: {error}")),
        }
        // The new size is drawn next frame, whether or not anything else asks for one.
        ctx.request_repaint();
    }
}

/// The rect a floating torn-off ribbon window needs so its panels show whole, or None when it
/// has it already. measured is what its panels measured of themselves while the window was
/// drawn at drawn; now is the window's rect after this frame's moves and resizes. What shows of
/// each body is what the drawn window held of it (the docking layer may draw a body larger than
/// its window, and the rest is cut off), so the shortfall is taken there and added to the size
/// the window has now: a window dragged by its title bar keeps its size wherever it goes.
/// Comparing the bodies with the moved rect instead counted every step of a drag to the left (or
/// up) as missing width (or height), so the window grew by the drag with its right edge fixed.
/// Where the fitted window would pass the bottom or right edge of area it moves up or left; only
/// a window bigger than the whole area is cut to it.
fn fitted_ribbon_rect(drawn: [f32; 4], now: [f32; 4], measured: &[crate::ribbon::Fit], single: bool, area: egui::Rect) -> Option<[f32; 4]> {
    let [dx, dy, dw, dh] = drawn;
    let (right, bottom) = (dx + dw, dy + dh);
    let short = |f: &crate::ribbon::Fit| f.needed - (f.rect.bottom().min(bottom) - f.rect.top()).max(0.0);
    let taller: f32 = measured.iter().map(|f| if single { short(f) } else { short(f).max(0.0) }).sum();
    let wider =
        measured.iter().map(|f| f.min_w.max(f.rect.width()) - (f.rect.right().min(right) - f.rect.left()).max(0.0)).fold(0.0, f32::max).max(0.0);
    let [x, y, w, h] = now;
    let width = (w + wider).min(area.width());
    let height = (h + taller).max(70.0).min(area.height());
    let left = x.min(area.right() - width).max(area.left());
    let top = y.min(area.bottom() - height).max(area.top());
    if [left - x, top - y, width - w, height - h].iter().all(|d| d.abs() < 1.0) {
        return None;
    }
    Some([left, top, width, height])
}

/// How near (points) to the main window's left, right or bottom edge the pointer dragging a
/// torn-off ribbon panel's window must be for the panel to dock there.
pub const RIBBON_SNAP: f32 = 56.0;

/// How near (points) to another torn-off ribbon panel the pointer must be to join it.
pub const RIBBON_JOIN: f32 = 24.0;

/// An edge of the main window a torn-off ribbon panel docks at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RibbonEdge {
    Left,
    Right,
    Bottom,
}

impl RibbonEdge {
    pub fn name(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Right => "right",
            Self::Bottom => "bottom",
        }
    }
}

/// Where a torn-off ribbon panel dragged with the pointer at `pointer` (main window points)
/// docks: within [`RIBBON_SNAP`] of the docking area's left or right edge, or of its bottom
/// edge or anywhere below it (the command line and the status bar). Above the docking area
/// (the ribbon) and elsewhere, nowhere: it floats.
pub fn ribbon_drop_edge(pointer: egui::Pos2, area: egui::Rect) -> Option<RibbonEdge> {
    if !pointer.is_finite() || pointer.y < area.top() {
        return None;
    }
    if pointer.x <= area.left() + RIBBON_SNAP {
        Some(RibbonEdge::Left)
    } else if pointer.x >= area.right() - RIBBON_SNAP {
        Some(RibbonEdge::Right)
    } else if pointer.y >= area.bottom() - RIBBON_SNAP {
        Some(RibbonEdge::Bottom)
    } else {
        None
    }
}

/// A torn-off ribbon panel's window being dragged, as last seen.
#[derive(Clone, Copy, Debug, PartialEq)]
struct RibbonDrag {
    window: u64,
    edge: Option<RibbonEdge>,
    /// Another torn-off ribbon window under the pointer, which the dragged one joins.
    join: Option<u64>,
}

fn ribbon_drag_id() -> egui::Id {
    egui::Id::unique("draftcraft-ribbon-window-drag")
}

/// Where the in-window floating windows were while nothing was dragged.
fn ribbon_rest_id() -> egui::Id {
    egui::Id::unique("draftcraft-ribbon-window-rest")
}

/// The edge the current ribbon window drag would dock at, for tests and the preview.
pub fn ribbon_drop_preview(ctx: &egui::Context) -> Option<String> {
    let drag = ctx.data(|d| d.get_temp::<RibbonDrag>(ribbon_drag_id()))?;
    if drag.join.is_some() {
        return Some("join".into());
    }
    drag.edge.map(|e| e.name().to_string())
}

/// Find a torn-off ribbon panel's window that the user is dragging by its title bar, and where
/// the pointer is: one the dock area's drag has moved since nothing was dragged. Torn-off
/// ribbon panels always float inside the main window ([`Panels::allow_native`]), so the main
/// window gets every pointer event of the drag.
fn track_ribbon_drag(ctx: &egui::Context, layout: &Layout<Panel>, area: egui::Rect) -> Option<RibbonDrag> {
    let area_id = egui::Id::unique("draftcraft-docking");
    let dragging = craft_ui::docking::is_dragging::<Panel>(ctx, area_id);
    let mut rest: Vec<(u64, [f32; 4])> = ctx.data(|d| d.get_temp(ribbon_rest_id())).unwrap_or_default();
    let mut found = None;
    for w in layout.floating.iter().filter(|w| ribbon_only(w)) {
        // Moved by the dock area's title bar drag since it was last at rest.
        let before = rest.iter().find(|(id, _)| *id == w.id).map(|(_, r)| *r);
        if !dragging || before.is_none_or(|r| r == w.rect) {
            continue;
        }
        let Some(pointer) = ctx.input(|i| i.pointer.latest_pos()) else { continue };
        // Over (or within a few points of) another torn-off ribbon panel: join it there.
        let join = layout
            .floating
            .iter()
            .filter(|o| o.id != w.id && ribbon_only(o))
            .find(|o| {
                egui::Rect::from_min_size(egui::pos2(o.rect[0], o.rect[1]), egui::vec2(o.rect[2], o.rect[3])).expand(RIBBON_JOIN).contains(pointer)
            })
            .map(|o| o.id);
        let edge = if join.is_some() { None } else { ribbon_drop_edge(pointer, area) };
        found = Some(RibbonDrag { window: w.id, edge, join });
        break;
    }
    if !dragging {
        rest = layout.floating.iter().map(|w| (w.id, w.rect)).collect();
        ctx.data_mut(|d| d.insert_temp(ribbon_rest_id(), rest));
    }
    if found.is_some() {
        // The main window redraws while another window moves over it.
        ctx.request_repaint();
    }
    found
}

/// Remember this frame's ribbon window drag, and return the one that ended: seen last frame,
/// not now.
fn finish_ribbon_drag(ctx: &egui::Context, now: Option<RibbonDrag>) -> Option<RibbonDrag> {
    let before = ctx.data(|d| d.get_temp::<RibbonDrag>(ribbon_drag_id()));
    ctx.data_mut(|d| match now {
        Some(drag) => {
            d.insert_temp(ribbon_drag_id(), drag);
        }
        None => {
            d.remove::<RibbonDrag>(ribbon_drag_id());
        }
    });
    before.filter(|b| now.is_none_or(|n| n.window != b.window))
}

/// Highlight the band of the main window the dragged panel docks into on release.
fn paint_ribbon_drop_preview(ctx: &egui::Context, area: egui::Rect, edge: Option<RibbonEdge>) {
    let Some(edge) = edge else { return };
    let t = crate::theme::Tokens::get();
    let band = match edge {
        RibbonEdge::Left => egui::Rect::from_min_max(area.min, egui::pos2(area.left() + 240.0, area.bottom())),
        RibbonEdge::Right => egui::Rect::from_min_max(egui::pos2(area.right() - 240.0, area.top()), area.max),
        RibbonEdge::Bottom => egui::Rect::from_min_max(egui::pos2(area.left(), area.bottom() - 140.0), area.max),
    };
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("draftcraft-ribbon-drop-preview")));
    painter.rect_filled(band, 4.0, t.accent.gamma_multiply(0.28));
    painter.rect_stroke(band.shrink(1.0), 4.0, egui::Stroke::new(2.0, t.accent), egui::StrokeKind::Inside);
}

/// Outline the torn-off panel the dragged one joins on release.
fn paint_ribbon_join_preview(ctx: &egui::Context, target: egui::Rect) {
    let t = crate::theme::Tokens::get();
    let band = egui::Rect::from_min_max(egui::pos2(target.left(), target.bottom() - 6.0), egui::pos2(target.right(), target.bottom() + 60.0));
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("draftcraft-ribbon-join-preview")));
    painter.rect_stroke(target.expand(2.0), 4.0, egui::Stroke::new(2.0, t.accent), egui::StrokeKind::Outside);
    painter.rect_filled(band, 4.0, t.accent.gamma_multiply(0.28));
}

/// The moves that put the torn-off ribbon panels of floating window `id` under those of the
/// torn-off window `target`, so the two float as one window. Nothing when either window is gone,
/// holds no panel or holds a palette.
pub fn ribbon_join_actions(layout: &Layout<Panel>, id: u64, target: u64) -> Vec<Action<Panel>> {
    let (Some(w), Some(t)) = (layout.floating.iter().find(|w| w.id == id), layout.floating.iter().find(|w| w.id == target)) else {
        return Vec::new();
    };
    if id == target || !ribbon_only(w) || !ribbon_only(t) {
        return Vec::new();
    }
    let Some(mut anchor) = t.panels().last().copied() else { return Vec::new() };
    let mut out = Vec::new();
    for panel in w.panels().copied() {
        out.push(Action::Move { panel, anchor, placement: Placement::Split(Zone::Bottom) });
        anchor = panel;
    }
    out
}

/// Whether a floating window holds torn-off ribbon panels and nothing else.
fn ribbon_only(w: &craft_ui::docking::Floating<Panel>) -> bool {
    w.panels().count() > 0 && w.panels().all(|p| matches!(p, Panel::Ribbon { .. }))
}

fn join_ribbon_window(app: &mut crate::CadApp, id: u64, target: u64) {
    for action in ribbon_join_actions(&app.ui.docking.layout, id, target) {
        if let Err(error) =
            serde_json::to_value(action).map_err(|error| error.to_string()).and_then(|action| command(app, false, &json!({"action": action})))
        {
            app.set_status(format!("Panels could not be joined: {error}"));
            return;
        }
    }
}

/// The moves that dock the torn-off ribbon panels of floating window `id` at `edge`: left or
/// right joins that dock column (making one when there is none), the bottom makes a row under
/// the drawing. Nothing when the window holds other panels.
pub fn ribbon_snap_actions(layout: &Layout<Panel>, id: u64, edge: RibbonEdge) -> Vec<Action<Panel>> {
    let Some(w) = layout.floating.iter().find(|w| w.id == id) else { return Vec::new() };
    if !ribbon_only(w) {
        return Vec::new();
    }
    let panels: Vec<Panel> = w.panels().copied().collect();
    let Some(&first) = panels.first() else { return Vec::new() };
    let mut out = Vec::new();
    match edge {
        RibbonEdge::Left | RibbonEdge::Right => {
            let side = if edge == RibbonEdge::Left { Side::Start } else { Side::End };
            let columns = dock_groups(layout, side);
            match columns.first().and_then(|column| column.last()).and_then(|group| group.first()) {
                Some(&anchor) => out.push(Action::Move { panel: first, anchor, placement: Placement::Group { below: true, height: None } }),
                None => out.push(Action::MovePanel { panel: first, to: Target::NewDock { side } }),
            }
        }
        RibbonEdge::Bottom => out.push(Action::Move { panel: first, anchor: Panel::Canvas, placement: Placement::Split(Zone::Bottom) }),
    }
    // The window's other panels follow as tabs.
    for panel in panels.into_iter().skip(1) {
        out.push(Action::Move { panel, anchor: first, placement: Placement::Split(Zone::Center) });
    }
    out
}

fn snap_ribbon_window(app: &mut crate::CadApp, id: u64, edge: RibbonEdge) {
    for action in ribbon_snap_actions(&app.ui.docking.layout, id, edge) {
        if let Err(error) =
            serde_json::to_value(action).map_err(|error| error.to_string()).and_then(|action| command(app, false, &json!({"action": action})))
        {
            app.set_status(format!("Panel could not be docked: {error}"));
            return;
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
            Panel::Ribbon { tab, panel } => {
                crate::ribbon::tearoff_panel_body(app, ui, tab, panel);
            }
        }
    }
    fn logical_label(&self, panel: &Panel) -> String {
        match panel {
            Panel::Ribbon { tab, panel } => format!("{} — {}", crate::i18n::t(panel), crate::i18n::t(tab)),
            _ => crate::i18n::t(panel.label()).into(),
        }
    }
    /// Torn-off ribbon panels float inside the main window, never in OS windows of their own:
    /// macOS runs its own move loop while an OS window is dragged by its title bar, in which the
    /// app gets no pointer events and draws no frames, so it could neither show where the panel
    /// docks nor dock it. Inside the main window the app runs the whole drag.
    fn allow_native(&self, panel: &Panel) -> bool {
        !matches!(panel, Panel::Ribbon { .. })
    }
    fn permissions(&self, panel: &Panel) -> Permissions {
        permissions(panel)
    }
    fn limits(&self, panel: &Panel) -> PanelLimits {
        let mut limits = panel_limits(panel);
        // A torn-off ribbon panel is never smaller than its tools: a docked card or a window
        // resized by hand keeps room for them all, and the widest column shows whole.
        if let Panel::Ribbon { tab, panel } = panel
            && let Some(fit) = self.app.ribbon_fit.get(&(*tab, *panel))
        {
            limits.min = egui::vec2(fit.min_w.clamp(limits.min.x.min(120.0), limits.max.x), fit.needed.clamp(60.0, 100_000.0));
        }
        limits
    }
    fn dock_heights(&self, panel: &Panel) -> Option<DockHeights> {
        match panel {
            // Layers keeps its list's height above Properties, which takes the rest of the column.
            Panel::Layers => Some(DockHeights::new(LAYERS_HEIGHT)),
            // A torn-off ribbon panel's card is as tall as its tools need.
            Panel::Ribbon { tab, panel } => self.app.ribbon_fit.get(&(*tab, *panel)).filter(|f| f.needed > 0.0).map(|f| DockHeights::new(f.needed)),
            _ => None,
        }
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
        Panel::Ribbon { .. } => (egui::vec2(220.0, 120.0), 1_000.0),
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

/// Return every torn-off ribbon panel to the ribbon: close the open ones and forget the hidden
/// ones' places (Window ▸ Return Ribbon Panels to Ribbon).
pub fn close_ribbon_panels(app: &mut crate::CadApp) -> Result<Value, String> {
    let mut workspace = app.ui.docking.clone();
    let open: Vec<Panel> = workspace.layout.panels().into_iter().filter(|p| matches!(p, Panel::Ribbon { .. })).copied().collect();
    for panel in open {
        workspace.set_visible(panel, false, None, permissions).map_err(|error| error.to_string())?;
    }
    workspace.hidden.retain(|(p, _)| !matches!(p, Panel::Ribbon { .. }));
    validate(&workspace)?;
    app.ui.docking = workspace;
    Ok(json!({"docking": app.ui.docking}))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Torn-off ribbon panels changed how panels are saved (by hand, no longer derived): every
    /// palette keeps the id earlier versions saved, the Blocks palette's older id still reads,
    /// and a layout saved before tear-offs existed loads as it was.
    #[test]
    fn layouts_saved_before_torn_off_panels_still_load() {
        let ids = [
            (Panel::Canvas, "canvas"),
            (Panel::ToolSets, "toolSets"),
            (Panel::QuickCalc, "quickCalc"),
            (Panel::Layers, "layers"),
            (Panel::Properties, "properties"),
            (Panel::Blocks, "blocks"),
            (Panel::ExternalRefs, "externalReferences"),
            (Panel::DesignCenter, "designCenter"),
            (Panel::ToolPalettes, "toolPalettes"),
            (Panel::SheetSet, "sheetSet"),
            (Panel::Help, "help"),
        ];
        for (panel, id) in ids {
            assert_eq!(serde_json::to_value(panel).ok(), Some(json!(id)), "{panel:?}");
            assert_eq!(serde_json::from_value::<Panel>(json!(id)).ok(), Some(panel), "{id}");
        }
        assert_eq!(serde_json::from_value::<Panel>(json!("blocksPalette")).ok(), Some(Panel::Blocks));
        assert!(serde_json::from_value::<Panel>(json!("nonsense")).is_err());
        // A workspace as an earlier version saved it: Tool Sets, the drawing, and Layers, Blocks
        // and External References in the right dock.
        let mut old = default_workspace();
        for panel in [Panel::Blocks, Panel::ExternalRefs] {
            assert!(reveal_panel(&mut old, panel).is_ok());
        }
        let text = serde_json::to_string(&old).unwrap_or_default();
        assert!(!text.contains("ribbon:"), "{text}");
        let back: Workspace = serde_json::from_str(&text).expect("an old layout reads");
        assert_eq!(back, old);
        assert!(validate(&back).is_ok());
    }

    /// A ribbon id names a panel the ribbon has, in any case; one it no longer has, or a
    /// hand-edited one of any length, reads as a palette every workspace may hold.
    #[test]
    fn ribbon_ids_resolve_against_the_ribbon() {
        let draw = Panel::Ribbon { tab: "Home", panel: "Draw" };
        assert_eq!(Panel::parse("ribbon:Home:Draw"), Some(draw));
        assert_eq!(Panel::parse("ribbon:home:DRAW"), Some(draw));
        assert_eq!(draw.id(), "ribbon:Home:Draw");
        assert_eq!(serde_json::from_value::<Panel>(serde_json::to_value(draw).unwrap_or_default()).ok(), Some(draw));
        for gone in ["ribbon:Home:Nowhere", "ribbon:Nowhere:Draw", "ribbon:", "ribbon:Home", &format!("ribbon:{}", "x:".repeat(10_000))] {
            assert_eq!(Panel::parse(gone), Some(Panel::Properties), "{}", gone.chars().take(40).collect::<String>());
        }
        assert_eq!(Panel::parse("Ribbon:Home:Draw"), None);
        assert!(draw.icon().is_some(), "a torn-off panel shows its first tool's icon");
    }

    /// The 3D Modeling workspace's Home tab has panels 2D Drafting's has not: torn off, they are
    /// found there.
    #[cfg(feature = "solids")]
    #[test]
    fn panels_of_the_3d_home_tab_tear_off_too() {
        assert_eq!(Panel::parse("ribbon:Home:Modeling"), Some(Panel::Ribbon { tab: "Home", panel: "Modeling" }));
    }

    /// Joining or docking a torn-off window that is gone, or one that holds a palette, makes no
    /// moves (an `expect` stood here and would have ended DraftCraft).
    #[test]
    fn joining_or_docking_a_missing_window_makes_no_moves() {
        let mut ws = default_workspace();
        assert!(ribbon_join_actions(&ws.layout, 1, 2).is_empty());
        for edge in [RibbonEdge::Left, RibbonEdge::Right, RibbonEdge::Bottom] {
            assert!(ribbon_snap_actions(&ws.layout, 1, edge).is_empty());
        }
        let draw = Panel::Ribbon { tab: "Home", panel: "Draw" };
        let float = |ws: &mut Workspace, panel: Panel, x: f32| {
            let space = FloatSpace::new(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 800.0)));
            assert!(reveal_panel(ws, panel).is_ok());
            let op: DockOperation<Panel> =
                serde_json::from_value(json!({ "operation": "float", "panel": panel, "rect": [x, 200.0, 260.0, 160.0] })).expect("float");
            assert!(DockCommand::UiDock(UiDock::Operation(op)).apply(ws, false, &space, permissions).is_ok());
            ws.layout.floating.iter().find(|w| w.contains(&panel)).map(|w| w.id).expect("floats")
        };
        let ribbon = float(&mut ws, draw, 300.0);
        let palette = float(&mut ws, Panel::QuickCalc, 700.0);
        assert!(ribbon_join_actions(&ws.layout, ribbon, palette).is_empty(), "a palette's window takes no ribbon panel");
        assert!(ribbon_join_actions(&ws.layout, ribbon, ribbon).is_empty());
        assert!(ribbon_snap_actions(&ws.layout, palette, RibbonEdge::Left).is_empty());
        assert!(!ribbon_snap_actions(&ws.layout, ribbon, RibbonEdge::Left).is_empty());
    }

    /// A torn-off panel's body as drawn in a window at rect: inset by a border, under a title bar.
    fn body_fit(rect: [f32; 4], needed: f32, min_w: f32) -> crate::ribbon::Fit {
        let [x, y, w, h] = rect;
        let body = egui::Rect::from_min_max(egui::pos2(x + 1.0, y + 30.0), egui::pos2(x + w - 1.0, y + h - 1.0));
        crate::ribbon::Fit { needed, body: body.height(), rect: body, min_w, seen: true }
    }

    /// Dragging a torn-off panel's window by its title bar moves it at the same size, left and up
    /// as well as right and down. It used to grow by every step of a drag to the left, its right
    /// edge staying put, and to keep that width (joined panels then took it on too).
    #[test]
    fn a_torn_off_panel_dragged_left_keeps_its_width() {
        let area = egui::Rect::from_min_size(egui::pos2(0.0, 200.0), egui::vec2(1800.0, 900.0));
        let start = [900.0, 400.0, 260.0, 120.0];
        let fit = body_fit(start, 89.0, 200.0);
        assert_eq!(fitted_ribbon_rect(start, start, &[fit], true, area), None, "it fits as it is");
        for (dx, dy) in [(-40.0, 0.0), (-300.0, 0.0), (40.0, 0.0), (0.0, -50.0), (-25.0, -25.0), (0.0, 30.0)] {
            let moved = [start[0] + dx, start[1] + dy, start[2], start[3]];
            assert_eq!(fitted_ribbon_rect(start, moved, &[fit], true, area), None, "moved by ({dx}, {dy}): no resize");
        }
        // A stack of three joined panels dragged left keeps its size too.
        let stack = [900.0, 400.0, 300.0, 400.0];
        let bodies: Vec<_> = (0..3)
            .map(|i| {
                let mut f = body_fit(stack, 89.0, 220.0);
                f.rect = egui::Rect::from_min_size(egui::pos2(901.0, 430.0 + 125.0 * i as f32), egui::vec2(298.0, 95.0));
                f
            })
            .collect();
        let moved = [700.0, 380.0, 300.0, 400.0];
        assert_eq!(fitted_ribbon_rect(stack, moved, &bodies, false, area), None);
    }

    /// A window too narrow for its widest column, or too short for its tools, still grows to fit,
    /// wherever it has just been moved.
    #[test]
    fn a_torn_off_panel_still_grows_to_fit_its_tools() {
        let area = egui::Rect::from_min_size(egui::pos2(0.0, 200.0), egui::vec2(1800.0, 900.0));
        let drawn = [900.0, 400.0, 150.0, 120.0];
        let fit = body_fit(drawn, 150.0, 200.0);
        let moved = [800.0, 400.0, 150.0, 120.0];
        let r = fitted_ribbon_rect(drawn, moved, &[fit], true, area).expect("a bigger window");
        assert_eq!((r[0], r[1]), (800.0, 400.0), "where it was moved to");
        assert!((r[2] - (200.0 + 2.0)).abs() < 1.0, "as wide as its widest column: {r:?}");
        assert!((r[3] - (120.0 + 150.0 - 89.0)).abs() < 1.0, "as tall as its tools: {r:?}");
    }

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
