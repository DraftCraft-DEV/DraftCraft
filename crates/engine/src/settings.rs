use super::{Deserialize, Serialize, Vec2, snap};

/// Session-level drafting settings. [`Session::drafting_settings`] supplies the active drawing's
/// snap/grid spacing in the corresponding fields for UI and JSON consumers.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub osmode: u32,
    /// 3DOSMODE: the 3D object snaps ([`crate::snap::mode3d`]): bit 1 turns them all off
    /// (F4), then Vertex, Midpoint on edge, Center of face, Knot, Perpendicular and Nearest to
    /// face. AutoCAD's default, 11: off, with Vertex and Center of face chosen.
    #[serde(rename = "osmode3d")]
    pub osmode3d: u32,
    pub orthomode: bool,
    pub polarmode: bool,
    /// POLARANG (radians).
    pub polarang: f64,
    pub gridmode: bool,
    pub snapmode: bool,
    /// SNAPUNIT in a drafting settings snapshot; stored in the drawing header.
    pub snapunit: Vec2,
    /// OSNAPHATCH: object snaps find hatch objects (off by default, as in AutoCAD).
    pub osnaphatch: bool,
    /// Object snaps find the extension lines of dimensions (OSOPTIONS without bit 4). Off by
    /// default: an extension line starts a small gap (DIMEXO) away from the point it measures,
    /// so a snap to its end lands beside the geometry.
    pub osnap_dim_ext: bool,
    /// OSOPTIONS bit 2 (in AutoCAD, negative Z of a dynamic UCS): kept and read back so scripts
    /// see the value they set; object snaps here do not use it.
    pub osoptions_neg_z: bool,
    /// GRIDUNIT in a drafting settings snapshot; zero components follow SNAPUNIT.
    pub gridunit: Vec2,
    /// Major grid line every N minor lines (GRIDMAJOR).
    pub gridmajor: u32,
    /// ZOOMFACTOR: how far one mouse wheel step zooms (3..=100).
    pub zoomfactor: u32,
    /// MBUTTONPAN: the middle mouse button pans (on, the default); off, a middle click opens the
    /// object snap menu at the cursor instead.
    pub mbuttonpan: bool,
    /// MEASUREINIT: the units of a new drawing made without a template (NEW, QNEW and the first
    /// drawing at startup): `false` (0, the default) imperial, `true` (1) metric.
    pub measureinit: bool,
    /// MEASUREINITUNITS (DraftCraft's): the INSUNITS of such a drawing within the system
    /// MEASUREINIT picks: metric 4 millimetres (the default), 5 centimetres (#34) or 6 metres;
    /// imperial 1 inches or 2 feet. A value of the other system gives that system's first.
    pub measureinit_units: u8,
    /// -VIEW sEttings > Layer snapshot: named views save the layer settings with them.
    pub view_layer_snapshot: bool,
    pub dynmode: bool,
    /// DYNDIGRIP: which dimensions grip dimensional input shows while a grip is stretched (bits:
    /// 1 resulting length, 2 length change, 4 absolute angle, 8 angle change, 16 radius); read
    /// when DYNDIVIS = 2.
    pub dyndigrip: u32,
    /// DYNDIVIS: how many of them: 0 the first, 1 the first two (default), 2 all DYNDIGRIP asks for.
    pub dyndivis: u8,
    /// DYNPIFORMAT = 1: Dynamic Input shows second and next points as Cartesian `x,y` instead of
    /// polar `distance<angle` (the default).
    pub dynpi_cartesian: bool,
    /// DYNPICOORDS = 1: second and next points typed into Dynamic Input are absolute instead of
    /// relative to the last point (the default).
    pub dynpi_absolute: bool,
    /// DYNPROMPT: Dynamic Input shows the prompt beside the cursor, and Down Arrow opens the
    /// prompt's options there (on by default).
    pub dynprompt: bool,
    pub lwdisplay: bool,
    /// TRANSPARENCYDISPLAY: draw objects with their transparency on screen (on by default).
    pub transparency_display: bool,
    /// PLOTTRANSPARENCYOVERRIDE: 0 never plots transparency, 1 (default) uses the page setup's or
    /// the Plot dialog's "Plot transparency", 2 always plots it.
    pub plot_transparency_override: u8,
    /// Selection cycling on (the status-bar toggle, the sign of SELECTIONCYCLING).
    pub selection_cycling: bool,
    /// What selection cycling shows over overlapping objects (SELECTIONCYCLING's magnitude): 0
    /// nothing, 1 a badge, 2 (default) the badge and a list to pick from on a click.
    pub selection_cycling_display: u8,
    /// SELECTSIMILARMODE: what SELECTSIMILAR matches besides the object type (bits: 1 colour,
    /// 2 layer, 4 linetype, 8 linetype scale, 16 lineweight, 32 plot style, 64 object style,
    /// 128 name).
    pub selectsimilarmode: u32,
    pub otrack: bool,
    /// Dynamic UCS (F6, UCSDETECT): drawing commands draw on the solid face under the cursor.
    pub ducs: bool,
    /// PICKBOX in pixels.
    pub pickbox: f64,
    /// APERTURE in pixels.
    pub aperture: f64,
    pub pickfirst: bool,
    /// ACADLSPASDOC: acad.lsp loads into every drawing, not once per session.
    pub acadlspasdoc: bool,
    /// CMDECHO: kept for routines that switch command echo around their commands; no command reads it yet.
    pub cmdecho: bool,
    /// FILEDIA: 0 asks for file names at the command line instead of in the file dialog (the
    /// Blocks palette's Browse, ATTOUT, ATTIN, CONFIGEXPORT, CONFIGIMPORT); `~` typed at a file
    /// prompt still opens the dialog.
    pub filedia: bool,
    pub pickadd: bool,
    /// PICKDRAG: false = two-click windows (0), true = clicks or dragging (2).
    /// Drag-only mode (1) is not supported yet.
    pub pickdrag: bool,
    /// PICKAUTO bits: 1 a click in empty space starts a selection window, 2 also over an object
    /// at "Select objects", 4 a press and drag selects with a freehand lasso (default 5). Only
    /// bit 4 changes what DraftCraft does: a drag lassoes instead of opening a window.
    pub pickauto: u8,
    /// LAYERDLGMODE: LAYER opens the Layer Properties Manager that stays open as you work (1,
    /// the default), or the classic one you close with OK, Cancel or Apply before going on (0).
    pub layerdlgmode: bool,
    /// PICKSTYLE: bit 1 picks whole selectable groups ([`cmd::groups`]), bit 2 associative hatches
    /// with their boundaries (stored, not used yet).
    pub pickstyle: u8,
    pub gripsize: f64,
    pub cursorsize: f64,
    /// MAXARRAY: the most objects one array command creates (items × selected objects).
    pub maxarray: u64,
    /// SNAPSTYL 1: isometric snap and grid, ortho and crosshair along the isometric plane's axes.
    pub isodraft: bool,
    /// SNAPISOPAIR: the current isometric plane (ISOPLANE, F5).
    pub isoplane: snap::iso::IsoPlane,
    pub annoallvisible: bool,
    pub annoautoscale: bool,
    /// QPMODE: show the Quick Properties palette when objects are selected.
    pub qpmode: bool,
    /// HIGHLIGHT: selected objects are highlighted (their grips show either way). Not saved:
    /// every session starts with it on, as in AutoCAD, so it can't stay off unnoticed.
    pub highlight: bool,
    /// SELECTIONEFFECT: how selected objects are highlighted: 0 dashed, 1 redrawn in the
    /// selection colour.
    pub selectioneffect: u8,
    /// DEFAULTGIZMO: the gizmo on objects selected in a 3D view, to move, turn or scale them
    /// with the pointer: 0 move, 1 rotate, 2 scale, 3 none.
    pub defaultgizmo: u8,
    /// SELECTIONPREVIEW bits: the object under the cursor is highlighted (1) when no command is
    /// active, (2) when a command asks for objects.
    pub selectionpreview: u8,
    /// PREVIEWEFFECT: how that object is highlighted: 0 dashed, 1 thicker, 2 dashed and thicker.
    pub previeweffect: u8,
    /// PREVIEWFILTER bits: objects the cursor never highlights: 1 on locked layers, 2 xrefs,
    /// 4 tables, 8 multiline text, 16 hatches, 32 in groups.
    pub previewfilter: u8,
    /// GRIPS: selected objects show their grips (0 off; AutoCAD's 2, more grips on polylines,
    /// shows them as 1 does).
    pub grips: u8,
    /// GRIPOBJLIMIT: no grips while more objects than this are selected (0: no limit).
    pub gripobjlimit: u32,
    /// SELECTIONAREA: the selection window and crossing areas are filled.
    pub selectionarea: bool,
    /// WINDOWAREACOLOR, CROSSINGAREACOLOR: their colours (ACI 1-255).
    pub windowareacolor: u8,
    pub crossingareacolor: u8,
    /// SELECTIONAREAOPACITY: their opacity, 0-100.
    pub selectionareaopacity: u8,
    /// POLARMODE bits ([`snap::tracking::polarmode`]); polar tracking itself is on while
    /// `polarmode` is (AUTOSNAP bit 8, F10).
    pub polar_flags: u32,
    /// POLARADDANG: additional polar tracking angles (radians), used with POLARMODE bit 4.
    pub polaraddang: Vec<f64>,
    /// SNAPTYPE 1: snap mode (F9) snaps along tracking paths at POLARDIST steps (PolarSnap)
    /// instead of to the grid.
    pub polarsnap: bool,
    /// POLARDIST: the PolarSnap step; 0 uses the snap X spacing.
    pub polardist: f64,
    /// The current UCS's X axis, radians from world +X: ortho, polar and object snap tracking
    /// work along the UCS axes. Filled in by [`Session::drafting_settings`]; not a setting.
    #[serde(skip)]
    pub ucs_angle: f64,
    /// AUDITCTL: 1 creates an audit report (.adt) file when AUDIT is run (default: 0).
    pub auditctl: bool,
    /// ATTREQ: 0 inserts blocks with their attributes' default values instead of asking for them
    /// (default: 1). A profile setting, kept between sessions (AutoCAD keeps it in the registry).
    pub attreq: bool,
    /// ATTDIA: 1 (the default, AutoCAD's initial value) asks for the attribute values of an
    /// INSERT a person started in the Edit Attributes dialog; 0 asks at the command line. A
    /// profile setting, kept between sessions (AutoCAD keeps it in the registry and ignores the
    /// value an old file carries).
    pub attdia: bool,
}

impl Settings {
    /// The bits object snaps take beside OSMODE: [`snap::mode::HATCH`] with OSNAPHATCH, and
    /// [`snap::mode::DIM_EXT`] when OSOPTIONS lets snaps find dimension extension lines.
    pub fn snap_extras(&self) -> u32 {
        (if self.osnaphatch { snap::mode::HATCH } else { 0 }) | (if self.osnap_dim_ext { snap::mode::DIM_EXT } else { 0 })
    }

    /// OSOPTIONS: 1 object snaps ignore hatches (OSNAPHATCH 0), 4 they ignore dimension
    /// extension lines. Bit 2 (negative Z in a dynamic UCS) is kept and read back but has no
    /// effect here.
    pub fn osoptions(&self) -> u8 {
        u8::from(!self.osnaphatch) | (u8::from(self.osoptions_neg_z) << 1) | (u8::from(!self.osnap_dim_ext) << 2)
    }

    /// Set OSOPTIONS ([`Settings::osoptions`]).
    pub fn set_osoptions(&mut self, bits: u8) {
        self.osnaphatch = bits & 1 == 0;
        self.osnap_dim_ext = bits & 4 == 0;
        self.osoptions_neg_z = bits & 2 != 0;
    }

    /// The INSUNITS of a new drawing made without a template: MEASUREINIT's system, in
    /// MEASUREINITUNITS when that is one of the system's units.
    pub fn new_drawing_units(&self) -> i64 {
        Settings::new_units_in(self.measureinit, self.measureinit_units)
    }

    /// [`Settings::new_drawing_units`] for MEASUREINIT `metric` and MEASUREINITUNITS `units`.
    pub fn new_units_in(metric: bool, units: u8) -> i64 {
        let units = i64::from(units);
        match (metric, units) {
            (true, 4..=6) | (false, 1 | 2) => units,
            (true, _) => 4,
            (false, _) => 1,
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            osmode: 4133,
            osmode3d: crate::snap::mode3d::DEFAULT,
            orthomode: false,
            polarmode: true,
            polarang: std::f64::consts::FRAC_PI_2,
            gridmode: true,
            snapmode: false,
            snapunit: Vec2::new(0.5, 0.5),
            osnaphatch: false,
            osnap_dim_ext: false,
            osoptions_neg_z: false,
            gridunit: Vec2::new(0.5, 0.5),
            gridmajor: 5,
            zoomfactor: 60,
            measureinit: false,
            measureinit_units: 4,
            view_layer_snapshot: true,
            dynmode: true,
            dyndigrip: 31,
            dyndivis: 1,
            dynpi_cartesian: false,
            dynpi_absolute: false,
            dynprompt: true,
            lwdisplay: false,
            transparency_display: true,
            plot_transparency_override: 1,
            selection_cycling: false,
            selection_cycling_display: 2,
            selectsimilarmode: 130,
            otrack: true,
            ducs: true,
            pickbox: 3.0,
            aperture: 10.0,
            pickfirst: true,
            acadlspasdoc: false,
            cmdecho: true,
            filedia: true,
            pickadd: true,
            mbuttonpan: true,
            pickdrag: true,
            pickstyle: 1,
            pickauto: 5,
            layerdlgmode: true,
            gripsize: 5.0,
            cursorsize: 5.0,
            maxarray: 100_000,
            isodraft: false,
            isoplane: snap::iso::IsoPlane::Left,
            annoallvisible: true,
            annoautoscale: false,
            qpmode: false,
            highlight: true,
            selectioneffect: 1,
            defaultgizmo: 0,
            selectionpreview: 3,
            previeweffect: 2,
            previewfilter: 3,
            grips: 1,
            gripobjlimit: 100,
            selectionarea: true,
            windowareacolor: 150,
            crossingareacolor: 100,
            selectionareaopacity: 25,
            polar_flags: 0,
            polaraddang: Vec::new(),
            polarsnap: false,
            polardist: 0.0,
            ucs_angle: 0.0,
            auditctl: false,
            attreq: true,
            attdia: true,
        }
    }
}
