//! Solids from 2D profiles: EXTRUDE and REVOLVE. Closed polylines, circles and regions in the
//! XY plane (at their elevation) are the profiles; the profiles are erased, as AutoCAD does with
//! DELOBJ at its default. EXTRUDE goes up a height (with a taper), along a direction or along a
//! path; REVOLVE turns about two points, the X or Y axis or a line, from a start angle.
//! Open profiles make surfaces in AutoCAD, and DraftCraft has no surfaces yet: they are refused,
//! and so is the surface mode.

use draftcraft_doc::{EntityKind, Handle, HatchLoop};
use draftcraft_geom::{PolyVertex, Polyline, TAU, Vec2, Vec3, bulge_to_arc, point_in_polygon};
use draftcraft_solid::{self as solid, Frame, Profile, Seg};
use serde_json::{Value, json};

use super::super::curves::pick_at;
use super::super::machines::{SelOutcome, SelectPhase, number};
use super::super::{CommandSpec, bad, bool_or, f64_or, point_param, targets};
use super::loftsweep::{SweepHow, handle_of, sweep_all};
use super::{add_like, other, point3, solid_kind, translation};
use crate::{Accept, Input, Interactive, Prompt, Result, Session, Step};

pub fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("extrude", "Extrude", run_extrude)
            .menu(&["Draw", "Modeling", "Extrude"])
            .alias(&["ext"])
            .params("{handles?, height (unless direction or path), taper? (degrees, leaning in), direction?: [[x, y, z], [x, y, z]] (two points: an oblique extrusion), path? (handle of a line, arc, circle, polyline, 3D polyline, spline or helix), mode?: \"solid\" (\"surface\" is not available yet), keepProfiles?: bool} → {handles} (closed polylines, circles and regions)")
            .interactive(|_| Ok(Box::new(SweepM::new(Mode::Extrude)))),
        CommandSpec::new("revolve", "Revolve", run_revolve)
            .menu(&["Draw", "Modeling", "Revolve"])
            .alias(&["rev"])
            .params("{handles?, axisStart: [x, y], axisEnd: [x, y] | axis: \"x\" | \"y\" | axisObject (handle of a line or polyline), axisPoint?: [x, y] (picks the polyline segment), angle? (degrees, default 360), startAngle? (degrees, default 0), reverse?: bool, mode?: \"solid\", keepProfiles?: bool} → {handles}")
            .interactive(|_| Ok(Box::new(SweepM::new(Mode::Revolve)))),
    ]
}

/// Most profile vertices read from one object.
pub(super) const MAX_VERTICES: usize = 100_000;

/// A closed boundary of bulged vertices as segments, relative to `o`.
pub(super) fn loop_segs(vs: &[PolyVertex], o: Vec2) -> Result<Vec<Seg>> {
    if vs.len() < 2 || vs.len() > MAX_VERTICES {
        return Err(other("A profile needs 2 to 100000 vertices."));
    }
    let mut out = Vec::with_capacity(vs.len());
    for (i, v) in vs.iter().enumerate() {
        let next = vs.get((i + 1) % vs.len()).ok_or_else(|| other("profile vertex"))?;
        let (a, b) = (v.p - o, next.p - o);
        if a.dist(b) <= 1e-12 {
            continue;
        }
        match bulge_to_arc(a, b, v.bulge) {
            Some((arc, ccw)) => {
                let sweep = draftcraft_geom::ccw_sweep(arc.start, arc.end);
                out.push(if ccw {
                    Seg::Arc { center: arc.center, radius: arc.radius, start: arc.start, sweep }
                } else {
                    Seg::Arc { center: arc.center, radius: arc.radius, start: arc.end, sweep: -sweep }
                });
            }
            None => out.push(Seg::Line { a, b }),
        }
    }
    if out.len() < 2 && !matches!(out.first(), Some(Seg::Arc { .. })) {
        return Err(other("A profile needs an area."));
    }
    Ok(out)
}

/// A profile object: its regions (relative to `origin`), and its plane's height.
struct Source {
    profiles: Vec<Profile>,
    origin: Vec3,
}

/// The regions of a region entity: each outer loop with the holes inside it. A hole goes to the
/// smallest outer loop around it (an island inside a hole has its own holes), and containment is
/// tested on the loops with their arcs, so a round outer loop keeps its holes.
pub(super) fn region_profiles(loops: &[HatchLoop], o: Vec2) -> Result<Vec<Profile>> {
    let poly = |l: &HatchLoop| Polyline { vertices: l.vertices.clone(), closed: true };
    let size = loops.iter().fold(draftcraft_geom::Bounds2::EMPTY, |b, l| b.union(&poly(l).bounds()));
    let tol = if size.is_empty() { 1e-6 } else { ((size.width() + size.height()) * 1e-5).max(1e-12) };
    // (loop, its points, its area) for each outer loop.
    let outers: Vec<(&HatchLoop, Vec<Vec2>, f64)> =
        loops.iter().filter(|l| l.outer).map(|l| (l, poly(l).tessellate(tol), poly(l).area().abs())).collect();
    let mut out: Vec<Profile> =
        outers.iter().map(|(l, ..)| Ok(Profile { outer: loop_segs(&l.vertices, o)?, holes: Vec::new() })).collect::<Result<_>>()?;
    let mut budget = draftcraft_doc::MAX_RENEST_EDGE_VISITS;
    for h in loops.iter().filter(|l| !l.outer) {
        let Some(at) = h.vertices.first().map(|v| v.p) else { continue };
        let mut best: Option<(usize, f64)> = None;
        for (i, (_, pts, area)) in outers.iter().enumerate() {
            budget = budget.checked_sub(pts.len()).ok_or_else(|| other("The region has too many loops to extrude."))?;
            if point_in_polygon(pts, at) && best.is_none_or(|(_, a)| *area < a) {
                best = Some((i, *area));
            }
        }
        if let Some(p) = best.and_then(|(i, _)| out.get_mut(i)) {
            p.holes.push(loop_segs(&h.vertices, o)?);
        }
    }
    Ok(out)
}

/// What object `kind` extrudes or revolves as; `None` for one that isn't a closed profile.
fn source(kind: &EntityKind, normal: Vec3) -> Option<Result<Source>> {
    // Profiles drawn in another plane than XY (an extrusion direction other than Z) are left out.
    if (normal - Vec3::Z).len() > 1e-9 {
        return None;
    }
    match kind {
        EntityKind::Circle(c) if c.radius > 0.0 => {
            let o = c.center;
            let outer = vec![Seg::Arc { center: Vec2::ZERO, radius: c.radius, start: 0.0, sweep: TAU }];
            Some(Ok(Source { profiles: vec![Profile { outer, holes: Vec::new() }], origin: o }))
        }
        EntityKind::LwPolyline(pl) if pl.closed || pl.vertices.first().zip(pl.vertices.last()).is_some_and(|(a, b)| a.p.near(b.p, 1e-12)) => {
            let o = pl.vertices.first().map(|v| v.p).unwrap_or(Vec2::ZERO);
            let mut vs = pl.vertices.clone();
            if vs.len() > 2 && vs.first().zip(vs.last()).is_some_and(|(a, b)| a.p.near(b.p, 1e-12)) {
                vs.pop();
            }
            Some(loop_segs(&vs, o).map(|outer| Source { profiles: vec![Profile { outer, holes: Vec::new() }], origin: o.to3(pl.elevation) }))
        }
        EntityKind::Region(r) => {
            let o = r.bounds().min;
            let o = if o.is_finite() { o } else { Vec2::ZERO };
            Some(region_profiles(&r.loops, o).map(|profiles| Source { profiles, origin: o.to3(0.0) }))
        }
        _ => None,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Extrude,
    Revolve,
}

impl Mode {
    fn verb(self) -> &'static str {
        match self {
            Mode::Extrude => "extrude",
            Mode::Revolve => "revolve",
        }
    }
}

/// Why the surface mode is refused.
const NO_SURFACES: &str = "surface mode is not available yet: DraftCraft can't make surfaces, only solids from closed profiles";

/// Why an open profile is refused.
fn open_refused(m: Mode) -> String {
    format!(
        "Open objects (lines, arcs, open polylines, splines) {} into surfaces, which DraftCraft can't make yet. Close the profile, or make a region, to get a solid.",
        m.verb()
    )
}

/// An open curve: a profile AutoCAD makes a surface from.
fn is_open_curve(kind: &EntityKind) -> bool {
    match kind {
        EntityKind::Line(_) | EntityKind::Arc(_) | EntityKind::Spline(_) | EntityKind::Polyline3d(_) | EntityKind::Helix(_) => true,
        EntityKind::LwPolyline(pl) => !(pl.closed || pl.vertices.first().zip(pl.vertices.last()).is_some_and(|(a, b)| a.p.near(b.p, 1e-12))),
        _ => false,
    }
}

/// The open curves among `hs`: refused when nothing else is there, else left out with a word.
fn note_open(s: &mut Session, hs: &[Handle], m: Mode, any_profile: bool) -> Result<()> {
    let open = {
        let d = s.doc()?;
        hs.iter().filter(|h| d.entity(**h).is_some_and(|e| is_open_curve(&e.kind))).count()
    };
    match (open, any_profile) {
        (0, _) => Ok(()),
        (_, false) => Err(other(open_refused(m))),
        (n, true) => {
            s.echo(format!("{n} open object(s) left out: they would {} into surfaces, which DraftCraft can't make yet.", m.verb()));
            Ok(())
        }
    }
}

/// The `mode` parameter: solid (the default); surface is refused.
fn solid_mode(cmd: &str, p: &Value) -> Result<()> {
    match p.get("mode") {
        None | Some(Value::Null) => Ok(()),
        Some(v) => match v.as_str().map(str::to_ascii_lowercase).as_deref() {
            Some("solid") => Ok(()),
            Some("surface") => Err(bad(cmd, NO_SURFACES)),
            _ => Err(bad(cmd, "`mode` is \"solid\" (or \"surface\", not available yet)")),
        },
    }
}

/// What to make from each profile.
#[derive(Clone, Copy)]
enum Make {
    Extrude { height: f64, taper: f64 },
    /// An oblique extrusion along a vector.
    Along { dir: Vec3 },
    Revolve { a: Vec2, b: Vec2, start: f64, angle: f64 },
}

impl Make {
    fn mode(self) -> Mode {
        match self {
            Make::Revolve { .. } => Mode::Revolve,
            _ => Mode::Extrude,
        }
    }
}

/// Make solids from the profiles among `hs`, all or none; erase the profiles unless `keep`.
fn make(s: &mut Session, hs: &[Handle], how: Make, keep: bool) -> Result<Value> {
    s.all_or_nothing(|s| make_all(s, hs, how, keep))
}

fn make_all(s: &mut Session, hs: &[Handle], how: Make, keep: bool) -> Result<Value> {
    let mut work = Vec::new();
    {
        let d = s.doc()?;
        for h in hs {
            let Some(e) = d.entity(*h) else { continue };
            if let Some(src) = source(&e.kind, e.common.extrusion) {
                work.push((*h, src?));
            }
        }
    }
    note_open(s, hs, how.mode(), !work.is_empty())?;
    if work.is_empty() {
        return Err(other("Select closed polylines, circles or regions."));
    }
    let mut made = Vec::new();
    for (h, src) in work {
        let frame = Frame::xy(0.0);
        for prof in &src.profiles {
            let bodies = match how {
                Make::Extrude { height, taper } => solid::extrude(&frame, prof, height, taper),
                Make::Along { dir } => solid::extrude_along(&frame, prof, dir).map(|b| vec![b]),
                Make::Revolve { a, b, start, angle } => {
                    let (a, b) = (a - src.origin.xy(), b - src.origin.xy());
                    solid::revolve_from(&frame, prof, a, b - a, start, angle)
                }
            }
            .map_err(super::kernel)?;
            for body in bodies {
                let kind = solid_kind(&body, translation(src.origin))?;
                made.push(add_like(s, h, kind)?);
            }
        }
        if !keep {
            s.doc_mut()?.remove_entity(h);
        }
    }
    Ok(json!({ "handles": made.iter().map(|h| h.hex()).collect::<Vec<_>>() }))
}

/// EXTRUDE Path: each profile carried along `path`, staying where it is (the path comes to the
/// profile's centre, from its nearer end), keeping its attitude to the path. Taper is refused:
/// the solid modeler can't taper along a path yet.
fn along_path(s: &mut Session, hs: &[Handle], path: Handle, taper: f64, keep: bool) -> Result<Value> {
    if taper != 0.0 {
        return Err(other("A taper along a path is not available yet: extrude along the path without a taper, or give a height."));
    }
    let profiles: Vec<Handle> = hs.iter().copied().filter(|h| *h != path).collect();
    let any = {
        let d = s.doc()?;
        profiles.iter().any(|h| d.entity(*h).is_some_and(|e| super::loftsweep::planar(&e.kind, &e.common).is_some()))
    };
    s.all_or_nothing(|s| {
        note_open(s, &profiles, Mode::Extrude, any)?;
        sweep_all(s, &profiles, path, SweepHow { align: false, base: None, stay: true }, keep)
    })
}

/// A two-point direction parameter: `[[x, y, z], [x, y, z]]` (or 2D points, at Z 0).
fn direction_param(p: &Value) -> Result<Option<Vec3>> {
    match p.get("direction") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Array(a)) if a.len() == 2 => {
            let pt = |i: usize| a.get(i).and_then(point3);
            match (pt(0), pt(1)) {
                (Some(a), Some(b)) if (b - a).is_finite() => Ok(Some(b - a)),
                _ => Err(bad("extrude", "`direction` must be two points, [[x, y, z], [x, y, z]]")),
            }
        }
        Some(_) => Err(bad("extrude", "`direction` must be two points, [[x, y, z], [x, y, z]]")),
    }
}

fn run_extrude(s: &mut Session, p: &Value) -> Result<Value> {
    solid_mode("extrude", p)?;
    let hs = targets(s, p)?;
    let keep = bool_or(p, "keepProfiles", false);
    let taper = f64_or(p, "taper", 0.0);
    if taper.abs() >= 90.0 {
        return Err(bad("extrude", "`taper` must be between -90 and 90 degrees"));
    }
    let taper = taper.to_radians();
    let dir = direction_param(p)?;
    let path = match p.get("path") {
        None | Some(Value::Null) => None,
        v => Some(handle_of(v).ok_or_else(|| bad("extrude", "`path` must be the handle of the path"))?),
    };
    match (dir, path) {
        (Some(_), Some(_)) => Err(bad("extrude", "give `direction` or `path`, not both")),
        (Some(dir), None) => make(s, &hs, Make::Along { dir }, keep),
        (None, Some(path)) => along_path(s, &hs, path, taper, keep),
        (None, None) => {
            let height = p
                .get("height")
                .and_then(Value::as_f64)
                .filter(|v| v.is_finite())
                .ok_or_else(|| bad("extrude", "`height` (number) is required, or `direction` or `path`"))?;
            make(s, &hs, Make::Extrude { height, taper }, keep)
        }
    }
}

/// Why the Z axis is refused: the profiles lie in the XY plane.
const Z_AXIS: &str = "The Z axis is square to the profiles' plane (XY): a profile turned about it sweeps no volume. Use X, Y, an object or two points in the plane.";

/// The nearest point of segment `a`–`b` to `p`, and the distance.
fn seg_dist(a: Vec2, b: Vec2, p: Vec2) -> f64 {
    let d = b - a;
    let l2 = d.dot(d);
    let t = if l2 > 0.0 { ((p - a).dot(d) / l2).clamp(0.0, 1.0) } else { 0.0 };
    (a + d * t).dist(p)
}

/// The axis an object gives: a line, or a straight segment of a polyline (the one nearest `near`,
/// else the first).
fn axis_of_object(s: &Session, h: Handle, near: Option<Vec2>) -> Result<(Vec2, Vec2)> {
    let d = s.doc()?;
    let e = d.entity(h).ok_or_else(|| other("The axis object is not in the drawing."))?;
    let (a, b) = match &e.kind {
        EntityKind::Line(l) => (l.a.xy(), l.b.xy()),
        EntityKind::LwPolyline(pl) => {
            if pl.vertices.len() > MAX_VERTICES {
                return Err(other("The polyline has too many vertices."));
            }
            let n = pl.vertices.len();
            let pieces = if pl.closed { n } else { n.saturating_sub(1) };
            let mut best: Option<(usize, f64)> = None;
            for i in 0..pieces {
                let (Some(v), Some(w)) = (pl.vertices.get(i), pl.vertices.get((i + 1) % n.max(1))) else { break };
                if v.p.dist(w.p) <= 1e-12 {
                    continue;
                }
                let dist = near.map_or(i as f64, |p| seg_dist(v.p, w.p, p));
                if best.is_none_or(|(_, b)| dist < b) {
                    best = Some((i, dist));
                }
            }
            let i = best.map(|(i, _)| i).ok_or_else(|| other("The polyline has no segment to be an axis."))?;
            let (Some(v), Some(w)) = (pl.vertices.get(i), pl.vertices.get((i + 1) % n.max(1))) else {
                return Err(other("The polyline has no segment to be an axis."));
            };
            if v.bulge.abs() > 1e-12 {
                return Err(other("That polyline segment is an arc: pick a straight segment or a line as the axis."));
            }
            (v.p, w.p)
        }
        _ => return Err(other("Select a line or a straight polyline segment as the axis.")),
    };
    if !(a.is_finite() && b.is_finite()) || a.dist(b) <= 1e-12 {
        return Err(other("The axis object has no length in the XY plane."));
    }
    Ok((a, b))
}

fn run_revolve(s: &mut Session, p: &Value) -> Result<Value> {
    solid_mode("revolve", p)?;
    let mut hs = targets(s, p)?;
    let (a, b) = if let Some(ax) = p.get("axis").filter(|v| !v.is_null()) {
        match ax.as_str().map(str::to_ascii_lowercase).as_deref() {
            Some("x") => (Vec2::ZERO, Vec2::X),
            Some("y") => (Vec2::ZERO, Vec2::Y),
            Some("z") => return Err(bad("revolve", Z_AXIS)),
            _ => return Err(bad("revolve", "`axis` is \"x\" or \"y\"")),
        }
    } else if let Some(v) = p.get("axisObject").filter(|v| !v.is_null()) {
        let h = handle_of(Some(v)).ok_or_else(|| bad("revolve", "`axisObject` must be the handle of a line or polyline"))?;
        // The axis object is not a profile, and stays.
        hs.retain(|x| *x != h);
        axis_of_object(s, h, point_param(p, "axisPoint"))?
    } else {
        let a = point_param(p, "axisStart").ok_or_else(|| bad("revolve", "`axisStart` ([x, y]) is required, or `axis` or `axisObject`"))?;
        let b = point_param(p, "axisEnd").ok_or_else(|| bad("revolve", "`axisEnd` ([x, y]) is required"))?;
        if a.dist(b) <= 1e-12 {
            return Err(bad("revolve", "the axis needs two different points"));
        }
        (a, b)
    };
    // Reverse: the other way round, as the axis turned end for end.
    let (a, b) = if bool_or(p, "reverse", false) { (b, a) } else { (a, b) };
    let angle = f64_or(p, "angle", 360.0).to_radians();
    let start = f64_or(p, "startAngle", 0.0).to_radians();
    make(s, &hs, Make::Revolve { a, b, start, angle }, bool_or(p, "keepProfiles", false))
}

/// What the command line is asking.
#[derive(Clone, Copy, PartialEq)]
enum Ask {
    /// The profiles (until picked).
    Select,
    /// MOde: solid or surface.
    Mode,
    Height,
    Taper,
    DirStart,
    DirEnd(Vec3),
    Path,
    AxisStart,
    AxisEnd(Vec2),
    AxisObject,
    Angle,
    StartAngle,
}

/// EXTRUDE and REVOLVE at the command line.
struct SweepM {
    mode: Mode,
    sel: SelectPhase,
    picked: Option<Vec<Handle>>,
    ask: Ask,
    taper: f64,
    axis: Option<(Vec2, Vec2)>,
    start: f64,
    reverse: bool,
}

impl SweepM {
    fn new(mode: Mode) -> Self {
        SweepM { mode, sel: SelectPhase::default(), picked: None, ask: Ask::Select, taper: 0.0, axis: None, start: 0.0, reverse: false }
    }
    /// After the profiles: the first question.
    fn first(&self) -> Ask {
        match self.mode {
            Mode::Extrude => Ask::Height,
            Mode::Revolve => Ask::AxisStart,
        }
    }
    fn finish(&self, s: &mut Session, how: Make) -> Result<Step> {
        let hs = self.picked.clone().unwrap_or_default();
        make(s, &hs, how, false)?;
        s.set_selection(Vec::new());
        Ok(Step::Done)
    }
    fn revolve(&self, s: &mut Session, angle: f64) -> Result<Step> {
        let (a, b) = self.axis.ok_or_else(|| other("No axis."))?;
        let (a, b) = if self.reverse { (b, a) } else { (a, b) };
        self.finish(s, Make::Revolve { a, b, start: self.start, angle })
    }
    fn set_axis(&mut self, s: &mut Session, h: Handle, near: Option<Vec2>) -> Result<Step> {
        self.axis = Some(axis_of_object(s, h, near)?);
        if let Some(p) = self.picked.as_mut() {
            p.retain(|x| *x != h);
        }
        self.ask = Ask::Angle;
        Ok(Step::Continue)
    }
}

impl Interactive for SweepM {
    fn name(&self) -> &'static str {
        match self.mode {
            Mode::Extrude => "EXTRUDE",
            Mode::Revolve => "REVOLVE",
        }
    }
    fn begin(&mut self, s: &mut Session) -> Result<Step> {
        self.sel = SelectPhase::begin(s);
        if self.sel.done {
            self.picked = Some(self.sel.picked.clone());
            self.ask = self.first();
        }
        Ok(Step::Continue)
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        match self.ask {
            Ask::Select => {
                let mut p = self.sel.prompt();
                p.message = match self.mode {
                    Mode::Extrude => "Select objects to extrude".into(),
                    Mode::Revolve => "Select objects to revolve".into(),
                };
                p.kw(&["MOde"])
            }
            Ask::Mode => Prompt::new("Closed profiles creation mode", Accept::TEXT).kw(&["SOlid", "SUrface"]).default("Solid"),
            Ask::Height => Prompt::new("Specify height of extrusion", Accept::NUMBER).kw(&["Direction", "Path", "Taper angle", "Expression"]),
            Ask::Taper => Prompt::new("Specify angle of taper for extrusion", Accept::NUMBER).default("0"),
            Ask::DirStart => Prompt::new("Specify start point of direction", Accept::POINT),
            Ask::DirEnd(a) => Prompt::new("Specify end point of direction", Accept::POINT).base(a.xy()),
            Ask::Path => {
                let mut p = Prompt::new("Select extrusion path", Accept::SELECT);
                p.accept.point = false;
                p
            }
            Ask::AxisStart => Prompt::new("Specify axis start point or define axis by", Accept::POINT).kw(&["Object", "X", "Y", "Z"]).default("Object"),
            Ask::AxisEnd(a) => Prompt::new("Specify axis endpoint", Accept::POINT).base(a),
            Ask::AxisObject => Prompt::new("Select an object", Accept::POINT),
            Ask::Angle => Prompt::new("Specify angle of revolution", Accept::NUMBER).kw(&["STart angle", "Reverse", "EXpression"]).default("360"),
            Ask::StartAngle => Prompt::new("Specify start angle", Accept::NUMBER).default("0"),
        }
    }
    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        if matches!(i, Input::Cancel) {
            return Ok(Step::Cancel);
        }
        let z = s.point_z.unwrap_or(0.0);
        match (self.ask, i) {
            (Ask::Select, Input::Keyword(k)) if k == "MOde" => {
                self.ask = Ask::Mode;
                Ok(Step::Continue)
            }
            (Ask::Select, i) => match self.sel.feed(s, &i)? {
                SelOutcome::More => Ok(Step::Continue),
                SelOutcome::Empty => Ok(Step::Done),
                SelOutcome::Done(hs) => {
                    self.picked = Some(hs);
                    self.ask = self.first();
                    Ok(Step::Continue)
                }
            },
            (Ask::Mode, i) => {
                let surface = match &i {
                    Input::Keyword(k) => k == "SUrface",
                    Input::Text(t) => t.trim().to_ascii_lowercase().starts_with("su"),
                    _ => false,
                };
                if surface {
                    s.echo("Surface mode is not available yet: DraftCraft can't make surfaces. Solids are made from closed profiles.");
                }
                self.ask = if self.picked.is_some() { self.first() } else { Ask::Select };
                Ok(Step::Continue)
            }
            // ---- EXTRUDE ----
            (Ask::Height, Input::Keyword(k)) => {
                match k.as_str() {
                    "Direction" => self.ask = Ask::DirStart,
                    "Path" => self.ask = Ask::Path,
                    "Taper angle" => self.ask = Ask::Taper,
                    _ => s.echo("EXTRUDE's Expression option is not available yet: type the height."),
                }
                Ok(Step::Continue)
            }
            (Ask::Height, Input::Text(t)) => {
                let h = number(&t).ok_or_else(|| other("Requires a distance."))?;
                self.finish(s, Make::Extrude { height: h, taper: self.taper })
            }
            (Ask::Height, Input::Point(_)) => Err(other("Type the height of the extrusion.")),
            (Ask::Height, Input::Enter) => Ok(Step::Cancel),
            (Ask::Taper, i) => {
                self.ask = Ask::Height;
                if let Input::Text(t) = &i {
                    let a = number(t).filter(|a| a.abs() < 90.0).ok_or_else(|| other("The taper angle must be between -90 and 90."))?;
                    self.taper = a.to_radians();
                }
                Ok(Step::Continue)
            }
            (Ask::DirStart, Input::Point(p)) => {
                self.ask = Ask::DirEnd(p.to3(z));
                Ok(Step::Continue)
            }
            (Ask::DirEnd(a), Input::Point(p)) => {
                let dir = p.to3(z) - a;
                self.finish(s, Make::Along { dir })
            }
            (Ask::Path, Input::Pick(hs)) => {
                let Some(path) = hs.first().copied() else { return Ok(Step::Continue) };
                let profiles = self.picked.clone().unwrap_or_default();
                along_path(s, &profiles, path, self.taper, false)?;
                s.set_selection(Vec::new());
                Ok(Step::Done)
            }
            // ---- REVOLVE ----
            (Ask::AxisStart, Input::Point(p)) => {
                self.ask = Ask::AxisEnd(p);
                Ok(Step::Continue)
            }
            (Ask::AxisStart, Input::Enter) => {
                self.ask = Ask::AxisObject;
                Ok(Step::Continue)
            }
            (Ask::AxisStart, Input::Keyword(k)) => {
                match k.as_str() {
                    "X" => self.axis = Some((Vec2::ZERO, Vec2::X)),
                    "Y" => self.axis = Some((Vec2::ZERO, Vec2::Y)),
                    "Z" => return Err(other(Z_AXIS)),
                    _ => {
                        self.ask = Ask::AxisObject;
                        return Ok(Step::Continue);
                    }
                }
                self.ask = Ask::Angle;
                Ok(Step::Continue)
            }
            (Ask::AxisEnd(a), Input::Point(p)) if !p.near(a, 1e-12) => {
                self.axis = Some((a, p));
                self.ask = Ask::Angle;
                Ok(Step::Continue)
            }
            (Ask::AxisObject, Input::Point(p)) => match pick_at(s, p) {
                Some(h) => self.set_axis(s, h, Some(p)),
                None => Err(other("No object there: select a line or a polyline segment.")),
            },
            (Ask::AxisObject, Input::Pick(hs)) => match hs.first() {
                Some(h) => self.set_axis(s, *h, None),
                None => Ok(Step::Continue),
            },
            (Ask::Angle, Input::Keyword(k)) => {
                match k.as_str() {
                    "STart angle" => self.ask = Ask::StartAngle,
                    "Reverse" => self.reverse = !self.reverse,
                    _ => s.echo("REVOLVE's Expression option is not available yet: type the angle."),
                }
                Ok(Step::Continue)
            }
            (Ask::Angle, Input::Text(t)) => {
                let ang = number(&t).ok_or_else(|| other("Requires an angle."))?;
                self.revolve(s, ang.to_radians())
            }
            (Ask::Angle, Input::Enter) => self.revolve(s, TAU),
            (Ask::StartAngle, i) => {
                self.ask = Ask::Angle;
                if let Input::Text(t) = &i {
                    let a = number(t).ok_or_else(|| other("Requires an angle."))?;
                    self.start = a.to_radians();
                }
                Ok(Step::Continue)
            }
            _ => Ok(Step::Continue),
        }
    }
}
