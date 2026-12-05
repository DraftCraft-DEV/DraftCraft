//! PRESSPULL: pull a bounded area into a solid, or push and pull a face of a solid.
//!
//! - **A face of a solid**: the face moves along its normal (positive: out of the solid), the
//!   faces around it stretched or trimmed to meet it.
//! - **A closed object** (a closed polyline, a circle or a region, in any plane): extruded along
//!   its plane's normal. Drawn on a face of a solid, pulling it out of the solid adds to that
//!   solid, and pushing it in cuts a hole or a pocket; elsewhere it is a new solid. The closed
//!   object is erased, as EXTRUDE does.

use draftcraft_doc::{EntityKind, Handle, Line};
use draftcraft_geom::{Vec2, Vec3, point_in_polygon};
use draftcraft_solid::{self as solid, BoolOp, Frame, Profile, Seg};
use serde_json::{Value, json};

use super::super::machines::number;
use super::super::{CommandSpec, bad, bool_or, f64_req};
use super::edit::world_body;
use super::loftsweep::{add_solid, planar};
use super::{face_outline, other, pick_face, pick_face_hit, point3, replace, sight, solid_kind, solids, translation};
use crate::{Accept, Input, Interactive, Prompt, Result, Session, Step};

pub fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("presspull", "Presspull", run_presspull)
            .menu(&["Draw", "Modeling", "Presspull"])
            .params("{handle (a solid or a closed polyline, circle or region), facePoint?: [x, y, z] (a point on the solid's face to move), height (positive: out of the solid, or along the object's normal), keepProfiles?: bool} → {handle}")
            .interactive(|_| Ok(Box::new(PressPullM::default()))),
    ]
}

/// Most closed objects looked at for a bounded area under a click.
const MAX_AREAS: usize = 100_000;

/// What was clicked: a face of a solid, or a closed object.
#[derive(Clone, Copy, Debug)]
enum Target {
    Face { solid: Handle, at: Vec3 },
    Area(Handle),
}

/// Move the face of solid `h` at `at` by `height`.
fn pull_face(s: &mut Session, h: Handle, at: Vec3, height: f64) -> Result<Value> {
    let so = solids(s, &[h])?.into_iter().next().map(|(_, so)| so).ok_or_else(|| other("That is not a 3D solid."))?;
    let (body, o) = world_body(&so)?;
    let out = solid::offset_faces(&body, &[at - o], height).map_err(super::kernel)?;
    replace(s, h, solid_kind(&out, translation(o))?)?;
    Ok(json!({ "handle": h.hex() }))
}

/// A point inside a profile's outer boundary (its centre when that is inside, else a point just
/// inside its first segment), in the plane's coordinates.
fn inside_point(p: &Profile) -> Vec2 {
    let poly = outline(&p.outer);
    let c = solid::profile_center(p);
    if point_in_polygon(&poly, c) && !p.holes.iter().any(|h| point_in_polygon(&outline(h), c)) {
        return c;
    }
    // Just to the left of the first segment's middle (the material side of a counter-clockwise
    // boundary), or to its right.
    let (a, b) = match p.outer.first() {
        Some(Seg::Line { a, b }) => (*a, *b),
        Some(s) => (s.start(), s.end()),
        None => return c,
    };
    let mid = (a + b) * 0.5;
    let d = b - a;
    let len = d.len().max(1e-12);
    let left = Vec2::new(-d.y, d.x) * (1e-3 / len) * len.min(1.0);
    if point_in_polygon(&poly, mid + left) { mid + left } else { mid - left }
}

/// A boundary as a polygon (arcs by their ends and middles), for inside tests.
fn outline(segs: &[Seg]) -> Vec<Vec2> {
    let mut v = Vec::with_capacity(segs.len() * 3);
    for s in segs {
        match *s {
            Seg::Line { a, .. } => v.push(a),
            Seg::Arc { center, radius, start, sweep } => {
                let n = ((sweep.abs() / (std::f64::consts::PI / 16.0)).ceil() as usize).clamp(2, 64);
                for i in 0..n {
                    let t = start + sweep * (i as f64) / (n as f64);
                    v.push(center + Vec2::new(t.cos(), t.sin()) * radius);
                }
            }
        }
    }
    v
}

/// A polygon's signed area.
fn shoelace(p: &[Vec2]) -> f64 {
    let n = p.len();
    (0..n).filter_map(|i| Some(p.get(i)?.cross(*p.get((i + 1) % n)?))).sum::<f64>() / 2.0
}

/// Extrude closed object `h` by `height` along its plane's normal; on a solid's face, add to the
/// solid (pulled out) or cut it (pushed in).
fn pull_area(s: &mut Session, h: Handle, height: f64, keep: bool) -> Result<Value> {
    let (profiles, frame) = {
        let d = s.doc()?;
        let e = d.entity(h).ok_or_else(|| other("The object is not in the drawing."))?;
        planar(&e.kind, &e.common).ok_or_else(|| other("Select a solid's face, or a closed polyline, circle or region."))??
    };
    let n = frame.normal();
    let mut result = None;
    for prof in &profiles {
        let probe = frame.to_world(inside_point(prof));
        // Built around the profile's origin, then placed back.
        let local = Frame { origin: Vec3::ZERO, ..frame };
        let bodies = solid::extrude(&local, prof, height, 0.0).map_err(super::kernel)?;
        // The solid the area lies on, if any: which side of the area is inside it.
        let up = n * height.signum();
        let mut target: Option<(Handle, bool)> = None;
        {
            let d = s.doc()?;
            if let Some(store) = d.space(&s.space()) {
                for e in store.iter() {
                    let EntityKind::Solid3d(so) = &e.kind else { continue };
                    let Ok((body, o)) = world_body(so) else { continue };
                    // Just off the area on each side, a little further when both are on the
                    // boundary within the kernel's tolerance.
                    let side = [1e-6, 1e-4, 1e-3].into_iter().find_map(|k| {
                        let eps = k * (1.0 + body.size());
                        match (body.strictly_contains(probe + up * eps - o), body.strictly_contains(probe - up * eps - o)) {
                            (true, false) => Some(false),
                            (false, true) => Some(true),
                            _ => None,
                        }
                    });
                    if let Some(union) = side {
                        target = Some((e.handle, union));
                        break;
                    }
                }
            }
        }
        for b in bodies {
            match target {
                Some((sh, union)) => {
                    let so = solids(s, &[sh])?.into_iter().next().map(|(_, so)| so).ok_or_else(|| other("solid"))?;
                    let (body, o) = world_body(&so)?;
                    // The new piece moved into the solid's coordinates.
                    let piece = b.transformed(&translation(frame.origin - o)).map_err(super::kernel)?;
                    let op = if union { BoolOp::Union } else { BoolOp::Subtract };
                    match solid::boolean(&body, &piece, op).map_err(super::kernel)? {
                        Some(out) => replace(s, sh, solid_kind(&out, translation(o))?)?,
                        None => {
                            s.doc_mut()?.remove_entity(sh);
                        }
                    }
                    result = Some(sh);
                }
                None => result = Some(add_solid(s, h, &b, frame.origin)?),
            }
        }
    }
    if !keep {
        s.doc_mut()?.remove_entity(h);
    }
    let h = result.ok_or_else(|| other("Nothing was made."))?;
    Ok(json!({ "handle": h.hex() }))
}

fn run_presspull(s: &mut Session, p: &Value) -> Result<Value> {
    let h = p
        .get("handle")
        .and_then(|v| v.as_str().and_then(Handle::parse_hex).or_else(|| v.as_u64().map(Handle)))
        .ok_or_else(|| bad("presspull", "`handle` (a solid, or a closed polyline, circle or region) is required"))?;
    let height = f64_req("presspull", p, "height")?;
    if !height.is_finite() || height.abs() <= 1e-9 {
        return Err(bad("presspull", "`height` must be a number other than 0"));
    }
    let face = match p.get("facePoint") {
        None | Some(Value::Null) => None,
        Some(v) => Some(point3(v).ok_or_else(|| bad("presspull", "`facePoint` must be [x, y] or [x, y, z]"))?),
    };
    let is_solid = matches!(s.doc()?.entity(h).map(|e| &e.kind), Some(EntityKind::Solid3d(_)));
    let keep = bool_or(p, "keepProfiles", false);
    s.all_or_nothing(|s| match (is_solid, face) {
        (true, Some(at)) => pull_face(s, h, at, height),
        (true, None) => Err(bad("presspull", "`facePoint` (a point on the face to move) is required for a solid")),
        (false, _) => pull_area(s, h, height, keep),
    })
}

/// What a click picked: the front-most solid face on the line of sight, else the smallest closed
/// object around the point.
fn target_at(s: &Session, p: Vec2) -> Result<Option<Target>> {
    let (at, dir) = sight(s, p);
    let dir = dir.normalized();
    let d = s.doc()?;
    let Some(store) = d.space(&s.space()) else { return Ok(None) };
    let mut face: Option<(f64, Handle, Vec3)> = None;
    for e in store.iter() {
        if let EntityKind::Solid3d(so) = &e.kind
            && let Some(q) = pick_face(so, at, dir)
        {
            let depth = q.dot(dir);
            if face.is_none_or(|(bz, ..)| depth < bz) {
                face = Some((depth, e.handle, q));
            }
        }
    }
    if let Some((_, solid, at)) = face {
        return Ok(Some(Target::Face { solid, at }));
    }
    // The closed objects whose plane the line of sight crosses inside them: the smallest wins.
    let mut best: Option<(f64, Handle)> = None;
    for e in store.iter().take(MAX_AREAS) {
        let Some(Ok((profiles, frame))) = planar(&e.kind, &e.common) else { continue };
        let n = frame.normal();
        let den = dir.dot(n);
        if den.abs() < 1e-12 {
            continue;
        }
        let t = (frame.origin - at).dot(n) / den;
        let q = frame.to_local(at + dir * t);
        for prof in &profiles {
            let poly = outline(&prof.outer);
            if point_in_polygon(&poly, q) && !prof.holes.iter().any(|h| point_in_polygon(&outline(h), q)) {
                let area = shoelace(&poly).abs();
                if best.is_none_or(|(a, _)| area < a) {
                    best = Some((area, e.handle));
                }
            }
        }
    }
    Ok(best.map(|(_, h)| Target::Area(h)))
}

/// Where a click on `target` hangs the line to pull along: a point on the face (or inside the
/// area) and the unit normal to pull along, positive out of the solid.
fn pull_line(s: &Session, target: Target, p: Vec2) -> Result<Option<(Vec3, Vec3)>> {
    let (at, dir) = sight(s, p);
    let dir = dir.normalized();
    let d = s.doc()?;
    match target {
        Target::Face { solid, at: q } => {
            let Some(EntityKind::Solid3d(so)) = d.entity(solid).map(|e| &e.kind) else { return Ok(None) };
            Ok(pick_face_hit(so, q, dir).map(|(_, n)| (q, n)))
        }
        Target::Area(a) => {
            let Some(e) = d.entity(a) else { return Ok(None) };
            let Some(Ok((_, frame))) = planar(&e.kind, &e.common) else { return Ok(None) };
            let n = frame.normal();
            let den = dir.dot(n);
            if den.abs() < 1e-12 {
                return Ok(None);
            }
            let t = (frame.origin - at).dot(n) / den;
            Ok(Some((at + dir * t, n)))
        }
    }
}

/// The distance along the line through `q` with unit direction `n` that lies nearest the line of
/// sight through `at` with unit direction `dir`: how far a click on screen pulls. `None` when
/// the view looks along `n`, where a click cannot tell how far.
pub(super) fn height_along(at: Vec3, dir: Vec3, q: Vec3, n: Vec3) -> Option<f64> {
    let b = dir.dot(n);
    let r = at - q;
    let den = 1.0 - b * b;
    if den < 1e-4 {
        return None;
    }
    let h = (n.dot(r) - b * dir.dot(r)) / den;
    h.is_finite().then_some(h)
}

/// Pull what was clicked by `height`.
fn pull_target(s: &mut Session, t: Target, height: f64) -> Result<()> {
    s.all_or_nothing(|s| match t {
        Target::Face { solid, at } => pull_face(s, solid, at, height),
        Target::Area(a) => pull_area(s, a, height, false),
    })?;
    Ok(())
}

/// PRESSPULL at the command line: click a face or inside a closed object, then give the height
/// by typing it or by clicking where the pulled face should end (seen from the side).
#[derive(Default)]
struct PressPullM {
    target: Option<Target>,
    /// The line a click's height is measured along: its point and unit direction.
    line: Option<(Vec3, Vec3)>,
    /// The picked face's outline and corners, for the preview of where it will be.
    outline: Vec<(Vec3, Vec3)>,
    corners: Vec<Vec3>,
}

/// The outline and corners of the face `target` is, seen from the click at `p` (none for an area).
fn outline_of(s: &Session, target: Target, p: Vec2) -> Result<(Vec<(Vec3, Vec3)>, Vec<Vec3>)> {
    let Target::Face { solid, .. } = target else { return Ok((Vec::new(), Vec::new())) };
    let (at, dir) = sight(s, p);
    let Some(EntityKind::Solid3d(so)) = s.doc()?.entity(solid).map(|e| &e.kind) else { return Ok((Vec::new(), Vec::new())) };
    Ok(face_outline(so, at, dir.normalized()))
}

impl Interactive for PressPullM {
    fn name(&self) -> &'static str {
        "PRESSPULL"
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        match self.target {
            None => Prompt::new("Select object or bounded area", Accept::POINT),
            Some(_) => Prompt::new("Specify extrusion height", Accept::POINT_OR_NUMBER),
        }
    }
    /// Where the picked face would end up with the height the cursor gives: its outline and corner
    /// edges moved along the normal, and the pull itself.
    fn preview(&self, s: &Session, cursor: Vec2) -> Vec<EntityKind> {
        let (Some(_), Some((q, n))) = (self.target, self.line) else { return Vec::new() };
        let (at, dir) = sight(s, cursor);
        let Some(h) = height_along(at, dir.normalized(), q, n) else { return Vec::new() };
        let off = n * h;
        let line = |a: Vec3, b: Vec3| EntityKind::Line(Line { a, b });
        let mut out = vec![line(q, q + off)];
        out.extend(self.outline.iter().map(|(a, b)| line(*a + off, *b + off)));
        out.extend(self.corners.iter().map(|c| line(*c, *c + off)));
        out
    }
    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        match (self.target, i) {
            (None, Input::Point(p)) => {
                match target_at(s, p)? {
                    Some(t) => {
                        self.line = pull_line(s, t, p)?;
                        (self.outline, self.corners) = outline_of(s, t, p)?;
                        self.target = Some(t);
                    }
                    None => s.echo("No solid face or closed area there."),
                }
                Ok(Step::Continue)
            }
            (Some(t), Input::Point(p)) => {
                let (at, dir) = sight(s, p);
                match self.line.and_then(|(q, n)| height_along(at, dir.normalized(), q, n)).filter(|h| h.abs() > 1e-9) {
                    Some(h) => {
                        pull_target(s, t, h)?;
                        self.target = None;
                        self.line = None;
                        self.outline.clear();
                        self.corners.clear();
                    }
                    None => s.echo("Look at it from the side to set the height with a click, or type the height."),
                }
                Ok(Step::Continue)
            }
            (Some(t), Input::Text(text)) => {
                let h = number(&text).filter(|h| h.is_finite() && h.abs() > 1e-9).ok_or_else(|| other("Requires a height other than 0."))?;
                pull_target(s, t, h)?;
                // AutoCAD repeats PRESSPULL: pick the next area or face.
                self.target = None;
                self.line = None;
                self.outline.clear();
                self.corners.clear();
                Ok(Step::Continue)
            }
            (_, Input::Enter | Input::Cancel) => Ok(Step::Done),
            _ => Ok(Step::Continue),
        }
    }
}
