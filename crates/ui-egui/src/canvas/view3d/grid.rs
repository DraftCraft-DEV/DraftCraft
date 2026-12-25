//! The drawing grid in a 3D view: the current UCS's XY plane, ruled as the plan view rules it
//! (from SNAPBASE, turned by SNAPANG, isometric with ISODRAFT) and seen through the view's camera.

use std::sync::Arc;

use draftcraft_engine::ucs::UcsFrame;
use draftcraft_engine::view3d::View3d;
use draftcraft_geom::{Bounds2, Vec2, Vec3};
use egui::{Color32, Pos2, Rect, Shape, Stroke};

use super::Proj;
use crate::CadApp;
use crate::theme::Tokens;

/// The most lines drawn in each family; the spacing grows until it fits.
const MAX_LINES: f64 = 160.0;
/// Pieces each line is cut into in a perspective view, so the far ones can fade.
const PIECES: i64 = 16;
/// How far the grid reaches from the point the view looks at, in view heights.
const REACH: f64 = 10.0;
/// Below this cosine between the line of sight and the plane's normal the plane is edge-on and
/// nothing is drawn; between it and [`FADE_FULL`] the lines fade in.
const EDGE_ON: f64 = 0.03;
const FADE_FULL: f64 = 0.3;
/// cos 30°: neighbouring isometric lines are this many spacings apart.
const COS30: f64 = 0.866_025_403_784_438_6;

/// The grid's spacing and colours.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Rule {
    /// GRIDUNIT X (or SNAPUNIT X when that is zero), in drawing units; with `iso`, GRIDUNIT Y.
    pub unit: f64,
    /// GRIDMAJOR: minor lines per major line.
    pub major: u32,
    /// The isometric grid (ISODRAFT / SNAPSTYL 1): lines at 30°, 90° and 150°.
    pub iso: bool,
    pub minor_color: Color32,
    pub major_color: Color32,
}

/// What the grid's shapes were built from: the same again reuses them.
#[derive(Clone, PartialEq)]
struct Key {
    view: View3d,
    rect: Rect,
    frame: UcsFrame,
    rule: Rule,
}

#[derive(Clone)]
struct Cached {
    key: Key,
    shapes: Arc<Vec<Shape>>,
}

/// Draw the grid when GRIDMODE (F7) is on, behind everything else in the view. Its shapes are
/// kept under `id` (one for the drawing area, one for each other 3D viewport) and built again
/// only when the view, the UCS or the grid settings change.
pub(super) fn draw(app: &CadApp, ctx: &egui::Context, id: egui::Id, painter: &egui::Painter, pr: &Proj, rect: Rect, v: &View3d) {
    let Some((frame, rule)) = setup(app) else { return };
    let key = Key { view: *v, rect, frame, rule };
    let shapes = match ctx.data(|d| d.get_temp::<Cached>(id)).filter(|c| c.key == key) {
        Some(c) => c.shapes,
        None => {
            let shapes = Arc::new(lines(pr, rect, v, &frame, &rule));
            ctx.data_mut(|d| d.insert_temp(id, Cached { key, shapes: shapes.clone() }));
            shapes
        }
    };
    painter.extend(shapes.iter().cloned());
}

/// The grid's plane and rule for the current settings and UCS: `None` while GRIDMODE is off.
/// The plane is the UCS's XY plane (the one a command drawing in a tilted UCS draws on), moved
/// to SNAPBASE and turned by SNAPANG, which are stored in that UCS as the plan view reads them.
fn setup(app: &CadApp) -> Option<(UcsFrame, Rule)> {
    let s = app.session.drafting_settings();
    if !s.gridmode {
        return None;
    }
    let t = Tokens::get();
    let (unit, iso) = if s.isodraft { (s.gridunit.y, true) } else { (if s.gridunit.x > 0.0 { s.gridunit.x } else { s.snapunit.x }, false) };
    let rule = Rule { unit, major: s.gridmajor.max(1), iso, minor_color: t.grid_minor, major_color: t.grid_major };
    let ucs = app.session.ucs_run_frame().unwrap_or_else(|| app.session.ucs());
    let (base, angle) = app.session.doc().map(draftcraft_engine::snap::grid_frame).unwrap_or((Vec2::ZERO, 0.0));
    Some((snap_frame(&ucs, base, angle), rule))
}

/// `ucs` moved to its point `base` and turned by `angle` (radians) about its Z axis; `ucs`
/// itself when that is not a frame.
fn snap_frame(ucs: &UcsFrame, base: Vec2, angle: f64) -> UcsFrame {
    let (sin, cos) = if angle.is_finite() { angle.sin_cos() } else { (0.0, 1.0) };
    let base = if base.is_finite() { base } else { Vec2::ZERO };
    UcsFrame::new(ucs.to_wcs3(base.to3(0.0)), ucs.x * cos + ucs.y * sin, ucs.y * cos - ucs.x * sin).unwrap_or(*ucs)
}

/// The grid's shapes for the current settings and UCS (uncached): none while GRIDMODE is off.
#[cfg(test)]
fn shapes(app: &CadApp, pr: &Proj, rect: Rect, v: &View3d) -> Vec<Shape> {
    setup(app).map(|(frame, rule)| lines(pr, rect, v, &frame, &rule)).unwrap_or_default()
}

/// Where the line of sight through screen point `s` meets the plane, in its UCS coordinates;
/// `None` when it runs along the plane, or (in perspective) meets it behind the eye.
fn hit(pr: &Proj, frame: &UcsFrame, n: Vec3, s: Pos2) -> Option<Vec2> {
    let (o, d) = pr.ray(s);
    let den = d.dot(n);
    if !den.is_finite() || den.abs() < 1e-12 {
        return None;
    }
    let k = (frame.origin - o).dot(n) / den;
    if !k.is_finite() || (pr.cam.is_some() && k <= 0.0) {
        return None;
    }
    let p = frame.to_ucs3(o + d * k).xy();
    p.is_finite().then_some(p)
}

/// How strongly a line at `p` shows, from how squarely the plane is seen there: 0 edge-on, 1
/// from far enough above or below.
fn facing(pr: &Proj, n: Vec3, p: Vec3) -> f64 {
    let sight = match &pr.cam {
        Some(c) => (p - c.eye).normalized(),
        None => pr.dir,
    };
    let c = sight.dot(n).abs();
    if c.is_finite() { ((c - EDGE_ON) / (FADE_FULL - EDGE_ON)).clamp(0.0, 1.0) } else { 0.0 }
}

/// Screen points per drawing unit at `p` (larger nearer the eye in perspective).
fn px_per_unit(pr: &Proj, p: Vec3) -> f64 {
    match &pr.cam {
        Some(c) => pr.scale * c.distance / pr.ahead(c, p),
        None => pr.scale,
    }
}

/// One grid line in the plane's own coordinates: its ends, whether it is a major line, and how
/// far it is from its neighbours.
struct Ruled {
    a: Vec2,
    b: Vec2,
    major: bool,
    spacing: f64,
}

/// The rectangular grid's lines across `lo`..`hi`, `minor` apart, every `major_n`th major.
/// `None` when they could not be placed exactly or would be too many.
fn rect_lines(lo: Vec2, hi: Vec2, minor: f64, major_n: i64) -> Option<Vec<Ruled>> {
    if ((hi.x - lo.x) / minor).max((hi.y - lo.y) / minor) > MAX_LINES {
        return None;
    }
    // Lines far from the origin compared with their spacing cannot be placed exactly.
    let index = |c: f64| (c / minor).abs() < 1e12;
    if !(index(lo.x) && index(lo.y) && index(hi.x) && index(hi.y)) {
        return None;
    }
    let (i0, i1) = ((lo.x / minor).ceil() as i64, (hi.x / minor).floor() as i64);
    let (j0, j1) = ((lo.y / minor).ceil() as i64, (hi.y / minor).floor() as i64);
    let spacing = |major: bool| if major { minor * major_n as f64 } else { minor };
    let mut out = Vec::new();
    for i in i0..=i1 {
        let (x, major) = (i as f64 * minor, i.rem_euclid(major_n) == 0);
        out.push(Ruled { a: Vec2::new(x, lo.y), b: Vec2::new(x, hi.y), major, spacing: spacing(major) });
    }
    for j in j0..=j1 {
        let (y, major) = (j as f64 * minor, j.rem_euclid(major_n) == 0);
        out.push(Ruled { a: Vec2::new(lo.x, y), b: Vec2::new(hi.x, y), major, spacing: spacing(major) });
    }
    Some(out)
}

/// The isometric grid's lines across `lo`..`hi` for lattice spacing `d`, as the plan view draws
/// them. `None` when they would be too many.
fn iso_lines(lo: Vec2, hi: Vec2, d: f64, major_n: i64) -> Option<Vec<Ruled>> {
    let gap = d * COS30;
    if (hi - lo).len() / gap > MAX_LINES {
        return None;
    }
    let major_every = u32::try_from(major_n).unwrap_or(1);
    let lines = draftcraft_engine::snap::iso::grid_lines(Bounds2::new(lo, hi), d, Vec2::ZERO, 0.0, major_every);
    let spacing = |major: bool| if major { gap * major_n as f64 } else { gap };
    Some(lines.into_iter().map(|l| Ruled { a: l.a, b: l.b, major: l.major, spacing: spacing(l.major) }).collect())
}

/// The grid's lines on the XY plane of `frame`, as seen in view `v` drawn in `rect`. Bounded
/// (at most [`MAX_LINES`] in each family, [`PIECES`] pieces each in perspective), and empty for
/// an edge-on plane or a view or frame that is not finite.
pub(super) fn lines(pr: &Proj, rect: Rect, v: &View3d, frame: &UcsFrame, rule: &Rule) -> Vec<Shape> {
    let mut out = Vec::new();
    let n = frame.z();
    if !(rule.unit.is_finite() && rule.unit > 0.0 && n.is_finite() && v.height.is_finite() && v.height > 0.0 && pr.scale.is_finite()) {
        return out;
    }
    // Looked at edge-on (in a parallel view, everywhere at once): nothing to see.
    if pr.cam.is_none() && facing(pr, n, frame.origin) <= 0.0 {
        return out;
    }
    // The point looked at: where the line of sight through the middle meets the plane, or the
    // focal point dropped onto it when that line misses (looking at the horizon or above it).
    let anchor = hit(pr, frame, n, rect.center()).or_else(|| {
        let focal = pr.x * pr.center.x + pr.y * pr.center.y + pr.dir * v.focus;
        let p = frame.to_ucs3(focal).xy();
        p.is_finite().then_some(p)
    });
    let Some(anchor) = anchor else { return out };
    let reach = v.height * REACH;
    // What the screen shows of the plane, kept within reach of the anchor.
    let samples = [
        rect.left_top(),
        rect.right_top(),
        rect.left_bottom(),
        rect.right_bottom(),
        rect.center_top(),
        rect.center_bottom(),
        rect.left_center(),
        rect.right_center(),
    ];
    let (mut lo, mut hi) = (anchor, anchor);
    let mut missed = false;
    for s in samples {
        match hit(pr, frame, n, s) {
            Some(p) => {
                lo = lo.min(p);
                hi = hi.max(p);
            }
            None => missed = true,
        }
    }
    let r = Vec2::new(reach, reach);
    if missed {
        lo = lo.min(anchor - r);
        hi = hi.max(anchor + r);
    }
    lo = lo.max(anchor - r);
    hi = hi.min(anchor + r);
    if !(lo.is_finite() && hi.is_finite() && reach.is_finite()) {
        return out;
    }
    // Minor spacing: the unit, times five until lines near the anchor are a few points apart
    // (along the more foreshortened axis) and few enough to draw.
    let at = frame.to_wcs3(anchor.to3(0.0));
    let ppu = if pr.front(at) {
        let a = pr.screen(at);
        let step = v.height * 0.01;
        let along = |d: Vec3| f64::from((pr.screen(at + d * step) - a).length()) / step;
        along(frame.x).min(along(frame.y))
    } else {
        pr.scale
    };
    // Neighbouring lines are the unit apart, or cos 30° of it on the isometric grid.
    let apart = if rule.iso { COS30 } else { 1.0 };
    let count = |minor: f64| if rule.iso { (hi - lo).len() / (minor * apart) } else { (hi.x - lo.x).max(hi.y - lo.y) / minor };
    let mut minor = rule.unit;
    let mut guard = 0;
    while guard < 60 && (minor * apart * ppu < 8.0 || count(minor) > MAX_LINES) {
        minor *= 5.0;
        guard += 1;
    }
    if !(minor.is_finite() && minor > 0.0) {
        return out;
    }
    let major_n = i64::from(rule.major.max(1));
    // Still too many (an extreme unit or view): draw nothing rather than stall.
    let ruled = if rule.iso { iso_lines(lo, hi, minor, major_n) } else { rect_lines(lo, hi, minor, major_n) };
    let Some(ruled) = ruled else { return out };
    let pieces = if pr.cam.is_some() { PIECES } else { 1 };
    for l in ruled {
        let color = if l.major { rule.major_color } else { rule.minor_color };
        for k in 0..pieces {
            let pa = l.a.lerp(l.b, k as f64 / pieces as f64);
            let pb = l.a.lerp(l.b, (k + 1) as f64 / pieces as f64);
            let (wa, wb) = (frame.to_wcs3(pa.to3(0.0)), frame.to_wcs3(pb.to3(0.0)));
            let Some((ca, cb)) = pr.clipped(wa, wb) else { continue };
            let mid = (ca + cb) * 0.5;
            // Fade where the plane is seen edge-on and, in perspective, where lines crowd together.
            let crowd = ((l.spacing * px_per_unit(pr, mid) - 3.0) / 6.0).clamp(0.0, 1.0);
            let alpha = facing(pr, n, mid) * crowd;
            if !(alpha.is_finite() && alpha > 0.02) {
                continue;
            }
            let (sa, sb) = (pr.screen(ca), pr.screen(cb));
            if !(sa.is_finite() && sb.is_finite()) {
                continue;
            }
            out.push(Shape::line_segment([sa, sb], Stroke::new(1.0, color.gamma_multiply(alpha as f32))));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use draftcraft_engine::view3d::VisualStyle;
    use egui::pos2;

    fn rule() -> Rule {
        Rule { unit: 10.0, major: 5, iso: false, minor_color: Color32::GRAY, major_color: Color32::WHITE }
    }

    fn rect() -> Rect {
        Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(800.0, 600.0))
    }

    fn segments(shapes: &[Shape]) -> Vec<[Pos2; 2]> {
        shapes
            .iter()
            .filter_map(|s| match s {
                Shape::LineSegment { points, .. } => Some(*points),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_south_east_view_shows_a_bounded_grid_on_the_ucs_plane() {
        let v = View3d::new(Vec3::new(-1.0, 1.0, -1.0), Vec2::ZERO, 200.0, VisualStyle::Wireframe).unwrap();
        let pr = Proj::new(&v, rect());
        let shapes = lines(&pr, rect(), &v, &UcsFrame::WORLD, &rule());
        assert!(!shapes.is_empty());
        assert!(shapes.len() as f64 <= 2.0 * (MAX_LINES + 1.0));
        // Each end lies on world XY: the line of sight through it meets Z = 0 at a grid line.
        for [a, _] in segments(&shapes) {
            let p = hit(&pr, &UcsFrame::WORLD, Vec3::Z, a).unwrap();
            assert!(p.is_finite());
        }
        // The grid's origin lines go through the origin on screen.
        let o = pr.screen(Vec3::ZERO);
        assert!(segments(&shapes).iter().any(|[a, b]| {
            let (d, e) = (*b - *a, o - *a);
            (d.x * e.y - d.y * e.x).abs() / d.length().max(1e-6) < 0.5
        }));
    }

    #[test]
    fn a_ucs_grid_follows_the_ucs() {
        let v = View3d::new(Vec3::new(-1.0, 1.0, -1.0), Vec2::ZERO, 200.0, VisualStyle::Wireframe).unwrap();
        let pr = Proj::new(&v, rect());
        // A UCS standing up on world XZ, lifted 50 units.
        let frame = UcsFrame::new(Vec3::new(0.0, 0.0, 50.0), Vec3::X, Vec3::Z).unwrap();
        let shapes = lines(&pr, rect(), &v, &frame, &rule());
        assert!(!shapes.is_empty());
        for [a, b] in segments(&shapes) {
            for s in [a, b] {
                let (o, d) = pr.ray(s);
                // Back on the plane through the frame: Y = 0 where the sight line meets it.
                let k = (frame.origin - o).dot(frame.z()) / d.dot(frame.z());
                assert!((o + d * k).y.abs() < 1e-6);
            }
        }
    }

    #[test]
    fn edge_on_and_degenerate_views_draw_little_or_nothing_and_never_panic() {
        // Looking along the plane (a front view of world XY).
        let front = View3d::new(Vec3::new(0.0, 1.0, 0.0), Vec2::ZERO, 200.0, VisualStyle::Wireframe).unwrap();
        let pr = Proj::new(&front, rect());
        assert!(lines(&pr, rect(), &front, &UcsFrame::WORLD, &rule()).is_empty());
        // A perspective view from just above the plane, looking at the horizon.
        let low = View3d::new(Vec3::new(0.0, 1.0, -0.001), Vec2::ZERO, 200.0, VisualStyle::Wireframe).unwrap();
        let low = View3d { perspective: true, focus: 0.0, ..low };
        let pr = Proj::new(&low, rect());
        let shapes = lines(&pr, rect(), &low, &UcsFrame::WORLD, &rule());
        assert!(shapes.len() as f64 <= 2.0 * (MAX_LINES + 1.0) * PIECES as f64);
        for [a, b] in segments(&shapes) {
            assert!(a.is_finite() && b.is_finite());
        }
        // Huge coordinates, a tiny or huge view, a zero or NaN unit.
        let base = View3d::new(Vec3::new(-1.0, 1.0, -1.0), Vec2::ZERO, 200.0, VisualStyle::Wireframe).unwrap();
        for bad in [
            View3d { center: Vec2::new(1e300, -1e300), height: 1e-300, ..base },
            View3d { center: Vec2::new(1e300, -1e300), ..base },
            View3d { center: Vec2::new(f64::NAN, 0.0), ..base },
            View3d { height: f64::NAN, ..base },
            View3d { height: 0.0, ..base },
            View3d { dir: Vec3::new(f64::NAN, 0.0, 0.0), ..base },
            View3d { center: Vec2::new(1e300, -1e300), perspective: true, ..base },
            View3d { focus: f64::NAN, perspective: true, ..base },
        ] {
            let pr = Proj::new(&bad, rect());
            let shapes = lines(&pr, rect(), &bad, &UcsFrame::WORLD, &rule());
            assert!(shapes.len() as f64 <= 2.0 * (MAX_LINES + 1.0) * PIECES as f64);
            for [a, b] in segments(&shapes) {
                assert!(a.is_finite() && b.is_finite());
            }
        }
        let huge = View3d::new(Vec3::new(-1.0, 1.0, -1.0), Vec2::ZERO, 1e300, VisualStyle::Wireframe).unwrap();
        let pr = Proj::new(&huge, rect());
        assert!(lines(&pr, rect(), &huge, &UcsFrame::WORLD, &rule()).len() as f64 <= 2.0 * (MAX_LINES + 1.0));
        let v = View3d::new(Vec3::new(-1.0, 1.0, -1.0), Vec2::ZERO, 200.0, VisualStyle::Wireframe).unwrap();
        let pr = Proj::new(&v, rect());
        for unit in [0.0, -1.0, f64::NAN, f64::INFINITY, 1e-300] {
            let r = Rule { unit, ..rule() };
            assert!(lines(&pr, rect(), &v, &UcsFrame::WORLD, &r).len() as f64 <= 2.0 * (MAX_LINES + 1.0));
        }
    }

    #[test]
    fn a_perspective_view_draws_a_bounded_grid() {
        let v = View3d::new(Vec3::new(-1.0, 1.0, -0.4), Vec2::ZERO, 200.0, VisualStyle::Wireframe).unwrap();
        let v = View3d { perspective: true, focus: 0.0, ..v };
        let pr = Proj::new(&v, rect());
        let shapes = lines(&pr, rect(), &v, &UcsFrame::WORLD, &rule());
        assert!(!shapes.is_empty());
        assert!(shapes.len() as f64 <= 2.0 * (MAX_LINES + 1.0) * PIECES as f64);
    }

    #[test]
    fn the_grid_follows_gridmode() {
        let mut app = crate::CadApp::new(draftcraft_engine::Session::new(), crate::Services::default());
        app.session.execute("vpoint.seiso", &serde_json::json!({})).unwrap();
        let v = app.session.view3d().unwrap();
        let count = |app: &crate::CadApp| shapes(app, &Proj::new(&v, rect()), rect(), &v).len();
        app.session.settings.gridmode = true;
        assert!(count(&app) > 0);
        app.session.settings.gridmode = false;
        assert_eq!(count(&app), 0);
    }

    #[test]
    fn the_grid_starts_at_snapbase_and_turns_with_snapang() {
        let f = snap_frame(&UcsFrame::WORLD, Vec2::new(3.0, 4.0), 90f64.to_radians());
        assert!((f.origin - Vec3::new(3.0, 4.0, 0.0)).len() < 1e-9);
        assert!((f.x - Vec3::Y).len() < 1e-9);
        assert!((f.y + Vec3::X).len() < 1e-9);
        // Values that are not numbers leave the UCS as it is.
        let g = snap_frame(&UcsFrame::WORLD, Vec2::new(f64::NAN, 0.0), f64::NAN);
        assert_eq!(g, UcsFrame::WORLD);
        // The drawing's SNAPANG turns the 3D grid as it turns the plan view's.
        let mut app = crate::CadApp::new(draftcraft_engine::Session::new(), crate::Services::default());
        app.session.execute("setvar", &serde_json::json!({"name": "SNAPANG", "value": 30})).unwrap();
        app.session.settings.gridmode = true;
        let (frame, rule) = setup(&app).unwrap();
        assert!(!rule.iso);
        assert!((frame.x - Vec3::new(30f64.to_radians().cos(), 30f64.to_radians().sin(), 0.0)).len() < 1e-6);
    }

    #[test]
    fn the_isometric_grid_draws_three_families_in_3d() {
        let v = View3d::new(Vec3::new(-1.0, 1.0, -1.0), Vec2::ZERO, 200.0, VisualStyle::Wireframe).unwrap();
        let pr = Proj::new(&v, rect());
        let iso = Rule { iso: true, ..rule() };
        let shapes = lines(&pr, rect(), &v, &UcsFrame::WORLD, &iso);
        assert!(!shapes.is_empty());
        assert!(shapes.len() as f64 <= 3.0 * (MAX_LINES + 2.0));
        // Each segment, taken back to the plane, runs at 30°, 90° or 150°.
        for [a, b] in segments(&shapes) {
            let (p, q) = (hit(&pr, &UcsFrame::WORLD, Vec3::Z, a).unwrap(), hit(&pr, &UcsFrame::WORLD, Vec3::Z, b).unwrap());
            let d = q - p;
            let deg = d.y.atan2(d.x).to_degrees().rem_euclid(180.0);
            assert!([30.0, 90.0, 150.0].iter().any(|t: &f64| (deg - t).abs() < 0.5), "{deg}");
        }
        // ISODRAFT switches the 3D grid to it.
        let mut app = crate::CadApp::new(draftcraft_engine::Session::new(), crate::Services::default());
        app.session.settings.gridmode = true;
        app.session.settings.isodraft = true;
        assert!(setup(&app).unwrap().1.iso);
    }
}
