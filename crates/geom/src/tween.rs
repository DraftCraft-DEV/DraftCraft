//! TWEEN: curves between two curves, the way Rhino's TweenCurves makes them. Written from Rhino's
//! public description of the command and the textbook NURBS algorithms (knot insertion, degree
//! elevation, interpolation); no other program's code.
//!
//! Two ways to pair the curves' points:
//! - by parameter (Rhino's match method "None"): both curves are made compatible, with the same
//!   degree and the same knots, and each tween's control points lie between theirs, in
//!   homogeneous coordinates, so arcs, circles and ellipses stay exact at the two ends;
//! - by length (Rhino's "SamplePoints"): points equally spaced along each curve are paired, and
//!   each tween is a fit spline through the points between them.
//!
//! The second curve is first turned to run the same way as the first, and a closed one is made
//! to start where it best matches the first one's start (its seam). Every loop and allocation is
//! capped, and bad input gives a [`TweenError`], never a panic.

use crate::nurbs::{H, MAX_EDIT_DEGREE};
use crate::{EPS, FitOptions, KnotParam, Spline, Vec2, shoelace};

/// Most tween curves one command makes.
pub const MAX_TWEEN_COUNT: usize = 100;
/// Fewest points sampled along each curve when matching by length.
pub const MIN_TWEEN_SAMPLES: usize = 3;
/// Most points sampled along each curve when matching by length.
pub const MAX_TWEEN_SAMPLES: usize = 1_000;
/// Points sampled along each curve when matching by length, unless told otherwise.
pub const DEFAULT_TWEEN_SAMPLES: usize = 50;
/// Most control points a curve may have, as given or once made compatible with the other.
pub const MAX_TWEEN_CONTROL: usize = 50_000;
/// Most control (or fit) points written over all the tweens of one command.
pub const MAX_TWEEN_OUTPUT: usize = 2_000_000;
/// Points compared along two closed curves to find the best seam.
const SEAM_SAMPLES: usize = 64;
/// Most vertices of two closed polylines compared in every rotation (the work grows with the
/// square); above it the seam goes to the vertex nearest the first curve's start.
const MAX_SHIFT_SEARCH: usize = 4_096;
/// Knots of the two curves closer than this (on parameters normalised to 0..1) are one knot.
const KNOT_TOL: f64 = 1e-9;

/// How TWEEN pairs the points of the two curves.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TweenMatch {
    /// The same parameter on both curves (Rhino's "None"): exact for lines, arcs and splines.
    #[default]
    Parameter,
    /// The same fraction of each curve's length (Rhino's "SamplePoints").
    Length,
}

impl TweenMatch {
    /// "parameter" or "length" (also Rhino's "none" and "samplepoints"), any case, or the start of one.
    pub fn parse(s: &str) -> Option<TweenMatch> {
        let s = s.trim().to_ascii_lowercase();
        let names = [
            ("parameter", TweenMatch::Parameter),
            ("none", TweenMatch::Parameter),
            ("length", TweenMatch::Length),
            ("samplepoints", TweenMatch::Length),
        ];
        if s.is_empty() {
            return None;
        }
        names.into_iter().find(|(name, _)| name.starts_with(s.as_str())).map(|(_, how)| how)
    }

    /// The option's name at the command line: "Parameter" or "Length".
    pub fn name(self) -> &'static str {
        match self {
            TweenMatch::Parameter => "Parameter",
            TweenMatch::Length => "Length",
        }
    }
}

/// Why no tweens were made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TweenError {
    /// The number of curves is 0 or above [`MAX_TWEEN_COUNT`].
    Count,
    /// The number of samples is outside [`MIN_TWEEN_SAMPLES`]..=[`MAX_TWEEN_SAMPLES`].
    Samples,
    /// One curve is open and the other closed.
    OpenAndClosed,
    /// A curve has no length, or numbers that are not finite.
    Degenerate,
    /// The curves need more control points than the caps allow.
    TooComplex,
}

impl TweenError {
    /// The message shown to the user.
    pub fn message(self) -> &'static str {
        match self {
            TweenError::Count => "The number of curves must be from 1 to 100.",
            TweenError::Samples => "The number of samples must be from 3 to 1000.",
            TweenError::OpenAndClosed => "Both curves must be open, or both closed.",
            TweenError::Degenerate => "A curve has no length.",
            TweenError::TooComplex => "The curves are too complex to tween.",
        }
    }
}

impl std::fmt::Display for TweenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.message())
    }
}

impl std::error::Error for TweenError {}

/// Checks a number of tween curves: 1 to [`MAX_TWEEN_COUNT`].
pub fn check_tween_count(count: usize) -> Result<usize, TweenError> {
    if (1..=MAX_TWEEN_COUNT).contains(&count) { Ok(count) } else { Err(TweenError::Count) }
}

/// Checks a number of samples: [`MIN_TWEEN_SAMPLES`] to [`MAX_TWEEN_SAMPLES`].
pub fn check_tween_samples(samples: usize) -> Result<usize, TweenError> {
    if (MIN_TWEEN_SAMPLES..=MAX_TWEEN_SAMPLES).contains(&samples) { Ok(samples) } else { Err(TweenError::Samples) }
}

/// `count` curves evenly spaced between `a` and `b` (not including them), from the one nearest
/// `a` to the one nearest `b`. Both curves must be open, or both closed (their ends meet). With
/// [`TweenMatch::Length`], `samples` points are taken along each curve.
pub fn tween_splines(a: &Spline, b: &Spline, count: usize, how: TweenMatch, samples: usize) -> Result<Vec<Spline>, TweenError> {
    check_tween_count(count)?;
    if how == TweenMatch::Length {
        check_tween_samples(samples)?;
    }
    let a = prepare(a)?;
    let b = prepare(b)?;
    if a.closed != b.closed {
        return Err(TweenError::OpenAndClosed);
    }
    let b = align(&a, b)?;
    let out = match how {
        TweenMatch::Parameter => by_parameter(&a, &b, count)?,
        TweenMatch::Length => by_length(&a, &b, count, samples)?,
    };
    Ok(out.into_iter().filter(has_extent).collect())
}

/// The order in which to take `b`'s vertices so they pair with `a`'s: turned round when that
/// pairs them better (an open polyline) or when it runs the other way round (a closed one), and
/// for a closed polyline started at the vertex that pairs best. `None` when the counts differ or
/// there are fewer than two.
pub fn match_vertices(a: &[Vec2], b: &[Vec2], closed: bool) -> Option<Vec<usize>> {
    let n = a.len();
    if n != b.len() || n < 2 || !a.iter().chain(b).all(|p| p.is_finite()) {
        return None;
    }
    let cost = |order: &[usize], shift: usize| -> f64 {
        a.iter().enumerate().map(|(i, p)| order.get((i + shift) % n).and_then(|&j| b.get(j)).map_or(f64::INFINITY, |q| p.dist(*q).powi(2))).sum()
    };
    let forward: Vec<usize> = (0..n).collect();
    let backward: Vec<usize> = (0..n).rev().collect();
    if !closed {
        return Some(if cost(&backward, 0) < cost(&forward, 0) { backward } else { forward });
    }
    // A closed polyline running the other way round is turned, keeping its first vertex first.
    let order: Vec<usize> = if shoelace(a) * shoelace(b) < 0.0 { std::iter::once(0).chain((1..n).rev()).collect() } else { forward };
    let shift = if n <= MAX_SHIFT_SEARCH {
        (0..n).min_by(|x, y| cost(&order, *x).total_cmp(&cost(&order, *y))).unwrap_or(0)
    } else {
        let start = a.first().copied().unwrap_or_default();
        (0..n).min_by(|x, y| dist_at(b, &order, *x, start).total_cmp(&dist_at(b, &order, *y, start))).unwrap_or(0)
    };
    Some((0..n).filter_map(|i| order.get((i + shift) % n).copied()).collect())
}

fn dist_at(b: &[Vec2], order: &[usize], i: usize, p: Vec2) -> f64 {
    order.get(i).and_then(|&j| b.get(j)).map_or(f64::INFINITY, |q| q.dist(p))
}

impl Spline {
    /// Pieces joined end to end (each should start where the one before ends) into one clamped
    /// spline of their highest degree, the pieces' parameters following on. Where they meet,
    /// the first piece's end point is kept and the next piece's weights are scaled to match.
    /// `None` for no pieces, an invalid piece, or more than [`MAX_TWEEN_CONTROL`] control
    /// points.
    pub fn concat(pieces: &[Spline]) -> Option<Spline> {
        let deg = pieces.iter().map(|p| p.degree).max()?;
        let mut h: Vec<H> = Vec::new();
        let mut knots: Vec<f64> = Vec::new();
        let mut rational = false;
        for piece in pieces {
            let s = piece.elevated(deg)?;
            rational |= s.is_rational();
            let (lo, _) = s.domain();
            let ph = s.homogeneous();
            match h.last().copied() {
                None => {
                    knots.clone_from(&s.knots);
                    h = ph;
                }
                Some(last) => {
                    let first = *ph.first()?;
                    let scale = if first.1.abs() > 1e-300 { last.1 / first.1 } else { 1.0 };
                    if !(scale.is_finite() && scale > 0.0) {
                        return None;
                    }
                    let end = knots.pop()?;
                    knots.extend(s.knots.get(deg + 1..)?.iter().map(|k| end + (k - lo)));
                    h.extend(ph.iter().skip(1).map(|x| (x.0 * scale, x.1 * scale)));
                }
            }
            if h.len() > MAX_TWEEN_CONTROL {
                return None;
            }
        }
        let out = Spline::from_homogeneous(deg, knots, &h, rational);
        (out.is_valid() && out.control.iter().all(|c| c.is_finite())).then_some(out)
    }
}

/// A curve made ready: valid with finite numbers, clamped, without fit data, its parameters
/// over 0..1, and `closed` when its ends meet. Too short a curve is [`TweenError::Degenerate`].
fn prepare(sp: &Spline) -> Result<Spline, TweenError> {
    let finite =
        sp.control.iter().all(|c| c.is_finite()) && sp.knots.iter().all(|k| k.is_finite()) && sp.weights.iter().all(|w| w.is_finite() && *w > 0.0);
    if !finite || !sp.is_valid() {
        return Err(TweenError::Degenerate);
    }
    if sp.control.len() > MAX_TWEEN_CONTROL || sp.degree > MAX_EDIT_DEGREE {
        return Err(TweenError::TooComplex);
    }
    let mut c = sp.clamped().ok_or(TweenError::Degenerate)?;
    let len = c.checked_length().ok_or(TweenError::Degenerate)?;
    if len.is_nan() || len <= EPS {
        return Err(TweenError::Degenerate);
    }
    let (lo, hi) = c.domain();
    c.closed = c.eval(lo).near(c.eval(hi), 1e-9 * len.max(1.0));
    normalized(c)
}

/// The same curve with its parameters over 0..1 (clamped knots).
fn normalized(mut s: Spline) -> Result<Spline, TweenError> {
    let (lo, hi) = s.domain();
    let span = hi - lo;
    if !(span.is_finite() && span > 0.0) {
        return Err(TweenError::Degenerate);
    }
    for k in &mut s.knots {
        *k = ((*k - lo) / span).clamp(0.0, 1.0);
    }
    if s.is_valid() { Ok(s) } else { Err(TweenError::Degenerate) }
}

/// `b` turned and (when closed) started again so that it runs as `a` does.
fn align(a: &Spline, b: Spline) -> Result<Spline, TweenError> {
    let ends = |s: &Spline| {
        let (lo, hi) = s.domain();
        (s.eval(lo), s.eval(hi))
    };
    if !a.closed {
        let ((a0, a1), (b0, b1)) = (ends(a), ends(&b));
        let crossed = a0.dist(b1) + a1.dist(b0) < a0.dist(b0) + a1.dist(b1);
        return if crossed { normalized(b.reversed()) } else { Ok(b) };
    }
    let b = if signed_area(a) * signed_area(&b) < 0.0 { normalized(b.reversed())? } else { b };
    let ta = length_params(a, SEAM_SAMPLES, true).ok_or(TweenError::Degenerate)?;
    let tb = length_params(&b, SEAM_SAMPLES, true).ok_or(TweenError::Degenerate)?;
    let pa: Vec<Vec2> = ta.iter().map(|t| a.eval(*t)).collect();
    let pb: Vec<Vec2> = tb.iter().map(|t| b.eval(*t)).collect();
    let n = pb.len();
    let cost = |k: usize| -> f64 { pa.iter().enumerate().map(|(i, p)| pb.get((i + k) % n).map_or(f64::INFINITY, |q| p.dist(*q).powi(2))).sum() };
    let best = (0..n).min_by(|x, y| cost(*x).total_cmp(&cost(*y))).unwrap_or(0);
    match tb.get(best) {
        Some(&t) if best > 0 => reseam(&b, t),
        _ => Ok(b),
    }
}

/// Signed area of a closed curve (positive counter-clockwise).
fn signed_area(s: &Spline) -> f64 {
    let size = extent(&s.control);
    shoelace(&s.tessellate((size * 1e-3).max(1e-9)))
}

/// The largest side of the control points' bounding box.
fn extent(pts: &[Vec2]) -> f64 {
    let b = crate::Bounds2::from_points(pts.iter().copied());
    if b.is_empty() { 0.0 } else { b.width().max(b.height()) }
}

/// A closed curve started at parameter `t`, over 0..1.
fn reseam(s: &Spline, t: f64) -> Result<Spline, TweenError> {
    let (before, after) = s.split_at(t).ok_or(TweenError::Degenerate)?;
    let mut out = Spline::concat(&[after, before]).ok_or(TweenError::TooComplex)?;
    out.closed = true;
    normalized(out)
}

/// Parameters of `n` points equally spaced along the curve: from end to end, or for a closed
/// curve from its start round to just before it. `None` when it has no length.
fn length_params(s: &Spline, n: usize, closed: bool) -> Option<Vec<f64>> {
    let (lo, hi) = s.domain();
    let total = s.checked_length()?;
    let steps = if closed { n } else { n.checked_sub(1)? };
    if total.is_nan() || total <= 0.0 || steps == 0 || n > MAX_TWEEN_SAMPLES.max(SEAM_SAMPLES) {
        return None;
    }
    let step = total / steps as f64;
    let mut out = Vec::with_capacity(n);
    let mut t = lo;
    out.push(t);
    for _ in 1..n {
        t = s.param_at_length(t, step);
        out.push(t);
    }
    if !closed && let Some(last) = out.last_mut() {
        *last = hi;
    }
    Some(out)
}

fn hlerp(a: H, b: H, t: f64) -> H {
    (a.0 * (1.0 - t) + b.0 * t, a.1 * (1.0 - t) + b.1 * t)
}

/// Interior knots (those strictly between the clamped ends) of a curve over 0..1.
fn interior(s: &Spline) -> Vec<f64> {
    let p = s.degree;
    let end = s.knots.len().saturating_sub(p + 1);
    s.knots.get(p + 1..end).unwrap_or(&[]).iter().copied().filter(|k| *k > KNOT_TOL && *k < 1.0 - KNOT_TOL).collect()
}

/// The union of two sorted knot lists, a knot counted as often as in the list holding it most
/// often (knots within [`KNOT_TOL`] are one), and the knots only `a` has and only `b` has.
fn merge_knots(a: &[f64], b: &[f64]) -> (Vec<f64>, Vec<f64>, Vec<f64>) {
    let (mut merged, mut only_a, mut only_b) = (Vec::new(), Vec::new(), Vec::new());
    let (mut i, mut j) = (0, 0);
    loop {
        match (a.get(i), b.get(j)) {
            (Some(&x), Some(&y)) if (x - y).abs() <= KNOT_TOL => {
                merged.push(x);
                i += 1;
                j += 1;
            }
            (Some(&x), Some(&y)) if x < y => {
                merged.push(x);
                only_a.push(x);
                i += 1;
            }
            (Some(_), Some(&y)) | (None, Some(&y)) => {
                merged.push(y);
                only_b.push(y);
                j += 1;
            }
            (Some(&x), None) => {
                merged.push(x);
                only_a.push(x);
                i += 1;
            }
            (None, None) => break,
        }
    }
    (merged, only_a, only_b)
}

/// The homogeneous control points with knots `xs` (sorted, inside the domain) inserted, one
/// at a time (Boehm's knot insertion), and the knots that result.
fn refine(mut h: Vec<H>, mut knots: Vec<f64>, p: usize, xs: &[f64]) -> Option<(Vec<H>, Vec<f64>)> {
    if p == 0 || h.len() + xs.len() > MAX_TWEEN_CONTROL {
        return None;
    }
    for &x in xs {
        let n = h.len();
        // Span k: the last knot index in p..n with knots[k] <= x.
        let k = knots.partition_point(|v| *v <= x).checked_sub(1)?.clamp(p, n.checked_sub(1)?);
        let mut q = Vec::with_capacity(p);
        for i in k + 1 - p..=k {
            let (ki, kip) = (*knots.get(i)?, *knots.get(i + p)?);
            let alpha = if (kip - ki).abs() < 1e-300 { 0.0 } else { (x - ki) / (kip - ki) };
            q.push(hlerp(*h.get(i - 1)?, *h.get(i)?, alpha));
        }
        if k > h.len() || k + 1 > knots.len() {
            return None;
        }
        h.splice(k + 1 - p..k, q);
        knots.insert(k + 1, x);
    }
    Some((h, knots))
}

/// Tweens by parameter: both curves at one degree and on one knot vector, their homogeneous
/// control points blended.
fn by_parameter(a: &Spline, b: &Spline, count: usize) -> Result<Vec<Spline>, TweenError> {
    let deg = a.degree.max(b.degree);
    let a = normalized(a.elevated(deg).ok_or(TweenError::TooComplex)?)?;
    let b = normalized(b.elevated(deg).ok_or(TweenError::TooComplex)?)?;
    let (merged, only_a, only_b) = merge_knots(&interior(&a), &interior(&b));
    let (ha, _) = refine(a.homogeneous(), a.knots.clone(), deg, &only_b).ok_or(TweenError::TooComplex)?;
    let (hb, _) = refine(b.homogeneous(), b.knots.clone(), deg, &only_a).ok_or(TweenError::TooComplex)?;
    let mut knots = vec![0.0; deg + 1];
    knots.extend(&merged);
    knots.extend(std::iter::repeat_n(1.0, deg + 1));
    if ha.len() != hb.len() || ha.len() + deg + 1 != knots.len() {
        return Err(TweenError::TooComplex);
    }
    if count.saturating_mul(ha.len()) > MAX_TWEEN_OUTPUT {
        return Err(TweenError::TooComplex);
    }
    let rational = a.is_rational() || b.is_rational();
    Ok((1..=count)
        .map(|i| {
            let f = i as f64 / (count + 1) as f64;
            let h: Vec<H> = ha.iter().zip(&hb).map(|(x, y)| hlerp(*x, *y, f)).collect();
            Spline { closed: a.closed, ..Spline::from_homogeneous(deg, knots.clone(), &h, rational) }
        })
        .collect())
}

/// Tweens by length: `samples` points equally spaced along each curve, paired, and a fit
/// spline through the points between each pair. The fits use uniform knots, so every tween's
/// fit is the blend of the two curves' fits: they are worked out once.
fn by_length(a: &Spline, b: &Spline, count: usize, samples: usize) -> Result<Vec<Spline>, TweenError> {
    if count.saturating_mul(samples) > MAX_TWEEN_OUTPUT {
        return Err(TweenError::TooComplex);
    }
    let closed = a.closed;
    let points = |s: &Spline| length_params(s, samples, closed).map(|ts| ts.iter().map(|t| s.eval(*t)).collect::<Vec<Vec2>>());
    let pa = points(a).ok_or(TweenError::Degenerate)?;
    let pb = points(b).ok_or(TweenError::Degenerate)?;
    let opts = FitOptions { knots: KnotParam::Uniform, ..FitOptions::default() };
    let fa = Spline::fit_with(&pa, closed, opts);
    let fb = Spline::fit_with(&pb, closed, opts);
    let linear = fa.degree == fb.degree
        && fa.knots.len() == fb.knots.len()
        && fa.knots.iter().zip(&fb.knots).all(|(x, y)| (x - y).abs() <= 1e-12)
        && fa.control.len() == fb.control.len()
        && fa.weights.is_empty()
        && fb.weights.is_empty()
        && fa.fit.len() == pa.len()
        && fb.fit.len() == pb.len()
        && fa.is_valid();
    Ok((1..=count)
        .map(|i| {
            let f = i as f64 / (count + 1) as f64;
            let pts: Vec<Vec2> = pa.iter().zip(&pb).map(|(p, q)| p.lerp(*q, f)).collect();
            if linear {
                let control = fa.control.iter().zip(&fb.control).map(|(p, q)| p.lerp(*q, f)).collect();
                Spline { control, fit: pts, ..fa.clone() }
            } else {
                Spline::fit_with(&pts, closed, opts)
            }
        })
        .collect())
}

/// A tween that is more than a point (two mirror-image curves can meet in one).
fn has_extent(s: &Spline) -> bool {
    let first = s.control.first().copied().unwrap_or_default();
    s.is_valid() && s.control.iter().all(|c| c.is_finite()) && s.control.iter().any(|c| !c.near(first, EPS))
}

#[cfg(test)]
mod tests;
