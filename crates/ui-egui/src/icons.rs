//! DraftCraft's icon set, drawn in code (original work, MIT OR Apache-2.0 with the codebase).
//!
//! Icons are line drawings on a 24×24 design grid: light strokes for existing geometry, blue for
//! the geometry a command creates and orange dots for picked points.

use craft_ui::buttons::{ButtonVisuals, IconButton, IconButtonStyle};
use egui::{Color32, Painter, Pos2, Rect, Stroke, pos2};

use crate::theme::Tokens;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Icon {
    New,
    Open,
    /// Browse for a file: an open folder with three dots (the Blocks palette's Browse).
    Browse,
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
    /// Connect AI (MCP): a speech bubble with a stroke being drawn in it.
    Agents,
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
    /// JUSTIFYTEXT: a letter in its box of nine justification points, the point it is placed by
    /// moving from one corner to another.
    JustifyText,
    /// SCALETEXT: a small letter and the same letter larger, scaled about a base point.
    ScaleText,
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
    /// A torn-off panel going back up into the ribbon.
    ReturnPanel,
    /// The application bar along the top of the window: the application button, the Quick
    /// Access Toolbar and the search box.
    AppBar,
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
    /// The Text Editor tab's MText Justification: the nine attachment points.
    Justification,
    LineSpacing,
    /// The Paragraph dialog: a pilcrow.
    ParagraphDialog,
    AlignDistribute,
    TextColumns,
    BackgroundMask,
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
    // Variants of a drawing or editing tool, each drawn on its own so a toolbar column or a
    // drop-down tells them apart (the same icon in every workspace).
    EllipseArc,
    SplineCv,
    /// TWEEN: curves between two curves.
    Tween,
    Helix,
    Centerline,
    RevCloudPolygonal,
    RevCloudFreehand,
    CopyNested,
    BreakAtPoint,
    EditPolyline,
    EditSpline,
    // The object snap overrides with no drawing-area marker of their own: FROM, TT and NONE.
    SnapFrom,
    SnapTrack,
    SnapNone,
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
    Ducs,
    /// ACISIN and ACISOUT: a solid with an arrow into or out of it.
    AcisIn,
    AcisOut,
    /// SMBIN and SMBOUT: a drilled block with an arrow into or out of it.
    SmbIn,
    SmbOut,
    /// LENSLENGTH: a camera lens, seen from the front, with its field of view.
    Lens,
    /// PERSPECTIVE: the 3D view in perspective or parallel projection.
    Perspective,
    /// NC1OUT: a steel plate written for a cutting machine.
    Nc1Plate,
    /// NC1IN: steel plates coming in from their files.
    Nc1In,
    /// MAKEPART: a plate with its tag.
    MakePart,
    /// PARTDATA: a part's tag with its lines.
    PartData,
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
    /// The ViewCube (View ▸ Viewport Tools): a cube, its top face lit, on its compass ring.
    ViewCube,
    /// DEFAULTGIZMO's choices: the move gizmo's three arrows, the rotate gizmo's rings, the scale
    /// gizmo's handles, and the arrows struck out for no gizmo.
    GizmoMove,
    GizmoRotate,
    GizmoScale,
    GizmoNone,
}

struct Pen<'a> {
    p: &'a Painter,
    r: Rect,
    w: f32,
    base: Color32,
    acc: Color32,
    pt: Color32,
}

impl Pen<'_> {
    fn at(&self, x: f32, y: f32) -> Pos2 {
        let s = self.r.width() / 24.0;
        pos2(self.r.min.x + x * s, self.r.min.y + y * s)
    }
    fn sc(&self) -> f32 {
        self.r.width() / 24.0
    }
    fn st(&self, c: Color32) -> Stroke {
        Stroke::new(self.w, c)
    }
    fn l(&self, x1: f32, y1: f32, x2: f32, y2: f32) {
        self.p.line_segment([self.at(x1, y1), self.at(x2, y2)], self.st(self.base));
    }
    fn la(&self, x1: f32, y1: f32, x2: f32, y2: f32) {
        self.p.line_segment([self.at(x1, y1), self.at(x2, y2)], self.st(self.acc));
    }
    fn poly(&self, pts: &[(f32, f32)], closed: bool, c: Color32) {
        let mut v: Vec<Pos2> = pts.iter().map(|(x, y)| self.at(*x, *y)).collect();
        if closed && let Some(f) = v.first().copied() {
            v.push(f);
        }
        self.p.line(v, self.st(c));
    }
    fn c(&self, x: f32, y: f32, r: f32, c: Color32) {
        self.p.circle_stroke(self.at(x, y), r * self.sc(), self.st(c));
    }
    fn fill_c(&self, x: f32, y: f32, r: f32, c: Color32) {
        self.p.circle_filled(self.at(x, y), r * self.sc(), c);
    }
    /// Arc in degrees, counter-clockwise on screen (y up visually).
    fn arc(&self, x: f32, y: f32, r: f32, a0: f32, a1: f32, c: Color32) {
        let n = (((a1 - a0).abs() / 10.0).ceil() as usize).max(2);
        let pts: Vec<Pos2> = (0..=n)
            .map(|i| {
                let a = (a0 + (a1 - a0) * i as f32 / n as f32).to_radians();
                self.at(x + r * a.cos(), y - r * a.sin())
            })
            .collect();
        self.p.line(pts, self.st(c));
    }
    fn rect(&self, x: f32, y: f32, w: f32, h: f32, c: Color32) {
        self.poly(&[(x, y), (x + w, y), (x + w, y + h), (x, y + h)], true, c);
    }
    fn fill_rect(&self, x: f32, y: f32, w: f32, h: f32, c: Color32) {
        self.p.rect_filled(Rect::from_min_max(self.at(x, y), self.at(x + w, y + h)), 0.0, c);
    }
    fn dot(&self, x: f32, y: f32) {
        self.fill_c(x, y, 1.6, self.pt);
    }
    fn tri(&self, pts: [(f32, f32); 3], c: Color32) {
        self.p.add(egui::Shape::convex_polygon(pts.iter().map(|(x, y)| self.at(*x, *y)).collect(), c, Stroke::NONE));
    }
    fn arrow_tip(&self, x: f32, y: f32, dx: f32, dy: f32, c: Color32) {
        let l = (dx * dx + dy * dy).sqrt().max(1e-3);
        let (ux, uy) = (dx / l, dy / l);
        let (nx, ny) = (-uy, ux);
        self.tri([(x, y), (x - ux * 3.0 + nx * 1.4, y - uy * 3.0 + ny * 1.4), (x - ux * 3.0 - nx * 1.4, y - uy * 3.0 - ny * 1.4)], c);
    }
    /// A larger arrowhead than [`Pen::arrow_tip`]: `len` long, `half` wide either side.
    #[allow(clippy::too_many_arguments)]
    fn big_arrow(&self, x: f32, y: f32, dx: f32, dy: f32, len: f32, half: f32, c: Color32) {
        let l = (dx * dx + dy * dy).sqrt().max(1e-3);
        let (ux, uy) = (dx / l, dy / l);
        let (nx, ny) = (-uy, ux);
        self.tri([(x, y), (x - ux * len + nx * half, y - uy * len + ny * half), (x - ux * len - nx * half, y - uy * len - ny * half)], c);
    }
    fn text(&self, x: f32, y: f32, s: &str, size: f32, c: Color32) {
        self.p.text(self.at(x, y), egui::Align2::CENTER_CENTER, s, egui::FontId::proportional(size * self.sc()), c);
    }
}

/// Paint `icon` into `rect` (square), with `dim` for disabled.
pub fn paint(p: &Painter, rect: Rect, icon: Icon, dim: bool) {
    let t = Tokens::get();
    let alpha = |c: Color32| if dim { c.gamma_multiply(0.4) } else { c };
    let pen = Pen { p, r: rect, w: (rect.width() / 16.0).clamp(1.0, 1.6), base: alpha(t.icon), acc: alpha(t.icon_accent), pt: alpha(t.icon_point) };
    let (b, a) = (pen.base, pen.acc);
    paint_file_view(&pen, icon, b, a, dim);
    paint_document_tools(&pen, icon, b, a, dim);
    paint_draw_tools(&pen, icon, b, a, dim);
    paint_edit_tools(&pen, icon, b, a, dim);
    paint_dimensions(&pen, icon, b, a, dim);
    paint_block_tools(&pen, icon, b, a, dim);
    paint_layer_tools(&pen, icon, b, a, dim);
    paint_display_toggles(&pen, icon, b, a, dim);
    paint_navigation_controls(&pen, icon, b, a, dim);
    paint_constraints(&pen, icon, b, a, dim);
    paint_context_tools(&pen, icon, b, a);
    paint_solid_tools(&pen, icon, b, a);
    paint_variant_tools(&pen, icon, b, a);
}

/// An isometric box: front-left corner at the bottom `(x, y)`, sides `w` (right) and `d` (left)
/// at 30°, height `h`.
fn iso_box(pen: &Pen<'_>, x: f32, y: f32, w: f32, d: f32, h: f32, c: Color32) {
    let (cx, sx) = (0.866f32, 0.5f32);
    let r = (x + w * cx, y - w * sx);
    let l = (x - d * cx, y - d * sx);
    let back = (r.0 - d * cx, r.1 - d * sx);
    pen.poly(&[(x, y), r, (r.0, r.1 - h), (x, y - h)], true, c);
    pen.poly(&[(x, y), l, (l.0, l.1 - h), (x, y - h)], true, c);
    pen.poly(&[(x, y - h), (r.0, r.1 - h), (back.0, back.1 - h), (l.0, l.1 - h)], true, c);
}

/// An upright cylinder seen from slightly above: base and top ellipses and the two sides.
fn iso_cylinder(pen: &Pen<'_>, x: f32, y: f32, rx: f32, h: f32, c: Color32) {
    let ry = rx * 0.4;
    let ellipse = |cy: f32, from: f32, to: f32| {
        let n = 18;
        let pts: Vec<(f32, f32)> = (0..=n)
            .map(|i| {
                let t = (from + (to - from) * i as f32 / n as f32).to_radians();
                (x + rx * t.cos(), cy - ry * t.sin())
            })
            .collect();
        pen.poly(&pts, false, c);
    };
    ellipse(y - h, 0.0, 360.0);
    ellipse(y, 180.0, 360.0);
    pen.poly(&[(x - rx, y - h), (x - rx, y)], false, c);
    pen.poly(&[(x + rx, y - h), (x + rx, y)], false, c);
}

/// The variants of drawing and editing tools ([`Icon::EllipseArc`] … [`Icon::SnapNone`]).
fn paint_variant_tools(pen: &Pen<'_>, icon: Icon, b: Color32, a: Color32) {
    use Icon::*;
    match icon {
        EllipseArc => {
            // The upper part of an ellipse, its ends marked.
            let pts: Vec<(f32, f32)> = (0..=24)
                .map(|i| {
                    let ang = (200.0 + 140.0 * i as f32 / 24.0f32).to_radians();
                    (12.0 + 9.0 * ang.cos(), 14.0 + 6.0 * ang.sin())
                })
                .collect();
            pen.poly(&pts, false, a);
            if let (Some(s), Some(e)) = (pts.first(), pts.last()) {
                pen.dot(s.0, s.1);
                pen.dot(e.0, e.1);
            }
            pen.l(12.0, 14.0, 12.0, 20.0);
        }
        SplineCv => {
            // The control polygon with the curve inside it.
            let cv = [(3.0, 18.0), (8.0, 4.0), (16.0, 20.0), (21.0, 6.0)];
            pen.poly(&cv, false, b);
            let pts: Vec<(f32, f32)> = (0..=24)
                .map(|i| {
                    let t = i as f32 / 24.0;
                    let u = 1.0 - t;
                    let (b0, b1, b2, b3) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
                    (b0 * cv[0].0 + b1 * cv[1].0 + b2 * cv[2].0 + b3 * cv[3].0, b0 * cv[0].1 + b1 * cv[1].1 + b2 * cv[2].1 + b3 * cv[3].1)
                })
                .collect();
            pen.poly(&pts, false, a);
            for (x, y) in cv {
                pen.rect(x - 1.3, y - 1.3, 2.6, 2.6, b);
            }
        }
        Tween => {
            // Two curves, and two tweens between them blending one into the other.
            let wave = |i: usize| {
                let t = i as f32 / 24.0;
                (3.0 + 18.0 * t, 5.0 - 2.5 * (t * std::f32::consts::TAU).sin())
            };
            let bow = |i: usize| {
                let t = i as f32 / 24.0;
                (3.0 + 18.0 * t, 20.0 - 6.0 * (t * std::f32::consts::PI).sin())
            };
            let top: Vec<(f32, f32)> = (0..=24).map(wave).collect();
            let bottom: Vec<(f32, f32)> = (0..=24).map(bow).collect();
            pen.poly(&top, false, b);
            pen.poly(&bottom, false, b);
            for f in [1.0f32 / 3.0, 2.0 / 3.0] {
                let mid: Vec<(f32, f32)> = top.iter().zip(&bottom).map(|(p, q)| (p.0, p.1 + (q.1 - p.1) * f)).collect();
                pen.poly(&mid, false, a);
            }
        }
        Helix => {
            // A coil seen from the side: loops climbing to the right.
            let pts: Vec<(f32, f32)> = (0..=60)
                .map(|i| {
                    let t = i as f32 / 60.0;
                    let ang = t * 3.0 * std::f32::consts::TAU;
                    (5.0 + 14.0 * t + 2.5 * ang.cos(), 12.0 + 7.0 * ang.sin())
                })
                .collect();
            pen.poly(&pts, false, a);
        }
        Centerline => {
            // Two parallel edges and the long-short-long centreline between them.
            pen.l(3.0, 5.0, 21.0, 5.0);
            pen.l(3.0, 19.0, 21.0, 19.0);
            pen.la(2.0, 12.0, 9.0, 12.0);
            pen.la(11.0, 12.0, 13.0, 12.0);
            pen.la(15.0, 12.0, 22.0, 12.0);
        }
        RevCloudPolygonal => {
            // Scallops along a triangle's sides.
            let corners = [(12.0f32, 3.0f32), (21.0, 19.0), (3.0, 19.0)];
            for k in 0..3 {
                let (p, q) = (corners[k], corners[(k + 1) % 3]);
                for j in 0..3 {
                    let (t0, t1) = (j as f32 / 3.0, (j + 1) as f32 / 3.0);
                    let (x0, y0) = (p.0 + (q.0 - p.0) * t0, p.1 + (q.1 - p.1) * t0);
                    let (x1, y1) = (p.0 + (q.0 - p.0) * t1, p.1 + (q.1 - p.1) * t1);
                    let (mx, my) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
                    let r = ((x1 - x0).powi(2) + (y1 - y0).powi(2)).sqrt() / 2.0;
                    // The bump faces outward: away from the triangle's centre.
                    let out = (my - 13.7).atan2(mx - 12.0).to_degrees();
                    pen.arc(mx, my, r, -out - 90.0, -out + 90.0, a);
                }
            }
        }
        RevCloudFreehand => {
            // Scallops along a wandering open path, a pen at its end.
            let centres = [(4.5f32, 16.0f32), (8.5, 13.0), (12.5, 14.5), (16.0, 11.0)];
            for (x, y) in centres {
                pen.arc(x, y, 2.4, 0.0, 180.0, a);
            }
            pen.l(18.0, 11.0, 21.0, 4.0);
            pen.l(18.0, 11.0, 20.0, 12.0);
            pen.l(20.0, 12.0, 23.0, 5.0);
        }
        CopyNested => {
            // A copy taken out of a block's frame.
            pen.rect(2.5, 2.5, 13.0, 13.0, b);
            pen.c(9.0, 9.0, 3.5, b);
            pen.c(16.0, 16.0, 3.5, a);
            pen.arrow_tip(21.5, 21.5, 1.0, 1.0, a);
        }
        BreakAtPoint => {
            // One line split at a single point.
            pen.l(3.0, 12.0, 11.5, 12.0);
            pen.la(12.5, 12.0, 21.0, 12.0);
            pen.l(12.0, 7.0, 12.0, 17.0);
            pen.dot(12.0, 12.0);
        }
        EditPolyline => {
            // A polyline with a vertex grip and a pencil.
            pen.poly(&[(3.0, 20.0), (8.0, 9.0), (14.0, 15.0)], false, a);
            pen.rect(6.5, 7.5, 3.0, 3.0, b);
            pen.poly(&[(14.0, 13.0), (20.0, 4.0), (22.0, 5.5), (16.0, 14.5), (13.5, 15.5)], true, b);
        }
        EditSpline => {
            // A spline with a control vertex grip and a pencil.
            let pts: Vec<(f32, f32)> = (0..=16)
                .map(|i| {
                    let t = i as f32 / 16.0;
                    (3.0 + 11.0 * t, 16.0 - 6.0 * (t * std::f32::consts::PI).sin())
                })
                .collect();
            pen.poly(&pts, false, a);
            pen.rect(7.0, 7.5, 3.0, 3.0, b);
            pen.poly(&[(14.0, 13.0), (20.0, 4.0), (22.0, 5.5), (16.0, 14.5), (13.5, 15.5)], true, b);
        }
        SnapFrom => {
            // A base point, then the offset to the point.
            pen.c(6.0, 18.0, 2.5, b);
            pen.la(8.0, 16.0, 18.0, 6.0);
            pen.arrow_tip(19.5, 4.5, 1.0, -1.0, a);
            pen.dot(6.0, 18.0);
        }
        SnapTrack => {
            // A temporary point and the dotted tracking line from it.
            pen.l(6.0, 3.0, 6.0, 9.0);
            pen.l(3.0, 6.0, 9.0, 6.0);
            let mut x = 6.0;
            while x < 21.0 {
                pen.la(x, 6.0 + (x - 6.0) * 0.9, x + 1.2, 6.0 + (x + 1.2 - 6.0) * 0.9);
                x += 3.0;
            }
        }
        SnapNone => {
            // A snap marker struck through.
            pen.rect(6.0, 6.0, 12.0, 12.0, b);
            pen.c(12.0, 12.0, 9.0, a);
            pen.la(5.6, 18.4, 18.4, 5.6);
        }
        _ => {}
    }
}

fn paint_solid_tools(pen: &Pen<'_>, icon: Icon, b: Color32, a: Color32) {
    use Icon::*;
    match icon {
        Box3d => iso_box(pen, 11.0, 20.0, 9.0, 7.0, 8.0, a),
        Wedge => {
            pen.poly(&[(4.0, 19.0), (19.0, 19.0), (19.0, 8.0)], true, a);
            pen.poly(&[(19.0, 19.0), (21.0, 15.0), (21.0, 5.0), (19.0, 8.0)], false, a);
            pen.poly(&[(4.0, 19.0), (6.0, 15.0), (21.0, 15.0)], false, b);
            pen.l(6.0, 15.0, 21.0, 5.0);
        }
        Cylinder => iso_cylinder(pen, 12.0, 19.0, 7.0, 13.0, a),
        Cone => {
            pen.poly(&[(5.0, 18.0), (12.0, 3.0), (19.0, 18.0)], false, a);
            pen.arc(12.0, 18.0, 7.0, 180.0, 360.0, a);
            pen.arc(12.0, 18.0, 7.0, 0.0, 180.0, b.gamma_multiply(0.5));
        }
        Sphere => {
            pen.c(12.0, 12.0, 8.5, a);
            pen.poly(
                &(0..=18)
                    .map(|i| {
                        let t = (i as f32 * 20.0).to_radians();
                        (12.0 + 8.5 * t.cos(), 12.0 + 3.0 * t.sin())
                    })
                    .collect::<Vec<_>>(),
                false,
                b,
            );
            pen.poly(
                &(0..=18)
                    .map(|i| {
                        let t = (i as f32 * 20.0).to_radians();
                        (12.0 + 3.0 * t.cos(), 12.0 + 8.5 * t.sin())
                    })
                    .collect::<Vec<_>>(),
                false,
                b,
            );
        }
        Torus => {
            let ring = |rx: f32, ry: f32, c: Color32| {
                pen.poly(
                    &(0..=24)
                        .map(|i| {
                            let t = (i as f32 * 15.0).to_radians();
                            (12.0 + rx * t.cos(), 13.0 + ry * t.sin())
                        })
                        .collect::<Vec<_>>(),
                    false,
                    c,
                );
            };
            ring(9.5, 5.5, a);
            ring(4.0, 1.8, a);
            ring(6.8, 3.6, b.gamma_multiply(0.6));
        }
        Extrude => {
            pen.poly(&[(4.0, 20.0), (13.0, 20.0), (17.0, 16.0), (8.0, 16.0)], true, b);
            pen.poly(&[(4.0, 12.0), (13.0, 12.0), (17.0, 8.0), (8.0, 8.0)], true, a);
            pen.la(4.0, 20.0, 4.0, 12.0);
            pen.la(13.0, 20.0, 13.0, 12.0);
            pen.la(17.0, 16.0, 17.0, 8.0);
            pen.la(20.0, 12.0, 20.0, 4.5);
            pen.arrow_tip(20.0, 3.0, 0.0, -1.0, a);
        }
        Revolve => {
            pen.l(6.0, 3.0, 6.0, 21.0);
            pen.poly(&[(9.0, 16.0), (14.0, 16.0), (14.0, 8.0), (9.0, 8.0)], true, b);
            pen.arc(6.0, 12.0, 13.0, -40.0, 40.0, a);
            pen.arrow_tip(15.9, 3.6, -0.6, -0.8, a);
        }
        Sweep => {
            // A circle carried along a curved path.
            pen.c(6.0, 17.0, 3.0, a);
            pen.arc(14.0, 17.0, 8.0, 0.0, 90.0, b);
            pen.arc(14.0, 17.0, 11.0, 20.0, 80.0, b.gamma_multiply(0.6));
            pen.c(14.0, 6.5, 3.0, a);
            pen.arrow_tip(19.0, 7.5, 0.7, 0.7, a);
        }
        Loft => {
            // Three sections, small to large, joined by their sides.
            pen.poly(&[(9.0, 4.0), (15.0, 4.0), (16.5, 6.0), (10.5, 6.0)], true, a);
            pen.poly(&[(6.0, 11.0), (17.0, 11.0), (19.0, 13.5), (8.0, 13.5)], true, a);
            pen.poly(&[(3.0, 18.0), (18.0, 18.0), (21.0, 21.0), (6.0, 21.0)], true, a);
            pen.poly(&[(9.0, 4.0), (6.0, 11.0), (3.0, 18.0)], false, b);
            pen.poly(&[(16.5, 6.0), (19.0, 13.5), (21.0, 21.0)], false, b);
        }
        PressPull => {
            // A face of a box pulled up, with the arrow it moves along.
            iso_box(pen, 10.0, 21.0, 8.0, 5.0, 6.0, b);
            pen.poly(&[(2.0, 10.0), (10.0, 10.0), (18.0, 7.0), (10.0, 7.0)], true, a);
            pen.la(10.0, 9.0, 10.0, 2.5);
            pen.arrow_tip(10.0, 1.5, 0.0, -1.0, a);
        }
        Nc1Plate => {
            // A plate with two holes, and the arrow out to the machine.
            pen.poly(&[(3.0, 9.0), (15.0, 9.0), (15.0, 21.0), (3.0, 21.0)], true, b);
            pen.c(7.0, 13.0, 1.6, a);
            pen.c(11.0, 17.0, 1.6, a);
            pen.la(14.0, 5.0, 21.0, 5.0);
            pen.arrow_tip(22.0, 5.0, 1.0, 0.0, a);
        }
        Nc1In => {
            // The same plate, and the arrow in to it.
            pen.poly(&[(9.0, 9.0), (21.0, 9.0), (21.0, 21.0), (9.0, 21.0)], true, b);
            pen.c(13.0, 13.0, 1.6, a);
            pen.c(17.0, 17.0, 1.6, a);
            pen.la(2.0, 5.0, 10.0, 5.0);
            pen.arrow_tip(11.0, 5.0, 1.0, 0.0, a);
        }
        MakePart => {
            // A plate with a cut corner and a hole, and the tag tied to it.
            pen.poly(&[(3.0, 11.0), (12.0, 11.0), (15.0, 14.0), (15.0, 21.0), (3.0, 21.0)], true, b);
            pen.c(7.0, 16.0, 1.8, b);
            pen.poly(&[(12.0, 6.0), (14.5, 3.0), (22.0, 3.0), (22.0, 9.0), (14.5, 9.0)], true, a);
            pen.la(12.0, 6.0, 9.0, 11.0);
        }
        PartData => {
            // The tag, with what is written on it.
            pen.poly(&[(2.0, 12.0), (7.0, 5.0), (22.0, 5.0), (22.0, 19.0), (7.0, 19.0)], true, b);
            pen.c(6.5, 12.0, 1.4, b);
            pen.la(11.0, 9.0, 19.0, 9.0);
            pen.la(11.0, 12.0, 19.0, 12.0);
            pen.la(11.0, 15.0, 16.0, 15.0);
        }
        Osnap3d => {
            // A vertex marker on the corner of a box.
            iso_box(pen, 12.0, 21.0, 8.0, 5.0, 8.0, b);
            pen.rect(9.0, 5.0, 6.0, 6.0, a);
        }
        Ducs => {
            // A box whose top face carries a small set of axes.
            iso_box(pen, 12.0, 21.0, 8.0, 5.0, 8.0, b);
            pen.la(12.0, 9.0, 12.0, 3.0);
            pen.la(12.0, 9.0, 18.0, 6.0);
            pen.la(12.0, 9.0, 6.0, 6.0);
        }
        AcisIn | AcisOut | SmbIn | SmbOut => {
            // A solid, with a thick arrow coming to it (in) or leaving it (out) at its top left.
            iso_box(pen, 13.5, 22.0, 9.0, 6.0, 9.0, b);
            if matches!(icon, SmbIn | SmbOut) {
                // The hole in its front.
                pen.c(18.0, 16.0, 2.0, b);
            }
            let thick = Stroke::new(pen.w * 2.0, a);
            if matches!(icon, AcisIn | SmbIn) {
                pen.p.line_segment([pen.at(0.5, 5.5), pen.at(4.0, 5.5)], thick);
                pen.big_arrow(9.0, 5.5, 1.0, 0.0, 5.0, 4.0, a);
            } else {
                pen.p.line_segment([pen.at(5.5, 5.5), pen.at(9.0, 5.5)], thick);
                pen.big_arrow(0.5, 5.5, -1.0, 0.0, 5.0, 4.0, a);
            }
        }
        Lens => {
            // The field of view opening from a lens on the left.
            pen.c(6.0, 12.0, 3.5, b);
            pen.c(6.0, 12.0, 1.5, a);
            pen.la(9.0, 10.0, 21.0, 4.0);
            pen.la(9.0, 14.0, 21.0, 20.0);
            pen.arc(6.0, 12.0, 15.0, -24.0, 24.0, a);
        }
        Perspective => {
            // A box drawn in perspective: its far face smaller, its edges running to it.
            pen.rect(3.0, 8.0, 12.0, 12.0, b);
            pen.poly(&[(12.0, 4.0), (21.0, 4.0), (21.0, 13.0), (12.0, 13.0)], true, a);
            pen.la(3.0, 8.0, 12.0, 4.0);
            pen.la(15.0, 8.0, 21.0, 4.0);
            pen.la(15.0, 20.0, 21.0, 13.0);
        }
        Union | Subtract | Intersect => {
            let (c1, c2) = match icon {
                Union => (a, a),
                Subtract => (a, b),
                _ => (b, b),
            };
            iso_box(pen, 9.0, 19.0, 7.0, 5.0, 8.0, c1);
            iso_box(pen, 15.0, 22.0, 6.0, 5.0, 9.0, c2);
            if icon == Intersect {
                pen.fill_c(12.0, 14.0, 2.5, a);
            }
        }
        Interfere => {
            iso_box(pen, 9.0, 19.0, 7.0, 5.0, 8.0, b);
            iso_box(pen, 15.0, 22.0, 6.0, 5.0, 9.0, b);
            pen.fill_rect(10.0, 11.5, 4.0, 5.0, a);
        }
        Slice => {
            iso_box(pen, 11.0, 20.0, 9.0, 7.0, 8.0, b);
            pen.poly(&[(2.0, 7.0), (14.0, 3.0), (22.0, 15.0), (10.0, 19.0)], true, a);
        }
        Shell => {
            iso_box(pen, 11.0, 20.0, 9.0, 7.0, 8.0, a);
            iso_box(pen, 11.0, 17.5, 6.0, 4.5, 4.0, b);
        }
        FilletEdge | ChamferEdge => {
            pen.poly(&[(4.0, 20.0), (4.0, 10.0)], false, b);
            pen.poly(&[(14.0, 4.0), (20.0, 4.0)], false, b);
            if icon == FilletEdge {
                pen.arc(14.0, 10.0, 10.0, 90.0, 180.0, a);
            } else {
                pen.la(4.0, 10.0, 14.0, 4.0);
            }
            pen.poly(&[(4.0, 20.0), (8.0, 17.0), (8.0, 8.0)], false, b);
            pen.poly(&[(20.0, 4.0), (22.0, 6.0)], false, b);
        }
        Move3d => {
            // A small box and the move gizmo: X, Y and Z arrows from one point.
            iso_box(pen, 6.0, 22.0, 4.0, 3.0, 4.0, b);
            pen.la(12.0, 14.0, 21.0, 18.5);
            pen.la(12.0, 14.0, 3.5, 9.5);
            pen.la(12.0, 14.0, 12.0, 4.0);
            pen.arrow_tip(21.5, 19.0, 0.866, 0.5, a);
            pen.arrow_tip(3.0, 9.2, -0.866, -0.5, a);
            pen.arrow_tip(12.0, 2.5, 0.0, -1.0, a);
        }
        Rotate3d => {
            // The rotate gizmo: three rings about one point.
            pen.c(12.0, 12.0, 8.5, a);
            let ring = |rx: f32, ry: f32| {
                let pts: Vec<(f32, f32)> = (0..=24)
                    .map(|i| {
                        let t = (i as f32 * 15.0).to_radians();
                        (12.0 + rx * t.cos(), 12.0 + ry * t.sin())
                    })
                    .collect();
                pen.poly(&pts, false, b);
            };
            ring(8.5, 3.0);
            ring(3.0, 8.5);
            pen.fill_c(12.0, 12.0, 1.6, a);
        }
        Scale3d => {
            iso_box(pen, 9.0, 21.0, 4.0, 3.0, 4.0, b);
            iso_box(pen, 11.0, 22.0, 9.0, 7.0, 9.0, a);
            pen.arrow_tip(20.0, 5.0, 0.7, -0.7, a);
        }
        Mirror3d => {
            // A box each side of a mirror plane seen at a slant.
            iso_box(pen, 6.0, 20.0, 4.0, 3.0, 6.0, b);
            iso_box(pen, 18.0, 20.0, 4.0, 3.0, 6.0, a);
            pen.poly(&[(10.5, 22.0), (13.5, 18.0), (13.5, 2.0), (10.5, 6.0)], true, b.gamma_multiply(0.7));
        }
        Align3d => {
            // A box carried onto the corner of another, following an arrow.
            iso_box(pen, 6.0, 21.0, 4.0, 3.0, 4.0, b);
            iso_box(pen, 16.0, 10.0, 5.0, 4.0, 5.0, a);
            pen.la(8.0, 15.0, 14.0, 10.0);
            pen.arrow_tip(15.0, 9.2, 0.77, -0.64, a);
        }
        Array3d => {
            // Copies in rows, columns and levels.
            iso_box(pen, 7.0, 22.0, 4.0, 3.0, 4.0, b);
            iso_box(pen, 16.0, 22.0, 4.0, 3.0, 4.0, b);
            iso_box(pen, 7.0, 12.0, 4.0, 3.0, 4.0, a);
            iso_box(pen, 16.0, 12.0, 4.0, 3.0, 4.0, a);
        }
        SectionCut => {
            iso_box(pen, 11.0, 21.0, 9.0, 7.0, 8.0, b);
            pen.tri([(11.0, 21.0), (11.0, 13.0), (5.0, 9.5)], a.gamma_multiply(0.6));
            pen.tri([(11.0, 21.0), (5.0, 9.5), (5.0, 17.5)], a.gamma_multiply(0.6));
        }
        Flatshot => {
            iso_box(pen, 9.0, 13.0, 6.0, 5.0, 6.0, b);
            pen.rect(12.0, 13.0, 9.0, 8.0, a);
            pen.la(16.5, 13.0, 16.5, 21.0);
        }
        ViewIso => {
            iso_box(pen, 12.0, 20.0, 8.0, 8.0, 8.0, b);
            pen.fill_c(12.0, 12.0, 1.8, a);
        }
        ViewTop | ViewFront | ViewRight => {
            // A cube with the face the view looks at filled.
            iso_box(pen, 12.0, 20.0, 8.0, 8.0, 8.0, b);
            let face = match icon {
                ViewTop => [(12.0, 12.0), (18.9, 8.0), (12.0, 4.0), (5.1, 8.0)],
                ViewFront => [(12.0, 20.0), (5.1, 16.0), (5.1, 8.0), (12.0, 12.0)],
                _ => [(12.0, 20.0), (18.9, 16.0), (18.9, 8.0), (12.0, 12.0)],
            };
            let fill = a.gamma_multiply(0.6);
            pen.tri([face[0], face[1], face[2]], fill);
            pen.tri([face[0], face[2], face[3]], fill);
        }
        VisualStyle => {
            pen.c(12.0, 12.0, 8.0, b);
            pen.tri([(12.0, 4.0), (12.0, 20.0), (4.5, 15.0)], a.gamma_multiply(0.5));
            pen.fill_c(9.0, 10.0, 2.0, a);
        }
        PlanView => {
            // The plan view: a square seen from straight above, the viewer's eye over it.
            pen.poly(&[(4.0, 9.0), (20.0, 9.0), (20.0, 21.0), (4.0, 21.0)], true, b);
            pen.l(4.0, 15.0, 20.0, 15.0);
            pen.l(12.0, 9.0, 12.0, 21.0);
            pen.arc(12.0, 6.0, 4.0, 180.0, 360.0, a);
            pen.fill_c(12.0, 4.5, 1.4, a);
        }
        ViewCube => {
            // The compass ring round the cube's foot, then the cube with its top face lit.
            pen.poly(
                &(0..=24)
                    .map(|i| {
                        let t = (i as f32 * 15.0).to_radians();
                        (12.0 + 10.5 * t.cos(), 18.0 + 4.0 * t.sin())
                    })
                    .collect::<Vec<_>>(),
                false,
                b.gamma_multiply(0.7),
            );
            iso_box(pen, 12.0, 19.0, 7.0, 7.0, 8.0, b);
            let top = [(12.0, 11.0), (18.06, 7.5), (12.0, 4.0), (5.94, 7.5)];
            let fill = a.gamma_multiply(0.7);
            pen.tri([top[0], top[1], top[2]], fill);
            pen.tri([top[0], top[2], top[3]], fill);
        }
        GizmoMove | GizmoNone => {
            // Three arrows from one point, as the move gizmo draws X, Y and Z.
            let c = if icon == GizmoNone { b.gamma_multiply(0.6) } else { a };
            pen.poly(&[(11.0, 14.0), (20.5, 19.0)], false, c);
            pen.poly(&[(11.0, 14.0), (3.0, 18.5)], false, c);
            pen.poly(&[(11.0, 14.0), (11.0, 4.0)], false, c);
            pen.arrow_tip(21.5, 19.5, 0.88, 0.47, c);
            pen.arrow_tip(2.0, 19.0, -0.87, 0.5, c);
            pen.arrow_tip(11.0, 2.5, 0.0, -1.0, c);
            pen.fill_rect(9.5, 12.5, 3.0, 3.0, c);
            if icon == GizmoNone {
                pen.poly(&[(4.0, 4.0), (20.0, 21.0)], false, a);
            }
        }
        GizmoRotate => {
            // The rotate gizmo's three rings, one with the way it turns.
            let ring = |rx: f32, ry: f32, c: Color32| {
                let pts: Vec<(f32, f32)> = (0..=24)
                    .map(|i| {
                        let t = (i as f32 * 15.0).to_radians();
                        (12.0 + rx * t.cos(), 12.0 + ry * t.sin())
                    })
                    .collect();
                pen.poly(&pts, false, c);
            };
            ring(9.0, 3.2, a);
            ring(3.2, 9.0, b);
            ring(6.5, 6.5, b.gamma_multiply(0.7));
            pen.arrow_tip(20.5, 13.0, 0.0, 1.0, a);
            pen.fill_c(12.0, 12.0, 1.4, a);
        }
        GizmoScale => {
            // Three axes ending in the scale gizmo's handles, and the triangle between them.
            pen.poly(&[(11.0, 14.0), (20.0, 18.5)], false, b);
            pen.poly(&[(11.0, 14.0), (3.5, 18.0)], false, b);
            pen.poly(&[(11.0, 14.0), (11.0, 5.0)], false, b);
            pen.poly(&[(15.5, 16.25), (7.25, 16.0), (11.0, 9.5)], true, a.gamma_multiply(0.8));
            pen.fill_rect(18.5, 17.0, 3.5, 3.5, a);
            pen.fill_rect(1.5, 16.5, 3.5, 3.5, a);
            pen.fill_rect(9.25, 2.0, 3.5, 3.5, a);
        }
        _ => {}
    }
}

fn paint_file_view(pen: &Pen<'_>, icon: Icon, b: Color32, a: Color32, dim: bool) {
    use Icon::*;
    match icon {
        New => {
            pen.poly(&[(6.0, 3.0), (15.0, 3.0), (19.0, 7.0), (19.0, 21.0), (6.0, 21.0)], true, b);
            pen.poly(&[(15.0, 3.0), (15.0, 7.0), (19.0, 7.0)], false, b);
        }
        Open => {
            pen.poly(&[(3.0, 6.0), (9.0, 6.0), (11.0, 8.0), (20.0, 8.0), (20.0, 19.0), (3.0, 19.0)], true, b);
            pen.poly(&[(3.0, 19.0), (6.0, 11.0), (22.0, 11.0), (20.0, 19.0)], false, b);
        }
        Browse => {
            // DraftCraft's own: a smaller open folder up and to the left, and three dots in the
            // accent colour along the bottom, the ellipsis of a button that opens a file dialog.
            pen.poly(&[(3.0, 3.0), (8.0, 3.0), (10.0, 5.0), (17.0, 5.0), (17.0, 14.0), (3.0, 14.0)], true, b);
            pen.poly(&[(3.0, 14.0), (5.5, 8.0), (19.0, 8.0), (17.0, 14.0)], false, b);
            for x in [8.0, 13.0, 18.0] {
                pen.fill_c(x, 19.5, 1.7, a);
            }
        }
        Save | SaveAs => {
            pen.poly(&[(4.0, 4.0), (17.0, 4.0), (20.0, 7.0), (20.0, 20.0), (4.0, 20.0)], true, b);
            pen.rect(8.0, 4.0, 8.0, 5.0, b);
            pen.rect(7.0, 13.0, 10.0, 7.0, b);
            if icon == SaveAs {
                // A large pencil across the lower-right corner: body, ferrule line and a filled tip.
                pen.p.add(egui::Shape::convex_polygon(
                    [(12.6, 19.4), (20.6, 11.4), (23.6, 14.4), (15.6, 22.4)].iter().map(|(x, y)| pen.at(*x, *y)).collect(),
                    Tokens::get().panel,
                    Stroke::NONE,
                ));
                pen.poly(&[(12.6, 19.4), (20.6, 11.4), (23.6, 14.4), (15.6, 22.4)], true, a);
                pen.la(19.0, 13.0, 22.0, 16.0);
                pen.tri([(12.6, 19.4), (15.6, 22.4), (10.8, 24.0)], a);
            }
        }
        Undo | Redo => {
            // DraftCraft's own: a step back along the drawing's path. A short straight run with a
            // half-turn above it, the arrowhead at the free end pointing back (Undo: to the
            // left, Redo: mirrored to the right), in the icon colour.
            let m = |x: f32| if icon == Undo { x } else { 24.0 - x };
            let col = if dim { a } else { b };
            // The straight run along the bottom, then a half circle up and back over it.
            let (cx, cy, r) = (13.0_f32, 12.0_f32, 5.0_f32);
            let mut pts: Vec<egui::Pos2> = vec![pen.at(m(6.0), cy + r)];
            pts.extend((0..=20).map(|i| {
                let ang = (-90.0 + 180.0 * i as f32 / 20.0).to_radians();
                pen.at(m(cx + r * ang.cos()), cy - r * ang.sin())
            }));
            pts.push(pen.at(m(7.5), cy - r));
            pen.p.add(egui::Shape::line(pts, Stroke::new(pen.w * 1.8, col)));
            // The arrowhead at the free end, pointing back along the top run.
            let dx = if icon == Undo { -1.0 } else { 1.0 };
            pen.big_arrow(m(5.0), cy - r, dx, 0.0, 5.0, 4.6, col);
        }
        Plot => {
            pen.rect(4.0, 9.0, 16.0, 8.0, b);
            pen.rect(7.0, 4.0, 10.0, 5.0, b);
            pen.rect(7.0, 14.0, 10.0, 7.0, b);
        }
        Preview => {
            // A smaller printer on the left and the magnifier clear of it on the right.
            pen.rect(1.5, 8.0, 12.0, 6.5, b);
            pen.rect(3.8, 4.0, 7.4, 4.0, b);
            pen.rect(3.8, 12.0, 7.4, 6.0, b);
            pen.c(17.5, 13.0, 4.0, a);
            pen.p.line_segment([pen.at(20.4, 15.9), pen.at(23.0, 18.5)], Stroke::new(pen.w * 1.8, a));
        }
        Publish => {
            pen.rect(3.0, 10.0, 13.0, 7.0, b);
            pen.rect(6.0, 6.0, 7.0, 4.0, b);
            pen.rect(9.0, 3.0, 12.0, 9.0, a);
        }
        PageSetup => {
            pen.rect(5.0, 3.0, 12.0, 17.0, b);
            pen.c(17.0, 17.0, 3.0, a);
            pen.fill_c(17.0, 17.0, 1.0, a);
        }
        Import | Export => {
            pen.poly(&[(5.0, 3.0), (14.0, 3.0), (18.0, 7.0), (18.0, 21.0), (5.0, 21.0)], true, b);
            // A large, thick arrow: into the page for Import, out of it for Export.
            let thick = Stroke::new(pen.w * 2.0, a);
            if icon == Import {
                pen.p.line_segment([pen.at(0.5, 13.0), pen.at(8.0, 13.0)], thick);
                pen.big_arrow(14.5, 13.0, 1.0, 0.0, 7.0, 5.0, a);
            } else {
                pen.p.line_segment([pen.at(9.0, 13.0), pen.at(17.0, 13.0)], thick);
                pen.big_arrow(24.0, 13.0, 1.0, 0.0, 7.0, 5.0, a);
            }
        }
        Pdf => {
            // A page with a folded corner and a band across it lettered PDF (our own drawing).
            pen.poly(&[(5.0, 2.0), (14.0, 2.0), (19.0, 7.0), (19.0, 22.0), (5.0, 22.0)], true, b);
            pen.poly(&[(14.0, 2.0), (14.0, 7.0), (19.0, 7.0)], false, b);
            pen.rect(2.0, 11.0, 17.0, 7.0, a);
            pen.text(10.5, 14.5, "PDF", 6.5, a);
        }
        Attach => {
            pen.rect(4.0, 5.0, 16.0, 14.0, b);
            pen.poly(&[(6.0, 17.0), (10.0, 11.0), (13.0, 15.0), (15.0, 13.0), (18.0, 17.0)], false, a);
            pen.c(15.0, 9.0, 1.5, a);
        }
        Share => {
            pen.poly(&[(4.0, 12.0), (20.0, 4.0), (14.0, 20.0), (11.0, 13.0)], true, a);
            pen.l(11.0, 13.0, 20.0, 4.0);
        }
        Agents => {
            pen.poly(&[(3.0, 4.0), (21.0, 4.0), (21.0, 16.0), (11.0, 16.0), (6.0, 20.0), (7.0, 16.0), (3.0, 16.0)], true, b);
            pen.la(7.0, 12.5, 12.0, 8.0);
            pen.la(12.0, 8.0, 17.0, 11.0);
            pen.dot(7.0, 12.5);
            pen.dot(17.0, 11.0);
        }
        ZoomWindow => {
            pen.rect(3.0, 3.0, 12.0, 12.0, b);
            pen.c(14.0, 14.0, 4.5, a);
            pen.la(17.5, 17.5, 21.0, 21.0);
        }
        ZoomExtents => {
            pen.c(10.0, 10.0, 6.0, b);
            pen.l(14.5, 14.5, 20.0, 20.0);
            pen.la(7.0, 10.0, 13.0, 10.0);
            pen.la(10.0, 7.0, 10.0, 13.0);
        }
        Pan => {
            pen.poly(
                &[
                    (8.0, 20.0),
                    (5.0, 13.0),
                    (6.0, 11.0),
                    (8.0, 13.0),
                    (8.0, 5.0),
                    (10.0, 4.0),
                    (11.0, 11.0),
                    (11.0, 3.0),
                    (13.0, 3.0),
                    (14.0, 11.0),
                    (14.0, 4.0),
                    (16.0, 4.0),
                    (17.0, 12.0),
                    (17.0, 7.0),
                    (19.0, 7.0),
                    (19.0, 15.0),
                    (16.0, 20.0),
                ],
                true,
                b,
            );
        }
        _ => {}
    }
}

fn paint_document_tools(pen: &Pen<'_>, icon: Icon, b: Color32, a: Color32, _dim: bool) {
    use Icon::*;
    match icon {
        Orbit => {
            pen.c(12.0, 12.0, 4.0, b);
            pen.arc(12.0, 12.0, 9.0, 20.0, 160.0, a);
            pen.arc(12.0, 12.0, 9.0, 200.0, 340.0, a);
            pen.arrow_tip(3.5, 9.5, -0.4, 1.0, a);
        }
        Properties => {
            pen.rect(4.0, 3.0, 16.0, 18.0, b);
            for y in [8.0, 12.0, 16.0] {
                pen.l(7.0, y, 10.0, y);
                pen.la(12.0, y, 17.0, y);
            }
        }
        Blocks => {
            pen.poly(&[(12.0, 3.0), (20.0, 7.0), (12.0, 11.0), (4.0, 7.0)], true, b);
            pen.poly(&[(4.0, 7.0), (4.0, 16.0), (12.0, 20.0), (20.0, 16.0), (20.0, 7.0)], false, b);
            pen.l(12.0, 11.0, 12.0, 20.0);
        }
        Layers | LayerProps => {
            for (k, y) in [5.0f32, 10.0, 15.0].iter().enumerate() {
                let c = if k == 0 { a } else { b };
                pen.poly(&[(3.0, y + 2.0), (12.0, *y - 2.0), (21.0, y + 2.0), (12.0, y + 6.0)], true, c);
            }
        }
        Viewport => {
            // The sheet, and a viewport on it showing part of the model.
            pen.rect(2.0, 4.0, 20.0, 16.0, b);
            pen.rect(5.0, 7.0, 11.0, 10.0, a);
            pen.c(10.5, 12.0, 2.5, a);
        }
        NewLayout => {
            pen.rect(2.0, 4.0, 16.0, 13.0, b);
            pen.la(18.0, 14.0, 18.0, 22.0);
            pen.la(14.0, 18.0, 22.0, 18.0);
        }
        InsertView => {
            pen.rect(7.0, 4.0, 15.0, 16.0, b);
            pen.rect(10.0, 9.0, 9.0, 7.0, a);
            pen.la(1.0, 12.5, 7.0, 12.5);
            pen.big_arrow(10.0, 12.5, 1.0, 0.0, 4.0, 3.0, a);
        }
        _ => {}
    }
}

fn paint_draw_tools(pen: &Pen<'_>, icon: Icon, b: Color32, a: Color32, dim: bool) {
    use Icon::*;
    match icon {
        Help => {
            pen.c(12.0, 12.0, 9.0, b);
            pen.text(12.0, 12.5, "?", 12.0, b);
        }
        Line => {
            pen.la(4.0, 20.0, 20.0, 4.0);
            pen.dot(4.0, 20.0);
            pen.dot(20.0, 4.0);
        }
        Polyline => {
            pen.poly(&[(3.0, 19.0), (8.0, 8.0), (14.0, 15.0)], false, a);
            pen.arc(17.0, 11.0, 5.0, 220.0, 360.0 + 20.0, a);
            pen.dot(3.0, 19.0);
            pen.dot(8.0, 8.0);
            pen.dot(14.0, 15.0);
        }
        Circle => {
            pen.c(12.0, 12.0, 8.0, a);
            pen.l(12.0, 12.0, 18.0, 6.5);
            pen.dot(12.0, 12.0);
        }
        Arc => {
            pen.arc(12.0, 16.0, 9.0, 10.0, 170.0, a);
            pen.dot(3.2, 14.5);
            pen.dot(12.0, 7.0);
            pen.dot(20.8, 14.5);
        }
        Rectangle => {
            pen.rect(3.0, 6.0, 18.0, 12.0, a);
            pen.dot(3.0, 18.0);
            pen.dot(21.0, 6.0);
        }
        Polygon => {
            let pts: Vec<(f32, f32)> = (0..6)
                .map(|i| ((12.0 + 8.5 * (i as f32 * 60.0f32).to_radians().cos()), 12.0 + 8.5 * (i as f32 * 60.0f32).to_radians().sin()))
                .collect();
            pen.poly(&pts, true, a);
            pen.dot(12.0, 12.0);
        }
        Ellipse => {
            let pts: Vec<(f32, f32)> = (0..36)
                .map(|i| (12.0 + 9.0 * (i as f32 * 10.0f32).to_radians().cos(), 12.0 + 5.0 * (i as f32 * 10.0f32).to_radians().sin()))
                .collect();
            pen.poly(&pts, true, a);
            pen.dot(3.0, 12.0);
            pen.dot(21.0, 12.0);
        }
        Spline => {
            let pts: Vec<(f32, f32)> =
                (0..=20).map(|i| (3.0 + 18.0 * i as f32 / 20.0, 12.0 - 6.0 * (i as f32 / 20.0 * std::f32::consts::TAU).sin())).collect();
            pen.poly(&pts, false, a);
            pen.dot(3.0, 12.0);
            pen.dot(7.5, 6.0);
            pen.dot(16.5, 18.0);
            pen.dot(21.0, 12.0);
        }
        Conic => {
            // A conic corner: its end tangents meet at the apex; the curve is a rational
            // quadratic with weight 1.2 (rho 0.55).
            let (p0, p1, p2, w) = ((4.0f32, 20.0f32), (4.0f32, 4.0f32), (20.0f32, 4.0f32), 1.2f32);
            pen.l(p0.0, p0.1, p1.0, p1.1);
            pen.l(p1.0, p1.1, p2.0, p2.1);
            let pts: Vec<(f32, f32)> = (0..=24)
                .map(|i| {
                    let t = i as f32 / 24.0;
                    let (b0, b1, b2) = ((1.0 - t) * (1.0 - t), 2.0 * w * t * (1.0 - t), t * t);
                    let d = b0 + b1 + b2;
                    ((b0 * p0.0 + b1 * p1.0 + b2 * p2.0) / d, (b0 * p0.1 + b1 * p1.1 + b2 * p2.1) / d)
                })
                .collect();
            pen.poly(&pts, false, a);
            pen.dot(p0.0, p0.1);
            pen.dot(p2.0, p2.1);
        }
        Point => {
            pen.dot(12.0, 12.0);
            pen.l(12.0, 5.0, 12.0, 9.0);
            pen.l(12.0, 15.0, 12.0, 19.0);
            pen.l(5.0, 12.0, 9.0, 12.0);
            pen.l(15.0, 12.0, 19.0, 12.0);
        }
        XLine => {
            pen.la(1.0, 22.0, 23.0, 2.0);
            pen.dot(12.0, 12.0);
        }
        Ray => {
            pen.la(5.0, 19.0, 23.0, 3.0);
            pen.dot(5.0, 19.0);
        }
        Donut => {
            pen.c(12.0, 12.0, 8.0, a);
            pen.c(12.0, 12.0, 4.5, a);
            pen.fill_c(12.0, 12.0, 1.0, b);
        }
        RevCloud => {
            for i in 0..6 {
                let ang = i as f32 * 60.0;
                let x = 12.0 + 6.0 * ang.to_radians().cos();
                let y = 12.0 + 6.0 * ang.to_radians().sin();
                pen.arc(x, y, 3.2, -ang - 70.0, -ang + 110.0, a);
            }
        }
        Hatch => {
            pen.rect(3.0, 3.0, 18.0, 18.0, b);
            for k in 0..5 {
                let o = k as f32 * 4.5;
                pen.la((3.0 + o).min(21.0), 21.0, 21.0, (21.0 - (18.0 - o)).max(3.0));
                pen.la(3.0, 21.0 - o, (3.0 + o).min(21.0), 21.0 - o - o.min(18.0) + o);
            }
        }
        Gradient => {
            for i in 0..9 {
                let c = Color32::from_rgb(40 + i * 22, 80 + i * 16, 160 + i * 9);
                pen.fill_rect(3.0 + i as f32 * 2.0, 3.0, 2.0, 18.0, if dim { c.gamma_multiply(0.4) } else { c });
            }
            pen.rect(3.0, 3.0, 18.0, 18.0, b);
        }
        Boundary => {
            pen.rect(4.0, 4.0, 16.0, 16.0, b);
            pen.c(12.0, 12.0, 6.0, b);
            pen.poly(&[(4.0, 4.0), (20.0, 4.0), (20.0, 20.0), (4.0, 20.0)], true, a);
            pen.dot(6.0, 6.0);
        }
        Region => {
            pen.poly(&[(4.0, 18.0), (6.0, 6.0), (16.0, 4.0), (20.0, 14.0), (12.0, 20.0)], true, a);
            pen.fill_c(12.0, 12.0, 3.0, a.gamma_multiply(0.5));
        }
        Wipeout => {
            pen.rect(3.0, 3.0, 13.0, 13.0, b);
            pen.fill_rect(8.0, 8.0, 13.0, 13.0, Tokens::get().chrome);
            pen.rect(8.0, 8.0, 13.0, 13.0, a);
        }
        Table => {
            pen.rect(3.0, 4.0, 18.0, 16.0, b);
            pen.fill_rect(3.0, 4.0, 18.0, 4.0, a.gamma_multiply(0.6));
            for y in [8.0, 12.0, 16.0] {
                pen.l(3.0, y, 21.0, y);
            }
            pen.l(9.0, 8.0, 9.0, 20.0);
            pen.l(15.0, 8.0, 15.0, 20.0);
        }
        Text => pen.text(12.0, 12.5, "A", 19.0, b),
        MText => {
            pen.text(9.0, 11.0, "A", 15.0, b);
            pen.la(14.0, 15.0, 21.0, 15.0);
            pen.la(14.0, 18.0, 21.0, 18.0);
            pen.la(14.0, 21.0, 19.0, 21.0);
        }
        Field => {
            // Text, then a shaded field holding a value, as fields show in text.
            pen.text(6.0, 12.0, "A", 13.0, b);
            pen.fill_rect(10.0, 6.0, 12.0, 12.0, a.gamma_multiply(0.35));
            pen.rect(10.0, 6.0, 12.0, 12.0, a);
            pen.text(16.0, 12.0, "#", 10.0, a);
        }
        JustifyText => {
            // The letter in its box, the box's nine justification points, and an arrow from the
            // point it was placed by (bottom left) to the one it is placed by now (bottom right).
            pen.rect(3.0, 3.0, 18.0, 14.0, b);
            pen.text(12.0, 10.0, "A", 11.0, b);
            for (x, y) in [(3.0, 3.0), (12.0, 3.0), (21.0, 3.0), (3.0, 10.0), (12.0, 10.0), (21.0, 10.0), (12.0, 17.0)] {
                pen.fill_c(x, y, 0.9, b);
            }
            pen.fill_c(3.0, 17.0, 1.2, a);
            pen.la(4.5, 21.0, 18.0, 21.0);
            pen.arrow_tip(21.0, 21.0, 1.0, 0.0, a);
            pen.dot(21.0, 17.0);
        }
        ScaleText => {
            // A small letter, the same letter larger in the scaling colour, both on the base point.
            pen.text(6.5, 16.0, "A", 9.0, b);
            pen.text(14.5, 11.0, "A", 19.0, a);
            pen.la(4.0, 21.0, 21.0, 21.0);
            pen.dot(4.0, 21.0);
        }
        _ => {}
    }
}

fn paint_edit_tools(pen: &Pen<'_>, icon: Icon, b: Color32, a: Color32, _dim: bool) {
    use Icon::*;
    match icon {
        Move => {
            pen.la(12.0, 6.0, 12.0, 18.0);
            pen.la(6.0, 12.0, 18.0, 12.0);
            pen.big_arrow(12.0, 1.5, 0.0, -1.0, 5.5, 3.3, a);
            pen.big_arrow(12.0, 22.5, 0.0, 1.0, 5.5, 3.3, a);
            pen.big_arrow(1.5, 12.0, -1.0, 0.0, 5.5, 3.3, a);
            pen.big_arrow(22.5, 12.0, 1.0, 0.0, 5.5, 3.3, a);
        }
        Copy => {
            pen.rect(3.0, 3.0, 11.0, 13.0, b);
            pen.rect(10.0, 8.0, 11.0, 13.0, a);
        }
        Rotate => {
            // Most of a circle, counter-clockwise, ending in an arrowhead along it.
            pen.arc(12.0, 12.0, 8.0, 50.0, 300.0, a);
            let end = 300f32.to_radians();
            let (px, py) = (12.0 + 8.0 * end.cos(), 12.0 - 8.0 * end.sin());
            let (ux, uy) = (-end.sin(), -end.cos());
            pen.big_arrow(px + ux * 4.5, py + uy * 4.5, ux, uy, 5.5, 3.3, a);
            pen.dot(12.0, 12.0);
        }
        Scale => {
            pen.rect(3.0, 11.0, 10.0, 10.0, b);
            pen.rect(3.0, 3.0, 18.0, 18.0, a);
            pen.la(9.0, 15.0, 18.0, 6.0);
            pen.arrow_tip(19.0, 5.0, 1.0, -1.0, a);
        }
        Mirror => {
            pen.poly(&[(3.0, 18.0), (9.0, 6.0), (9.0, 18.0)], true, b);
            pen.poly(&[(21.0, 18.0), (15.0, 6.0), (15.0, 18.0)], true, a);
            for y in [3.0, 7.0, 11.0, 15.0, 19.0] {
                pen.l(12.0, y, 12.0, y + 2.0);
            }
        }
        Offset => {
            pen.arc(14.0, 18.0, 6.0, 90.0, 180.0, b);
            pen.l(14.0, 12.0, 21.0, 12.0);
            pen.l(8.0, 18.0, 8.0, 22.0);
            pen.arc(14.0, 18.0, 10.0, 90.0, 180.0, a);
            pen.la(14.0, 8.0, 21.0, 8.0);
            pen.la(4.0, 18.0, 4.0, 22.0);
        }
        Trim => {
            // Scissors cutting a line in two: the line's halves apart under the blades.
            pen.l(1.5, 20.0, 9.0, 20.0);
            pen.l(15.0, 20.0, 22.5, 20.0);
            pen.c(7.5, 4.5, 3.0, a);
            pen.c(16.5, 4.5, 3.0, a);
            pen.poly(&[(9.3, 6.9), (14.6, 18.5)], false, a);
            pen.poly(&[(14.7, 6.9), (9.4, 18.5)], false, a);
            pen.tri([(14.6, 18.5), (13.0, 13.5), (11.8, 14.6)], a);
            pen.tri([(9.4, 18.5), (11.0, 13.5), (12.2, 14.6)], a);
            pen.fill_c(12.0, 12.6, 1.3, pen.pt);
        }
        Extend => {
            pen.l(21.0, 2.0, 21.0, 22.0);
            pen.l(2.0, 12.0, 9.0, 12.0);
            pen.la(9.0, 12.0, 14.0, 12.0);
            pen.big_arrow(20.5, 12.0, 1.0, 0.0, 7.0, 4.0, a);
        }
        Fillet => {
            pen.l(4.0, 20.0, 4.0, 12.0);
            pen.l(12.0, 4.0, 20.0, 4.0);
            pen.arc(12.0, 12.0, 8.0, 90.0, 180.0, a);
        }
        Chamfer => {
            pen.l(4.0, 20.0, 4.0, 10.0);
            pen.l(10.0, 4.0, 20.0, 4.0);
            pen.la(4.0, 10.0, 10.0, 4.0);
        }
        Explode => {
            pen.poly(&[(4.0, 9.0), (9.0, 4.0)], false, a);
            pen.poly(&[(15.0, 4.0), (20.0, 9.0)], false, a);
            pen.poly(&[(20.0, 15.0), (15.0, 20.0)], false, a);
            pen.poly(&[(9.0, 20.0), (4.0, 15.0)], false, a);
            pen.fill_c(12.0, 12.0, 2.0, pen.pt);
        }
        Erase => {
            pen.poly(&[(4.0, 16.0), (13.0, 7.0), (19.0, 13.0), (12.0, 20.0), (8.0, 20.0)], true, b);
            pen.la(9.0, 11.0, 15.0, 17.0);
            pen.l(8.0, 20.0, 20.0, 20.0);
        }
        Stretch => {
            pen.poly(&[(3.0, 18.0), (3.0, 8.0), (10.0, 8.0)], false, b);
            pen.poly(&[(10.0, 8.0), (20.0, 8.0), (20.0, 18.0), (3.0, 18.0)], false, a);
            // The crossing window round the stretched end (dashed), and the way it moves.
            for x in [12.0, 15.0, 18.0, 21.0] {
                pen.l(x, 5.0, x + 1.5, 5.0);
                pen.l(x, 21.0, x + 1.5, 21.0);
            }
            for y in [8.0, 12.0, 16.0] {
                pen.l(12.0, y, 12.0, y + 1.5);
            }
            pen.la(14.0, 13.0, 19.0, 13.0);
            pen.arrow_tip(21.0, 13.0, 1.0, 0.0, a);
        }
        ArrayRect => {
            for i in 0..3 {
                for j in 0..3 {
                    pen.rect(3.0 + i as f32 * 7.0, 3.0 + j as f32 * 7.0, 4.0, 4.0, if i + j == 0 { b } else { a });
                }
            }
        }
        ArrayPolar => {
            pen.dot(12.0, 12.0);
            for i in 0..6 {
                let ang = (i as f32 * 60.0).to_radians();
                pen.c(12.0 + 7.5 * ang.cos(), 12.0 + 7.5 * ang.sin(), 2.0, if i == 0 { b } else { a });
            }
        }
        Break => {
            pen.l(3.0, 12.0, 9.0, 12.0);
            pen.l(15.0, 12.0, 21.0, 12.0);
            pen.dot(9.0, 12.0);
            pen.dot(15.0, 12.0);
        }
        Join => {
            pen.l(3.0, 16.0, 11.0, 8.0);
            pen.la(11.0, 8.0, 21.0, 16.0);
            pen.dot(11.0, 8.0);
        }
        Lengthen => {
            pen.l(3.0, 12.0, 13.0, 12.0);
            pen.la(13.0, 12.0, 20.0, 12.0);
            pen.arrow_tip(21.0, 12.0, 1.0, 0.0, a);
        }
        MatchProp => {
            pen.rect(4.0, 3.0, 14.0, 6.0, b);
            pen.l(18.0, 6.0, 20.0, 6.0);
            pen.poly(&[(20.0, 6.0), (20.0, 11.0), (11.0, 11.0), (11.0, 14.0)], false, b);
            pen.fill_rect(9.5, 14.0, 3.0, 8.0, a);
        }
        _ => {}
    }
}

fn paint_dimensions(pen: &Pen<'_>, icon: Icon, b: Color32, a: Color32, _dim: bool) {
    use Icon::*;
    match icon {
        DimAligned => {
            // The linear dimension's figure turned 13° counter-clockwise, as an aligned
            // dimension follows a slanted object.
            let (sin, cos) = 13f32.to_radians().sin_cos();
            let r = |x: f32, y: f32| (12.0 + (x - 12.0) * cos + (y - 12.0) * sin, 12.0 - (x - 12.0) * sin + (y - 12.0) * cos);
            let line = |x1: f32, y1: f32, x2: f32, y2: f32, c: Color32| pen.poly(&[r(x1, y1), r(x2, y2)], false, c);
            let (y0, y1) = (9.0, 19.0);
            line(4.0, y1, 4.0, 6.0, b);
            line(20.0, y1, 20.0, 6.0, b);
            line(4.0, y0, 20.0, y0, a);
            let ((ax, ay), (bx, by)) = (r(4.0, y0), r(20.0, y0));
            pen.arrow_tip(ax, ay, -cos, sin, a);
            pen.arrow_tip(bx, by, cos, -sin, a);
        }
        DimLinear | DimBaseline | DimContinue | QDim => {
            let (y0, y1) = (8.0, 18.0);
            pen.l(4.0, y1, 4.0, 5.0);
            pen.l(20.0, y1, 20.0, 5.0);
            pen.la(4.0, y0, 20.0, y0);
            pen.arrow_tip(4.0, y0, -1.0, 0.0, a);
            pen.arrow_tip(20.0, y0, 1.0, 0.0, a);
            match icon {
                DimBaseline => pen.la(4.0, 4.0, 13.0, 4.0),
                DimContinue => {
                    pen.l(12.0, y1, 12.0, 5.0);
                }
                QDim => pen.text(12.0, 15.0, "Q", 7.0, b),
                _ => pen.text(12.0, 14.5, "1.5", 6.0, b),
            }
        }
        DimRadius => {
            pen.arc(12.0, 14.0, 8.0, 0.0, 180.0, b);
            pen.la(12.0, 14.0, 17.6, 8.4);
            pen.arrow_tip(17.6, 8.4, 1.0, -1.0, a);
            pen.dot(12.0, 14.0);
        }
        DimDiameter => {
            pen.c(12.0, 12.0, 8.0, b);
            pen.la(6.4, 17.6, 17.6, 6.4);
            pen.arrow_tip(6.4, 17.6, -1.0, 1.0, a);
            pen.arrow_tip(17.6, 6.4, 1.0, -1.0, a);
        }
        DimAngular => {
            pen.l(4.0, 20.0, 20.0, 20.0);
            pen.l(4.0, 20.0, 16.0, 6.0);
            pen.arc(4.0, 20.0, 11.0, 0.0, 49.0, a);
        }
        DimArc => {
            pen.arc(12.0, 18.0, 8.0, 20.0, 160.0, b);
            pen.arc(12.0, 18.0, 12.0, 25.0, 155.0, a);
        }
        DimOrdinate => {
            pen.l(4.0, 20.0, 4.0, 4.0);
            pen.l(4.0, 20.0, 20.0, 20.0);
            pen.la(10.0, 20.0, 10.0, 8.0);
            pen.la(16.0, 20.0, 16.0, 11.0);
        }
        MLeader | AddLeader | RemoveLeader | AlignLeaders => {
            pen.la(3.0, 20.0, 10.0, 9.0);
            pen.la(10.0, 9.0, 14.0, 9.0);
            pen.arrow_tip(3.0, 20.0, -0.55, 1.0, a);
            pen.l(15.0, 6.0, 22.0, 6.0);
            pen.l(15.0, 10.0, 21.0, 10.0);
            match icon {
                AddLeader => pen.text(19.0, 18.0, "+", 9.0, pen.pt),
                RemoveLeader => pen.text(19.0, 18.0, "−", 9.0, pen.pt),
                _ => {}
            }
        }
        BlockCreate | Insert | BlockEdit | AttDef => {
            pen.poly(&[(9.0, 4.0), (17.0, 8.0), (9.0, 12.0), (1.0, 8.0)], true, b);
            pen.poly(&[(1.0, 8.0), (1.0, 15.0), (9.0, 19.0), (17.0, 15.0), (17.0, 8.0)], false, b);
            match icon {
                BlockCreate => pen.text(19.0, 5.0, "✳", 9.0, pen.pt),
                Insert => {
                    pen.la(14.0, 20.0, 22.0, 20.0);
                    pen.arrow_tip(13.0, 20.0, -1.0, 0.0, a);
                }
                BlockEdit => pen.la(14.0, 22.0, 22.0, 14.0),
                _ => pen.text(19.0, 19.0, "A", 9.0, a),
            }
        }
        _ => {}
    }
}

fn paint_block_tools(pen: &Pen<'_>, icon: Icon, b: Color32, a: Color32, _dim: bool) {
    use Icon::*;
    match icon {
        // ATTOUT / ATTIN: a block and a sheet of rows and columns, an arrow from the block to
        // the sheet (export) or from the sheet to the block (import).
        AttOut | AttIn => {
            pen.poly(&[(6.0, 1.5), (11.0, 4.0), (6.0, 6.5), (1.0, 4.0)], true, b);
            pen.poly(&[(1.0, 4.0), (1.0, 8.5), (6.0, 11.0), (11.0, 8.5), (11.0, 4.0)], false, b);
            pen.rect(13.0, 8.0, 10.0, 14.0, b);
            pen.l(13.0, 12.5, 23.0, 12.5);
            pen.l(13.0, 17.0, 23.0, 17.0);
            pen.l(17.0, 8.0, 17.0, 22.0);
            let thick = Stroke::new(pen.w * 1.8, a);
            if icon == AttOut {
                pen.p.line(vec![pen.at(5.0, 13.0), pen.at(5.0, 19.0), pen.at(8.5, 19.0)], thick);
                pen.big_arrow(12.5, 19.0, 1.0, 0.0, 4.5, 3.0, a);
            } else {
                pen.p.line(vec![pen.at(12.0, 19.0), pen.at(5.0, 19.0), pen.at(5.0, 16.5)], thick);
                pen.big_arrow(5.0, 12.0, 0.0, -1.0, 4.5, 3.0, a);
            }
        }
        LayerOff | LayerIso | LayerFreeze | LayerLock | LayerMatch | MakeCurrent | LayerPrev => {
            pen.poly(&[(2.0, 9.0), (10.0, 5.0), (18.0, 9.0), (10.0, 13.0)], true, b);
            pen.poly(&[(2.0, 13.0), (10.0, 17.0), (18.0, 13.0)], false, b);
            let (x, y) = (18.0, 17.0);
            match icon {
                LayerOff => pen.fill_c(x, y, 3.5, Color32::from_rgb(0x8a, 0x8a, 0x5a)),
                LayerIso => pen.fill_c(x, y, 3.5, a),
                LayerFreeze => pen.text(x, y, "❄", 9.0, Color32::from_rgb(0x9f, 0xd4, 0xff)),
                LayerLock => pen.rect(x - 3.0, y - 1.0, 6.0, 5.0, Color32::from_rgb(0xe6, 0xb4, 0x3c)),
                LayerMatch => pen.la(x - 4.0, y, x + 4.0, y),
                // Drawn rather than a "✓" glyph: no bundled font has U+2713, and a missing
                // glyph panics under epaint's strict policy when no system font supplies one.
                MakeCurrent => pen.poly(&[(x - 3.0, y), (x - 1.0, y + 2.0), (x + 3.0, y - 2.5)], false, Color32::from_rgb(0x6f, 0xe0, 0x6f)),
                _ => {
                    pen.arc(x, y, 3.5, 90.0, 360.0, a);
                }
            }
        }
        _ => {}
    }
}

fn paint_layer_tools(pen: &Pen<'_>, icon: Icon, _b: Color32, _a: Color32, dim: bool) {
    let alpha = |c: Color32| if dim { c.gamma_multiply(0.4) } else { c };
    use Icon::*;
    match icon {
        Bulb | BulbOff => {
            let c = if icon == Bulb { Color32::from_rgb(0xf5, 0xd0, 0x3b) } else { Color32::from_rgb(0x70, 0x78, 0x86) };
            pen.fill_c(12.0, 10.0, 6.0, alpha(c));
            pen.fill_rect(9.5, 15.0, 5.0, 4.0, alpha(Color32::from_rgb(0xb0, 0xb4, 0xba)));
        }
        _ => {}
    }
}

fn paint_display_toggles(pen: &Pen<'_>, icon: Icon, b: Color32, _a: Color32, dim: bool) {
    let alpha = |c: Color32| if dim { c.gamma_multiply(0.4) } else { c };
    use Icon::*;
    match icon {
        Lock | Unlock => {
            let c = alpha(Color32::from_rgb(0xe6, 0xb4, 0x3c));
            pen.fill_rect(6.0, 11.0, 12.0, 9.0, c);
            if icon == Lock {
                pen.arc(12.0, 11.0, 4.0, 0.0, 180.0, c);
            } else {
                pen.arc(15.0, 9.0, 4.0, 0.0, 180.0, c);
            }
        }
        Sun => {
            let c = alpha(Color32::from_rgb(0xf5, 0xd0, 0x3b));
            pen.fill_c(12.0, 12.0, 4.0, c);
            for i in 0..8 {
                let ang = (i as f32 * 45.0).to_radians();
                pen.poly(&[(12.0 + 6.0 * ang.cos(), 12.0 + 6.0 * ang.sin()), (12.0 + 9.0 * ang.cos(), 12.0 + 9.0 * ang.sin())], false, c);
            }
        }
        Snowflake => {
            let c = alpha(Color32::from_rgb(0x9f, 0xd4, 0xff));
            for i in 0..3 {
                let ang = (i as f32 * 60.0).to_radians();
                pen.poly(&[(12.0 - 8.0 * ang.cos(), 12.0 - 8.0 * ang.sin()), (12.0 + 8.0 * ang.cos(), 12.0 + 8.0 * ang.sin())], false, c);
            }
        }
        Grid => {
            for k in 0..4 {
                let v = 4.0 + k as f32 * 5.33;
                pen.l(v, 3.0, v, 21.0);
                pen.l(3.0, v, 21.0, v);
            }
        }
        Snap => {
            for i in 0..4 {
                for j in 0..4 {
                    pen.fill_c(4.0 + i as f32 * 5.33, 4.0 + j as f32 * 5.33, 1.0, b);
                }
            }
        }
        Ortho => {
            pen.poly(&[(4.0, 3.0), (4.0, 20.0), (21.0, 20.0)], false, b);
        }
        Polar => {
            pen.l(4.0, 20.0, 21.0, 20.0);
            pen.l(4.0, 20.0, 18.0, 6.0);
            pen.arc(4.0, 20.0, 9.0, 0.0, 45.0, b);
            pen.c(4.0, 20.0, 1.2, b);
        }
        Osnap => {
            pen.rect(7.0, 7.0, 10.0, 10.0, b);
            pen.l(12.0, 2.0, 12.0, 7.0);
            pen.l(12.0, 17.0, 12.0, 22.0);
            pen.l(2.0, 12.0, 7.0, 12.0);
            pen.l(17.0, 12.0, 22.0, 12.0);
        }
        OTrack => {
            pen.rect(9.0, 9.0, 6.0, 6.0, b);
            for x in [2.0, 5.0, 17.0, 20.0] {
                pen.l(x, 12.0, x + 1.5, 12.0);
            }
            for y in [2.0, 5.0, 17.0, 20.0] {
                pen.l(12.0, y, 12.0, y + 1.5);
            }
        }
        Lineweight => {
            for (k, w) in [1.0f32, 2.0, 3.5].iter().enumerate() {
                let y = 6.0 + k as f32 * 6.0;
                pen.p.line_segment([pen.at(3.0, y), pen.at(21.0, y)], Stroke::new(w * pen.sc(), b));
            }
        }
        Transparency => {
            pen.fill_rect(3.0, 3.0, 12.0, 12.0, b.gamma_multiply(0.7));
            pen.fill_rect(9.0, 9.0, 12.0, 12.0, b.gamma_multiply(0.35));
        }
        Isodraft => {
            pen.poly(&[(12.0, 3.0), (20.0, 8.0), (20.0, 17.0), (12.0, 21.0), (4.0, 17.0), (4.0, 8.0)], true, b);
            pen.poly(&[(4.0, 8.0), (12.0, 12.0), (20.0, 8.0)], false, b);
            pen.l(12.0, 12.0, 12.0, 21.0);
        }
        DynInput => {
            pen.rect(3.0, 6.0, 12.0, 7.0, b);
            pen.l(6.0, 9.5, 12.0, 9.5);
            pen.l(17.0, 13.0, 21.0, 21.0);
            pen.l(17.0, 13.0, 17.0, 21.0);
        }
        Gear => {
            // A gear wheel: eight square teeth on a rim, and the hole in the middle.
            let mut outline = Vec::new();
            for i in 0..8 {
                let c = i as f32 * 45.0;
                for (da, rr) in [(-17.0, 7.0), (-11.0, 9.6), (11.0, 9.6), (17.0, 7.0)] {
                    let a = (c + da).to_radians();
                    outline.push(pen.at(12.0 + rr * a.cos(), 12.0 + rr * a.sin()));
                }
            }
            if let Some(f) = outline.first().copied() {
                outline.push(f);
            }
            pen.p.add(egui::Shape::line(outline, Stroke::new(pen.w * 1.2, b)));
            pen.c(12.0, 12.0, 3.2, b);
        }
        Annotation => {
            pen.poly(&[(12.0, 3.0), (21.0, 20.0), (3.0, 20.0)], true, b);
            pen.l(12.0, 9.0, 12.0, 15.0);
            pen.fill_c(12.0, 17.5, 1.0, b);
        }
        Workspace => {
            pen.rect(3.0, 4.0, 18.0, 16.0, b);
            pen.l(9.0, 4.0, 9.0, 20.0);
            pen.l(9.0, 9.0, 21.0, 9.0);
        }
        _ => {}
    }
}

fn paint_navigation_controls(pen: &Pen<'_>, icon: Icon, b: Color32, a: Color32, _dim: bool) {
    use Icon::*;
    match icon {
        ChevronDown => pen.poly(&[(6.0, 9.0), (12.0, 15.0), (18.0, 9.0)], false, b),
        ChevronUp => pen.poly(&[(6.0, 15.0), (12.0, 9.0), (18.0, 15.0)], false, b),
        ChevronLeft => pen.poly(&[(15.0, 6.0), (9.0, 12.0), (15.0, 18.0)], false, b),
        ChevronRight => pen.poly(&[(9.0, 6.0), (15.0, 12.0), (9.0, 18.0)], false, b),
        Plus => {
            pen.l(12.0, 4.0, 12.0, 20.0);
            pen.l(4.0, 12.0, 20.0, 12.0);
        }
        Switcher => {
            for (x, y) in [(3.0, 3.0), (13.0, 3.0), (3.0, 13.0), (13.0, 13.0)] {
                pen.fill_rect(x, y, 8.0, 8.0, if x == 3.0 && y == 3.0 { a } else { b });
            }
        }
        ZoomIn | ZoomOut => {
            pen.c(10.0, 10.0, 7.0, b);
            pen.p.line_segment([pen.at(15.0, 15.0), pen.at(21.5, 21.5)], Stroke::new(pen.w * 2.2, b));
            pen.la(6.5, 10.0, 13.5, 10.0);
            if icon == ZoomIn {
                pen.la(10.0, 6.5, 10.0, 13.5);
            }
        }
        MoveTop | MoveBottom => {
            // A bar at the end the arrow points to.
            let (bar, tip, tail, dir) = if icon == MoveTop { (4.0, 7.0, 21.0, -1.0) } else { (20.0, 17.0, 3.0, 1.0) };
            pen.p.line_segment([pen.at(5.0, bar), pen.at(19.0, bar)], Stroke::new(pen.w * 1.6, a));
            pen.l(12.0, tail, 12.0, tip - 5.0 * dir);
            pen.big_arrow(12.0, tip, 0.0, dir, 6.0, 4.5, b);
        }
        MoveUp | MoveDown => {
            let dir = if icon == MoveUp { -1.0 } else { 1.0 };
            pen.l(12.0, 12.0 - 8.0 * dir, 12.0, 12.0 + 2.0 * dir);
            pen.big_arrow(12.0, 12.0 + 8.0 * dir, 0.0, dir, 7.0, 5.0, b);
        }
        ZoomFit => {
            // Four right-angle corners framing a rectangle.
            let s = Stroke::new(pen.w * 1.6, b);
            for (x, y, dx, dy) in [(3.0, 5.0, 1.0, 1.0), (21.0, 5.0, -1.0, 1.0), (3.0, 19.0, 1.0, -1.0), (21.0, 19.0, -1.0, -1.0)] {
                pen.p.line(vec![pen.at(x + dx * 5.0, y), pen.at(x, y), pen.at(x, y + dy * 4.5)], s);
            }
            pen.rect(8.0, 9.0, 8.0, 6.0, a);
        }
        TextStyle | DimStyle => {
            if icon == TextStyle {
                pen.text(9.5, 10.5, "A", 15.0, b);
            } else {
                pen.l(2.0, 4.0, 2.0, 12.0);
                pen.l(15.0, 4.0, 15.0, 12.0);
                pen.l(2.0, 8.0, 15.0, 8.0);
                pen.arrow_tip(2.0, 8.0, -1.0, 0.0, b);
                pen.arrow_tip(15.0, 8.0, 1.0, 0.0, b);
            }
            // A small gear: the style's settings.
            let mut outline = Vec::new();
            for i in 0..6 {
                let c = i as f32 * 60.0;
                for (da, rr) in [(-20.0, 3.6), (-12.0, 5.0), (12.0, 5.0), (20.0, 3.6)] {
                    let ang = (c + da).to_radians();
                    outline.push(pen.at(17.5 + rr * ang.cos(), 17.5 + rr * ang.sin()));
                }
            }
            if let Some(f) = outline.first().copied() {
                outline.push(f);
            }
            pen.p.add(egui::Shape::line(outline, Stroke::new(pen.w, a)));
            pen.c(17.5, 17.5, 1.5, a);
        }
        DimUpdate => {
            // A dimension, and a circling arrow: its style applied again.
            pen.l(2.0, 4.0, 2.0, 12.0);
            pen.l(15.0, 4.0, 15.0, 12.0);
            pen.l(2.0, 8.0, 15.0, 8.0);
            pen.arrow_tip(2.0, 8.0, -1.0, 0.0, b);
            pen.arrow_tip(15.0, 8.0, 1.0, 0.0, b);
            pen.arc(17.0, 17.5, 4.5, 30.0, 300.0, a);
            let end = 300.0_f32.to_radians();
            pen.arrow_tip(17.0 + 4.5 * end.cos(), 17.5 - 4.5 * end.sin(), -end.sin(), -end.cos(), a);
        }
        Close => {
            pen.l(6.0, 6.0, 18.0, 18.0);
            pen.l(18.0, 6.0, 6.0, 18.0);
        }
        Search => {
            pen.c(10.0, 10.0, 6.0, b);
            pen.l(14.5, 14.5, 20.0, 20.0);
        }
        Menu => {
            for y in [7.0, 12.0, 17.0] {
                pen.l(4.0, y, 20.0, y);
            }
        }
        ReturnPanel => {
            // The ribbon's strip along the top, and an arrow from a panel below up into it.
            pen.fill_rect(3.0, 3.0, 18.0, 4.0, a);
            pen.rect(6.0, 13.0, 12.0, 8.0, b);
            pen.l(12.0, 16.0, 12.0, 9.5);
            pen.arrow_tip(12.0, 8.0, 0.0, -1.0, b);
        }
        AppBar => {
            // A window, its top bar marked: the application button, the toolbar and the search box.
            pen.rect(2.5, 3.5, 19.0, 17.0, b);
            pen.fill_rect(2.5, 3.5, 19.0, 5.0, a);
            pen.fill_c(5.5, 6.0, 1.4, b);
            pen.rect(13.0, 4.8, 7.0, 2.4, b);
        }
        _ => {}
    }
}

fn paint_constraints(pen: &Pen<'_>, icon: Icon, b: Color32, a: Color32, dim: bool) {
    let alpha = |c: Color32| if dim { c.gamma_multiply(0.4) } else { c };
    use Icon::*;
    match icon {
        Constraint | Fix => {
            pen.fill_rect(7.0, 11.0, 10.0, 9.0, Color32::from_rgb(0xe6, 0xb4, 0x3c));
            pen.arc(12.0, 11.0, 4.0, 0.0, 180.0, Color32::from_rgb(0xe6, 0xb4, 0x3c));
        }
        Collinear => {
            pen.l(3.0, 19.0, 9.0, 15.0);
            pen.la(12.0, 13.0, 21.0, 7.0);
        }
        Smooth => {
            // A line running into an arc without a corner.
            pen.l(3.0, 18.0, 11.0, 18.0);
            pen.arc(11.0, 10.0, 8.0, -90.0, 0.0, a);
            pen.dot(11.0, 18.0);
        }
        Symmetric => {
            pen.poly(&[(9.0, 5.0), (4.0, 12.0), (9.0, 19.0)], false, b);
            pen.poly(&[(15.0, 5.0), (20.0, 12.0), (15.0, 19.0)], false, b);
            for y in [3.0, 9.0, 15.0] {
                pen.la(12.0, y, 12.0, y + 4.0);
            }
        }
        DelConstraint => {
            let lock = alpha(Color32::from_rgb(0xe6, 0xb4, 0x3c));
            pen.fill_rect(3.0, 12.0, 9.0, 8.0, lock);
            pen.arc(7.5, 12.0, 3.5, 0.0, 180.0, lock);
            pen.l(15.0, 13.0, 21.0, 19.0);
            pen.l(21.0, 13.0, 15.0, 19.0);
        }
        Parameters => {
            pen.rect(3.0, 4.0, 18.0, 16.0, b);
            pen.text(12.0, 12.0, "fx", 10.0, a);
        }
        Coincident => {
            pen.l(3.0, 20.0, 12.0, 12.0);
            pen.l(12.0, 12.0, 21.0, 18.0);
            pen.fill_c(12.0, 12.0, 2.5, a);
        }
        Parallel => {
            pen.l(4.0, 18.0, 16.0, 4.0);
            pen.la(9.0, 20.0, 21.0, 6.0);
        }
        Perpendicular => {
            pen.l(4.0, 20.0, 20.0, 20.0);
            pen.la(12.0, 20.0, 12.0, 4.0);
            pen.rect(12.0, 16.0, 4.0, 4.0, b);
        }
        Horizontal => {
            pen.la(3.0, 12.0, 21.0, 12.0);
            pen.dot(3.0, 12.0);
            pen.dot(21.0, 12.0);
        }
        Vertical => {
            pen.la(12.0, 3.0, 12.0, 21.0);
            pen.dot(12.0, 3.0);
            pen.dot(12.0, 21.0);
        }
        Tangent => {
            pen.c(10.0, 13.0, 6.0, b);
            pen.la(3.0, 7.0, 21.0, 7.0);
        }
        Concentric => {
            pen.c(12.0, 12.0, 8.0, b);
            pen.c(12.0, 12.0, 4.0, a);
        }
        QuickProps => {
            // A small palette window with property rows and a pointer.
            pen.rect(3.0, 4.0, 15.0, 13.0, b);
            pen.l(3.0, 7.0, 18.0, 7.0);
            for y in [10.0, 13.0] {
                pen.l(5.0, y, 9.0, y);
                pen.la(11.0, y, 16.0, y);
            }
            pen.poly(&[(15.0, 14.0), (15.0, 22.0), (17.0, 20.0), (19.5, 22.5), (20.5, 21.5), (18.0, 19.0), (21.0, 18.5)], true, b);
        }
        Equal => {
            pen.l(5.0, 9.0, 19.0, 9.0);
            pen.la(5.0, 15.0, 19.0, 15.0);
        }
        Measure | Distance => {
            pen.poly(&[(3.0, 15.0), (21.0, 15.0), (21.0, 20.0), (3.0, 20.0)], true, b);
            for x in [6.0, 9.0, 12.0, 15.0, 18.0] {
                pen.l(x, 15.0, x, 17.5);
            }
            pen.la(3.0, 8.0, 21.0, 8.0);
            pen.arrow_tip(3.0, 8.0, -1.0, 0.0, a);
            pen.arrow_tip(21.0, 8.0, 1.0, 0.0, a);
        }
        Area => {
            pen.poly(&[(4.0, 18.0), (6.0, 5.0), (19.0, 7.0), (20.0, 19.0)], true, a);
            pen.text(12.0, 12.5, "A", 9.0, b);
        }
        AreaTotal => {
            // Two shapes, a square and a circle, and a sum sign drawn in strokes (a font may lack Σ).
            pen.rect(2.0, 3.0, 9.0, 9.0, a);
            pen.c(7.0, 17.0, 4.0, a);
            pen.poly(&[(21.5, 6.0), (21.5, 4.0), (13.5, 4.0), (18.0, 12.0), (13.5, 20.0), (21.5, 20.0), (21.5, 18.0)], false, b);
        }
        List => {
            for y in [6.0, 11.0, 16.0] {
                pen.fill_c(5.0, y, 1.2, b);
                pen.l(8.0, y, 20.0, y);
            }
        }
        PickAdd => {
            // An object box with a plus: picks add to the selection.
            pen.rect(3.0, 3.0, 11.0, 11.0, b);
            pen.la(17.0, 11.0, 17.0, 21.0);
            pen.la(12.0, 16.0, 22.0, 16.0);
        }
        SelectObjects => {
            // A pointer picking an object box.
            pen.rect(12.0, 3.0, 9.0, 9.0, a);
            pen.poly(&[(4.0, 6.0), (4.0, 20.0), (7.5, 16.5), (10.5, 21.5), (12.5, 20.5), (9.5, 15.5), (14.0, 15.0)], true, b);
        }
        QuickSelect => {
            // A filter funnel with a spark.
            pen.poly(&[(3.0, 4.0), (19.0, 4.0), (13.0, 11.0), (13.0, 19.0), (9.0, 17.0), (9.0, 11.0)], true, b);
            pen.poly(&[(20.0, 10.0), (16.5, 15.5), (20.0, 15.5), (17.0, 21.0)], false, a);
        }
        _ => {}
    }
}

/// A shared button interaction with DraftCraft's original multicolor icon painting.
pub fn button(ui: &mut egui::Ui, icon: Icon, size: f32, tooltip: &str, selected: bool) -> egui::Response {
    button_bare(ui, icon, size, tooltip, selected).on_hover_text(crate::i18n::t(tooltip))
}

/// [`button`] without its hover text, for callers that show a richer tooltip of their own.
pub fn button_bare(ui: &mut egui::Ui, icon: Icon, size: f32, tooltip: &str, selected: bool) -> egui::Response {
    let t = Tokens::get();
    let visuals = |fill| ButtonVisuals { fill, stroke: Stroke::NONE, icon: t.icon };
    let style = IconButtonStyle {
        normal: visuals(Color32::TRANSPARENT),
        hovered: visuals(t.control_hover.gamma_multiply(0.6)),
        pressed: None,
        selected: visuals(t.tab_active),
        corner_radius: egui::CornerRadius::same(3),
        focus_stroke: Stroke::new(1.0, t.accent),
    };
    let resp = IconButton::new(crate::i18n::t(tooltip), egui::vec2(size, size), &style).selected(selected).show(ui, |ui, rect, _| {
        // A single tint would erase the blue geometry and orange picked points. Keep the
        // original painter and its explicit dimming on the same parent-enabled UI.
        paint(ui.painter(), rect.shrink(size * 0.08), icon, !ui.is_enabled());
    });
    crate::control::record_widget(ui, &resp, tooltip, "button", Some(selected));
    resp
}

/// Labels and focus outlines for controls whose existing geometry is painted by the app.
/// Pointer focus is opt-in for navigation tabs; drafting buttons keep their command-line flow.
pub fn describe_control(ui: &egui::Ui, response: &egui::Response, label: &str, selected: Option<bool>, tab: bool) {
    let label = crate::i18n::t(label);
    response.widget_info(|| match selected {
        Some(selected) => egui::WidgetInfo::selected(egui::Role::Button, response.enabled(), selected, label),
        None => egui::WidgetInfo::labeled(egui::Role::Button, response.enabled(), label),
    });
    if tab {
        ui.ctx().accesskit_node_builder(response.id, |node| {
            node.set_role(egui::accesskit::Role::Tab);
            node.clear_toggled();
            if let Some(selected) = selected {
                node.set_selected(selected);
            }
        });
        // A click leaves the keyboard with the drawing (shortcuts such as Ctrl+V and typed
        // commands keep working after switching drawings), as the drafting buttons already do.
        // Keyboard focus still shows its outline below when the tab gets it another way.
    }
    if response.has_focus() && response.rect.width() > 4.0 && response.rect.height() > 4.0 {
        ui.painter().rect_stroke(response.rect.shrink(2.0), 2.0, Stroke::new(1.0, Tokens::get().accent), egui::StrokeKind::Inside);
    }
    crate::control::record_widget(ui, response, label, if tab { "tab" } else { "button" }, selected);
}

/// The contextual ribbon tabs' tools: text formatting, image adjustment and clipping, and the
/// green tick that closes a contextual tab (our own drawings).
fn paint_context_tools(pen: &Pen<'_>, icon: Icon, b: Color32, a: Color32) {
    use Icon::*;
    let lines = |xs: [(f32, f32); 4]| {
        for (i, (x0, x1)) in xs.iter().enumerate() {
            let y = 5.0 + i as f32 * 4.6;
            pen.l(*x0, y, *x1, y);
        }
    };
    match icon {
        Bold => pen.text(12.0, 12.0, "B", 19.0, b),
        Italic => {
            pen.p.line_segment([pen.at(14.0, 4.0), pen.at(10.0, 20.0)], Stroke::new(pen.w * 2.2, b));
            pen.l(11.0, 4.0, 18.0, 4.0);
            pen.l(7.0, 20.0, 14.0, 20.0);
        }
        Underline | Overline => {
            pen.text(12.0, 11.5, "U", 16.0, b);
            let y = if icon == Underline { 21.0 } else { 3.0 };
            pen.p.line_segment([pen.at(6.0, y), pen.at(18.0, y)], Stroke::new(pen.w * 1.6, a));
        }
        AlignLeft => lines([(4.0, 20.0), (4.0, 14.0), (4.0, 20.0), (4.0, 12.0)]),
        AlignCenter => lines([(4.0, 20.0), (7.0, 17.0), (4.0, 20.0), (8.0, 16.0)]),
        AlignRight => lines([(4.0, 20.0), (10.0, 20.0), (4.0, 20.0), (12.0, 20.0)]),
        AlignJustify => lines([(4.0, 20.0), (4.0, 20.0), (4.0, 20.0), (4.0, 20.0)]),
        Bullets | Numbering => {
            for i in 0..3 {
                let y = 6.0 + i as f32 * 6.0;
                if icon == Bullets {
                    pen.fill_c(5.5, y, 1.6, a);
                } else {
                    pen.text(5.5, y, &(i + 1).to_string(), 7.0, a);
                }
                pen.l(10.0, y, 20.0, y);
            }
        }
        Symbol => pen.text(12.0, 12.5, "@", 18.0, b),
        Justification => {
            // A text block and its nine attachment points, the top left one picked.
            pen.rect(5.0, 5.0, 14.0, 14.0, b);
            for (i, x) in [5.0, 12.0, 19.0].into_iter().enumerate() {
                for (j, y) in [5.0, 12.0, 19.0].into_iter().enumerate() {
                    if i + j == 0 {
                        pen.fill_c(x, y, 2.4, a);
                    } else {
                        pen.fill_c(x, y, 1.3, b);
                    }
                }
            }
        }
        LineSpacing => {
            lines([(11.0, 21.0), (11.0, 21.0), (11.0, 21.0), (11.0, 21.0)]);
            // A double arrow beside the lines.
            pen.l(5.0, 4.0, 5.0, 20.0);
            pen.poly(&[(2.5, 7.0), (5.0, 4.0), (7.5, 7.0)], false, a);
            pen.poly(&[(2.5, 17.0), (5.0, 20.0), (7.5, 17.0)], false, a);
        }
        ParagraphDialog => {
            // A pilcrow: its bowl filled, two stems.
            pen.fill_c(10.0, 8.0, 4.0, a);
            pen.l(10.0, 4.0, 18.0, 4.0);
            pen.l(13.0, 4.0, 13.0, 20.0);
            pen.l(17.0, 4.0, 17.0, 20.0);
        }
        AlignDistribute => {
            lines([(4.0, 20.0), (4.0, 20.0), (4.0, 20.0), (4.0, 20.0)]);
            // The last line spread too: arrows at both ends.
            pen.poly(&[(6.0, 16.5), (3.0, 18.8), (6.0, 21.0)], false, a);
            pen.poly(&[(18.0, 16.5), (21.0, 18.8), (18.0, 21.0)], false, a);
        }
        TextColumns => {
            for x0 in [3.0, 13.0] {
                for i in 0..4 {
                    let y = 5.0 + i as f32 * 4.6;
                    pen.l(x0, y, x0 + 8.0, y);
                }
            }
            pen.poly(&[(12.0, 3.0), (12.0, 21.0)], false, a);
        }
        BackgroundMask => {
            // Text on a filled box that hides the line behind it.
            pen.l(2.0, 12.0, 22.0, 12.0);
            pen.fill_rect(5.0, 6.0, 14.0, 12.0, a);
            pen.text(12.0, 12.0, "A", 11.0, b);
        }
        Adjust => {
            // Three sliders.
            for (i, k) in [7.0, 15.0, 10.0].iter().enumerate() {
                let y = 6.0 + i as f32 * 6.0;
                pen.l(3.0, y, 21.0, y);
                pen.fill_rect(k - 1.5, y - 2.5, 3.0, 5.0, a);
            }
        }
        ClipFrame => {
            pen.rect(3.0, 6.0, 14.0, 12.0, b);
            pen.poly(&[(9.0, 3.0), (21.0, 3.0), (21.0, 13.0), (9.0, 13.0)], true, a);
        }
        CloseTab => {
            let green = Color32::from_rgb(0x3c, 0xa0, 0x50);
            pen.p.line_segment([pen.at(4.0, 13.0), pen.at(9.5, 18.5)], Stroke::new(pen.w * 2.6, green));
            pen.p.line_segment([pen.at(9.5, 18.5), pen.at(20.0, 5.5)], Stroke::new(pen.w * 2.6, green));
        }
        _ => paint_manager_tools(pen, icon, b, a),
    }
}

/// The palettes and managers: DesignCenter, Tool Palettes, Sheet Set Manager, eTransmit, layer
/// walk and translate, geographic location, point clouds and customisation (our own
/// drawings).
fn paint_manager_tools(pen: &Pen<'_>, icon: Icon, b: Color32, a: Color32) {
    use Icon::*;
    match icon {
        DesignCenter => {
            // A folder tree beside a block.
            pen.rect(3.0, 4.0, 7.0, 16.0, b);
            pen.l(5.0, 8.0, 8.0, 8.0);
            pen.l(5.0, 12.0, 8.0, 12.0);
            pen.l(5.0, 16.0, 8.0, 16.0);
            pen.rect(12.0, 7.0, 9.0, 9.0, a);
            pen.l(12.0, 7.0, 21.0, 16.0);
        }
        ToolPalette => {
            // A tall palette with three tools.
            pen.rect(5.0, 3.0, 14.0, 18.0, b);
            for i in 0..3 {
                let y = 7.0 + i as f32 * 5.0;
                pen.fill_rect(8.0, y - 1.5, 3.0, 3.0, a);
                pen.l(13.0, y, 17.0, y);
            }
        }
        SheetSet => {
            // Three stacked sheets.
            pen.rect(9.0, 3.0, 11.0, 14.0, b);
            pen.rect(6.5, 5.5, 11.0, 14.0, b);
            pen.rect(4.0, 8.0, 11.0, 13.0, a);
        }
        Transmit => {
            // A package with an arrow out of it.
            pen.rect(3.0, 10.0, 12.0, 10.0, b);
            pen.l(3.0, 14.0, 15.0, 14.0);
            pen.l(12.0, 8.0, 20.0, 3.0);
            pen.poly(&[(15.0, 3.0), (20.0, 3.0), (20.0, 8.0)], false, a);
        }
        LayerWalk | LayerTranslate => {
            // Two layer sheets, and an eye or an arrow between them.
            pen.poly(&[(3.0, 8.0), (12.0, 4.0), (21.0, 8.0), (12.0, 12.0)], true, b);
            pen.poly(&[(3.0, 15.0), (12.0, 11.0), (21.0, 15.0), (12.0, 19.0)], true, b);
            if icon == LayerWalk {
                pen.c(12.0, 20.0, 2.5, a);
                pen.fill_c(12.0, 20.0, 1.0, a);
            } else {
                pen.l(17.0, 18.0, 22.0, 22.0);
                pen.poly(&[(19.0, 22.0), (22.0, 22.0), (22.0, 19.0)], false, a);
            }
        }
        GeoLocation => {
            // A map pin over a globe line.
            pen.c(12.0, 9.0, 5.0, a);
            pen.fill_c(12.0, 9.0, 1.6, a);
            pen.poly(&[(8.0, 12.0), (12.0, 20.0), (16.0, 12.0)], false, a);
            pen.l(3.0, 20.0, 21.0, 20.0);
        }
        PointCloud => {
            for (x, y) in
                [(5.0, 8.0), (9.0, 5.0), (13.0, 9.0), (18.0, 6.0), (7.0, 14.0), (12.0, 15.0), (17.0, 13.0), (10.0, 19.0), (15.0, 19.0), (20.0, 17.0)]
            {
                pen.fill_c(x, y, 1.3, if (x as i32 + y as i32) % 3 == 0 { a } else { b });
            }
        }
        Customize => {
            // A wrench over a small window.
            pen.rect(3.0, 4.0, 12.0, 10.0, b);
            pen.l(3.0, 7.0, 15.0, 7.0);
            pen.p.line_segment([pen.at(11.0, 20.0), pen.at(18.0, 13.0)], Stroke::new(pen.w * 2.4, a));
            pen.c(19.0, 12.0, 2.6, a);
        }
        SettingsImport | SettingsExport => {
            // A sheet of settings (three sliders), with an arrow into it (import) or out of it
            // (export).
            pen.rect(3.0, 3.0, 13.0, 18.0, b);
            for (y, knob) in [(7.0, 6.5), (11.0, 12.0), (15.0, 8.5)] {
                pen.l(5.5, y, 13.5, y);
                pen.fill_c(knob, y, 1.5, b);
            }
            let thick = Stroke::new(pen.w * 2.0, a);
            if icon == SettingsImport {
                pen.p.line_segment([pen.at(23.0, 19.0), pen.at(16.0, 19.0)], thick);
                pen.big_arrow(10.0, 19.0, -1.0, 0.0, 6.0, 4.0, a);
            } else {
                pen.p.line_segment([pen.at(10.0, 19.0), pen.at(17.0, 19.0)], thick);
                pen.big_arrow(23.0, 19.0, 1.0, 0.0, 6.0, 4.0, a);
            }
        }
        _ => {}
    }
}
