//! TRIM, EXTEND, FILLET and CHAMFER on rays and xlines. As in AutoCAD, what is left of an xline
//! is a ray (or two), what is left of a ray is a line (the piece with its base) or a ray (the
//! piece that runs on), and a ray cuts only forward from its base. A trim that did nothing for an
//! xline was reported by a user: the object stayed as it was.

use draftcraft_engine::doc::{EntityKind, Handle, RayLine};
use draftcraft_engine::geom::{Vec2, Vec3};
use draftcraft_engine::{EngineError, Input, Session};
use serde_json::{Value, json};

fn hs(r: &Value) -> String {
    r["handle"].as_str().or_else(|| r["handles"][0].as_str()).unwrap().to_string()
}

fn handle(h: &str) -> Handle {
    Handle::parse_hex(h).unwrap()
}

/// A vertical line at `x`, from y = -20 to y = 20.
fn vline(s: &mut Session, x: f64) -> String {
    hs(&s.execute("line", &json!({"points": [[x, -20], [x, 20]]})).unwrap())
}

/// A vertical line at `x`, 2000 long around `y`.
fn tall(s: &mut Session, x: f64, y: f64) -> String {
    hs(&s.execute("line", &json!({"points": [[x, y - 1000.0], [x, y + 1000.0]]})).unwrap())
}

fn xline(s: &mut Session, base: [f64; 2], through: [f64; 2]) -> String {
    hs(&s.execute("xline", &json!({"base": base, "through": through})).unwrap())
}

fn ray(s: &mut Session, base: [f64; 2], through: [f64; 2]) -> String {
    hs(&s.execute("ray", &json!({"base": base, "through": through})).unwrap())
}

fn r(v: f64) -> f64 {
    (v * 1e6).round() / 1e6 + 0.0
}

/// One object as text, lines with their ends in a fixed order.
fn show(s: &Session, h: &str) -> String {
    let e = s.doc().unwrap().entity(handle(h)).map(|e| e.kind.clone());
    match e {
        Some(EntityKind::Line(l)) => {
            let (a, b) = ((r(l.a.x), r(l.a.y)), (r(l.b.x), r(l.b.y)));
            let (a, b) = if a <= b { (a, b) } else { (b, a) };
            format!("LINE {a:?} {b:?}")
        }
        Some(EntityKind::Ray(k)) => format!("RAY {:?} {:?}", (r(k.base.x), r(k.base.y)), (r(k.dir.x), r(k.dir.y))),
        Some(EntityKind::XLine(k)) => format!("XLINE {:?} {:?}", (r(k.base.x), r(k.base.y)), (r(k.dir.x), r(k.dir.y))),
        Some(EntityKind::Arc(_)) => "ARC".to_string(),
        Some(k) => format!("{k:?}"),
        None => "gone".to_string(),
    }
}

fn count(s: &Session) -> usize {
    s.doc().unwrap().model.iter().count()
}

/// `TRIM` of `h` at `pick`, against the edges `edges` only.
fn trim(s: &mut Session, h: &str, pick: [f64; 2], edges: &[&str]) -> Result<Value, EngineError> {
    s.execute("trim", &json!({"handle": h, "pick": pick, "edges": edges}))
}

fn handles(v: &Value) -> Vec<String> {
    v["handles"].as_array().unwrap().iter().map(|h| h.as_str().unwrap().to_string()).collect()
}

// ---------------------------------------------------------------- TRIM

#[test]
fn trimming_an_xline_at_one_edge_leaves_a_ray() {
    for (pick, want) in [([15.0, 0.0], "RAY (10.0, 0.0) (-1.0, 0.0)"), ([5.0, 0.0], "RAY (10.0, 0.0) (1.0, 0.0)")] {
        let mut s = Session::new();
        let edge = vline(&mut s, 10.0);
        let x = xline(&mut s, [0.0, 0.0], [1.0, 0.0]);
        let made = handles(&trim(&mut s, &x, pick, &[&edge]).unwrap());
        // The xline keeps its handle: it is the ray.
        assert_eq!(made, vec![x.clone()]);
        assert_eq!(show(&s, &x), want, "pick {pick:?}");
        assert_eq!(count(&s), 2);
    }
}

#[test]
fn trimming_an_xline_between_two_edges_leaves_two_rays() {
    let mut s = Session::new();
    let (e1, e2) = (vline(&mut s, 0.0), vline(&mut s, 10.0));
    let x = xline(&mut s, [-5.0, 0.0], [1.0, 0.0]);
    let made = handles(&trim(&mut s, &x, [5.0, 0.0], &[&e1, &e2]).unwrap());
    assert_eq!(made.len(), 2);
    assert_eq!(made[0], x);
    assert_eq!(show(&s, &made[0]), "RAY (0.0, 0.0) (-1.0, 0.0)");
    assert_eq!(show(&s, &made[1]), "RAY (10.0, 0.0) (1.0, 0.0)");
    assert_eq!(count(&s), 4);
}

#[test]
fn trimming_a_ray_leaves_a_line_or_a_ray() {
    let mut s = Session::new();
    let edge = vline(&mut s, 10.0);
    let a = ray(&mut s, [0.0, 0.0], [1.0, 0.0]);
    // Past the edge goes: the piece with the base is a line.
    trim(&mut s, &a, [15.0, 0.0], &[&edge]).unwrap();
    assert_eq!(show(&s, &a), "LINE (0.0, 0.0) (10.0, 0.0)");
    // The base's side goes: what runs on is a ray from the edge.
    let b = ray(&mut s, [0.0, 3.0], [1.0, 3.0]);
    trim(&mut s, &b, [5.0, 3.0], &[&edge]).unwrap();
    assert_eq!(show(&s, &b), "RAY (10.0, 3.0) (1.0, 0.0)");
}

#[test]
fn trimming_a_ray_between_two_edges_leaves_a_line_and_a_ray() {
    let mut s = Session::new();
    let (e1, e2) = (vline(&mut s, 4.0), vline(&mut s, 10.0));
    let a = ray(&mut s, [0.0, 0.0], [1.0, 0.0]);
    let made = handles(&trim(&mut s, &a, [7.0, 0.0], &[&e1, &e2]).unwrap());
    assert_eq!(made.len(), 2);
    assert_eq!(show(&s, &made[0]), "LINE (0.0, 0.0) (4.0, 0.0)");
    assert_eq!(show(&s, &made[1]), "RAY (10.0, 0.0) (1.0, 0.0)");
}

#[test]
fn an_arc_and_a_circle_cut_an_xline_where_they_are() {
    let mut s = Session::new();
    // The circle crosses y = 1 at x = 10 -+ sqrt(8).
    let circle = hs(&s.execute("circle", &json!({"center": [10, 0], "radius": 3})).unwrap());
    let x = xline(&mut s, [0.0, 1.0], [1.0, 1.0]);
    let made = handles(&trim(&mut s, &x, [10.0, 1.0], &[&circle]).unwrap());
    let w = 8f64.sqrt();
    assert_eq!(show(&s, &made[0]), format!("RAY ({:?}, 1.0) (-1.0, 0.0)", r(10.0 - w)));
    assert_eq!(show(&s, &made[1]), format!("RAY ({:?}, 1.0) (1.0, 0.0)", r(10.0 + w)));

    // An arc is an edge only where it is: the upper half meets y = 1 twice, the lower half never.
    let mut s = Session::new();
    let upper = hs(&s.execute("arc", &json!({"center": [10, 0], "radius": 3, "start": 0, "end": 180})).unwrap());
    let lower = hs(&s.execute("arc", &json!({"center": [10, 0], "radius": 3, "start": 180, "end": 360})).unwrap());
    let x = xline(&mut s, [0.0, 1.0], [1.0, 1.0]);
    let err = trim(&mut s, &x, [10.0, 1.0], &[&lower]).unwrap_err();
    assert!(err.to_string().contains("does not intersect a cutting edge"), "{err}");
    assert_eq!(show(&s, &x), "XLINE (0.0, 1.0) (1.0, 0.0)");
    assert_eq!(trim(&mut s, &x, [10.0, 1.0], &[&upper]).map(|v| handles(&v).len()).unwrap(), 2);
}

#[test]
fn a_ray_used_as_an_edge_does_not_cut_behind_its_base() {
    let mut s = Session::new();
    let edge = ray(&mut s, [10.0, 5.0], [10.0, 6.0]);
    let below = hs(&s.execute("line", &json!({"points": [[0, 0], [20, 0]]})).unwrap());
    let err = trim(&mut s, &below, [15.0, 0.0], &[&edge]).unwrap_err();
    assert!(err.to_string().contains("does not intersect a cutting edge"), "{err}");
    let above = hs(&s.execute("line", &json!({"points": [[0, 10], [20, 10]]})).unwrap());
    trim(&mut s, &above, [15.0, 10.0], &[&edge]).unwrap();
    assert_eq!(show(&s, &above), "LINE (0.0, 10.0) (10.0, 10.0)");
}

#[test]
fn an_xline_used_as_an_edge_cuts_both_ways() {
    let mut s = Session::new();
    let edge = xline(&mut s, [10.0, 5.0], [10.0, 6.0]);
    for y in [-40.0, 0.0, 40.0] {
        let l = hs(&s.execute("line", &json!({"points": [[0, y], [20, y]]})).unwrap());
        trim(&mut s, &l, [15.0, y], &[&edge]).unwrap();
        assert_eq!(show(&s, &l), format!("LINE (0.0, {y:?}) (10.0, {y:?})"));
    }
}

#[test]
fn a_pick_on_the_cut_trims_nothing_in_either_mode() {
    for mode in ["standard", "quick"] {
        let mut s = Session::new();
        let edge = vline(&mut s, 10.0);
        let x = xline(&mut s, [0.0, 0.0], [1.0, 0.0]);
        let err = s.execute("trim", &json!({"handle": x, "pick": [10, 0], "edges": [edge], "mode": mode})).unwrap_err();
        assert!(err.to_string().contains("on the cut"), "{err}");
        // Quick mode erases an object no edge crosses, not one it crosses at the pick.
        assert_eq!(show(&s, &x), "XLINE (0.0, 0.0) (1.0, 0.0)", "{mode}");
    }
}

#[test]
fn quick_mode_erases_an_xline_no_edge_crosses_like_any_other_object() {
    let mut s = Session::new();
    let edge = vline(&mut s, 10.0);
    // Parallel to the edge: it never meets it.
    let x = xline(&mut s, [3.0, 0.0], [3.0, 1.0]);
    let err = s.execute("trim", &json!({"handle": x, "pick": [3, 4], "edges": [edge]})).unwrap_err();
    assert!(err.to_string().contains("does not intersect a cutting edge"), "{err}");
    assert_eq!(show(&s, &x), "XLINE (3.0, 0.0) (0.0, 1.0)");
    s.execute("trim", &json!({"handle": x, "pick": [3, 4], "edges": [edge], "mode": "quick"})).unwrap();
    assert_eq!(show(&s, &x), "gone");
}

#[test]
fn a_cut_is_exact_near_and_far_from_the_origin() {
    // An xline at 30 degrees and a vertical edge at 123.456 from its base: the cut must land on
    // the edge. Far from the origin the coordinates themselves carry less precision.
    for (origin, tol) in [(0.0, 1e-10), (1e6, 1e-8)] {
        let mut s = Session::new();
        let x = hs(&s.execute("xline", &json!({"base": [origin, origin], "angle": 30})).unwrap());
        let edge = tall(&mut s, origin + 123.456, origin);
        let pick = [origin + 100.0, origin + 100.0 * 30f64.to_radians().tan()];
        trim(&mut s, &x, pick, &[&edge]).unwrap();
        let Some(EntityKind::Ray(k)) = s.doc().unwrap().entity(handle(&x)).map(|e| e.kind.clone()) else { panic!("not a ray") };
        assert!((k.base.x - (origin + 123.456)).abs() < tol, "origin {origin}: {}", k.base.x - (origin + 123.456));
    }
}

#[test]
fn the_ray_a_trim_leaves_does_not_see_its_own_edge_as_a_cut() {
    let mut s = Session::new();
    let x = hs(&s.execute("xline", &json!({"base": [0, 0], "angle": 30})).unwrap());
    let (e1, e2) = (tall(&mut s, 123.456, 0.0), tall(&mut s, 200.0, 0.0));
    let tan = 30f64.to_radians().tan();
    trim(&mut s, &x, [100.0, 100.0 * tan], &[&e1, &e2]).unwrap();
    // The ray now starts on e1. Trimming again, between its base and e2, cuts only at e2.
    trim(&mut s, &x, [160.0, 160.0 * tan], &[&e1, &e2]).unwrap();
    let Some(EntityKind::Ray(k)) = s.doc().unwrap().entity(handle(&x)).map(|e| e.kind.clone()) else { panic!("not a ray") };
    assert!((k.base.x - 200.0).abs() < 1e-9, "{}", k.base.x);
    assert_eq!(count(&s), 3);
}

#[test]
fn quick_trim_with_every_object_as_an_edge_trims_an_xline() {
    // No `edges`: all objects cut, as the interactive command's Quick mode does.
    let mut s = Session::new();
    vline(&mut s, 10.0);
    let x = xline(&mut s, [0.0, 0.0], [1.0, 0.0]);
    s.execute("trim", &json!({"handle": x, "pick": [15, 0]})).unwrap();
    assert_eq!(show(&s, &x), "RAY (10.0, 0.0) (-1.0, 0.0)");
}

#[test]
fn fence_and_crossing_trim_an_xline() {
    for form in [json!({"fence": [[15, -5], [15, 5]]}), json!({"crossing": [[14, -1], [16, 1]]})] {
        let mut s = Session::new();
        let edge = vline(&mut s, 10.0);
        let x = xline(&mut s, [0.0, 0.0], [1.0, 0.0]);
        let mut p = form.clone();
        p["edges"] = json!([edge]);
        p["mode"] = json!("standard");
        s.execute("trim", &p).unwrap();
        assert_eq!(show(&s, &x), "RAY (10.0, 0.0) (-1.0, 0.0)", "{form}");
    }
}

#[test]
fn the_interactive_trim_can_be_undone() {
    let mut s = Session::new();
    vline(&mut s, 10.0);
    let x = xline(&mut s, [0.0, 0.0], [1.0, 0.0]);
    s.start("trim").unwrap();
    s.input(Input::Point(Vec2::new(15.0, 0.0))).unwrap();
    assert_eq!(show(&s, &x), "RAY (10.0, 0.0) (-1.0, 0.0)");
    s.input(Input::Keyword("Undo".into())).unwrap();
    assert_eq!(show(&s, &x), "XLINE (0.0, 0.0) (1.0, 0.0)");
    s.input(Input::Enter).unwrap();
    assert!(s.running.is_none());
}

#[test]
fn a_trimmed_xline_survives_a_dxf_round_trip() {
    let mut s = Session::new();
    let edge = vline(&mut s, 10.0);
    let x = xline(&mut s, [0.0, 0.0], [1.0, 0.0]);
    let a = ray(&mut s, [0.0, 4.0], [1.0, 4.0]);
    trim(&mut s, &x, [15.0, 0.0], &[&edge]).unwrap();
    trim(&mut s, &a, [15.0, 4.0], &[&edge]).unwrap();
    let back = draftcraft_io::read_dxf(draftcraft_io::write_dxf(s.doc().unwrap()).as_bytes()).unwrap();
    let kinds: Vec<String> = back.model.iter().map(|e| format!("{:?}", std::mem::discriminant(&e.kind))).collect();
    assert_eq!(kinds.len(), 3);
    let rays: Vec<&RayLine> = back.model.iter().filter_map(|e| if let EntityKind::Ray(k) = &e.kind { Some(k) } else { None }).collect();
    assert_eq!(rays.len(), 1);
    assert!((rays[0].base.x - 10.0).abs() < 1e-9 && rays[0].dir.x < 0.0);
}

#[test]
fn objects_on_a_locked_layer_are_left_alone() {
    let mut s = Session::new();
    let edge = vline(&mut s, 10.0);
    let x = xline(&mut s, [0.0, 0.0], [1.0, 0.0]);
    s.execute("layer.set", &json!({"name": "0", "locked": true})).unwrap();
    let err = trim(&mut s, &x, [15.0, 0.0], &[&edge]).unwrap_err();
    assert!(err.to_string().contains("locked layer"), "{err}");
    assert_eq!(show(&s, &x), "XLINE (0.0, 0.0) (1.0, 0.0)");
}

// ---------------------------------------------------------------- EXTEND

#[test]
fn extending_a_ray_runs_its_base_back_to_the_edge() {
    let mut s = Session::new();
    let edge = vline(&mut s, 10.0);
    let a = ray(&mut s, [15.0, 0.0], [16.0, 0.0]);
    s.execute("extend", &json!({"handle": a, "pick": [16, 0], "edges": [edge]})).unwrap();
    assert_eq!(show(&s, &a), "RAY (10.0, 0.0) (1.0, 0.0)");
    // An edge ahead of the base is not behind it: nothing to extend to.
    let b = ray(&mut s, [5.0, 3.0], [6.0, 3.0]);
    let err = s.execute("extend", &json!({"handle": b, "pick": [6, 3], "edges": [edge]})).unwrap_err();
    assert!(err.to_string().contains("does not intersect an edge"), "{err}");
    assert_eq!(show(&s, &b), "RAY (5.0, 3.0) (1.0, 0.0)");
}

#[test]
fn an_xline_has_no_end_to_extend() {
    let mut s = Session::new();
    let edge = vline(&mut s, 10.0);
    let x = xline(&mut s, [0.0, 0.0], [1.0, 0.0]);
    let err = s.execute("extend", &json!({"handle": x, "pick": [5, 0], "edges": [edge]})).unwrap_err();
    assert!(err.to_string().contains("no end"), "{err}");
    assert_eq!(show(&s, &x), "XLINE (0.0, 0.0) (1.0, 0.0)");
}

// ---------------------------------------------------------------- FILLET and CHAMFER

fn fillet(s: &mut Session, cmd: &str, h1: &str, p1: [f64; 2], h2: &str, p2: [f64; 2], extra: Value) -> Result<Value, EngineError> {
    let mut p = json!({"h1": h1, "h2": h2, "p1": p1, "p2": p2});
    for (k, v) in extra.as_object().unwrap() {
        p[k] = v.clone();
    }
    s.execute(cmd, &p)
}

/// A vertical line from y = -2 to y = 12 at x = 10, and a ray from the origin along +x.
fn corner(s: &mut Session) -> (String, String) {
    let v = hs(&s.execute("line", &json!({"points": [[10, -2], [10, 12]]})).unwrap());
    let a = ray(s, [0.0, 0.0], [1.0, 0.0]);
    (a, v)
}

#[test]
fn fillet_a_ray_with_a_line() {
    // Base side kept: the ray becomes a line to the corner; the line is cut to it, on its picked side.
    let mut s = Session::new();
    let (a, v) = corner(&mut s);
    fillet(&mut s, "fillet", &a, [5.0, 0.0], &v, [10.0, 5.0], json!({"radius": 0})).unwrap();
    assert_eq!(show(&s, &a), "LINE (0.0, 0.0) (10.0, 0.0)");
    assert_eq!(show(&s, &v), "LINE (10.0, 0.0) (10.0, 12.0)");
    // The side that runs on kept: a ray from the corner.
    let mut s = Session::new();
    let (a, v) = corner(&mut s);
    fillet(&mut s, "fillet", &a, [15.0, 0.0], &v, [10.0, 5.0], json!({"radius": 0})).unwrap();
    assert_eq!(show(&s, &a), "RAY (10.0, 0.0) (1.0, 0.0)");
}

#[test]
fn fillet_an_xline_with_a_line_and_two_xlines() {
    let mut s = Session::new();
    let v = hs(&s.execute("line", &json!({"points": [[10, -2], [10, 12]]})).unwrap());
    let x = xline(&mut s, [0.0, 0.0], [1.0, 0.0]);
    let arc = fillet(&mut s, "fillet", &x, [5.0, 0.0], &v, [10.0, 5.0], json!({"radius": 1})).unwrap();
    assert!(arc["arc"].is_string(), "{arc}");
    // The xline is a ray running away from the corner, from the arc's tangent point.
    assert_eq!(show(&s, &x), "RAY (9.0, 0.0) (-1.0, 0.0)");
    assert_eq!(show(&s, &v), "LINE (10.0, 1.0) (10.0, 12.0)");
    assert_eq!(count(&s), 3);

    let mut s = Session::new();
    let a = xline(&mut s, [0.0, 0.0], [1.0, 0.0]);
    let b = xline(&mut s, [10.0, 0.0], [10.0, 1.0]);
    fillet(&mut s, "fillet", &a, [5.0, 0.0], &b, [10.0, 5.0], json!({"radius": 0})).unwrap();
    assert_eq!(show(&s, &a), "RAY (10.0, 0.0) (-1.0, 0.0)");
    assert_eq!(show(&s, &b), "RAY (10.0, 0.0) (0.0, 1.0)");
    assert_eq!(count(&s), 2);
}

#[test]
fn chamfer_a_ray_and_an_xline() {
    let mut s = Session::new();
    let v = hs(&s.execute("line", &json!({"points": [[10, -2], [10, 12]]})).unwrap());
    let x = xline(&mut s, [0.0, 0.0], [1.0, 0.0]);
    fillet(&mut s, "chamfer", &x, [5.0, 0.0], &v, [10.0, 5.0], json!({"d1": 2, "d2": 2})).unwrap();
    assert_eq!(show(&s, &x), "RAY (8.0, 0.0) (-1.0, 0.0)");
    assert_eq!(show(&s, &v), "LINE (10.0, 2.0) (10.0, 12.0)");
    assert_eq!(count(&s), 3);

    let mut s = Session::new();
    let (a, v) = corner(&mut s);
    fillet(&mut s, "chamfer", &a, [15.0, 0.0], &v, [10.0, 5.0], json!({"d1": 2, "d2": 2})).unwrap();
    assert_eq!(show(&s, &a), "RAY (12.0, 0.0) (1.0, 0.0)");
    assert_eq!(show(&s, &v), "LINE (10.0, 2.0) (10.0, 12.0)");
}

#[test]
fn fillet_without_trim_leaves_the_ray_and_the_xline_as_they_were() {
    for cmd in ["fillet", "chamfer"] {
        let mut s = Session::new();
        let a = xline(&mut s, [0.0, 0.0], [1.0, 0.0]);
        let b = ray(&mut s, [10.0, 0.0], [10.0, 1.0]);
        fillet(&mut s, cmd, &a, [5.0, 0.0], &b, [10.0, 5.0], json!({"radius": 1, "d1": 1, "d2": 1, "trim": false})).unwrap();
        assert_eq!(show(&s, &a), "XLINE (0.0, 0.0) (1.0, 0.0)", "{cmd}");
        assert_eq!(show(&s, &b), "RAY (10.0, 0.0) (0.0, 1.0)", "{cmd}");
        assert_eq!(count(&s), 3, "{cmd}");
    }
}

#[test]
fn fillet_refuses_what_it_cannot_do_and_leaves_the_drawing_as_it_was() {
    let mut s = Session::new();
    let x = xline(&mut s, [0.0, 0.0], [1.0, 0.0]);
    let parallel = xline(&mut s, [0.0, 5.0], [1.0, 5.0]);
    let circle = hs(&s.execute("circle", &json!({"center": [10, 0], "radius": 3})).unwrap());
    let before = format!("{:?}", s.doc().unwrap().model.iter().map(|e| (e.handle, e.kind.clone())).collect::<Vec<_>>());
    let err = fillet(&mut s, "fillet", &x, [5.0, 0.0], &parallel, [5.0, 5.0], json!({"radius": 1})).unwrap_err();
    assert!(err.to_string().contains("parallel"), "{err}");
    // A ray or xline with an arc or circle: not offered, and said so.
    let err = fillet(&mut s, "fillet", &x, [5.0, 0.0], &circle, [10.0, 3.0], json!({"radius": 1})).unwrap_err();
    assert!(err.to_string().contains("rays and xlines"), "{err}");
    let err = fillet(&mut s, "chamfer", &x, [5.0, 0.0], &circle, [10.0, 3.0], json!({"d1": 1, "d2": 1})).unwrap_err();
    assert!(err.to_string().contains("rays and xlines"), "{err}");
    let after = format!("{:?}", s.doc().unwrap().model.iter().map(|e| (e.handle, e.kind.clone())).collect::<Vec<_>>());
    assert_eq!(before, after);
}

// ---------------------------------------------------------------- hostile objects

/// A ray or xline as a file can hold it: anything in its base and direction.
fn set(s: &mut Session, h: &str, xline: bool, base: [f64; 3], dir: [f64; 3]) {
    let rl = RayLine { base: Vec3::new(base[0], base[1], base[2]), dir: Vec3::new(dir[0], dir[1], dir[2]) };
    s.doc_mut().unwrap().modify_entity(handle(h), |e| e.kind = if xline { EntityKind::XLine(rl) } else { EntityKind::Ray(rl) }).unwrap();
}

#[test]
fn a_ray_or_xline_with_a_hostile_base_or_direction_is_refused_never_a_panic() {
    let bad: [([f64; 3], [f64; 3]); 7] = [
        ([f64::NAN, 0.0, 0.0], [1.0, 0.0, 0.0]),
        ([0.0, f64::INFINITY, 0.0], [1.0, 0.0, 0.0]),
        ([0.0, 0.0, 0.0], [0.0, 0.0, 0.0]),
        ([0.0, 0.0, 0.0], [f64::NAN, 1.0, 0.0]),
        ([0.0, 0.0, 0.0], [f64::INFINITY, 0.0, 0.0]),
        ([1e300, 1e300, 0.0], [1.0, 1.0, 0.0]),
        ([0.0, 0.0, 0.0], [1e-300, 0.0, 0.0]),
    ];
    for xl in [false, true] {
        for (base, dir) in bad {
            let mut s = Session::new();
            let edge = vline(&mut s, 10.0);
            let other = vline(&mut s, 20.0);
            let h = ray(&mut s, [0.0, 0.0], [1.0, 0.0]);
            set(&mut s, &h, xl, base, dir);
            let results = [
                trim(&mut s, &h, [5.0, 0.0], &[&edge]).map(|_| ()),
                s.execute("extend", &json!({"handle": h, "pick": [5, 0], "edges": [edge]})).map(|_| ()),
                fillet(&mut s, "fillet", &h, [5.0, 0.0], &other, [20.0, 5.0], json!({"radius": 1})).map(|_| ()),
                fillet(&mut s, "chamfer", &h, [5.0, 0.0], &other, [20.0, 5.0], json!({"d1": 1, "d2": 1})).map(|_| ()),
            ];
            for r in results {
                assert!(!matches!(r, Err(EngineError::Internal(..))), "{xl} {base:?} {dir:?}: {r:?}");
            }
            // Nothing the drawing holds became less usable: every object is still readable.
            assert!(s.doc().unwrap().model.iter().count() >= 3);
        }
    }
}
