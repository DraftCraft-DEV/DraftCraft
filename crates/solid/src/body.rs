//! The body type and the kernel operations DraftCraft uses, over solidcore (a Rust port of
//! NVIDIA's SMLib B-rep modeler, Apache-2.0).
//!
//! Every kernel call runs inside solidcore's own session, which turns a panic in the kernel into
//! an error (on native builds; on wasm a panic aborts, which is why the web build keeps solids
//! off). A kernel failure is always a [`SolidError`] and never takes the drawing down.

use std::collections::{BTreeMap, BTreeSet};

use draftcraft_geom::{CurvePiece, Mat4, Vec2, Vec3};
use solidcore_convert::brep::{Unsupported, to_kernel_body};
use solidcore_ops as ops;
use solidcore_record as rec;

/// A solid body. The kernel's type never leaves this crate. Operations copy their operands:
/// a body is never changed in place.
pub struct Body(pub(crate) ops::Body);

/// A kernel operation that failed, or input it refused. The message is for the user.
#[derive(Clone, Debug, PartialEq)]
pub struct SolidError(pub String);

impl std::fmt::Display for SolidError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for SolidError {}

impl From<ops::Error> for SolidError {
    fn from(e: ops::Error) -> Self {
        SolidError(match e {
            ops::Error::Argument => "the solid modeler refused the input (a number out of range or a selection it can't use)".into(),
            ops::Error::Empty => "the operation left no solid".into(),
            ops::Error::NotSolid => "the operation did not give a closed solid".into(),
            ops::Error::NoRoom => "there is no room for it: the size is too large for the faces".into(),
            ops::Error::EdgeNotBlendable { reason: ops::Unblendable::Smooth, .. } => NO_CORNER.into(),
            ops::Error::Record(why) => format!("the operation did not give a whole solid ({why})"),
            other => format!("the solid modeler failed ({other})"),
        })
    }
}

pub type Result<T> = std::result::Result<T, SolidError>;

fn err(m: impl Into<String>) -> SolidError {
    SolidError(m.into())
}

/// Largest coordinate or size accepted from input: beyond it tolerances lose their meaning.
/// Bodies far from the origin are kept near their own origin by the caller, with a placement
/// (docs/solids.md, "Units and scale").
pub const MAX_SIZE: f64 = 1e7;

/// The relative accuracy measurements are asked for.
const ACCURACY: f64 = 1e-7;

/// A size the kernel can work with: finite and more than its tolerance.
fn positive(v: f64) -> bool {
    v.is_finite() && v > 1e-9
}

fn finite(v: f64, what: &str) -> Result<f64> {
    if v.is_finite() && v.abs() < MAX_SIZE { Ok(v) } else { Err(err(format!("{what} must be a finite number below {MAX_SIZE}"))) }
}

fn point(p: Vec3, what: &str) -> Result<Vec3> {
    Ok(Vec3::new(finite(p.x, what)?, finite(p.y, what)?, finite(p.z, what)?))
}

pub(crate) fn arr(p: Vec3) -> [f64; 3] {
    [p.x, p.y, p.z]
}

pub(crate) fn from_arr(p: [f64; 3]) -> Vec3 {
    Vec3::new(p[0], p[1], p[2])
}

pub(crate) fn to_rec(p: Vec3) -> rec::Vec3 {
    rec::Vec3 { x: p.x, y: p.y, z: p.z }
}

pub(crate) fn from_rec(p: rec::Vec3) -> Vec3 {
    Vec3::new(p.x, p.y, p.z)
}

/// A plane with an orthonormal frame: points in it are `origin + u x + v y`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub origin: Vec3,
    pub x: Vec3,
    pub y: Vec3,
}

impl Frame {
    /// The world XY plane at height `z`.
    pub fn xy(z: f64) -> Frame {
        Frame { origin: Vec3::new(0.0, 0.0, z), x: Vec3::new(1.0, 0.0, 0.0), y: Vec3::new(0.0, 1.0, 0.0) }
    }
    /// A frame on the plane through `origin` with `normal`, its x axis as near world X as the
    /// plane allows (world Y for a plane facing along X).
    pub fn from_normal(origin: Vec3, normal: Vec3) -> Result<Frame> {
        let n = unit(normal).ok_or_else(|| err("the plane needs a normal direction"))?;
        let seed = if n.x.abs() > 0.9 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(1.0, 0.0, 0.0) };
        let x = unit(seed - n * seed.dot(n)).ok_or_else(|| err("the plane needs a normal direction"))?;
        Ok(Frame { origin, x, y: n.cross(x) })
    }
    pub fn normal(&self) -> Vec3 {
        self.x.cross(self.y)
    }
    pub fn to_world(&self, p: Vec2) -> Vec3 {
        self.origin + self.x * p.x + self.y * p.y
    }
    pub fn to_local(&self, p: Vec3) -> Vec2 {
        let d = p - self.origin;
        Vec2::new(d.dot(self.x), d.dot(self.y))
    }
    /// The frame checked (axes perpendicular unit directions) as the record's plane.
    pub(crate) fn plane(&self) -> Result<rec::Plane> {
        let (x, y) = (unit(self.x), unit(self.y));
        match (x, y) {
            (Some(x), Some(y)) if x.dot(y).abs() < 1e-9 => {
                Ok(rec::Plane { origin: to_rec(point(self.origin, "the plane's origin")?), x: to_rec(x), y: to_rec(y) })
            }
            _ => Err(err("the plane's axes must be perpendicular directions")),
        }
    }
    /// The kernel's affine matrix taking the world axes to this frame (x, y, normal) and the
    /// world origin to its origin: rows 0-2 the images of the axes, row 3 the translation.
    fn placement(&self) -> [[f64; 4]; 4] {
        let n = self.normal();
        [
            [self.x.x, self.x.y, self.x.z, 0.0],
            [self.y.x, self.y.y, self.y.z, 0.0],
            [n.x, n.y, n.z, 0.0],
            [self.origin.x, self.origin.y, self.origin.z, 1.0],
        ]
    }
}

pub(crate) fn unit(v: Vec3) -> Option<Vec3> {
    let l = (v.x * v.x + v.y * v.y + v.z * v.z).sqrt();
    (l.is_finite() && l > 1e-12).then(|| v * (1.0 / l))
}

/// One piece of a 2D profile boundary or of a 2D result, in a plane's coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Seg {
    Line {
        a: Vec2,
        b: Vec2,
    },
    /// Counter-clockwise for a positive `sweep` (radians), from the angle `start`.
    Arc {
        center: Vec2,
        radius: f64,
        start: f64,
        sweep: f64,
    },
    /// A piece of a spline or an ellipse.
    Curve(CurvePiece),
}

impl Seg {
    pub fn start(&self) -> Vec2 {
        match *self {
            Seg::Line { a, .. } => a,
            Seg::Arc { center, radius, start, .. } => Vec2::new(center.x + radius * start.cos(), center.y + radius * start.sin()),
            Seg::Curve(c) => c.start(),
        }
    }
    pub fn end(&self) -> Vec2 {
        match *self {
            Seg::Line { b, .. } => b,
            Seg::Arc { center, radius, start, sweep } => {
                Vec2::new(center.x + radius * (start + sweep).cos(), center.y + radius * (start + sweep).sin())
            }
            Seg::Curve(c) => c.end(),
        }
    }
    /// The point a part `t` (0 to 1) of the way along it.
    pub fn at(&self, t: f64) -> Vec2 {
        match *self {
            Seg::Line { a, b } => a + (b - a) * t,
            Seg::Arc { center, radius, start, sweep } => {
                let (sin, cos) = (start + sweep * t).sin_cos();
                center + Vec2::new(cos, sin) * radius
            }
            Seg::Curve(c) => c.at(t),
        }
    }
    /// The piece moved by `by`.
    pub fn moved(&self, by: Vec2) -> Seg {
        match *self {
            Seg::Line { a, b } => Seg::Line { a: a + by, b: b + by },
            Seg::Arc { center, radius, start, sweep } => Seg::Arc { center: center + by, radius, start, sweep },
            Seg::Curve(c) => Seg::Curve(c.moved(by)),
        }
    }
    pub fn reversed(&self) -> Seg {
        match *self {
            Seg::Line { a, b } => Seg::Line { a: b, b: a },
            Seg::Arc { center, radius, start, sweep } => Seg::Arc { center, radius, start: start + sweep, sweep: -sweep },
            Seg::Curve(CurvePiece::Line { a, b }) => Seg::Line { a: b, b: a },
            Seg::Curve(CurvePiece::Cubic { p0, p1, p2, p3 }) => Seg::Curve(CurvePiece::Cubic { p0: p3, p1: p2, p2: p1, p3: p0 }),
            Seg::Curve(CurvePiece::Conic { a, apex, b, w }) => Seg::Curve(CurvePiece::Conic { a: b, apex, b: a, w }),
        }
    }
    pub(crate) fn to_rec_pub(self) -> Result<rec::Seg2> {
        self.to_rec()
    }
    fn to_rec(self) -> Result<rec::Seg2> {
        Ok(match self {
            Seg::Line { a, b } => rec::Seg2::Line { a: v2(a, "a profile point")?, b: v2(b, "a profile point")? },
            Seg::Arc { center, radius, start, sweep } => {
                if !(radius > 0.0 && start.is_finite() && sweep.is_finite() && sweep != 0.0) {
                    return Err(err("a profile arc needs a positive radius and a sweep"));
                }
                let sweep = sweep.clamp(-std::f64::consts::TAU, std::f64::consts::TAU);
                rec::Seg2::Arc { center: v2(center, "an arc centre")?, radius: finite(radius, "a radius")?, start, sweep }
            }
            Seg::Curve(CurvePiece::Line { a, b }) => Seg::Line { a, b }.to_rec()?,
            Seg::Curve(CurvePiece::Cubic { p0, p1, p2, p3 }) => {
                let p = |p: Vec2| v2(p, "a profile point");
                rec::Seg2::Cubic { p0: p(p0)?, p1: p(p1)?, p2: p(p2)?, p3: p(p3)? }
            }
            Seg::Curve(CurvePiece::Conic { a, apex, b, w }) => {
                if !(w.is_finite() && w > 0.0) {
                    return Err(err("a profile's conic arc needs a positive weight"));
                }
                let p = |p: Vec2| v2(p, "a profile point");
                rec::Seg2::Conic { a: p(a)?, apex: p(apex)?, b: p(b)?, w }
            }
        })
    }
}

fn v2(p: Vec2, what: &str) -> Result<rec::Vec2> {
    Ok(rec::Vec2 { x: finite(p.x, what)?, y: finite(p.y, what)? })
}

/// Most segments of one profile, and loops of one region.
pub const MAX_PROFILE_SEGMENTS: usize = 100_000;

/// A closed planar region: its outer boundary and its holes, each a closed chain of segments.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Profile {
    pub outer: Vec<Seg>,
    pub holes: Vec<Vec<Seg>>,
}

fn loop2(segs: &[Seg]) -> Result<rec::Loop2> {
    Ok(rec::Loop2 { segs: segs.iter().map(|s| s.to_rec()).collect::<Result<_>>()? })
}

impl Profile {
    fn check(&self) -> Result<()> {
        let total = self.outer.len().saturating_add(self.holes.iter().map(Vec::len).sum());
        if self.outer.is_empty() || total > MAX_PROFILE_SEGMENTS || self.holes.iter().any(Vec::is_empty) {
            return Err(err("the profile must be a closed boundary of 1 to 100000 segments"));
        }
        Ok(())
    }
    fn to_region(&self) -> Result<rec::Region2> {
        self.check()?;
        Ok(rec::Region2 { outer: loop2(&self.outer)?, holes: self.holes.iter().map(|h| loop2(h)).collect::<Result<_>>()? })
    }
}

/// A loop of a profile as the sweep's 3D curves on `plane`.
fn curves(segs: &[Seg], plane: &rec::Plane) -> Result<Vec<ops::sweep::Curve>> {
    segs.iter()
        .map(|s| ops::sweep::Curve::from_seg2(&s.to_rec()?, plane).ok_or_else(|| err("a profile segment can't be swept (an arc of no sweep?)")))
        .collect()
}

/// Mass properties of a body (MASSPROP), in drawing units, at unit density.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mass {
    pub volume: f64,
    pub area: f64,
    pub centroid: Vec3,
    pub min: Vec3,
    pub max: Vec3,
    /// Moments of inertia about axes through the centroid parallel to X, Y and Z.
    pub moments: Vec3,
    /// Products of inertia about the centroid: (Iyz, Izx, Ixy).
    pub products: Vec3,
}

/// What a body looks like: its edges as polylines and its faces as triangles, in the body's
/// coordinates. The document keeps it with the solid, so drawing never calls the kernel.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Display {
    pub wires: Vec<Vec<Vec3>>,
    pub positions: Vec<Vec3>,
    pub triangles: Vec<[u32; 3]>,
    /// The face each triangle belongs to.
    pub tri_face: Vec<u32>,
}

/// Which solids a boolean keeps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoolOp {
    Union,
    Subtract,
    Intersect,
}

// ---- construction ----

/// A box with opposite corners `a` and `b`, its sides along the axes.
pub fn box_solid(a: Vec3, b: Vec3) -> Result<Body> {
    let (a, b) = (point(a, "a corner")?, point(b, "a corner")?);
    let lo = Vec3::new(a.x.min(b.x), a.y.min(b.y), a.z.min(b.z));
    let size = [(a.x - b.x).abs(), (a.y - b.y).abs(), (a.z - b.z).abs()];
    if !size.iter().all(|s| positive(*s)) {
        return Err(err("a box needs a length, a width and a height"));
    }
    Ok(Body(ops::make_box(arr(lo), size)?))
}

/// A body made about +Z at the origin, placed on the frame at `base` facing along `axis`.
fn placed(body: ops::Body, base: Vec3, axis: Vec3) -> Result<Body> {
    let frame = Frame::from_normal(base, axis)?;
    body.transform(&frame.placement())?;
    Ok(Body(body))
}

/// A cylinder standing on the circle of `radius` about `base`, `height` along `axis`.
pub fn cylinder(base: Vec3, axis: Vec3, radius: f64, height: f64) -> Result<Body> {
    let (base, axis) = (point(base, "the base centre")?, point(axis, "the axis")?);
    let (radius, height) = (finite(radius, "the radius")?, finite(height, "the height")?);
    if !positive(height) || !positive(radius) {
        return Err(err("the radius and the height must be positive"));
    }
    unit(axis).ok_or_else(|| err("the axis needs a direction"))?;
    placed(ops::make_cylinder([0.0; 3], radius, height)?, base, axis)
}

/// A cone (or a frustum when `top_radius` is above 0) on the circle of `radius` about `base`,
/// `height` along `axis`.
pub fn cone(base: Vec3, axis: Vec3, radius: f64, top_radius: f64, height: f64) -> Result<Body> {
    let (base, axis) = (point(base, "the base centre")?, point(axis, "the axis")?);
    let (radius, top, height) = (finite(radius, "the radius")?, finite(top_radius, "the top radius")?, finite(height, "the height")?);
    if !(radius > 1e-9 && top >= 0.0 && height > 1e-9) {
        return Err(err("a cone needs a positive base radius and height, and a top radius of 0 or more"));
    }
    unit(axis).ok_or_else(|| err("the axis needs a direction"))?;
    if (top - radius).abs() <= 1e-12 * radius.max(1.0) {
        return cylinder(base, axis, radius, height);
    }
    placed(ops::make_cone([0.0; 3], radius, top, height)?, base, axis)
}

/// A sphere.
pub fn sphere(center: Vec3, radius: f64) -> Result<Body> {
    let (center, radius) = (point(center, "the centre")?, finite(radius, "the radius")?);
    if !positive(radius) {
        return Err(err("the radius must be positive"));
    }
    Ok(Body(ops::make_sphere(arr(center), radius)?))
}

/// A torus about the world Z axis through `center`.
pub fn torus(center: Vec3, major: f64, minor: f64) -> Result<Body> {
    let (center, major, minor) = (point(center, "the centre")?, finite(major, "the torus radius")?, finite(minor, "the tube radius")?);
    if !(positive(minor) && minor < major) {
        return Err(err("the tube radius must be positive and smaller than the torus radius"));
    }
    Ok(Body(ops::make_torus(arr(center), major, minor)?))
}

/// Extrude a region from 0 to `height` along the plane's normal (negative goes the other way),
/// its sides leaning in by `taper` radians (0: straight).
pub fn extrude(frame: &Frame, profile: &Profile, height: f64, taper: f64) -> Result<Vec<Body>> {
    let plane = frame.plane()?;
    let height = finite(height, "the height")?;
    if height.abs() <= 1e-9 {
        return Err(err("the height must not be 0"));
    }
    if !(taper.is_finite() && taper.abs() < std::f64::consts::FRAC_PI_2) {
        return Err(err("the taper angle must be between -90 and 90 degrees"));
    }
    if taper == 0.0 {
        let (a, b) = if height > 0.0 { (0.0, height) } else { (height, 0.0) };
        // With holes: the outer loop extruded alone and each hole cut away. The kernel proves a
        // prism valid by its volume, which takes long for many curved walls; a cut needs no
        // proof, so a plate with 24 holes takes a seventh of the time. Holes that overlap or
        // touch are fine this way too. Where a cut fails, the profile is extruded whole.
        if !profile.holes.is_empty()
            && let Ok(body) = extrude_then_cut(frame, &plane, profile, a, b)
        {
            return Ok(vec![body]);
        }
        let region = profile.to_region()?;
        return Ok(vec![Body(ops::prism::extrude_planar_regions(&plane, &[region], a, b)?)]);
    }
    // Drafted: the outer loop leans in (the kernel's positive draft), each hole the other way
    // (the material leans in at its walls too) and is taken away.
    profile.check()?;
    let dir = arr(frame.normal() * height.signum());
    let draft = |segs: &[Seg], angle: f64| -> Result<ops::Body> {
        Ok(ops::sweep::extrude(&curves(segs, &plane)?, dir, height.abs(), angle, ops::sweep::DraftCorner::Curvature, true)?)
    };
    let mut body = Body(draft(&profile.outer, taper)?);
    for hole in &profile.holes {
        body = boolean(&body, &Body(draft(hole, -taper)?), BoolOp::Subtract)?.ok_or_else(|| err("the holes leave no solid"))?;
    }
    Ok(vec![body])
}

/// A full circle drawn as one or two arcs: its centre and radius.
fn full_circle(segs: &[Seg]) -> Option<(Vec2, f64)> {
    let mut first: Option<(Vec2, f64)> = None;
    let mut turned = 0.0;
    for s in segs {
        let Seg::Arc { center, radius, sweep, .. } = *s else { return None };
        match first {
            None => first = Some((center, radius)),
            Some((c, r)) if c.dist(center) <= 1e-9 * (1.0 + r) && (r - radius).abs() <= 1e-9 * (1.0 + r) => {}
            Some(_) => return None,
        }
        turned += sweep;
    }
    first.filter(|_| (turned.abs() - std::f64::consts::TAU).abs() <= 1e-9)
}

/// The profile's outer loop extruded from `a` to `b`, then each hole cut through it (a circle
/// as a cylinder, any other hole as its own prism), the cutters running past both caps.
fn extrude_then_cut(frame: &Frame, plane: &rec::Plane, profile: &Profile, a: f64, b: f64) -> Result<Body> {
    let outer = Profile { outer: profile.outer.clone(), holes: Vec::new() }.to_region()?;
    let mut body = Body(ops::prism::extrude_planar_regions(plane, &[outer], a, b)?);
    let over = (b - a) * 0.25 + 1e-3;
    // The plane's own unit axes: the profile's coordinates are measured along them.
    let (x, y) = (unit(frame.x).ok_or_else(|| err("the plane needs axes"))?, unit(frame.y).ok_or_else(|| err("the plane needs axes"))?);
    let n = x.cross(y);
    let mut cutters = Vec::with_capacity(profile.holes.len());
    for hole in &profile.holes {
        cutters.push(match full_circle(hole) {
            Some((c, r)) => cylinder(frame.origin + x * c.x + y * c.y + n * (a - over), n, r, b - a + 2.0 * over)?,
            None => {
                let region = Profile { outer: hole.clone(), holes: Vec::new() }.to_region()?;
                Body(ops::prism::extrude_planar_regions(plane, &[region], a - over, b + over)?)
            }
        });
    }
    // Many holes: joined into one cutter and taken away at once. Cutting them one at a time
    // makes each cut work on a body with every hole before it, which grows with the square of
    // their number. The kernel's `union_all` sets holes that don't meet side by side without
    // intersecting them (pairing the ones that do by place), where joining them two by two
    // intersected every pair: a plate with 120 holes opens in a seventh of the time. Where that
    // fails, they are cut one at a time.
    let all_at_once = || -> Result<Option<Body>> {
        let (all, touch) = join_all(&cutters)?;
        let cut = at_once(&body, &all, BoolOp::Subtract)?;
        if !touch {
            return Ok(cut);
        }
        // What is cut with solids that touch is measured ([`boolean`]). The cutters are straight: within
        // the outline, the part of each that lies between the caps is what it takes away.
        let volumes = Volumes::of(&body, &all)?;
        let must = volumes.a - volumes.b * (b - a) / (b - a + 2.0 * over);
        Ok(if volumes.allow(&cut, (must, must)) { cut } else { None })
    };
    if cutters.len() > 2
        && let Ok(Some(cut)) = all_at_once()
    {
        return Ok(cut);
    }
    for cutter in &cutters {
        body = boolean(&body, cutter, BoolOp::Subtract)?.ok_or_else(|| err("the holes leave no solid"))?;
    }
    Ok(body)
}

/// Bodies joined into one (separate pieces stay pieces of one body), by the kernel's `union_all`. It sets
/// bodies whose boxes are apart side by side. Of others it can lose one that touches the rest, or turn it
/// inside out, and report nothing: each is looked for in what it made, which can't hold more than they do.
/// Says too whether any of them may touch.
fn join_all(bodies: &[Body]) -> Result<(Body, bool)> {
    let copies = bodies.iter().map(|b| b.0.copy()).collect::<std::result::Result<Vec<_>, _>>()?;
    let made = whole(ops::boolean::union_all(copies)?)?;
    let touch = meeting(&bodies.iter().map(Body::bounds).collect::<Result<Vec<_>>>()?);
    if touch {
        // What is asked of a body can leave trims on it, and it would be saved with them: copies are asked.
        let all = Body(made.0.copy()?);
        let (mut most, mut slack) = (0.0, 0.0);
        for body in bodies {
            let inside = body.0.copy()?.material_points(MAX_WITNESSES)?;
            if all.0.classify_points(&inside)?.iter().any(|at| matches!(at, Ok(ops::PointClass::Outside))) {
                return Err(err(LOST));
            }
            let (volume, off) = body.measured()?;
            (most, slack) = (most + volume, slack + off);
        }
        if all.volume()? > most + slack {
            return Err(err("the solid modeler closed a space between the solids"));
        }
    }
    Ok((made, touch))
}

/// Solids as one body, joined at once. One after another, each is intersected with all before it, which
/// takes longer with the square of their number: only two are joined so, and more where joining them at
/// once fails.
pub fn union(solids: Vec<Body>) -> Result<Body> {
    if solids.len() > 2
        && let Ok((all, _)) = join_all(&solids)
    {
        return Ok(all);
    }
    let mut solids = solids.into_iter();
    let first = solids.next().ok_or_else(|| err("there is no solid"))?;
    solids.try_fold(first, |all, solid| join(&all, &solid))
}

/// Most points of one body that are looked for in the body it was joined to.
const MAX_WITNESSES: usize = 500;

const LOST: &str = "the solid modeler lost a part of the solids";

/// Whether two of the boxes meet.
fn meeting(boxes: &[(Vec3, Vec3)]) -> bool {
    boxes.iter().enumerate().any(|(i, a)| boxes.iter().skip(i + 1).any(|b| meet(*a, *b)))
}

/// Whether two boxes meet. What is nearer than the kernel's tolerance it takes as touching.
fn meet((a0, a1): (Vec3, Vec3), (b0, b1): (Vec3, Vec3)) -> bool {
    let near = |lo: f64, hi: f64, l: f64, h: f64| lo <= h + 1e-4 + 1e-6 * h.abs() && l <= hi + 1e-4 + 1e-6 * hi.abs();
    near(a0.x, a1.x, b0.x, b1.x) && near(a0.y, a1.y, b0.y, b1.y) && near(a0.z, a1.z, b0.z, b1.z)
}

/// A body a boolean made, if a record can be made of it: without one it can't be drawn. The kernel can
/// leave an edge with no length in it, and where a solid touches another along a line it can keep its
/// faces and take its inside for empty space.
fn whole(made: ops::Body) -> Result<Body> {
    made.copy()?.to_record()?;
    Ok(Body(made))
}

/// Revolve a region about the axis through `axis_origin` along `axis_dir` (both in the plane's
/// coordinates) by `angle` radians.
pub fn revolve(frame: &Frame, profile: &Profile, axis_origin: Vec2, axis_dir: Vec2, angle: f64) -> Result<Vec<Body>> {
    let plane = frame.plane()?;
    profile.check()?;
    let (o, d) = (v2(axis_origin, "the axis point")?, v2(axis_dir, "the axis direction")?);
    if !(angle.is_finite() && angle.abs() > 1e-9) {
        return Err(err("the angle must not be 0"));
    }
    let origin = arr(frame.to_world(Vec2::new(o.x, o.y)));
    let axis = unit(frame.x * d.x + frame.y * d.y).ok_or_else(|| err("the axis needs a direction"))?;
    // A negative angle turns the other way: about the reversed axis.
    let axis = arr(if angle < 0.0 { -axis } else { axis });
    let angle = angle.abs().min(std::f64::consts::TAU);
    let turn = |segs: &[Seg]| -> Result<ops::Body> { Ok(ops::sweep::revolve(&curves(segs, &plane)?, origin, axis, angle, true)?) };
    let mut body = Body(turn(&profile.outer)?);
    for hole in &profile.holes {
        body = boolean(&body, &Body(turn(hole)?), BoolOp::Subtract)?.ok_or_else(|| err("the holes leave no solid"))?;
    }
    Ok(vec![body])
}

/// `a` combined with `b`; `None` when nothing is left (an empty intersection or subtraction).
///
/// The kernel tests what it makes of two solids. Given a body of several solids that touch, it can turn
/// one of them inside out and report nothing, or refuse what it does for each of them by itself. So what
/// it makes of such a body must have the volume worked out solid by solid. Where it does not, the result
/// is put together of what the kernel makes of the solids one by one.
pub fn boolean(a: &Body, b: &Body, op: BoolOp) -> Result<Option<Body>> {
    let made = at_once(a, b, op);
    if a.0.solid_count()? < 2 && b.0.solid_count()? < 2 {
        return made;
    }
    let (solids_a, solids_b) = (Solids::of(a)?, Solids::of(b)?);
    // Solids apart the kernel gets right.
    if made.is_ok() && !solids_a.touch() && !solids_b.touch() {
        return made;
    }
    let volumes = Volumes::of(a, b)?;
    let (near_a, taken_a) = solids_a.near(b.bounds()?)?;
    let (near_b, taken_b) = solids_b.near(a.bounds()?)?;
    let mut common = 0.0;
    for x in &near_a {
        for y in &near_b {
            common += shared(x, y)?;
        }
    }
    let must = match op {
        BoolOp::Union => volumes.a + volumes.b - common,
        BoolOp::Subtract => volumes.a - common,
        BoolOp::Intersect => common,
    };
    let why = match made {
        Ok(made) if volumes.allow(&made, (must, must)) => return Ok(made),
        Ok(_) => err(LOST),
        Err(why) => why,
    };
    let parts = || -> Result<Vec<Body>> {
        let mut parts = Vec::new();
        match op {
            BoolOp::Union => {
                let rest = [solids_a.without(&taken_a)?, solids_b.without(&taken_b)?];
                parts.extend(near_a.into_iter().chain(near_b).chain(rest.into_iter().flatten()));
            }
            BoolOp::Subtract => {
                parts.extend(solids_a.without(&taken_a)?);
                for solid in near_a {
                    let mut left = Some(solid);
                    for cutter in &near_b {
                        left = left.map(|l| at_once(&l, cutter, op)).transpose()?.flatten();
                    }
                    parts.extend(left);
                }
            }
            BoolOp::Intersect => {
                for x in &near_a {
                    for y in &near_b {
                        parts.extend(at_once(x, y, op)?);
                    }
                }
            }
        }
        Ok(parts)
    };
    let joined = match parts() {
        Ok(mut parts) if parts.len() < 2 => Ok(parts.pop()),
        Ok(parts) => join_all(&parts).map(|(all, _)| Some(all)),
        Err(e) => Err(e),
    };
    match joined {
        Ok(joined) if volumes.allow(&joined, (must, must)) => Ok(joined),
        _ => Err(why),
    }
}

/// The volumes of two bodies, by which what is made of them is measured.
struct Volumes {
    a: f64,
    b: f64,
    slack: f64,
}

impl Volumes {
    fn of(a: &Body, b: &Body) -> Result<Volumes> {
        let ((a, off_a), (b, off_b)) = (a.measured()?, b.measured()?);
        Ok(Volumes { a, b, slack: off_a + off_b })
    }

    /// The least and the most that `op` can leave.
    fn limits(&self, op: BoolOp) -> (f64, f64) {
        match op {
            BoolOp::Union => (self.a.max(self.b), self.a + self.b),
            BoolOp::Subtract => (self.a - self.b, self.a),
            BoolOp::Intersect => (0.0, self.a.min(self.b)),
        }
    }

    /// Whether `made` holds from `least` to `most`. A solid turned inside out counts as less than nothing,
    /// and what can't be measured holds nothing that could be right.
    fn allow(&self, made: &Option<Body>, (least, most): (f64, f64)) -> bool {
        made.as_ref().map_or(Ok(0.0), Body::volume).is_ok_and(|is| least - self.slack <= is && is <= most + self.slack)
    }
}

/// [`boolean`] by the kernel, given the bodies as they are. What it refuses it can sometimes do the other
/// way round: one cone it can't take from a cylinder, but it can keep of the cylinder what lies in the
/// space around that cone.
fn at_once(a: &Body, b: &Body, op: BoolOp) -> Result<Option<Body>> {
    use ops::BooleanOp::{Intersect, Subtract, Union};
    let make = |a: &Body, b: &Body, op: ops::BooleanOp| match ops::boolean::boolean(a.0.copy()?, b.0.copy()?, op) {
        Ok(r) => r.map(whole).transpose(),
        Err(ops::Error::Empty) => Ok(None),
        Err(e) => Err(e.into()),
    };
    let around = || -> Result<Body> {
        let ((a0, a1), (b0, b1)) = (a.bounds()?, b.bounds()?);
        let lo = Vec3::new(a0.x.min(b0.x), a0.y.min(b0.y), a0.z.min(b0.z));
        let hi = Vec3::new(a1.x.max(b1.x), a1.y.max(b1.y), a1.z.max(b1.z));
        let space = box_solid(lo - (hi - lo), hi + (hi - lo))?;
        make(&space, b, Subtract)?.ok_or_else(|| err("there is no space around it"))
    };
    let first = match op {
        BoolOp::Union => make(a, b, Union),
        BoolOp::Subtract => make(a, b, Subtract),
        BoolOp::Intersect => make(a, b, Intersect),
    };
    let Err(why) = first else { return first };
    let again = match op {
        BoolOp::Union => make(b, a, Union),
        BoolOp::Subtract => around().and_then(|space| make(&space, a, Intersect).or_else(|_| make(a, &space, Intersect))),
        BoolOp::Intersect => make(b, a, Intersect),
    };
    match again {
        // That nothing is left the kernel would have said at once.
        Ok(Some(made)) => {
            let (volumes, made) = (Volumes::of(a, b)?, Some(made));
            if volumes.allow(&made, volumes.limits(op)) { Ok(made) } else { Err(why) }
        }
        _ => Err(why),
    }
}

/// The volume two solids share. Where the kernel can't intersect them, it can sometimes subtract or join
/// them.
fn shared(a: &Body, b: &Body) -> Result<f64> {
    if !meet(a.bounds()?, b.bounds()?) {
        return Ok(0.0);
    }
    let (in_a, in_b) = (a.volume()?, b.volume()?);
    let left = |a: &Body, b: &Body, op: BoolOp| at_once(a, b, op)?.map_or(Ok(0.0), |made| made.volume());
    left(a, b, BoolOp::Intersect)
        .or_else(|why| left(a, b, BoolOp::Subtract).map(|v| in_a - v).map_err(|_| why))
        .or_else(|why| left(b, a, BoolOp::Subtract).map(|v| in_b - v).map_err(|_| why))
        .or_else(|why| left(a, b, BoolOp::Union).map(|v| in_a + in_b - v).map_err(|_| why))
}

/// Two bodies as one, as UNION makes them: pieces that don't meet stay separate pieces (lumps)
/// of the one body.
pub(crate) fn join(a: &Body, b: &Body) -> Result<Body> {
    boolean(a, b, BoolOp::Union)?.ok_or_else(|| err("the pieces leave no solid"))
}

/// The parts of `body` on each side of a plane: (the side the normal points to, the other side).
pub fn slice(body: &Body, origin: Vec3, normal: Vec3) -> Result<(Option<Body>, Option<Body>)> {
    let origin = point(origin, "the plane's point")?;
    let n = unit(normal).ok_or_else(|| err("the plane needs a normal direction"))?;
    let (lo, hi) = body.bounds()?;
    let centre = (lo + hi) * 0.5;
    // A half-space as a box much larger than the body, on each side of the plane through the
    // point of the plane nearest the body's centre.
    let foot = centre - n * (centre - origin).dot(n);
    let reach = (hi - lo).len() * 2.0 + (centre - origin).dot(n).abs() + 1.0;
    let frame = Frame::from_normal(foot, n)?;
    let half = |z0: f64| -> Result<Option<Body>> {
        let b = ops::make_box([-reach, -reach, z0], [2.0 * reach, 2.0 * reach, reach])?;
        b.transform(&frame.placement())?;
        boolean(body, &Body(b), BoolOp::Intersect)
    };
    Ok((half(0.0)?, half(-reach)?))
}

const NO_CORNER: &str = "there is no corner there: the faces run on smoothly across that edge";

/// How far apart two things of a solid of this size may lie and still be at one place: what is nearer
/// than its tolerance the kernel takes as touching.
fn same_place(record: &rec::brep::Brep, size: f64) -> f64 {
    2.0 * record.tolerance + 1e-7 * size
}

/// The place on the edges of `body` nearest `p`, and the record edges that pass there. How near an
/// edge has to pass, `slack` says for the one nearest.
fn edges_at(body: &ops::Body, order: &ops::Order, p: Vec3, slack: impl Fn(usize) -> f64) -> Result<(Vec3, Vec<usize>)> {
    let mut near = Vec::new();
    for i in 0..order.edges.len() {
        if let Some(c) = body.edge_closest_point(order, i, arr(p))?
            && c.distance.is_finite()
        {
            near.push((i, c));
        }
    }
    near.sort_by(|a, b| a.1.distance.total_cmp(&b.1.distance));
    let (first, nearest) = *near.first().ok_or_else(|| err("no edge of the solid is near the point picked"))?;
    let slack = slack(first);
    let mut here = vec![first];
    for (i, _) in near.iter().skip(1).take_while(|(_, c)| c.distance <= nearest.distance + slack) {
        if body.edge_closest_point(order, *i, nearest.point)?.is_some_and(|c| c.distance <= slack) {
            here.push(*i);
        }
    }
    Ok((from_arr(nearest.point), here))
}

/// The record edge nearest each point (once each). Of several at one place, the first that has a
/// corner to blend is meant: on a cylinder's rim at 0 degrees that is the rim, not the seam along
/// which its round face is closed.
fn nearest_edges(body: &ops::Body, order: &ops::Order, points: &[Vec3], slack: f64) -> Result<Vec<usize>> {
    let mut out: Vec<usize> = Vec::new();
    for p in points {
        let (_, here) = edges_at(body, order, *p, |_| slack)?;
        let smooth = if here.len() > 1 { ops::tangent::blend_finds_smooth_ordered(body, order, &here)? } else { Vec::new() };
        let corner = here.iter().zip(smooth).find(|(_, smooth)| !smooth).map(|(i, _)| *i);
        out.extend(corner.or(here.first().copied()).filter(|e| !out.contains(e)));
    }
    Ok(out)
}

/// The record face nearest each point.
fn faces_nearest(body: &ops::Body, order: &ops::Order, points: &[Vec3]) -> Result<Vec<usize>> {
    if points.is_empty() {
        return Ok(Vec::new());
    }
    let pts: Vec<[f64; 3]> = points.iter().map(|p| arr(*p)).collect();
    let mut best: Vec<Option<(usize, f64)>> = vec![None; pts.len()];
    for f in 0..order.faces.len() {
        for (i, d) in body.face_distances(order, f, &pts)?.into_iter().enumerate() {
            if let (Some(d), Some(slot)) = (d, best.get_mut(i))
                && d.is_finite()
                && slot.is_none_or(|(_, b)| d < b)
            {
                *slot = Some((f, d));
            }
        }
    }
    best.into_iter().map(|b| b.map(|(f, _)| f).ok_or_else(|| err("no face of the solid is near the point picked"))).collect()
}

/// The record face nearest each point, once each.
fn nearest_faces(body: &ops::Body, order: &ops::Order, points: &[Vec3]) -> Result<Vec<usize>> {
    let mut seen = BTreeSet::new();
    Ok(faces_nearest(body, order, points)?.into_iter().filter(|f| seen.insert(*f)).collect())
}

/// One of the solids of a body.
struct Piece {
    /// Its faces in the body's record.
    faces: BTreeSet<usize>,
    /// The box around it.
    around: (Vec3, Vec3),
    /// How far apart two things of it may lie and still be at one place.
    slack: f64,
}

/// A body and its solids.
struct Solids<'a> {
    body: &'a Body,
    record: rec::brep::Brep,
    order: ops::Order,
    pieces: Vec<Piece>,
}

impl<'a> Solids<'a> {
    fn of(body: &'a Body) -> Result<Solids<'a>> {
        let (record, order) = body.0.to_record()?;
        let boxes = body.0.face_boxes(&order)?;
        let faces = |shell: &u32| match record.shells.get(*shell as usize) {
            Some(rec::brep::Shell::Faces { faces, .. }) => faces.iter().map(|f| f.face as usize).collect(),
            _ => Vec::new(),
        };
        let piece = |region: &rec::brep::Region| {
            let faces: BTreeSet<usize> = region.shells.iter().flat_map(faces).collect();
            let far = Vec3::new(f64::INFINITY, f64::INFINITY, f64::INFINITY);
            let (mut lo, mut hi) = (far, -far);
            for [a, b] in faces.iter().filter_map(|f| boxes.get(*f)) {
                let (a, b) = (from_arr(*a), from_arr(*b));
                lo = Vec3::new(lo.x.min(a.x), lo.y.min(a.y), lo.z.min(a.z));
                hi = Vec3::new(hi.x.max(b.x), hi.y.max(b.y), hi.z.max(b.z));
            }
            Piece { faces, around: (lo, hi), slack: same_place(&record, (hi - lo).len()) }
        };
        // The first region of a record is the space around the solids.
        let pieces = record.regions.iter().skip(1).filter(|r| !r.void).map(piece).filter(|p| !p.faces.is_empty()).collect();
        Ok(Solids { body, record, order, pieces })
    }

    /// Whether two of them may touch.
    fn touch(&self) -> bool {
        meeting(&self.pieces.iter().map(|p| p.around).collect::<Vec<_>>())
    }

    /// Whether no two of them share a face.
    fn apart(&self) -> bool {
        self.pieces.iter().map(|p| p.faces.len()).sum::<usize>() == self.pieces.iter().flat_map(|p| &p.faces).collect::<BTreeSet<_>>().len()
    }

    /// One of them by itself, without the marks of the others.
    fn alone(&self, piece: &Piece) -> Result<Body> {
        let others: Vec<usize> = (0..self.record.faces.len()).filter(|f| !piece.faces.contains(f)).collect();
        let solid = Body(ops::trim::remove_faces(&self.body.0, &self.order, &others)?);
        Ok(unmarked(&solid, self.body, &self.order, &others, piece.slack)?.unwrap_or(solid))
    }

    /// The body without the solids of the faces `taken`, and without the marks they left on it: those would
    /// stay where the solids, once changed, no longer touch it. `None` where nothing is left.
    fn without(&self, taken: &[usize]) -> Result<Option<Body>> {
        if taken.is_empty() {
            return Ok(Some(self.body.copy()?));
        }
        if taken.len() >= self.record.faces.len() {
            return Ok(None);
        }
        let rest = Body(ops::trim::remove_faces(&self.body.0, &self.order, taken)?);
        let slack = self.pieces.iter().map(|p| p.slack).reduce(f64::min).unwrap_or(0.0);
        Ok(Some(unmarked(&rest, self.body, &self.order, taken, slack).ok().flatten().unwrap_or(rest)))
    }

    /// Those near a box, each by itself, and their faces. A body with a sheet beside its solids, or whose
    /// solids share a face, stays in one.
    fn near(&self, around: (Vec3, Vec3)) -> Result<(Vec<Body>, Vec<usize>)> {
        let faces: usize = self.pieces.iter().map(|p| p.faces.len()).sum();
        if self.pieces.len() < 2 || !self.apart() || faces != self.record.faces.len() {
            return Ok((vec![self.body.copy()?], (0..self.record.faces.len()).collect()));
        }
        let near: Vec<&Piece> = self.pieces.iter().filter(|p| meet(p.around, around)).collect();
        let taken: Vec<usize> = near.iter().flat_map(|p| p.faces.iter().copied()).collect();
        Ok((near.into_iter().map(|p| self.alone(p)).collect::<Result<Vec<_>>>()?, taken))
    }
}

/// `solid`, taken out of `body`, without the marks that the others (their record faces) left on it where
/// they touch it: a point on a face, an edge split in two, an edge along a face. With them, a round
/// would stop halfway along an edge and a face could not be moved. `None` where the kernel can't take
/// them away.
fn unmarked(solid: &Body, body: &Body, order: &ops::Order, others: &[usize], slack: f64) -> Result<Option<Body>> {
    let (_, own) = solid.0.to_record()?;
    // Where faces run on smoothly across an edge and it lies on another solid, that solid drew it.
    let every: Vec<usize> = (0..own.edges.len()).collect();
    let smooth = ops::tangent::blend_finds_smooth_ordered(&solid.0, &own, &every)?;
    let (flat, mut keep): (Vec<usize>, Vec<usize>) = every.iter().partition(|e| smooth.get(**e).copied().unwrap_or(false));
    let middles = flat.iter().map(|e| Ok(solid.0.edge_middle(&own, *e)?)).collect::<Result<Vec<_>>>()?;
    let near = if flat.is_empty() { Vec::new() } else { body.0.closest_to_points(order, others, &middles)? };
    keep.extend(flat.iter().zip(near).filter(|(_, c)| c.is_none_or(|c| c.distance > slack)).map(|(e, _)| *e));
    // A copy numbers its edges afresh.
    let (copy, own) = solid.0.copy_with_order(&own)?;
    let keep = ops::stitch::KeptEdges::Record { order: &own, edges: &keep };
    let Ok(Ok(clean)) = ops::stitch::merge_faces_with(copy, keep, ops::stitch::MergeOptions::default()) else { return Ok(None) };
    let clean = Body(clean);
    // That one solid, or several apart, stay closed the kernel sees to itself, but not for solids that touch.
    let whole = solid.0.is_manifold_solid()? || matches!((solid.volume(), clean.volume()), (Ok(a), Ok(b)) if (a - b).abs() <= 1e-6 * a);
    Ok(whole.then_some(clean))
}

/// Whether an edge of `solid` with a corner to blend passes through `p`.
fn corner_at(solid: &Body, p: Vec3, slack: f64) -> Result<bool> {
    let (_, order) = solid.0.to_record()?;
    let (place, here) = edges_at(&solid.0, &order, p, |_| slack)?;
    Ok((place - p).len() <= slack && ops::tangent::blend_finds_smooth_ordered(&solid.0, &order, &here)?.contains(&false))
}

/// What the points given with an operation are on.
#[derive(Clone, Copy, PartialEq)]
enum Picked {
    Edges,
    Faces,
}

/// `body` with `change` made to one of its solids at a time, given the points of `picks` that are on
/// it. A solid with no point on it stays as it is, unless `all` are to change.
///
/// UNION leaves solids that touch only at a point or along an edge, or not at all, as separate solids
/// of one body. Given such a body, the kernel's rounds, bevels, shells and face moves can turn one of
/// them inside out or leave it out, and report nothing: two boxes corner to corner, 128 in all, came
/// out as 0.05. Given one solid they do what they should. So a solid to change is taken out of the
/// body, and joined to the others again afterwards.
fn solid_by_solid(body: &Body, picks: &[Vec3], on: Picked, all: bool, change: impl Fn(&Body, &[Vec3]) -> Result<Body>) -> Result<Body> {
    if body.0.solid_count()? < 2 {
        return change(body, picks);
    }
    let solids = Solids::of(body)?;
    let (record, order, pieces) = (&solids.record, &solids.order, &solids.pieces);
    let on_solid = |face: usize| pieces.iter().position(|s| s.faces.contains(&face));
    // For each point, the solids of the face there, or of each edge there.
    let mut places: Vec<(Vec3, Vec<BTreeSet<usize>>)> = Vec::new();
    match on {
        Picked::Faces => {
            let faces = faces_nearest(&body.0, order, picks)?;
            places.extend(picks.iter().zip(faces).map(|(p, f)| (*p, vec![on_solid(f).into_iter().collect()])));
        }
        Picked::Edges => {
            let of = |edge: usize| -> BTreeSet<usize> {
                record.edges.get(edge).into_iter().flat_map(|e| &e.uses).filter_map(|u| on_solid(u.face as usize)).collect()
            };
            // An edge of no solid is a sheet's.
            let slack = |edge: usize| of(edge).iter().filter_map(|i| pieces.get(*i)).map(|s| s.slack).reduce(f64::min).unwrap_or(0.0);
            for p in picks {
                let (place, here) = edges_at(&body.0, order, *p, slack)?;
                let mut each = Vec::new();
                for edge in &here {
                    // Solids that touch along a line each have an edge there: both are meant.
                    let (mut on, middle) = (of(*edge), body.0.edge_middle(order, *edge)?);
                    for other in here.iter().filter(|e| *e != edge) {
                        if body.0.edge_closest_point(order, *other, middle)?.is_some_and(|c| c.distance <= slack(*edge)) {
                            on.extend(of(*other));
                        }
                    }
                    each.push(on);
                }
                places.push((place, each));
            }
        }
    }
    if !solids.apart() || places.iter().any(|(_, each)| each.iter().all(BTreeSet::is_empty)) {
        // Solids that share a face, or a point on a sheet beside them: they can't be told apart.
        return change(body, picks);
    }
    // The solids to change, and the points on each. The line along which another solid lies on a face
    // of one is no edge of that one. Where solids touch at a corner, one edge there is meant.
    let mut ready: BTreeMap<usize, (Body, Vec<Vec3>)> = BTreeMap::new();
    for (place, each) in &places {
        let mut meant = false;
        for of_one in each {
            for i in of_one {
                let Some(piece) = pieces.get(*i) else { continue };
                if !ready.contains_key(i) {
                    ready.insert(*i, (solids.alone(piece)?, Vec::new()));
                }
                if let Some((solid, points)) = ready.get_mut(i)
                    && (on == Picked::Faces || corner_at(solid, *place, piece.slack)?)
                {
                    points.push(*place);
                    meant = true;
                }
            }
            if meant {
                break;
            }
        }
        if !meant {
            return Err(err(NO_CORNER));
        }
    }
    let (mut out, mut taken) = (Vec::new(), Vec::new());
    for (i, piece) in pieces.iter().enumerate() {
        let (solid, points) = match ready.remove(&i) {
            Some((_, points)) if points.is_empty() && !all => continue,
            Some(r) => r,
            None if all => (solids.alone(piece)?, Vec::new()),
            None => continue,
        };
        out.push(change(&solid, &points)?);
        taken.extend(&piece.faces);
    }
    out.extend(solids.without(&taken)?);
    Ok(join_all(&out)?.0)
}

fn blend(body: &Body, edges: &[Vec3], size: f64, kind: ops::Blend) -> Result<Body> {
    solid_by_solid(body, edges, Picked::Edges, false, |solid, edges| {
        let work = solid.0.copy()?;
        let (record, order) = work.to_record()?;
        let picked = nearest_edges(&work, &order, edges, same_place(&record, solid.size()))?;
        ops::blend_ordered(&work, &order, kind, &picked, &[size], &[], ops::Corners::Filled, ops::BlendOptions::default())?;
        enclosing(solid, work)
    })
}

/// What an operation made of a solid, if that still encloses a volume. The kernel tests that the
/// faces close, and in rare cases what closes can't be measured: that is no solid to put in a
/// drawing in the place of a good one.
pub(crate) fn enclosing(before: &Body, made: ops::Body) -> Result<Body> {
    let volume = |b: &ops::Body| b.clearly_encloses_volume().unwrap_or(false) || b.mass_properties(ACCURACY).is_ok_and(|m| m.volume > 0.0);
    if volume(&made) || !volume(&before.0) { Ok(Body(made)) } else { Err(ops::Error::NotSolid.into()) }
}

/// The solid a file describes (a STEP file's, or an ACIS solid's read as one), and whether it has the
/// very faces, edges and corners the file gives it. The kernel joins what the file's numbers leave a
/// little apart as it builds the solid, and that can take an edge away or add one. Then it can't say
/// any more which face of the file is which, and `ops::Body::from_record`, which has to, refuses the
/// solid. Nothing here asks for it, so such a solid is taken too, if it is closed.
pub(crate) fn from_record(record: &rec::brep::Brep) -> Result<(Body, bool)> {
    let refused = match ops::Body::from_record(record, false) {
        Ok((b, _)) => return Ok((Body(b), true)),
        Err(e @ ops::Error::Unsupported(_)) => e,
        Err(e) => return Err(e.into()),
    };
    let made = ops::session::run("brep::to_kernel_body", |k| match to_kernel_body(k, record, false) {
        Ok(b) => Ok(Some(b)),
        Err(Unsupported::Kernel(e)) => Err(e),
        Err(_) => Ok(None),
    })?;
    let made = ops::Body::new(made.ok_or(refused)?);
    // A face that can't be mended can be left out, and there is a hole in its place.
    if record.regions.iter().skip(1).any(|r| !r.void) && !made.is_manifold_solid()? {
        return Err(err("its faces don't close"));
    }
    Ok((Body(made), false))
}

/// Round the edges nearest to `edges` (points on them) with `radius`.
pub fn fillet(body: &Body, edges: &[Vec3], radius: f64) -> Result<Body> {
    let pts = edges.iter().map(|p| point(*p, "an edge point")).collect::<Result<Vec<_>>>()?;
    let radius = finite(radius, "the radius")?;
    if pts.is_empty() || !positive(radius) {
        return Err(err("select edges and give a positive radius"));
    }
    blend(body, &pts, radius, ops::Blend::Round)
}

/// Bevel the edges nearest to `edges` (points on them) by `distance` on both faces.
pub fn chamfer(body: &Body, edges: &[Vec3], distance: f64) -> Result<Body> {
    let pts = edges.iter().map(|p| point(*p, "an edge point")).collect::<Result<Vec<_>>>()?;
    let distance = finite(distance, "the distance")?;
    if pts.is_empty() || !positive(distance) {
        return Err(err("select edges and give a positive distance"));
    }
    blend(body, &pts, distance, ops::Blend::Chamfer)
}

/// Hollow a body: walls `thickness` thick inside it, the faces nearest to `open` removed.
pub fn shell(body: &Body, open: &[Vec3], thickness: f64) -> Result<Body> {
    let pts = open.iter().map(|p| point(*p, "a face point")).collect::<Result<Vec<_>>>()?;
    let thickness = finite(thickness, "the thickness")?;
    if !positive(thickness) {
        return Err(err("the shell thickness must be positive"));
    }
    solid_by_solid(body, &pts, Picked::Faces, true, |solid, open| {
        let work = solid.0.copy()?;
        let (_, order) = work.to_record()?;
        let faces = nearest_faces(&work, &order, open)?;
        // The kernel's positive thickness grows the body outward; a shell's walls go inside it.
        ops::shell(&work, &order, &faces, -thickness)?;
        enclosing(solid, work)
    })
}

/// The faces of `body` nearest the points `at` moved `distance` along their outward normals
/// (negative: into the solid), the faces around them stretched or trimmed to meet (PRESSPULL on
/// a face, SOLIDEDIT Face Offset).
pub fn offset_faces(body: &Body, at: &[Vec3], distance: f64) -> Result<Body> {
    let pts = at.iter().map(|p| point(*p, "a face point")).collect::<Result<Vec<_>>>()?;
    let distance = finite(distance, "the distance")?;
    if pts.is_empty() {
        return Err(err("pick a face"));
    }
    if distance.abs() <= 1e-9 {
        return Err(err("the distance must not be 0"));
    }
    solid_by_solid(body, &pts, Picked::Faces, false, |solid, at| {
        let work = solid.0.copy()?;
        let (_, order) = work.to_record()?;
        let faces = nearest_faces(&work, &order, at)?;
        match ops::offset_faces(&work, &order, &faces, distance) {
            Ok(()) => enclosing(solid, work),
            Err(ops::Error::NoRoom) => Err(err("the face can't go that far in: there is not enough solid behind it")),
            Err(e) => Err(e.into()),
        }
    })
}

// ---- reading a body ----

/// What [`Body::encode`] writes first: the format and its version, then solidcore's binary
/// `.smb` contents.
const MAGIC: &[u8; 8] = b"DCSMB001";

/// Largest encoded body accepted from a file.
const MAX_ENCODED: usize = 256 << 20;

/// A body's record, the record order and its display mesh (for drawings).
pub(crate) struct Meshed {
    pub body: ops::Body,
    pub order: ops::Order,
    pub mesh: solidcore_tess::Mesh,
    pub refused: usize,
    pub chord: f64,
}

impl Body {
    fn copy(&self) -> Result<Body> {
        Ok(Body(self.0.copy()?))
    }

    /// The volume of its solids together. One turned inside out counts as less than nothing.
    fn volume(&self) -> Result<f64> {
        Ok(self.0.volume(ACCURACY)?)
    }

    /// Its volume, and how much that may be off: by the kernel's accuracy, and by what its tolerance lets
    /// the faces be off.
    fn measured(&self) -> Result<(f64, f64)> {
        let m = self.0.mass_properties(ACCURACY)?;
        Ok((m.volume, 1e-6 * m.volume.abs() + self.0.tolerance()? * m.area))
    }

    /// The body in solidcore's exact binary format (`.smb`) behind DraftCraft's 8-byte header:
    /// what DraftCraft saves.
    pub fn encode(&self) -> Result<Vec<u8>> {
        let smb = self.to_smb()?;
        let mut out = Vec::with_capacity(smb.len() + MAGIC.len());
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&smb);
        Ok(out)
    }

    /// A body from [`Body::encode`]'s bytes. The bytes come from a file: they are checked, and a
    /// body that doesn't decode is an error, never a panic.
    pub fn decode(bytes: &[u8]) -> Result<Body> {
        let smb = bytes.strip_prefix(MAGIC.as_slice()).ok_or_else(|| err("not a DraftCraft solid (unknown format)"))?;
        Body::from_smb(smb)
    }

    /// The body as a `.smb` file's contents: solidcore's own binary form, exact and without a
    /// unit.
    pub fn to_smb(&self) -> Result<Vec<u8>> {
        // Read back once and written again: the form a decoded body writes, so a solid that is
        // opened and saved again keeps its bytes.
        Ok(ops::Body::from_smb(self.0.to_smb(false)?, false)?.to_smb(false)?)
    }

    /// A body from a `.smb` file's contents (binary). The bytes come from a file: they are
    /// checked, and a body that doesn't decode is an error, never a panic.
    pub fn from_smb(smb: &[u8]) -> Result<Body> {
        if smb.is_empty() || smb.len() > MAX_ENCODED {
            return Err(err("the solid's data is empty or too large"));
        }
        let b = ops::Body::from_smb(smb.to_vec(), false)?;
        let [faces, ..] = b.counts()?;
        if faces == 0 {
            return Err(err("the solid's data has no faces"));
        }
        Ok(Body(b))
    }

    /// The body moved by `m` (row-major, `world = m * p`, as `draftcraft_geom::Mat4`): rotations,
    /// translations, reflections and scaling.
    pub fn transformed(&self, m: &Mat4) -> Result<Body> {
        // The kernel's matrix is the transpose: rows the images of the axes, row 3 the
        // translation (`p' = p·A + t`).
        let mut k = [[0.0; 4]; 4];
        for (i, row) in m.m.iter().enumerate() {
            for (j, v) in row.iter().enumerate() {
                if let Some(cell) = k.get_mut(j).and_then(|col| col.get_mut(i)) {
                    *cell = *v;
                }
            }
        }
        let b = self.0.copy()?;
        b.transform(&k)?;
        Ok(Body(b))
    }

    /// The bounding box.
    pub fn bounds(&self) -> Result<(Vec3, Vec3)> {
        let (lo, hi) = self.0.bounds()?;
        Ok((from_arr(lo), from_arr(hi)))
    }

    /// The body's size: the diagonal of its bounding box (0 when it can't be measured).
    pub fn size(&self) -> f64 {
        self.bounds().map(|(lo, hi)| (hi - lo).len()).ok().filter(|s| s.is_finite()).unwrap_or(0.0)
    }

    pub fn face_count(&self) -> usize {
        self.0.counts().map(|c| c[0]).unwrap_or(0)
    }

    pub fn edge_count(&self) -> usize {
        self.0.counts().map(|c| c[1]).unwrap_or(0)
    }

    /// Volume, surface area, centroid, bounding box and moments of inertia.
    pub fn mass(&self) -> Result<Mass> {
        let m = self.0.mass_properties(ACCURACY)?;
        let (min, max) = self.bounds()?;
        Ok(Mass {
            volume: m.volume,
            area: m.area,
            centroid: from_arr(m.centroid),
            min,
            max,
            moments: from_arr(m.moments),
            products: from_arr(m.products),
        })
    }

    /// The record, its order and the display mesh at chord `tol` (0: 1/1000 of the size).
    pub(crate) fn meshed(&self, tol: f64) -> Result<Meshed> {
        let size = self.size().max(1e-6);
        let chord = if tol.is_finite() && tol > 0.0 { tol } else { (size * 1e-3).max(1e-6) };
        // The record is read from a copy: reading it gives the body's faces their UV trims,
        // which would change what the body saves as.
        let body = self.0.copy()?;
        let (record, order) = body.to_record()?;
        let (plan, _) = solidcore_tess::plan(&record, &solidcore_tess::MeshTolerance::display(chord), size)
            .map_err(|e| err(format!("the solid can't be drawn ({e})")))?;
        let (mesh, refused) = plan.evaluate();
        Ok(Meshed { body, order, mesh, refused: refused.len(), chord })
    }

    /// Edges and triangles to draw it, to a chord tolerance of `tol` (0: 1/1000 of its size).
    pub fn display(&self, tol: f64) -> Result<Display> {
        let m = self.meshed(tol)?.mesh;
        let wires = m
            .edges
            .iter()
            .enumerate()
            .filter(|(i, _)| m.edge_visible(*i) && !is_seam(&m, *i))
            .map(|(_, e)| e.iter().map(|p| from_rec(*p)).collect())
            .collect();
        Ok(Display { wires, positions: m.positions.into_iter().map(from_rec).collect(), triangles: m.triangles, tri_face: m.tri_face })
    }

    /// Whether the two bodies touch or overlap (INTERFERE).
    pub fn meets(&self, other: &Body) -> Result<bool> {
        let tol = (self.size().max(other.size()) * 1e-9).max(1e-9);
        Ok(self.0.meets(&other.0, tol)?)
    }

    /// How many separate solids the body is made of.
    pub fn solid_count(&self) -> Result<usize> {
        Ok(self.0.solid_count()?)
    }

    /// Whether `p` is inside the body (on its boundary counts as inside).
    pub fn contains(&self, p: Vec3) -> bool {
        matches!(self.0.classify_point(arr(p)), Ok(ops::PointClass::Inside | ops::PointClass::OnBoundary))
    }

    /// Whether `p` is inside the solid and not on its boundary (within the kernel's tolerance).
    pub fn strictly_contains(&self, p: Vec3) -> bool {
        matches!(self.0.classify_point(arr(p)), Ok(ops::PointClass::Inside))
    }
}

/// Whether mesh edge `i` is a seam: a closed face (a cylinder's side) meeting itself. Seams are
/// not drawn.
pub(crate) fn is_seam(m: &solidcore_tess::Mesh, i: usize) -> bool {
    m.seams.get(i).copied().unwrap_or(false) || m.edge_faces.get(i).is_some_and(|f| f.len() == 1 || f.windows(2).all(|w| w.first() == w.get(1)))
}

/// A record segment as ours, for lines and arcs (others: `None`).
pub(crate) fn from_seg2(s: &rec::Seg2) -> Option<Seg> {
    match *s {
        rec::Seg2::Line { a, b } => Some(Seg::Line { a: Vec2::new(a.x, a.y), b: Vec2::new(b.x, b.y) }),
        rec::Seg2::Arc { center, radius, start, sweep } => Some(Seg::Arc { center: Vec2::new(center.x, center.y), radius, start, sweep }),
        _ => None,
    }
}
