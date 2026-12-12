use super::{DimVal, Drawing, HVal, K, Ucs, Vec3, Version, W, dxf_ext};

/// Header variables we write, with their group codes (DXF Reference, HEADER section).
/// `P2`/`P3` = 2D/3D point.
const HEADER_VARS: &[(&str, i32)] = &[
    ("INSBASE", -3),
    ("LIMMIN", -2),
    ("LIMMAX", -2),
    ("SNAPUNIT", -2),
    ("GRIDUNIT", -2),
    ("ORTHOMODE", 70),
    ("FILLMODE", 70),
    ("MIRRTEXT", 70),
    ("LTSCALE", 40),
    ("ATTMODE", 70),
    ("TEXTSIZE", 40),
    ("TRACEWID", 40),
    ("CMLSTYLE", 2),
    ("CMLJUST", 70),
    ("CMLSCALE", 40),
    ("TEXTSTYLE", 7),
    ("CLAYER", 8),
    ("CELTYPE", 6),
    ("CECOLOR", 62),
    ("CELTSCALE", 40),
    ("DIMSCALE", 40),
    ("DIMSTYLE", 2),
    ("LUNITS", 70),
    ("LUPREC", 70),
    // Current entity transparency: DXF group 440 transparency word.
    ("CETRANSPARENCY", 440),
    ("AUNITS", 70),
    ("AUPREC", 70),
    ("ELEVATION", 40),
    ("THICKNESS", 40),
    ("FILLETRAD", 40),
    ("CHAMFERA", 40),
    ("CHAMFERB", 40),
    ("ANGBASE", 50),
    ("ANGDIR", 70),
    // Model space's current UCS (each layout's is in its LAYOUT object).
    ("UCSNAME", 2),
    ("UCSORG", -3),
    ("UCSXDIR", -3),
    ("UCSYDIR", -3),
    ("PDMODE", 70),
    ("PDSIZE", 40),
    ("PLINEWID", 40),
    ("CELWEIGHT", 370),
    ("LWDISPLAY", 290),
    ("PSTYLEMODE", 290),
    ("INSUNITS", 70),
    ("MEASUREMENT", 70),
    ("PSLTSCALE", 70),
    // Dimensions' associativity and hidden text in plots: the DWG header and its variables
    // dictionary carry them too.
    ("DIMASSOC", 280),
    ("HIDETEXT", 280),
    // The geographic location (GEOGRAPHICLOCATION): degrees, and the north direction in radians.
    ("LATITUDE", 40),
    ("LONGITUDE", 40),
    ("NORTHDIRECTION", 40),
];

/// Settings DraftCraft keeps as a file has them and writes back unchanged, with their group codes
/// (DXF Reference, HEADER section): without them a file saved again would reset each to its
/// default (`$ISOLINES` 4 → 8, `$STYLESHEET` lost, `$XCLIPFRAME`, the paper limits...). Not here:
/// what is computed on saving (extents, version, handle seed, the save's own dates and user),
/// handles of objects (written again under new handles), and the `$DIM*` variables, which follow
/// the current dimension style (#1051). `$TILEMODE` is the space the drawing was saved in: the
/// app sets it to the one shown when it saves.
const KEPT_VARS: &[(&str, i32)] = &[
    ("PLIMMIN", -2),
    ("PLIMMAX", -2),
    ("PELEVATION", 40),
    ("ISOLINES", 70),
    ("XCLIPFRAME", 280),
    ("STYLESHEET", 1),
    ("CHAMFERC", 40),
    ("CHAMFERD", 40),
    ("DGNFRAME", 280),
    ("DWFFRAME", 280),
    ("SOLIDHIST", 280),
    ("SHOWHIST", 280),
    ("MAXACTVP", 70),
    ("INTERFERECOLOR", 62),
    ("MENU", 1),
    ("SORTENTS", 280),
    ("INDEXCTL", 280),
    ("VISRETAIN", 70),
    ("SKETCHINC", 40),
    ("HALOGAP", 280),
    ("INTERSECTIONCOLOR", 70),
    ("INTERSECTIONDISPLAY", 290),
    ("OBSCOLOR", 70),
    ("OBSLTYPE", 280),
    ("PROJECTNAME", 1),
    ("HYPERLINKBASE", 1),
    ("USERI1", 70),
    ("USERI2", 70),
    ("USERI3", 70),
    ("USERI4", 70),
    ("USERI5", 70),
    ("USERR1", 40),
    ("USERR2", 40),
    ("USERR3", 40),
    ("USERR4", 40),
    ("USERR5", 40),
    ("PSVPSCALE", 40),
    ("CAMERAHEIGHT", 40),
    ("CAMERADISPLAY", 290),
    ("LENSLENGTH", 40),
    ("PLINEGEN", 70),
    ("DISPSILH", 70),
    ("PROXYGRAPHICS", 70),
    ("XEDIT", 290),
    ("CEPSNTYPE", 380),
    ("SPLFRAME", 70),
    ("SPLINESEGS", 70),
    ("SPLINETYPE", 70),
    ("SURFTAB1", 70),
    ("SURFTAB2", 70),
    ("SURFTYPE", 70),
    ("SURFU", 70),
    ("SURFV", 70),
    ("SHADEDGE", 70),
    ("SHADEDIF", 70),
    ("FACETRES", 40),
    ("QTEXTMODE", 70),
    ("REGENMODE", 70),
    ("WORLDVIEW", 70),
    ("USRTIMER", 70),
    ("TREEDEPTH", 70),
    ("UNITMODE", 70),
    ("LOFTANG1", 40),
    ("LOFTANG2", 40),
    ("LOFTMAG1", 40),
    ("LOFTMAG2", 40),
    ("LOFTPARAM", 70),
    ("LOFTNORMALS", 280),
    ("TIMEZONE", 70),
    ("LIGHTGLYPHDISPLAY", 280),
    ("TILEMODE", 70),
    ("TILEMODELIGHTSYNCH", 280),
    ("CSHADOW", 280),
    ("SHADOWPLANELOCATION", 40),
    ("STEPSPERSEC", 40),
    ("STEPSIZE", 40),
    ("3DDWFPREC", 40),
    ("PSOLWIDTH", 40),
    ("PSOLHEIGHT", 40),
    ("ENDCAPS", 280),
    ("JOINSTYLE", 280),
    ("EXTNAMES", 290),
    ("REALWORLDSCALE", 290),
    // Dimension settings DraftCraft's dimension styles don't hold: AutoCAD's own and those of
    // earlier versions (DIMASO, DIMSHO), and DIMSTYLE settings the model lacks (DIMUPT, DIMALTTD,
    // DIMALTTZ, DIMTXTDIRECTION, the sub-unit ones), so they stay as read whatever style is
    // current. `$DIMSAH` is written with the other `$DIM*` variables, from the current style.
    ("DIMASO", 70),
    ("DIMSHO", 70),
    ("DIMUPT", 70),
    ("DIMALTTD", 70),
    ("DIMALTTZ", 70),
    ("DIMTXTDIRECTION", 70),
    ("DIMMZF", 40),
    ("DIMMZS", 6),
    ("DIMALTMZF", 40),
    ("DIMALTMZS", 6),
    ("LIMCHECK", 70),
    ("PLIMCHECK", 70),
    ("PELLIPSE", 70),
    ("SKPOLY", 70),
    ("TEXTQLTY", 70),
    ("OLESTARTUP", 290),
    ("TSTACKALIGN", 70),
    ("TSTACKSIZE", 70),
    ("PINSBASE", -3),
    // Paper space's current UCS, and the origins of the orthographic UCSs of both spaces. A
    // name (group 2) is written only when it is empty or names a UCS the drawing has. PUCSORG,
    // PUCSXDIR, PUCSYDIR and PUCSNAME are the active layout's UCS when saved ([`paper_ucs`]),
    // and the ORTHOVIEWs are kept only while still true ([`still_ortho`]).
    ("PUCSBASE", 2),
    ("PUCSNAME", 2),
    ("PUCSORG", -3),
    ("PUCSXDIR", -3),
    ("PUCSYDIR", -3),
    ("PUCSORTHOREF", 2),
    ("PUCSORTHOVIEW", 70),
    ("PUCSORGTOP", -3),
    ("PUCSORGBOTTOM", -3),
    ("PUCSORGLEFT", -3),
    ("PUCSORGRIGHT", -3),
    ("PUCSORGFRONT", -3),
    ("PUCSORGBACK", -3),
    ("UCSBASE", 2),
    ("UCSORTHOREF", 2),
    ("UCSORTHOVIEW", 70),
    ("UCSORGTOP", -3),
    ("UCSORGBOTTOM", -3),
    ("UCSORGLEFT", -3),
    ("UCSORGRIGHT", -3),
    ("UCSORGFRONT", -3),
    ("UCSORGBACK", -3),
];

/// The first DXF version that knows the header variable `name`, for those written in a group
/// AutoCAD 2000 can't skip: an older file leaves them out. AutoCAD 2000 passes over a variable it
/// doesn't know in most groups (DraftCraft keeps the rest for its own round trip), but stops at one
/// in group 290 or 440: `$INTERSECTIONDISPLAY` kept from a newer drawing ended the reading of the
/// whole file ("Error 50 in drawing header... DXF input invalid", AutoCAD 2027).
fn since(name: &str) -> Version {
    match name {
        "INTERSECTIONDISPLAY" => Version::R2004,
        "CAMERADISPLAY" | "REALWORLDSCALE" => Version::R2007,
        "CETRANSPARENCY" => Version::R2010,
        _ => Version::R2000,
    }
}

/// One kept variable as read: a point as 10/20, a number or text in its own group. A value of
/// another kind than the group takes (a hostile file's) is not written.
fn kept_var(w: &mut W, name: &str, code: i32, v: &HVal) {
    match (code, v) {
        (-2, HVal::Point(p)) if p.is_finite() => {
            w.s(9, format!("${name}"));
            w.f(10, p.x);
            w.f(20, p.y);
        }
        (40, v) => {
            if let Some(f) = v.as_f64().filter(|f| f.is_finite()) {
                w.s(9, format!("${name}"));
                w.f(40, f);
            }
        }
        (62 | 70 | 280 | 290 | 380, v) => {
            if let Some(i) = v.as_i64().filter(|i| i16::try_from(*i).is_ok()) {
                w.s(9, format!("${name}"));
                w.i(code, i);
            }
        }
        (-3, HVal::Point(p)) if p.is_finite() => {
            w.s(9, format!("${name}"));
            w.p(10, *p);
        }
        (1 | 2 | 6, HVal::Str(t)) => {
            w.s(9, format!("${name}"));
            w.s(code, t);
        }
        _ => {}
    }
}

/// Model space's current UCS from the header (UCSORG, UCSXDIR, UCSYDIR, UCSNAME): unusable
/// values are the World UCS's, so a broken one read from a file isn't written back.
pub(super) fn model_ucs(d: &Drawing) -> Ucs {
    let h = &d.header;
    let p = |name: &str| h.point(name).filter(|v| v.is_finite());
    let axis = |name: &str| p(name).filter(|v| v.len() > 1e-12);
    let (x, y, usable) = match (axis("UCSXDIR"), axis("UCSYDIR")) {
        (Some(x), Some(y)) if x.cross(y).len() > 1e-9 * x.len() * y.len() => (x, y, true),
        _ => (Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 1.0, 0.0), false),
    };
    // The name only of a UCS table record whose frame the current UCS still is: a name read from
    // a file without its record, beside axes replaced by the World UCS's, or beside an origin or
    // axes of its own (restoring the name would move the UCS) is dropped.
    let origin = p("UCSORG").unwrap_or(Vec3::ZERO);
    let raw = h.str("UCSNAME", "");
    let name = crate::dxf_ext::named_ucs(&d.ucss, &raw, origin, x, y).filter(|_| usable).map(|u| u.name.clone()).unwrap_or_default();
    Ucs { name, origin, x_axis: x, y_axis: y }
}

/// Paper space's current UCS: the active layout's (the first by tab order when none is active),
/// the World UCS when it has none or its axes are unusable. Its name only while the frame is
/// still that named UCS's.
fn paper_ucs(d: &Drawing) -> Ucs {
    let world = Ucs { name: String::new(), origin: Vec3::ZERO, x_axis: Vec3::new(1.0, 0.0, 0.0), y_axis: Vec3::new(0.0, 1.0, 0.0) };
    let Some(u) = d.paper_space_layouts().first().and_then(|l| l.ucs.as_ref()) else { return world };
    if !(u.origin.is_finite() && dxf_ext::usable_axes(u.x_axis, u.y_axis)) {
        return world;
    }
    let name = dxf_ext::named_ucs(&d.ucss, &u.name, u.origin, u.x_axis, u.y_axis).map(|n| n.name.clone()).unwrap_or_default();
    Ucs { name, origin: u.origin, x_axis: u.x_axis, y_axis: u.y_axis }
}

/// `view` (UCSORTHOVIEW or PUCSORTHOVIEW as read: 1 Top, 2 Bottom, 3 Front, 4 Back, 5 Left,
/// 6 Right) while `ucs` still has that orthographic view's axes, relative to the base UCS the
/// header's `base_var` names (the World UCS when it names none the drawing has); else 0, not
/// orthographic.
fn still_ortho(d: &Drawing, view: &HVal, ucs: &Ucs, base_var: &str) -> i64 {
    let n = view.as_i64().unwrap_or(0);
    // The view's X and Y axes in the base UCS's own axes.
    let (x, y) = match n {
        1 => ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
        2 => ([1.0, 0.0, 0.0], [0.0, -1.0, 0.0]),
        3 => ([1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
        4 => ([-1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
        5 => ([0.0, -1.0, 0.0], [0.0, 0.0, 1.0]),
        6 => ([0.0, 1.0, 0.0], [0.0, 0.0, 1.0]),
        _ => return 0,
    };
    let base = d.header.str(base_var, "");
    let (bx, by) = d
        .ucss
        .iter()
        .find(|u| !base.trim().is_empty() && u.name.eq_ignore_ascii_case(base.trim()))
        .filter(|u| dxf_ext::usable_axes(u.x_axis, u.y_axis))
        .map_or((Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 1.0, 0.0)), |u| (u.x_axis, u.y_axis));
    let unit = |v: Vec3| v * (1.0 / v.len());
    let (bx, by) = (unit(bx), unit(by));
    let bz = unit(bx.cross(by));
    let at = |c: [f64; 3]| bx * c[0] + by * c[1] + bz * c[2];
    let same = |a: Vec3, b: Vec3| a.len() > 1e-12 && (unit(a) - b).len() <= 1e-9;
    if same(ucs.x_axis, at(x)) && same(ucs.y_axis, at(y)) { n } else { 0 }
}

/// The current dimension style's variables as header variables (`$DIMTXT`, `$DIMDEC`…), after
/// `$DIMSTYLE`: AutoCAD draws new and updated dimensions with the header's DIM* values, which
/// otherwise stay its defaults (0.18 text, 4 decimals) whatever the current style says (#1051).
/// The header's own values that differ from the style (AutoCAD's style overrides, which
/// DraftCraft draws new dimensions with too) are written as they are: writing the style's
/// instead changed the size of every dimension drawn after the save. An override naming a text
/// style or block the drawing doesn't have (a header left behind by a rename or a deletion) is
/// not one: the style's own is written. `$DIMSCALE` is a header variable of its own. `$DIMSAH`
/// follows the arrowheads written, as the DIMSTYLE record's group 173 does.
fn dim_header_vars(w: &mut W, d: &Drawing) {
    let name = d.header.str("DIMSTYLE", "Standard");
    let Some(style) = d.dim_styles.iter().find(|s| s.name.eq_ignore_ascii_case(&name)) else {
        // No style to follow: `$DIMSAH` as read.
        if let Some(v) = d.header.get("DIMSAH") {
            kept_var(w, "DIMSAH", 70, v);
        }
        return;
    };
    let mut overrides = d.dim_overrides();
    overrides.retain(|field, value| {
        let Some(n) = value.as_str() else { return true };
        match field.as_str() {
            "textStyle" => d.text_style(n).is_some(),
            "arrowBlock" | "arrowBlock1" | "arrowBlock2" | "leaderArrowBlock" => {
                n.trim().is_empty() || dxf_ext::arrow_block_name(n).is_some() || d.block(n.trim()).is_some()
            }
            _ => true,
        }
    });
    let effective = style.with_overrides(&overrides);
    let v = serde_json::to_value(&effective).unwrap_or_default();
    let none = |_: &str| None;
    for (var, field) in draftcraft_doc::DIMVARS {
        if *var == "DIMSCALE" {
            continue;
        }
        let (Some(value), Some((_, _, kind))) = (v.get(*field), dxf_ext::DIM_CODES.iter().find(|(f, _, _)| f == field)) else { continue };
        match kind {
            // Names, not handles, in the header.
            K::TextStyle | K::Block => {
                let Some(n) = value.as_str() else { continue };
                if *kind == K::TextStyle && n.trim().is_empty() {
                    continue;
                }
                w.s(9, format!("${var}"));
                w.s(if *kind == K::TextStyle { 7 } else { 1 }, n);
            }
            // By name, as AutoCAD writes them (empty: none, which is ByBlock); the header's
            // own spelling when it means the same linetype, so a reference to the ByBlock record
            // stays one. Only a linetype the drawing has: AutoCAD would refuse another.
            K::Linetype => {
                let Some(n) = value.as_str() else { continue };
                let byblock = |s: &str| s.trim().is_empty() || s.eq_ignore_ascii_case("BYBLOCK");
                let own = d.header.str(var, "");
                let same = own.eq_ignore_ascii_case(n) || (byblock(&own) && byblock(n));
                let name = if same { own } else { n.to_string() };
                let known = name.trim().is_empty()
                    || name.eq_ignore_ascii_case("BYBLOCK")
                    || name.eq_ignore_ascii_case("BYLAYER")
                    || d.linetypes.iter().any(|l| l.name.eq_ignore_ascii_case(&name));
                if known {
                    w.s(9, format!("${var}"));
                    w.s(6, name);
                }
            }
            _ => match dxf_ext::encode(*kind, value, &none, &none, &none) {
                Some(DimVal::Real(x)) => {
                    w.s(9, format!("${var}"));
                    w.f(40, x);
                }
                Some(DimVal::Int(i)) if i16::try_from(i).is_ok() => {
                    w.s(9, format!("${var}"));
                    w.i(70, i);
                }
                Some(DimVal::Str(t)) => {
                    w.s(9, format!("${var}"));
                    w.s(1, t);
                }
                _ => {}
            },
        }
    }
    let separate = !effective.arrow_block1.trim().is_empty() || !effective.arrow_block2.trim().is_empty();
    w.s(9, "$DIMSAH");
    w.i(70, i64::from(separate));
}

pub(super) fn header_vars(w: &mut W, d: &Drawing, version: Version) {
    for (name, code) in HEADER_VARS {
        if version < since(name) {
            continue;
        }
        let Some(v) = d.header.get(name) else { continue };
        match (*code, v) {
            (-2 | -3, HVal::Point(p)) => {
                let p = match *name {
                    "SNAPUNIT" => d.header.snap_unit().to3(0.0),
                    "GRIDUNIT" => d.header.grid_unit().to3(0.0),
                    "UCSORG" => model_ucs(d).origin,
                    "UCSXDIR" => model_ucs(d).x_axis,
                    "UCSYDIR" => model_ucs(d).y_axis,
                    _ => *p,
                };
                w.s(9, format!("${name}"));
                w.f(10, p.x);
                w.f(20, p.y);
                if *code == -3 {
                    w.f(30, p.z);
                }
            }
            (-2 | -3, _) => {}
            (c @ (40 | 50), v) => {
                if let Some(f) = v.as_f64() {
                    // ANGBASE is held in radians; `$ANGBASE` is in degrees.
                    let f = if *name == "ANGBASE" { f.to_degrees() } else { f };
                    w.s(9, format!("${name}"));
                    w.f(c, f);
                }
            }
            (c @ (62 | 70 | 280 | 290 | 370 | 440), v) => {
                if let Some(i) = v.as_i64() {
                    w.s(9, format!("${name}"));
                    w.i(c, i);
                }
            }
            // Only the name of a UCS the drawing has, with the axes written above.
            (c, _) if *name == "UCSNAME" => {
                w.s(9, "$UCSNAME");
                w.s(c, model_ucs(d).name);
            }
            (c, v) => {
                if let Some(t) = v.as_str() {
                    w.s(9, format!("${name}"));
                    w.s(c, t);
                }
            }
        }
    }
    // Paper space's current UCS is written whenever the file read had it or a layout has a UCS
    // of its own (a drawing started here, whose header never had it).
    let own_paper = d.layouts.iter().any(|l| l.ucs.is_some()).then(|| paper_ucs(d));
    for (name, code) in KEPT_VARS {
        if version < since(name) {
            continue;
        }
        // Paper space's current UCS is the active layout's, and an orthographic view is named
        // only while the current UCS still is that view: the values read go stale once the UCS
        // or the active layout changes.
        let read = d.header.get(name);
        let paper = || own_paper.clone().unwrap_or_else(|| paper_ucs(d));
        let derived = match (*name, read) {
            ("PUCSORG", r) if r.is_some() || own_paper.is_some() => Some(HVal::Point(paper().origin)),
            ("PUCSXDIR", r) if r.is_some() || own_paper.is_some() => Some(HVal::Point(paper().x_axis)),
            ("PUCSYDIR", r) if r.is_some() || own_paper.is_some() => Some(HVal::Point(paper().y_axis)),
            ("PUCSNAME", r) if r.is_some() || own_paper.is_some() => Some(HVal::Str(paper().name)),
            ("UCSORTHOVIEW", Some(v)) => Some(HVal::Int(still_ortho(d, v, &model_ucs(d), "UCSORTHOREF"))),
            ("PUCSORTHOVIEW", Some(v)) => Some(HVal::Int(still_ortho(d, v, &paper(), "PUCSORTHOREF"))),
            _ => None,
        };
        let Some(v) = derived.as_ref().or(read) else { continue };
        let ucs_name = |t: &str| t.trim().is_empty() || d.ucss.iter().any(|u| u.name.eq_ignore_ascii_case(t.trim()));
        if *code == 2 && !matches!(v, HVal::Str(t) if ucs_name(t)) {
            continue;
        }
        kept_var(w, name, *code, v);
    }
    // The current material: a kept MATERIAL, by its handle in the file it came from, which
    // `dxf_raw::finish` turns into the handle it is saved under.
    let current = d.header.str("CMATERIAL", "");
    if let Some(h) = draftcraft_doc::Handle::parse_hex(current.trim())
        && d.foreign.objects.iter().any(|o| o.handle == h && o.kind.eq_ignore_ascii_case("MATERIAL"))
    {
        w.s(9, "$CMATERIAL");
        w.s(347, h.hex());
    }
    dim_header_vars(w, d);
}

/// `$DWGCODEPAGE`: before 2007 the code page read from the file when DraftCraft knows it, in which
/// a saved file's text is written (characters outside it as `\U+XXXX` escapes); otherwise, and
/// from 2007 (UTF-8 text), `ANSI_1252`.
pub(crate) fn code_page(d: &Drawing, version: Version) -> String {
    let read = d.header.get("DWGCODEPAGE").and_then(HVal::as_str).map(str::trim).unwrap_or_default();
    let known = read.is_ascii() && read.len() <= 32 && draftcraft_dxf::decode_code_page(b"", read).is_some();
    if version < Version::R2007 && known { read.to_string() } else { "ANSI_1252".into() }
}
