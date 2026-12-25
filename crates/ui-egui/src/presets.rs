//! Drop-down presets: the lists of related tools that a ribbon split button and a Classic toolbar
//! flyout open. One catalogue serves both, so a tool offers the same choices wherever it stands.
//! Each list has a stable id (`circle`, `arc`, `trim` ...) by which toolbars and automation name it
//! (`flyout:circle` in a toolbar's commands, `ui.cui`).
//!
//! The first tool of a list is the one its button shows before anything is picked; a separator
//! (`-`) splits a list into groups.

use crate::icons::Icon;
use crate::ribbon::Tool;

/// A separator line between groups of a drop-down's entries.
pub(crate) const SEP: Tool = (Icon::Menu, "-", "");

/// One drop-down list.
pub struct Preset {
    /// Stable id, lower case (never translated or renamed: saved toolbars name it).
    pub id: &'static str,
    /// Its name in the Customize User Interface dialog (English; shown translated).
    pub name: &'static str,
    /// Its tools, separators included.
    pub(crate) tools: &'static [Tool],
}

impl Preset {
    /// The command ids of its tools, separators left out.
    pub fn commands(&self) -> impl Iterator<Item = &'static str> + '_ {
        self.tools.iter().map(|t| t.1).filter(|c| *c != SEP.1)
    }

    /// The tool a button over this list shows before anything is picked: its first.
    pub(crate) fn first(&self) -> Option<&'static Tool> {
        self.tools.iter().find(|t| t.1 != SEP.1)
    }

    /// The tool of this list that runs `cmd` (any case), if it has one.
    pub(crate) fn tool(&self, cmd: &str) -> Option<&'static Tool> {
        self.tools.iter().find(|t| t.1 != SEP.1 && t.1.eq_ignore_ascii_case(cmd))
    }
}

pub(crate) const CIRCLE_MORE: &[Tool] = &[
    (Icon::Circle, "circle", "Center, Radius"),
    (Icon::Circle, "circle.cd", "Center, Diameter"),
    SEP,
    (Icon::Circle, "circle.2p", "2-Point"),
    (Icon::Circle, "circle.3p", "3-Point"),
    SEP,
    (Icon::Circle, "circle.ttr", "Tan, Tan, Radius"),
    (Icon::Circle, "circle.ttt", "Tan, Tan, Tan"),
];
pub(crate) const ARC_MORE: &[Tool] = &[
    (Icon::Arc, "arc", "3-Point"),
    SEP,
    (Icon::Arc, "arc.sce", "Start, Center, End"),
    (Icon::Arc, "arc.sca", "Start, Center, Angle"),
    (Icon::Arc, "arc.scl", "Start, Center, Length"),
    SEP,
    (Icon::Arc, "arc.sea", "Start, End, Angle"),
    (Icon::Arc, "arc.sed", "Start, End, Direction"),
    (Icon::Arc, "arc.ser", "Start, End, Radius"),
    SEP,
    (Icon::Arc, "arc.cse", "Center, Start, End"),
    (Icon::Arc, "arc.csa", "Center, Start, Angle"),
    (Icon::Arc, "arc.csl", "Center, Start, Length"),
    SEP,
    (Icon::Arc, "arc.continue", "Continue"),
];
pub(crate) const RECT_MORE: &[Tool] = &[(Icon::Rectangle, "rectang", "Rectangle"), (Icon::Polygon, "polygon", "Polygon")];
pub(crate) const ELLIPSE_MORE: &[Tool] =
    &[(Icon::Ellipse, "ellipse", "Center"), (Icon::Ellipse, "ellipse.axis", "Axis, End"), (Icon::EllipseArc, "ellipse.arc", "Elliptical Arc")];
pub(crate) const SPLINE_MORE: &[Tool] = &[
    (Icon::Spline, "spline", "Spline Fit"),
    (Icon::SplineCv, "spline.cv", "Spline CV"),
    SEP,
    (Icon::Conic, "conic", "Conic"),
    (Icon::Tween, "tween", "Tween Curves"),
];
pub(crate) const HATCH_MORE: &[Tool] =
    &[(Icon::Hatch, "hatch", "Hatch"), (Icon::Gradient, "gradient", "Gradient"), (Icon::Boundary, "boundary", "Boundary")];
pub(crate) const REVCLOUD_MORE: &[Tool] = &[
    (Icon::RevCloud, "revcloud", "Rectangular Revision Cloud"),
    (Icon::RevCloudPolygonal, "revcloud.polygonal", "Polygonal Revision Cloud"),
    (Icon::RevCloudFreehand, "revcloud.freehand", "Freehand Revision Cloud"),
];
pub(crate) const TRIM_MORE: &[Tool] = &[(Icon::Trim, "trim", "Trim"), (Icon::Extend, "extend", "Extend")];
pub(crate) const FILLET_MORE: &[Tool] =
    &[(Icon::Fillet, "fillet", "Fillet"), (Icon::Chamfer, "chamfer", "Chamfer"), (Icon::Spline, "blend", "Blend Curves")];
pub(crate) const ARRAY_MORE: &[Tool] = &[
    (Icon::ArrayRect, "arrayrect", "Rectangular Array"),
    (Icon::Spline, "arraypath", "Path Array"),
    (Icon::ArrayPolar, "arraypolar", "Polar Array"),
];
pub(crate) const TEXT_MORE: &[Tool] = &[(Icon::MText, "mtext", "Multiline Text"), (Icon::Text, "text", "Single Line")];
pub(crate) const DIM_MORE: &[Tool] = &[
    (Icon::DimLinear, "dimlinear", "Linear"),
    (Icon::DimAligned, "dimaligned", "Aligned"),
    (Icon::DimAngular, "dimangular", "Angular"),
    (Icon::DimArc, "dimarc", "Arc Length"),
    (Icon::DimRadius, "dimradius", "Radius"),
    (Icon::DimDiameter, "dimdiameter", "Diameter"),
    (Icon::DimRadius, "dimjogged", "Jogged"),
    (Icon::DimOrdinate, "dimordinate", "Ordinate"),
];
pub(crate) const LEADER_MORE: &[Tool] = &[
    (Icon::MLeader, "mleader", "Multileader"),
    (Icon::AddLeader, "mleaderedit.add", "Add Leader"),
    (Icon::RemoveLeader, "mleaderedit.remove", "Remove Leader"),
    (Icon::AlignLeaders, "mleaderalign", "Align"),
    (Icon::MLeader, "mleadercollect", "Collect"),
];
pub(crate) const INSERT_MORE: &[Tool] = &[(Icon::Blocks, "blockspalette", "Blocks Palette"), (Icon::Insert, "insert", "Insert")];
pub(crate) const ATT_MORE: &[Tool] = &[
    (Icon::AttDef, "attedit", "Single"),
    (Icon::List, "battman", "Block Attribute Manager"),
    (Icon::Redo, "attsync", "Synchronize"),
    SEP,
    (Icon::AttOut, "attout", "Export Attributes"),
    (Icon::AttIn, "attin", "Import Attributes"),
];
pub(crate) const MEASURE_MORE: &[Tool] = &[
    (Icon::Distance, "dist", "Distance"),
    (Icon::DimRadius, "radius.measure", "Radius"),
    (Icon::DimAngular, "angle.measure", "Angle"),
    (Icon::Area, "area", "Area"),
    (Icon::AreaTotal, "areatotal", "Total Area and Length"),
    (Icon::Rectangle, "volume.measure", "Volume"),
];
pub(crate) const PASTE_MORE: &[Tool] = &[
    (Icon::Import, "pasteclip", "Paste"),
    (Icon::Blocks, "pasteblock", "Paste as Block"),
    (Icon::Import, "pasteorig", "Paste to Original Coordinates"),
];
pub(crate) const COPYCLIP_MORE: &[Tool] = &[(Icon::Copy, "copyclip", "Copy Clip"), (Icon::Copy, "copybase", "Copy with Base Point")];

#[cfg(feature = "solids")]
pub(crate) const VIEW_MORE: &[Tool] = &[
    (Icon::ViewTop, "vpoint.top", "Top"),
    (Icon::ViewTop, "vpoint.bottom", "Bottom"),
    (Icon::ViewRight, "vpoint.left", "Left"),
    (Icon::ViewRight, "vpoint.right", "Right"),
    (Icon::ViewFront, "vpoint.front", "Front"),
    (Icon::ViewFront, "vpoint.back", "Back"),
    SEP,
    (Icon::ViewIso, "vpoint.swiso", "SW Isometric"),
    (Icon::ViewIso, "vpoint.seiso", "SE Isometric"),
    (Icon::ViewIso, "vpoint.neiso", "NE Isometric"),
    (Icon::ViewIso, "vpoint.nwiso", "NW Isometric"),
];
#[cfg(feature = "solids")]
pub(crate) const STYLE_MORE: &[Tool] = &[
    (Icon::VisualStyle, "vscurrent.2dwireframe", "2D Wireframe"),
    (Icon::VisualStyle, "vscurrent.wireframe", "Wireframe"),
    (Icon::VisualStyle, "vscurrent.hidden", "Hidden"),
    (Icon::VisualStyle, "vscurrent.realistic", "Realistic"),
    (Icon::VisualStyle, "vscurrent.conceptual", "Conceptual"),
    (Icon::VisualStyle, "vscurrent.shaded", "Shaded"),
    (Icon::VisualStyle, "vscurrent.shadedwithedges", "Shaded with edges"),
    (Icon::VisualStyle, "vscurrent.shadesofgray", "Shades of Gray"),
    (Icon::VisualStyle, "vscurrent.xray", "X-Ray"),
];
#[cfg(feature = "solids")]
pub(crate) const PRIMITIVE_MORE: &[Tool] = &[
    (Icon::Box3d, "box", "Box"),
    (Icon::Cylinder, "cylinder", "Cylinder"),
    (Icon::Cone, "cone", "Cone"),
    (Icon::Sphere, "sphere", "Sphere"),
    (Icon::Wedge, "wedge", "Wedge"),
    (Icon::Torus, "torus", "Torus"),
];
#[cfg(feature = "solids")]
pub(crate) const SWEEP_MORE: &[Tool] =
    &[(Icon::Extrude, "extrude", "Extrude"), (Icon::Loft, "loft", "Loft"), (Icon::Revolve, "revolve", "Revolve"), (Icon::Sweep, "sweep", "Sweep")];
#[cfg(feature = "solids")]
pub(crate) const BOOLEAN_MORE: &[Tool] =
    &[(Icon::Union, "union", "Union"), (Icon::Subtract, "subtract", "Subtract"), (Icon::Intersect, "intersect", "Intersect")];

/// MText Justification: the nine attachment points (DXF group 71).
pub(crate) const ATTACH_MORE: &[Tool] = &[
    (Icon::Justification, "ui.mtext.attach.tl", "Top Left TL"),
    (Icon::Justification, "ui.mtext.attach.tc", "Top Center TC"),
    (Icon::Justification, "ui.mtext.attach.tr", "Top Right TR"),
    SEP,
    (Icon::Justification, "ui.mtext.attach.ml", "Middle Left ML"),
    (Icon::Justification, "ui.mtext.attach.mc", "Middle Center MC"),
    (Icon::Justification, "ui.mtext.attach.mr", "Middle Right MR"),
    SEP,
    (Icon::Justification, "ui.mtext.attach.bl", "Bottom Left BL"),
    (Icon::Justification, "ui.mtext.attach.bc", "Bottom Center BC"),
    (Icon::Justification, "ui.mtext.attach.br", "Bottom Right BR"),
];

/// Bullets and Numbering: off, numbered, lettered and bulleted lists.
pub(crate) const LIST_MORE: &[Tool] = &[
    (Icon::Bullets, "ui.mtext.list.off", "Off"),
    SEP,
    (Icon::Numbering, "ui.mtext.numbers", "Numbered list"),
    (Icon::Numbering, "ui.mtext.letters.lower", "Lettered Lowercase"),
    (Icon::Numbering, "ui.mtext.letters.upper", "Lettered Uppercase"),
    (Icon::Bullets, "ui.mtext.bullets", "Bulleted list"),
];

/// Line Spacing: the text's line spacing factor (DXF group 44), and the Paragraph dialog.
pub(crate) const SPACING_MORE: &[Tool] = &[
    (Icon::LineSpacing, "ui.mtext.spacing.1", "1.0x"),
    (Icon::LineSpacing, "ui.mtext.spacing.1.5", "1.5x"),
    (Icon::LineSpacing, "ui.mtext.spacing.2", "2.0x"),
    (Icon::LineSpacing, "ui.mtext.spacing.2.5", "2.5x"),
    SEP,
    (Icon::ParagraphDialog, "ui.mtext.paragraph", "More…"),
    (Icon::LineSpacing, "ui.mtext.spacing.clear", "Clear Paragraph Spacing"),
];

/// Columns: none, static or dynamic (DXF group 75), a column break, and the settings.
pub(crate) const COLUMNS_MORE: &[Tool] = &[
    (Icon::TextColumns, "ui.mtext.columns.none", "No Columns"),
    (Icon::TextColumns, "ui.mtext.columns.dynamic", "Dynamic Columns"),
    (Icon::TextColumns, "ui.mtext.columns.static", "Static Columns"),
    SEP,
    (Icon::TextColumns, "ui.mtext.columns.break", "Insert Column Break"),
    (Icon::TextColumns, "ui.mtext.columns.settings", "Column Settings…"),
];

/// Symbol: the symbols the Windows Text Editor offers, then any character (Other…).
pub(crate) const SYMBOL_MORE: &[Tool] = &[
    (Icon::Symbol, "ui.mtext.degree", "Degree"),
    (Icon::Symbol, "ui.mtext.plusminus", "Plus/minus"),
    (Icon::Symbol, "ui.mtext.diameter", "Diameter"),
    SEP,
    (Icon::Symbol, "ui.mtext.symbol.almostequal", "Almost Equal"),
    (Icon::Symbol, "ui.mtext.symbol.angle", "Angle"),
    (Icon::Symbol, "ui.mtext.symbol.boundary", "Boundary Line"),
    (Icon::Symbol, "ui.mtext.symbol.centerline", "Center Line"),
    (Icon::Symbol, "ui.mtext.symbol.delta", "Delta"),
    (Icon::Symbol, "ui.mtext.symbol.phase", "Electrical Phase"),
    (Icon::Symbol, "ui.mtext.symbol.flowline", "Flow Line"),
    (Icon::Symbol, "ui.mtext.symbol.identity", "Identity"),
    (Icon::Symbol, "ui.mtext.symbol.initiallength", "Initial Length"),
    (Icon::Symbol, "ui.mtext.symbol.monument", "Monument Line"),
    (Icon::Symbol, "ui.mtext.symbol.notequal", "Not Equal"),
    (Icon::Symbol, "ui.mtext.symbol.ohm", "Ohm"),
    (Icon::Symbol, "ui.mtext.symbol.omega", "Omega"),
    (Icon::Symbol, "ui.mtext.symbol.propertyline", "Property Line"),
    (Icon::Symbol, "ui.mtext.symbol.subscript2", "Subscript 2"),
    (Icon::Symbol, "ui.mtext.symbol.squared", "Squared"),
    (Icon::Symbol, "ui.mtext.symbol.cubed", "Cubed"),
    SEP,
    (Icon::Symbol, "ui.mtext.symbol.nbsp", "Non-breaking Space"),
    (Icon::Symbol, "ui.mtext.symbol.other", "Other…"),
];
const fn p(id: &'static str, name: &'static str, tools: &'static [Tool]) -> Preset {
    Preset { id, name, tools }
}

/// The catalogue, in the order the Customize User Interface dialog lists it.
const PRESETS: &[Preset] = &[
    p("circle", "Circle", CIRCLE_MORE),
    p("arc", "Arc", ARC_MORE),
    p("rectangle", "Rectangle", RECT_MORE),
    p("ellipse", "Ellipse", ELLIPSE_MORE),
    p("spline", "Spline", SPLINE_MORE),
    p("hatch", "Hatch", HATCH_MORE),
    p("revcloud", "Revision Cloud", REVCLOUD_MORE),
    p("trim", "Trim", TRIM_MORE),
    p("fillet", "Fillet", FILLET_MORE),
    p("array", "Array", ARRAY_MORE),
    p("text", "Text", TEXT_MORE),
    p("dimension", "Dimension", DIM_MORE),
    p("leader", "Multileader", LEADER_MORE),
    p("insert", "Insert", INSERT_MORE),
    p("attribute", "Edit Attributes", ATT_MORE),
    p("measure", "Measure", MEASURE_MORE),
    p("paste", "Paste", PASTE_MORE),
    p("copy", "Copy Clip", COPYCLIP_MORE),
    p("mtext-justification", "Justification", ATTACH_MORE),
    p("mtext-lists", "Bullets and Numbering", LIST_MORE),
    p("mtext-spacing", "Line Spacing", SPACING_MORE),
    p("mtext-columns", "Columns", COLUMNS_MORE),
    p("mtext-symbols", "Symbol", SYMBOL_MORE),
];

/// The 3D lists (built with solids).
#[cfg(feature = "solids")]
const SOLID_PRESETS: &[Preset] = &[
    p("views", "Views", VIEW_MORE),
    p("visualstyles", "Visual Styles", STYLE_MORE),
    p("primitives", "Primitive", PRIMITIVE_MORE),
    p("sweeps", "Extrude", SWEEP_MORE),
    p("booleans", "Boolean", BOOLEAN_MORE),
];
#[cfg(not(feature = "solids"))]
const SOLID_PRESETS: &[Preset] = &[];

/// Every preset, the 2D ones first.
pub fn all() -> impl Iterator<Item = &'static Preset> + Clone {
    PRESETS.iter().chain(SOLID_PRESETS)
}

/// The preset with id `id` (any case).
pub fn find(id: &str) -> Option<&'static Preset> {
    all().find(|p| p.id.eq_ignore_ascii_case(id.trim()))
}

/// The preset a ribbon split button's list is: the one with the same tools, in the same order.
#[cfg(test)]
pub(crate) fn of_list(tools: &[Tool]) -> Option<&'static Preset> {
    all().find(|p| p.tools.len() == tools.len() && p.tools.iter().zip(tools).all(|(a, b)| a.1 == b.1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique_lower_case_and_every_list_has_a_first_tool() {
        let mut seen = std::collections::HashSet::new();
        for p in all() {
            assert!(seen.insert(p.id), "two presets are {}", p.id);
            assert_eq!(p.id, p.id.to_ascii_lowercase());
            assert!(!p.id.contains(':') && !p.id.contains('/'), "{}: an id stands in `flyout:<id>` and picks' keys", p.id);
            assert!(p.first().is_some(), "{} has no tool", p.id);
            let key = crate::toolbars::MAX_NAME + 1 + p.id.chars().count();
            assert!(key <= crate::TOOLBAR_PICK_KEY_LEN, "{}: a pick on a toolbar with the longest name is read back", p.id);
            assert!(!p.name.is_empty());
            let cmds: Vec<&str> = p.commands().collect();
            let unique: std::collections::HashSet<&&str> = cmds.iter().collect();
            assert_eq!(unique.len(), cmds.len(), "{} lists a tool twice", p.id);
        }
        assert_eq!(find("Circle").map(|p| p.id), Some("circle"));
        assert!(find("nosuch").is_none());
        assert_eq!(find("trim").and_then(|p| p.tool("EXTEND")).map(|t| t.1), Some("extend"));
        assert_eq!(find("arc").and_then(Preset::first).map(|t| t.1), Some("arc"), "a separator is never first");
    }

    /// Every tool in the catalogue is a command DraftCraft has.
    #[test]
    fn every_preset_tool_is_a_command() {
        for p in all() {
            for c in p.commands() {
                assert!(draftcraft_engine::find_command(c).is_some() || crate::menus::is_ui_command(c), "{}: {c}", p.id);
            }
        }
    }

    /// Each ribbon list is a preset of the catalogue, so a toolbar flyout over it offers the same.
    #[test]
    fn the_ribbon_lists_are_in_the_catalogue() {
        assert_eq!(of_list(CIRCLE_MORE).map(|p| p.id), Some("circle"));
        assert_eq!(of_list(TRIM_MORE).map(|p| p.id), Some("trim"));
        assert!(of_list(&[(Icon::Line, "line", "Line")]).is_none());
    }
}
