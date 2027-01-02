//! Closed splines and ellipses are profiles for solids, as closed polylines and circles are
//! (#238): EXTRUDE, REVOLVE, SWEEP, LOFT and PRESSPULL make solids of them, and a DWG or DXF keeps
//! those.
#![cfg(feature = "solids")]
#![allow(clippy::unwrap_used, clippy::panic)]

use draftcraft_engine::Session;
use draftcraft_engine::doc::{Drawing, EntityKind, Handle, Solid3d, Space};
use draftcraft_engine::geom::{Spline, Vec2, shoelace};
use draftcraft_io::Version;
use serde_json::{Value, json};
use std::f64::consts::PI;

fn session() -> Session {
    let mut s = Session::empty();
    s.open_drawing(Drawing::new_metric(), "Curved profiles", None);
    s
}

fn add(s: &mut Session, cmd: &str, p: Value) -> Handle {
    let r = s.execute(cmd, &p).unwrap();
    Handle::parse_hex(r.get("handle").unwrap_or(&r["handles"][0]).as_str().unwrap()).unwrap()
}

/// A closed spline through points, and the area it bounds.
fn blob(s: &mut Session) -> (Handle, f64) {
    let h = add(s, "spline", json!({"fit": [[10, 0], [20, 4], [24, 14], [12, 18], [4, 9]], "closed": true}));
    (h, area(s, h))
}

fn area(s: &Session, h: Handle) -> f64 {
    let EntityKind::Spline(sp) = &s.doc().unwrap().entity(h).unwrap().kind else { panic!("not a spline") };
    shoelace(&sp.tessellate_spans(1e-6)).abs()
}

fn solids(d: &Drawing) -> Vec<Solid3d> {
    d.space(&Space::Model).unwrap().iter().filter_map(|e| if let EntityKind::Solid3d(so) = &e.kind { Some(so.clone()) } else { None }).collect()
}

fn only(s: &Session) -> Solid3d {
    let mut v = solids(s.doc().unwrap());
    assert_eq!(v.len(), 1);
    v.remove(0)
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-4 * b.abs()
}

/// The solid's lowest and highest points.
fn heights(so: &Solid3d) -> (f64, f64) {
    so.look.positions.iter().map(|p| so.world(*p).z).fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), z| (lo.min(z), hi.max(z)))
}

#[test]
fn a_closed_spline_extrudes_from_its_own_height() {
    for height in [6.0, -6.0] {
        let mut s = session();
        let (h, area) = blob(&mut s);
        s.execute("3dmove", &json!({"handles": [h.hex()], "delta": [0, 0, 30]})).unwrap();
        s.execute("extrude", &json!({"handles": [h.hex()], "height": height})).unwrap();
        let so = only(&s);
        assert!(near(so.volume, area * 6.0), "{} is not {}", so.volume, area * 6.0);
        let (lo, hi) = heights(&so);
        let want = if height > 0.0 { (30.0, 36.0) } else { (24.0, 30.0) };
        assert!((lo - want.0).abs() < 1e-6 && (hi - want.1).abs() < 1e-6, "{lo} to {hi}");
        assert!(s.doc().unwrap().entity(h).is_none(), "the profile goes, as a polyline's does");
    }
}

#[test]
fn extrude_takes_a_closed_spline_at_the_command_line() {
    let mut s = session();
    let (h, area) = blob(&mut s);
    s.set_selection(vec![h]);
    s.cmdline("extrude 5").unwrap();
    assert!(near(only(&s).volume, area * 5.0));
}

#[test]
fn every_way_a_spline_closes_extrudes() {
    let pts = [Vec2::new(0.0, 0.0), Vec2::new(10.0, -2.0), Vec2::new(14.0, 6.0), Vec2::new(6.0, 11.0), Vec2::new(-3.0, 7.0)];
    let round = |n: usize| pts.iter().cycle().take(n).copied().collect::<Vec<_>>();
    let uniform = draftcraft_engine::geom::FitOptions { knots: draftcraft_engine::geom::KnotParam::Uniform, ..Default::default() };
    let mut weighted = Spline::from_control(round(6), 3);
    weighted.weights = vec![1.0, 2.0, 0.5, 1.5, 1.0, 1.0];
    let cases = [
        ("periodic knots", Spline::fit_with(&pts, true, uniform)),
        ("control points that end where they start", Spline::from_control(round(6), 3)),
        ("straight sides", Spline::from_control(round(6), 1)),
        ("degree 5", Spline::fit_with(&pts, true, Default::default()).elevated(5).unwrap()),
        ("weights", weighted),
    ];
    for (name, sp) in cases {
        let mut s = session();
        let h = s.doc_mut().unwrap().add(&Space::Model, Default::default(), EntityKind::Spline(sp)).unwrap();
        let area = area(&s, h);
        s.execute("extrude", &json!({"handles": [h.hex()], "height": 3})).unwrap_or_else(|e| panic!("{name}: {e}"));
        let v = only(&s).volume;
        assert!(near(v, area * 3.0), "{name}: {v} is not {}", area * 3.0);
    }
}

#[test]
fn an_ellipse_extrudes_and_an_elliptical_arc_does_not() {
    let mut s = session();
    let h = add(&mut s, "ellipse", json!({"center": [5, 5], "major": [10, 3], "ratio": 0.4}));
    let EntityKind::Ellipse(el) = s.doc().unwrap().entity(h).unwrap().kind.clone() else { panic!("not an ellipse") };
    let area = PI * el.major.len().powi(2) * el.ratio;
    s.execute("extrude", &json!({"handles": [h.hex()], "height": 4})).unwrap();
    assert!(near(only(&s).volume, area * 4.0), "{} is not {}", only(&s).volume, area * 4.0);
    let arc = EntityKind::Ellipse(draftcraft_engine::doc::Ellipse { start: 0.0, end: 2.0, ..el });
    let h = s.doc_mut().unwrap().add(&Space::Model, Default::default(), arc).unwrap();
    assert!(s.execute("extrude", &json!({"handles": [h.hex()], "height": 4})).is_err());
}

#[test]
fn a_closed_spline_revolves_sweeps_lofts_and_pulls() {
    let mut s = session();
    let (h, area) = blob(&mut s);
    s.execute("revolve", &json!({"handles": [h.hex()], "axisStart": [-10, 0], "axisEnd": [-10, 10], "angle": 90})).unwrap();
    // Pappus: the area times the way its centroid goes; the centroid is inside the outline.
    let v = only(&s).volume;
    assert!(v > area * PI / 2.0 * 14.0 && v < area * PI / 2.0 * 34.0, "{v}");

    let mut s = session();
    let (h, area) = blob(&mut s);
    let path = add(&mut s, "line", json!({"points": [[12, 9], [40, 9]]}));
    s.execute("sweep", &json!({"handles": [h.hex()], "path": path.hex()})).unwrap();
    assert!(near(only(&s).volume, area * 28.0), "{} is not {}", only(&s).volume, area * 28.0);

    let mut s = session();
    let (h, area) = blob(&mut s);
    let top = add(&mut s, "spline", json!({"fit": [[10, 0], [20, 4], [24, 14], [12, 18], [4, 9]], "closed": true}));
    s.execute("3dmove", &json!({"handles": [top.hex()], "delta": [0, 0, 7]})).unwrap();
    s.execute("loft", &json!({"handles": [h.hex(), top.hex()]})).unwrap();
    assert!(near(only(&s).volume, area * 7.0), "{} is not {}", only(&s).volume, area * 7.0);

    let mut s = session();
    let (h, area) = blob(&mut s);
    s.execute("presspull", &json!({"handle": h.hex(), "height": 2})).unwrap();
    assert!(near(only(&s).volume, area * 2.0));
}

#[test]
fn a_hole_and_a_boss_of_curves_change_a_solid() {
    let mut s = session();
    let plate = add(&mut s, "box", json!({"corner1": [-10, -10, 0], "corner2": [40, 30], "height": 5}));
    let (h, area) = blob(&mut s);
    s.execute("extrude", &json!({"handles": [h.hex()], "height": 5})).unwrap();
    let tool = solids(s.doc().unwrap());
    assert_eq!(tool.len(), 2);
    let tool = s.doc().unwrap().space(&Space::Model).unwrap().iter().last().unwrap().handle;
    s.execute("subtract", &json!({"from": [plate.hex()], "remove": [tool.hex()]})).unwrap();
    assert!(near(only(&s).volume, 50.0 * 40.0 * 5.0 - area * 5.0));
}

#[test]
fn files_keep_the_solid() {
    let mut s = session();
    let (h, area) = blob(&mut s);
    let e = add(&mut s, "ellipse", json!({"center": [60, 5], "major": [10, 0], "ratio": 0.5}));
    s.execute("extrude", &json!({"handles": [h.hex(), e.hex()], "height": 6})).unwrap();
    let want = [area * 6.0, PI * 50.0 * 6.0];
    let check = |d: &Drawing, what: &str| {
        let got: Vec<f64> = solids(d).iter().map(|so| so.volume).collect();
        assert!(got.len() == 2 && got.iter().zip(want).all(|(a, b)| near(*a, b)), "{what}: {got:?} is not {want:?}");
    };
    let d = s.doc().unwrap();
    check(d, "drawn");
    check(&draftcraft_io::read(&draftcraft_io::write(d, "a.dxf").unwrap(), "a.dxf").unwrap(), "DXF");
    for v in [Version::R2000, Version::R2007, Version::R2018] {
        let (bytes, left_out) = draftcraft_io::write_dwg_own(d, v).unwrap();
        assert!(left_out.is_empty(), "{left_out:?}");
        check(&draftcraft_io::read(&bytes, "a.dwg").unwrap(), v.code());
    }
}

#[test]
fn what_bounds_no_area_is_refused_and_left_as_it_was() {
    let mut s = session();
    let open = add(&mut s, "spline", json!({"fit": [[0, 0], [5, 5], [10, 0]]}));
    let flat = Spline { closed: true, ..Spline::from_control(vec![Vec2::ZERO; 4], 3) };
    let flat = s.doc_mut().unwrap().add(&Space::Model, Default::default(), EntityKind::Spline(flat)).unwrap();
    for h in [open, flat] {
        let r = s.execute("extrude", &json!({"handles": [h.hex()], "height": 3}));
        assert!(r.is_err(), "{r:?}");
        assert!(s.doc().unwrap().entity(h).is_some());
    }
    assert!(solids(s.doc().unwrap()).is_empty());
}

/// The modeler took the two lobes for one area and made a wrong solid of them; it refuses a
/// polyline that crosses itself.
#[test]
fn a_spline_that_crosses_itself_is_refused_as_a_polyline_is() {
    let pts = json!([[0, 0], [10, 10], [10, 0], [0, 10]]);
    for (cmd, p) in [("pline", json!({"vertices": pts, "closed": true})), ("spline", json!({"fit": pts, "closed": true}))] {
        let mut s = session();
        let h = add(&mut s, cmd, p);
        assert!(s.execute("extrude", &json!({"handles": [h.hex()], "height": 3})).is_err(), "{cmd}");
        assert!(solids(s.doc().unwrap()).is_empty());
    }
}
