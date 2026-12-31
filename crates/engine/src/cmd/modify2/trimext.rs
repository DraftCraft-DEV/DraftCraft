use draftcraft_geom::{Circle, line_circle, line_line_infinite};

use super::{Ellipse, EntityKind, Line, Result, Segment, TAU, Vec2, Vec3, ccw_sweep, curve_edits, curves, intersect_ext, norm_angle, other, v3};
use crate::cmd::modify::{ON_CUT, Trimmed};

// =====================================================================================
// TRIM / EXTEND for ellipses, splines, rays and xlines
// =====================================================================================

pub(super) fn ellipse_of(e: &draftcraft_doc::Ellipse) -> Ellipse {
    Ellipse { center: e.center.xy(), major: e.major.xy(), ratio: e.ratio, start: e.start, end: e.end }
}

pub(super) fn ellipse_kind(e: &Ellipse) -> EntityKind {
    EntityKind::Ellipse(draftcraft_doc::Ellipse { center: v3(e.center), major: v3(e.major), ratio: e.ratio, start: e.start, end: e.end })
}

/// Intersections of a sampled curve `eval(t)` (parameters `ts`) with the cutting segments,
/// as curve parameters refined by bisection on the exact curve.
fn hits_on(eval: &dyn Fn(f64) -> Vec2, ts: &[f64], cut: &[Segment]) -> Vec<f64> {
    let mut out = Vec::new();
    for w in ts.windows(2) {
        let (Some(t0), Some(t1)) = (w.first().copied(), w.get(1).copied()) else { continue };
        let (a, b) = (eval(t0), eval(t1));
        let sg = Segment::Line(Line::new(a, b));
        for c in cut {
            for x in intersect_ext(&sg, c, false) {
                let f = Line::new(a, b).param_of(x).clamp(0.0, 1.0);
                out.push(refine_hit(eval, c, t0, t1, t0 + (t1 - t0) * f));
            }
        }
    }
    out
}

/// Signed side of `p` relative to a cutting segment (line side, or inside/outside an arc's circle).
fn side_of(c: &Segment, p: Vec2) -> f64 {
    match c {
        Segment::Line(l) => l.side(p) / l.len().max(1e-300),
        Segment::Arc { arc, .. } => p.dist(arc.center) - arc.radius,
    }
}

fn refine_hit(eval: &dyn Fn(f64) -> Vec2, c: &Segment, t0: f64, t1: f64, guess: f64) -> f64 {
    let (mut a, mut b) = (t0, t1);
    let (mut fa, fb) = (side_of(c, eval(a)), side_of(c, eval(b)));
    if !(fa.is_finite() && fb.is_finite()) || fa * fb > 0.0 {
        return guess;
    }
    for _ in 0..60 {
        let m = (a + b) / 2.0;
        let fm = side_of(c, eval(m));
        if fa * fm <= 0.0 {
            b = m;
        } else {
            a = m;
            fa = fm;
        }
    }
    (a + b) / 2.0
}

fn ellipse_samples(ge: &Ellipse) -> Vec<f64> {
    let n = 720usize;
    let sw = ge.sweep();
    (0..=n).map(|i| ge.start + sw * i as f64 / n as f64).collect()
}

/// A ray or xline as the line it lies on: its base and its unit direction. Neither is trusted (a
/// DXF or DWG file can hold anything): one that is not finite, or a direction of no length, gives
/// no line to cut.
fn axis(rl: &draftcraft_doc::RayLine) -> Result<(Vec2, Vec2)> {
    let (base, dir) = (rl.base.xy(), rl.dir.xy().normalized());
    if base.is_finite() && dir.is_finite() && dir.len2() > 0.0 { Ok((base, dir)) } else { Err(other("The ray or xline has no direction.")) }
}

/// Where the cutting edges cross the line through `base` along the unit vector `dir`, as distances
/// from `base` along `dir` (negative: behind it), in order. Solved on the infinite line with
/// everything measured from `base`, not on a long segment of it: a point 1e8 away puts the
/// crossings ~1e-8 off, and far from the origin the line's own direction would be rounded.
fn crossings_along(base: Vec2, dir: Vec2, cut: &[Segment]) -> Vec<f64> {
    // As the segment tests of `intersect_ext`: a crossing at the very end of a segment counts.
    const TOL: f64 = 1e-9;
    let from_base = |p: Vec2| p - base;
    let axis = Line::new(Vec2::ZERO, dir);
    let mut out = Vec::new();
    for c in cut {
        match c {
            Segment::Line(l) => {
                if let Some((_, t, u)) = line_line_infinite(Vec2::ZERO, dir, from_base(l.a), from_base(l.b))
                    && (-TOL..=1.0 + TOL).contains(&u)
                {
                    out.push(t);
                }
            }
            Segment::Arc { arc, .. } => {
                let centre = from_base(arc.center);
                out.extend(
                    line_circle(&axis, &Circle::new(centre, arc.radius))
                        .into_iter()
                        .filter(|(p, _)| arc.contains_angle(centre.angle_to(*p)))
                        .map(|(_, t)| t),
                );
            }
        }
    }
    out.retain(|t| t.is_finite());
    out.sort_by(f64::total_cmp);
    out
}

/// How near its base a crossing is the ray's own end, which no edge there cuts or extends.
const AT_BASE: f64 = 1e-9;

/// Trim objects that modify.rs does not handle itself (ellipses, splines, rays and xlines).
pub(crate) fn trim_other(k: &EntityKind, cut: &[Segment], pick: Vec2) -> Result<Trimmed> {
    let none = || other("Object does not intersect a cutting edge.");
    match k {
        EntityKind::Ellipse(e) => {
            let ge = ellipse_of(e);
            let full = Ellipse { start: 0.0, end: TAU, ..ge };
            let eval = |t: f64| full.at_param(t);
            let params: Vec<f64> = hits_on(&eval, &ellipse_samples(&ge), cut).into_iter().map(norm_angle).collect();
            if ge.is_full() {
                let mut ps = params;
                ps.sort_by(f64::total_cmp);
                ps.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
                if ps.len() < 2 {
                    return Err(other("Ellipse must intersect cutting edges at two or more points."));
                }
                let tp = full.param_of(pick);
                let n = ps.len();
                for i in 0..n {
                    let (Some(a0), Some(a1)) = (ps.get(i).copied(), ps.get((i + 1) % n).copied()) else { continue };
                    if draftcraft_geom::angle_in_sweep(tp, a0, a1) {
                        return Ok(Trimmed {
                            pieces: vec![ellipse_kind(&Ellipse { start: a1, end: a0, ..ge })],
                            removed: Some(ellipse_kind(&Ellipse { start: a0, end: a1, ..ge })),
                        });
                    }
                }
                return Err(none());
            }
            let sweep = ge.sweep();
            let rel = |t: f64| norm_angle(t - ge.start);
            let mut ts: Vec<f64> = params.into_iter().map(rel).filter(|t| *t > 1e-9 && *t < sweep - 1e-9).collect();
            ts.sort_by(f64::total_cmp);
            let tp = rel(full.param_of(pick)).min(sweep);
            let lo = ts.iter().copied().filter(|t| *t < tp).fold(0.0, f64::max);
            let hi = ts.iter().copied().filter(|t| *t > tp).fold(sweep, f64::min);
            if lo == 0.0 && hi == sweep {
                return Err(none());
            }
            let mut v = Vec::new();
            if lo > 0.0 {
                v.push(ellipse_kind(&Ellipse { end: norm_angle(ge.start + lo), ..ge }));
            }
            if hi < sweep {
                v.push(ellipse_kind(&Ellipse { start: norm_angle(ge.start + hi), ..ge }));
            }
            let removed = ellipse_kind(&Ellipse { start: norm_angle(ge.start + lo), end: norm_angle(ge.start + hi), ..ge });
            Ok(Trimmed { pieces: v, removed: Some(removed) })
        }
        EntityKind::Spline(sp) => {
            if !sp.is_valid() {
                return Err(other("Invalid spline."));
            }
            let (lo_d, hi_d) = sp.domain();
            let n = 512;
            let params: Vec<f64> = (0..=n).map(|i| lo_d + (hi_d - lo_d) * i as f64 / n as f64).collect();
            let eval = |t: f64| sp.eval(t);
            let mut ts: Vec<f64> =
                hits_on(&eval, &params, cut).into_iter().filter(|t| *t > lo_d + 1e-9 * (hi_d - lo_d) && *t < hi_d - 1e-9 * (hi_d - lo_d)).collect();
            ts.sort_by(f64::total_cmp);
            ts.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
            let tp = curves::spline_param_of(sp, pick);
            if sp.closed {
                return curve_edits::trim_closed_spline(sp, &ts, tp);
            }
            let lo = ts.iter().copied().filter(|t| *t < tp).fold(lo_d, f64::max);
            let hi = ts.iter().copied().filter(|t| *t > tp).fold(hi_d, f64::min);
            if lo == lo_d && hi == hi_d {
                return Err(none());
            }
            let mut v = Vec::new();
            if lo > lo_d
                && let Some(a) = curves::sub_spline(sp, lo_d, lo)
            {
                v.push(EntityKind::Spline(a));
            }
            if hi < hi_d
                && let Some(b) = curves::sub_spline(sp, hi, hi_d)
            {
                v.push(EntityKind::Spline(b));
            }
            Ok(Trimmed { pieces: v, removed: curves::sub_spline(sp, lo, hi).map(EntityKind::Spline) })
        }
        EntityKind::Ray(rl) | EntityKind::XLine(rl) => {
            // As in AutoCAD: of a ray, the piece with its base becomes a line and the piece that
            // runs on stays a ray; of an xline, both pieces are rays.
            let xline = matches!(k, EntityKind::XLine(_));
            let (base, dir) = axis(rl)?;
            let mut ts = crossings_along(base, dir, cut);
            if !xline {
                ts.retain(|t| *t > AT_BASE);
            }
            let tp = (pick - base).dot(dir);
            if ts.iter().any(|t| (*t - tp).abs() <= ON_CUT) {
                return Err(other("The pick is on the cut: nothing to trim."));
            }
            let (lo, hi) = (ts.iter().copied().rfind(|t| *t < tp), ts.iter().copied().find(|t| *t > tp));
            if lo.is_none() && hi.is_none() {
                return Err(none());
            }
            let at = |t: f64| (base + dir * t).to3(rl.base.z);
            let ray = |t: f64, d: Vec2| EntityKind::Ray(draftcraft_doc::RayLine { base: at(t), dir: d.to3(0.0) });
            let mut v = Vec::new();
            match lo {
                Some(t) if xline => v.push(ray(t, -dir)),
                Some(t) => v.push(EntityKind::Line(draftcraft_doc::Line { a: rl.base, b: at(t) })),
                None => {}
            }
            if let Some(t) = hi {
                v.push(ray(t, dir));
            }
            let piece = |a: Vec3, b: Vec3| EntityKind::Line(draftcraft_doc::Line { a, b });
            let removed = match (lo, hi) {
                (Some(a), Some(b)) => Some(piece(at(a), at(b))),
                (Some(a), None) => Some(ray(a, dir)),
                (None, Some(b)) if xline => Some(ray(b, -dir)),
                (None, Some(b)) => Some(piece(rl.base, at(b))),
                (None, None) => None,
            };
            Ok(Trimmed { pieces: v, removed })
        }
        _ => Err(other("Cannot trim that object.")),
    }
}

/// Extend objects that modify.rs does not handle itself (elliptical arcs, open splines and rays).
pub(crate) fn extend_other(k: &EntityKind, cut: &[Segment], pick: Vec2) -> Result<EntityKind> {
    match k {
        EntityKind::Ellipse(e) => {
            let ge = ellipse_of(e);
            if ge.is_full() {
                return Err(other("Cannot extend a closed ellipse."));
            }
            let full = Ellipse { start: 0.0, end: TAU, ..ge };
            let from_end = pick.dist(ge.at_param(ge.end)) < pick.dist(ge.at_param(ge.start));
            let eval = |t: f64| full.at_param(t);
            let hits: Vec<f64> = hits_on(&eval, &ellipse_samples(&full), cut)
                .into_iter()
                .map(norm_angle)
                .filter(|t| !draftcraft_geom::angle_in_sweep(*t, ge.start, ge.end))
                .collect();
            let t = if from_end {
                hits.iter().copied().min_by(|x, y| ccw_sweep(ge.end, *x).total_cmp(&ccw_sweep(ge.end, *y)))
            } else {
                hits.iter().copied().min_by(|x, y| ccw_sweep(*x, ge.start).total_cmp(&ccw_sweep(*y, ge.start)))
            };
            let t = t.ok_or_else(|| other("Object does not intersect an edge."))?;
            Ok(ellipse_kind(&if from_end { Ellipse { end: t, ..ge } } else { Ellipse { start: t, ..ge } }))
        }
        EntityKind::Spline(sp) => curve_edits::extend_spline(sp, cut, pick),
        EntityKind::Ray(rl) => {
            // A ray's one end is its base: EXTEND runs it back to the nearest boundary behind it.
            let (base, dir) = axis(rl)?;
            let t =
                crossings_along(base, dir, cut).into_iter().rfind(|t| *t < -AT_BASE).ok_or_else(|| other("Object does not intersect an edge."))?;
            Ok(EntityKind::Ray(draftcraft_doc::RayLine { base: (base + dir * t).to3(rl.base.z), dir: rl.dir }))
        }
        EntityKind::XLine(_) => Err(other("An xline has no end to extend.")),
        _ => Err(other("Cannot extend that object.")),
    }
}
