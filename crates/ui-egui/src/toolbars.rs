//! The Classic workspace's docked toolbars: Standard and Layers and Properties across the top,
//! Draw (outer) and Object Snap (inner) down the left, and down the right the Modify toolbar at
//! the window's edge with the palette launcher inside it, beside the Properties palette.
//!
//! Every button runs an existing command and shows the same icon the ribbon shows for it
//! ([`crate::ribbon::icon_for`]): the workspace modes differ in their bars and colours only. The
//! Object Snap buttons type a one-shot snap override at the current point prompt (and show the
//! marker the drawing area shows for that snap). Every button's tooltip gives its name, a
//! one-line description and the command it runs.
//!
//! The user chooses which toolbars show, where each docks (top, left or right; on a side, the
//! first toolbar in the list is the one at the window's edge) and which commands it holds, from
//! the Customize User Interface dialog or `ui.cui {toolbars}`; saved workspaces keep them.
//!
//! Sizes (points, at 100 %): a toolbar row is [`ROW_H`] (28) high, a vertical toolbar
//! [`COLUMN_W`] (32) wide; a button is [`BUTTON`] (24) square with a 16-point icon and 4 points
//! of padding; a separator takes [`SEPARATOR`] (6).

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::CadApp;
use crate::docking::Panel;
use crate::icons::{self, Icon};
use crate::theme::Tokens;

/// The toolbar that shows the layer, colour, linetype and lineweight lists before its buttons.
pub const PROPERTIES: &str = "Layers and Properties";
/// A separator between two groups of buttons, in a toolbar's `commands`.
pub const SEPARATOR_ID: &str = "-";
/// Most toolbars, and most commands on one.
const MAX_TOOLBARS: usize = 20;
const MAX_COMMANDS: usize = 48;
const MAX_NAME: usize = 60;
/// A button's side, its icon's padding, a separator's thickness.
pub const BUTTON: f32 = 24.0;
const ICON_PAD: f32 = 4.0;
pub const SEPARATOR: f32 = 6.0;
/// A top toolbar row's height and a side toolbar's width.
pub const ROW_H: f32 = 28.0;
pub const COLUMN_W: f32 = 32.0;

/// Where a toolbar docks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Dock {
    #[default]
    Top,
    Left,
    Right,
}

impl Dock {
    pub const ALL: [Dock; 3] = [Dock::Top, Dock::Left, Dock::Right];

    pub fn as_str(self) -> &'static str {
        match self {
            Dock::Top => "top",
            Dock::Left => "left",
            Dock::Right => "right",
        }
    }

    pub fn parse(s: &str) -> Option<Dock> {
        Dock::ALL.into_iter().find(|d| d.as_str().eq_ignore_ascii_case(s.trim()))
    }

    fn label(self) -> &'static str {
        match self {
            Dock::Top => crate::tl!("Top"),
            Dock::Left => crate::tl!("Left"),
            Dock::Right => crate::tl!("Right"),
        }
    }
}

/// One toolbar.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Toolbar {
    pub name: String,
    pub dock: Dock,
    pub visible: bool,
    /// Command ids (or snap overrides such as `_endp`), in order; `-` is a separator.
    pub commands: Vec<String>,
}

impl Default for Toolbar {
    fn default() -> Self {
        Toolbar { name: String::new(), dock: Dock::Top, visible: true, commands: Vec::new() }
    }
}

fn bar(name: &str, dock: Dock, visible: bool, commands: &[&str]) -> Toolbar {
    Toolbar { name: name.into(), dock, visible, commands: commands.iter().map(|c| c.to_string()).collect() }
}

/// The standard toolbars. On each side the first one listed docks at the window's edge: Draw
/// outside Object Snap on the left, Modify outside the palette launcher on the right.
pub fn standard() -> Vec<Toolbar> {
    vec![
        bar(
            "Standard",
            Dock::Top,
            true,
            &["new", "open", "qsave", "-", "plot", "-", "u", "redo", "-", "cutclip", "copyclip", "pasteclip", "matchprop"],
        ),
        bar(PROPERTIES, Dock::Top, true, &["layer"]),
        bar(
            "Draw",
            Dock::Left,
            true,
            &[
                "line",
                "xline",
                "polygon",
                "rectang",
                "pline",
                "-",
                "arc",
                "circle",
                "ellipse",
                "ellipse.arc",
                "-",
                "point.multiple",
                "spline",
                "spline.cv",
                "helix",
                "centerline",
                "-",
                "hatch",
                "block",
                "region",
                "-",
                "mtext",
                "text",
                "-",
                "revcloud",
                "revcloud.polygonal",
                "revcloud.freehand",
                "wipeout",
            ],
        ),
        bar(
            "Object Snap",
            Dock::Left,
            true,
            &[
                "_from", "_tt", "-", "_app", "_int", "_endp", "_ext", "_mid", "-", "_cen", "_gcen", "_qua", "_tan", "-", "_ins", "_nod", "_par",
                "_per", "-", "_nea", "_non", "-", "osnap",
            ],
        ),
        bar(
            "Modify",
            Dock::Right,
            true,
            &[
                "erase",
                "overkill",
                "-",
                "copy",
                "ncopy",
                "mirror",
                "move",
                "offset",
                "array",
                "rotate",
                "scale",
                "stretch",
                "lengthen",
                "-",
                "chamfer",
                "fillet",
                "-",
                "breakatpoint",
                "break",
                "join",
                "-",
                "extend",
                "trim",
                "explode",
                "-",
                "hatchedit",
                "draworder",
                "pedit",
                "splinedit",
            ],
        ),
        bar(
            "Palettes",
            Dock::Right,
            true,
            &["properties", "ui.panel.layers", "blockspalette", "toolpalettes", "adcenter", "sheetset", "ui.panel.quickcalc"],
        ),
        bar("Dimension", Dock::Top, false, &["dimlinear", "dimaligned", "dimangular", "dimradius", "dimdiameter"]),
    ]
}

/// The one-shot object snap overrides a toolbar can hold: (id typed at the prompt, snap mode
/// bit, name). `_from`, `_tt` and `_non` have no mode of their own.
const SNAPS: &[(&str, Option<u32>, &str)] = {
    use draftcraft_engine::snap::mode;
    &[
        ("_from", None, "From"),
        ("_tt", None, "Temporary track point"),
        ("_app", Some(mode::APP), "Apparent Intersection"),
        ("_int", Some(mode::INT), "Intersection"),
        ("_endp", Some(mode::END), "Endpoint"),
        ("_ext", Some(mode::EXT), "Extension"),
        ("_mid", Some(mode::MID), "Midpoint"),
        ("_cen", Some(mode::CEN), "Center"),
        ("_gcen", Some(mode::GCEN), "Geometric Center"),
        ("_qua", Some(mode::QUA), "Quadrant"),
        ("_tan", Some(mode::TAN), "Tangent"),
        ("_ins", Some(mode::INS), "Insertion"),
        ("_nod", Some(mode::NOD), "Node"),
        ("_par", Some(mode::PAR), "Parallel"),
        ("_per", Some(mode::PER), "Perpendicular"),
        ("_nea", Some(mode::NEA), "Nearest"),
        ("_non", None, "None"),
    ]
};

/// The palette a launcher button opens (and, when it is open, closes).
fn palette_of(cmd: &str) -> Option<Panel> {
    Some(match cmd {
        "properties" | "ui.panel.properties" => Panel::Properties,
        "ui.panel.layers" => Panel::Layers,
        "blockspalette" | "ui.panel.blocks" => Panel::Blocks,
        "toolpalettes" => Panel::ToolPalettes,
        "adcenter" => Panel::DesignCenter,
        "sheetset" => Panel::SheetSet,
        "ui.panel.quickcalc" | "ui.toggle.quickcalc" => Panel::QuickCalc,
        _ => return None,
    })
}

/// A button's one-line description, for its tooltip.
pub fn description(cmd: &str) -> Option<&'static str> {
    Some(match cmd {
        // Standard
        "new" => "Starts a new drawing",
        "open" => "Opens a drawing",
        "qsave" => "Saves the drawing",
        "plot" => "Prints or plots the drawing",
        "u" => "Undoes the last action",
        "redo" => "Redoes the last undone action",
        "cutclip" => "Cuts objects to the clipboard",
        "copyclip" => "Copies objects to the clipboard",
        "pasteclip" => "Pastes from the clipboard",
        "matchprop" => "Copies properties from one object to others",
        "layer" => "Manages layers",
        // Draw
        "line" => "Draws straight line segments",
        "xline" => "Draws a line of infinite length",
        "polygon" => "Draws a regular polygon",
        "rectang" => "Draws a rectangle",
        "pline" => "Draws connected lines and arcs as one object",
        "arc" => "Draws an arc",
        "circle" => "Draws a circle",
        "ellipse" => "Draws an ellipse",
        "ellipse.arc" => "Draws an elliptical arc",
        "point" | "point.multiple" => "Places point objects",
        "spline" => "Draws a smooth curve through fit points",
        "spline.cv" => "Draws a smooth curve from control vertices",
        "helix" => "Draws a spiral",
        "centerline" => "Draws a centerline between two lines",
        "hatch" => "Fills an area with a pattern or a fill",
        "block" => "Makes a block from objects",
        "region" => "Turns closed shapes into regions",
        "mtext" => "Writes multiline text",
        "text" => "Writes single-line text",
        "revcloud" => "Draws a revision cloud",
        "revcloud.polygonal" => "Draws a polygonal revision cloud",
        "revcloud.freehand" => "Draws a freehand revision cloud",
        "wipeout" => "Covers objects with a blank area",
        // Object Snap
        "_from" => "Locates a point at an offset from a base point",
        "_tt" => "Tracks from a temporary point",
        "_app" => "Snaps to where two objects appear to cross",
        "_int" => "Snaps to where two objects cross",
        "_endp" => "Snaps to the closest endpoint",
        "_ext" => "Snaps along the extension of a line or arc",
        "_mid" => "Snaps to the midpoint",
        "_cen" => "Snaps to the center of an arc, circle or ellipse",
        "_gcen" => "Snaps to the centroid of a closed polyline",
        "_qua" => "Snaps to a quadrant point",
        "_tan" => "Snaps to a tangent point",
        "_ins" => "Snaps to the insertion point of a block or text",
        "_nod" => "Snaps to a point object",
        "_par" => "Snaps parallel to a line",
        "_per" => "Snaps perpendicular to an object",
        "_nea" => "Snaps to the nearest point on an object",
        "_non" => "No object snap for the next point",
        "osnap" => "Sets the running object snaps",
        // Modify
        "erase" => "Removes objects from the drawing",
        "overkill" => "Deletes duplicate and overlapping objects",
        "copy" => "Copies objects",
        "ncopy" => "Copies objects nested in blocks and references",
        "mirror" => "Makes a mirrored copy of objects",
        "move" => "Moves objects",
        "offset" => "Makes a parallel copy at a distance",
        "array" => "Copies objects in a pattern",
        "rotate" => "Rotates objects around a base point",
        "scale" => "Enlarges or reduces objects",
        "stretch" => "Stretches objects crossed by a window",
        "lengthen" => "Changes the length of lines and arcs",
        "chamfer" => "Bevels the corner between two lines",
        "fillet" => "Rounds the corner between two objects",
        "breakatpoint" => "Splits an object at a point",
        "break" => "Removes part of an object between two points",
        "join" => "Joins objects into one",
        "extend" => "Extends objects to meet others",
        "trim" => "Trims objects at cutting edges",
        "explode" => "Breaks a compound object into its parts",
        "hatchedit" => "Edits a hatch or a fill",
        "draworder" => "Changes which objects show in front",
        "pedit" => "Edits polylines",
        "splinedit" => "Edits a spline",
        // Palettes
        "properties" | "ui.panel.properties" => "Shows and edits object properties",
        "ui.panel.layers" => "Shows the Layers palette",
        "blockspalette" | "ui.panel.blocks" => "Inserts blocks from a palette",
        "toolpalettes" => "Shows the tool palettes",
        "adcenter" => "Browses drawings for content",
        "sheetset" => "Manages sheet sets",
        "ui.panel.quickcalc" | "ui.toggle.quickcalc" => "Calculates values",
        // Dimension
        "dimlinear" => "Dimensions a horizontal or vertical distance",
        "dimaligned" => "Dimensions a distance along its direction",
        "dimangular" => "Dimensions an angle",
        "dimradius" => "Dimensions a radius",
        "dimdiameter" => "Dimensions a diameter",
        _ => return None,
    })
}

/// What a button's tooltip names as its command, typed at the command line: AUTOCAD's name in
/// capitals (`ENDP` for a snap override); `None` for an interface-only command with no typed name.
pub fn typed_command(cmd: &str) -> Option<String> {
    if let Some(s) = cmd.strip_prefix('_') {
        return Some(s.to_ascii_uppercase());
    }
    match cmd {
        "ui.panel.quickcalc" | "ui.toggle.quickcalc" => return Some("QUICKCALC".into()),
        "ui.panel.properties" => return Some("PROPERTIES".into()),
        "ui.panel.blocks" => return Some("BLOCKSPALETTE".into()),
        _ => {}
    }
    if cmd.starts_with("ui.") {
        return None;
    }
    Some(cmd.split('.').next().unwrap_or(cmd).to_ascii_uppercase())
}

/// A button's name (in English; shown translated).
pub fn name(cmd: &str) -> String {
    if let Some((_, _, n)) = SNAPS.iter().find(|(id, _, _)| *id == cmd) {
        return (*n).to_string();
    }
    // Where a command's own label only makes sense inside its menu (Draw ▸ Revision Cloud ▸
    // Rectangular), the button says what it does.
    let own = match cmd {
        "osnap" => "Object Snap Settings",
        "block" => "Create Block",
        "spline.cv" => "Spline CV",
        "revcloud" => "Rectangular Revision Cloud",
        "revcloud.polygonal" => "Polygonal Revision Cloud",
        "revcloud.freehand" => "Freehand Revision Cloud",
        "pedit" => "Edit Polyline",
        "splinedit" => "Edit Spline",
        "ui.panel.layers" => "Layers Palette",
        _ => "",
    };
    if !own.is_empty() {
        return own.to_string();
    }
    if let Some((_, label, _, _)) = crate::menus::UI_COMMANDS.iter().find(|c| c.0 == cmd) {
        return (*label).to_string();
    }
    draftcraft_engine::find_command(cmd).map_or_else(|| cmd.to_string(), |c| c.label.trim_end_matches("...").to_string())
}

/// A button's tooltip: its name, its one-line description and the command it runs.
pub fn tooltip(cmd: &str) -> String {
    let mut s = crate::i18n::t(&name(cmd)).to_string();
    if let Some(d) = description(cmd) {
        s.push('\n');
        s.push_str(crate::i18n::t(d));
    }
    if let Some(c) = typed_command(cmd) {
        s.push('\n');
        s.push_str(&c);
    }
    s
}

/// Whether `id` can stand on a toolbar: a command, a UI command, a snap override or a separator.
pub fn known(id: &str) -> bool {
    id == SEPARATOR_ID || SNAPS.iter().any(|(s, _, _)| *s == id) || draftcraft_engine::find_command(id).is_some() || crate::menus::is_ui_command(id)
}

/// The icon a toolbar shows for `cmd`: the ribbon's (or its Quick Access Toolbar's) icon for it,
/// else for the command it is a variant of (`revcloud` for `revcloud.freehand`), else the palette's.
pub fn icon(cmd: &str) -> Option<Icon> {
    // The variants with an icon of their own (the ribbon's drop-downs use the same ones).
    let own = match cmd {
        "revcloud.polygonal" => Some(Icon::RevCloudPolygonal),
        "revcloud.freehand" => Some(Icon::RevCloudFreehand),
        "helix" => Some(Icon::Helix),
        "centerline" => Some(Icon::Centerline),
        "_from" => Some(Icon::SnapFrom),
        "_tt" => Some(Icon::SnapTrack),
        "_non" => Some(Icon::SnapNone),
        _ => None,
    };
    own.or_else(|| crate::ribbon::icon_for(cmd))
        .or_else(|| cmd.split_once('.').and_then(|(base, _)| crate::ribbon::icon_for(base)))
        .or_else(|| palette_of(cmd).and_then(Panel::icon))
        .or(match cmd {
            "osnap" => Some(Icon::Osnap),
            // The icons the ribbon's drop-downs and the Tool Sets give these commands.
            "layer" => Some(Icon::LayerProps),
            "xline" => Some(Icon::XLine),
            "point" | "point.multiple" => Some(Icon::Point),
            "splinedit" => Some(Icon::EditSpline),
            "region" => Some(Icon::Region),
            "array" => Some(Icon::ArrayRect),
            "lengthen" => Some(Icon::Lengthen),
            "break" => Some(Icon::Break),
            "breakatpoint" => Some(Icon::BreakAtPoint),
            "join" => Some(Icon::Join),
            "hatchedit" => Some(Icon::Hatch),
            "draworder" => Some(Icon::MoveTop),
            "pedit" => Some(Icon::EditPolyline),
            "ncopy" => Some(Icon::CopyNested),
            _ => None,
        })
}

/// The toolbars in use: the user's, or the standard ones.
pub fn toolbars(app: &CadApp) -> Vec<Toolbar> {
    app.ui.toolbars.clone().unwrap_or_else(standard)
}

/// The toolbars as the JSON forms report them.
pub fn current(app: &CadApp) -> Value {
    json!(toolbars(app))
}

fn clip(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).take(MAX_NAME).collect::<String>().trim().to_string()
}

/// Apply the fields of `v` (a toolbar object) to `t`.
fn patch(t: &mut Toolbar, v: &Value) -> Result<(), String> {
    let o = v.as_object().ok_or("a toolbar is an object {name, dock, visible, commands}")?;
    if let Some(n) = o.get("name") {
        let n = clip(n.as_str().ok_or("a toolbar's `name` is text")?);
        if n.is_empty() {
            return Err("a toolbar needs a name".into());
        }
        t.name = n;
    }
    if let Some(d) = o.get("dock") {
        t.dock = d.as_str().and_then(Dock::parse).ok_or("`dock` is top, left or right")?;
    }
    if let Some(s) = o.get("visible") {
        t.visible = s.as_bool().ok_or("`visible` is true or false")?;
    }
    if let Some(c) = o.get("commands") {
        let a = c.as_array().ok_or("`commands` lists command ids")?;
        if a.len() > MAX_COMMANDS {
            return Err(format!("at most {MAX_COMMANDS} commands on a toolbar"));
        }
        let mut ids = Vec::new();
        for v in a {
            let id = v.as_str().map(|x| x.trim().to_ascii_lowercase()).ok_or("`commands` lists command ids")?;
            if !known(&id) {
                return Err(format!("unknown command \"{id}\""));
            }
            ids.push(id);
        }
        t.commands = ids;
    }
    Ok(())
}

/// Parse `ui.cui`'s `toolbars`: `null` (the standard ones), a list (replaces them all) or an
/// object keyed by toolbar name (changes those, adding a new name; a name set to `null` removes
/// that toolbar). Nothing changes here.
pub fn parse(app: &CadApp, v: &Value) -> Result<Option<Vec<Toolbar>>, String> {
    let out = match v {
        Value::Null => return Ok(None),
        Value::Array(a) => {
            if a.len() > MAX_TOOLBARS {
                return Err(format!("at most {MAX_TOOLBARS} toolbars"));
            }
            let mut out: Vec<Toolbar> = Vec::new();
            for item in a {
                let mut t = Toolbar::default();
                patch(&mut t, item)?;
                if t.name.is_empty() {
                    return Err("a toolbar needs a name".into());
                }
                if out.iter().any(|o| o.name.eq_ignore_ascii_case(&t.name)) {
                    return Err(format!("two toolbars are named \"{}\"", t.name));
                }
                out.push(t);
            }
            out
        }
        Value::Object(m) => {
            if m.len() > MAX_TOOLBARS {
                return Err(format!("at most {MAX_TOOLBARS} toolbars"));
            }
            let mut out = toolbars(app);
            for (name, fields) in m {
                let name = clip(name);
                if fields.is_null() {
                    out.retain(|t| !t.name.eq_ignore_ascii_case(&name));
                    continue;
                }
                match out.iter_mut().find(|t| t.name.eq_ignore_ascii_case(&name)) {
                    Some(t) => patch(t, fields)?,
                    None => {
                        if out.len() >= MAX_TOOLBARS {
                            return Err(format!("at most {MAX_TOOLBARS} toolbars"));
                        }
                        if name.is_empty() {
                            return Err("a toolbar needs a name".into());
                        }
                        let mut t = Toolbar { name, ..Toolbar::default() };
                        patch(&mut t, fields)?;
                        out.push(t);
                    }
                }
            }
            out
        }
        _ => return Err("`toolbars` is a list of toolbars, an object keyed by toolbar name, or null".into()),
    };
    // Its layer and property lists need a row: it docks at the top only.
    if out.iter().any(|t| t.name.eq_ignore_ascii_case(PROPERTIES) && t.dock != Dock::Top) {
        return Err(format!("\"{PROPERTIES}\" docks at the top only"));
    }
    Ok(Some(out))
}

/// Paint `cmd`'s symbol in `r`: a snap override's marker (the one the drawing area shows), else
/// the icon (the ribbon's), else the command's name, shrunk to fit.
fn paint_symbol(ui: &egui::Ui, r: egui::Rect, cmd: &str) {
    let t = Tokens::get();
    let p = ui.painter();
    if let Some((_, Some(m), _)) = SNAPS.iter().find(|(s, _, _)| *s == cmd) {
        crate::ui_kit::snap_symbol(p, r.center(), *m, r.width() * 0.32, egui::Stroke::new(1.4, t.icon_accent));
        return;
    }
    match icon(cmd) {
        Some(i) => icons::paint(p, r, i, false),
        None => {
            // Never cut short: the whole name, at the size that fits the button.
            let word = name(cmd);
            let g = p.layout_no_wrap(word.clone(), egui::FontId::proportional(8.5), t.icon);
            let size = if g.size().x > r.width() { (8.5 * r.width() / g.size().x).max(4.0) } else { 8.5 };
            p.text(r.center(), egui::Align2::CENTER_CENTER, word, egui::FontId::proportional(size), t.icon);
        }
    }
}

/// One toolbar button; `active` draws it pressed (an open palette's launcher). Returns the click.
fn button(ui: &mut egui::Ui, cmd: &str, active: bool) -> bool {
    let t = Tokens::get();
    let (r, resp) = ui.allocate_exact_size(egui::vec2(BUTTON, BUTTON), egui::Sense::click());
    if active {
        ui.painter().rect_filled(r, 2.0, t.select_bg.gamma_multiply(0.6));
        ui.painter().rect_stroke(r, 2.0, egui::Stroke::new(1.0, t.accent), egui::StrokeKind::Inside);
    } else if resp.is_pointer_button_down_on() {
        ui.painter().rect_filled(r, 2.0, t.tab_active);
    } else if resp.hovered() {
        ui.painter().rect_filled(r, 2.0, t.control_hover);
    }
    paint_symbol(ui, r.shrink(ICON_PAD), cmd);
    let label = crate::i18n::t(&name(cmd)).to_string();
    icons::describe_control(ui, &resp, &label, active.then_some(true), false);
    resp.on_hover_text(tooltip(cmd)).clicked()
}

/// A separator line across a toolbar (`vertical`: the toolbar runs top to bottom).
fn separator(ui: &mut egui::Ui, vertical: bool) {
    let t = Tokens::get();
    let size = if vertical { egui::vec2(BUTTON, SEPARATOR) } else { egui::vec2(SEPARATOR, BUTTON) };
    let (r, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let c = r.center();
    let stroke = egui::Stroke::new(1.0, t.border);
    if vertical {
        ui.painter().line_segment([egui::pos2(r.left() + 2.0, c.y), egui::pos2(r.right() - 2.0, c.y)], stroke);
    } else {
        ui.painter().line_segment([egui::pos2(c.x, r.top() + 2.0), egui::pos2(c.x, r.bottom() - 2.0)], stroke);
    }
}

/// A toolbar's grip: dots at its start.
fn grip(ui: &mut egui::Ui, vertical: bool) {
    let t = Tokens::get();
    let size = if vertical { egui::vec2(BUTTON, SEPARATOR) } else { egui::vec2(SEPARATOR, BUTTON) };
    let (r, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    for k in -2..=2 {
        let d = k as f32 * 3.0;
        let at = if vertical { egui::pos2(r.center().x + d, r.center().y) } else { egui::pos2(r.center().x, r.center().y + d) };
        ui.painter().circle_filled(at, 0.8, t.text_faint);
    }
}

/// The buttons of `b` (separators included), in `ui`'s direction. The command a click asks for
/// lands in `clicked`.
fn buttons(app: &CadApp, ui: &mut egui::Ui, b: &Toolbar, vertical: bool, clicked: &mut Option<String>) {
    grip(ui, vertical);
    for c in &b.commands {
        if c == SEPARATOR_ID {
            separator(ui, vertical);
            continue;
        }
        let active = palette_of(c).is_some_and(|p| crate::docking::is_open(app, p));
        if button(ui, c, active) {
            *clicked = Some(c.clone());
        }
    }
}

/// Run what a toolbar button asks for: a snap override is typed at the point prompt, a palette
/// launcher closes its palette when it is open, anything else runs as from a menu.
pub fn activate(app: &mut CadApp, cmd: &str) {
    if SNAPS.iter().any(|(s, _, _)| *s == cmd) {
        let at_point = app.session.current_prompt().is_some_and(|p| draftcraft_engine::pointmod::accepts(&p));
        if at_point {
            app.cmdline(cmd);
        } else {
            app.set_status(crate::i18n::t("Object snap overrides work at a point prompt").to_string());
        }
        return;
    }
    if let Some(p) = palette_of(cmd)
        && crate::docking::is_open(app, p)
    {
        if let Err(e) = app.run("ui.dock", json!({ "operation": "close", "panel": p.id() })) {
            app.set_status(e);
        }
        return;
    }
    crate::menus::activate(app, cmd);
}

/// Draw the visible toolbars docked at the top, left and right (Classic only); run the
/// command a button asks for once they are drawn.
pub fn show(app: &mut CadApp, ui: &mut egui::Ui) {
    if !crate::workspaces::shows_toolbars(app) {
        return;
    }
    let t = Tokens::get();
    let bars = toolbars(app);
    let mut clicked: Option<String> = None;
    let frame = egui::Frame::NONE.fill(t.chrome).inner_margin(egui::Margin::symmetric(2, 2));
    // Top: one row per toolbar, as docked toolbars stack.
    for (i, b) in bars.iter().filter(|b| b.visible && b.dock == Dock::Top).enumerate() {
        egui::Panel::top(egui::Id::unique(("dc_toolbar_top", i))).exact_size(ROW_H).frame(frame).show(ui, |ui| {
            // Right to left, a row starts at the right (the Layers and Properties lists reflect
            // themselves inside their rect).
            let layout = if ui.style().right_to_left {
                egui::Layout::right_to_left(egui::Align::Center)
            } else {
                egui::Layout::left_to_right(egui::Align::Center)
            };
            ui.with_layout(layout, |ui| {
                ui.spacing_mut().item_spacing = egui::vec2(1.0, 0.0);
                if b.name == PROPERTIES {
                    grip(ui, false);
                    let (r, _) = ui.allocate_exact_size(egui::vec2(crate::ribbon::PROPERTY_LISTS_W, BUTTON), egui::Sense::hover());
                    crate::ribbon::property_lists(app, ui, r);
                    ui.add_space(4.0);
                    for c in &b.commands {
                        if c != SEPARATOR_ID && button(ui, c, false) {
                            clicked = Some(c.clone());
                        }
                    }
                } else {
                    buttons(app, ui, b, false, &mut clicked);
                }
            });
        });
    }
    // Sides: one column per toolbar, the first listed at the window's edge. Left and right name
    // the start and end sides, as the palettes' docks do: right to left (Arabic, Hebrew) the
    // Draw toolbar is at the right and Modify, beside the Properties palette, at the left.
    let rtl = ui.style().right_to_left;
    for dock in [Dock::Left, Dock::Right] {
        for (i, b) in bars.iter().filter(|b| b.visible && b.dock == dock && b.name != PROPERTIES).enumerate() {
            let id = egui::Id::unique(("dc_toolbar_side", dock.as_str(), i));
            let panel = if (dock == Dock::Left) != rtl { egui::Panel::left(id) } else { egui::Panel::right(id) };
            panel.exact_size(COLUMN_W).resizable(false).frame(egui::Frame::NONE.fill(t.chrome).inner_margin(egui::Margin::symmetric(4, 2))).show(
                ui,
                |ui| {
                    egui::ScrollArea::vertical().id_salt(id).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(
                        ui,
                        |ui| {
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing = egui::vec2(0.0, 1.0);
                                buttons(app, ui, b, true, &mut clicked);
                            });
                        },
                    );
                },
            );
        }
    }
    if let Some(c) = clicked {
        activate(app, &c);
    }
}

/// The Toolbars part of the Customize User Interface dialog: show, dock, edit the commands and
/// reset. `edit` holds the comma-separated commands typed for the selected toolbar.
pub fn cui_section(app: &CadApp, ui: &mut egui::Ui, edit: &mut String, todo: &mut Vec<(&'static str, Value)>) {
    ui.strong(crate::tl!("Toolbars (Classic)"));
    let bars = toolbars(app);
    let sel_key = egui::Id::unique("cui-toolbar-selected");
    let mut selected: Option<String> = ui.data(|d| d.get_temp(sel_key));
    egui::Grid::new("cui-toolbars").num_columns(3).show(ui, |ui| {
        for b in &bars {
            let mut shown = b.visible;
            if ui.checkbox(&mut shown, crate::i18n::t(&b.name)).changed() {
                todo.push(("ui.cui", json!({ "toolbars": { b.name.clone(): { "visible": shown } } })));
            }
            let mut dock = b.dock;
            if b.name.eq_ignore_ascii_case(PROPERTIES) {
                // Its lists need a row: top only.
                ui.label(Dock::Top.label());
            } else {
                craft_ui::ComboBox::from_id_salt(("cui-dock", &b.name)).selected_text(dock.label()).show_ui(ui, |ui| {
                    for d in Dock::ALL {
                        ui.selectable_value(&mut dock, d, d.label());
                    }
                });
            }
            if dock != b.dock {
                todo.push(("ui.cui", json!({ "toolbars": { b.name.clone(): { "dock": dock.as_str() } } })));
            }
            if ui.selectable_label(selected.as_deref() == Some(&b.name), crate::tl!("Commands")).clicked() {
                *edit = b.commands.join(", ");
                selected = Some(b.name.clone());
            }
            ui.end_row();
        }
    });
    if let Some(name) = &selected {
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(edit).hint_text(crate::tl!("Commands")).desired_width(320.0));
            if ui.button(crate::tl!("Apply")).clicked() {
                let ids: Vec<String> = edit.split(',').map(|s| s.trim().to_ascii_lowercase()).filter(|s| !s.is_empty()).collect();
                todo.push(("ui.cui", json!({ "toolbars": { name.clone(): { "commands": ids } } })));
            }
        });
        ui.label(egui::RichText::new(crate::tl!("Command names separated by commas; - is a separator.")).small().weak());
    }
    if ui.button(crate::tl!("Reset Toolbars")).clicked() {
        todo.push(("ui.cui", json!({ "toolbars": null })));
    }
    ui.data_mut(|d| match selected {
        Some(s) => {
            d.insert_temp(sel_key, s);
        }
        None => {
            d.remove::<String>(sel_key);
        }
    });
}
