//! A spline as the pieces a solid's profile is made of: lines, cubic Béziers and conic arcs.
//! Splines up to degree 3 without weights and conics (ellipses included) are these exactly;
//! others are followed by cubics as closely as asked.

use crate::nurbs::{H, elevate_bezier};
use crate::{Spline, Vec2};

/// One piece of a curve, from its start to its end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CurvePiece {
    Line {
        a: Vec2,
        b: Vec2,
    },
    /// A cubic Bézier.
    Cubic {
        p0: Vec2,
        p1: Vec2,
        p2: Vec2,
        p3: Vec2,
    },
    /// A rational quadratic Bézier from `a` to `b` with the end tangents meeting at `apex`, of
    /// weight `w` (end weights 1): an arc of a conic.
    Conic {
        a: Vec2,
        apex: Vec2,
        b: Vec2,
        w: f64,
    },
}

/// Most pieces one spline is made into.
const MAX_PIECES: usize = 20_000;
/// Most times one Bézier piece is halved to follow it with cubics.
const MAX_HALVINGS: usize = 12;

/// The point a homogeneous one stands for; `None` without a usable weight.
fn point(h: H) -> Option<Vec2> {
    let p = h.0 / h.1;
    (h.1.is_finite() && h.1 > 0.0 && p.is_finite()).then_some(p)
}

fn mid(a: H, b: H) -> H {
    ((a.0 + b.0) * 0.5, (a.1 + b.1) * 0.5)
}

/// A homogeneous Bézier piece cut in half.
fn halves(p: &[H]) -> (Vec<H>, Vec<H>) {
    let mut row = p.to_vec();
    let (mut left, mut right) = (Vec::with_capacity(p.len()), Vec::with_capacity(p.len()));
    while let (Some(first), Some(last)) = (row.first(), row.last()) {
        left.push(*first);
        right.push(*last);
        row = row.windows(2).filter_map(|w| Some(mid(*w.first()?, *w.get(1)?))).collect();
    }
    right.reverse();
    (left, right)
}

fn eval(p: &[H], t: f64) -> Option<Vec2> {
    let mut row = p.to_vec();
    while row.len() > 1 {
        row = row
            .windows(2)
            .filter_map(|w| {
                let (a, b) = (*w.first()?, *w.get(1)?);
                Some((a.0 * (1.0 - t) + b.0 * t, a.1 * (1.0 - t) + b.1 * t))
            })
            .collect();
    }
    point(*row.first()?)
}

impl CurvePiece {
    pub fn start(&self) -> Vec2 {
        match *self {
            CurvePiece::Line { a, .. } | CurvePiece::Conic { a, .. } => a,
            CurvePiece::Cubic { p0, .. } => p0,
        }
    }
    pub fn end(&self) -> Vec2 {
        match *self {
            CurvePiece::Line { b, .. } | CurvePiece::Conic { b, .. } => b,
            CurvePiece::Cubic { p3, .. } => p3,
        }
    }
    fn homogeneous(&self) -> Vec<H> {
        match *self {
            CurvePiece::Line { a, b } => vec![(a, 1.0), (b, 1.0)],
            CurvePiece::Cubic { p0, p1, p2, p3 } => [p0, p1, p2, p3].map(|p| (p, 1.0)).to_vec(),
            CurvePiece::Conic { a, apex, b, w } => vec![(a, 1.0), (apex * w, w), (b, 1.0)],
        }
    }
    /// The point at `t` in [0, 1].
    pub fn at(&self, t: f64) -> Vec2 {
        eval(&self.homogeneous(), t).unwrap_or_else(|| self.start())
    }
    /// The piece moved by `by`.
    pub fn moved(&self, by: Vec2) -> CurvePiece {
        match *self {
            CurvePiece::Line { a, b } => CurvePiece::Line { a: a + by, b: b + by },
            CurvePiece::Cubic { p0, p1, p2, p3 } => CurvePiece::Cubic { p0: p0 + by, p1: p1 + by, p2: p2 + by, p3: p3 + by },
            CurvePiece::Conic { a, apex, b, w } => CurvePiece::Conic { a: a + by, apex: apex + by, b: b + by, w },
        }
    }
}

/// A homogeneous Bézier piece as one of ours, when it is one exactly.
fn exact(h: &[H]) -> Option<CurvePiece> {
    let ps = h.iter().map(|x| point(*x)).collect::<Option<Vec<Vec2>>>()?;
    let (a, b) = (*ps.first()?, *ps.last()?);
    let size = ps.iter().map(|p| p.dist(a)).fold(0.0, f64::max);
    let along = b - a;
    // Control points in order along the chord make a straight piece, whatever their weights.
    let onward = ps.windows(2).all(|w| w.first().zip(w.get(1)).is_some_and(|(p, q)| (*q - *p).dot(along) >= 0.0));
    if along.len() > 0.0 && onward && ps.iter().all(|p| along.cross(*p - a).abs() <= 1e-12 * size * along.len()) {
        return Some(CurvePiece::Line { a, b });
    }
    let w0 = h.first()?.1;
    if h.len() <= 4 && h.iter().all(|x| (x.1 - w0).abs() <= 1e-12 * w0) {
        let mut c: Vec<H> = ps.iter().map(|p| (*p, 1.0)).collect();
        while c.len() < 4 {
            c = elevate_bezier(&c);
        }
        let [p0, p1, p2, p3] = c.as_slice() else { return None };
        return Some(CurvePiece::Cubic { p0: p0.0, p1: p1.0, p2: p2.0, p3: p3.0 });
    }
    if let ([h0, h1, h2], [_, apex, _]) = (h, ps.as_slice()) {
        let w = h1.1 / (h0.1 * h2.1).sqrt();
        return (w.is_finite() && w > 0.0).then_some(CurvePiece::Conic { a, apex: *apex, b, w });
    }
    None
}

/// Cubics along a homogeneous Bézier piece, within `tol` of it, with its directions at their ends.
fn follow(h: &[H], tol: f64, depth: usize, out: &mut Vec<CurvePiece>) -> Option<()> {
    if out.len() >= MAX_PIECES {
        return None;
    }
    let n = h.len().checked_sub(1).filter(|n| *n > 0)?;
    let (first, second, before, last) = (*h.first()?, *h.get(1)?, *h.get(n - 1)?, *h.last()?);
    let (a, b) = (point(first)?, point(last)?);
    // A Bézier's end derivatives, a third of them along to the cubic's inner control points.
    let k = n as f64 / 3.0;
    let c = CurvePiece::Cubic {
        p0: a,
        p1: a + (point(second)? - a) * (second.1 / first.1 * k),
        p2: b + (point(before)? - b) * (before.1 / last.1 * k),
        p3: b,
    };
    let near = [0.25, 0.5, 0.75].iter().all(|t| eval(h, *t).is_some_and(|p| p.dist(c.at(*t)) <= tol));
    if near || depth == 0 {
        out.push(c);
        return Some(());
    }
    let (l, r) = halves(h);
    follow(&l, tol, depth - 1, out)?;
    follow(&r, tol, depth - 1, out)
}

impl Spline {
    /// The curve as lines, cubics and conic arcs end to end: exact for a spline of degree 3 or
    /// less without weights and for a conic, within `tol` otherwise. `None` for a curve that is
    /// not valid or has too many pieces.
    pub fn curve_pieces(&self, tol: f64) -> Option<Vec<CurvePiece>> {
        let (pieces, _) = self.bezier_pieces()?;
        let mut out: Vec<CurvePiece> = Vec::with_capacity(pieces.len());
        for h in &pieces {
            // Control points all in one place: a repeated point, no curve.
            let start = point(*h.first()?)?;
            if h.iter().all(|x| point(*x).is_some_and(|p| p.near(start, 1e-12 * (1.0 + start.len())))) {
                continue;
            }
            match exact(h) {
                Some(c) => out.push(c),
                None => follow(h, tol, MAX_HALVINGS, &mut out)?,
            }
            if out.len() > MAX_PIECES {
                return None;
            }
        }
        (!out.is_empty()).then_some(out)
    }

    /// A closed curve's pieces, all the way round: each starts where the one before ends, the
    /// first where the last ends, and there are at least two. `None` for a curve whose ends are
    /// apart and that is not marked closed.
    pub fn closed_pieces(&self, tol: f64) -> Option<Vec<CurvePiece>> {
        let mut out = self.curve_pieces(tol)?;
        let (start, end) = (out.first()?.start(), out.last()?.end());
        let gap = start.dist(end);
        let snug = 1e-9 * (1.0 + start.len().max(end.len()));
        if gap > snug {
            if !self.closed {
                return None;
            }
            out.push(CurvePiece::Line { a: end, b: start });
        }
        if let [one] = out.as_slice() {
            let (l, r) = halves(&one.homogeneous());
            out = vec![exact(&l)?, exact(&r)?];
        }
        // Ends that are the same point to rounding are made the same.
        let mut at = start;
        let last = out.len().saturating_sub(1);
        for (i, c) in out.iter_mut().enumerate() {
            let (a, b) = (at, if i == last { start } else { c.end() });
            match c {
                CurvePiece::Line { a: p, b: q } | CurvePiece::Conic { a: p, b: q, .. } | CurvePiece::Cubic { p0: p, p3: q, .. } => {
                    *p = a;
                    *q = b;
                }
            }
            at = b;
        }
        Some(out)
    }
}

/// Most pairs of sides [`crosses_itself`] tests.
const MAX_PAIRS: usize = 1 << 25;

/// Whether the closed polygon through `pts` crosses itself (sides that only touch don't count).
/// `None` for one with too many sides one above the other to tell in good time.
pub fn crosses_itself(pts: &[Vec2]) -> Option<bool> {
    let n = pts.len();
    // The sides, each from left to right, in the order they begin along X.
    let mut sides: Vec<(Vec2, Vec2)> = (0..n)
        .filter_map(|i| Some((*pts.get(i)?, *pts.get((i + 1) % n)?)))
        .filter(|(a, b)| a.is_finite() && b.is_finite() && a != b)
        .map(|(a, b)| if a.x <= b.x { (a, b) } else { (b, a) })
        .collect();
    sides.sort_by(|p, q| p.0.x.total_cmp(&q.0.x));
    let mut open: Vec<(Vec2, Vec2)> = Vec::new();
    let mut pairs = 0usize;
    for (a, b) in sides {
        open.retain(|(_, end)| end.x >= a.x);
        pairs = pairs.saturating_add(open.len());
        if pairs > MAX_PAIRS {
            return None;
        }
        let apart = |o: Vec2, d: Vec2, p: Vec2, q: Vec2| d.cross(p - o) * d.cross(q - o) < 0.0;
        if open.iter().any(|(c, d)| apart(a, b - a, *c, *d) && apart(*c, *d - *c, a, b)) {
            return Some(true);
        }
        open.push((a, b));
    }
    Some(false)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::panic)]
    use super::*;
    use crate::{Ellipse, FitOptions, TAU};

    /// Every piece starts where the one before ends, and they lie on the curve.
    fn runs_round(s: &Spline, ps: &[CurvePiece], tol: f64) {
        assert!(ps.len() >= 2);
        for (p, q) in ps.iter().zip(ps.iter().cycle().skip(1)) {
            assert_eq!(p.end(), q.start());
        }
        let line = s.tessellate(1e-6);
        for t in [0.0, 0.2, 0.5, 0.8] {
            for p in ps {
                let q = p.at(t);
                let d = line.windows(2).map(|w| crate::Line::new(w[0], w[1]).closest(q).dist(q)).fold(f64::INFINITY, f64::min);
                assert!(d < tol, "{d} from the curve at {t} of {p:?}");
            }
        }
    }

    #[test]
    fn a_closed_fit_spline_is_cubics_exactly() {
        let fit = [Vec2::new(0.0, 0.0), Vec2::new(10.0, 1.0), Vec2::new(12.0, 8.0), Vec2::new(3.0, 9.0)];
        for knots in [crate::KnotParam::Chord, crate::KnotParam::Uniform] {
            let s = Spline::fit_with(&fit, true, FitOptions { knots, ..FitOptions::default() });
            let ps = s.closed_pieces(1e-6).unwrap();
            assert_eq!(ps.len(), 4);
            assert!(ps.iter().all(|p| matches!(p, CurvePiece::Cubic { .. })));
            runs_round(&s, &ps, 1e-4);
        }
    }

    #[test]
    fn an_ellipse_is_conic_arcs_exactly() {
        let e = Ellipse { center: Vec2::new(3.0, 4.0), major: Vec2::new(10.0, 2.0), ratio: 0.4, start: 0.0, end: TAU };
        let s = Spline::from_ellipse(&e).unwrap();
        let ps = s.closed_pieces(1e-6).unwrap();
        assert!(ps.iter().all(|p| matches!(p, CurvePiece::Conic { .. })), "{ps:?}");
        runs_round(&s, &ps, 1e-4);
    }

    #[test]
    fn other_curves_are_followed_within_the_tolerance() {
        let fit = [Vec2::new(0.0, 0.0), Vec2::new(10.0, 1.0), Vec2::new(12.0, 8.0), Vec2::new(3.0, 9.0)];
        let s = Spline::fit_with(&fit, true, FitOptions::default()).elevated(5).unwrap();
        runs_round(&s, &s.closed_pieces(1e-6).unwrap(), 1e-4);
        // A rational cubic.
        let mut s = Spline::from_control(vec![fit[0], fit[1], fit[2], fit[3], fit[0]], 3);
        s.weights = vec![1.0, 3.0, 0.5, 2.0, 1.0];
        runs_round(&s, &s.closed_pieces(1e-6).unwrap(), 1e-4);
        // One Bézier that ends where it starts: two pieces.
        let s = Spline::from_control(vec![fit[0], fit[1], fit[2], fit[0]], 3);
        assert_eq!(s.closed_pieces(1e-6).unwrap().len(), 2);
        // Straight sides stay lines.
        let s = Spline::from_control(vec![fit[0], fit[1], fit[2], fit[0]], 1);
        let ps = s.closed_pieces(1e-6).unwrap();
        assert!(ps.len() == 3 && ps.iter().all(|p| matches!(p, CurvePiece::Line { .. })));
    }

    #[test]
    fn a_polygon_that_crosses_itself_is_told_from_one_that_does_not() {
        let v = |ps: &[(f64, f64)]| ps.iter().map(|(x, y)| Vec2::new(*x, *y)).collect::<Vec<_>>();
        assert_eq!(crosses_itself(&v(&[(0.0, 0.0), (10.0, 10.0), (10.0, 0.0), (0.0, 10.0)])), Some(true));
        assert_eq!(crosses_itself(&v(&[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)])), Some(false));
        // A comb, whose teeth lie one over the other along X.
        let comb: Vec<Vec2> = (0..200)
            .map(|i| Vec2::new(if i % 2 == 0 { 0.0 } else { 9.0 }, f64::from(i)))
            .chain([Vec2::new(-1.0, 199.0), Vec2::new(-1.0, 0.0)])
            .collect();
        assert_eq!(crosses_itself(&comb), Some(false));
        assert_eq!(crosses_itself(&[]), Some(false));
        assert_eq!(crosses_itself(&[Vec2::new(f64::NAN, 0.0); 4]), Some(false));
        let ring = Spline::from_fit_points_closed(&v(&[(0.0, 0.0), (10.0, 1.0), (12.0, 8.0), (3.0, 9.0)]));
        assert_eq!(crosses_itself(&ring.tessellate_spans(1e-6)), Some(false));
    }

    #[test]
    fn an_open_or_broken_spline_has_no_closed_pieces() {
        let fit = [Vec2::new(0.0, 0.0), Vec2::new(10.0, 1.0), Vec2::new(12.0, 8.0)];
        assert!(Spline::from_fit_points(&fit).closed_pieces(1e-6).is_none());
        assert!(
            Spline { degree: 3, knots: vec![f64::NAN; 9], control: fit.to_vec(), closed: true, ..Spline::default() }.closed_pieces(1e-6).is_none()
        );
        assert!(Spline::default().closed_pieces(1e-6).is_none());
        let still = Spline { closed: true, ..Spline::from_control(vec![Vec2::ZERO; 4], 3) };
        assert!(still.closed_pieces(1e-6).is_none());
        let mut s = Spline::from_control(vec![fit[0], fit[1], fit[2], fit[0]], 3);
        for w in [0.0, -1.0, f64::INFINITY] {
            s.weights = vec![1.0, w, 1.0, 1.0];
            let _ = s.closed_pieces(1e-6);
        }
    }
}
