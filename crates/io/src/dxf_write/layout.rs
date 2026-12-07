use super::ctx::Ctx;
use super::header::model_ucs;
use super::{Bounds2, Drawing, Entity, EntityKind, Handle, HashMap, Layout, Vec2, Vec3, VportConfig, VportTile, W, dxf_ext};

/// Layouts with viewports but without the paper-space viewport (id 1, the sheet itself), keyed
/// by their first viewport. AutoCAD and DWG take a layout's first viewport as its paper-space
/// viewport (DWG does not store viewport ids; readers number them in order), so a layout made in
/// DraftCraft, whose paper-space viewport is implicit, gets one written ahead of its viewports.
pub(super) fn paper_views(d: &Drawing) -> HashMap<Handle, usize> {
    let mut out = HashMap::new();
    'layouts: for (i, l) in d.layouts.iter().enumerate() {
        let mut first = None;
        for e in l.entities.iter() {
            if let EntityKind::Viewport(v) = &e.kind {
                if v.id == 1 {
                    continue 'layouts;
                }
                first.get_or_insert(e.handle);
            }
        }
        if let Some(h) = first {
            out.insert(h, i);
        }
    }
    out
}

/// A layout's entities with its paper-space viewport (id 1) first. DWG stores no viewport ids and
/// readers number a layout's viewports in order, so the sheet must lead even when the draw order
/// (SORTENTS) put it behind a model viewport; otherwise that viewport becomes the sheet.
pub(super) fn sheet_first(l: &Layout) -> Vec<&Entity> {
    let sheet = |e: &&Entity| matches!(&e.kind, EntityKind::Viewport(v) if v.id == 1);
    let all = || l.entities.iter().map(|e| e.as_ref());
    all().filter(sheet).chain(all().filter(|e| !sheet(e))).collect()
}

/// Paper units per paper-space unit of layout `l`: its custom plot scale (groups 142/143), so
/// the sheet is as large in paper space as it plots (a 420 mm sheet at 49.6 mm per unit is 8.47
/// units wide, #2108). 1 when it is scaled to fit or the scale is unusable.
fn sheet_scale(l: &Layout) -> f64 {
    let s = l.page.scale;
    if l.page.scale_to_fit || !(s.is_finite() && (1e-6..=1e6).contains(&s)) { 1.0 } else { s }
}

/// The paper-space viewport (id 1) of the layout whose first viewport is `e`, if it needs one
/// ([`paper_views`]): the whole sheet, viewed 1:1. Marked with DraftCraft xdata so that our reader
/// leaves it implicit again.
pub(super) fn paper_view(w: &mut W, d: &Drawing, e: &Entity, owner: &str, cx: &Ctx) {
    let Some(l) = cx.paper_views.get(&e.handle).and_then(|i| d.layouts.get(*i)) else { return };
    let paper = draftcraft_render::paper::sheet(d, &l.name).map(|s| s.size).unwrap_or(Vec2::new(12.0, 9.0));
    let size = paper / sheet_scale(l);
    let center = size * 0.5;
    let h = w.h();
    w.s(0, "VIEWPORT");
    w.s(5, h);
    w.s(330, owner);
    w.s(100, "AcDbEntity");
    w.i(67, 1);
    w.s(8, "0");
    w.s(100, "AcDbViewport");
    w.p(10, center.to3(0.0));
    w.f(40, size.x);
    w.f(41, size.y);
    w.i(68, 1);
    w.i(69, 1);
    w.p2(12, center);
    w.f(45, size.y);
    w.i(90, 32768);
    w.s(1001, dxf_ext::APP);
    w.s(1000, dxf_ext::PAPER_VIEW);
}

/// The VPORT table: the `*Active` model space tiles (one viewport on the extents when there is no
/// tiled configuration) and the saved configurations, each tile a record, the current one first.
pub(super) fn vport_table(w: &mut W, d: &Drawing, ext: Bounds2) {
    // An untiled view's twist: the lone `*Active` tile the editor keeps for it.
    let lone = d.vports.iter().find(|c| c.is_active() && c.tiles.len() == 1).and_then(|c| c.tiles.first());
    let twist = lone.map_or(0.0, |t| draftcraft_geom::norm_angle(t.twist));
    // The extents fitted as the turned view sees them.
    let (center, height) = if ext.is_empty() {
        (Vec2::new(6.0, 4.5), 9.0)
    } else if twist == 0.0 {
        (ext.center(), (ext.height() * 1.1).max(1e-6))
    } else {
        let r = Bounds2::from_points(ext.corners().map(|p| p.rotate(twist)));
        let height = r.height() * 1.1;
        (r.center().rotate(-twist), if height.is_finite() { height.max(1e-6) } else { 9.0 })
    };
    let single = VportTile { min: Vec2::ZERO, max: Vec2::new(1.0, 1.0), center, height, aspect: 1.6, twist, view3d: lone.and_then(|t| t.view3d) };
    let tiled = d.vports.iter().find(|c| c.is_active() && c.tiles.len() > 1);
    let mut records: Vec<(&str, &VportTile)> = match tiled {
        Some(c) => c.tiles.iter().map(|t| (VportConfig::ACTIVE, t)).collect(),
        None => vec![(VportConfig::ACTIVE, &single)],
    };
    records.extend(d.vports.iter().filter(|c| !c.is_active() && !c.name.is_empty()).flat_map(|c| c.tiles.iter().map(|t| (c.name.as_str(), t))));
    let th = table_head(w, "VPORT", records.len());
    let finite = |p: Vec2, or: Vec2| if p.is_finite() { p } else { or };
    for (name, t) in records {
        record_head(w, "VPORT", &th, "AcDbViewportTableRecord");
        w.s(2, name);
        w.i(70, 0);
        w.p2(10, finite(t.min, Vec2::ZERO));
        w.p2(11, finite(t.max, Vec2::new(1.0, 1.0)));
        // A 3D view keeps its own centre, size and twist.
        let v3 = t.view3d.filter(draftcraft_doc::TileView3d::usable);
        let twist = draftcraft_geom::norm_angle(v3.map_or(t.twist, |v| v.twist));
        w.p2(12, v3.map_or_else(|| dxf_ext::model_center_to_dcs(finite(t.center, Vec2::ZERO), twist), |v| v.center));
        // Snap grid origin and rotation (SNAPBASE, SNAPANG in degrees): R13+ files keep them here.
        w.p2(13, d.header.point("SNAPBASE").map(|p| p.xy()).filter(|p| p.is_finite()).unwrap_or(Vec2::ZERO));
        w.p2(14, d.header.snap_unit());
        w.p2(15, d.header.grid_unit());
        w.p(16, v3.map_or(Vec3::Z, |v| v.direction));
        w.p(17, v3.map_or(Vec3::ZERO, |v| v.target));
        let height = v3.map_or(t.height, |v| v.height);
        w.f(40, if height.is_finite() && height > 0.0 { height } else { 1.0 });
        w.f(41, if t.aspect.is_finite() && t.aspect > 0.0 { t.aspect } else { 1.0 });
        w.f(42, v3.map_or(50.0, |v| v.lens));
        w.f(50, d.header.f64("SNAPANG", 0.0));
        w.f(51, twist.to_degrees());
        // The view mode (bit 1: perspective) and render mode of a 3D view.
        if let Some(v) = v3 {
            w.i(71, i64::from(v.perspective));
        }
        // UCSICON: bit 1 shows the icon, bit 2 puts it at the UCS origin. A setting of the shown
        // configuration (there is no header variable for it).
        if name == VportConfig::ACTIVE {
            w.i(74, d.header.i64("UCSICON", 3).clamp(0, 3));
        }
        if let Some(v) = v3 {
            w.i(281, v.style.render_mode());
        }
        // The shown configuration's tiles keep model space's current UCS (UCSVP 1).
        if name == VportConfig::ACTIVE {
            let ucs = model_ucs(d);
            w.i(65, 1);
            w.p(110, ucs.origin);
            w.p(111, ucs.x_axis);
            w.p(112, ucs.y_axis);
            w.i(79, 0);
            // The named UCS it is (none: unnamed). The UCS table comes after VPORT, so the
            // handle is filled in once that table has given it one ([`W::vport_ucs`]).
            if !ucs.name.is_empty() {
                w.s(345, "0");
                w.vport_ucs.push((w.t.len() - 1, ucs.name.to_ascii_uppercase()));
            }
            w.f(146, 0.0);
        }
        // The visual style by name: AutoCAD's render modes are fewer than the styles.
        if let Some(v) = v3 {
            w.s(1001, dxf_ext::APP);
            w.s(1000, dxf_ext::VISUAL_STYLE);
            w.s(1000, v.style.name());
        }
    }
    w.s(0, "ENDTAB");
}

pub(super) fn table_head(w: &mut W, name: &str, count: usize) -> String {
    let h = w.h();
    w.s(0, "TABLE");
    w.s(2, name);
    w.s(5, h.clone());
    w.s(330, "0");
    w.s(100, "AcDbSymbolTable");
    w.i(70, count as i64);
    h
}

pub(super) fn record_head(w: &mut W, kind: &str, owner: &str, subclass: &str) -> String {
    let h = w.h();
    w.s(0, kind);
    w.s(if kind == "DIMSTYLE" { 105 } else { 5 }, h.clone());
    w.s(330, owner);
    w.s(100, "AcDbSymbolTableRecord");
    w.s(100, subclass);
    h
}
