//! B-spline edges that are lines, circles or ellipses, written as ACIS's exact curves.
//!
//! The kernel hands some edges over as B-splines that are really conics: a circle the loft or a
//! tapered extrusion runs round (rational, its weights `√2/2`), the corner of two fillets (an
//! ellipse's quarter), a straight side of a loft section raised to degree 2, or the curve where a
//! plane cuts a cylinder (a cubic fitted to the ellipse, a few millionths off it). ShapeManager
//! refuses such a solid with error 75004 or 75005 when they are written as `intcurve`s (AutoCAD
//! 2027, checked on DraftCraft's own drawings), and loads it when they are written as the
//! straight-curve or ellipse-curve they are, as AutoCAD writes them itself. So an edge's
//! B-spline that keeps to a line or a plane's ellipse within a millionth of its size becomes one.

use std::f64::consts::{PI, TAU};

use solidcore_step::geom::{BSplineCurve, P3};

use super::pcurve::{curve_point, spline_point};
use super::write::ACurve;

/// Samples taken on each span of the B-spline, and the fewest and most in all.
const PER_SPAN: usize = 8;
const MIN_SAMPLES: usize = 32;
const MAX_SAMPLES: usize = 1024;
/// How near the exact curve must hold every sample, as a share of the edge's size.
const SHARE: f64 = 1e-6;
/// The least such distance, in drawing units.
const FLOOR: f64 = 1e-9;

fn sub(a: P3, b: P3) -> P3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn add(a: P3, b: P3) -> P3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn scale(a: P3, s: f64) -> P3 {
    [a[0] * s, a[1] * s, a[2] * s]
}
fn dot(a: P3, b: P3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: P3, b: P3) -> P3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn norm(a: P3) -> f64 {
    dot(a, a).sqrt()
}
fn unit(a: P3) -> Option<P3> {
    let n = norm(a);
    (n > 1e-300 && n.is_finite()).then(|| scale(a, 1.0 / n))
}

/// The straight-curve or ellipse-curve `b` is, running as `b` does; `None` when it is neither
/// (or can't be sampled), and the writer keeps the B-spline.
pub(super) fn exact(b: &BSplineCurve) -> Option<ACurve> {
    let (t0, t1) = (*b.knots.first()?, *b.knots.last()?);
    if !(t0.is_finite() && t1.is_finite() && t1 > t0) {
        return None;
    }
    let n = b.knots.len().saturating_sub(1).saturating_mul(PER_SPAN).clamp(MIN_SAMPLES, MAX_SAMPLES);
    let pts: Vec<P3> = (0..=n).map(|i| spline_point(b, t0 + (t1 - t0) * i as f64 / n as f64)).collect::<Option<_>>()?;
    if pts.iter().flatten().any(|x| !x.is_finite()) {
        return None;
    }
    let first = *pts.first()?;
    let size = pts.iter().map(|p| norm(sub(*p, first))).fold(0.0, f64::max);
    if !(size > 0.0 && size.is_finite()) {
        return None;
    }
    let tol = (size * SHARE).max(FLOOR);
    line(&pts, tol).or_else(|| ellipse(&pts, size, tol))
}

/// The line through `pts`, run from the first to the last, if they keep to it in order.
fn line(pts: &[P3], tol: f64) -> Option<ACurve> {
    let (first, last) = (*pts.first()?, *pts.last()?);
    let dir = unit(sub(last, first))?;
    let mut along = f64::NEG_INFINITY;
    for p in pts {
        let d = sub(*p, first);
        let t = dot(d, dir);
        if norm(sub(d, scale(dir, t))) > tol || t < along - tol {
            return None;
        }
        along = t;
    }
    Some(ACurve::Straight { root: first, dir })
}

/// The ellipse (or circle) through `pts`, its parameter growing as they run, if they lie on one.
fn ellipse(pts: &[P3], size: f64, tol: f64) -> Option<ACurve> {
    let count = pts.len() as f64;
    let c = scale(pts.iter().fold([0.0; 3], |a, p| add(a, *p)), 1.0 / count);
    // The plane: the turn of the points about their centroid.
    let turn = pts.windows(2).fold([0.0; 3], |a, w| match w {
        [p, q] => add(a, cross(sub(*p, c), sub(*q, c))),
        _ => a,
    });
    let n = unit(turn)?;
    if pts.iter().any(|p| dot(sub(*p, c), n).abs() > tol) {
        return None;
    }
    let first = *pts.first()?;
    let d0 = sub(first, c);
    let e1 = unit(sub(d0, scale(n, dot(d0, n))))?;
    let e2 = cross(n, e1);
    // The conic A x² + B xy + C y² + D x + E y = 1 nearest the points (least squares), in the
    // plane's coordinates over the edge's size. The centroid is inside it, so the 1 is right.
    let mut m = [[0.0f64; 5]; 5];
    let mut v = [0.0f64; 5];
    for p in pts {
        let d = sub(*p, c);
        let (x, y) = (dot(d, e1) / size, dot(d, e2) / size);
        let r = [x * x, x * y, y * y, x, y];
        for (i, ri) in r.iter().enumerate() {
            if let Some(row) = m.get_mut(i) {
                for (j, rj) in r.iter().enumerate() {
                    if let Some(cell) = row.get_mut(j) {
                        *cell += ri * rj;
                    }
                }
            }
            if let Some(vi) = v.get_mut(i) {
                *vi += ri;
            }
        }
    }
    let [a, b, cc, dd, ee] = solve5(m, v)?;
    let det = 4.0 * a * cc - b * b;
    let least = 1e-12 * (a * a + cc * cc + b * b);
    if det.is_nan() || least.is_nan() || det <= least {
        return None;
    }
    let (xc, yc) = ((b * ee - 2.0 * cc * dd) / det, (b * dd - 2.0 * a * ee) / det);
    let k = 1.0 - (a * xc * xc + b * xc * yc + cc * yc * yc + dd * xc + ee * yc);
    let theta = 0.5 * b.atan2(a - cc);
    let (sn, cs) = theta.sin_cos();
    let l1 = a * cs * cs + b * cs * sn + cc * sn * sn;
    let l2 = a * sn * sn - b * cs * sn + cc * cs * cs;
    let (r1, r2) = ((k / l1).sqrt() * size, (k / l2).sqrt() * size);
    if !(r1 > 0.0 && r2 > 0.0 && r1.is_finite() && r2.is_finite()) {
        return None;
    }
    let ax1 = add(scale(e1, cs), scale(e2, sn));
    let ax2 = add(scale(e1, -sn), scale(e2, cs));
    let (major, mut minor_r, mut major_r) = if r1 >= r2 { (ax1, r2, r1) } else { (ax2, r1, r2) };
    // A circle the fit leaves a hair off round is written round (ratio 1): the reader takes an
    // ellipse of ratio 0.999999999 on a cone for a spline and finds no pcurve of it there.
    if major_r - minor_r <= tol {
        let r = 0.5 * (major_r + minor_r);
        (minor_r, major_r) = (r, r);
    }
    let center = add(c, add(scale(e1, xc * size), scale(e2, yc * size)));
    let make = |normal: P3| ACurve::Ellipse { center, normal, major: scale(major, major_r), ratio: minor_r / major_r };
    let fit = make(n);
    // Its parameter at each point, and whether it grows along them.
    let ts: Vec<f64> = pts.iter().map(|p| fit.param(*p)).collect();
    let steps: Vec<f64> = ts.windows(2).filter_map(|w| if let [s, t] = w { Some(wrap(t - s)) } else { None }).collect();
    let total: f64 = steps.iter().sum();
    if !(total.abs() > 0.0 && total.abs() <= TAU + 1e-9) || steps.iter().any(|s| s * total < 0.0) {
        return None;
    }
    let curve = if total > 0.0 { fit } else { make(scale(n, -1.0)) };
    for p in pts {
        let q = curve_point(&curve, curve.param(*p))?;
        if norm(sub(q, *p)) > tol {
            return None;
        }
    }
    Some(curve)
}

/// An angle step brought into (-π, π].
fn wrap(d: f64) -> f64 {
    let mut d = d % TAU;
    if d > PI {
        d -= TAU;
    } else if d <= -PI {
        d += TAU;
    }
    d
}

/// `m x = v` by Gaussian elimination with partial pivoting; `None` when `m` is singular.
fn solve5(mut m: [[f64; 5]; 5], mut v: [f64; 5]) -> Option<[f64; 5]> {
    let scale_of = m.iter().flatten().fold(0.0f64, |a, x| a.max(x.abs()));
    if !(scale_of > 0.0 && scale_of.is_finite()) {
        return None;
    }
    for col in 0..5 {
        let pivot = (col..5).max_by(|&i, &j| {
            let at = |r: usize| m.get(r).and_then(|row| row.get(col)).map_or(0.0, |x| x.abs());
            at(i).total_cmp(&at(j))
        })?;
        m.swap(col, pivot);
        v.swap(col, pivot);
        let p = *m.get(col)?.get(col)?;
        if p.abs() <= 1e-14 * scale_of {
            return None;
        }
        let prow = *m.get(col)?;
        let pv = *v.get(col)?;
        for r in 0..5 {
            if r == col {
                continue;
            }
            let f = m.get(r)?.get(col)? / p;
            if f == 0.0 {
                continue;
            }
            let row = m.get_mut(r)?;
            for (cell, pc) in row.iter_mut().zip(prow.iter()) {
                *cell -= f * pc;
            }
            *v.get_mut(r)? -= f * pv;
        }
    }
    let mut x = [0.0; 5];
    for (i, xi) in x.iter_mut().enumerate() {
        *xi = v.get(i)? / m.get(i)?.get(i)?;
    }
    x.iter().all(|a| a.is_finite()).then_some(x)
}

#[cfg(test)]
mod tests {
    use super::*;
    use solidcore_step::geom::{CurveForm, KnotSpec, Logical};

    fn spline(degree: usize, points: Vec<P3>, weights: Option<Vec<f64>>, knots: Vec<f64>, multiplicities: Vec<usize>) -> BSplineCurve {
        BSplineCurve {
            degree,
            points,
            weights,
            knots,
            multiplicities,
            form: CurveForm::Unspecified,
            closed: Logical::Unknown,
            self_intersect: Logical::Unknown,
            knot_spec: KnotSpec::Unspecified,
        }
    }

    /// A whole circle of radius 20 about (0, 350, 0) in z = 0, as four rational quarters.
    fn circle() -> BSplineCurve {
        let h = std::f64::consts::FRAC_1_SQRT_2;
        let (cx, cy, r) = (0.0, 350.0, 20.0);
        let pts = [(1.0, 0.0), (1.0, 1.0), (0.0, 1.0), (-1.0, 1.0), (-1.0, 0.0), (-1.0, -1.0), (0.0, -1.0), (1.0, -1.0), (1.0, 0.0)];
        spline(
            2,
            pts.iter().map(|(x, y)| [cx + r * x, cy + r * y, 0.0]).collect(),
            Some(vec![1.0, h, 1.0, h, 1.0, h, 1.0, h, 1.0]),
            vec![0.0, 0.25, 0.5, 0.75, 1.0],
            vec![3, 2, 2, 2, 3],
        )
    }

    #[test]
    fn a_rational_circle_becomes_an_ellipse_curve_running_its_way() {
        let Some(ACurve::Ellipse { center, normal, major, ratio }) = exact(&circle()) else { panic!("not an ellipse") };
        assert!(norm(sub(center, [0.0, 350.0, 0.0])) < 1e-9, "{center:?}");
        assert!((norm(major) - 20.0).abs() < 1e-9 && ratio == 1.0, "{ratio}");
        // Counter-clockwise seen from +z, as the spline runs.
        assert!(normal[2] > 0.999, "{normal:?}");
    }

    #[test]
    fn the_same_circle_run_backwards_turns_its_normal() {
        let mut b = circle();
        b.points.reverse();
        let Some(ACurve::Ellipse { normal, .. }) = exact(&b) else { panic!("not an ellipse") };
        assert!(normal[2] < -0.999, "{normal:?}");
    }

    #[test]
    fn a_fillet_corner_conic_becomes_an_ellipse() {
        // One rational quadratic span with unequal legs: a quarter of an ellipse.
        let b = spline(
            2,
            vec![[100.0, 550.0, 32.0], [100.0, 550.0, 40.0], [92.0, 558.0, 40.0]],
            Some(vec![1.0, std::f64::consts::FRAC_1_SQRT_2, 1.0]),
            vec![0.0, 1.0],
            vec![3, 3],
        );
        let Some(ACurve::Ellipse { ratio, major, .. }) = exact(&b) else { panic!("not an ellipse") };
        assert!(ratio < 0.99 && ratio > 0.5, "{ratio}");
        assert!((norm(major) - 8.0 * 2f64.sqrt()).abs() < 1e-6, "{}", norm(major));
    }

    #[test]
    fn a_straight_degree_two_spline_becomes_a_line() {
        let b = spline(2, vec![[470.0, 380.0, 60.0], [450.0, 380.0, 60.0], [430.0, 380.0, 60.0]], None, vec![3.0, 4.0], vec![3, 3]);
        let Some(ACurve::Straight { root, dir }) = exact(&b) else { panic!("not a line") };
        assert_eq!(root, [470.0, 380.0, 60.0]);
        assert!((dir[0] + 1.0).abs() < 1e-12);
    }

    #[test]
    fn a_helix_and_a_wavy_spline_stay_splines() {
        let helix: Vec<P3> = (0..12)
            .map(|i| {
                let a = i as f64 * 0.6;
                [10.0 * a.cos(), 10.0 * a.sin(), 3.0 * a]
            })
            .collect();
        let n = helix.len();
        let knots: Vec<f64> = (0..=(n - 3)).map(|i| i as f64).collect();
        let mut mults = vec![1; knots.len()];
        if let Some(f) = mults.first_mut() {
            *f = 4;
        }
        if let Some(l) = mults.last_mut() {
            *l = 4;
        }
        assert!(exact(&spline(3, helix, None, knots.clone(), mults.clone())).is_none());
        let wavy: Vec<P3> = (0..12).map(|i| [i as f64, if i % 2 == 0 { 0.0 } else { 3.0 }, 0.0]).collect();
        assert!(exact(&spline(3, wavy, None, knots, mults)).is_none());
    }

    #[test]
    fn hostile_splines_are_refused_not_panicked_on() {
        let nan = spline(2, vec![[f64::NAN; 3]; 3], None, vec![0.0, 1.0], vec![3, 3]);
        assert!(exact(&nan).is_none());
        let short = spline(3, vec![[0.0; 3]; 2], None, vec![0.0, 1.0], vec![4, 4]);
        assert!(exact(&short).is_none());
        let point = spline(2, vec![[1.0, 1.0, 1.0]; 3], None, vec![0.0, 1.0], vec![3, 3]);
        assert!(exact(&point).is_none());
    }
}
