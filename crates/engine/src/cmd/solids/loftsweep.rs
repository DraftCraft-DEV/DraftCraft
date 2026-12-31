//! SWEEP and LOFT: solids from closed profiles carried along a path, and from cross sections.
//!
//! Profiles and cross sections are closed polylines and splines, circles, ellipses and regions, in any plane. A path is
//! a line, an arc, a circle, a polyline, a 3D polyline, a spline or a helix. As in AutoCAD with
//! DELOBJ at its default, the objects that made the solid are erased.

use draftcraft_doc::{Common, EntityKind, Handle};
use draftcraft_geom::{Mat4, PolyVertex, TAU, Vec2, Vec3, bulge_to_arc};
use draftcraft_solid::{self as solid, Carry, Curve3, Frame, Profile, Section, Seg};
use serde_json::{Value, json};

use super::super::machines::{SelOutcome, SelectPhase};
use super::super::{CommandSpec, bad, bool_or, targets};
use super::sweep::{MAX_VERTICES, ellipse_loop, loop_segs, region_profiles, spline_loop};
use super::{other, point3, solid_kind, translation};
use crate::{Accept, Input, Interactive, Prompt, Result, Session, Step};

pub fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("sweep", "Sweep", run_sweep)
            .menu(&["Draw", "Modeling", "Sweep"])
            .params("{handles, path (handle), alignment?: bool (default true: the profile square to the path), basePoint?: [x, y, z], keepProfiles?: bool} → {handles} (closed polylines and splines, circles, ellipses and regions swept along a line, arc, circle, polyline, 3D polyline, spline or helix)")
            .interactive(|_| Ok(Box::new(SweepM::new()))),
        CommandSpec::new("loft", "Loft", run_loft)
            .menu(&["Draw", "Modeling", "Loft"])
            .params("{handles (cross sections in lofting order), ruled?: bool (default false: smooth), point?: [x, y, z] (one section lofted to a point), keepProfiles?: bool} → {handle}")
            .interactive(|_| Ok(Box::new(LoftM::new()))),
    ]
}

// ---- planes and curves of drawing objects ----

/// Whether a normal is the plan's (its points and angles are kept in plan, whichever way Z runs).
fn level(n: Vec3) -> bool {
    n.x.abs() < 1e-12 && n.y.abs() < 1e-12
}

/// The plane axes of an object with extrusion `c.extrusion`: x, y and the normal (AutoCAD's
/// arbitrary axis rule; a plan object keeps world X and Y).
fn axes(c: &Common) -> (Vec3, Vec3, Vec3) {
    let n = c.extrusion.normalized();
    if !n.is_finite() || n == Vec3::ZERO || level(n) {
        return (Vec3::X, Vec3::Y, Vec3::Z);
    }
    let m = Mat4::ocs(n);
    (Vec3::new(m.m[0][0], m.m[1][0], m.m[2][0]), Vec3::new(m.m[0][1], m.m[1][1], m.m[2][1]), n)
}

/// A closed planar object as a profile on its plane: the regions it bounds, and the plane.
pub(super) fn planar(kind: &EntityKind, c: &Common) -> Option<Result<(Vec<Profile>, Frame)>> {
    let (x, y, n) = axes(c);
    match kind {
        EntityKind::Circle(ci) if ci.radius > 0.0 => {
            let outer = vec![Seg::Arc { center: Vec2::ZERO, radius: ci.radius, start: 0.0, sweep: TAU }];
            Some(Ok((vec![Profile { outer, holes: Vec::new() }], Frame { origin: ci.center, x, y })))
        }
        EntityKind::LwPolyline(pl) if pl.closed || pl.vertices.first().zip(pl.vertices.last()).is_some_and(|(a, b)| a.p.near(b.p, 1e-12)) => {
            let o = pl.vertices.first().map(|v| v.p).unwrap_or(Vec2::ZERO);
            let mut vs = pl.vertices.clone();
            if vs.len() > 2 && vs.first().zip(vs.last()).is_some_and(|(a, b)| a.p.near(b.p, 1e-12)) {
                vs.pop();
            }
            let origin = x * o.x + y * o.y + n * pl.elevation;
            Some(loop_segs(&vs, o).map(|outer| (vec![Profile { outer, holes: Vec::new() }], Frame { origin, x, y })))
        }
        EntityKind::Region(r) => {
            let o = r.bounds().min;
            let o = if o.is_finite() { o } else { Vec2::ZERO };
            Some(region_profiles(&r.loops, o).map(|ps| (ps, Frame { origin: o.to3(0.0), x: Vec3::X, y: Vec3::Y })))
        }
        // A spline lies in a plane parallel to XY.
        EntityKind::Spline(sp) => {
            let (outer, o) = spline_loop(sp)?;
            Some(outer.map(|outer| (vec![Profile { outer, holes: Vec::new() }], Frame { origin: o.to3(sp.elevation), x: Vec3::X, y: Vec3::Y })))
        }
        EntityKind::Ellipse(el) => {
            let x = el.major.normalized();
            let y = n.cross(x);
            let outer = ellipse_loop(el, Vec2::new(el.major.len(), 0.0))?;
            Some(outer.map(|outer| (vec![Profile { outer, holes: Vec::new() }], Frame { origin: el.center, x, y })))
        }
        _ => None,
    }
}

/// An arc in a plane (centre in the plane's coordinates) as a world arc: counter-clockwise for a
/// positive sweep, about the plane's normal.
fn arc3(f: &Frame, center: Vec2, radius: f64, start: f64, sweep: f64) -> Option<Curve3> {
    let n = f.normal();
    let (axis, yy, a0) = if sweep >= 0.0 { (n, f.y, start) } else { (-n, -f.y, -start) };
    let reference = (f.x * a0.cos() + yy * a0.sin()).normalized();
    reference.is_finite().then(|| Curve3::Arc { center: f.to_world(center), axis, reference, radius, start: 0.0, end: sweep.abs() })
}

/// Bulged vertices in a plane as world curves; `closed` adds the closing piece.
fn bulged(f: &Frame, vs: &[PolyVertex], closed: bool) -> Vec<Curve3> {
    let mut out = Vec::new();
    let n = vs.len();
    let pieces = if closed { n } else { n.saturating_sub(1) };
    for i in 0..pieces {
        let (Some(v), Some(w)) = (vs.get(i), vs.get((i + 1) % n.max(1))) else { break };
        if v.p.dist(w.p) <= 1e-12 {
            continue;
        }
        match bulge_to_arc(v.p, w.p, v.bulge) {
            Some((a, ccw)) => {
                let sweep = draftcraft_geom::ccw_sweep(a.start, a.end);
                let c = if ccw { arc3(f, a.center, a.radius, a.start, sweep) } else { arc3(f, a.center, a.radius, a.end, -sweep) };
                out.extend(c);
            }
            None => out.push(Curve3::Line { a: f.to_world(v.p), b: f.to_world(w.p) }),
        }
    }
    out
}

/// A spline as a NURBS curve, heights from `z` (one per control point) or its own.
fn nurbs(sp: &draftcraft_geom::Spline, z: Option<&[f64]>) -> Result<Curve3> {
    let k = sp.knots.len();
    let p = sp.degree;
    let clamped = k > 2 * p + 1
        && sp.knots.get(..=p).is_some_and(|h| h.iter().all(|v| Some(v) == sp.knots.first()))
        && sp.knots.get(k - p - 1..).is_some_and(|t| t.iter().all(|v| Some(v) == sp.knots.last()));
    if !clamped || sp.control.len() > solid::MAX_POLES {
        return Err(other("This spline can't be a path yet (a closed or periodic spline): use an open spline, a polyline or a helix."));
    }
    let points = sp
        .control
        .iter()
        .enumerate()
        .map(|(i, c)| (c.to3(z.and_then(|z| z.get(i)).copied().unwrap_or(sp.elevation)), sp.weights.get(i).copied().unwrap_or(1.0)))
        .collect();
    Ok(Curve3::Nurbs { degree: p, points, knots: sp.knots.clone() })
}

/// What object `kind` is as a sweep path, in world coordinates; `None` for one that isn't a path.
fn path_of(kind: &EntityKind, c: &Common) -> Option<Result<Vec<Curve3>>> {
    let (x, y, n) = axes(c);
    let f = |o: Vec3| Frame { origin: o, x, y };
    Some(Ok(match kind {
        EntityKind::Line(l) => vec![Curve3::Line { a: l.a, b: l.b }],
        EntityKind::Arc(a) if a.radius > 0.0 => {
            let sweep = draftcraft_geom::ccw_sweep(a.start, a.end);
            arc3(&f(a.center), Vec2::ZERO, a.radius, a.start, sweep).into_iter().collect()
        }
        EntityKind::Circle(ci) if ci.radius > 0.0 => arc3(&f(ci.center), Vec2::ZERO, ci.radius, 0.0, TAU).into_iter().collect(),
        EntityKind::LwPolyline(pl) => {
            if pl.vertices.len() > MAX_VERTICES {
                return Some(Err(other("The path has too many vertices.")));
            }
            bulged(&f(n * pl.elevation), &pl.vertices, pl.closed)
        }
        EntityKind::Polyline3d(pl) => {
            if pl.points.len() > MAX_VERTICES {
                return Some(Err(other("The path has too many vertices.")));
            }
            let mut v: Vec<Curve3> = pl
                .points
                .windows(2)
                .filter_map(|w| match w {
                    [a, b] if (*b - *a).len() > 1e-12 => Some(Curve3::Line { a: *a, b: *b }),
                    _ => None,
                })
                .collect();
            if pl.closed
                && let (Some(a), Some(b)) = (pl.points.last(), pl.points.first())
                && (*b - *a).len() > 1e-12
            {
                v.push(Curve3::Line { a: *a, b: *b });
            }
            v
        }
        EntityKind::Spline(sp) => match nurbs(sp, None) {
            Ok(c) => vec![c],
            Err(e) => return Some(Err(e)),
        },
        EntityKind::Helix(h) => {
            let (sp, z) = h.clone().sanitized().spline3();
            match nurbs(&sp, Some(&z)) {
                Ok(c) => vec![c],
                Err(e) => return Some(Err(e)),
            }
        }
        _ => return None,
    }))
}

/// The solid made from `body`, placed back at `origin` (it was built around the origin), with
/// the properties of the object `like` and no plane of its own.
pub(super) fn add_solid(s: &mut Session, like: Handle, body: &solid::Body, origin: Vec3) -> Result<Handle> {
    let kind = solid_kind(body, translation(origin))?;
    let h = super::add_like(s, like, kind)?;
    s.doc_mut()?.modify_entity(h, |e: &mut draftcraft_doc::Entity| {
        e.common.extrusion = Vec3::Z;
        e.common.thickness = 0.0;
    })?;
    Ok(h)
}

// ---- SWEEP ----

#[derive(Clone, Copy, Debug)]
struct SweepHow {
    /// The profile turned square to the path where it starts (AutoCAD's Alignment Yes).
    align: bool,
    /// The point of the profile that goes onto the path; `None`: its centre.
    base: Option<Vec3>,
}

fn sweep_all(s: &mut Session, profiles: &[Handle], path: Handle, how: SweepHow, keep: bool) -> Result<Value> {
    let (curves, work) = {
        let d = s.doc()?;
        let pe = d.entity(path).ok_or_else(|| other("The path is not in the drawing."))?;
        let curves = path_of(&pe.kind, &pe.common)
            .ok_or_else(|| other("Select a line, arc, circle, polyline, 3D polyline, spline or helix as the path."))??;
        let mut work = Vec::new();
        for h in profiles {
            if *h == path {
                continue;
            }
            let Some(e) = d.entity(*h) else { continue };
            if let Some(src) = planar(&e.kind, &e.common) {
                work.push((*h, src?));
            }
        }
        (curves, work)
    };
    if curves.is_empty() {
        return Err(other("The path has no length."));
    }
    if work.is_empty() {
        return Err(other("Select closed polylines or splines, circles, ellipses or regions to sweep."));
    }
    let mut made = Vec::new();
    for (h, (profiles, frame)) in work {
        for prof in &profiles {
            // The base point in the profile's plane: given, or the profile's centre.
            let base = match how.base {
                Some(b) => frame.to_local(b),
                None => solid::profile_center(prof),
            };
            let base3 = frame.to_world(base);
            // From the end of the path nearer the profile.
            let (start, end) = (curves.first().map(|c| c.start()), curves.last().map(|c| c.end()));
            let reverse = match (start, end) {
                (Some(a), Some(b)) => (b - base3).len() < (a - base3).len() - 1e-9,
                _ => false,
            };
            let path: Vec<Curve3> = if reverse { curves.iter().rev().map(Curve3::reversed).collect() } else { curves.clone() };
            let first = path.first().ok_or_else(|| other("The path has no length."))?;
            let at = first.start();
            let tangent = first.start_tangent().ok_or_else(|| other("The path has no direction where it starts."))?;
            // Built around the origin, then placed back.
            let moved: Vec<Curve3> = path.iter().map(|c| c.moved(-at)).collect();
            let shifted = Frame { origin: Vec3::ZERO, ..frame };
            let laid = if how.align { solid::frame_square_to(Vec3::ZERO, tangent, &frame).map_err(super::kernel)? } else { shifted };
            // The profile relative to its base point, so the base point lands on the path.
            let rel = Profile {
                outer: prof.outer.iter().map(|s| shift(*s, base)).collect(),
                holes: prof.holes.iter().map(|l| l.iter().map(|s| shift(*s, base)).collect()).collect(),
            };
            let body = solid::sweep(&laid, &rel, &moved, Carry::Follow).map_err(super::kernel)?;
            made.push(add_solid(s, h, &body, at)?);
        }
        if !keep {
            s.doc_mut()?.remove_entity(h);
        }
    }
    if !keep {
        s.doc_mut()?.remove_entity(path);
    }
    Ok(json!({ "handles": made.iter().map(|h| h.hex()).collect::<Vec<_>>() }))
}

/// A profile segment moved by `-by`.
fn shift(s: Seg, by: Vec2) -> Seg {
    s.moved(-by)
}

fn handle_of(v: Option<&Value>) -> Option<Handle> {
    let v = v?;
    v.as_str().and_then(Handle::parse_hex).or_else(|| v.as_u64().map(Handle))
}

fn run_sweep(s: &mut Session, p: &Value) -> Result<Value> {
    let hs = targets(s, p)?;
    let path = handle_of(p.get("path")).ok_or_else(|| bad("sweep", "`path` (the handle of the path) is required"))?;
    let base = match p.get("basePoint") {
        None | Some(Value::Null) => None,
        Some(v) => Some(point3(v).ok_or_else(|| bad("sweep", "`basePoint` must be [x, y] or [x, y, z]"))?),
    };
    let how = SweepHow { align: bool_or(p, "alignment", true), base };
    let keep = bool_or(p, "keepProfiles", false);
    s.all_or_nothing(|s| sweep_all(s, &hs, path, how, keep))
}

/// SWEEP at the command line.
struct SweepM {
    sel: SelectPhase,
    picked: Option<Vec<Handle>>,
    how: SweepHow,
    /// The option being answered.
    asking: Option<&'static str>,
}

impl SweepM {
    fn new() -> Self {
        SweepM { sel: SelectPhase::default(), picked: None, how: SweepHow { align: true, base: None }, asking: None }
    }
}

impl Interactive for SweepM {
    fn name(&self) -> &'static str {
        "SWEEP"
    }
    fn begin(&mut self, s: &mut Session) -> Result<Step> {
        self.sel = SelectPhase::begin(s);
        if self.sel.done {
            self.picked = Some(self.sel.picked.clone());
        }
        Ok(Step::Continue)
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        if self.picked.is_none() {
            let mut p = self.sel.prompt();
            p.message = "Select objects to sweep".into();
            return p;
        }
        match self.asking {
            Some("Alignment") => Prompt::new("Align sweep object perpendicular to path before sweep", Accept::TEXT)
                .kw(&["Yes", "No"])
                .default(if self.how.align { "Yes" } else { "No" }),
            Some("Base point") => Prompt::new("Specify base point", Accept::POINT),
            Some(_) => Prompt::new("Enter value", Accept::NUMBER),
            None => {
                let mut p = Prompt::new("Select sweep path or", Accept::SELECT).kw(&["Alignment", "Base point", "Scale", "Twist"]);
                p.accept.point = false;
                p
            }
        }
    }
    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        if self.picked.is_none() {
            return match self.sel.feed(s, &i)? {
                SelOutcome::More => Ok(Step::Continue),
                SelOutcome::Empty => Ok(Step::Done),
                SelOutcome::Done(hs) => {
                    self.picked = Some(hs);
                    s.set_selection(Vec::new());
                    Ok(Step::Continue)
                }
            };
        }
        if let Some(opt) = self.asking.take() {
            match (opt, i) {
                ("Alignment", Input::Keyword(k)) => self.how.align = k == "Yes",
                ("Alignment", Input::Text(t)) => self.how.align = !t.trim().to_ascii_lowercase().starts_with('n'),
                ("Base point", Input::Point(p)) => self.how.base = Some(p.to3(s.point_z.unwrap_or(0.0))),
                (_, Input::Cancel) => return Ok(Step::Cancel),
                _ => {}
            }
            return Ok(Step::Continue);
        }
        match i {
            Input::Keyword(k) if k == "Scale" || k == "Twist" => {
                s.echo(format!("SWEEP's {k} option is not available yet; the profile is swept at its own size, without twist."));
                Ok(Step::Continue)
            }
            Input::Keyword(k) => {
                self.asking = match k.as_str() {
                    "Alignment" => Some("Alignment"),
                    "Base point" => Some("Base point"),
                    _ => None,
                };
                Ok(Step::Continue)
            }
            Input::Pick(hs) => {
                let Some(path) = hs.first().copied() else { return Ok(Step::Continue) };
                let profiles = self.picked.clone().unwrap_or_default();
                let how = self.how;
                s.all_or_nothing(|s| sweep_all(s, &profiles, path, how, false))?;
                s.set_selection(Vec::new());
                Ok(Step::Done)
            }
            Input::Enter | Input::Cancel => Ok(Step::Cancel),
            _ => Ok(Step::Continue),
        }
    }
}

// ---- LOFT ----

/// The loft through the cross sections `hs`, in order (or from one section to `point`).
fn loft_all(s: &mut Session, hs: &[Handle], ruled: bool, point: Option<Vec3>, keep: bool) -> Result<Value> {
    let mut sections: Vec<Section> = Vec::new();
    let mut used = Vec::new();
    {
        let d = s.doc()?;
        for h in hs {
            let Some(e) = d.entity(*h) else { continue };
            let Some(src) = planar(&e.kind, &e.common) else { continue };
            let (profiles, frame) = src?;
            let [prof] = profiles.as_slice() else {
                return Err(other("A cross section must be one closed boundary (this region has several)."));
            };
            if !prof.holes.is_empty() {
                return Err(other("A cross section with holes can't be lofted."));
            }
            sections.push(solid::profile_section(&frame, prof).map_err(super::kernel)?);
            used.push(*h);
        }
    }
    let like = *used.first().ok_or_else(|| other("Select closed polylines or splines, circles, ellipses or regions as cross sections."))?;
    // Built around the first section's first point, then placed back.
    let origin = sections.first().and_then(|s| s.first()).map(Curve3::start).unwrap_or(Vec3::ZERO);
    let local: Vec<Section> = sections.iter().map(|s| s.iter().map(|c| c.moved(-origin)).collect()).collect();
    let body = match point {
        Some(apex) => {
            let [one] = local.as_slice() else {
                return Err(other("Loft to a point takes one cross section."));
            };
            solid::loft_to_point(one, apex - origin)
        }
        None if local.len() < 2 => return Err(other("Select at least two cross sections.")),
        None => solid::loft(&local, ruled),
    }
    .map_err(super::kernel)?;
    let h = add_solid(s, like, &body, origin)?;
    if !keep {
        for u in used {
            s.doc_mut()?.remove_entity(u);
        }
    }
    Ok(json!({ "handle": h.hex() }))
}

fn run_loft(s: &mut Session, p: &Value) -> Result<Value> {
    let hs = targets(s, p)?;
    let point = match p.get("point") {
        None | Some(Value::Null) => None,
        Some(v) => Some(point3(v).ok_or_else(|| bad("loft", "`point` must be [x, y] or [x, y, z]"))?),
    };
    let ruled = bool_or(p, "ruled", false);
    let keep = bool_or(p, "keepProfiles", false);
    s.all_or_nothing(|s| loft_all(s, &hs, ruled, point, keep))
}

/// LOFT at the command line.
struct LoftM {
    sel: SelectPhase,
    picked: Option<Vec<Handle>>,
    ruled: bool,
    point: Option<Vec3>,
    asking_point: bool,
    asking_mode: bool,
}

impl LoftM {
    fn new() -> Self {
        LoftM { sel: SelectPhase::default(), picked: None, ruled: false, point: None, asking_point: false, asking_mode: false }
    }
    fn finish(&self, s: &mut Session) -> Result<Step> {
        let hs = self.picked.clone().unwrap_or_default();
        let (ruled, point) = (self.ruled, self.point);
        s.all_or_nothing(|s| loft_all(s, &hs, ruled, point, false))?;
        s.set_selection(Vec::new());
        Ok(Step::Done)
    }
}

impl Interactive for LoftM {
    fn name(&self) -> &'static str {
        "LOFT"
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        if self.asking_point {
            return Prompt::new("Specify the point", Accept::POINT);
        }
        if self.picked.is_none() {
            let mut p = self.sel.prompt();
            p.message = "Select cross sections in lofting order or".into();
            return p.kw(&["POint"]);
        }
        if self.asking_mode {
            return Prompt::new("Surface fit between cross sections", Accept::TEXT).kw(&["Ruled", "Smooth fit"]).default(if self.ruled {
                "Ruled"
            } else {
                "Smooth fit"
            });
        }
        Prompt::new("Enter an option", Accept::TEXT).kw(&["Guides", "Path", "Cross sections only", "Settings"]).default("Cross sections only")
    }
    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        if self.asking_point {
            self.asking_point = false;
            return match i {
                Input::Point(p) => {
                    self.point = Some(p.to3(s.point_z.unwrap_or(0.0)));
                    // A point at the end: the sections picked so far are all there is.
                    if !self.sel.picked.is_empty() {
                        self.picked = Some(self.sel.picked.clone());
                        return self.finish(s);
                    }
                    Ok(Step::Continue)
                }
                Input::Cancel => Ok(Step::Cancel),
                _ => Ok(Step::Continue),
            };
        }
        if self.picked.is_none() {
            if let Input::Keyword(k) = &i
                && k == "POint"
            {
                self.asking_point = true;
                return Ok(Step::Continue);
            }
            return match self.sel.feed(s, &i)? {
                SelOutcome::More => Ok(Step::Continue),
                SelOutcome::Empty => Ok(Step::Done),
                SelOutcome::Done(hs) => {
                    self.picked = Some(hs);
                    // From a point: nothing more to ask.
                    if self.point.is_some() {
                        return self.finish(s);
                    }
                    Ok(Step::Continue)
                }
            };
        }
        if self.asking_mode {
            self.asking_mode = false;
            match i {
                Input::Keyword(k) => self.ruled = k == "Ruled",
                Input::Cancel => return Ok(Step::Cancel),
                _ => {}
            }
            return Ok(Step::Continue);
        }
        match i {
            Input::Keyword(k) if k == "Settings" => {
                self.asking_mode = true;
                Ok(Step::Continue)
            }
            Input::Keyword(k) if k == "Guides" || k == "Path" => {
                s.echo(format!("LOFT's {k} option is not available yet: the loft runs through the cross sections only."));
                Ok(Step::Continue)
            }
            Input::Keyword(_) | Input::Enter => self.finish(s),
            Input::Cancel => Ok(Step::Cancel),
            _ => Ok(Step::Continue),
        }
    }
}
