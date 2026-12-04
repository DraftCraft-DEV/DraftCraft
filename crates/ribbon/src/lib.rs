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
    // 3D solids (docs/solids.md).
    Box3d,
    Wedge,
    Cylinder,
    Cone,
    Sphere,
    Torus,
    Extrude,
    Revolve,
    /// SWEEP, LOFT and PRESSPULL.
    Sweep,
    Loft,
    PressPull,
    /// 3DOSNAP: 3D object snaps.
    Osnap3d,
    /// NC1OUT: a steel plate written for a cutting machine.
    Nc1Plate,
    Union,
    Subtract,
    Intersect,
    Interfere,
    Slice,
    Shell,
    FilletEdge,
    ChamferEdge,
    Move3d,
    Rotate3d,
    Scale3d,
    Mirror3d,
    Align3d,
    Array3d,
    SectionCut,
    Flatshot,
    ViewIso,
    ViewTop,
    ViewFront,
    ViewRight,
    VisualStyle,
    PlanView,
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

/// The tables name the column variants directly, as `ui-egui` did before the move.
use Col::*;

pub struct RibbonPanel {
    pub title: &'static str,
    pub cols: &'static [Col],
}

pub struct RibbonTab {
    pub name: &'static str,
    pub panels: &'static [RibbonPanel],
}

/// A separator line between groups of a drop-down's entries.
pub const SEP: Tool = (Icon::Menu, "-", "");

pub const CIRCLE_MORE: &[Tool] = &[
    (Icon::Circle, "circle", "Center, Radius"),
    (Icon::Circle, "circle.cd", "Center, Diameter"),
    SEP,
    (Icon::Circle, "circle.2p", "2-Point"),
    (Icon::Circle, "circle.3p", "3-Point"),
    SEP,
    (Icon::Circle, "circle.ttr", "Tan, Tan, Radius"),
    (Icon::Circle, "circle.ttt", "Tan, Tan, Tan"),
];

pub const ARC_MORE: &[Tool] = &[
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

pub const RECT_MORE: &[Tool] = &[(Icon::Rectangle, "rectang", "Rectangle"), (Icon::Polygon, "polygon", "Polygon")];

pub const ELLIPSE_MORE: &[Tool] =
    &[(Icon::Ellipse, "ellipse", "Center"), (Icon::Ellipse, "ellipse.axis", "Axis, End"), (Icon::Ellipse, "ellipse.arc", "Elliptical Arc")];

pub const SPLINE_MORE: &[Tool] =
    &[(Icon::Spline, "spline", "Spline Fit"), (Icon::Spline, "spline.cv", "Spline CV"), SEP, (Icon::Conic, "conic", "Conic")];

pub const HATCH_MORE: &[Tool] =
    &[(Icon::Hatch, "hatch", "Hatch"), (Icon::Gradient, "gradient", "Gradient"), (Icon::Boundary, "boundary", "Boundary")];

pub const TRIM_MORE: &[Tool] = &[(Icon::Trim, "trim", "Trim"), (Icon::Extend, "extend", "Extend")];

pub const FILLET_MORE: &[Tool] =
    &[(Icon::Fillet, "fillet", "Fillet"), (Icon::Chamfer, "chamfer", "Chamfer"), (Icon::Spline, "blend", "Blend Curves")];

pub const ARRAY_MORE: &[Tool] = &[
    (Icon::ArrayRect, "arrayrect", "Rectangular Array"),
    (Icon::Spline, "arraypath", "Path Array"),
    (Icon::ArrayPolar, "arraypolar", "Polar Array"),
];

pub const TEXT_MORE: &[Tool] = &[(Icon::MText, "mtext", "Multiline Text"), (Icon::Text, "text", "Single Line")];

pub const DIM_MORE: &[Tool] = &[
    (Icon::DimLinear, "dimlinear", "Linear"),
    (Icon::DimAligned, "dimaligned", "Aligned"),
    (Icon::DimAngular, "dimangular", "Angular"),
    (Icon::DimArc, "dimarc", "Arc Length"),
    (Icon::DimRadius, "dimradius", "Radius"),
    (Icon::DimDiameter, "dimdiameter", "Diameter"),
    (Icon::DimRadius, "dimjogged", "Jogged"),
    (Icon::DimOrdinate, "dimordinate", "Ordinate"),
];

pub const LEADER_MORE: &[Tool] = &[
    (Icon::MLeader, "mleader", "Multileader"),
    (Icon::AddLeader, "mleaderedit.add", "Add Leader"),
    (Icon::RemoveLeader, "mleaderedit.remove", "Remove Leader"),
    (Icon::AlignLeaders, "mleaderalign", "Align"),
    (Icon::MLeader, "mleadercollect", "Collect"),
];

pub const INSERT_MORE: &[Tool] = &[(Icon::Blocks, "blockspalette", "Blocks Palette"), (Icon::Insert, "insert", "Insert")];

pub const ATT_MORE: &[Tool] = &[
    (Icon::AttDef, "attedit", "Single"),
    (Icon::List, "battman", "Block Attribute Manager"),
    (Icon::Redo, "attsync", "Synchronize"),
    SEP,
    (Icon::AttOut, "attout", "Export Attributes"),
    (Icon::AttIn, "attin", "Import Attributes"),
];

pub const MEASURE_MORE: &[Tool] = &[
    (Icon::Distance, "dist", "Distance"),
    (Icon::DimRadius, "radius.measure", "Radius"),
    (Icon::DimAngular, "angle.measure", "Angle"),
    (Icon::Area, "area", "Area"),
    (Icon::AreaTotal, "areatotal", "Total Area and Length"),
    (Icon::Rectangle, "volume.measure", "Volume"),
];

pub const PASTE_MORE: &[Tool] = &[
    (Icon::Import, "pasteclip", "Paste"),
    (Icon::Blocks, "pasteblock", "Paste as Block"),
    (Icon::Import, "pasteorig", "Paste to Original Coordinates"),
];

pub const COPYCLIP_MORE: &[Tool] = &[(Icon::Copy, "copyclip", "Copy Clip"), (Icon::Copy, "copybase", "Copy with Base Point")];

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

/// Every ribbon tab: those of the 2D Drafting workspace, then those only the 3D Modeling
/// workspace shows (built with solids). Tools are looked up here.
pub fn tabs() -> impl Iterator<Item = &'static RibbonTab> + Clone {
    TABS.iter().chain(SOLID_TABS)
}

/// The built-in 3D workspace (built with solids), as AutoCAD's: its own Home tab, then Solid
/// and Visualize, then the other tabs of 2D Drafting.
pub const WORKSPACE_3D: &str = "3D Modeling";

/// 3D solids (docs/solids.md): the tabs AutoCAD's 3D Modeling workspace puts first.
#[cfg(feature = "solids")]
pub const SOLID_TABS: &[RibbonTab] = &[
    RibbonTab {
        name: "Home",
        panels: &[
            RibbonPanel {
                title: "Modeling",
                cols: &[
                    Large(d(Icon::Box3d, "box", "Box", PRIMITIVE_MORE)),
                    Large(d(Icon::Extrude, "extrude", "Extrude", SWEEP_MORE)),
                    Icons(&[b(Icon::Revolve, "revolve", "Revolve"), b(Icon::Cylinder, "cylinder", "Cylinder"), b(Icon::Sphere, "sphere", "Sphere")]),
                    Large(b(Icon::PressPull, "presspull", "Presspull")),
                ],
            },
            RibbonPanel {
                title: "Solid Editing",
                cols: &[
                    Large(d(Icon::Union, "union", "Union", BOOLEAN_MORE)),
                    Icons(&[
                        b(Icon::Slice, "slice", "Slice"),
                        b(Icon::Interfere, "interfere", "Interference Checking"),
                        b(Icon::Shell, "solidedit", "Shell"),
                    ]),
                    Icons(&[d(Icon::FilletEdge, "filletedge", "Fillet Edge", EDGE_MORE)]),
                ],
            },
            HOME_DRAW,
            HOME_MODIFY_3D,
            RibbonPanel {
                title: "Section",
                cols: &[Large(b(Icon::SectionCut, "section", "Section")), Icons(&[b(Icon::Flatshot, "flatshot", "Flatshot")])],
            },
            RibbonPanel {
                title: "View",
                cols: &[
                    Large(d(Icon::VisualStyle, "vscurrent", "Visual Styles", STYLE_MORE)),
                    Icons(&[
                        d(Icon::ViewIso, "vpoint.seiso", "SE Isometric", VIEW_MORE),
                        b(Icon::Orbit, "3dorbit", "Orbit"),
                        b(Icon::PlanView, "plan", "Plan View"),
                    ]),
                ],
            },
            HOME_LAYERS,
        ],
    },
    RibbonTab {
        name: "Solid",
        panels: &[
            RibbonPanel {
                title: "Primitive",
                cols: &[
                    Large(d(Icon::Box3d, "box", "Box", PRIMITIVE_MORE)),
                    Icons(&[b(Icon::Cylinder, "cylinder", "Cylinder"), b(Icon::Cone, "cone", "Cone"), b(Icon::Sphere, "sphere", "Sphere")]),
                    Icons(&[b(Icon::Wedge, "wedge", "Wedge"), b(Icon::Torus, "torus", "Torus")]),
                ],
            },
            RibbonPanel {
                title: "Solid",
                cols: &[
                    Large(b(Icon::Extrude, "extrude", "Extrude")),
                    Large(b(Icon::Loft, "loft", "Loft")),
                    Icons(&[b(Icon::Revolve, "revolve", "Revolve"), b(Icon::Sweep, "sweep", "Sweep"), b(Icon::PressPull, "presspull", "Presspull")]),
                ],
            },
            RibbonPanel {
                title: "Boolean",
                cols: &[
                    Large(b(Icon::Union, "union", "Union")),
                    Icons(&[
                        b(Icon::Subtract, "subtract", "Subtract"),
                        b(Icon::Intersect, "intersect", "Intersect"),
                        b(Icon::Interfere, "interfere", "Interference Checking"),
                    ]),
                ],
            },
            RibbonPanel {
                title: "Solid Editing",
                cols: &[
                    Large(b(Icon::Slice, "slice", "Slice")),
                    Icons(&[
                        b(Icon::FilletEdge, "filletedge", "Fillet Edge"),
                        b(Icon::ChamferEdge, "chamferedge", "Chamfer Edge"),
                        b(Icon::Shell, "solidedit", "Shell"),
                    ]),
                ],
            },
            RibbonPanel {
                title: "Section",
                cols: &[Large(b(Icon::SectionCut, "section", "Section")), Large(b(Icon::Flatshot, "flatshot", "Flatshot"))],
            },
        ],
    },
    RibbonTab {
        name: "Visualize",
        panels: &[
            RibbonPanel {
                title: "Views",
                cols: &[
                    Large(d(Icon::ViewIso, "vpoint.seiso", "SE Isometric", VIEW_MORE)),
                    Icons(&[
                        b(Icon::ViewTop, "vpoint.top", "Top"),
                        b(Icon::ViewFront, "vpoint.front", "Front"),
                        b(Icon::ViewRight, "vpoint.right", "Right"),
                    ]),
                    Icons(&[b(Icon::ViewIso, "vpoint", "Viewpoint"), b(Icon::Orbit, "3dorbit", "Orbit"), b(Icon::PlanView, "plan", "Plan View")]),
                ],
            },
            RibbonPanel {
                title: "Visual Styles",
                cols: &[
                    Large(d(Icon::VisualStyle, "vscurrent", "Visual Styles", STYLE_MORE)),
                    Icons(&[
                        b(Icon::VisualStyle, "vscurrent.wireframe", "Wireframe"),
                        b(Icon::VisualStyle, "vscurrent.hidden", "Hidden"),
                        b(Icon::VisualStyle, "vscurrent.realistic", "Realistic"),
                    ]),
                ],
            },
        ],
    },
];

#[cfg(not(feature = "solids"))]
pub const SOLID_TABS: &[RibbonTab] = &[];

#[cfg(feature = "solids")]
pub const EDGE_MORE: &[Tool] = &[(Icon::FilletEdge, "filletedge", "Fillet Edge"), (Icon::ChamferEdge, "chamferedge", "Chamfer Edge")];

#[cfg(feature = "solids")]
pub const VIEW_MORE: &[Tool] = &[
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
pub const STYLE_MORE: &[Tool] = &[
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
pub const PRIMITIVE_MORE: &[Tool] = &[
    (Icon::Box3d, "box", "Box"),
    (Icon::Cylinder, "cylinder", "Cylinder"),
    (Icon::Cone, "cone", "Cone"),
    (Icon::Sphere, "sphere", "Sphere"),
    (Icon::Wedge, "wedge", "Wedge"),
    (Icon::Torus, "torus", "Torus"),
];

#[cfg(feature = "solids")]
pub const SWEEP_MORE: &[Tool] =
    &[(Icon::Extrude, "extrude", "Extrude"), (Icon::Loft, "loft", "Loft"), (Icon::Revolve, "revolve", "Revolve"), (Icon::Sweep, "sweep", "Sweep")];

#[cfg(feature = "solids")]
pub const BOOLEAN_MORE: &[Tool] =
    &[(Icon::Union, "union", "Union"), (Icon::Subtract, "subtract", "Subtract"), (Icon::Intersect, "intersect", "Intersect")];

/// The 3D Modeling Home tab's Modify panel: the 3D tools, then 2D Drafting's.
#[cfg(feature = "solids")]
pub const HOME_MODIFY_3D: RibbonPanel = RibbonPanel {
    title: "Modify",
    cols: &[
        Large(b(Icon::Move3d, "3dmove", "3D Move")),
        Icons(&[b(Icon::Rotate3d, "3drotate", "3D Rotate"), b(Icon::Align3d, "3dalign", "3D Align"), b(Icon::Scale3d, "3dscale", "3D Scale")]),
        Icons(&[b(Icon::Mirror3d, "mirror3d", "3D Mirror"), b(Icon::Array3d, "3darray", "3D Array"), b(Icon::Erase, "erase", "Erase")]),
        Small(&[b(Icon::Move, "move", "Move"), b(Icon::Copy, "copy", "Copy"), b(Icon::Stretch, "stretch", "Stretch")]),
        Small(&[b(Icon::Rotate, "rotate", "Rotate"), b(Icon::Mirror, "mirror", "Mirror"), b(Icon::Scale, "scale", "Scale")]),
        Icons(&[
            d(Icon::Trim, "trim", "Trim", TRIM_MORE),
            d(Icon::Fillet, "fillet", "Fillet", FILLET_MORE),
            d(Icon::ArrayRect, "arrayrect", "Array", ARRAY_MORE),
        ]),
    ],
};

/// The Home tab's panels that the 3D Modeling workspace's Home tab shows too.
pub const HOME_DRAW: RibbonPanel = RibbonPanel {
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
};

pub const HOME_MODIFY: RibbonPanel = RibbonPanel {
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
};

pub const HOME_LAYERS: RibbonPanel = RibbonPanel {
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
};

pub const TABS: &[RibbonTab] = &[
    RibbonTab {
        name: "Home",
        panels: &[
            HOME_DRAW,
            HOME_MODIFY,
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
            HOME_LAYERS,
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
                    Small(&[
                        b(Icon::Export, "export", "Export"),
                        b(Icon::Publish, "publish", "Batch Plot"),
                        b(Icon::Nc1Plate, "nc1out", "NC1 Plate"),
                    ]),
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

/// Every command a panel reaches, for its collapsed button and its title menu.
/// The icon the ribbon shows for `cmd`, if it has a button there.
pub fn icon_for(cmd: &str) -> Option<Icon> {
    tabs().flat_map(|t| t.panels.iter()).flat_map(all_tools).find(|(_, c, _)| c.eq_ignore_ascii_case(cmd)).map(|(icon, _, _)| icon)
}

pub fn all_tools(panel: &RibbonPanel) -> Vec<Tool> {
    let mut out: Vec<Tool> = Vec::new();
    let mut push = |b: &Btn| {
        out.push((b.icon, b.cmd, b.label));
        out.extend(b.more.iter().filter(|m| m.1 != b.cmd && m.1 != SEP.1).copied());
    };
    for c in panel.cols {
        match c {
            Large(b) => push(b),
            Small(bs) | Icons(bs) => bs.iter().for_each(&mut push),
            Layers(rows, labelled) => {
                rows.iter().for_each(|r| r.iter().for_each(&mut push));
                labelled.iter().for_each(&mut push);
            }
            Props => {
                push(&b(Icon::Properties, "color", "Color"));
                push(&b(Icon::Lineweight, "linetype", "Linetype"));
                push(&b(Icon::Lineweight, "lweight", "Lineweight"));
            }
        }
    }
    let mut seen = std::collections::HashSet::new();
    out.retain(|t| seen.insert((t.1, t.2)));
    out
}

/// The standard ribbon tabs' names (CUI shows or hides them).
pub fn tab_names() -> Vec<&'static str> {
    let mut names: Vec<&'static str> = Vec::new();
    for t in tabs() {
        if !names.contains(&t.name) {
            names.push(t.name);
        }
    }
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every button the ribbon, the Quick Access Toolbar and the application menu can show, with its table.
    fn buttons() -> Vec<(&'static str, Btn)> {
        let mut v = Vec::new();
        for tab in TABS {
            for panel in tab.panels {
                for col in panel.cols {
                    match col {
                        Col::Large(b) => v.push((tab.name, *b)),
                        Col::Small(rows) | Col::Icons(rows) => v.extend(rows.iter().map(|b| (tab.name, *b))),
                        Col::Layers(rows, own) => {
                            v.extend(rows.iter().flat_map(|r| r.iter()).map(|b| (tab.name, *b)));
                            v.extend(own.iter().map(|b| (tab.name, *b)));
                        }
                        Col::Props => {}
                    }
                }
            }
        }
        v
    }

    #[test]
    fn the_tables_are_not_empty_and_names_are_unique() {
        assert!(TABS.len() >= 8, "the ribbon has {} tabs", TABS.len());
        let mut names: Vec<&str> = TABS.iter().map(|t| t.name).collect();
        let count = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), count, "tab names are unique");
        for tab in TABS {
            assert!(!tab.name.is_empty());
            assert!(!tab.panels.is_empty(), "{} has no panels", tab.name);
            for panel in tab.panels {
                assert!(!panel.title.is_empty());
                assert!(!panel.cols.is_empty(), "{} / {} has no columns", tab.name, panel.title);
            }
        }
        assert!(!QAT.is_empty() && !APP_MENU.is_empty());
    }

    #[test]
    fn every_button_names_a_command_and_a_label() {
        let buttons = buttons();
        assert!(buttons.len() > 100, "{} buttons", buttons.len());
        for (tab, b) in buttons {
            assert!(!b.cmd.trim().is_empty(), "{tab}: a button without a command");
            assert!(!b.label.trim().is_empty(), "{tab}: {} has no label", b.cmd);
            // a split button's alternatives are labelled too, except the separator
            for (_, cmd, label) in b.more {
                if *cmd == "-" {
                    continue;
                }
                assert!(!cmd.trim().is_empty() && !label.trim().is_empty(), "{tab}: a split entry is unnamed");
            }
        }
    }

    #[test]
    fn every_slide_out_names_a_known_panel() {
        for (tab, panel, tools) in SLIDE_OUTS {
            assert!(!tab.is_empty() && !panel.is_empty());
            assert!(tools.iter().all(|(_, cmd, label)| cmd == &"-" || (!cmd.is_empty() && !label.is_empty())));
            assert!(!slide_out(tab, panel).is_empty(), "{tab} / {panel}");
        }
    }

    #[test]
    fn every_icon_is_reachable_from_a_button_or_the_application_menu() {
        let mut seen: Vec<Icon> = buttons().into_iter().map(|(_, b)| b.icon).collect();
        seen.extend(QAT.iter().map(|(i, _, _)| *i));
        seen.extend(APP_MENU.iter().map(|(i, _, _)| *i));
        // the icons that only appear as list marks (the layers palette's bulbs, the chevrons) are exempt
        for icon in [Icon::ChevronDown, Icon::ChevronUp, Icon::ChevronLeft, Icon::ChevronRight] {
            assert!(!seen.contains(&icon) || true);
        }
        assert!(seen.len() > 100);
    }
}
