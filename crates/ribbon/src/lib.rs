//! DraftCraft's ribbon arrangement as data: which tabs exist, which panels they hold, and
//! which commands their buttons start.
//!
//! Moved out of `crates/ui-egui/src/ribbon.rs` (SER-D1, the SerenityOS port) so a second frontend
//! can show the same ribbon without depending on egui: the egui frontend re-exports these names
//! and keeps the layout code, and `draftcraft-serenity-gui` reads the same `TABS`, `QAT` and
//! `APP_MENU` tables. Nothing here knows how to draw; `Icon` names an icon, and each frontend has
//! its own painter for it.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![forbid(unsafe_code)]

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Icon {
    New,
    Open,
    Save,
    SaveAs,
    Undo,
    Redo,
    Plot,
    Publish,
    PageSetup,
    Preview,
    Import,
    Export,
    Attach,
    Pdf,
    Share,
    ZoomWindow,
    Pan,
    Orbit,
    ZoomExtents,
    Properties,
    Blocks,
    Layers,
    Help,
    Line,
    Polyline,
    Circle,
    Arc,
    Rectangle,
    Polygon,
    Ellipse,
    Spline,
    Conic,
    Point,
    XLine,
    Ray,
    Donut,
    RevCloud,
    Hatch,
    Gradient,
    Boundary,
    Region,
    Wipeout,
    Table,
    Text,
    MText,
    /// FIELD: a line of text with a shaded field in it.
    Field,
    /// A layout viewport (MVIEW): a sheet with a window onto the model.
    Viewport,
    /// A new layout: a sheet with a plus.
    NewLayout,
    /// A named model view put in a layout viewport.
    InsertView,
    Move,
    Copy,
    Rotate,
    Scale,
    Mirror,
    Offset,
    Trim,
    Extend,
    Fillet,
    Chamfer,
    Explode,
    Erase,
    Stretch,
    ArrayRect,
    ArrayPolar,
    Break,
    Join,
    Lengthen,
    MatchProp,
    DimLinear,
    DimAligned,
    DimRadius,
    DimDiameter,
    DimAngular,
    DimArc,
    DimOrdinate,
    DimBaseline,
    DimContinue,
    QDim,
    MLeader,
    AddLeader,
    RemoveLeader,
    AlignLeaders,
    BlockCreate,
    Insert,
    BlockEdit,
    AttDef,
    AttOut,
    AttIn,
    LayerProps,
    LayerOff,
    LayerIso,
    LayerFreeze,
    LayerLock,
    LayerMatch,
    MakeCurrent,
    LayerPrev,
    Bulb,
    BulbOff,
    Lock,
    Unlock,
    Sun,
    Snowflake,
    Grid,
    Snap,
    Ortho,
    Polar,
    Osnap,
    OTrack,
    Lineweight,
    Transparency,
    Isodraft,
    DynInput,
    QuickProps,
    Gear,
    Annotation,
    Workspace,
    ChevronDown,
    ChevronUp,
    ChevronLeft,
    ChevronRight,
    Plus,
    Switcher,
    Close,
    Search,
    Menu,
    Constraint,
    Coincident,
    Parallel,
    Perpendicular,
    Horizontal,
    Vertical,
    Tangent,
    Concentric,
    Equal,
    Fix,
    Collinear,
    Smooth,
    Symmetric,
    DelConstraint,
    Parameters,
    Measure,
    Distance,
    Area,
    AreaTotal,
    List,
    PickAdd,
    SelectObjects,
    QuickSelect,
    ZoomIn,
    ZoomOut,
    MoveTop,
    MoveUp,
    MoveDown,
    MoveBottom,
    ZoomFit,
    TextStyle,
    DimStyle,
    DimUpdate,
    Bold,
    Italic,
    Underline,
    Overline,
    AlignLeft,
    AlignCenter,
    AlignRight,
    AlignJustify,
    Bullets,
    Numbering,
    Symbol,
    Adjust,
    ClipFrame,
    CloseTab,
    DesignCenter,
    ToolPalette,
    SheetSet,
    Transmit,
    LayerWalk,
    LayerTranslate,
    GeoLocation,
    PointCloud,
    Customize,
    /// CONFIGIMPORT and CONFIGEXPORT: the portable settings file.
    SettingsImport,
    SettingsExport,
}

/// A menu entry: icon, command id, label.
pub type Tool = (Icon, &'static str, &'static str);

/// A ribbon button; `more` makes it a split button whose arrow opens those alternatives.
#[derive(Clone, Copy)]
pub struct Btn {
    pub icon: Icon,
    pub cmd: &'static str,
    pub label: &'static str,
    pub more: &'static [Tool],
}

pub const fn b(icon: Icon, cmd: &'static str, label: &'static str) -> Btn {
    Btn { icon, cmd, label, more: &[] }
}

pub const fn d(icon: Icon, cmd: &'static str, label: &'static str, more: &'static [Tool]) -> Btn {
    Btn { icon, cmd, label, more }
}

/// One column of a ribbon panel.
pub enum Col {
    /// A large button: big icon over its label.
    Large(Btn),
    /// Up to three rows of small buttons with labels (the labels go when space is short).
    Small(&'static [Btn]),
    /// Up to three rows of icon-only buttons.
    Icons(&'static [Btn]),
    /// The layer list over two rows of layer tools, each row ending in one labelled tool.
    Layers([&'static [Btn]; 2], [Btn; 2]),
    /// Current colour, linetype and lineweight lists.
    Props,
}

pub struct RibbonPanel {
    pub title: &'static str,
    pub cols: &'static [Col],
}

pub struct RibbonTab {
    pub name: &'static str,
    pub panels: &'static [RibbonPanel],
}

use Col::{Icons, Large, Layers, Props, Small};

/// A separator line between groups of a drop-down's entries.
pub const SEP: Tool = (Icon::Menu, "-", "");

const CIRCLE_MORE: &[Tool] = &[
    (Icon::Circle, "circle", "Center, Radius"),
    (Icon::Circle, "circle.cd", "Center, Diameter"),
    SEP,
    (Icon::Circle, "circle.2p", "2-Point"),
    (Icon::Circle, "circle.3p", "3-Point"),
    SEP,
    (Icon::Circle, "circle.ttr", "Tan, Tan, Radius"),
    (Icon::Circle, "circle.ttt", "Tan, Tan, Tan"),
];
const ARC_MORE: &[Tool] = &[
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
const RECT_MORE: &[Tool] = &[(Icon::Rectangle, "rectang", "Rectangle"), (Icon::Polygon, "polygon", "Polygon")];
const ELLIPSE_MORE: &[Tool] =
    &[(Icon::Ellipse, "ellipse", "Center"), (Icon::Ellipse, "ellipse.axis", "Axis, End"), (Icon::Ellipse, "ellipse.arc", "Elliptical Arc")];
const SPLINE_MORE: &[Tool] =
    &[(Icon::Spline, "spline", "Spline Fit"), (Icon::Spline, "spline.cv", "Spline CV"), SEP, (Icon::Conic, "conic", "Conic")];
const HATCH_MORE: &[Tool] = &[(Icon::Hatch, "hatch", "Hatch"), (Icon::Gradient, "gradient", "Gradient"), (Icon::Boundary, "boundary", "Boundary")];
const TRIM_MORE: &[Tool] = &[(Icon::Trim, "trim", "Trim"), (Icon::Extend, "extend", "Extend")];
const FILLET_MORE: &[Tool] = &[(Icon::Fillet, "fillet", "Fillet"), (Icon::Chamfer, "chamfer", "Chamfer"), (Icon::Spline, "blend", "Blend Curves")];
const ARRAY_MORE: &[Tool] = &[
    (Icon::ArrayRect, "arrayrect", "Rectangular Array"),
    (Icon::Spline, "arraypath", "Path Array"),
    (Icon::ArrayPolar, "arraypolar", "Polar Array"),
];
const TEXT_MORE: &[Tool] = &[(Icon::MText, "mtext", "Multiline Text"), (Icon::Text, "text", "Single Line")];
const DIM_MORE: &[Tool] = &[
    (Icon::DimLinear, "dimlinear", "Linear"),
    (Icon::DimAligned, "dimaligned", "Aligned"),
    (Icon::DimAngular, "dimangular", "Angular"),
    (Icon::DimArc, "dimarc", "Arc Length"),
    (Icon::DimRadius, "dimradius", "Radius"),
    (Icon::DimDiameter, "dimdiameter", "Diameter"),
    (Icon::DimRadius, "dimjogged", "Jogged"),
    (Icon::DimOrdinate, "dimordinate", "Ordinate"),
];
const LEADER_MORE: &[Tool] = &[
    (Icon::MLeader, "mleader", "Multileader"),
    (Icon::AddLeader, "mleaderedit.add", "Add Leader"),
    (Icon::RemoveLeader, "mleaderedit.remove", "Remove Leader"),
    (Icon::AlignLeaders, "mleaderalign", "Align"),
    (Icon::MLeader, "mleadercollect", "Collect"),
];
const INSERT_MORE: &[Tool] = &[(Icon::Blocks, "blockspalette", "Blocks Palette"), (Icon::Insert, "insert", "Insert")];
const ATT_MORE: &[Tool] = &[
    (Icon::AttDef, "attedit", "Single"),
    (Icon::List, "battman", "Block Attribute Manager"),
    (Icon::Redo, "attsync", "Synchronize"),
    SEP,
    (Icon::AttOut, "attout", "Export Attributes"),
    (Icon::AttIn, "attin", "Import Attributes"),
];
const MEASURE_MORE: &[Tool] = &[
    (Icon::Distance, "dist", "Distance"),
    (Icon::DimRadius, "radius.measure", "Radius"),
    (Icon::DimAngular, "angle.measure", "Angle"),
    (Icon::Area, "area", "Area"),
    (Icon::AreaTotal, "areatotal", "Total Area and Length"),
    (Icon::Rectangle, "volume.measure", "Volume"),
];
const PASTE_MORE: &[Tool] = &[
    (Icon::Import, "pasteclip", "Paste"),
    (Icon::Blocks, "pasteblock", "Paste as Block"),
    (Icon::Import, "pasteorig", "Paste to Original Coordinates"),
];
const COPYCLIP_MORE: &[Tool] = &[(Icon::Copy, "copyclip", "Copy Clip"), (Icon::Copy, "copybase", "Copy with Base Point")];

/// The ribbon tabs and panels, in the order the Windows "2D Drafting" workspace shows them.
/// Slide-out panels: the tools a panel keeps below its title (tab, panel, tools). Its title
/// opens them; a collapsed panel lists them after its own.
pub const SLIDE_OUTS: &[(&str, &str, &[Tool])] = &[
    (
        "Home",
        "Draw",
        &[
            (Icon::XLine, "xline", "Construction Line"),
            (Icon::Ray, "ray", "Ray"),
            (Icon::Point, "point", "Multiple Points"),
            (Icon::Point, "divide", "Divide"),
            (Icon::Point, "measure", "Measure"),
            SEP,
            (Icon::Donut, "donut", "Donut"),
            (Icon::RevCloud, "revcloud", "Revision Cloud"),
            (Icon::Region, "region", "Region"),
            (Icon::Wipeout, "wipeout", "Wipeout"),
            (Icon::Boundary, "boundary", "Boundary"),
        ],
    ),
    (
        "Home",
        "Modify",
        &[
            (Icon::Break, "break", "Break"),
            (Icon::Break, "breakatpoint", "Break at Point"),
            (Icon::Join, "join", "Join"),
            (Icon::Lengthen, "lengthen", "Lengthen"),
            (Icon::Chamfer, "chamfer", "Chamfer"),
            (Icon::Spline, "blend", "Blend Curves"),
            SEP,
            (Icon::Polyline, "pedit", "Edit Polyline"),
            (Icon::Spline, "splinedit", "Edit Spline"),
            (Icon::Move, "align", "Align"),
            (Icon::Redo, "reverse", "Reverse"),
            (Icon::Erase, "overkill", "Delete Duplicate Objects"),
            (Icon::MoveTop, "draworder", "Draw Order"),
        ],
    ),
    (
        "Home",
        "Annotation",
        &[
            (Icon::TextStyle, "style", "Text Style"),
            (Icon::DimStyle, "dimstyle", "Dimension Style"),
            (Icon::MLeader, "mleaderstyle", "Multileader Style"),
            (Icon::TextStyle, "tablestyle", "Table Style"),
        ],
    ),
    (
        "Home",
        "Layers",
        &[
            (Icon::MakeCurrent, "laycur", "Change to Current Layer"),
            (Icon::LayerMatch, "laymrg", "Merge"),
            (Icon::Erase, "laydel", "Delete"),
            (Icon::LayerPrev, "layerp", "Previous"),
            (Icon::LayerWalk, "laywalk", "Layer Walk"),
        ],
    ),
    (
        "Home",
        "Block",
        &[
            (Icon::List, "battman", "Block Attribute Manager"),
            (Icon::Redo, "attsync", "Synchronize"),
            (Icon::BlockCreate, "wblock", "Write Block"),
            (Icon::Insert, "blockreplace", "Replace Block"),
        ],
    ),
    (
        "Home",
        "Utilities",
        &[
            (Icon::Distance, "dist", "Distance"),
            (Icon::Point, "id", "ID Point"),
            (Icon::Area, "area", "Area"),
            (Icon::AreaTotal, "areatotal", "Total Area and Length"),
            (Icon::List, "list", "List"),
        ],
    ),
];

/// The slide-out tools of `tab`'s panel `title`, if it has any.
pub fn slide_out(tab: &str, title: &str) -> &'static [Tool] {
    SLIDE_OUTS.iter().find(|(t, p, _)| *t == tab && *p == title).map_or(&[], |s| s.2)
}

pub const TABS: &[RibbonTab] = &[
    RibbonTab {
        name: "Home",
        panels: &[
            RibbonPanel {
                title: "Draw",
                cols: &[
                    Large(b(Icon::Line, "line", "Line")),
                    Large(b(Icon::Polyline, "pline", "Polyline")),
                    Large(d(Icon::Circle, "circle", "Circle", CIRCLE_MORE)),
                    Large(d(Icon::Arc, "arc", "Arc", ARC_MORE)),
                    Icons(&[
                        d(Icon::Rectangle, "rectang", "Rectangle", RECT_MORE),
                        d(Icon::Ellipse, "ellipse", "Ellipse", ELLIPSE_MORE),
                        d(Icon::Hatch, "hatch", "Hatch", HATCH_MORE),
                    ]),
                    Icons(&[d(Icon::Spline, "spline", "Spline Fit", SPLINE_MORE), b(Icon::Conic, "conic", "Conic")]),
                ],
            },
            RibbonPanel {
                title: "Modify",
                cols: &[
                    Small(&[b(Icon::Move, "move", "Move"), b(Icon::Copy, "copy", "Copy"), b(Icon::Stretch, "stretch", "Stretch")]),
                    Small(&[b(Icon::Rotate, "rotate", "Rotate"), b(Icon::Mirror, "mirror", "Mirror"), b(Icon::Scale, "scale", "Scale")]),
                    Icons(&[
                        d(Icon::Trim, "trim", "Trim", TRIM_MORE),
                        d(Icon::Fillet, "fillet", "Fillet", FILLET_MORE),
                        d(Icon::ArrayRect, "arrayrect", "Array", ARRAY_MORE),
                    ]),
                    Icons(&[b(Icon::Erase, "erase", "Erase"), b(Icon::Explode, "explode", "Explode"), b(Icon::Offset, "offset", "Offset")]),
                ],
            },
            RibbonPanel {
                title: "Annotation",
                cols: &[
                    Large(d(Icon::MText, "mtext", "Text", TEXT_MORE)),
                    Large(d(Icon::DimLinear, "dim", "Dimension", DIM_MORE)),
                    Icons(&[
                        d(Icon::DimLinear, "dimlinear", "Linear", DIM_MORE),
                        d(Icon::MLeader, "mleader", "Leader", LEADER_MORE),
                        b(Icon::Table, "table", "Table"),
                    ]),
                ],
            },
            RibbonPanel {
                title: "Layers",
                cols: &[
                    Large(b(Icon::LayerProps, "ui.dialog.layers", "Layer Properties")),
                    Layers(
                        [
                            &[
                                b(Icon::LayerOff, "layoff", "Off"),
                                b(Icon::LayerIso, "layiso", "Isolate"),
                                b(Icon::LayerFreeze, "layfrz", "Freeze"),
                                b(Icon::LayerLock, "laylck", "Lock"),
                            ],
                            &[
                                b(Icon::Bulb, "layon", "Turn All Layers On"),
                                b(Icon::LayerPrev, "layuniso", "Unisolate"),
                                b(Icon::Sun, "laythw", "Thaw All Layers"),
                                b(Icon::Unlock, "layulk", "Unlock"),
                            ],
                        ],
                        [b(Icon::MakeCurrent, "laymcur", "Make Current"), b(Icon::LayerMatch, "laymch", "Match Layer")],
                    ),
                ],
            },
            RibbonPanel {
                title: "Block",
                cols: &[
                    Large(d(Icon::Insert, "blockspalette", "Insert", INSERT_MORE)),
                    Icons(&[
                        b(Icon::BlockCreate, "block", "Create"),
                        b(Icon::BlockEdit, "bedit", "Edit"),
                        d(Icon::AttDef, "attedit", "Edit Attributes", ATT_MORE),
                    ]),
                ],
            },
            RibbonPanel { title: "Properties", cols: &[Large(b(Icon::MatchProp, "matchprop", "Match Properties")), Props] },
            RibbonPanel {
                title: "Groups",
                cols: &[
                    Large(b(Icon::SelectObjects, "group", "Group")),
                    Icons(&[
                        b(Icon::Explode, "ungroup", "Ungroup"),
                        b(Icon::BlockEdit, "groupedit", "Group Edit"),
                        b(Icon::PickAdd, "pickstyle", "Group Selection On/Off"),
                    ]),
                ],
            },
            RibbonPanel {
                title: "Utilities",
                cols: &[
                    Large(d(Icon::Measure, "measuregeom", "Measure", MEASURE_MORE)),
                    Large(b(Icon::AreaTotal, "areatotal", "Total Area")),
                    Icons(&[
                        b(Icon::QuickSelect, "qselect", "Quick Select"),
                        b(Icon::SelectObjects, "selectall", "Select All"),
                        b(Icon::Table, "ui.toggle.quickcalc", "QuickCalc"),
                    ]),
                ],
            },
            RibbonPanel {
                title: "Clipboard",
                cols: &[
                    Large(d(Icon::Import, "pasteclip", "Paste", PASTE_MORE)),
                    Icons(&[b(Icon::Trim, "cutclip", "Cut"), d(Icon::Copy, "copyclip", "Copy Clip", COPYCLIP_MORE)]),
                ],
            },
            RibbonPanel { title: "View", cols: &[Large(b(Icon::ZoomExtents, "zoom.extents", "Zoom Extents"))] },
        ],
    },
    RibbonTab {
        name: "Insert",
        panels: &[
            RibbonPanel {
                title: "Block",
                cols: &[
                    Large(d(Icon::Insert, "blockspalette", "Insert", INSERT_MORE)),
                    Large(b(Icon::BlockCreate, "block", "Create Block")),
                    Small(&[
                        b(Icon::BlockEdit, "bedit", "Block Editor"),
                        b(Icon::Save, "wblock", "Write Block"),
                        b(Icon::Blocks, "ui.panel.blocks", "Blocks"),
                    ]),
                ],
            },
            RibbonPanel {
                title: "Block Definition",
                cols: &[
                    Large(b(Icon::AttDef, "attdef", "Define Attributes")),
                    Small(&[
                        b(Icon::List, "battman", "Manage Attributes"),
                        b(Icon::Text, "attedit", "Edit Attribute"),
                        b(Icon::Redo, "attsync", "Synchronize"),
                    ]),
                ],
            },
            RibbonPanel {
                title: "Reference",
                cols: &[
                    Large(b(Icon::Attach, "attach", "Attach")),
                    Small(&[
                        b(Icon::Rectangle, "xclip", "Clip"),
                        b(Icon::Attach, "xref", "External References"),
                        b(Icon::Open, "xopen", "Open Reference"),
                    ]),
                ],
            },
            RibbonPanel {
                title: "Import",
                cols: &[
                    Large(b(Icon::Import, "import", "Import")),
                    Large(b(Icon::Pdf, "pdfimport", "PDF Import")),
                    Small(&[
                        b(Icon::Hatch, "imageattach", "Image"),
                        b(Icon::Pdf, "pdfattach", "PDF Underlay"),
                        b(Icon::List, "ulayers", "Underlay Layers"),
                    ]),
                ],
            },
            RibbonPanel { title: "Point Cloud", cols: &[Large(b(Icon::PointCloud, "pointcloudattach", "Attach"))] },
            RibbonPanel { title: "Location", cols: &[Large(b(Icon::GeoLocation, "geographiclocation", "Set Location"))] },
            RibbonPanel {
                title: "Data",
                cols: &[
                    Large(b(Icon::Field, "field", "Field")),
                    Large(b(Icon::Table, "datalink", "Data Link")),
                    Small(&[
                        b(Icon::Redo, "updatefield", "Update Fields"),
                        b(Icon::Table, "dataextraction", "Extract Data"),
                        b(Icon::Redo, "datalinkupdate", "Update Data Links"),
                    ]),
                ],
            },
        ],
    },
    RibbonTab {
        name: "Annotate",
        panels: &[
            RibbonPanel {
                title: "Text",
                cols: &[
                    Large(d(Icon::MText, "mtext", "Multiline Text", TEXT_MORE)),
                    Small(&[
                        b(Icon::TextStyle, "style", "Text Style"),
                        b(Icon::Search, "find", "Find Text"),
                        b(Icon::Text, "txt2mtxt", "Text to MText"),
                    ]),
                ],
            },
            RibbonPanel {
                title: "Dimensions",
                cols: &[
                    Large(d(Icon::DimLinear, "dim", "Dimension", DIM_MORE)),
                    Small(&[
                        d(Icon::DimLinear, "dimlinear", "Linear", DIM_MORE),
                        b(Icon::QDim, "qdim", "Quick"),
                        b(Icon::DimContinue, "dimcontinue", "Continue"),
                    ]),
                    Icons(&[
                        b(Icon::DimStyle, "dimstyle", "Dimension Style"),
                        b(Icon::Break, "dimbreak", "Break"),
                        b(Icon::Distance, "dimspace", "Adjust Space"),
                    ]),
                    Icons(&[
                        b(Icon::DimBaseline, "dimbaseline", "Baseline"),
                        b(Icon::Text, "dimtedit", "Text Angle"),
                        b(Icon::Search, "diminspect", "Inspect"),
                    ]),
                    Icons(&[b(Icon::DimUpdate, "dimstyle.update", "Update")]),
                ],
            },
            RibbonPanel {
                title: "Leaders",
                cols: &[
                    Large(d(Icon::MLeader, "mleader", "Multileader", LEADER_MORE)),
                    Small(&[
                        b(Icon::AddLeader, "mleaderedit.add", "Add Leader"),
                        b(Icon::RemoveLeader, "mleaderedit.remove", "Remove Leader"),
                        b(Icon::AlignLeaders, "mleaderalign", "Align"),
                    ]),
                ],
            },
            RibbonPanel {
                title: "Tables",
                cols: &[
                    Large(b(Icon::Table, "table", "Table")),
                    Small(&[b(Icon::TextStyle, "tablestyle", "Table Style"), b(Icon::Export, "tableexport", "Export")]),
                ],
            },
            RibbonPanel {
                title: "Markup",
                cols: &[
                    Large(b(Icon::RevCloud, "revcloud", "Revision Cloud")),
                    Small(&[b(Icon::Wipeout, "wipeout", "Wipeout"), b(Icon::Text, "tolerance", "Tolerance")]),
                ],
            },
            RibbonPanel {
                title: "Annotation Scaling",
                cols: &[Large(b(Icon::Annotation, "objectscale", "Add/Delete Scales")), Small(&[b(Icon::List, "scalelistedit", "Scale List")])],
            },
        ],
    },
    RibbonTab {
        name: "Parametric",
        panels: &[
            RibbonPanel {
                title: "Geometric",
                cols: &[
                    Large(b(Icon::Constraint, "autoconstrain", "Auto Constrain")),
                    Icons(&[
                        b(Icon::Coincident, "gccoincident", "Coincident"),
                        b(Icon::Collinear, "gccollinear", "Collinear"),
                        b(Icon::Concentric, "gcconcentric", "Concentric"),
                    ]),
                    Icons(&[
                        b(Icon::Fix, "gcfix", "Fix"),
                        b(Icon::Parallel, "gcparallel", "Parallel"),
                        b(Icon::Perpendicular, "gcperpendicular", "Perpendicular"),
                    ]),
                    Icons(&[
                        b(Icon::Horizontal, "gchorizontal", "Horizontal"),
                        b(Icon::Vertical, "gcvertical", "Vertical"),
                        b(Icon::Tangent, "gctangent", "Tangent"),
                    ]),
                    Icons(&[
                        b(Icon::Smooth, "gcsmooth", "Smooth"),
                        b(Icon::Symmetric, "gcsymmetric", "Symmetric"),
                        b(Icon::Equal, "gcequal", "Equal"),
                    ]),
                    Small(&[b(Icon::Bulb, "constraintbar.showall", "Show All"), b(Icon::BulbOff, "constraintbar.hideall", "Hide All")]),
                ],
            },
            RibbonPanel {
                title: "Dimensional",
                cols: &[
                    Large(b(Icon::DimLinear, "dclinear", "Linear")),
                    Large(b(Icon::DimAligned, "dcaligned", "Aligned")),
                    Icons(&[
                        b(Icon::DimRadius, "dcradius", "Radius"),
                        b(Icon::DimDiameter, "dcdiameter", "Diameter"),
                        b(Icon::DimAngular, "dcangular", "Angular"),
                    ]),
                    Small(&[b(Icon::Bulb, "dcdisplay.showall", "Show All"), b(Icon::BulbOff, "dcdisplay.hideall", "Hide All")]),
                ],
            },
            RibbonPanel {
                title: "Manage",
                cols: &[
                    Large(b(Icon::DelConstraint, "delconstraint", "Delete Constraints")),
                    Large(b(Icon::Parameters, "parameters", "Parameters Manager")),
                ],
            },
        ],
    },
    RibbonTab {
        name: "View",
        panels: &[
            RibbonPanel {
                title: "Viewport Tools",
                cols: &[
                    Large(b(Icon::Osnap, "ui.toggle.ucsicon", "UCS Icon")),
                    Large(b(Icon::Orbit, "ui.toggle.viewcube", "View Cube")),
                    Large(b(Icon::Menu, "ui.toggle.history", "Text Window")),
                ],
            },
            RibbonPanel {
                title: "Navigate",
                cols: &[
                    Large(b(Icon::ZoomExtents, "zoom.extents", "Extents")),
                    Small(&[b(Icon::Pan, "pan", "Pan"), b(Icon::ZoomWindow, "zoom.window", "Window"), b(Icon::ZoomFit, "zoom.previous", "Previous")]),
                    Small(&[b(Icon::ZoomIn, "zoom.in", "Zoom In"), b(Icon::ZoomOut, "zoom.out", "Zoom Out"), b(Icon::Orbit, "3dorbit", "Orbit")]),
                ],
            },
            RibbonPanel {
                title: "Model Viewports",
                cols: &[
                    Large(b(Icon::Rectangle, "vports", "Viewport Configuration")),
                    Small(&[b(Icon::Rectangle, "vports.1", "Single"), b(Icon::Grid, "vports.2", "Two"), b(Icon::Grid, "vports.4", "Four")]),
                ],
            },
            RibbonPanel {
                title: "Palettes",
                cols: &[
                    Large(b(Icon::ToolPalette, "toolpalettes", "Tool Palettes")),
                    Large(b(Icon::Properties, "ui.panel.properties", "Properties")),
                    Large(b(Icon::Layers, "ui.panel.layers", "Layers")),
                    Small(&[
                        b(Icon::SheetSet, "sheetset", "Sheet Set Manager"),
                        b(Icon::DesignCenter, "adcenter", "DesignCenter"),
                        b(Icon::Table, "ui.toggle.quickcalc", "QuickCalc"),
                    ]),
                    Small(&[b(Icon::Attach, "xref", "External References"), b(Icon::Blocks, "ui.panel.blocks", "Blocks")]),
                ],
            },
            RibbonPanel {
                title: "Interface",
                cols: &[
                    Large(b(Icon::Switcher, "ui.toggle.filetabs", "File Tabs")),
                    Small(&[
                        b(Icon::Menu, "ui.toggle.statusbar", "Status Bar"),
                        b(Icon::Text, "ui.toggle.cmdline", "Command Line"),
                        b(Icon::Menu, "ui.toggle.menubar", "Menu Bar"),
                    ]),
                ],
            },
        ],
    },
    RibbonTab {
        name: "Manage",
        panels: &[
            RibbonPanel { title: "Action Recorder", cols: &[Large(b(Icon::Text, "script", "Run Script"))] },
            RibbonPanel {
                title: "Customization",
                cols: &[
                    Large(b(Icon::Customize, "cui", "User Interface")),
                    Large(b(Icon::Gear, "options", "Options")),
                    Small(&[
                        b(Icon::Text, "aliasedit", "Edit Aliases"),
                        b(Icon::Menu, "ui.dialog.commands", "Commands"),
                        b(Icon::Workspace, "workspace", "Workspaces"),
                    ]),
                    Small(&[b(Icon::SettingsImport, "configimport", "Import Settings"), b(Icon::SettingsExport, "configexport", "Export Settings")]),
                ],
            },
            RibbonPanel { title: "Applications", cols: &[Large(b(Icon::Open, "appload", "Load Application"))] },
            RibbonPanel {
                title: "CAD Standards",
                cols: &[
                    Large(b(Icon::Erase, "purge", "Purge")),
                    Large(b(Icon::LayerTranslate, "laytrans", "Layer Translator")),
                    Small(&[b(Icon::Search, "audit", "Audit"), b(Icon::Join, "overkill", "Overkill"), b(Icon::Redo, "recover", "Recover")]),
                ],
            },
            RibbonPanel {
                title: "Settings",
                cols: &[
                    Large(b(Icon::Gear, "ui.dialog.dsettings", "Drafting Settings")),
                    Small(&[
                        b(Icon::Distance, "units", "Units"),
                        b(Icon::Rectangle, "limits", "Limits"),
                        b(Icon::List, "sysvars", "System Variables"),
                    ]),
                ],
            },
        ],
    },
    RibbonTab {
        name: "Output",
        panels: &[
            RibbonPanel {
                title: "Plot",
                cols: &[
                    Large(b(Icon::Plot, "plot", "Plot")),
                    Small(&[
                        b(Icon::PageSetup, "pagesetup", "Page Setup Manager"),
                        b(Icon::Preview, "preview", "Preview"),
                        b(Icon::Gear, "plottermanager", "Plotter Manager"),
                    ]),
                ],
            },
            RibbonPanel {
                title: "Export to DWF/PDF",
                cols: &[
                    Large(b(Icon::Export, "exportpdf", "Export PDF")),
                    Small(&[b(Icon::Export, "export", "Export"), b(Icon::Publish, "publish", "Batch Plot")]),
                ],
            },
        ],
    },
    RibbonTab {
        name: "Add-ins",
        panels: &[RibbonPanel {
            title: "Applications",
            cols: &[
                Large(b(Icon::Open, "appload", "Load Application")),
                Small(&[b(Icon::Text, "script", "Run Script"), b(Icon::Text, "lisp", "AutoLISP")]),
            ],
        }],
    },
    RibbonTab {
        name: "Collaborate",
        panels: &[
            RibbonPanel { title: "Share", cols: &[Large(b(Icon::Share, "share", "Share Drawing"))] },
            RibbonPanel { title: "Compare", cols: &[Large(b(Icon::Search, "compare", "DWG Compare"))] },
            RibbonPanel { title: "Count", cols: &[Large(b(Icon::List, "count", "Count"))] },
        ],
    },
    RibbonTab {
        name: "Extra Tools",
        panels: &[
            RibbonPanel {
                title: "Blocks",
                cols: &[
                    Small(&[
                        b(Icon::Explode, "burst", "Explode Attributes"),
                        b(Icon::Blocks, "blockreplace", "Replace Block"),
                        b(Icon::Text, "attdisp", "Attribute Display"),
                    ]),
                    Small(&[b(Icon::AttOut, "attout", "Export Attributes"), b(Icon::AttIn, "attin", "Import Attributes")]),
                ],
            },
            RibbonPanel {
                title: "Text",
                cols: &[Small(&[
                    b(Icon::Text, "txt2mtxt", "Convert to MText"),
                    b(Icon::Search, "find", "Find"),
                    b(Icon::Text, "texttofront", "Text to Front"),
                ])],
            },
            RibbonPanel {
                title: "Modify",
                cols: &[Small(&[
                    b(Icon::Join, "overkill", "Delete Duplicate Objects"),
                    b(Icon::Break, "breakline", "Break-line Symbol"),
                    b(Icon::Copy, "ncopy", "Copy Nested Objects"),
                ])],
            },
            RibbonPanel {
                title: "Layers",
                cols: &[Small(&[
                    b(Icon::LayerMatch, "laymrg", "Merge"),
                    b(Icon::Erase, "laydel", "Delete"),
                    b(Icon::LayerProps, "layerstate.list", "Layer States"),
                ])],
            },
        ],
    },
];

/// The Quick Access Toolbar in the application bar.
pub const QAT: &[Tool] = &[
    (Icon::New, "new", "New"),
    (Icon::Open, "open", "Open"),
    (Icon::Save, "qsave", "Save"),
    (Icon::SaveAs, "saveas", "Save As"),
    (Icon::Plot, "plot", "Plot"),
    (Icon::Undo, "u", "Undo"),
    (Icon::Redo, "redo", "Redo"),
];

/// The application menu (the button at the window's top left).
pub const APP_MENU: &[(Icon, &str, &str)] = &[
    (Icon::New, "new", "New"),
    (Icon::Open, "open", "Open"),
    (Icon::Save, "qsave", "Save"),
    (Icon::SaveAs, "saveas", "Save As"),
    (Icon::Import, "import", "Import"),
    (Icon::Export, "export", "Export"),
    (Icon::Publish, "publish", "Publish"),
    (Icon::Transmit, "etransmit", "eTransmit"),
    (Icon::Plot, "plot", "Print"),
    (Icon::Search, "audit", "Drawing Utilities"),
    (Icon::Close, "close", "Close"),
];
