//! SWEEP and LOFT: profiles carried along a 3D path, and solids through cross sections, over
//! the kernel's `sweep_placed`, `loft` and `loft_to_point`.
//!
//! Paths and sections are [`Curve3`]: lines, arcs and NURBS curves in world coordinates. A
//! profile is a [`Profile`] on a [`Frame`]; the caller decides where it sits (SWEEP's alignment
//! moves it to the path's start, square to the path, before calling [`sweep`]).

use draftcraft_geom::Vec3;
use solidcore_ops as ops;

use crate::body::{Body, Frame, Profile, Result, SolidError, arr, unit};

/// Most curves in one path or one loft section.
pub const MAX_CURVES: usize = 10_000;
/// Most cross sections of one loft.
pub const MAX_SECTIONS: usize = 1_000;
/// Most control points of one NURBS curve.
pub const MAX_POLES: usize = 100_000;
/// Highest NURBS degree accepted.
pub const MAX_DEGREE: usize = 25;

fn err(m: impl Into<String>) -> SolidError {
    SolidError(m.into())
}

/// A piece of a 3D path or loft section, in world coordinates.
#[derive(Clone, Debug, PartialEq)]
pub enum Curve3 {
    Line {
        a: Vec3,
        b: Vec3,
    },
    /// Counter-clockwise about `axis` (unit) from angle `start` to `end` (radians, 0 < end - start
    /// <= 2 pi), angle 0 along `reference` (unit, square to `axis`).
    Arc {
        center: Vec3,
        axis: Vec3,
        reference: Vec3,
        radius: f64,
        start: f64,
        end: f64,
    },
    /// Control points with weights (`w` > 0) and a clamped knot vector of `points + degree + 1`.
    Nurbs {
        degree: usize,
        points: Vec<(Vec3, f64)>,
        knots: Vec<f64>,
    },
}

fn fin(v: f64) -> bool {
    v.is_finite() && v.abs() < crate::body::MAX_SIZE
}

fn fin3(p: Vec3) -> bool {
    fin(p.x) && fin(p.y) && fin(p.z)
}

impl Curve3 {
    /// The point where it starts.
    pub fn start(&self) -> Vec3 {
        match self {
            Curve3::Line { a, .. } => *a,
            Curve3::Arc { center, axis, reference, radius, start, .. } => arc_point(*center, *axis, *reference, *radius, *start),
            Curve3::Nurbs { points, .. } => points.first().map_or(Vec3::ZERO, |p| p.0),
        }
    }
    /// The point where it ends.
    pub fn end(&self) -> Vec3 {
        match self {
            Curve3::Line { b, .. } => *b,
            Curve3::Arc { center, axis, reference, radius, end, .. } => arc_point(*center, *axis, *reference, *radius, *end),
            Curve3::Nurbs { points, .. } => points.last().map_or(Vec3::ZERO, |p| p.0),
        }
    }
    /// Its direction where it starts (unit), if it has one.
    pub fn start_tangent(&self) -> Option<Vec3> {
        match self {
            Curve3::Line { a, b } => unit(*b - *a),
            Curve3::Arc { center, axis, reference, radius, start, .. } => {
                let p = arc_point(*center, *axis, *reference, *radius, *start);
                unit(axis.cross(p - *center))
            }
            Curve3::Nurbs { points, .. } => points.iter().skip(1).find_map(|q| unit(q.0 - points.first().map_or(q.0, |p| p.0))),
        }
    }

    /// The same curve run the other way.
    pub fn reversed(&self) -> Curve3 {
        match self {
            Curve3::Line { a, b } => Curve3::Line { a: *b, b: *a },
            // About the reversed axis the angles run the other way: angle t there is angle -t here.
            Curve3::Arc { center, axis, reference, radius, start, end } => {
                Curve3::Arc { center: *center, axis: -*axis, reference: *reference, radius: *radius, start: -*end, end: -*start }
            }
            Curve3::Nurbs { degree, points, knots } => {
                let (lo, hi) = (knots.first().copied().unwrap_or(0.0), knots.last().copied().unwrap_or(1.0));
                Curve3::Nurbs {
                    degree: *degree,
                    points: points.iter().rev().copied().collect(),
                    knots: knots.iter().rev().map(|k| lo + hi - k).collect(),
                }
            }
        }
    }
    /// The curve moved by `by`.
    pub fn moved(&self, by: Vec3) -> Curve3 {
        match self {
            Curve3::Line { a, b } => Curve3::Line { a: *a + by, b: *b + by },
            Curve3::Arc { center, axis, reference, radius, start, end } => {
                Curve3::Arc { center: *center + by, axis: *axis, reference: *reference, radius: *radius, start: *start, end: *end }
            }
            Curve3::Nurbs { degree, points, knots } => {
                Curve3::Nurbs { degree: *degree, points: points.iter().map(|(p, w)| (*p + by, *w)).collect(), knots: knots.clone() }
            }
        }
    }

    fn check(&self) -> Result<()> {
        match self {
            Curve3::Line { a, b } => {
                if !(fin3(*a) && fin3(*b)) || (*b - *a).len() <= 1e-9 {
                    return Err(err("a line of the path has no length or a point out of range"));
                }
            }
            Curve3::Arc { center, axis, reference, radius, start, end } => {
                let ok = fin3(*center)
                    && fin3(*axis)
                    && fin3(*reference)
                    && fin(*radius)
                    && *radius > 1e-9
                    && start.is_finite()
                    && end.is_finite()
                    && *end - *start > 1e-12
                    && *end - *start <= std::f64::consts::TAU + 1e-9;
                if !ok {
                    return Err(err("an arc of the path has no radius, no sweep or a value out of range"));
                }
            }
            Curve3::Nurbs { degree, points, knots } => {
                let ok = (1..=MAX_DEGREE).contains(degree)
                    && points.len() > *degree
                    && points.len() <= MAX_POLES
                    && knots.len() == points.len().saturating_add(*degree).saturating_add(1)
                    && points.iter().all(|(p, w)| fin3(*p) && w.is_finite() && *w > 0.0)
                    && knots.iter().all(|k| k.is_finite())
                    && knots.windows(2).all(|w| w.first() <= w.get(1));
                if !ok {
                    return Err(err("a spline of the path is not a valid curve"));
                }
            }
        }
        Ok(())
    }

    fn to_kernel(&self) -> Result<ops::sweep::Curve> {
        self.check()?;
        Ok(match self {
            Curve3::Line { a, b } => ops::sweep::Curve::Line { start: arr(*a), end: arr(*b) },
            Curve3::Arc { center, axis, reference, radius, start, end } => {
                let axis = unit(*axis).ok_or_else(|| err("an arc of the path has no axis"))?;
                // The reference made square to the axis, as the kernel requires.
                let reference = unit(*reference - axis * reference.dot(axis)).ok_or_else(|| err("an arc of the path has no start direction"))?;
                ops::sweep::Curve::Arc { center: arr(*center), axis: arr(axis), reference: arr(reference), radius: *radius, start: *start, end: *end }
            }
            Curve3::Nurbs { degree, points, knots } => ops::sweep::Curve::Nurbs {
                degree: *degree,
                points: points.iter().map(|(p, w)| [p.x * w, p.y * w, p.z * w, *w]).collect(),
                knots: knots.clone(),
            },
        })
    }
}

fn arc_point(center: Vec3, axis: Vec3, reference: Vec3, radius: f64, angle: f64) -> Vec3 {
    let (Some(n), Some(x)) = (unit(axis), unit(reference)) else { return center };
    let y = n.cross(x);
    center + x * (radius * angle.cos()) + y * (radius * angle.sin())
}

fn kernel_curves(cs: &[Curve3], what: &str) -> Result<Vec<ops::sweep::Curve>> {
    if cs.is_empty() || cs.len() > MAX_CURVES {
        return Err(err(format!("{what} must have 1 to {MAX_CURVES} curves")));
    }
    cs.iter().map(Curve3::to_kernel).collect()
}

/// A kernel failure of a sweep or loft, in words for the user.
fn swept_error(e: ops::Error) -> SolidError {
    match e {
        ops::Error::PathGap { .. } => err("the path is not connected: its pieces must meet end to end"),
        ops::Error::PathUndecided { .. } => err("the solid modeler could not follow this path exactly; try a path of lines and arcs, or a spline"),
        ops::Error::SectionPastCorner { .. } => {
            err("the profile is too large for a bend of the path: it would fold over itself (make the profile smaller or the bends wider)")
        }
        other => other.into(),
    }
}

/// How SWEEP carries the profile along the path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Carry {
    /// Turning with the path, keeping its attitude to the path's direction (AutoCAD's
    /// Alignment Yes).
    Follow,
    /// Moving along the path without turning (AutoCAD's Alignment No).
    Translate,
}

/// The loops of `profile` on `frame` as the kernel's curves: the outer loop first.
fn placed_loops(frame: &Frame, profile: &Profile) -> Result<Vec<Vec<ops::sweep::Curve>>> {
    let plane = frame.plane()?;
    let one = |segs: &[crate::body::Seg]| -> Result<Vec<ops::sweep::Curve>> {
        segs.iter()
            .map(|s| {
                ops::sweep::Curve::from_seg2(&s.to_rec_pub()?, &plane).ok_or_else(|| err("a profile segment can't be placed (an arc of no sweep?)"))
            })
            .collect()
    };
    let mut out = vec![one(&profile.outer)?];
    for h in &profile.holes {
        out.push(one(h)?);
    }
    Ok(out)
}

/// `profile`, lying on `frame` where the path starts, swept along `path`: a closed solid, its
/// holes swept and taken away.
pub fn sweep(frame: &Frame, profile: &Profile, path: &[Curve3], carry: Carry) -> Result<Body> {
    let loops = placed_loops(frame, profile)?;
    let path = kernel_curves(path, "a path")?;
    let how = match carry {
        Carry::Follow => ops::sweep::SweepFrame::Follow,
        Carry::Translate => ops::sweep::SweepFrame::Translate,
    };
    let mut it = loops.into_iter();
    let outer = it.next().ok_or_else(|| err("the profile has no boundary"))?;
    let (mut body, _, _) = ops::sweep::sweep_placed(&outer, &path, how, true).map_err(swept_error)?;
    for hole in it {
        let (cut, _, _) = ops::sweep::sweep_placed(&hole, &path, how, true).map_err(swept_error)?;
        body = ops::boolean::boolean(body, cut, ops::BooleanOp::Subtract)?.ok_or_else(|| err("the holes leave no solid"))?;
    }
    Ok(Body(body))
}

/// `profile`, lying on `frame`, extruded along `direction` (an oblique extrusion: AutoCAD's
/// EXTRUDE Direction): the profile moves without turning, its sides parallel to `direction`.
pub fn extrude_along(frame: &Frame, profile: &Profile, direction: Vec3) -> Result<Body> {
    if !direction.is_finite() {
        return Err(err("the direction must be finite"));
    }
    let n = unit(frame.normal()).ok_or_else(|| err("the plane needs a normal direction"))?;
    let len = direction.len();
    // Along the plane (or of no length) the profile would sweep no volume.
    if len <= 1e-9 || direction.dot(n).abs() <= 1e-6 * len {
        return Err(err("the direction must leave the profile's plane (it can't lie in the plane or have no length)"));
    }
    let at = frame.to_world(profile_center(profile));
    sweep(frame, profile, &[Curve3::Line { a: at, b: at + direction }], Carry::Translate)
}

/// A loft cross section: one closed loop of curves, in order, end to end.
pub type Section = Vec<Curve3>;

/// A solid through `sections`, in order: ruled (straight between sections) or smooth.
pub fn loft(sections: &[Section], ruled: bool) -> Result<Body> {
    if sections.len() < 2 || sections.len() > MAX_SECTIONS {
        return Err(err(format!("a loft needs 2 to {MAX_SECTIONS} cross sections")));
    }
    let sections = lined_up(sections);
    let ks = sections.iter().map(|s| kernel_curves(s, "a cross section")).collect::<Result<Vec<_>>>()?;
    // Smooth: cubic across the sections where there are enough of them.
    let degree = if ruled { 1 } else { u32::try_from(sections.len().saturating_sub(1)).unwrap_or(3).clamp(1, 3) };
    Ok(Body(ops::sweep::loft(&ks, degree, true).map_err(swept_error)?))
}

/// `v` with its part along `n` (unit) taken away, as a unit vector.
fn flat(v: Vec3, n: Vec3) -> Option<Vec3> {
    unit(v - n * v.dot(n))
}

/// A section's centre and the normal of its plane: the mean and Newell's normal of its curves'
/// starts, with the quarter points of arcs and the control points of splines.
fn centre_and_normal(sec: &Section) -> Option<(Vec3, Vec3)> {
    let mut pts = Vec::new();
    for c in sec {
        match c {
            Curve3::Line { a, .. } => pts.push(*a),
            Curve3::Arc { center, axis, reference, radius, start, end } => {
                for k in 0..4 {
                    let t = *start + (*end - *start) * f64::from(k) / 4.0;
                    pts.push(arc_point(*center, *axis, *reference, *radius, t));
                }
            }
            Curve3::Nurbs { points, .. } => pts.extend(points.iter().map(|p| p.0)),
        }
    }
    let first = *pts.first()?;
    let count = pts.len() as f64;
    let centre = pts.iter().fold(Vec3::ZERO, |acc, p| acc + *p) * (1.0 / count);
    let mut n = Vec3::ZERO;
    for (p, q) in pts.iter().zip(pts.iter().skip(1).chain(std::iter::once(&first))) {
        n = n + (*p - centre).cross(*q - centre);
    }
    Some((centre, unit(n)?))
}

/// One arc going the whole way round: a circle, which can start anywhere.
fn whole_circle(sec: &Section) -> bool {
    matches!(sec.as_slice(), [Curve3::Arc { start, end, .. }] if (end - start - std::f64::consts::TAU).abs() < 1e-9)
}

/// `sec` started as near as it can, in angle about its centre, to where `other` starts. A whole
/// circle is cut into one arc for each of `other`'s curves, at the angles where they start, so
/// each corner meets the circle at its own angle; any other section starts at the start of its
/// curve nearest `other`'s start. `None` leaves it as it is.
fn started_like(sec: &Section, other: &Section) -> Option<Section> {
    let (oc, _) = centre_and_normal(other)?;
    let (c, n) = centre_and_normal(sec)?;
    let want = flat(other.first()?.start() - oc, n)?;
    if let [Curve3::Arc { center, axis, reference, radius, .. }] = sec.as_slice()
        && whole_circle(sec)
    {
        let ax = unit(*axis)?;
        let x = flat(*reference, ax)?;
        let y = ax.cross(x);
        let angle = |v: Vec3| flat(v, ax).map(|w| w.dot(y).atan2(w.dot(x)));
        let t0 = angle(want)?;
        // The other section's starts as angles after `t0`, going round the circle's way.
        let mut cuts = Vec::with_capacity(other.len());
        for cv in other {
            let t = angle(cv.start() - oc)?;
            cuts.push(t0 + (t - t0).rem_euclid(std::f64::consts::TAU));
        }
        let rising = cuts.windows(2).all(|w| matches!(w, [a, b] if b - a > 1e-9));
        if !rising || cuts.len() > MAX_CURVES {
            // Running the other way round, or two starts at one angle: one arc from the start.
            cuts = vec![t0];
        }
        cuts.push(t0 + std::f64::consts::TAU);
        let arc = |w: &[f64]| match w {
            [a, b] => Some(Curve3::Arc { center: *center, axis: *axis, reference: *reference, radius: *radius, start: *a, end: *b }),
            _ => None,
        };
        return Some(cuts.windows(2).filter_map(arc).collect());
    }
    let best = sec.iter().enumerate().filter_map(|(i, cv)| Some((i, flat(cv.start() - c, n)?.dot(want)))).max_by(|a, b| a.1.total_cmp(&b.1))?.0;
    let mut out = sec.clone();
    out.rotate_left(best);
    Some(out)
}

/// The sections started where they line up: the kernel joins their pieces in order, from each
/// one's start, so starts far apart around the outlines twist the loft into a waist. A circle
/// takes the start of its neighbour (the first takes the second's, when that is not a circle
/// too); any other section starts at its curve nearest the start of the one before.
fn lined_up(sections: &[Section]) -> Vec<Section> {
    let mut out: Vec<Section> = Vec::with_capacity(sections.len());
    for sec in sections {
        let next = match out.last() {
            Some(prev) => started_like(sec, prev),
            None => match sections.get(1) {
                Some(second) if whole_circle(sec) && !whole_circle(second) => started_like(sec, second),
                _ => None,
            },
        };
        out.push(next.unwrap_or_else(|| sec.clone()));
    }
    out
}

/// A solid from one cross section to a point off its plane (a pyramid or a cone).
pub fn loft_to_point(section: &Section, apex: Vec3) -> Result<Body> {
    if !fin3(apex) {
        return Err(err("the point must be finite and in range"));
    }
    let k = kernel_curves(section, "a cross section")?;
    Ok(Body(ops::sweep::loft_to_point(&k, arr(apex)).map_err(swept_error)?))
}

/// The loops of a profile on a frame as world curves: what a planar object is as a loft section.
pub fn profile_section(frame: &Frame, profile: &Profile) -> Result<Section> {
    if !profile.holes.is_empty() {
        return Err(err("a cross section with holes can't be lofted"));
    }
    let n = frame.normal();
    let mut out = Vec::new();
    for s in &profile.outer {
        out.push(match *s {
            crate::body::Seg::Line { a, b } => Curve3::Line { a: frame.to_world(a), b: frame.to_world(b) },
            crate::body::Seg::Arc { center, radius, start, sweep } => {
                // A negative sweep runs clockwise: the same arc about the reversed normal.
                let (axis, x, y) = if sweep >= 0.0 { (n, frame.x, frame.y) } else { (-n, frame.x, -frame.y) };
                let (a0, span) = if sweep >= 0.0 { (start, sweep) } else { (-start, -sweep) };
                let reference = unit(x * a0.cos() + y * a0.sin()).ok_or_else(|| err("a profile arc has no direction"))?;
                Curve3::Arc { center: frame.to_world(center), axis, reference, radius, start: 0.0, end: span }
            }
        });
    }
    Ok(out)
}

/// The centre of a profile's outer boundary (the mean of its segments' ends and arc middles),
/// in the plane's coordinates: SWEEP's default base point.
pub fn profile_center(profile: &Profile) -> draftcraft_geom::Vec2 {
    let mut sum = draftcraft_geom::Vec2::ZERO;
    let mut n = 0.0;
    for s in &profile.outer {
        match *s {
            crate::body::Seg::Line { a, .. } => {
                sum += a;
                n += 1.0;
            }
            crate::body::Seg::Arc { center, .. } => {
                sum += center;
                n += 1.0;
            }
        }
    }
    if n > 0.0 { sum * (1.0 / n) } else { sum }
}

/// The frame SWEEP lays the profile on: through `at`, square to `tangent`, its x axis as near
/// the profile's own x as the new plane allows (so a profile drawn in plan keeps its turn).
pub fn frame_square_to(at: Vec3, tangent: Vec3, own: &Frame) -> Result<Frame> {
    let n = unit(tangent).ok_or_else(|| err("the path has no direction where it starts"))?;
    let seeds = [own.x, own.y, Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 1.0, 0.0)];
    let x = seeds.iter().find_map(|s| unit(*s - n * s.dot(n))).ok_or_else(|| err("the path has no direction where it starts"))?;
    Ok(Frame { origin: at, x, y: n.cross(x) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::body::Seg;
    use draftcraft_geom::Vec2;
    use std::f64::consts::{PI, TAU};

    fn disc(r: f64) -> Profile {
        Profile { outer: vec![Seg::Arc { center: Vec2::ZERO, radius: r, start: 0.0, sweep: TAU }], holes: Vec::new() }
    }
    fn square(h: f64) -> Profile {
        let p = [Vec2::new(-h, -h), Vec2::new(h, -h), Vec2::new(h, h), Vec2::new(-h, h)];
        Profile { outer: (0..4).map(|i| Seg::Line { a: p[i], b: p[(i + 1) % 4] }).collect(), holes: Vec::new() }
    }
    fn vol(b: &Body) -> f64 {
        b.mass().map(|m| m.volume).unwrap_or(f64::NAN)
    }
    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() <= 1e-6 * b.abs().max(1.0)
    }

    #[test]
    fn a_disc_swept_along_a_line_is_a_cylinder() {
        let path = [Curve3::Line { a: Vec3::ZERO, b: Vec3::new(0.0, 0.0, 50.0) }];
        let f = frame_square_to(Vec3::ZERO, Vec3::Z, &Frame::xy(0.0)).unwrap_or(Frame::xy(0.0));
        let b = sweep(&f, &disc(5.0), &path, Carry::Follow);
        assert!(b.is_ok(), "{:?}", b.as_ref().err());
        let v = b.map(|b| vol(&b)).unwrap_or(f64::NAN);
        assert!(near(v, PI * 25.0 * 50.0), "{v}");
    }

    #[test]
    fn a_disc_swept_along_a_quarter_arc_is_a_quarter_torus() {
        // A quarter circle of radius 40 in the XZ plane, starting at (40, 0, 0) going up.
        let path = [Curve3::Arc { center: Vec3::ZERO, axis: Vec3::new(0.0, -1.0, 0.0), reference: Vec3::X, radius: 40.0, start: 0.0, end: PI / 2.0 }];
        let start = path[0].start();
        let t = path[0].start_tangent().unwrap_or(Vec3::Z);
        assert!((start - Vec3::new(40.0, 0.0, 0.0)).len() < 1e-9 && (t - Vec3::Z).len() < 1e-9, "{start:?} {t:?}");
        let f = frame_square_to(start, t, &Frame::xy(0.0)).unwrap_or(Frame::xy(0.0));
        let v = sweep(&f, &disc(5.0), &path, Carry::Follow).map(|b| vol(&b));
        // Pappus: area x path length of the centroid.
        assert!(v.as_ref().is_ok_and(|v| near(*v, PI * 25.0 * (PI / 2.0 * 40.0))), "{v:?}");
    }

    #[test]
    fn a_square_with_a_hole_sweeps_to_a_tube() {
        let mut p = square(10.0);
        p.holes.push(disc(4.0).outer);
        let path = [Curve3::Line { a: Vec3::ZERO, b: Vec3::new(0.0, 0.0, 30.0) }];
        let f = frame_square_to(Vec3::ZERO, Vec3::Z, &Frame::xy(0.0)).unwrap_or(Frame::xy(0.0));
        let v = sweep(&f, &p, &path, Carry::Follow).map(|b| vol(&b));
        assert!(v.as_ref().is_ok_and(|v| near(*v, (400.0 - PI * 16.0) * 30.0)), "{v:?}");
    }

    #[test]
    fn a_ruled_loft_between_equal_squares_is_a_box() {
        let s0 = profile_section(&Frame::xy(0.0), &square(10.0)).unwrap_or_default();
        let s1 = profile_section(&Frame::xy(25.0), &square(10.0)).unwrap_or_default();
        let v = loft(&[s0, s1], true).map(|b| vol(&b));
        assert!(v.as_ref().is_ok_and(|v| near(*v, 400.0 * 25.0)), "{v:?}");
    }

    #[test]
    fn a_ruled_loft_between_circles_is_a_frustum() {
        let s0 = profile_section(&Frame::xy(0.0), &disc(10.0)).unwrap_or_default();
        let s1 = profile_section(&Frame::xy(30.0), &disc(5.0)).unwrap_or_default();
        let v = loft(&[s0, s1], true).map(|b| vol(&b));
        let want = PI * 30.0 / 3.0 * (100.0 + 50.0 + 25.0);
        assert!(v.as_ref().is_ok_and(|v| (v - want).abs() < 1e-3 * want), "{v:?} want {want}");
    }

    #[test]
    fn a_smooth_loft_through_three_circles_is_a_solid() {
        let ss: Vec<Section> =
            [(0.0, 10.0), (20.0, 6.0), (40.0, 10.0)].iter().map(|&(z, r)| profile_section(&Frame::xy(z), &disc(r)).unwrap_or_default()).collect();
        let b = loft(&ss, false);
        assert!(
            b.as_ref().is_ok_and(|b| {
                let v = vol(b);
                v > PI * 36.0 * 40.0 && v < PI * 100.0 * 40.0
            }),
            "{:?}",
            b.as_ref().err()
        );
    }

    #[test]
    fn a_loft_to_a_point_from_a_circle_is_a_cone() {
        let s = profile_section(&Frame::xy(0.0), &disc(10.0)).unwrap_or_default();
        let v = loft_to_point(&s, Vec3::new(0.0, 0.0, 30.0)).map(|b| vol(&b));
        assert!(v.as_ref().is_ok_and(|v| near(*v, PI * 100.0 * 30.0 / 3.0)), "{v:?}");
    }

    #[test]
    fn a_reversed_curve_runs_end_to_start() {
        let cs = [
            Curve3::Line { a: Vec3::ZERO, b: Vec3::new(1.0, 2.0, 3.0) },
            Curve3::Arc { center: Vec3::new(1.0, 1.0, 1.0), axis: Vec3::new(0.0, -1.0, 0.0), reference: Vec3::X, radius: 4.0, start: 0.3, end: 2.0 },
            Curve3::Nurbs {
                degree: 2,
                points: vec![(Vec3::ZERO, 1.0), (Vec3::new(1.0, 1.0, 0.0), 1.0), (Vec3::new(2.0, 0.0, 5.0), 1.0)],
                knots: vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
            },
        ];
        for c in &cs {
            let r = c.reversed();
            assert!((r.start() - c.end()).len() < 1e-9 && (r.end() - c.start()).len() < 1e-9, "{c:?}");
            let m = c.moved(Vec3::new(5.0, 0.0, 0.0));
            assert!((m.start() - c.start() - Vec3::new(5.0, 0.0, 0.0)).len() < 1e-9, "{c:?}");
        }
    }

    #[test]
    fn hostile_paths_and_sections_are_errors() {
        let f = Frame::xy(0.0);
        let nan = Curve3::Line { a: Vec3::ZERO, b: Vec3::new(f64::NAN, 0.0, 1.0) };
        assert!(sweep(&f, &disc(1.0), &[nan], Carry::Follow).is_err());
        assert!(sweep(&f, &disc(1.0), &[], Carry::Follow).is_err());
        let zero = Curve3::Line { a: Vec3::ZERO, b: Vec3::ZERO };
        assert!(sweep(&f, &disc(1.0), &[zero], Carry::Follow).is_err());
        let bad = Curve3::Nurbs { degree: 3, points: vec![(Vec3::ZERO, 1.0); 2], knots: vec![0.0; 6] };
        assert!(sweep(&f, &disc(1.0), &[bad], Carry::Follow).is_err());
        let heavy = Curve3::Nurbs { degree: 99, points: vec![(Vec3::ZERO, 1.0); 200], knots: vec![0.0; 300] };
        assert!(sweep(&f, &disc(1.0), &[heavy], Carry::Follow).is_err());
        assert!(loft(&[], false).is_err());
        let one = profile_section(&f, &disc(1.0)).unwrap_or_default();
        assert!(loft(std::slice::from_ref(&one), false).is_err());
        assert!(loft_to_point(&one, Vec3::new(0.0, 0.0, f64::INFINITY)).is_err());
        assert!(loft_to_point(&one, Vec3::ZERO).is_err(), "an apex on the section's plane");
        // A path that doubles back on itself, with a profile larger than its bend.
        let tight = [Curve3::Arc { center: Vec3::ZERO, axis: Vec3::new(0.0, -1.0, 0.0), reference: Vec3::X, radius: 1.0, start: 0.0, end: PI }];
        let ff = frame_square_to(tight[0].start(), tight[0].start_tangent().unwrap_or(Vec3::Z), &f).unwrap_or(f);
        assert!(sweep(&ff, &disc(5.0), &tight, Carry::Follow).is_err());
    }
}
