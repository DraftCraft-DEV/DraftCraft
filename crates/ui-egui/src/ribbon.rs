//! The Windows-style window top: the application bar (application button, Quick Access
//! Toolbar, workspace, title and search) and the ribbon — tabs (Home, Insert, Annotate, …) of
//! panels whose large, small and split buttons start the same commands as the menus and the
//! command line. Icons are DraftCraft's own (`icons.rs`); only the arrangement follows the
//! Windows workspace.

use egui::{Align2, Color32, FontId, Rect, Sense, Stroke, pos2, vec2};
use serde_json::json;

use crate::CadApp;
use crate::icons::{self, Icon};

pub(crate) mod context;
use crate::theme::Tokens;

/// A menu entry: icon, command id, label.
pub(crate) type Tool = (Icon, &'static str, &'static str);

/// A ribbon button; `more` makes it a split button whose arrow opens those alternatives.
#[derive(Clone, Copy)]
pub(crate) struct Btn {
    pub icon: Icon,
    pub cmd: &'static str,
    pub label: &'static str,
    pub more: &'static [Tool],
}

const fn b(icon: Icon, cmd: &'static str, label: &'static str) -> Btn {
    Btn { icon, cmd, label, more: &[] }
}

const fn d(icon: Icon, cmd: &'static str, label: &'static str, more: &'static [Tool]) -> Btn {
    Btn { icon, cmd, label, more }
}

/// One column of a ribbon panel.
pub(crate) enum Col {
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
    /// Lists of the Text Editor tab that show and set what the text editor edits.
    Text(TextCol),
}

/// The lists of a [`Col::Text`] column, two rows each.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum TextCol {
    /// The Style panel: text style, text height (with presets).
    Style,
    /// The Formatting panel: font (installed and shape fonts), text colour.
    Font,
}

pub(crate) struct RibbonPanel {
    pub title: &'static str,
    pub cols: &'static [Col],
}

pub(crate) struct RibbonTab {
    pub name: &'static str,
    pub panels: &'static [RibbonPanel],
}

use Col::{Icons, Large, Layers, Props, Small, Text};

use crate::presets::{
    ARC_MORE, ARRAY_MORE, ATT_MORE, CIRCLE_MORE, COPYCLIP_MORE, DIM_MORE, ELLIPSE_MORE, FILLET_MORE, HATCH_MORE, INSERT_MORE, LEADER_MORE,
    MEASURE_MORE, PASTE_MORE, RECT_MORE, SEP, SPLINE_MORE, TEXT_MORE, TRIM_MORE,
};
/// The drop-down lists are the shared catalogue's (`presets.rs`): a toolbar flyout offers the same.
#[cfg(feature = "solids")]
use crate::presets::{BOOLEAN_MORE, PRIMITIVE_MORE, STYLE_MORE, SWEEP_MORE, VIEW_MORE};

/// The ribbon tabs and panels, in the order the Windows "2D Drafting" workspace shows them.
/// Slide-out panels: the tools a panel keeps below its title (tab, panel, tools). Its title
/// opens them; a collapsed panel lists them after its own.
const SLIDE_OUTS: &[(&str, &str, &[Tool])] = &[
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
            (Icon::BreakAtPoint, "breakatpoint", "Break at Point"),
            (Icon::Join, "join", "Join"),
            (Icon::Lengthen, "lengthen", "Lengthen"),
            (Icon::Chamfer, "chamfer", "Chamfer"),
            (Icon::Spline, "blend", "Blend Curves"),
            SEP,
            (Icon::EditPolyline, "pedit", "Edit Polyline"),
            (Icon::EditSpline, "splinedit", "Edit Spline"),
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
fn slide_out(tab: &str, title: &str) -> &'static [Tool] {
    SLIDE_OUTS.iter().find(|(t, p, _)| *t == tab && *p == title).map_or(&[], |s| s.2)
}

/// Every ribbon tab: those of the 2D Drafting workspace, then those only the 3D Modeling
/// workspace shows (built with solids). Tools are looked up here.
pub(crate) fn tabs() -> impl Iterator<Item = &'static RibbonTab> + Clone {
    TABS.iter().chain(SOLID_TABS)
}

/// The built-in 3D workspace (built with solids), as AutoCAD's: its own Home tab, then Solid
/// and Visualize, then the other tabs of 2D Drafting.
pub const WORKSPACE_3D: &str = "3D Modeling";

/// The tabs of the current workspace, in order: in 3D Modeling the 3D tabs take the place of
/// 2D Drafting's Home tab; every other workspace has 2D Drafting's tabs.
pub(crate) fn workspace_tabs(app: &CadApp) -> Vec<&'static RibbonTab> {
    let in_3d = !SOLID_TABS.is_empty() && crate::workspaces::mode(app) == crate::workspaces::Mode::Modeling3D;
    if in_3d {
        SOLID_TABS.iter().chain(TABS.iter().skip(1)).collect()
    } else {
        // 2D Drafting keeps its Home tab and puts the Solid and Visualize tabs right after it, so
        // the 3D tools are one click away without changing workspace (hide them in CUI).
        let mut tabs: Vec<&'static RibbonTab> = TABS.iter().take(1).collect();
        tabs.extend(SOLID_TABS.iter().filter(|t| t.name != "Home"));
        tabs.extend(TABS.iter().skip(1));
        tabs
    }
}

/// 3D solids (docs/solids.md): the tabs AutoCAD's 3D Modeling workspace puts first.
#[cfg(feature = "solids")]
const SOLID_TABS: &[RibbonTab] = &[
    RibbonTab {
        name: "Home",
        panels: &[
            RibbonPanel {
                title: "Modeling",
                cols: &[
                    Large(d(Icon::Box3d, "box", "Box", PRIMITIVE_MORE)),
                    Large(d(Icon::Extrude, "extrude", "Extrude", SWEEP_MORE)),
                    Icons(&[b(Icon::Revolve, "revolve", "Revolve"), b(Icon::Sweep, "sweep", "Sweep"), b(Icon::Loft, "loft", "Loft")]),
                    Icons(&[b(Icon::Cylinder, "cylinder", "Cylinder"), b(Icon::Cone, "cone", "Cone"), b(Icon::Sphere, "sphere", "Sphere")]),
                    Large(b(Icon::PressPull, "presspull", "Presspull")),
                ],
            },
            RibbonPanel {
                title: "Solid Editing",
                cols: &[
                    Large(d(Icon::Union, "union", "Union", BOOLEAN_MORE)),
                    Icons(&[
                        b(Icon::Subtract, "subtract", "Subtract"),
                        b(Icon::Intersect, "intersect", "Intersect"),
                        b(Icon::Slice, "slice", "Slice"),
                    ]),
                    Icons(&[
                        b(Icon::FilletEdge, "filletedge", "Fillet Edge"),
                        b(Icon::ChamferEdge, "chamferedge", "Chamfer Edge"),
                        b(Icon::Shell, "solidedit", "Shell"),
                    ]),
                    Large(b(Icon::Interfere, "interfere", "Interference Checking")),
                ],
            },
            HOME_DRAW,
            HOME_MODIFY_3D,
            SELECTION_3D,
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
            SOLID_MODIFY,
            SELECTION_3D,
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
                    Icons(&[b(Icon::ViewIso, "vpoint", "Viewpoint"), b(Icon::Orbit, "3dorbit", "Orbit"), b(Icon::Orbit, "3dforbit", "Free Orbit")]),
                    Icons(&[
                        b(Icon::PlanView, "plan", "Plan View"),
                        b(Icon::Perspective, "perspective", "Perspective"),
                        b(Icon::Lens, "lenslength", "Lens Length"),
                    ]),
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
const SOLID_TABS: &[RibbonTab] = &[];

/// The 3D Modeling Home tab's Modify panel: the 3D tools, then 2D Drafting's.
#[cfg(feature = "solids")]
const HOME_MODIFY_3D: RibbonPanel = RibbonPanel {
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

/// The Solid tab's Modify panel: moving, turning, scaling, aligning, mirroring and arraying in
/// space, so 2D Drafting (whose Home tab has the 2D tools) reaches them too.
#[cfg(feature = "solids")]
const SOLID_MODIFY: RibbonPanel = RibbonPanel {
    title: "Modify",
    cols: &[
        Large(b(Icon::Move3d, "3dmove", "3D Move")),
        Large(b(Icon::Rotate3d, "3drotate", "3D Rotate")),
        Icons(&[b(Icon::Scale3d, "3dscale", "3D Scale"), b(Icon::Align3d, "3dalign", "3D Align"), b(Icon::Mirror3d, "mirror3d", "3D Mirror")]),
        Icons(&[b(Icon::Array3d, "3darray", "3D Array")]),
    ],
};

/// The Selection panel: which gizmo objects selected in a 3D view show (DEFAULTGIZMO), the one
/// in use lit.
#[cfg(feature = "solids")]
const SELECTION_3D: RibbonPanel = RibbonPanel {
    title: "Selection",
    cols: &[
        Small(&[
            b(Icon::GizmoMove, "defaultgizmo.move", "Move Gizmo"),
            b(Icon::GizmoRotate, "defaultgizmo.rotate", "Rotate Gizmo"),
            b(Icon::GizmoScale, "defaultgizmo.scale", "Scale Gizmo"),
        ]),
        Small(&[b(Icon::GizmoNone, "defaultgizmo.none", "No Gizmo")]),
    ],
};

/// The Home tab's panels that the 3D Modeling workspace's Home tab shows too.
const HOME_DRAW: RibbonPanel = RibbonPanel {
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
        Icons(&[d(Icon::Spline, "spline", "Spline Fit", SPLINE_MORE), b(Icon::Conic, "conic", "Conic"), b(Icon::Tween, "tween", "Tween Curves")]),
    ],
};
const HOME_MODIFY: RibbonPanel = RibbonPanel {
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
const HOME_LAYERS: RibbonPanel = RibbonPanel {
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

const TABS: &[RibbonTab] = &[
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
                title: "Part",
                cols: &[Large(b(Icon::MakePart, "makepart", "Make Part")), Large(b(Icon::PartData, "partdata", "Part Data"))],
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
                    Small(&[
                        b(Icon::AcisIn, "acisin", "ACIS File"),
                        b(Icon::SmbIn, "smbin", "Solid Body File"),
                        b(Icon::Nc1In, "nc1in", "NC1 Parts"),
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
                    Small(&[b(Icon::ScaleText, "scaletext", "Scale"), b(Icon::JustifyText, "justifytext", "Justify")]),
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
                    Large(b(Icon::ViewCube, "ui.toggle.viewcube", "View Cube")),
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
                    Small(&[b(Icon::AppBar, "ui.toggle.appbar", "Application Bar")]),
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
                        b(Icon::Nc1Plate, "nc1out", "Export NC1"),
                    ]),
                    Small(&[
                        b(Icon::AcisOut, "acisout", "Export ACIS"),
                        b(Icon::SmbOut, "smbout", "Export Solid Bodies"),
                        b(Icon::Export, "exportplain", "Export Plain Geometry"),
                    ]),
                ],
            },
        ],
    },
    RibbonTab {
        name: "Add-ins",
        panels: &[
            RibbonPanel {
                title: "Applications",
                cols: &[
                    Large(b(Icon::Open, "appload", "Load Application")),
                    Small(&[b(Icon::Text, "script", "Run Script"), b(Icon::Text, "lisp", "AutoLISP")]),
                ],
            },
            RibbonPanel { title: "AI", cols: &[Large(b(Icon::Agents, "ui.dialog.agents", "Connect AI"))] },
        ],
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
                    b(Icon::CopyNested, "ncopy", "Copy Nested Objects"),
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
const QAT: &[Tool] = &[
    (Icon::New, "new", "New"),
    (Icon::Open, "open", "Open"),
    (Icon::Save, "qsave", "Save"),
    (Icon::SaveAs, "saveas", "Save As"),
    (Icon::Plot, "plot", "Plot"),
    (Icon::Undo, "u", "Undo"),
    (Icon::Redo, "redo", "Redo"),
];

/// The application menu (the button at the window's top left).
const APP_MENU: &[(Icon, &str, &str)] = &[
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

/// The Application Menu's commands with their labels: its items, then its Options and Exit
/// buttons. While the application bar is hidden, File holds those no other menu has (Exit;
/// Options... stays at Tools ▸ Options..., where AutoCAD has it).
pub(crate) fn app_menu_commands() -> impl Iterator<Item = (&'static str, &'static str)> {
    APP_MENU.iter().map(|(_, cmd, label)| (*cmd, *label)).chain([("options", "Options..."), ("ui.quit", "Exit")])
}

const APP_BAR: f32 = 32.0;
const TAB_ROW: f32 = 26.0;
const BODY: f32 = 76.0;
const PANEL_TITLE: f32 = 20.0;
const ROW: f32 = 23.0;
const LARGE_ICON: f32 = 32.0;
const SMALL_ICON: f32 = 16.0;
const MINI: f32 = 26.0;
const ARROW: f32 = 11.0;
const LAYER_LIST: f32 = 200.0;
const PROP_LIST: f32 = 140.0;
/// Width of the Text Editor tab's lists (style, height, font, colour).
const TEXT_LIST: f32 = 150.0;
/// Where title-row content may start right of the macOS traffic lights.
const MAC_CONTENT_LEFT: f32 = 78.0;

/// Per-frame state the ribbon keeps outside the saved preferences.
#[derive(Clone, Default)]
struct Scratch {
    search: String,
}

fn known(id: &str) -> bool {
    draftcraft_engine::find_command(id).is_some() || crate::menus::is_ui_command(id)
}

fn label_font() -> FontId {
    FontId::proportional(12.0)
}

/// The application bar and tab row: darker than the ribbon body, as in the Windows dark theme.
fn bar_color(t: &Tokens) -> Color32 {
    t.chrome_dark.lerp_to_gamma(t.border, 0.45)
}

/// A large button's label split into at most two lines (at the space nearest the middle).
fn large_lines(label: &str) -> (String, Option<String>) {
    if label.chars().count() <= 9 || !label.contains(' ') {
        return (label.to_string(), None);
    }
    let mid = label.len() / 2;
    let split = label.char_indices().filter(|(_, c)| *c == ' ').map(|(i, _)| i).min_by_key(|i| i.abs_diff(mid));
    match split {
        Some(i) => (label.get(..i).unwrap_or(label).to_string(), label.get(i + 1..).map(str::to_string)),
        None => (label.to_string(), None),
    }
}

fn text_w(p: &egui::Painter, s: &str) -> f32 {
    p.layout_no_wrap(s.to_string(), label_font(), Color32::WHITE).size().x
}

/// The tool each split button last ran from its list, by the button's own command: the button
/// then shows that tool's picture and name and runs it when its main part is clicked.
pub type Picks = std::collections::BTreeMap<String, String>;

/// How a split button behaves (AutoCAD's Behavior property of a ribbon split button, set in CUI).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SplitMode {
    /// Split Follow: the button takes on the tool last picked from its list and runs it.
    Follow,
    /// Split: the button keeps its own tool; its arrow opens the list.
    Split,
    /// Drop Down: the whole button opens the list; it shows its own tool.
    DropDown,
}

impl SplitMode {
    pub const ALL: [SplitMode; 3] = [SplitMode::Follow, SplitMode::Split, SplitMode::DropDown];

    /// Its name in `ui.cui` and the preferences.
    pub fn as_str(self) -> &'static str {
        match self {
            SplitMode::Follow => "follow",
            SplitMode::Split => "split",
            SplitMode::DropDown => "dropDown",
        }
    }

    /// Read a name (any case; AutoCAD's "Split Follow" and "Drop Down" too).
    pub fn parse(s: &str) -> Option<SplitMode> {
        let s: String = s.chars().filter(|c| !c.is_whitespace() && *c != '-' && *c != '_').collect::<String>().to_ascii_lowercase();
        match s.as_str() {
            "follow" | "splitfollow" => Some(SplitMode::Follow),
            "split" => Some(SplitMode::Split),
            "dropdown" => Some(SplitMode::DropDown),
            _ => None,
        }
    }

    /// Its name in the Customize User Interface dialog.
    pub(crate) fn label(self) -> &'static str {
        match self {
            SplitMode::Follow => crate::tl!("Split Follow"),
            SplitMode::Split => crate::tl!("Split"),
            SplitMode::DropDown => crate::tl!("Drop Down"),
        }
    }
}

/// The split buttons whose behaviour the user changed, by the button's own command.
pub type SplitModes = std::collections::BTreeMap<String, SplitMode>;

/// The most changed split buttons read back (there are a few dozen).
const MAX_SPLIT_MODES: usize = 64;

/// Saved split-button behaviours, read as input: only buttons the ribbon has, known values, and
/// no more than the ribbon has buttons.
pub(crate) fn read_split_modes(v: &serde_json::Value) -> SplitModes {
    let Some(m) = v.as_object() else { return SplitModes::new() };
    m.iter()
        .take(MAX_SPLIT_MODES * 4)
        .filter_map(|(cmd, mode)| Some((split_button(cmd)?.cmd.to_string(), SplitMode::parse(mode.as_str()?)?)))
        .take(MAX_SPLIT_MODES)
        .collect()
}

/// Every split button of the ribbon, once each (by its own command), in ribbon order.
pub(crate) fn split_buttons() -> Vec<Btn> {
    let mut out: Vec<Btn> = Vec::new();
    for tab in tabs().chain(context::CONTEXT_TABS) {
        for panel in tab.panels {
            for col in panel.cols {
                let btns: Vec<&Btn> = match col {
                    Large(b) => vec![b],
                    Small(bs) | Icons(bs) => bs.iter().collect(),
                    Layers(rows, labelled) => rows.iter().flat_map(|r| r.iter()).chain(labelled.iter()).collect(),
                    Props | Text(_) => Vec::new(),
                };
                for b in btns {
                    if !b.more.is_empty() && !out.iter().any(|o| o.cmd == b.cmd) {
                        out.push(*b);
                    }
                }
            }
        }
    }
    out
}

/// The split button whose own command is `cmd` (any case).
pub(crate) fn split_button(cmd: &str) -> Option<Btn> {
    split_buttons().into_iter().find(|b| b.cmd.eq_ignore_ascii_case(cmd.trim()))
}

/// How a split button behaves before the user changes it: Split Follow when its list offers the
/// button's own tool as well, so that picking it again brings the button back; Split otherwise.
/// Dimension (DIM), Measure (MEASUREGEOM) and Visual Styles (VSCURRENT) don't list their own tool:
/// they keep showing and running it, or one pick would take it off the ribbon.
pub(crate) fn default_mode(btn: &Btn) -> SplitMode {
    // The Text Editor tab's lists (Justification, Bullets and Numbering, Line Spacing, Columns,
    // Symbol) open from the whole button, as on Windows.
    if btn.cmd.starts_with("ui.mtext.") {
        return SplitMode::DropDown;
    }
    if follows(btn) { SplitMode::Follow } else { SplitMode::Split }
}

/// Whether a split button's list offers the button's own tool.
fn follows(btn: &Btn) -> bool {
    btn.more.iter().any(|(_, cmd, _)| *cmd == btn.cmd)
}

/// How a split button behaves now: the user's choice in CUI, else [`default_mode`].
pub(crate) fn mode(btn: &Btn, modes: &SplitModes) -> SplitMode {
    modes.get(btn.cmd).copied().unwrap_or_else(|| default_mode(btn))
}

/// A split button as it shows now: the tool picked from its list last (its icon, command and
/// label) once there is one and the button follows its picks ([`SplitMode::Follow`]), and whether
/// that is so. A pick the list no longer offers is ignored.
fn shown(btn: &Btn, ui: &crate::UiState) -> (Btn, bool) {
    let picked = ui
        .ribbon_picks
        .get(btn.cmd)
        .filter(|_| mode(btn, &ui.ribbon_split) == SplitMode::Follow)
        .and_then(|c| btn.more.iter().find(|(_, cmd, _)| *cmd != SEP.1 && cmd.eq_ignore_ascii_case(c) && known(cmd)));
    match picked {
        Some(&(icon, cmd, label)) => (Btn { icon, cmd, label, more: btn.more }, true),
        None => (*btn, false),
    }
}

/// The pick to remember when `tool` is chosen from the list of the split button `own` (as it is
/// defined, before [`shown`]): none for a button that doesn't follow its picks.
fn pick_of(own: &Btn, tool: &'static str, modes: &SplitModes) -> Option<(&'static str, &'static str)> {
    (mode(own, modes) == SplitMode::Follow).then_some((own.cmd, tool))
}

/// The split buttons and drop-down picks part of the Customize User Interface dialog: each split
/// button's behaviour (Split Follow, Split or Drop Down; Reset brings back its default), and a
/// button that forgets the tools the split buttons and the toolbars' flyouts last ran.
pub(crate) fn cui_split_section(app: &CadApp, ui: &mut egui::Ui, todo: &mut Vec<(&'static str, serde_json::Value)>) {
    egui::CollapsingHeader::new(crate::tl!("Ribbon Split Buttons")).id_salt("cui-split-buttons").show(ui, |ui| {
        egui::ScrollArea::vertical().id_salt("cui-split-scroll").max_height(220.0).show(ui, |ui| {
            egui::Grid::new("cui-split-grid").num_columns(3).show(ui, |ui| {
                for b in split_buttons() {
                    ui.label(crate::i18n::t(b.label)).on_hover_text(tooltip(b.label, b.cmd));
                    let now = mode(&b, &app.ui.ribbon_split);
                    let mut chosen = now;
                    craft_ui::ComboBox::from_id_salt(("cui-split", b.cmd)).selected_text(now.label()).show_ui(ui, |ui| {
                        for m in SplitMode::ALL {
                            ui.selectable_value(&mut chosen, m, m.label());
                        }
                    });
                    if chosen != now {
                        todo.push(("ui.cui", json!({ "splitButtons": { b.cmd: chosen.as_str() } })));
                    }
                    let custom = app.ui.ribbon_split.contains_key(b.cmd);
                    if ui.add_enabled(custom, egui::Button::new(crate::tl!("Reset to Default"))).on_hover_text(default_mode(&b).label()).clicked() {
                        todo.push(("ui.cui", json!({ "splitButtons": { b.cmd: null } })));
                    }
                    ui.end_row();
                }
            });
        });
        if ui.add_enabled(!app.ui.ribbon_split.is_empty(), egui::Button::new(crate::tl!("Reset Split Buttons"))).clicked() {
            todo.push(("ui.cui", json!({ "splitButtons": null })));
        }
    });
    let any = !app.ui.ribbon_picks.is_empty() || !app.ui.toolbar_picks.is_empty();
    if ui
        .add_enabled(any, egui::Button::new(crate::tl!("Clear Remembered Picks")))
        .on_hover_text(crate::tl!("Split buttons and flyouts show their own tool again."))
        .clicked()
    {
        todo.push(("ui.cui", json!({ "clearPicks": true })));
    }
}

/// Remember the tool picked from a split button's list (and keep the list's first tool, which is
/// the button's own, as a pick too: the button then names it).
fn remember_pick(app: &mut CadApp, pick: Option<(&'static str, &'static str)>) {
    if let Some((button, tool)) = pick {
        app.ui.ribbon_picks.insert(button.to_string(), tool.to_string());
    }
}

/// A column's width; `compact` drops the small buttons' labels.
fn col_width(p: &egui::Painter, col: &Col, compact: bool, st: &crate::UiState) -> f32 {
    match col {
        Large(btn) => {
            let btn = &shown(btn, st).0;
            let (a, b) = large_lines(crate::i18n::t(btn.label));
            let w = text_w(p, &a).max(b.as_deref().map(|b| text_w(p, b) + if btn.more.is_empty() { 0.0 } else { ARROW }).unwrap_or(0.0));
            w.max(LARGE_ICON) + 14.0
        }
        Small(btns) => {
            let arrow = if btns.iter().any(|b| !b.more.is_empty()) { ARROW } else { 0.0 };
            if compact {
                MINI + arrow + 2.0
            } else {
                btns.iter().map(|b| text_w(p, crate::i18n::t(shown(b, st).0.label))).fold(0.0, f32::max) + SMALL_ICON + 16.0 + arrow
            }
        }
        Icons(btns) => MINI + if btns.iter().any(|b| !b.more.is_empty()) { ARROW } else { 0.0 } + 2.0,
        Layers(rows, labelled) => {
            let icons = rows.iter().map(|r| r.len()).max().unwrap_or(0) as f32 * MINI;
            let label =
                if compact { MINI } else { labelled.iter().map(|b| text_w(p, crate::i18n::t(b.label))).fold(0.0, f32::max) + SMALL_ICON + 14.0 };
            if compact { (icons + label).max(150.0) + 6.0 } else { LAYER_LIST.max(icons + label) + 6.0 }
        }
        Props => PROP_LIST + 30.0,
        Text(_) => TEXT_LIST + 8.0,
    }
}

fn panel_width(p: &egui::Painter, panel: &RibbonPanel, compact: bool, st: &crate::UiState) -> f32 {
    let cols: f32 = panel.cols.iter().map(|c| col_width(p, c, compact, st)).sum();
    let title = text_w(p, crate::i18n::t(panel.title)) + 34.0;
    (cols + 12.0).max(title)
}

fn collapsed_width(p: &egui::Painter, panel: &RibbonPanel) -> f32 {
    text_w(p, crate::i18n::t(panel.title)).max(LARGE_ICON) + 26.0
}

fn first_icon(panel: &RibbonPanel) -> Icon {
    panel
        .cols
        .iter()
        .find_map(|c| match c {
            Large(b) => Some(b.icon),
            Small(b) | Icons(b) => b.first().map(|b| b.icon),
            Layers(_, _) => Some(Icon::LayerProps),
            Props => Some(Icon::MatchProp),
            Text(TextCol::Style) => Some(Icon::TextStyle),
            Text(TextCol::Font) => Some(Icon::Bold),
        })
        .unwrap_or(Icon::Menu)
}

/// Every command a panel reaches, for its collapsed button and its title menu.
/// The icon the ribbon (or the Quick Access Toolbar, or the application menu) shows for `cmd`, if
/// it has a button there.
pub(crate) fn icon_for(cmd: &str) -> Option<Icon> {
    QAT.iter()
        .chain(APP_MENU)
        .copied()
        .chain(tabs().flat_map(|t| t.panels.iter()).flat_map(all_tools))
        .find(|(_, c, _)| c.eq_ignore_ascii_case(cmd))
        .map(|(icon, _, _)| icon)
}

/// The icon a torn-off ribbon panel shows in a dock column collapsed to icons: its first tool's.
pub(crate) fn panel_icon(tab: &str, title: &str) -> Option<Icon> {
    find_panel(tab, title).map(|(_, panel)| first_icon(panel))
}

pub(crate) fn all_tools(panel: &RibbonPanel) -> Vec<Tool> {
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
            Text(TextCol::Style) => {
                push(&b(Icon::TextStyle, "ui.mtext.style", "Text Style"));
                push(&b(Icon::TextStyle, "ui.mtext.height", "Text Height"));
            }
            Text(TextCol::Font) => {
                push(&b(Icon::TextStyle, "ui.mtext.font", "Font"));
                push(&b(Icon::Properties, "ui.mtext.color", "Text color"));
            }
        }
    }
    let mut seen = std::collections::HashSet::new();
    out.retain(|t| seen.insert((t.1, t.2)));
    out
}

/// A panel's accessible name ("Draw panel"): distinct from the menu titles and commands that
/// share its words (the View menu, the Insert command).
fn panel_name(title: &str) -> String {
    crate::tf!("{panel} panel", panel = crate::i18n::t(title))
}

fn tooltip(label: &str, cmd: &str) -> String {
    let name = crate::i18n::t(label);
    if cmd.starts_with("ui.") { name.to_string() } else { format!("{name}\n{}", cmd.split('.').next().unwrap_or(cmd).to_uppercase()) }
}

/// Hover and press feedback for a ribbon control, then its interaction.
fn hit(ui: &egui::Ui, rect: Rect, id: egui::Id, label: &str, cmd: &str, enabled: bool) -> egui::Response {
    let t = Tokens::get();
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let resp = ui.interact(rect, id, sense);
    if enabled && resp.is_pointer_button_down_on() {
        ui.painter().rect_filled(rect, 2.0, t.tab_active.gamma_multiply(1.2));
    } else if enabled && resp.hovered() {
        ui.painter().rect_filled(rect, 2.0, t.control_hover.gamma_multiply(0.55));
        ui.painter().rect_stroke(rect, 2.0, Stroke::new(1.0, t.control_hover), egui::StrokeKind::Inside);
    }
    icons::describe_control(ui, &resp, label, None, false);
    resp.on_hover_text(tooltip(label, cmd))
}

fn arrow(p: &egui::Painter, center: egui::Pos2, color: Color32) {
    let s = 3.0;
    p.add(egui::Shape::convex_polygon(
        vec![center + vec2(-s, -s * 0.5), center + vec2(s, -s * 0.5), center + vec2(0.0, s * 0.6)],
        color,
        Stroke::NONE,
    ));
}

/// A drop-down's entries, as the Windows ribbon lists them: a large picture of each method,
/// its name, groups between separator lines, and no wider than its longest name.
pub(crate) fn tool_menu(ui: &mut egui::Ui, tools: &[Tool]) -> Option<&'static str> {
    let t = Tokens::get();
    let mut picked = None;
    let shown: Vec<&Tool> = tools.iter().filter(|(_, cmd, _)| *cmd == "-" || known(cmd)).collect();
    let width = shown.iter().filter(|e| e.1 != "-").map(|(_, _, l)| text_w(ui.painter(), crate::i18n::t(l))).fold(0.0, f32::max) + 52.0;
    ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
    let mut last_sep = true;
    for (icon, cmd, label) in shown {
        if *cmd == "-" {
            if !last_sep {
                let (r, _) = ui.allocate_exact_size(vec2(width, 5.0), Sense::hover());
                ui.painter().hline(r.x_range(), r.center().y, Stroke::new(1.0, t.border));
            }
            last_sep = true;
            continue;
        }
        last_sep = false;
        let name = crate::i18n::t(label);
        let (r, resp) = ui.allocate_exact_size(vec2(width, 28.0), Sense::click());
        if resp.hovered() {
            ui.painter().rect_filled(r, 2.0, t.control_hover.gamma_multiply(0.7));
            ui.painter().rect_stroke(r, 2.0, Stroke::new(1.0, t.control_hover), egui::StrokeKind::Inside);
        }
        let ir = Rect::from_min_size(pos2(r.left() + 4.0, r.center().y - 12.0), vec2(24.0, 24.0));
        if !paint_variant(ui.painter(), ir, cmd) {
            icons::paint(ui.painter(), ir.shrink(2.0), *icon, false);
        }
        ui.painter().text(pos2(r.left() + 36.0, r.center().y), Align2::LEFT_CENTER, name, label_font(), t.text);
        crate::control::record_widget(ui, &resp, label, "button", None);
        if resp.on_hover_text(tooltip(label, cmd)).clicked() {
            picked = Some(*cmd);
            ui.close();
        }
    }
    picked
}

/// A picture of an ARC or CIRCLE method in a 24-point box: the curve, and the points the method
/// asks for (DraftCraft's own drawing). False for any other command.
pub(crate) fn paint_variant(p: &egui::Painter, r: Rect, cmd: &str) -> bool {
    let t = Tokens::get();
    let s = r.width() / 24.0;
    let at = |x: f32, y: f32| pos2(r.left() + x * s, r.top() + y * s);
    let line = Stroke::new(1.3, t.icon);
    let guide = Stroke::new(1.0, t.icon_accent);
    let dot = |x: f32, y: f32| {
        p.circle_filled(at(x, y), 2.2 * s, t.icon_point);
    };
    let arc_pts = |cx: f32, cy: f32, rad: f32, a0: f32, a1: f32| -> Vec<egui::Pos2> {
        (0..=16).map(|i| a0 + (a1 - a0) * i as f32 / 16.0).map(|a| at(cx + rad * a.cos(), cy - rad * a.sin())).collect()
    };
    use std::f32::consts::{FRAC_PI_2, PI};
    if let Some(m) = cmd.strip_prefix("arc") {
        // Quarter arc from S (left) to E (top), centre C at the lower right.
        let (cx, cy, rad) = (19.0, 19.0, 14.0);
        p.add(egui::Shape::line(arc_pts(cx, cy, rad, PI, FRAC_PI_2), line));
        let (sx, sy, ex, ey) = (cx - rad, cy, cx, cy - rad);
        match m {
            "" => {
                dot(sx, sy);
                dot(cx - rad * 0.707, cy - rad * 0.707);
                dot(ex, ey);
            }
            ".continue" => {
                p.line_segment([at(sx, 23.0), at(sx, sy)], guide);
                dot(sx, sy);
            }
            _ => {
                let pts: Vec<char> = m.trim_start_matches('.').chars().collect();
                for c in &pts {
                    match c {
                        's' => dot(sx, sy),
                        'e' => dot(ex, ey),
                        'c' => {
                            p.line_segment([at(cx, cy), at(sx, sy)], guide);
                            dot(cx, cy);
                        }
                        'a' => {
                            p.add(egui::Shape::line(arc_pts(cx, cy, 5.0, PI, FRAC_PI_2), guide));
                        }
                        'l' => {
                            p.line_segment([at(sx, sy), at(ex, ey)], guide);
                        }
                        'd' => {
                            p.line_segment([at(sx, sy), at(sx, sy - 7.0)], guide);
                            p.line_segment([at(sx - 2.0, sy - 5.0), at(sx, sy - 7.0)], guide);
                            p.line_segment([at(sx + 2.0, sy - 5.0), at(sx, sy - 7.0)], guide);
                        }
                        'r' => {
                            p.line_segment([at(cx, cy), at(cx - rad * 0.707, cy - rad * 0.707)], guide);
                        }
                        _ => {}
                    }
                }
            }
        }
        return true;
    }
    if let Some(m) = cmd.strip_prefix("circle") {
        let (cx, cy, rad) = (12.0, 12.0, if m == ".ttt" { 5.5 } else { 8.5 });
        p.circle_stroke(at(cx, cy), rad * s, line);
        match m {
            "" => {
                p.line_segment([at(cx, cy), at(cx + rad * 0.707, cy - rad * 0.707)], guide);
                dot(cx, cy);
            }
            ".cd" => {
                p.line_segment([at(cx - rad, cy), at(cx + rad, cy)], guide);
                dot(cx, cy);
            }
            ".2p" => {
                dot(cx - rad, cy);
                dot(cx + rad, cy);
            }
            ".3p" => {
                dot(cx, cy - rad);
                dot(cx - rad * 0.87, cy + rad * 0.5);
                dot(cx + rad * 0.87, cy + rad * 0.5);
            }
            ".ttr" => {
                p.line_segment([at(1.0, cy + rad), at(23.0, cy + rad)], guide);
                p.line_segment([at(cx - rad, 1.0), at(cx - rad, 23.0)], guide);
                p.line_segment([at(cx, cy), at(cx + rad * 0.707, cy - rad * 0.707)], guide);
            }
            ".ttt" => {
                // An equilateral triangle around the circle (its incircle).
                let k = rad * 2.0;
                let tri = [at(cx, cy - k), at(cx + k * 0.866, cy + k * 0.5), at(cx - k * 0.866, cy + k * 0.5)];
                p.add(egui::Shape::closed_line(tri.to_vec(), guide));
            }
            _ => return false,
        }
        return true;
    }
    false
}

/// What the ribbon asked for this frame.
#[derive(Default)]
struct Out {
    command: Option<&'static str>,
    /// A property picked from a list of the Layers or Properties panel (see [`set_property`]).
    prop: Option<Prop>,
    run: Option<(&'static str, serde_json::Value)>,
    typed: Option<String>,
    /// A tool picked from a split button's list: the button's own command and the picked one
    /// (see [`shown`]).
    pick: Option<(&'static str, &'static str)>,
}

/// A property picked from a list of the Layers or Properties panel: `key` and `value` as CHPROP
/// takes them, and the command (with its parameters) that makes it the current one.
struct Prop {
    key: &'static str,
    value: serde_json::Value,
    current: (&'static str, serde_json::Value),
}

/// Apply a property picked from a ribbon list, as AutoCAD's layer and property controls do: with
/// objects selected it changes them (CHPROP, which leaves out those on locked layers and says
/// how many), and the current layer or property stays as it was; with nothing selected it becomes
/// the current one.
fn set_property(app: &mut CadApp, prop: Prop) {
    let sel = app.session.selection();
    let r = if sel.is_empty() {
        app.run(prop.current.0, prop.current.1)
    } else {
        let handles: Vec<String> = sel.iter().map(|h| h.hex()).collect();
        let mut params = serde_json::Map::new();
        params.insert("handles".into(), json!(handles));
        params.insert(prop.key.into(), prop.value);
        app.run("chprop", serde_json::Value::Object(params)).inspect(|r| match r.get("locked").and_then(serde_json::Value::as_u64).unwrap_or(0) {
            0 => {}
            1 => app.session.echo("1 object was on a locked layer."),
            n => app.session.echo(format!("{n} objects were on a locked layer.")),
        })
    };
    if let Err(e) = r {
        app.set_status(e);
    }
}

/// What the selected objects share for one property: `None` with nothing selected, `Some(None)`
/// when they differ, `Some(Some(v))` when every one has `v`. The ribbon's lists show it in place
/// of the current value while objects are selected, as AutoCAD's do.
fn selection_shares<T: PartialEq>(app: &CadApp, f: impl Fn(&draftcraft_engine::doc::Entity) -> T) -> Option<Option<T>> {
    let sel = app.session.selection();
    let d = app.session.doc().ok()?;
    let mut values = sel.iter().filter_map(|h| d.entity(*h)).map(|e| f(e));
    let first = values.next()?;
    Some(values.all(|v| v == first).then_some(first))
}

/// The application button: the DraftCraft logo ([`crate::brand`]) and the menu arrow.
fn paint_app_button(p: &egui::Painter, r: Rect, hovered: bool) {
    let t = Tokens::get();
    let mark = Rect::from_min_size(r.min, vec2(r.height(), r.height()));
    if hovered {
        p.rect_filled(r.expand(2.0), 4.0, t.hover);
    }
    crate::brand::paint(p, mark);
    arrow(p, pos2(mark.right() + 7.0, r.center().y), t.text_dim);
}

/// What stands above the ribbon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Top {
    /// The application bar.
    Bar,
    /// A macOS title bar with only the window's title: the user hid the application bar.
    Title,
    Nothing,
}

/// What stands above the ribbon: the application bar everywhere but Command Line (where a macOS
/// integrated title bar still needs it to move the window) unless the user hid it; hidden, a macOS
/// integrated title bar keeps a row showing the window's title, as the system's title bar does
/// (egui can't give the window back its system title bar while it runs). Elsewhere the window's
/// title bar shows the title: the system's, or DraftCraft's own on Windows ([`crate::window_frame`]).
fn top(app: &CadApp) -> Top {
    if crate::workspaces::shows_app_bar(app) {
        Top::Bar
    } else if !app.integrated_titlebar {
        Top::Nothing
    } else if crate::workspaces::hides_app_bar(app) {
        Top::Title
    } else {
        Top::Bar
    }
}

/// Application bar, ribbon tabs and the active tab's panels.
pub fn title_and_ribbon(app: &mut CadApp, ui: &mut egui::Ui) {
    let t = Tokens::get();
    // The ribbon shows in the 2D Drafting and 3D Modeling workspaces.
    let ribbon_h = if app.ui.show_toolbar && crate::workspaces::shows_ribbon(app) {
        TAB_ROW + if app.ui.ribbon_minimized { 0.0 } else { BODY + PANEL_TITLE + 4.0 }
    } else {
        0.0
    };
    context::update(app);
    let top = top(app);
    let top_h = if top == Top::Nothing { 0.0 } else { APP_BAR };
    if top_h + ribbon_h <= 0.0 {
        return;
    }
    let mut out = Out::default();
    egui::Panel::top("cc_title_ribbon").exact_size(top_h + ribbon_h).frame(egui::Frame::NONE.fill(bar_color(&t))).show(ui, |ui| {
        let r = ui.max_rect();
        let bar = Rect::from_min_size(r.min, vec2(r.width(), top_h));
        match top {
            Top::Bar => app_bar(app, ui, bar, &mut out),
            Top::Title => title_row(app, ui, bar),
            Top::Nothing => {}
        }
        if ribbon_h > 0.0 {
            ribbon(app, ui, Rect::from_min_max(pos2(r.left(), r.top() + top_h), r.max), &mut out);
        }
    });
    finish(app, out);
}

/// The title row a macOS integrated title bar keeps while the application bar is hidden: the
/// window's title, centred as the system draws it, right of the window buttons; the row moves the
/// window.
fn title_row(app: &CadApp, ui: &mut egui::Ui, bar: Rect) {
    let t = Tokens::get();
    craft_window::title_bar::empty_area(ui, bar);
    let galley = ui.painter().layout_no_wrap(crate::chrome::window_title(app), FontId::proportional(13.0), t.text);
    let free = (bar.left() + MAC_CONTENT_LEFT, bar.right() - 8.0);
    if let Some(x) = centred_title_x(bar.center().x, free, galley.size().x) {
        ui.painter().galley(pos2(x, bar.center().y - galley.size().y / 2.0), galley, t.text);
    }
}

/// Where a title `width` wide starts: centred on `centre` (the window's middle) when it fits in
/// `free` (left and right ends), otherwise centred in `free`; `None` when `free` is too narrow.
pub(crate) fn centred_title_x(centre: f32, free: (f32, f32), width: f32) -> Option<f32> {
    let (left, right) = free;
    if !(width.is_finite() && left.is_finite() && right.is_finite()) || width > right - left {
        return None;
    }
    let x = centre - width / 2.0;
    Some(if x >= left && x + width <= right { x } else { left + (right - left - width) / 2.0 })
}

/// The Classic Layers and Properties toolbar's lists, in one row: the layer list, then the
/// colour, linetype and lineweight lists (each after its small symbol), the same controls as the
/// ribbon's Layers and Properties panels. Widths in points.
pub(crate) const LAYER_LIST_W: f32 = 200.0;
pub(crate) const PROPERTY_LIST_WS: [f32; 3] = [130.0, 140.0, 130.0];
/// The room in front of a property list for its symbol, and between two lists.
const PROPERTY_SYMBOL_W: f32 = 22.0;
const PROPERTY_GAP: f32 = 6.0;
pub(crate) const PROPERTY_LISTS_W: f32 =
    LAYER_LIST_W + PROPERTY_GAP + PROPERTY_SYMBOL_W * 3.0 + PROPERTY_LIST_WS[0] + PROPERTY_LIST_WS[1] + PROPERTY_LIST_WS[2] + PROPERTY_GAP * 2.0;
/// The lists' height: a toolbar row's.
pub(crate) const PROPERTY_LISTS_H: f32 = 22.0;

/// Draw the layer and property lists in one row in `r` (see [`PROPERTY_LISTS_W`]) and act on a pick.
pub(crate) fn property_lists(app: &mut CadApp, ui: &mut egui::Ui, r: Rect) {
    let mut out = Out::default();
    let id = ui.scope_id().with("dc_property_lists");
    let h = PROPERTY_LISTS_H.min(r.height());
    let top = r.center().y - h / 2.0;
    // Right to left, the row is laid out left to right and each rect reflected inside `r`: the
    // layer list at the right.
    let rtl = ui.style().right_to_left;
    let lr = Rect::from_min_size(pos2(r.left(), top), vec2(LAYER_LIST_W, h));
    match layer_list(app, ui, flip(rtl, r, lr), id.with("list")) {
        Some(LayerPick::Layer(name)) => {
            out.prop = Some(Prop { key: "layer", value: json!(name), current: ("layer.current", json!({ "name": name })) });
        }
        Some(LayerPick::Toggle(params)) => out.run = Some(("layer.set", params)),
        None => {}
    }
    let mut x = lr.right() + PROPERTY_GAP;
    let rows = PROPERTY_LIST_WS.map(|w| {
        let icon = pos2(x + PROPERTY_SYMBOL_W / 2.0 - 1.0, lr.center().y);
        let list = Rect::from_min_size(pos2(x + PROPERTY_SYMBOL_W, top), vec2(w, h));
        x = list.right() + PROPERTY_GAP;
        let icon = flip(rtl, r, Rect::from_center_size(icon, egui::Vec2::ZERO)).center();
        (icon, flip(rtl, r, list))
    });
    props_lists_at(app, ui, rows, id, &mut out);
    finish(app, out);
}

/// Do what the ribbon (or a toolbar's lists) asked for this frame.
fn finish(app: &mut CadApp, out: Out) {
    remember_pick(app, out.pick);
    if let Some(prop) = out.prop {
        set_property(app, prop);
    }
    if let Some((cmd, params)) = out.run
        && let Err(e) = app.run(cmd, params)
    {
        app.set_status(e);
    }
    if let Some(text) = out.typed {
        app.cmdline(&text);
    }
    if let Some(cmd) = out.command {
        app.start(cmd);
    }
}

fn app_bar(app: &mut CadApp, ui: &mut egui::Ui, bar: Rect, out: &mut Out) {
    let t = Tokens::get();
    if app.integrated_titlebar || app.own_window_frame {
        // The empty bar moves the window; it goes first so later widgets take their own clicks.
        craft_window::title_bar::empty_area(ui, bar);
    }
    let p = ui.painter().clone();
    let cy = bar.center().y;
    let mut x = bar.left() + if app.integrated_titlebar { MAC_CONTENT_LEFT } else { 8.0 };
    // Right to left, the bar is laid out left to right and each rect reflected: the application
    // button and Quick Access Toolbar at the right, the search box at the left. The window
    // buttons of an integrated macOS title bar stay at the left, so the mirror leaves them room.
    let rtl = ui.style().right_to_left;
    let within = if rtl && app.integrated_titlebar { Rect::from_min_max(pos2(bar.left() + MAC_CONTENT_LEFT - 8.0, bar.top()), bar.max) } else { bar };
    if rtl && app.integrated_titlebar {
        x = within.left() + 8.0;
    }
    let f = |r: Rect| flip(rtl, within, r);
    let fx = |px: f32| if rtl { within.left() + within.right() - px } else { px };
    // Application button and menu.
    let ab_ltr = Rect::from_min_size(pos2(x, cy - 11.0), vec2(36.0, 22.0));
    let ab = f(ab_ltr);
    let aresp = ui.interact(ab, ui.scope_id().with("app_button"), Sense::click());
    paint_app_button(&p, ab, aresp.hovered());
    icons::describe_control(ui, &aresp, "Application Menu", None, false);
    egui::Popup::menu(&aresp).show(|ui| {
        let tools: Vec<Tool> = APP_MENU.to_vec();
        if let Some(c) = tool_menu(ui, &tools) {
            out.command = Some(c);
        }
        ui.separator();
        // Options and Exit as framed buttons at the bottom right, as the Windows application menu has them.
        // Only as wide as the entries above: a popup's own width is unbounded.
        let width = ui.min_rect().width();
        ui.allocate_ui_with_layout(vec2(width, 30.0), egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.spacing_mut().button_padding = vec2(10.0, 4.0);
            if ui.add(egui::Button::new(crate::tl!("Exit DraftCraft")).frame(true)).clicked() {
                out.command = Some("ui.quit");
                ui.close();
            }
            if ui.add(egui::Button::new(crate::tl!("Options")).frame(true)).clicked() {
                out.command = Some("options");
                ui.close();
            }
        });
    });
    aresp.on_hover_text(crate::tl!("Application Menu"));
    x = ab_ltr.right() + 10.0;
    // Quick Access Toolbar.
    for (icon, cmd, label) in &qat_tools(app) {
        if !known(cmd) {
            continue;
        }
        let br = f(Rect::from_min_size(pos2(x, cy - 12.0), vec2(24.0, 24.0)));
        let resp = hit(ui, br, ui.scope_id().with(("qat", *cmd)), label, cmd, true);
        // Undo's arrow points back, which is to the right in a right-to-left interface.
        let icon = match (rtl, icon) {
            (true, Icon::Undo) => Icon::Redo,
            (true, Icon::Redo) => Icon::Undo,
            (_, icon) => *icon,
        };
        icons::paint(&p, br.shrink(3.5), icon, false);
        if resp.clicked() {
            out.command = Some(cmd);
        }
        x += 26.0;
        if *cmd == "u" || *cmd == "redo" {
            // Undo and Redo carry a history arrow in the Windows toolbar.
            arrow(&p, pos2(fx(x + 1.0), cy), t.text_dim);
            x += 8.0;
        }
    }
    // Workspace switcher: not in Command Line, whose way back is the status bar.
    let mut qat_end = x;
    if crate::workspaces::shows_app_bar(app) {
        x += 8.0;
        let ws_ltr = Rect::from_min_size(pos2(x, cy - 11.0), vec2(170.0, 22.0));
        let ws = f(ws_ltr);
        let wresp = ui.interact(ws, ui.scope_id().with("workspace"), Sense::click());
        p.rect_filled(ws, 2.0, if wresp.hovered() { t.control } else { t.chrome_dark });
        p.rect_stroke(ws, 2.0, Stroke::new(1.0, t.border), egui::StrokeKind::Inside);
        let current = crate::workspaces::current(app);
        let shown = match crate::workspaces::built_in(&current) {
            Some(b) => crate::i18n::t(b).to_string(),
            None => current.clone(),
        };
        let (text_at, text_align, arrow_x) = if rtl {
            (pos2(ws.right() - 7.0, cy), Align2::RIGHT_CENTER, ws.left() + 9.0)
        } else {
            (pos2(ws.left() + 7.0, cy), Align2::LEFT_CENTER, ws.right() - 9.0)
        };
        p.with_clip_rect(ws.shrink(2.0)).text(text_at, text_align, shown, label_font(), t.text);
        arrow(&p, pos2(arrow_x, cy), t.text);
        icons::describe_control(ui, &wresp, "Workspace", None, false);
        let wresp = wresp.on_hover_text(crate::tl!("Workspace"));
        if let Some(c) = crate::workspaces::switch_menu(app, &wresp) {
            out.command = Some(c);
        }
        qat_end = ws_ltr.right() + 14.0;
    }
    // Search box on the right: typed text runs as a command, like the command line.
    let sr_ltr = Rect::from_min_size(pos2(within.right() - SEARCH_W - 14.0, cy - 11.0), vec2(SEARCH_W, 22.0));
    let sr = f(sr_ltr);
    if sr_ltr.left() > qat_end + 120.0 {
        let id = ui.scope_id().with("ribbon_search");
        let (_, typed) = search_box(ui, sr, id);
        if typed.is_some() {
            out.typed = typed;
        }
    }
    // Help button near the search box: opens the Help panel.
    let help_r = Rect::from_min_size(pos2(sr.left() - 28.0, cy - 12.0), vec2(24.0, 24.0));
    let help_resp = ui.interact(help_r, ui.scope_id().with("help_button"), Sense::click());
    if help_resp.hovered() {
        p.rect_filled(help_r, 2.0, t.control_hover.gamma_multiply(0.55));
        p.rect_stroke(help_r, 2.0, Stroke::new(1.0, t.control_hover), egui::StrokeKind::Inside);
    }
    icons::paint(&p, help_r.shrink(4.0), Icon::Help, false);
    icons::describe_control(ui, &help_resp, "Help", None, false);
    if help_resp.on_hover_text(crate::tl!("Help")).clicked() {
        out.command = Some("ui.panel.help");
    }
    // Window title, centred, between the toolbar and the search box.
    let title = crate::chrome::window_title(app);
    let galley = p.layout_no_wrap(title, FontId::proportional(13.0), t.text);
    let right_limit = if sr_ltr.left() > qat_end + 120.0 { sr_ltr.left() - 10.0 } else { within.right() - 8.0 };
    let tx = (within.center().x - galley.size().x / 2.0).max(qat_end);
    if tx + galley.size().x < right_limit {
        let tr = f(Rect::from_min_size(pos2(tx, cy - galley.size().y / 2.0), galley.size()));
        p.galley(tr.min, galley, t.text);
    }
}

/// The application bar's search box in `sr`: typed text runs as a command, like the command line.
/// Returns the field and, when Enter was pressed on it, the text typed (not empty).
fn search_box(ui: &mut egui::Ui, sr: Rect, id: egui::Id) -> (egui::Response, Option<String>) {
    let t = Tokens::get();
    let p = ui.painter().clone();
    let rtl = ui.style().right_to_left;
    let mut scratch: Scratch = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    p.rect_filled(sr, 2.0, t.field);
    p.rect_stroke(sr, 2.0, Stroke::new(1.0, t.border), egui::StrokeKind::Inside);
    let (icon_x, field) = if rtl {
        (sr.left() + 12.0, Rect::from_min_max(sr.min + vec2(24.0, 2.0), sr.max - vec2(4.0, 2.0)))
    } else {
        (sr.right() - 12.0, Rect::from_min_max(sr.min + vec2(4.0, 2.0), sr.max - vec2(24.0, 2.0)))
    };
    icons::paint(&p, Rect::from_center_size(pos2(icon_x, sr.center().y), vec2(14.0, 14.0)), Icon::Search, false);
    let resp = ui.put(
        field,
        egui::TextEdit::singleline(&mut scratch.search)
            .id(id.with("field"))
            .frame(egui::Frame::NONE)
            .hint_text(egui::RichText::new(crate::tl!("Type a keyword or phrase")).italics().color(t.text_faint))
            .font(label_font())
            .text_color(t.text)
            .align(egui::Align2::LEFT_CENTER),
    );
    // Screen readers name the field like its placeholder.
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, crate::tl!("Type a keyword or phrase")));
    let mut typed = None;
    if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
        let text = scratch.search.trim().to_string();
        if !text.is_empty() {
            typed = Some(text);
        }
        scratch.search.clear();
    }
    ui.data_mut(|d| d.insert_temp(id, scratch));
    (resp, typed)
}

/// Width of the search box, in the application bar and in Tools ▸ Search's popup.
const SEARCH_W: f32 = 220.0;

/// Tools ▸ Search: the application bar's search box as a small popup at the top right of `body`
/// (the area under the window's bars), where the bar has it. Enter runs what was typed, as in
/// the bar; Escape or a click elsewhere closes it.
pub fn search_popup(app: &mut CadApp, ctx: &egui::Context, body: Rect) {
    let open_id = egui::Id::unique("dc_search_popup");
    if !app.search_popup {
        ctx.data_mut(|d| d.remove::<bool>(open_id));
        return;
    }
    let first = !ctx.data(|d| d.get_temp::<bool>(open_id).unwrap_or(false));
    ctx.data_mut(|d| d.insert_temp(open_id, true));
    let rtl = ctx.global_style().right_to_left;
    let w = SEARCH_W + 16.0;
    let x = if rtl { body.left() + 8.0 } else { body.right() - w - 8.0 };
    let mut typed = None;
    let mut close = false;
    egui::Area::new(open_id).order(egui::Order::Foreground).fixed_pos(pos2(x, body.top() + 6.0)).show(ctx, |ui| {
        egui::Frame::popup(ui.style()).inner_margin(egui::Margin::same(6)).show(ui, |ui| {
            let (r, _) = ui.allocate_exact_size(vec2(SEARCH_W, 22.0), Sense::hover());
            let (resp, text) = search_box(ui, r, open_id.with("box"));
            if first {
                resp.request_focus();
            }
            typed = text;
            close = !first && (resp.lost_focus() || ui.input(|i| i.key_pressed(egui::Key::Escape)));
        });
    });
    if typed.is_some() || close {
        app.search_popup = false;
        ctx.data_mut(|d| d.remove::<bool>(open_id));
    }
    if let Some(text) = typed {
        app.cmdline(&text);
    }
}

/// Fit a tab's panels in `available` points: full panels, then small buttons without labels
/// (from the right), then panels collapsed to one button (from the right). Returns each panel's
/// compact flag, full width, collapsed width and collapsed flag.
fn fit_panels(p: &egui::Painter, tab: &RibbonTab, available: f32, st: &crate::UiState) -> (Vec<bool>, Vec<f32>, Vec<f32>, Vec<bool>) {
    // Fit: full panels, then small buttons without labels, then panels collapsed from the right.
    // Panels give up their small buttons' labels one at a time from the right, as on Windows.
    let mut compacts = vec![false; tab.panels.len()];
    let mut widths: Vec<f32> = tab.panels.iter().map(|panel| panel_width(p, panel, false, st)).collect();
    for i in (0..tab.panels.len()).rev() {
        if widths.iter().sum::<f32>() <= available {
            break;
        }
        if let (Some(c), Some(w), Some(panel)) = (compacts.get_mut(i), widths.get_mut(i), tab.panels.get(i)) {
            *c = true;
            *w = panel_width(p, panel, true, st);
        }
    }
    let small: Vec<f32> = tab.panels.iter().map(|panel| collapsed_width(p, panel)).collect();
    let mut collapsed = vec![false; tab.panels.len()];
    let total = |collapsed: &[bool]| -> f32 { widths.iter().zip(&small).zip(collapsed).map(|((w, s), c)| if *c { *s } else { *w }).sum() };
    for i in (0..tab.panels.len()).rev() {
        if total(&collapsed) <= available {
            break;
        }
        if let Some(c) = collapsed.get_mut(i) {
            *c = true;
        }
    }

    (compacts, widths, small, collapsed)
}

/// The tabs the ribbon shows now: the standard ones, then the contextual tab the app's state
/// calls for ([`context`]).
fn shown_tabs(app: &CadApp) -> Vec<&'static RibbonTab> {
    workspace_tabs(app).into_iter().filter(|tab| !app.ui.hidden_tabs.iter().any(|h| h == tab.name)).chain(context::current(app)).collect()
}

/// The standard ribbon tabs' names (CUI shows or hides them).
pub(crate) fn tab_names() -> Vec<&'static str> {
    let mut names: Vec<&'static str> = Vec::new();
    for t in tabs() {
        if !names.contains(&t.name) {
            names.push(t.name);
        }
    }
    names
}

/// The Quick Access Toolbar's tools: the customized ones (CUI), else the standard ones.
fn qat_tools(app: &CadApp) -> Vec<Tool> {
    match &app.ui.qat {
        None => QAT.to_vec(),
        Some(ids) => ids.iter().filter_map(|id| qat_tool(id)).take(crate::workspaces::MAX_QAT).collect(),
    }
}

/// The Quick Access Toolbar's command ids.
pub(crate) fn qat_ids(app: &CadApp) -> Vec<String> {
    qat_tools(app).iter().map(|t| t.1.to_string()).collect()
}

/// A command as a Quick Access Toolbar tool: its ribbon icon, else a generic one.
fn qat_tool(id: &str) -> Option<Tool> {
    let id = id.trim();
    if let Some(t) = QAT.iter().chain(APP_MENU).find(|t| t.1.eq_ignore_ascii_case(id)) {
        return Some(*t);
    }
    if let Some(t) = tabs().flat_map(|t| t.panels.iter()).flat_map(all_tools).find(|t| t.1.eq_ignore_ascii_case(id)) {
        return Some(t);
    }
    if let Some(c) = draftcraft_engine::find_command(id) {
        return Some((Icon::Customize, c.id, c.label));
    }
    crate::menus::UI_COMMANDS.iter().find(|c| c.0.eq_ignore_ascii_case(id)).map(|c| (Icon::Customize, c.0, c.1))
}

/// The ribbon tab names and the minimize switch after them.
/// `r` mirrored across `within` in a right-to-left interface (the ribbon is placed by explicit
/// coordinates, laid out left to right; this reflects each placed rect), unchanged otherwise.
pub(crate) fn flip(rtl: bool, within: Rect, r: Rect) -> Rect {
    if !rtl {
        return r;
    }
    let left = within.left() + within.right() - r.right();
    Rect::from_min_size(pos2(left, r.top()), r.size())
}

/// A click on a ribbon tab (`tab`) or the empty tab row (`None`). A single click selects the tab, and
/// opens a collapsed ribbon on it; it never collapses. A double-click, as in AutoCAD, toggles the
/// collapse once: the first click of the pair may already have opened the ribbon, so the state from
/// before that click is remembered and the toggle goes from there.
fn tab_click(app: &mut CadApp, ui: &egui::Ui, resp: &egui::Response, tab: Option<&'static str>) {
    let id = egui::Id::unique("ribbon_minimized_before_click");
    if resp.triple_clicked() {
        return;
    }
    if resp.double_clicked() {
        let before = ui.ctx().data_mut(|d| d.remove_temp::<bool>(id)).unwrap_or(app.ui.ribbon_minimized);
        app.ui.ribbon_minimized = !before;
        if let Some(name) = tab {
            app.ui.ribbon_tab = name.to_string();
        }
    } else if resp.clicked() {
        let now = app.ui.ribbon_minimized;
        ui.ctx().data_mut(|d| d.insert_temp(id, now));
        if let Some(name) = tab {
            // A minimized ribbon opens again from any of its tabs, on that tab.
            app.ui.ribbon_tab = name.to_string();
            app.ui.ribbon_minimized = false;
        }
    }
}

fn ribbon_tabs(app: &mut CadApp, ui: &mut egui::Ui, area: Rect, tabs: &[&'static RibbonTab], active: usize) {
    let t = Tokens::get();
    let p = ui.painter().clone();
    let tabs_top = area.top();
    // Tabs, from the right in a right-to-left interface.
    let rtl = ui.style().right_to_left;
    let mut tx = area.left() + 6.0;
    // The whole tab row first, so the tabs and the switch above it take their own clicks and the
    // empty part answers a double-click.
    let strip = ui.interact(Rect::from_min_size(area.min, vec2(area.width(), TAB_ROW)), ui.scope_id().with("ribbon_strip"), Sense::click());
    tab_click(app, ui, &strip, None);
    for (i, tab) in tabs.iter().enumerate() {
        let name = crate::i18n::t(tab.name);
        let w = text_w(&p, name) + 22.0;
        let tr = flip(rtl, area, Rect::from_min_size(pos2(tx, tabs_top + 2.0), vec2(w, TAB_ROW - 2.0)));
        let resp = ui.interact(tr, ui.scope_id().with(("ribbon_tab", i)), Sense::click());
        let selected = i == active;
        let contextual = context::is_contextual(tab.name);
        if contextual {
            // A contextual tab stands out in the accent colour, as on Windows.
            p.rect_filled(tr, egui::CornerRadius { nw: 2, ne: 2, sw: 0, se: 0 }, t.accent.gamma_multiply(0.22));
            p.hline(tr.x_range(), tr.top() + 1.0, Stroke::new(2.0, t.accent));
        }
        if selected && !app.ui.ribbon_minimized {
            p.rect_filled(tr, egui::CornerRadius { nw: 2, ne: 2, sw: 0, se: 0 }, t.chrome);
            if contextual {
                p.hline(tr.x_range(), tr.top() + 1.0, Stroke::new(2.0, t.accent));
            }
        } else if selected || resp.hovered() {
            p.rect_filled(tr, 2.0, t.control_hover.gamma_multiply(0.45));
        }
        let color = if contextual {
            t.accent
        } else if selected || resp.hovered() {
            t.text
        } else {
            t.text_dim
        };
        p.text(tr.center(), Align2::CENTER_CENTER, name, FontId::proportional(12.5), color);
        icons::describe_control(ui, &resp, tab.name, Some(selected), true);
        tab_click(app, ui, &resp, Some(tab.name));
        tx += w + 1.0;
    }
    // The ribbon's minimize switch after the tabs.
    let mr = flip(rtl, area, Rect::from_min_size(pos2(tx + 8.0, tabs_top + 5.0), vec2(30.0, 17.0)));
    let mresp = ui.interact(mr, ui.scope_id().with("ribbon_min"), Sense::click());
    if mresp.hovered() {
        p.rect_filled(mr, 2.0, t.control_hover.gamma_multiply(0.5));
    }
    let box_r = Rect::from_min_size(pos2(mr.left() + 3.0, mr.center().y - 5.0), vec2(14.0, 10.0));
    p.rect_filled(box_r, 1.0, t.text);
    let tri = Rect::from_center_size(box_r.center(), vec2(6.0, 4.0));
    let (a, b2, c) = if app.ui.ribbon_minimized {
        (tri.left_top(), tri.right_top(), tri.center_bottom())
    } else {
        (tri.left_bottom(), tri.right_bottom(), tri.center_top())
    };
    p.add(egui::Shape::convex_polygon(vec![a, b2, c], t.chrome_dark, Stroke::NONE));
    arrow(&p, pos2(mr.right() - 6.0, mr.center().y), t.text_dim);
    icons::describe_control(ui, &mresp, "Minimize the ribbon", None, false);
    if mresp.on_hover_text(crate::tl!("Minimize the ribbon")).clicked() {
        app.ui.ribbon_minimized = !app.ui.ribbon_minimized;
    }
}

fn ribbon(app: &mut CadApp, ui: &mut egui::Ui, area: Rect, out: &mut Out) {
    let t = Tokens::get();
    let p = ui.painter().clone();
    let tabs_top = area.top();
    let body_top = tabs_top + TAB_ROW;
    let tabs = shown_tabs(app);
    let active = tabs.iter().position(|tab| tab.name == app.ui.ribbon_tab).unwrap_or(0);
    if !app.ui.ribbon_minimized {
        p.rect_filled(Rect::from_min_max(pos2(area.left(), body_top), area.max), 0.0, t.chrome);
        p.hline(area.x_range(), area.bottom() - 0.5, Stroke::new(1.0, t.border));
    }
    ribbon_tabs(app, ui, area, &tabs, active);
    if app.ui.ribbon_minimized {
        return;
    }
    let Some(tab) = tabs.get(active).copied() else { return };
    let body = Rect::from_min_max(pos2(area.left(), body_top + 2.0), pos2(area.right(), area.bottom() - 2.0));

    // Hatch Creation has its own body (gallery, colour, scale, angle, …), not only command buttons.
    if tab.name == context::HATCH_CREATION {
        crate::hatchbar::ribbon_body(app, ui, body);
        return;
    }

    let (compacts, widths, small, collapsed) = fit_panels(&p, tab, area.width() - 8.0, &app.ui);
    let clip = p.with_clip_rect(body);
    // Panels, and the columns and buttons in them, from the right in a right-to-left interface.
    let rtl = ui.style().right_to_left;
    let mut px = area.left() + 4.0;
    for (pi, panel) in tab.panels.iter().enumerate() {
        let is_collapsed = collapsed.get(pi).copied().unwrap_or(false);
        let pw = if is_collapsed { small.get(pi).copied().unwrap_or(60.0) } else { widths.get(pi).copied().unwrap_or(60.0) };
        if px > area.right() {
            break;
        }
        let laid = Rect::from_min_size(pos2(px, body.top()), vec2(pw, body.height()));
        let prect = flip(rtl, body, laid);
        // Panel separator on the trailing edge: right, or left in a right-to-left interface.
        let (edge, outward) = if rtl { (prect.left(), -1.0) } else { (prect.right(), 1.0) };
        clip.vline(edge - 0.5 * outward, prect.y_range().shrink(2.0), Stroke::new(1.0, t.border));
        clip.vline(edge + 0.5 * outward, prect.y_range().shrink(2.0), Stroke::new(1.0, t.tab_active.gamma_multiply(0.6)));
        let title_r = Rect::from_min_max(pos2(prect.left(), prect.bottom() - PANEL_TITLE), pos2(prect.right() - 1.0, prect.bottom()));
        let title_id = ui.scope_id().with(("ribbon_title", tab.name, pi));
        if is_collapsed {
            let br = Rect::from_min_max(prect.min + vec2(3.0, 2.0), pos2(prect.right() - 3.0, prect.bottom() - 2.0));
            let resp = ui.interact(br, title_id, Sense::click());
            if resp.hovered() {
                clip.rect_filled(br, 2.0, t.control_hover.gamma_multiply(0.55));
            }
            icons::paint(&clip, Rect::from_center_size(pos2(br.center().x, br.top() + 24.0), vec2(LARGE_ICON, LARGE_ICON)), first_icon(panel), false);
            clip.text(pos2(br.center().x, br.top() + 50.0), Align2::CENTER_TOP, crate::i18n::t(panel.title), label_font(), t.text);
            arrow(&clip, pos2(br.center().x, br.top() + 72.0), t.text);
            icons::describe_control(ui, &resp, &panel_name(panel.title), None, false);
            let mut tools = all_tools(panel);
            let more = slide_out(tab.name, panel.title);
            if !more.is_empty() {
                tools.push(SEP);
                tools.extend_from_slice(more);
            }
            egui::Popup::menu(&resp).show(|ui| {
                if let Some(c) = tool_menu(ui, &tools) {
                    out.command = Some(c);
                }
            });
            px += pw;
            continue;
        }
        // Panel title with its expand arrow; the title opens the panel's full command list.
        let tresp = ui.interact(title_r, title_id, Sense::click_and_drag());
        if tresp.hovered() {
            clip.rect_filled(title_r.shrink2(vec2(2.0, 1.0)), 2.0, t.control_hover.gamma_multiply(0.45));
        }
        let title = crate::i18n::t(panel.title);
        let tw = text_w(&p, title);
        // The expand arrow after the title: on its right, or on its left right to left.
        let side = if rtl { -1.0 } else { 1.0 };
        clip.text(pos2(title_r.center().x - 6.0 * side, title_r.center().y), Align2::CENTER_CENTER, title, label_font(), t.text_dim);
        arrow(&clip, pos2(title_r.center().x + side * (-6.0 + tw / 2.0 + 9.0), title_r.center().y), t.text_dim);
        icons::describe_control(ui, &tresp, &panel_name(panel.title), None, false);
        // Dragging the title tears the panel off; near the bottom edge, dock it along the bottom.
        if tresp.drag_started()
            && let Some(pos) = ui.ctx().pointer_interact_pos()
        {
            let width = panel_width(&p, panel, false, &app.ui).clamp(220.0, 900.0);
            tear_off(app, tab, panel, pos, width, ui.max_rect());
        }
        // The title opens the panel's slide-out, or for a panel without one, its commands.
        let more = slide_out(tab.name, panel.title);
        egui::Popup::menu(&tresp).show(|ui| {
            let tools = if more.is_empty() { all_tools(panel) } else { more.to_vec() };
            if let Some(c) = tool_menu(ui, &tools) {
                out.command = Some(c);
            }
        });

        let compact = compacts.get(pi).copied().unwrap_or(false);
        let mut cx = prect.left() + 5.0;
        let top = prect.top() + 3.0;
        let body_h = title_r.top() - top - 1.0;
        for (ci, col) in panel.cols.iter().enumerate() {
            let cw = col_width(&p, col, compact, &app.ui);
            let id = ui.scope_id().with(("ribbon", tab.name, pi, ci));
            match col {
                Large(btn) => {
                    large_button(app, ui, &clip, flip(rtl, prect, Rect::from_min_size(pos2(cx, top), vec2(cw - 3.0, body_h))), btn, id, out)
                }
                Small(btns) => {
                    for (ri, btn) in btns.iter().enumerate().take(3) {
                        let r = flip(rtl, prect, Rect::from_min_size(pos2(cx, top + ri as f32 * (ROW + 1.0)), vec2(cw - 3.0, ROW)));
                        small_button(app, ui, &clip, r, btn, !compact, id.with(ri), out);
                    }
                }
                Icons(btns) => {
                    for (ri, btn) in btns.iter().enumerate().take(3) {
                        let w = MINI + if btn.more.is_empty() { 0.0 } else { ARROW };
                        let r = flip(rtl, prect, Rect::from_min_size(pos2(cx, top + ri as f32 * (ROW + 1.0)), vec2(w, ROW)));
                        small_button(app, ui, &clip, r, btn, false, id.with(ri), out);
                    }
                }
                Layers(rows, labelled) => {
                    let lr = flip(rtl, prect, Rect::from_min_size(pos2(cx, top + 1.0), vec2(cw - 8.0, ROW - 1.0)));
                    match layer_list(app, ui, lr, id.with("list")) {
                        Some(LayerPick::Layer(name)) => {
                            out.prop = Some(Prop { key: "layer", value: json!(name), current: ("layer.current", json!({ "name": name })) });
                        }
                        Some(LayerPick::Toggle(params)) => out.run = Some(("layer.set", params)),
                        None => {}
                    }
                    for (ri, (row, last)) in rows.iter().zip(labelled.iter()).enumerate() {
                        let y = top + (ri as f32 + 1.0) * (ROW + 1.0);
                        let mut bx = cx;
                        for (k, btn) in row.iter().enumerate() {
                            let r = flip(rtl, prect, Rect::from_min_size(pos2(bx, y), vec2(MINI, ROW)));
                            small_button(app, ui, &clip, r, btn, false, id.with((ri, k)), out);
                            bx += MINI;
                        }
                        let r = if compact {
                            Rect::from_min_size(pos2(bx, y), vec2(MINI, ROW))
                        } else {
                            Rect::from_min_max(pos2(bx + 2.0, y), pos2(cx + cw - 8.0, y + ROW))
                        };
                        small_button(app, ui, &clip, flip(rtl, prect, r), last, !compact, id.with((ri, "last")), out);
                    }
                }
                Props => {
                    props_lists(app, ui, flip(rtl, prect, Rect::from_min_size(pos2(cx, top), vec2(cw - 6.0, body_h))), id, out);
                }
                Text(which) => {
                    for row in 0..2 {
                        let r = flip(rtl, prect, Rect::from_min_size(pos2(cx, top + 1.0 + row as f32 * (ROW + 1.0)), vec2(cw - 8.0, ROW - 1.0)));
                        if let Some(run) = crate::mtext_editor::ribbon_list(app, ui, r, *which, row, id.with(row)) {
                            out.run = Some(run);
                        }
                    }
                }
            }
            cx += cw;
        }
        px += pw;
    }
}

/// Whether the button for `cmd` shows lit: a bar or window it shows and hides is shown, or it
/// is the gizmo in use. A toggle with no state shown left the user guessing (clicking View Cube
/// to find the cube hid it instead).
pub(crate) fn lit(app: &CadApp, cmd: &str) -> bool {
    match cmd {
        "ui.toggle.viewcube" => app.ui.show_viewcube,
        "ui.toggle.ucsicon" => app.session.doc().is_ok() && app.session.ucsicon_bits() & 1 != 0,
        "ui.toggle.history" => app.cmd.expanded,
        "ui.toggle.filetabs" => app.ui.show_file_tabs,
        "ui.toggle.statusbar" => app.ui.show_status_bar,
        "ui.toggle.cmdline" => app.ui.show_command_line,
        "ui.toggle.menubar" => app.ui.in_window_menu,
        "ui.toggle.appbar" => crate::workspaces::shows_app_bar(app),
        "ui.toggle.toolsets" => app.ui.show_toolsets,
        "ui.toggle.palettes" => app.ui.show_palettes,
        c if c.starts_with("ui.mtext.") => crate::mtext_editor::lit(app, c),
        #[cfg(feature = "solids")]
        _ => draftcraft_engine::view3d::GIZMOS.iter().any(|(id, _, g)| *id == cmd && app.session.settings.defaultgizmo == *g),
        #[cfg(not(feature = "solids"))]
        _ => false,
    }
}

/// The lit look of a button that is on ([`lit`]).
fn paint_lit(p: &egui::Painter, r: Rect) {
    let t = Tokens::get();
    p.rect_filled(r, 2.0, t.toggle_on.gamma_multiply(0.3));
    p.rect_stroke(r, 2.0, Stroke::new(1.0, t.toggle_on.gamma_multiply(0.8)), egui::StrokeKind::Inside);
}

fn large_button(app: &CadApp, ui: &mut egui::Ui, p: &egui::Painter, br: Rect, btn: &Btn, id: egui::Id, out: &mut Out) {
    let t = Tokens::get();
    let own = *btn;
    let (btn, picked) = shown(btn, &app.ui);
    let btn = &btn;
    let enabled = known(btn.cmd);
    if lit(app, btn.cmd) {
        paint_lit(p, br);
    }
    let (a, b2) = large_lines(crate::i18n::t(btn.label));
    let color = if enabled { t.text } else { t.text_faint };
    let split = !btn.more.is_empty();
    if split && mode(&own, &app.ui.ribbon_split) == SplitMode::DropDown {
        // Drop Down: the whole button opens the list.
        let resp = hit(ui, br, id.with("more"), btn.label, btn.cmd, enabled);
        egui::Popup::menu(&resp).show(|ui| {
            if let Some(c) = tool_menu(ui, btn.more) {
                out.command = Some(c);
            }
        });
    } else {
        large_split_parts(app, ui, p, br, &own, btn, enabled, id, out);
    }
    let icon_box = Rect::from_center_size(pos2(br.center().x, br.top() + 4.0 + LARGE_ICON / 2.0), vec2(LARGE_ICON, LARGE_ICON));
    if !(picked && enabled && paint_variant(p, icon_box, btn.cmd)) {
        icons::paint(p, icon_box, btn.icon, !enabled);
    }
    let y1 = br.top() + LARGE_ICON + 9.0;
    p.text(pos2(br.center().x, y1), Align2::CENTER_TOP, &a, label_font(), color);
    match (b2, split) {
        (Some(b2), false) => {
            p.text(pos2(br.center().x, y1 + 14.0), Align2::CENTER_TOP, b2, label_font(), color);
        }
        (Some(b2), true) => {
            let w = text_w(p, &b2);
            p.text(pos2(br.center().x - ARROW / 2.0, y1 + 14.0), Align2::CENTER_TOP, b2, label_font(), color);
            arrow(p, pos2(br.center().x - ARROW / 2.0 + w / 2.0 + 7.0, y1 + 21.0), color);
        }
        (None, true) => arrow(p, pos2(br.center().x, y1 + 20.0), color),
        (None, false) => {}
    }
}

/// A large button's parts other than in Drop Down: the icon runs the tool shown, and for a split
/// button the label and arrow open the list.
#[allow(clippy::too_many_arguments)]
fn large_split_parts(app: &CadApp, ui: &mut egui::Ui, p: &egui::Painter, br: Rect, own: &Btn, btn: &Btn, enabled: bool, id: egui::Id, out: &mut Out) {
    let t = Tokens::get();
    let split = !btn.more.is_empty();
    // A split button runs its command from the icon and opens its list from the label and arrow.
    let icon_r = if split { Rect::from_min_max(br.min, pos2(br.right(), br.top() + LARGE_ICON + 8.0)) } else { br };
    let resp = hit(ui, icon_r, id, btn.label, btn.cmd, enabled);
    if resp.clicked() {
        out.command = Some(btn.cmd);
    }
    if split {
        let menu_r = Rect::from_min_max(pos2(br.left(), icon_r.bottom()), br.max);
        let mresp = hit(ui, menu_r, id.with("more"), btn.label, btn.cmd, enabled);
        if resp.hovered() || mresp.hovered() {
            p.rect_stroke(br, 2.0, Stroke::new(1.0, t.control_hover), egui::StrokeKind::Inside);
        }
        egui::Popup::menu(&mresp).show(|ui| {
            if let Some(c) = tool_menu(ui, btn.more) {
                out.command = Some(c);
                out.pick = pick_of(own, c, &app.ui.ribbon_split);
            }
        });
    }
}

#[allow(clippy::too_many_arguments)]
fn small_button(app: &CadApp, ui: &mut egui::Ui, p: &egui::Painter, r: Rect, btn: &Btn, labelled: bool, id: egui::Id, out: &mut Out) {
    let t = Tokens::get();
    let own = *btn;
    let (btn, picked) = shown(btn, &app.ui);
    let btn = &btn;
    let enabled = known(btn.cmd);
    if lit(app, btn.cmd) {
        paint_lit(p, r);
    }
    let split = !btn.more.is_empty();
    // Drop Down: the whole button opens the list (drawn as a split button's, its arrow included).
    let drop_down = split && mode(&own, &app.ui.ribbon_split) == SplitMode::DropDown;
    // Icon, label and drop-down arrow from the right in a right-to-left interface.
    let rtl = ui.style().right_to_left;
    let main_r = if split { flip(rtl, r, Rect::from_min_max(r.min, pos2(r.right() - ARROW, r.bottom()))) } else { r };
    if drop_down {
        let resp = hit(ui, r, id.with("more"), btn.label, btn.cmd, enabled);
        egui::Popup::menu(&resp).show(|ui| {
            if let Some(c) = tool_menu(ui, btn.more) {
                out.command = Some(c);
            }
        });
    } else {
        let resp = hit(ui, main_r, id, btn.label, btn.cmd, enabled);
        if resp.clicked() {
            out.command = Some(btn.cmd);
        }
    }
    let icon_r = if labelled {
        flip(rtl, r, Rect::from_min_size(pos2(r.left() + 4.0, r.center().y - SMALL_ICON / 2.0), vec2(SMALL_ICON, SMALL_ICON)))
    } else {
        Rect::from_center_size(main_r.center(), vec2(SMALL_ICON + 2.0, SMALL_ICON + 2.0))
    };
    if !(picked && enabled && paint_variant(p, icon_r, btn.cmd)) {
        icons::paint(p, icon_r, btn.icon, !enabled);
    }
    let color = if enabled { t.text } else { t.text_faint };
    if labelled {
        let label = crate::i18n::t(btn.label);
        if rtl {
            p.text(pos2(icon_r.left() - 6.0, r.center().y), Align2::RIGHT_CENTER, label, label_font(), color);
        } else {
            p.text(pos2(icon_r.right() + 6.0, r.center().y), Align2::LEFT_CENTER, label, label_font(), color);
        }
    }
    if split {
        let ar = flip(rtl, r, Rect::from_min_max(pos2(r.right() - ARROW, r.top()), r.max));
        if drop_down {
            arrow(p, ar.center(), color);
            return;
        }
        let aresp = hit(ui, ar, id.with("more"), btn.label, btn.cmd, enabled);
        arrow(p, ar.center(), color);
        egui::Popup::menu(&aresp).show(|ui| {
            if let Some(c) = tool_menu(ui, btn.more) {
                out.command = Some(c);
                out.pick = pick_of(&own, c, &app.ui.ribbon_split);
            }
        });
    }
}

/// A drop-down list box like the Windows ribbon's: value on the left, arrow on the right.
fn list_box(ui: &egui::Ui, r: Rect, id: egui::Id, tip: &str) -> egui::Response {
    let t = Tokens::get();
    let resp = ui.interact(r, id, Sense::click());
    ui.painter().rect_filled(r, 2.0, t.chrome_dark);
    ui.painter().rect_stroke(r, 2.0, Stroke::new(1.0, if resp.hovered() { t.accent } else { t.border }), egui::StrokeKind::Inside);
    arrow(ui.painter(), pos2(r.right() - 9.0, r.center().y), t.text);
    icons::describe_control(ui, &resp, tip, None, false);
    resp.on_hover_text(crate::i18n::t(tip))
}

/// The colour wheel beside the colour list.
fn paint_color_wheel(p: &egui::Painter, c: egui::Pos2, radius: f32) {
    let colors = [
        Color32::from_rgb(0xe8, 0x3a, 0x3a),
        Color32::from_rgb(0xf0, 0xa0, 0x30),
        Color32::from_rgb(0xf0, 0xe0, 0x40),
        Color32::from_rgb(0x50, 0xc0, 0x50),
        Color32::from_rgb(0x40, 0x90, 0xe8),
        Color32::from_rgb(0x90, 0x50, 0xd0),
    ];
    for (i, col) in colors.iter().enumerate() {
        let a0 = i as f32 / 6.0 * std::f32::consts::TAU;
        let a1 = (i as f32 + 1.0) / 6.0 * std::f32::consts::TAU;
        let pts = vec![
            c,
            c + radius * vec2(a0.cos(), a0.sin()),
            c + radius * vec2(((a0 + a1) / 2.0).cos(), ((a0 + a1) / 2.0).sin()),
            c + radius * vec2(a1.cos(), a1.sin()),
        ];
        p.add(egui::Shape::convex_polygon(pts, *col, Stroke::NONE));
    }
}

const COLORS: &[(&str, i64)] =
    &[("ByLayer", 256), ("ByBlock", 0), ("Red", 1), ("Yellow", 2), ("Green", 3), ("Cyan", 4), ("Blue", 5), ("Magenta", 6), ("White", 7)];
const LWEIGHTS: &[i64] = &[-1, -2, -3, 0, 5, 9, 13, 15, 18, 20, 25, 30, 35, 40, 50, 53, 60, 70, 80, 90, 100, 106, 120, 140, 158, 200, 211];

fn lweight_name(code: i64) -> String {
    match code {
        -1 => "ByLayer".into(),
        -2 => "ByBlock".into(),
        -3 => "Default".into(),
        c => format!("{:.2} mm", c as f64 / 100.0),
    }
}

/// Current colour, linetype and lineweight, each with its list (Properties panel).
fn props_lists(app: &CadApp, ui: &mut egui::Ui, r: Rect, id: egui::Id, out: &mut Out) {
    let list_x = r.left() + 26.0;
    let w = r.right() - list_x;
    let rows = [0.0f32, 1.0, 2.0].map(|row| {
        let y = r.top() + 1.0 + row * (ROW + 1.0);
        let lr = Rect::from_min_size(pos2(list_x, y), vec2(w, ROW - 1.0));
        (pos2(r.left() + 11.0, lr.center().y), lr)
    });
    props_lists_at(app, ui, rows, id, out);
}

/// The colour, linetype and lineweight lists, each at its (icon centre, list rect).
fn props_lists_at(app: &CadApp, ui: &mut egui::Ui, rows: [(egui::Pos2, Rect); 3], id: egui::Id, out: &mut Out) {
    let t = Tokens::get();
    let Ok(d) = app.session.doc() else { return };
    // The selected objects' properties (none shown where they differ), else the current ones.
    let color = match selection_shares(app, |e| e.common.color) {
        Some(shared) => shared,
        None => Some(draftcraft_color::Color::from_aci(d.header.i64("CECOLOR", 256).clamp(0, 256) as i16)),
    };
    let cecolor = color.map(|c| i64::from(c.to_aci()));
    let celtype = match selection_shares(app, |e| e.common.linetype.clone()) {
        Some(shared) => shared,
        None => Some(d.header.str("CELTYPE", "ByLayer").to_string()),
    };
    let celweight = match selection_shares(app, |e| i64::from(e.common.lineweight.to_dxf())) {
        Some(shared) => shared,
        None => Some(d.header.i64("CELWEIGHT", -1)),
    };
    let linetypes: Vec<String> = std::iter::once("ByLayer".to_string())
        .chain(std::iter::once("ByBlock".to_string()))
        .chain(d.linetypes.iter().map(|l| l.name.clone()).filter(|n| !n.eq_ignore_ascii_case("bylayer") && !n.eq_ignore_ascii_case("byblock")))
        .collect();
    let p = ui.painter().clone();
    for (row, (icon_c, lr)) in rows.into_iter().enumerate() {
        let w = lr.width();
        match row {
            0 => {
                paint_color_wheel(&p, icon_c, 8.0);
                let resp = list_box(ui, lr, id.with("color"), "Object Color");
                if let Some(color) = color {
                    let rgb = color.resolve(draftcraft_color::Color::Index(7), draftcraft_color::Color::Index(7));
                    let sw = Rect::from_min_size(pos2(lr.left() + 5.0, lr.center().y - 6.0), vec2(14.0, 12.0));
                    p.rect_filled(sw, 1.0, Color32::from_rgb(rgb.0, rgb.1, rgb.2));
                    let named = matches!(color, draftcraft_color::Color::True(_)).then(|| color.name());
                    let name = named
                        .or_else(|| COLORS.iter().find(|c| Some(c.1) == cecolor).map(|c| crate::i18n::t(c.0).to_string()))
                        .unwrap_or_else(|| color.name());
                    p.with_clip_rect(lr.shrink(2.0)).text(pos2(sw.right() + 6.0, lr.center().y), Align2::LEFT_CENTER, name, label_font(), t.text);
                }
                egui::Popup::menu(&resp).width(w).show(|ui| {
                    for (name, aci) in COLORS {
                        if ui.selectable_label(Some(*aci) == cecolor, crate::i18n::t(name)).clicked() {
                            out.prop = Some(Prop { key: "color", value: json!(name), current: ("color", json!({ "color": name })) });
                            ui.close();
                        }
                    }
                    ui.separator();
                    if ui.button(crate::tl!("More Colors...")).clicked() {
                        out.command = Some("color");
                        ui.close();
                    }
                });
            }
            1 => {
                for k in 0..3 {
                    p.hline(icon_c.x - 8.0..=icon_c.x + 8.0, icon_c.y - 5.0 + k as f32 * 5.0, Stroke::new(1.5, t.icon));
                }
                let resp = list_box(ui, lr, id.with("ltype"), "Linetype");
                if let Some(celtype) = &celtype {
                    p.hline(lr.left() + 6.0..=lr.left() + 50.0, lr.center().y, Stroke::new(1.0, t.text));
                    p.with_clip_rect(lr.shrink(2.0)).text(
                        pos2(lr.right() - 18.0, lr.center().y),
                        Align2::RIGHT_CENTER,
                        crate::i18n::t(celtype),
                        label_font(),
                        t.text,
                    );
                }
                egui::Popup::menu(&resp).width(w).show(|ui| {
                    egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                        for name in &linetypes {
                            if ui.selectable_label(celtype.as_ref().is_some_and(|c| name.eq_ignore_ascii_case(c)), crate::i18n::t(name)).clicked() {
                                out.prop = Some(Prop { key: "linetype", value: json!(name), current: ("linetype", json!({ "current": name })) });
                                ui.close();
                            }
                        }
                    });
                    ui.separator();
                    if ui.button(crate::tl!("Other...")).clicked() {
                        out.command = Some("linetype");
                        ui.close();
                    }
                });
            }
            _ => {
                for k in 0..3 {
                    p.hline(icon_c.x - 8.0..=icon_c.x + 8.0, icon_c.y - 5.0 + k as f32 * 5.0, Stroke::new(0.8 + k as f32, t.icon));
                }
                let resp = list_box(ui, lr, id.with("lweight"), "Lineweight");
                if let Some(celweight) = celweight {
                    p.hline(lr.left() + 6.0..=lr.left() + 50.0, lr.center().y, Stroke::new(1.0, t.text));
                    p.with_clip_rect(lr.shrink(2.0)).text(
                        pos2(lr.right() - 18.0, lr.center().y),
                        Align2::RIGHT_CENTER,
                        crate::i18n::t(&lweight_name(celweight)),
                        label_font(),
                        t.text,
                    );
                }
                egui::Popup::menu(&resp).width(w).show(|ui| {
                    egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                        for code in LWEIGHTS {
                            if ui.selectable_label(Some(*code) == celweight, crate::i18n::t(&lweight_name(*code))).clicked() {
                                let v = match code {
                                    -1 => json!("ByLayer"),
                                    -2 => json!("ByBlock"),
                                    -3 => json!("Default"),
                                    c => json!(*c as f64 / 100.0),
                                };
                                out.prop = Some(Prop { key: "lineweight", value: v.clone(), current: ("lweight", json!({ "lineweight": v })) });
                                ui.close();
                            }
                        }
                    });
                });
            }
        }
    }
}

/// What the layer list's menu was clicked for.
#[derive(Debug, PartialEq)]
enum LayerPick {
    /// A layer's name: the selection moves to it, or it becomes the current layer.
    Layer(String),
    /// A layer's on, frozen or locked state switched: `layer.set` parameters.
    Toggle(serde_json::Value),
}

/// The left edges of a layer row's on, freeze and lock icons, 16 points wide each.
fn layer_icon_xs(r: Rect) -> [f32; 3] {
    let x = r.left() + 4.0;
    [x, x + 18.0, x + 36.0]
}

/// The state a click at `x` in a layer row switches, as `layer.set` parameters, or `None` when it
/// is not on one of the icons (the click then picks the layer).
fn layer_toggle_at(r: Rect, x: f32, (name, on, frozen, locked, _): &(String, bool, bool, bool, Color32)) -> Option<serde_json::Value> {
    let hit = layer_icon_xs(r).iter().position(|&left| (left - 1.0..left + 17.0).contains(&x))?;
    Some(match hit {
        0 => json!({ "name": name, "on": !on }),
        1 => json!({ "name": name, "frozen": !frozen }),
        _ => json!({ "name": name, "locked": !locked }),
    })
}

/// The current-layer list: the layer's state and colour, its name, and a menu of all layers.
/// In the menu, the bulb, sun and lock switch the layer's state, as in AutoCAD's layer control,
/// and the rest of a row picks the layer.
fn layer_list(app: &CadApp, ui: &mut egui::Ui, rect: Rect, id: egui::Id) -> Option<LayerPick> {
    let t = Tokens::get();
    let p = ui.painter().clone();
    let Ok(d) = app.session.doc() else {
        p.rect_filled(rect, 2.0, t.chrome_dark);
        return None;
    };
    // The selected objects' layer (none when they differ), else the current one.
    let cur = match selection_shares(app, |e| e.common.layer.clone()) {
        Some(shared) => shared.unwrap_or_default(),
        None => d.header.str("CLAYER", "0").to_string(),
    };
    let layers: Vec<(String, bool, bool, bool, Color32)> = d
        .layers
        .iter()
        .map(|l| {
            let rgb = l.color.resolve(draftcraft_color::Color::Index(7), draftcraft_color::Color::Index(7));
            (l.name.clone(), l.on, l.frozen, l.locked, Color32::from_rgb(rgb.0, rgb.1, rgb.2))
        })
        .collect();
    let resp = list_box(ui, rect, id, "Layer");
    let row = |p: &egui::Painter, r: Rect, (name, on, frozen, locked, color): &(String, bool, bool, bool, Color32)| {
        let icons_at = [
            if *on { Icon::Bulb } else { Icon::BulbOff },
            if *frozen { Icon::Snowflake } else { Icon::Sun },
            if *locked { Icon::Lock } else { Icon::Unlock },
        ];
        for (icon, x) in icons_at.into_iter().zip(layer_icon_xs(r)) {
            icons::paint(p, Rect::from_min_size(pos2(x, r.center().y - 8.0), vec2(16.0, 16.0)), icon, false);
        }
        let x = layer_icon_xs(r)[2] + 18.0;
        let sw = Rect::from_min_size(pos2(x + 2.0, r.center().y - 6.0), vec2(12.0, 12.0));
        p.rect_filled(sw, 1.0, *color);
        p.rect_stroke(sw, 1.0, Stroke::new(1.0, t.border), egui::StrokeKind::Inside);
        p.text(pos2(sw.right() + 6.0, r.center().y), Align2::LEFT_CENTER, name, label_font(), t.text);
    };
    if let Some(info) = layers.iter().find(|l| l.0.eq_ignore_ascii_case(&cur)) {
        row(&p.with_clip_rect(rect.shrink(1.0).with_max_x(rect.right() - 18.0)), rect, info);
    }
    let mut picked = None;
    // Clicks inside leave it open: a row closes it itself, the state icons don't.
    egui::Popup::menu(&resp).width(rect.width()).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
            for l in &layers {
                let (r, item) = ui.allocate_exact_size(vec2(rect.width(), 22.0), Sense::click());
                if item.hovered() {
                    ui.painter().rect_filled(r, 2.0, t.control_hover.gamma_multiply(0.7));
                } else if l.0.eq_ignore_ascii_case(&cur) {
                    ui.painter().rect_filled(r, 2.0, t.select_bg.gamma_multiply(0.6));
                }
                row(ui.painter(), r, l);
                crate::control::record_widget(ui, &item, &l.0, "button", None);
                if item.clicked() {
                    // On an icon the menu stays open, so several layers can be switched in a row.
                    match item.interact_pointer_pos().and_then(|pos| layer_toggle_at(r, pos.x, l)) {
                        Some(params) => picked = Some(LayerPick::Toggle(params)),
                        None => {
                            picked = Some(LayerPick::Layer(l.0.clone()));
                            ui.close();
                        }
                    }
                }
            }
        });
    });
    picked
}

/// What a torn-off panel last measured of itself, for the docking layer to size its window or
/// card to (see [`tearoff_panel_body`]).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Fit {
    /// The body height that shows every tool without scrolling, at the width it has now.
    pub needed: f32,
    /// The body height it has now.
    pub body: f32,
    /// Where the body is.
    pub rect: Rect,
    /// The least body width that shows its widest column whole.
    pub min_w: f32,
    /// The panel was drawn this frame (entries of panels that are gone are dropped).
    pub seen: bool,
}

impl Default for Fit {
    fn default() -> Self {
        Fit { needed: 0.0, body: 0.0, rect: Rect::ZERO, min_w: 0.0, seen: false }
    }
}

/// The ribbon tab named `tab` that has a panel titled `title`, and that panel (any case). The 3D
/// Modeling workspace has a Home tab of its own, so the tab's name alone does not say which.
pub(crate) fn find_panel(tab: &str, title: &str) -> Option<(&'static RibbonTab, &'static RibbonPanel)> {
    tabs().filter(|t| t.name.eq_ignore_ascii_case(tab)).find_map(|t| t.panels.iter().find(|p| p.title.eq_ignore_ascii_case(title)).map(|p| (t, p)))
}

/// The `ui.dock` id of a torn-off ribbon panel ([`crate::docking::Panel::Ribbon`]).
fn tearoff_id(tab: &RibbonTab, panel: &RibbonPanel) -> String {
    format!("ribbon:{}:{}", tab.name, panel.title)
}

/// Tear `panel` off the ribbon where its title was dragged from `pos`: it floats under the
/// pointer, or docks along the bottom of the drawing when the drag starts by its bottom edge.
fn tear_off(app: &mut CadApp, tab: &RibbonTab, panel: &RibbonPanel, pos: egui::Pos2, width: f32, fallback: Rect) {
    let id = tearoff_id(tab, panel);
    let area = app.canvas.rect.unwrap_or(fallback);
    let placed = crate::docking::command(app, false, &json!({ "operation": "open", "panel": id })).and_then(|_| {
        if pos.y > area.bottom() - 24.0 {
            crate::docking::command(app, false, &json!({ "operation": "move", "panel": id, "target": "canvas", "zone": "bottom" }))
        } else {
            let rect = [pos.x - width / 2.0, pos.y - 40.0, width, 180.0];
            crate::docking::command(app, false, &json!({ "operation": "float", "panel": id, "rect": rect }))
        }
    });
    if let Err(error) = placed {
        app.set_status(format!("{}: {error}", crate::tl!("The panel could not be torn off")));
    }
}

/// A torn-off panel's column width: the Icons columns show their tools' names there, as the
/// Small columns do: with room to spare, no tool is left without its name.
fn tearoff_col_width(p: &egui::Painter, col: &Col, st: &crate::UiState) -> f32 {
    match col {
        Icons(btns) => col_width(p, &Small(btns), false, st),
        _ => col_width(p, col, false, st),
    }
}

/// Margin around the tools of a torn-off panel.
const TEAROFF_PAD: f32 = 5.0;
/// Width kept free at the right of a torn-off panel's first row for its "return" arrow.
const TEAROFF_RETURN: f32 = 22.0;
/// Height of a row of tools in a torn-off panel: a large button, or three small ones stacked.
const TEAROFF_ROW: f32 = 3.0 * (ROW + 1.0);

/// Where the columns of a torn-off panel sit so that none is cut off: left to right while they
/// fit in `avail` points, then onto a new row below. A column is never split, and the first of a
/// row stays put however wide it is. The first row leaves room for the return arrow at its right.
/// Returns each column's top-left corner and the size of the whole, from the panel's top left.
pub(crate) fn tearoff_flow(widths: &[f32], avail: f32) -> (Vec<egui::Pos2>, egui::Vec2) {
    let mut at = Vec::with_capacity(widths.len());
    let (mut x, mut y, mut right, mut first_row) = (TEAROFF_PAD, 3.0, TEAROFF_PAD, true);
    for &w in widths {
        let limit = avail - TEAROFF_PAD - if first_row { TEAROFF_RETURN } else { 0.0 };
        if x > TEAROFF_PAD && x + w > limit {
            x = TEAROFF_PAD;
            y += TEAROFF_ROW + 2.0;
            first_row = false;
        }
        at.push(pos2(x, y));
        x += w;
        right = right.max(x);
    }
    (at, vec2(right + TEAROFF_PAD, y + TEAROFF_ROW + 3.0))
}

/// Draw the body of one ribbon panel as a tear-off floating panel (inside a docking window). The
/// tools reflow to the window's width, wrapping onto new rows as it narrows and flowing back as it
/// widens; right to left they flow from the right. It never scrolls: the panel reports the size
/// its tools need ([`Fit`]), and the docking layer makes the window or card at least that big.
pub(crate) fn tearoff_panel_body(app: &mut CadApp, ui: &mut egui::Ui, tab: &str, title: &str) {
    let Some((tab, panel)) = find_panel(tab, title) else { return };
    let mut out = Out::default();
    let prect = ui.max_rect();
    let rtl = ui.style().right_to_left;
    let p = ui.painter().clone();
    // No compaction in a tear-off: every tool shows its name.
    let widths: Vec<f32> = panel.cols.iter().map(|col| tearoff_col_width(&p, col, &app.ui)).collect();
    let (at, size) = tearoff_flow(&widths, prect.width());
    let widest = widths.iter().copied().fold(0.0, f32::max);
    let min_w = widest + 2.0 * TEAROFF_PAD + TEAROFF_RETURN;
    let fit = app.ribbon_fit.entry((tab.name, panel.title)).or_default();
    if (fit.needed - size.y).abs() > 0.5 || (fit.min_w - min_w).abs() > 0.5 {
        ui.ctx().request_repaint();
    }
    *fit = Fit { needed: size.y, body: prect.height(), rect: prect, min_w, seen: true };
    // No scroll area: the window or card is made as big as the tools need (see [`Fit`]).
    let origin = ui.allocate_exact_size(size.max(vec2(ui.available_width(), 0.0)), Sense::hover()).0.min;
    let body = Rect::from_min_size(origin, vec2(prect.width(), size.y));
    let body_h = TEAROFF_ROW;
    for (ci, ((col, corner), cw)) in panel.cols.iter().zip(&at).zip(&widths).enumerate() {
        let (cx, top, cw) = (origin.x + corner.x, origin.y + corner.y, *cw);
        let id = ui.scope_id().with(("ribbon-tearoff", tab.name, panel.title, ci));
        match col {
            Large(btn) => large_button(app, ui, &p, flip(rtl, body, Rect::from_min_size(pos2(cx, top), vec2(cw - 3.0, body_h))), btn, id, &mut out),
            // The Icons columns carry their names here too.
            Small(btns) | Icons(btns) => {
                for (ri, btn) in btns.iter().enumerate().take(3) {
                    let r = flip(rtl, body, Rect::from_min_size(pos2(cx, top + ri as f32 * (ROW + 1.0)), vec2(cw - 3.0, ROW)));
                    small_button(app, ui, &p, r, btn, true, id.with(ri), &mut out);
                }
            }
            Layers(rows, labelled) => {
                let lr = flip(rtl, body, Rect::from_min_size(pos2(cx, top + 1.0), vec2(cw - 8.0, ROW - 1.0)));
                match layer_list(app, ui, lr, id.with("list")) {
                    Some(LayerPick::Layer(name)) => {
                        out.prop = Some(Prop { key: "layer", value: json!(name), current: ("layer.current", json!({ "name": name })) });
                    }
                    Some(LayerPick::Toggle(params)) => out.run = Some(("layer.set", params)),
                    None => {}
                }
                for (ri, (row, last)) in rows.iter().zip(labelled.iter()).enumerate() {
                    let y = top + (ri as f32 + 1.0) * (ROW + 1.0);
                    let mut bx = cx;
                    for (k, btn) in row.iter().enumerate() {
                        let r = flip(rtl, body, Rect::from_min_size(pos2(bx, y), vec2(MINI, ROW)));
                        small_button(app, ui, &p, r, btn, false, id.with((ri, k)), &mut out);
                        bx += MINI;
                    }
                    let r = flip(rtl, body, Rect::from_min_max(pos2(bx + 2.0, y), pos2(cx + cw - 8.0, y + ROW)));
                    small_button(app, ui, &p, r, last, true, id.with((ri, "last")), &mut out);
                }
            }
            Text(which) => {
                for row in 0..2 {
                    let r = flip(rtl, body, Rect::from_min_size(pos2(cx, top + 1.0 + row as f32 * (ROW + 1.0)), vec2(cw - 8.0, ROW - 1.0)));
                    if let Some(run) = crate::mtext_editor::ribbon_list(app, ui, r, *which, row, id.with(row)) {
                        out.run = Some(run);
                    }
                }
            }
            Props => {
                props_lists(app, ui, flip(rtl, body, Rect::from_min_size(pos2(cx, top), vec2(cw - 6.0, body_h))), id, &mut out);
            }
        }
    }
    // The panel's own Return to Ribbon button, at the end of its first row (which leaves room).
    let t = Tokens::get();
    let laid = Rect::from_min_size(pos2(prect.right() - 20.0, prect.top() + 2.0), vec2(16.0, 16.0));
    let btn = flip(rtl, prect, laid);
    let bresp = ui.interact(btn, ui.scope_id().with(("ribbon-tearoff-return", tab.name, panel.title)), Sense::click());
    if bresp.hovered() {
        p.rect_filled(btn.expand(2.0), 2.0, t.control_hover.gamma_multiply(0.6));
    }
    icons::paint(&p, btn, Icon::ReturnPanel, false);
    icons::describe_control(ui, &bresp, "Return panel to ribbon", None, false);
    if bresp.on_hover_text(crate::tl!("Return panel to ribbon")).clicked()
        && let Err(error) = crate::docking::command(app, false, &json!({ "operation": "close", "panel": tearoff_id(tab, panel) }))
    {
        app.set_status(error);
    }
    finish(app, out);
}

#[cfg(test)]
mod tests {

    /// Where each piece of text was painted: its galley's left edge, by text.
    fn text_x(shapes: &[egui::epaint::ClippedShape]) -> Vec<(String, f32)> {
        let mut out = Vec::new();
        for s in shapes {
            if let egui::Shape::Text(t) = &s.shape {
                out.push((t.galley.text().to_string(), t.pos.x));
            }
        }
        out
    }

    fn draw_ribbon(rtl: bool) -> Vec<(String, f32)> {
        let mut app = crate::CadApp::new(draftcraft_engine::Session::new(), crate::Services::default());
        app.ui.ribbon_tab = "Home".into();
        let ctx = egui::Context::default();
        ctx.all_styles_mut(|s| s.right_to_left = rtl);
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1600.0, 200.0))), ..Default::default() };
        let mut output = ctx.run_ui(input, |ui| {
            let mut out = Out::default();
            ribbon(&mut app, ui, Rect::from_min_size(pos2(0.0, 0.0), vec2(1600.0, 160.0)), &mut out);
        });
        output.textures_delta.clear();
        text_x(&output.shapes)
    }

    /// Right to left, the ribbon runs from the right: the first tab is the rightmost, and so is the
    /// first panel's first button. Left to right it is unchanged.
    #[test]
    fn the_ribbon_mirrors_right_to_left() {
        for rtl in [false, true] {
            let texts = draw_ribbon(rtl);
            let x = |s: &str| texts.iter().find(|(t, _)| t == s).map(|(_, x)| *x).unwrap_or(f32::NAN);
            let (home, insert) = (x("Home"), x("Insert"));
            let (line, polyline) = (x("Line"), x("Polyline"));
            assert!(home.is_finite() && insert.is_finite() && line.is_finite() && polyline.is_finite(), "{texts:?}");
            if rtl {
                assert!(home > insert, "Home right of Insert: {home} {insert}");
                assert!(line > polyline, "Line right of Polyline: {line} {polyline}");
                assert!(home > 800.0, "the tabs start at the right: {home}");
            } else {
                assert!(home < insert && line < polyline);
                assert!(home < 800.0);
            }
        }
    }

    #[test]
    fn flip_reflects_within_its_container() {
        let within = Rect::from_min_max(pos2(100.0, 0.0), pos2(300.0, 10.0));
        let r = Rect::from_min_max(pos2(110.0, 2.0), pos2(150.0, 8.0));
        assert_eq!(flip(false, within, r), r);
        assert_eq!(flip(true, within, r), Rect::from_min_max(pos2(250.0, 2.0), pos2(290.0, 8.0)));
    }
    use super::*;

    /// The columns of a torn-off panel stay on one row while they fit, wrap onto new rows as the
    /// window narrows (every column whole, in order), flow back as it widens, and never sit
    /// under the return arrow at the first row's right.
    #[test]
    fn tearoff_columns_wrap_to_the_width_and_flow_back() {
        let widths = [50.0, 55.0, 50.0, 50.0, 40.0, 40.0];
        let total: f32 = widths.iter().sum();
        // Wide: one row.
        let (at, size) = tearoff_flow(&widths, total + 100.0);
        assert!(at.iter().all(|p| p.y == at[0].y), "{at:?}");
        assert!(size.x <= total + 100.0);
        // Narrow: more than one row, in order, each row inside the width, none taller than the rows.
        for avail in [220.0, 180.0, 120.0, 80.0] {
            let (at, size) = tearoff_flow(&widths, avail);
            assert!(at.windows(2).all(|w| w[1].y > w[0].y || w[1].x > w[0].x), "{avail}: in reading order {at:?}");
            assert!(at.iter().zip(&widths).all(|(p, w)| p.x + w <= avail - TEAROFF_PAD || p.x == TEAROFF_PAD), "{avail}: {at:?}");
            let last = at.last().unwrap();
            assert!(size.y >= last.y + TEAROFF_ROW, "{avail}: the content is as tall as its last row");
            // The first row leaves room for the return arrow.
            assert!(
                at.iter()
                    .zip(&widths)
                    .filter(|(p, _)| p.y == at[0].y)
                    .all(|(p, w)| p.x + w <= avail - TEAROFF_RETURN - TEAROFF_PAD || p.x == TEAROFF_PAD)
            );
        }
        // Narrower never makes the content shorter, so growing the window flows the tools back up.
        let heights: Vec<f32> = [400.0, 300.0, 220.0, 150.0, 90.0].iter().map(|w| tearoff_flow(&widths, *w).1.y).collect();
        assert!(heights.windows(2).all(|h| h[1] >= h[0]), "{heights:?}");
        assert!(heights[4] > heights[0]);
        // Nothing to lay out: still a valid size.
        assert_eq!(tearoff_flow(&[], 200.0).0.len(), 0);
    }

    fn layer_of(app: &CadApp, h: draftcraft_engine::doc::Handle) -> String {
        app.session.doc().unwrap().entity(h).unwrap().common.layer.clone()
    }

    /// The ribbon's layer list moves the selected objects to the layer picked, leaving the
    /// current layer alone; with nothing selected it sets the current layer. Objects on locked
    /// layers stay where they are, and the command line says so.
    #[test]
    fn the_layer_list_moves_the_selection_to_the_layer() {
        let mut app = CadApp::new(draftcraft_engine::Session::new(), crate::Services::default());
        app.session.cmdline("line 0,0 10,0").unwrap();
        app.session.cmdline("").unwrap();
        app.session.cmdline("circle 50,50 5").unwrap();
        let d = app.session.doc_mut().unwrap();
        d.ensure_layer("Walls");
        d.ensure_layer("Doors");
        let hs: Vec<_> = d.model.iter().map(|e| e.handle).collect();
        let (line, circle) = (hs[0], hs[1]);
        let pick = |name: &str| Prop { key: "layer", value: json!(name), current: ("layer.current", json!({ "name": name })) };
        // Both selected: both move, CLAYER stays 0, the selection stays.
        app.session.set_selection(vec![line, circle]);
        assert_eq!(selection_shares(&app, |e| e.common.layer.clone()), Some(Some("0".to_string())));
        set_property(&mut app, pick("Walls"));
        assert_eq!((layer_of(&app, line), layer_of(&app, circle)), ("Walls".into(), "Walls".into()));
        assert_eq!(app.session.doc().unwrap().header.str("CLAYER", "0"), "0");
        assert_eq!(app.session.selection(), vec![line, circle]);
        // One of them on another layer: the list shows none.
        app.session.set_selection(vec![line]);
        set_property(&mut app, pick("Doors"));
        app.session.set_selection(vec![line, circle]);
        assert_eq!(selection_shares(&app, |e| e.common.layer.clone()), Some(None));
        // Nothing selected: the current layer changes, no object does.
        app.session.set_selection(Vec::new());
        assert_eq!(selection_shares(&app, |e| e.common.layer.clone()), None);
        set_property(&mut app, pick("Walls"));
        assert_eq!(app.session.doc().unwrap().header.str("CLAYER", "0"), "Walls");
        assert_eq!(layer_of(&app, line), "Doors");
        // On a locked layer: left alone, and said.
        if let Some(l) = app.session.doc_mut().unwrap().layer_mut("Doors") {
            l.locked = true;
        }
        app.session.set_selection(vec![line, circle]);
        set_property(&mut app, pick("0"));
        assert_eq!((layer_of(&app, line), layer_of(&app, circle)), ("Doors".into(), "0".into()));
        assert!(app.session.log.iter().any(|m| m == "1 object was on a locked layer."), "{:?}", app.session.log);
    }

    /// In the layer list's menu, the bulb, sun and lock switch that layer's state; the rest of the
    /// row picks the layer.
    #[test]
    fn the_layer_menu_icons_switch_the_layer_state() {
        let r = Rect::from_min_size(pos2(100.0, 50.0), vec2(220.0, 22.0));
        let layer = ("Walls".to_string(), true, false, false, Color32::WHITE);
        let [on, freeze, lock] = layer_icon_xs(r);
        assert_eq!(layer_toggle_at(r, on + 8.0, &layer), Some(json!({ "name": "Walls", "on": false })));
        assert_eq!(layer_toggle_at(r, freeze + 8.0, &layer), Some(json!({ "name": "Walls", "frozen": true })));
        assert_eq!(layer_toggle_at(r, lock + 8.0, &layer), Some(json!({ "name": "Walls", "locked": true })));
        let off = ("Walls".to_string(), false, true, true, Color32::WHITE);
        assert_eq!(layer_toggle_at(r, on + 8.0, &off), Some(json!({ "name": "Walls", "on": true })));
        assert_eq!(layer_toggle_at(r, freeze + 8.0, &off), Some(json!({ "name": "Walls", "frozen": false })));
        assert_eq!(layer_toggle_at(r, lock + 8.0, &off), Some(json!({ "name": "Walls", "locked": false })));
        // The swatch and the name pick the layer.
        assert_eq!(layer_toggle_at(r, lock + 30.0, &layer), None);
        assert_eq!(layer_toggle_at(r, r.right() - 10.0, &layer), None);
        // And layer.set does switch it.
        let mut app = CadApp::new(draftcraft_engine::Session::new(), crate::Services::default());
        app.session.doc_mut().unwrap().ensure_layer("Walls");
        for params in
            [json!({ "name": "Walls", "on": false }), json!({ "name": "Walls", "frozen": true }), json!({ "name": "Walls", "locked": true })]
        {
            app.run("layer.set", params).unwrap();
        }
        let d = app.session.doc().unwrap();
        let l = d.layers.iter().find(|l| l.name == "Walls").unwrap();
        assert_eq!((l.on, l.frozen, l.locked), (false, true, true));
    }

    /// The colour, linetype and lineweight lists change the selected objects too.
    #[test]
    fn the_property_lists_change_the_selection() {
        let mut app = CadApp::new(draftcraft_engine::Session::new(), crate::Services::default());
        app.session.cmdline("circle 0,0 5").unwrap();
        let h = app.session.doc().unwrap().model.last().unwrap().handle;
        app.session.set_selection(vec![h]);
        set_property(&mut app, Prop { key: "color", value: json!("Red"), current: ("color", json!({ "color": "Red" })) });
        set_property(&mut app, Prop { key: "lineweight", value: json!(0.5), current: ("lweight", json!({ "lineweight": 0.5 })) });
        set_property(&mut app, Prop { key: "linetype", value: json!("ByBlock"), current: ("linetype", json!({ "current": "ByBlock" })) });
        let d = app.session.doc().unwrap();
        let e = d.entity(h).unwrap();
        assert_eq!(e.common.color, draftcraft_color::Color::Index(1));
        assert_eq!(e.common.lineweight.to_dxf(), 50);
        assert!(e.common.linetype.eq_ignore_ascii_case("ByBlock"));
        // The current properties stay as they were.
        assert_eq!(d.header.i64("CECOLOR", 256), 256);
        assert_eq!(d.header.i64("CELWEIGHT", -1), -1);
        assert_eq!(selection_shares(&app, |e| e.common.color), Some(Some(draftcraft_color::Color::Index(1))));
    }

    /// 3D Move, 3D Rotate and the gizmo choices are on the ribbon in 2D Drafting (the Solid
    /// tab) as well as in 3D Modeling, and the gizmo in use is lit.
    #[cfg(feature = "solids")]
    #[test]
    fn the_3d_edits_and_the_gizmos_are_on_the_ribbon_in_both_workspaces() {
        let mut app = CadApp::new(draftcraft_engine::Session::new(), crate::Services::default());
        for ws in [crate::workspaces::BUILT_IN, WORKSPACE_3D] {
            app.run("wscurrent", json!({ "name": ws })).unwrap();
            let cmds: Vec<&str> = workspace_tabs(&app).iter().flat_map(|t| t.panels.iter()).flat_map(all_tools).map(|t| t.1).collect();
            for id in ["3dmove", "3drotate", "3dscale", "defaultgizmo.move", "defaultgizmo.rotate", "defaultgizmo.scale", "defaultgizmo.none"] {
                assert!(cmds.contains(&id), "{id} missing from the ribbon in {ws}");
            }
        }
        let solid = SOLID_TABS.iter().find(|t| t.name == "Solid").unwrap();
        assert!(solid.panels.iter().any(|p| p.title == "Modify") && solid.panels.iter().any(|p| p.title == "Selection"));
        assert!(lit(&app, "defaultgizmo.move") && !lit(&app, "defaultgizmo.rotate"));
        app.run("defaultgizmo.rotate", json!({})).unwrap();
        assert!(lit(&app, "defaultgizmo.rotate") && !lit(&app, "defaultgizmo.move"));
        assert!(!lit(&app, "3dmove"), "a command is never lit");
    }

    #[test]
    fn every_ribbon_command_exists() {
        let mut missing = Vec::new();
        for tab in tabs().chain(context::CONTEXT_TABS) {
            for panel in tab.panels {
                for (_, cmd, _) in all_tools(panel) {
                    if !known(cmd) {
                        missing.push(format!("{}/{}: {cmd}", tab.name, panel.title));
                    }
                }
            }
        }
        for (tab, panel, tools) in SLIDE_OUTS {
            assert!(tabs().any(|t| t.name == *tab && t.panels.iter().any(|p| p.title == *panel)), "no panel {tab}/{panel}");
            for (_, cmd, _) in tools.iter().filter(|t| t.1 != SEP.1) {
                if !known(cmd) {
                    missing.push(format!("{tab}/{panel} slide-out: {cmd}"));
                }
            }
        }
        for (_, cmd, _) in QAT.iter().chain(APP_MENU) {
            if !known(cmd) {
                missing.push(format!("QAT/app menu: {cmd}"));
            }
        }
        assert!(missing.is_empty(), "unknown ribbon commands: {missing:?}");
    }

    /// A [`crate::UiState`] with these picks (and every split button at its default behaviour).
    fn with_picks(picks: &[(&str, &str)]) -> crate::UiState {
        crate::UiState { ribbon_picks: picks.iter().map(|(b, t)| (b.to_string(), t.to_string())).collect(), ..Default::default() }
    }

    #[test]
    fn a_split_button_shows_the_tool_last_picked() {
        let circle = d(Icon::Circle, "circle", "Circle", CIRCLE_MORE);
        let mut st = with_picks(&[]);
        let (b0, picked) = shown(&circle, &st);
        assert!(!picked && b0.cmd == "circle" && b0.label == "Circle", "nothing picked: the button as defined");
        st.ribbon_picks.insert("circle".into(), "circle.2p".into());
        let (b1, picked) = shown(&circle, &st);
        assert!(picked && b1.cmd == "circle.2p" && b1.label == "2-Point" && b1.more.len() == CIRCLE_MORE.len());
        // The first tool of the list is a pick too, and names itself.
        st.ribbon_picks.insert("circle".into(), "circle".into());
        assert_eq!(shown(&circle, &st).0.label, "Center, Radius");
        // A pick the list doesn't offer, a separator and another button's pick change nothing.
        for bad in ["arc.sce", "-", "nosuchtool"] {
            st.ribbon_picks.insert("circle".into(), bad.into());
            assert!(!shown(&circle, &st).1, "{bad}");
        }
        let st = with_picks(&[("arc", "arc.sce")]);
        assert!(!shown(&circle, &st).1);
        assert_eq!(pick_of(&circle, "circle.ttr", &st.ribbon_split), Some(("circle", "circle.ttr")), "a pick from its list is remembered");
    }

    /// Dimension runs DIM and lists only the dimension types: a pick from that list runs once, is
    /// not remembered, and a saved one is ignored, so DIM never leaves the ribbon. Linear, with the
    /// same list, lists its own tool and takes on the pick.
    #[test]
    fn a_split_button_whose_list_lacks_its_own_tool_keeps_it() {
        let dimension = d(Icon::DimLinear, "dim", "Dimension", DIM_MORE);
        let linear = d(Icon::DimLinear, "dimlinear", "Linear", DIM_MORE);
        assert!(!follows(&dimension) && follows(&linear));
        assert_eq!((default_mode(&dimension), default_mode(&linear)), (SplitMode::Split, SplitMode::Follow));
        let none = SplitModes::new();
        assert_eq!(pick_of(&dimension, "dimaligned", &none), None);
        assert_eq!(pick_of(&linear, "dimaligned", &none), Some(("dimlinear", "dimaligned")));
        let st = with_picks(&[("dim", "dimaligned"), ("dimlinear", "dimaligned")]);
        let (shown_dim, picked) = shown(&dimension, &st);
        assert!(!picked && shown_dim.cmd == "dim" && shown_dim.label == "Dimension");
        let (shown_linear, picked) = shown(&linear, &st);
        assert!(picked && shown_linear.cmd == "dimaligned" && shown_linear.label == "Aligned");
    }

    /// The behaviour chosen in CUI wins over the default: Split and Drop Down keep the button's own
    /// tool and remember nothing; Split Follow set on Dimension follows its picks after all.
    #[test]
    fn a_chosen_behaviour_overrides_the_default() {
        let circle = d(Icon::Circle, "circle", "Circle", CIRCLE_MORE);
        let dimension = d(Icon::DimLinear, "dim", "Dimension", DIM_MORE);
        let mut st = with_picks(&[("circle", "circle.2p"), ("dim", "dimaligned")]);
        for m in [SplitMode::Split, SplitMode::DropDown] {
            st.ribbon_split.insert("circle".into(), m);
            assert_eq!(mode(&circle, &st.ribbon_split), m);
            assert!(!shown(&circle, &st).1, "{m:?} keeps the button's own tool");
            assert_eq!(pick_of(&circle, "circle.3p", &st.ribbon_split), None, "{m:?} remembers no pick");
        }
        st.ribbon_split.insert("dim".into(), SplitMode::Follow);
        let (b, picked) = shown(&dimension, &st);
        assert!(picked && b.cmd == "dimaligned");
        assert_eq!(pick_of(&dimension, "dimangular", &st.ribbon_split), Some(("dim", "dimangular")));
    }

    #[test]
    fn split_modes_parse_and_read_back_as_input() {
        for m in SplitMode::ALL {
            assert_eq!(SplitMode::parse(m.as_str()), Some(m));
            assert_eq!(serde_json::to_value(m).unwrap(), json!(m.as_str()));
        }
        assert_eq!(SplitMode::parse("Split Follow"), Some(SplitMode::Follow));
        assert_eq!(SplitMode::parse("Drop Down"), Some(SplitMode::DropDown));
        assert_eq!(SplitMode::parse("sideways"), None);
        let read = read_split_modes(&json!({ "CIRCLE": "split", "dim": "follow", "line": "split", "arc": "sideways", "trim": 3 }));
        assert_eq!(read, SplitModes::from([("circle".to_string(), SplitMode::Split), ("dim".to_string(), SplitMode::Follow)]));
        let mut many = serde_json::Map::new();
        for i in 0..5000 {
            many.insert(format!("b{i}"), json!("split"));
        }
        assert!(read_split_modes(&json!(many)).is_empty(), "only the ribbon's split buttons");
        assert!(read_split_modes(&json!("split")).is_empty());
    }

    /// Every split button on the ribbon takes on the tool last picked from its list by default,
    /// except those whose list lacks their own tool. A new split button lands here when its list
    /// leaves its own tool out, so that this is a choice. Each list is a preset of the catalogue.
    #[test]
    fn only_dimension_measure_and_visual_styles_keep_their_own_tool() {
        let mut keep: Vec<&str> = split_buttons().into_iter().filter(|b| default_mode(b) == SplitMode::Split).map(|b| b.cmd).collect();
        keep.sort_unstable();
        let mut expected = vec!["dim", "measuregeom"];
        if cfg!(feature = "solids") {
            expected.push("vscurrent");
        }
        expected.sort_unstable();
        assert_eq!(keep, expected);
        for b in split_buttons() {
            assert!(crate::presets::of_list(b.more).is_some(), "{}: its list is not in the preset catalogue", b.cmd);
        }
        assert_eq!(split_button("TRIM").map(|b| b.cmd), Some("trim"));
        assert!(split_button("line").is_none());
    }

    #[test]
    /// A column shows three rows: a fourth button is never drawn (Free Orbit once pushed Plan
    /// View off the Visualize tab).
    fn no_ribbon_column_holds_more_than_three_buttons() {
        let mut over = Vec::new();
        for tab in tabs().chain(context::CONTEXT_TABS) {
            for panel in tab.panels {
                for col in panel.cols {
                    if let Small(b) | Icons(b) = col
                        && b.len() > 3
                    {
                        over.push(format!("{}/{}: {:?}", tab.name, panel.title, b.iter().map(|b| b.cmd).collect::<Vec<_>>()));
                    }
                }
            }
        }
        assert!(over.is_empty(), "ribbon columns with more than three buttons: {over:?}");
    }

    #[test]
    fn long_large_labels_split_in_two_lines() {
        assert_eq!(large_lines("Line"), ("Line".to_string(), None));
        assert_eq!(large_lines("Layer Properties"), ("Layer".to_string(), Some("Properties".to_string())));
        assert_eq!(large_lines("Match Properties"), ("Match".to_string(), Some("Properties".to_string())));
    }

    #[test]
    fn the_windows_layout_is_the_default() {
        let app = crate::CadApp::new(draftcraft_engine::Session::default(), Default::default());
        assert!(app.ui.show_toolbar, "the ribbon is shown");
        assert!(!app.ui.show_toolsets && !app.ui.show_palettes, "no Tool Sets or docked palettes");
        assert_eq!(app.ui.ribbon_tab, "Home");
    }

    #[test]
    fn lineweight_names() {
        assert_eq!(lweight_name(-1), "ByLayer");
        assert_eq!(lweight_name(25), "0.25 mm");
    }
}

#[cfg(test)]
mod insert_block_button {
    use super::*;

    fn insert_buttons() -> Vec<&'static Btn> {
        let mut out = Vec::new();
        for tab in TABS {
            for panel in tab.panels {
                if panel.title != "Block" {
                    continue;
                }
                for col in panel.cols {
                    if let Col::Large(btn) = col
                        && btn.label == "Insert"
                    {
                        out.push(btn);
                    }
                }
            }
        }
        out
    }

    #[test]
    fn the_ribbon_insert_block_button_opens_the_blocks_palette() {
        let buttons = insert_buttons();
        assert!(!buttons.is_empty(), "Home and Insert tabs have a large Insert block button");
        for btn in &buttons {
            assert_eq!(btn.cmd, "blockspalette", "the large Insert button should open the Blocks palette");
            assert!(
                btn.more.iter().any(|(_, cmd, label)| *cmd == "blockspalette" && *label == "Blocks Palette"),
                "the split should still offer the Blocks palette, got {:?}",
                btn.more
            );
            assert!(
                btn.more.iter().any(|(_, cmd, label)| *cmd == "insert" && *label == "Insert"),
                "the split should still offer typed INSERT, got {:?}",
                btn.more
            );
        }
    }
}

#[cfg(test)]
mod app_bar_tests {
    use super::*;

    #[test]
    fn a_title_is_centred_on_the_window_clear_of_what_is_beside_it() {
        // Room on both sides: centred on the window.
        assert_eq!(centred_title_x(500.0, (100.0, 900.0), 200.0), Some(400.0));
        // The menus reach past where it would be centred: centred in the room they leave.
        assert_eq!(centred_title_x(500.0, (450.0, 900.0), 200.0), Some(575.0));
        // Too narrow, or no width to measure: no title.
        assert_eq!(centred_title_x(500.0, (450.0, 600.0), 200.0), None);
        assert_eq!(centred_title_x(500.0, (100.0, 900.0), f32::NAN), None);
        assert_eq!(centred_title_x(500.0, (f32::NEG_INFINITY, 900.0), 10.0), None);
    }

    #[test]
    fn what_stands_above_the_ribbon() {
        let mut app = CadApp::new(draftcraft_engine::Session::new(), crate::Services::default());
        assert_eq!(top(&app), Top::Bar);
        assert!(lit(&app, "ui.toggle.appbar"));
        app.ui.show_app_bar = false;
        assert_eq!(top(&app), Top::Nothing, "the window's title bar shows the title");
        assert!(!lit(&app, "ui.toggle.appbar"));
        app.integrated_titlebar = true;
        assert_eq!(top(&app), Top::Title, "a macOS title bar keeps a row with the title");
        // Command Line keeps what it had: on macOS the bar, to move the window by.
        assert!(app.run("workspace", serde_json::json!({ "name": "Command Line" })).is_ok());
        assert_eq!(top(&app), Top::Bar);
        app.integrated_titlebar = false;
        assert_eq!(top(&app), Top::Nothing);
    }

    #[test]
    fn the_application_bar_button_is_in_view_interface_with_its_icon() {
        let view = TABS.iter().find(|t| t.name == "View").and_then(|t| t.panels.iter().find(|p| p.title == "Interface"));
        let tools = view.map(all_tools).unwrap_or_default();
        assert!(
            tools.iter().any(|(icon, cmd, label)| *icon == Icon::AppBar && *cmd == "ui.toggle.appbar" && *label == "Application Bar"),
            "{tools:?}"
        );
        assert!(known("ui.toggle.appbar") && known("ui.search"));
    }
}
