use super::*;
use crate::{Ellipse, TAU};

fn circle(c: Vec2, r: f64, start: f64, ccw: bool) -> Spline {
    let sweep = if ccw { TAU } else { -TAU };
    Spline { closed: true, ..Spline::from_conic_arc(c, Vec2::X * r, Vec2::Y * r, start, sweep).unwrap() }
}

fn line(a: (f64, f64), b: (f64, f64)) -> Spline {
    Spline::from_line(Vec2::new(a.0, a.1), Vec2::new(b.0, b.1), 1)
}

fn ends(s: &Spline) -> (Vec2, Vec2) {
    let (lo, hi) = s.domain();
    (s.eval(lo), s.eval(hi))
}

fn samples(s: &Spline, n: usize) -> Vec<Vec2> {
    let (lo, hi) = s.domain();
    (0..=n).map(|i| s.eval(lo + (hi - lo) * i as f64 / n as f64)).collect()
}

#[test]
fn parallel_lines_tween_evenly() {
    let a = line((0.0, 0.0), (10.0, 0.0));
    let b = line((0.0, 4.0), (10.0, 4.0));
    let t = tween_splines(&a, &b, 3, TweenMatch::Parameter, DEFAULT_TWEEN_SAMPLES).unwrap();
    assert_eq!(t.len(), 3);
    for (i, s) in t.iter().enumerate() {
        let y = (i + 1) as f64;
        let (p, q) = ends(s);
        assert!(p.near(Vec2::new(0.0, y), 1e-9) && q.near(Vec2::new(10.0, y), 1e-9), "{p:?} {q:?}");
        assert!(samples(s, 10).iter().all(|p| (p.y - y).abs() < 1e-9));
    }
}

#[test]
fn a_reversed_curve_is_turned_round_first() {
    let a = line((0.0, 0.0), (10.0, 0.0));
    let b = line((10.0, 2.0), (0.0, 2.0));
    for how in [TweenMatch::Parameter, TweenMatch::Length] {
        let t = tween_splines(&a, &b, 1, how, 10).unwrap();
        let (p, q) = ends(&t[0]);
        assert!(p.near(Vec2::new(0.0, 1.0), 1e-6) && q.near(Vec2::new(10.0, 1.0), 1e-6), "{how:?}: {p:?} {q:?}");
    }
}

#[test]
fn concentric_circles_give_a_circle_whatever_their_seam_and_direction() {
    let a = circle(Vec2::ZERO, 1.0, 0.0, true);
    // Seams at the same angle pair up exactly; elsewhere the circles' rational parameters run
    // at different speeds round the curve, so matching by parameter is close, not exact.
    for (b, tol) in [
        (circle(Vec2::ZERO, 3.0, 0.0, true), 1e-9),
        (circle(Vec2::ZERO, 3.0, TAU / 2.0, false), 1e-9),
        (circle(Vec2::ZERO, 3.0, 2.0, true), 0.1),
        (circle(Vec2::ZERO, 3.0, 1.0, false), 0.1),
    ] {
        let t = tween_splines(&a, &b, 1, TweenMatch::Parameter, DEFAULT_TWEEN_SAMPLES).unwrap();
        assert_eq!(t.len(), 1);
        assert!(t[0].closed && t[0].is_rational());
        assert!(ends(&t[0]).0.near(Vec2::new(2.0, 0.0), 0.2), "the seam follows the first circle's: {:?}", ends(&t[0]).0);
        for p in samples(&t[0], 50) {
            assert!((p.len() - 2.0).abs() < tol, "parameter: {}", p.len());
        }
        let t = tween_splines(&a, &b, 1, TweenMatch::Length, 60).unwrap();
        assert!(t[0].closed);
        for p in samples(&t[0], 50) {
            assert!((p.len() - 2.0).abs() < 1e-3, "length: {}", p.len());
        }
    }
}

#[test]
fn an_arc_and_a_line_tween_between_their_ends() {
    let arc = Spline::from_conic_arc(Vec2::ZERO, Vec2::X * 5.0, Vec2::Y * 5.0, 0.0, TAU / 4.0).unwrap();
    let l = line((10.0, 0.0), (10.0, 5.0));
    let t = tween_splines(&arc, &l, 4, TweenMatch::Parameter, DEFAULT_TWEEN_SAMPLES).unwrap();
    assert_eq!(t.len(), 4);
    let ((a0, a1), (b0, b1)) = (ends(&arc), ends(&l));
    for (i, s) in t.iter().enumerate() {
        let f = (i + 1) as f64 / 5.0;
        let (p, q) = ends(s);
        assert!(p.near(a0.lerp(b0, f), 1e-9) && q.near(a1.lerp(b1, f), 1e-9));
    }
}

#[test]
fn matching_by_length_blends_the_fits_exactly() {
    let a = Spline::from_fit_points(&[Vec2::new(0.0, 0.0), Vec2::new(3.0, 2.0), Vec2::new(6.0, -1.0), Vec2::new(9.0, 0.0)]);
    let b = Spline::from_control(vec![Vec2::new(0.0, 5.0), Vec2::new(4.0, 9.0), Vec2::new(9.0, 5.0)], 2);
    let t = tween_splines(&a, &b, 3, TweenMatch::Length, 20).unwrap();
    assert_eq!(t.len(), 3);
    for s in &t {
        assert_eq!(s.fit.len(), 20);
        let refit = Spline::fit_with(&s.fit, false, s.fit_opts);
        assert_eq!(refit.control.len(), s.control.len());
        assert!(refit.control.iter().zip(&s.control).all(|(p, q)| p.near(*q, 1e-9)), "the fit through its points is the tween");
        assert!(refit.fit.iter().zip(&s.fit).all(|(p, q)| p.near(*q, 1e-12)));
    }
    // A closed pair too (periodic fits).
    let a = circle(Vec2::ZERO, 2.0, 0.0, true);
    let e = Spline::from_ellipse(&Ellipse { center: Vec2::new(0.5, 0.0), major: Vec2::new(5.0, 0.0), ratio: 0.5, start: 0.0, end: TAU }).unwrap();
    let t = tween_splines(&a, &e, 2, TweenMatch::Length, 40).unwrap();
    for s in &t {
        let refit = Spline::fit_with(&s.fit, true, s.fit_opts);
        assert!(refit.control.iter().zip(&s.control).all(|(p, q)| p.near(*q, 1e-9)));
    }
}

#[test]
fn open_and_closed_are_refused() {
    let a = line((0.0, 0.0), (10.0, 0.0));
    let c = circle(Vec2::new(5.0, 5.0), 2.0, 0.0, true);
    for how in [TweenMatch::Parameter, TweenMatch::Length] {
        assert_eq!(tween_splines(&a, &c, 1, how, 10), Err(TweenError::OpenAndClosed));
        assert_eq!(tween_splines(&c, &a, 1, how, 10), Err(TweenError::OpenAndClosed));
    }
    // An open curve whose ends meet counts as closed.
    let loop_ = Spline::concat(&[line((0.0, 0.0), (4.0, 0.0)), line((4.0, 0.0), (4.0, 4.0)), line((4.0, 4.0), (0.0, 0.0))]).unwrap();
    assert!(!loop_.closed);
    assert_eq!(tween_splines(&loop_, &c, 1, TweenMatch::Parameter, 10).map(|t| t.len()), Ok(1));
}

#[test]
fn counts_and_samples_are_checked() {
    let a = line((0.0, 0.0), (10.0, 0.0));
    let b = line((0.0, 1.0), (10.0, 1.0));
    assert_eq!(tween_splines(&a, &b, 0, TweenMatch::Parameter, 10), Err(TweenError::Count));
    assert_eq!(tween_splines(&a, &b, MAX_TWEEN_COUNT + 1, TweenMatch::Parameter, 10), Err(TweenError::Count));
    assert_eq!(tween_splines(&a, &b, usize::MAX, TweenMatch::Length, 10), Err(TweenError::Count));
    assert_eq!(tween_splines(&a, &b, MAX_TWEEN_COUNT, TweenMatch::Parameter, 10).map(|t| t.len()), Ok(MAX_TWEEN_COUNT));
    for n in [0, 1, 2, MAX_TWEEN_SAMPLES + 1, usize::MAX] {
        assert_eq!(tween_splines(&a, &b, 1, TweenMatch::Length, n), Err(TweenError::Samples), "{n}");
    }
    // Samples only matter when matching by length.
    assert!(tween_splines(&a, &b, 1, TweenMatch::Parameter, 0).is_ok());
    assert_eq!(tween_splines(&a, &b, MAX_TWEEN_COUNT, TweenMatch::Length, MAX_TWEEN_SAMPLES).map(|t| t.len()), Ok(MAX_TWEEN_COUNT));
}

#[test]
fn degenerate_curves_are_refused() {
    let a = line((0.0, 0.0), (10.0, 0.0));
    let point = Spline::from_control(vec![Vec2::new(1.0, 1.0); 4], 3);
    let nan = Spline::from_control(vec![Vec2::new(0.0, 0.0), Vec2::new(f64::NAN, 1.0), Vec2::new(2.0, 0.0)], 2);
    let huge = Spline::from_control(vec![Vec2::new(-1e308, 0.0), Vec2::new(1e308, 1e308), Vec2::new(1e308, 0.0)], 2);
    let bad_weight = Spline { weights: vec![1.0, -1.0, 1.0], ..Spline::from_control(vec![Vec2::ZERO, Vec2::X, Vec2::Y], 2) };
    let invalid = Spline { knots: vec![0.0, 1.0], ..a.clone() };
    for b in [point, nan, huge, bad_weight, invalid, Spline::default()] {
        for how in [TweenMatch::Parameter, TweenMatch::Length] {
            assert_eq!(tween_splines(&a, &b, 2, how, 10), Err(TweenError::Degenerate), "{b:?}");
            assert_eq!(tween_splines(&b, &a, 2, how, 10), Err(TweenError::Degenerate));
        }
    }
}

#[test]
fn identical_and_mirrored_curves() {
    let a = line((0.0, 0.0), (10.0, 0.0));
    let t = tween_splines(&a, &a, 2, TweenMatch::Parameter, 10).unwrap();
    assert_eq!(t.len(), 2, "a curve tweened with itself gives copies of it");
    // Two circles through each other's centre-mirror meet nowhere: still circles.
    let c1 = circle(Vec2::new(-5.0, 0.0), 1.0, 0.0, true);
    let c2 = circle(Vec2::new(5.0, 0.0), 1.0, 0.0, true);
    let t = tween_splines(&c1, &c2, 1, TweenMatch::Parameter, 10).unwrap();
    assert!(samples(&t[0], 20).iter().all(|p| (p.len() - 1.0).abs() < 1e-9));
}

#[test]
fn very_many_control_points_are_capped_or_handled() {
    let many: Vec<Vec2> = (0..5_000).map(|i| Vec2::new(i as f64, (i as f64 * 0.1).sin())).collect();
    let big = Spline::from_control(many, 3);
    let l = line((0.0, 10.0), (5_000.0, 10.0));
    let t = tween_splines(&big, &l, 2, TweenMatch::Parameter, 10).unwrap();
    assert_eq!(t.len(), 2);
    let t = tween_splines(&big, &l, 2, TweenMatch::Length, MAX_TWEEN_SAMPLES).unwrap();
    assert_eq!(t[0].fit.len(), MAX_TWEEN_SAMPLES);
    // Closed curves at the most samples and curves: two periodic fits, then blends.
    let (c1, c2) = (circle(Vec2::ZERO, 1.0, 0.0, true), circle(Vec2::ZERO, 5.0, 0.0, true));
    let t = tween_splines(&c1, &c2, MAX_TWEEN_COUNT, TweenMatch::Length, MAX_TWEEN_SAMPLES).unwrap();
    assert_eq!(t.len(), MAX_TWEEN_COUNT);
    let too_many: Vec<Vec2> = (0..=MAX_TWEEN_CONTROL).map(|i| Vec2::new(i as f64, 0.0)).collect();
    let too_big = Spline::from_control(too_many, 1);
    assert_eq!(tween_splines(&too_big, &l, 1, TweenMatch::Parameter, 10), Err(TweenError::TooComplex));
    let deep = Spline::from_control((0..40).map(|i| Vec2::new(i as f64, 0.0)).collect(), 30);
    assert_eq!(tween_splines(&deep, &l, 1, TweenMatch::Parameter, 10), Err(TweenError::TooComplex));
}

#[test]
fn concat_joins_pieces_of_mixed_degree() {
    let arc = Spline::from_conic_arc(Vec2::new(4.0, 2.0), Vec2::X * 2.0, Vec2::Y * 2.0, -TAU / 4.0, TAU / 2.0).unwrap();
    let s = Spline::concat(&[line((0.0, 0.0), (4.0, 0.0)), arc.clone(), line((4.0, 4.0), (0.0, 4.0))]).unwrap();
    assert_eq!(s.degree, 2);
    let (p, q) = ends(&s);
    assert!(p.near(Vec2::ZERO, 1e-12) && q.near(Vec2::new(0.0, 4.0), 1e-12));
    assert!((s.length() - (8.0 + TAU)).abs() < 1e-6, "{}", s.length());
    assert!(Spline::concat(&[]).is_none());
}

#[test]
fn polyline_vertices_pair_up() {
    let v = |pts: &[(f64, f64)]| pts.iter().map(|p| Vec2::new(p.0, p.1)).collect::<Vec<_>>();
    let a = v(&[(0.0, 0.0), (4.0, 0.0), (4.0, 4.0), (0.0, 4.0)]);
    // The same square bigger, clockwise and starting elsewhere.
    let b = v(&[(10.0, 10.0), (10.0, -2.0), (-2.0, -2.0), (-2.0, 10.0)]);
    let order = match_vertices(&a, &b, true).unwrap();
    assert_eq!(order, vec![2, 1, 0, 3]);
    let open = match_vertices(&a, &[b[3], b[2], b[1], b[0]], false).unwrap();
    assert_eq!(open.len(), 4);
    assert_eq!(match_vertices(&a, &b[..3], true), None);
    assert_eq!(match_vertices(&a[..1], &b[..1], false), None);
    assert_eq!(match_vertices(&v(&[(f64::NAN, 0.0), (1.0, 1.0)]), &v(&[(0.0, 0.0), (1.0, 1.0)]), false), None);
    let big: Vec<Vec2> = (0..MAX_SHIFT_SEARCH + 10).map(|i| Vec2::from_angle(i as f64 * 0.001)).collect();
    assert_eq!(match_vertices(&big, &big, true).unwrap().first(), Some(&0));
}

#[test]
fn match_methods_parse() {
    assert_eq!(TweenMatch::parse("Parameter"), Some(TweenMatch::Parameter));
    assert_eq!(TweenMatch::parse("none"), Some(TweenMatch::Parameter));
    assert_eq!(TweenMatch::parse("L"), Some(TweenMatch::Length));
    assert_eq!(TweenMatch::parse("SamplePoints"), Some(TweenMatch::Length));
    assert_eq!(TweenMatch::parse("x"), None);
    assert_eq!(TweenMatch::parse("sideways"), None);
    assert_eq!(TweenMatch::parse(""), None);
}
