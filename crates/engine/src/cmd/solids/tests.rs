use draftcraft_doc::{EntityKind, Solid3d};
use draftcraft_geom::Vec3;
use serde_json::{Value, json};

use crate::Session;

fn solid(s: &Session, h: &str) -> Solid3d {
    let d = s.doc().unwrap();
    let e = d.model.iter().find(|e| e.handle.hex() == h).unwrap_or_else(|| panic!("no entity {h}"));
    match &e.kind {
        EntityKind::Solid3d(so) => so.clone(),
        other => panic!("not a solid: {other:?}"),
    }
}

fn h(r: &Value) -> String {
    r["handle"].as_str().unwrap().to_string()
}

fn count(s: &Session, name: &str) -> usize {
    s.doc().unwrap().model.iter().filter(|e| e.kind.type_name() == name).count()
}

fn near(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol * b.abs().max(1.0)
}

#[test]
fn primitives_by_json() {
    let mut s = Session::new();
    let b = s.execute("box", &json!({"corner1": [10, 10], "corner2": [12, 13], "height": 4})).unwrap();
    assert!(near(solid(&s, &h(&b)).volume, 24.0, 1e-9));
    let c = s.execute("cylinder", &json!({"center": [0, 0], "radius": 1, "height": 2})).unwrap();
    assert!(near(solid(&s, &h(&c)).volume, std::f64::consts::TAU, 1e-3));
    let sp = s.execute("sphere", &json!({"center": [5, 5, 5], "radius": 1})).unwrap();
    assert!(near(solid(&s, &h(&sp)).volume, 4.0 / 3.0 * std::f64::consts::PI, 1e-3));
    let w = s.execute("wedge", &json!({"corner1": [0, 0], "corner2": [2, 3], "height": 4})).unwrap();
    assert!(near(solid(&s, &h(&w)).volume, 12.0, 1e-9));
    let t = s.execute("torus", &json!({"center": [0, 0], "radius": 3, "tubeRadius": 1})).unwrap();
    assert!(near(solid(&s, &h(&t)).volume, 2.0 * std::f64::consts::PI.powi(2) * 3.0, 1e-3));
    let k = s.execute("cone", &json!({"center": [0, 0], "radius": 1, "height": 3})).unwrap();
    assert!(near(solid(&s, &h(&k)).volume, std::f64::consts::PI, 1e-3));
    // The box sits where it was drawn: its plan edges span 10..12 x 10..13.
    let so = solid(&s, &h(&b));
    let xs: Vec<f64> = so.plan_segments().iter().flat_map(|(a, b)| [a.x, b.x]).collect();
    assert!(xs.iter().all(|x| (9.999..=12.001).contains(x)), "{xs:?}");
}

#[test]
fn bad_primitive_input_is_an_error_not_a_crash() {
    let mut s = Session::new();
    for (id, p) in [
        ("box", json!({"corner1": [0, 0], "corner2": [0, 0], "height": 1})),
        ("box", json!({"corner1": [0, 0], "corner2": [1, 1], "height": f64::MAX})),
        ("cylinder", json!({"center": [0, 0], "radius": -1, "height": 2})),
        ("sphere", json!({"center": [0, 0], "radius": 0})),
        ("torus", json!({"center": [0, 0], "radius": 1, "tubeRadius": 2})),
        ("sphere", json!({"center": ["a", 0], "radius": 1})),
    ] {
        assert!(s.execute(id, &p).is_err(), "{id} {p}");
    }
    assert_eq!(count(&s, "3D Solid"), 0);
}

#[test]
fn box_at_the_command_line() {
    let mut s = Session::new();
    s.cmdline("box 0,0 2,3 4").unwrap();
    let d = s.doc().unwrap();
    let so = match &d.model.last().unwrap().kind {
        EntityKind::Solid3d(so) => so.clone(),
        other => panic!("{other:?}"),
    };
    assert!(near(so.volume, 24.0, 1e-9));
    // A first corner typed with a height puts the box there; so does a sphere's centre. (A
    // primitive's body is made around that point and placed there.)
    let last = |s: &Session| match s.doc().ok().and_then(|d| d.model.last()).map(|e| e.kind.clone()) {
        Some(EntityKind::Solid3d(so)) => (so.world(Vec3::ZERO).z, so.volume),
        _ => (f64::NAN, f64::NAN),
    };
    s.cmdline("box 0,0,10 5,5 3").unwrap();
    let (z, v) = last(&s);
    assert!(near(z, 10.0, 1e-9) && near(v, 75.0, 1e-9), "{z} {v}");
    s.cmdline("sphere 0,0,20 2").unwrap();
    let (z, _) = last(&s);
    assert!(near(z, 20.0, 1e-9), "{z}");
}

#[test]
fn extrude_and_revolve_profiles() {
    let mut s = Session::new();
    let pl = s.execute("rectang", &json!({"p1": [0, 0], "p2": [4, 2]})).unwrap();
    let r = s.execute("extrude", &json!({"handles": [h(&pl)], "height": 3})).unwrap();
    let hs = r["handles"].as_array().unwrap();
    assert_eq!(hs.len(), 1);
    assert!(near(solid(&s, hs[0].as_str().unwrap()).volume, 24.0, 1e-9));
    // The profile is gone (DELOBJ).
    assert_eq!(count(&s, "Polyline"), 0);

    let c = s.execute("circle", &json!({"center": [10, 0], "radius": 1})).unwrap();
    let r = s.execute("extrude", &json!({"handles": [h(&c)], "height": 2, "keepProfiles": true})).unwrap();
    let so = solid(&s, r["handles"][0].as_str().unwrap());
    assert!(near(so.volume, std::f64::consts::TAU, 1e-3));
    assert_eq!(count(&s, "Circle"), 1);

    // A unit square 2 from the Y axis, turned about it: a ring of volume 2π · 2.5 · 1.
    let sq = s.execute("rectang", &json!({"p1": [2, 0], "p2": [3, 1]})).unwrap();
    let r = s.execute("revolve", &json!({"handles": [h(&sq)], "axisStart": [0, 0], "axisEnd": [0, 1]})).unwrap();
    let so = solid(&s, r["handles"][0].as_str().unwrap());
    assert!(near(so.volume, std::f64::consts::TAU * 2.5, 1e-3), "{}", so.volume);

    // Open curves aren't profiles.
    s.execute("line", &json!({"points": [[0, 0], [1, 1]]})).unwrap();
    let l = s.doc().unwrap().model.last().unwrap().handle.hex();
    assert!(s.execute("extrude", &json!({"handles": [l], "height": 1})).is_err());
}

/// A region's holes: a round outer loop keeps its hole (a washer, not a disk), and with an island
/// inside a hole, each hole goes to the loop just around it.
#[test]
fn regions_keep_their_holes_when_extruded() {
    use draftcraft_doc::{Common, HatchLoop, Region, Space};
    use draftcraft_geom::{PolyVertex, Vec2};
    let v = |x: f64, y: f64, bulge: f64| PolyVertex { p: Vec2::new(x, y), bulge, start_width: 0.0, end_width: 0.0 };
    let lp = |vertices: Vec<PolyVertex>, outer: bool| HatchLoop { vertices, edges: Vec::new(), outer, sources: Vec::new() };
    let circle = |r: f64, outer: bool| lp(vec![v(r, 0.0, 1.0), v(-r, 0.0, 1.0)], outer);
    let square = |a: f64, b: f64, outer: bool| lp(vec![v(a, a, 0.0), v(b, a, 0.0), v(b, b, 0.0), v(a, b, 0.0)], outer);
    let mut s = Session::new();
    let mut add =
        |loops: Vec<HatchLoop>| s.doc_mut().unwrap().add(&Space::Model, Common::default(), EntityKind::Region(Region { loops })).unwrap().hex();
    let washer = add(vec![circle(3.0, true), circle(1.0, false)]);
    let nested = add(vec![square(0.0, 10.0, true), square(1.0, 9.0, false), square(2.0, 8.0, true), square(3.0, 7.0, false)]);
    let r = s.execute("extrude", &json!({"handles": [washer], "height": 2})).unwrap();
    let so = solid(&s, r["handles"][0].as_str().unwrap());
    let want = std::f64::consts::PI * (9.0 - 1.0) * 2.0;
    assert!(near(so.volume, want, 1e-6 * want), "{} vs {want}", so.volume);
    let r = s.execute("extrude", &json!({"handles": [nested], "height": 1})).unwrap();
    let total: f64 = r["handles"].as_array().unwrap().iter().map(|x| solid(&s, x.as_str().unwrap()).volume).sum();
    assert!(near(total, 100.0 - 64.0 + 36.0 - 16.0, 1e-9), "{total}");
}

#[test]
fn booleans_through_the_region_commands() {
    let mut s = Session::new();
    let a = h(&s.execute("box", &json!({"corner1": [0, 0], "corner2": [10, 10], "height": 10})).unwrap());
    let b = h(&s.execute("box", &json!({"corner1": [5, 5], "corner2": [15, 15], "height": 10})).unwrap());
    let r = s.execute("union", &json!({"handles": [a, b]})).unwrap();
    assert_eq!(h(&r), a);
    assert!(near(solid(&s, &a).volume, 1750.0, 1e-9));
    assert_eq!(count(&s, "3D Solid"), 1);

    let c = h(&s.execute("cylinder", &json!({"center": [2, 2], "radius": 1, "height": 10})).unwrap());
    s.execute("subtract", &json!({"from": [a], "remove": [c]})).unwrap();
    assert!(near(solid(&s, &a).volume, 1750.0 - 10.0 * std::f64::consts::PI, 1e-3));

    let d = h(&s.execute("box", &json!({"corner1": [0, 0], "corner2": [1, 1], "height": 1})).unwrap());
    let e = h(&s.execute("box", &json!({"corner1": [5, 5], "corner2": [6, 6], "height": 1})).unwrap());
    let r = s.execute("intersect", &json!({"handles": [d, e]})).unwrap();
    assert!(r["handle"].is_null());
    assert!(s.doc().unwrap().model.iter().all(|x| x.handle.hex() != d && x.handle.hex() != e));
}

#[test]
fn moved_solids_still_combine() {
    let mut s = Session::new();
    let a = h(&s.execute("box", &json!({"corner1": [0, 0], "corner2": [2, 2], "height": 2})).unwrap());
    let b = h(&s.execute("box", &json!({"corner1": [0, 0], "corner2": [2, 2], "height": 2})).unwrap());
    s.execute("move", &json!({"handles": [b], "from": [0, 0], "to": [1, 1]})).unwrap();
    s.execute("rotate", &json!({"handles": [a], "base": [1, 1], "angle": 90})).unwrap();
    s.execute("intersect", &json!({"handles": [a, b]})).unwrap();
    assert!(near(solid(&s, &a).volume, 2.0, 1e-9), "{}", solid(&s, &a).volume);
}

#[test]
fn massprop_of_a_solid() {
    let mut s = Session::new();
    let a = h(&s.execute("box", &json!({"corner1": [1, 2], "corner2": [3, 6], "height": 1})).unwrap());
    let r = s.execute("massprop", &json!({"handles": [a]})).unwrap();
    let m = &r["solids"][0];
    assert!(near(m["volume"].as_f64().unwrap(), 8.0, 1e-9));
    assert!(near(m["centroid"][0].as_f64().unwrap(), 2.0, 1e-9));
    assert!(near(m["centroid"][1].as_f64().unwrap(), 4.0, 1e-9));
    assert!(near(m["centroid"][2].as_f64().unwrap(), 0.5, 1e-9));
    // A 2 x 4 x 1 box: Ixx about its centroid is m (4² + 1²) / 12, about the origin that plus
    // m (cy² + cz²); Ixy about the origin is m cx cy.
    assert!(near(m["centroidMoments"][0].as_f64().unwrap(), 8.0 * 17.0 / 12.0, 1e-6), "{m}");
    assert!(near(m["momentsOfInertia"][0].as_f64().unwrap(), 8.0 * 17.0 / 12.0 + 8.0 * 16.25, 1e-6), "{m}");
    assert!(near(m["productsOfInertia"]["xy"].as_f64().unwrap(), 64.0, 1e-6), "{m}");
    assert!(r["message"].as_str().unwrap().contains("SOLIDS"));
    assert!(r["message"].as_str().unwrap().contains("Moments of inertia"));
}

#[test]
fn slice_keeps_both_or_one_side() {
    let mut s = Session::new();
    let a = h(&s.execute("box", &json!({"corner1": [0, 0], "corner2": [10, 2], "height": 2})).unwrap());
    let r = s.execute("slice", &json!({"handles": [a], "origin": [4, 0, 0], "normal": [1, 0, 0]})).unwrap();
    assert_eq!(r["handles"].as_array().unwrap().len(), 2);
    let total: f64 = r["handles"].as_array().unwrap().iter().map(|x| solid(&s, x.as_str().unwrap()).volume).sum();
    assert!(near(total, 40.0, 1e-9));
    let b = h(&s.execute("box", &json!({"corner1": [0, 0], "corner2": [10, 2], "height": 2})).unwrap());
    s.execute("slice", &json!({"handles": [b], "points": [[4, -1], [4, 5]], "keep": [9, 1, 1]})).unwrap();
    assert!(near(solid(&s, &b).volume, 24.0, 1e-9));
}

#[test]
fn slice_xy_takes_the_typed_height_and_side() {
    // Review of PR 20: the XY plane was always at Z=0 and the upper part always kept.
    let run = |side: &str| {
        let mut s = Session::new();
        let a = h(&s.execute("box", &json!({"corner1": [0, 0], "corner2": [10, 10], "height": 10})).unwrap());
        s.set_selection(Vec::new());
        s.cmdline("slice").unwrap();
        s.cmdline("10,5").unwrap();
        s.cmdline("").unwrap();
        s.cmdline("xy").unwrap();
        s.cmdline("0,0,3").unwrap();
        s.cmdline(side).unwrap();
        (s.running.is_some(), solid(&s, &a).volume, s, a)
    };
    // Below the plane at Z=3: the lower part.
    let (_, v, ..) = run("1,1,1");
    assert!(near(v, 300.0, 1e-6), "{v}");
    // Above it.
    let (_, v, ..) = run("1,1,9");
    assert!(near(v, 700.0, 1e-6), "{v}");
    // A point picked in plan (Z=0) is below.
    let (_, v, ..) = run("1,1");
    assert!(near(v, 300.0, 1e-6), "{v}");
    // On the plane: asked again, nothing sliced yet.
    let (running, v, mut s, a) = run("2,2,3");
    assert!(running && near(v, 1000.0, 1e-6), "{v}");
    // `@` from there: 4 above it.
    s.cmdline("@0,0,4").unwrap();
    assert!(s.running.is_none());
    assert!(near(solid(&s, &a).volume, 700.0, 1e-6));
    // By JSON a side point on the plane is refused.
    let mut s = Session::new();
    let a = h(&s.execute("box", &json!({"corner1": [0, 0], "corner2": [10, 10], "height": 10})).unwrap());
    assert!(s.execute("slice", &json!({"handles": [a], "origin": [0, 0, 3], "normal": [0, 0, 1], "keep": [5, 5, 3]})).is_err());
    assert!(near(solid(&s, &a).volume, 1000.0, 1e-9));
}

#[test]
fn edges_and_faces_are_picked_along_the_view() {
    // Review of PR 20: picking used the plan projection, so the top and bottom edges of a box
    // tied (the first won), faces were always the topmost, and 3D clicks went to Z=0.
    let mut s = Session::new();
    let a = h(&s.execute("box", &json!({"corner1": [0, 0], "corner2": [10, 10], "height": 10})).unwrap());
    let hd = s.doc().unwrap().model.iter().find(|e| e.handle.hex() == a).unwrap().handle;
    let so = solid(&s, &a);
    let at = draftcraft_geom::Vec2::new(10.0, 5.0).to3(0.0);
    // From above, the top edge; from below, the bottom one.
    let (_, q) = super::pick_edge(&s, at, super::DOWN, &[]).unwrap().unwrap();
    assert!(near(q.z, 10.0, 1e-9), "{q:?}");
    let (_, q) = super::pick_edge(&s, at, Vec3::Z, &[hd]).unwrap().unwrap();
    assert!(near(q.z, 0.0, 1e-9), "{q:?}");
    let mid = draftcraft_geom::Vec2::new(5.0, 5.0).to3(0.0);
    assert!(near(super::pick_face(&so, mid, super::DOWN).unwrap().z, 10.0, 1e-9));
    assert!(near(super::pick_face(&so, mid, Vec3::Z).unwrap().z, 0.0, 1e-9));
    // Looking along +Y (the front view), the face at Y=0.
    let q = super::pick_face(&so, Vec3::new(5.0, -50.0, 5.0), Vec3::Y).unwrap();
    assert!(near(q.y, 0.0, 1e-9), "{q:?}");
    // In a view from below, a click on the edge fillets the bottom edge.
    let v = crate::view3d::View3d::new(Vec3::Z, draftcraft_geom::Vec2::new(5.0, 5.0), 40.0, crate::view3d::VisualStyle::Wireframe).unwrap();
    s.set_view3d(Some(v));
    let (at, dir) = super::sight(&s, draftcraft_geom::Vec2::new(10.0, 5.0));
    assert_eq!(dir, Vec3::Z);
    let (_, q) = super::pick_edge(&s, at, dir, &[]).unwrap().unwrap();
    assert!(near(q.z, 0.0, 1e-9), "{q:?}");
}

#[test]
fn a_failing_command_leaves_nothing_half_done() {
    // Review of PR 20: SUBTRACT of solids and regions changed the solids, then failed on the
    // regions, and the drawing kept the half-done work.
    let mut s = Session::new();
    let a = h(&s.execute("box", &json!({"corner1": [0, 0], "corner2": [10, 10], "height": 10})).unwrap());
    let b = h(&s.execute("box", &json!({"corner1": [5, 5], "corner2": [15, 15], "height": 10})).unwrap());
    let rect = s.execute("rectang", &json!({"p1": [30, 0], "p2": [40, 10]})).unwrap();
    let r = s.execute("region", &json!({"handles": [rect["handle"]]})).unwrap();
    let reg = r["handles"].get(0).cloned().unwrap_or_else(|| r["handle"].clone());
    let before = s.doc().unwrap().clone();
    // The region taken from itself fails after the solids were done.
    assert!(s.execute("subtract", &json!({"from": [a, reg], "remove": [b, reg]})).is_err());
    let after = s.doc().unwrap();
    assert!(near(solid(&s, &a).volume, 1000.0, 1e-9));
    assert!(near(solid(&s, &b).volume, 1000.0, 1e-9), "the removed solid is still there");
    assert_eq!(after.model.iter().count(), before.model.iter().count());
}

#[test]
fn fillet_chamfer_and_shell() {
    let mut s = Session::new();
    let a = h(&s.execute("box", &json!({"corner1": [0, 0], "corner2": [10, 10], "height": 10})).unwrap());
    s.execute("filletedge", &json!({"handle": a, "edges": [[10, 5, 10]], "radius": 1})).unwrap();
    let v = solid(&s, &a).volume;
    assert!(near(v, 1000.0 - (1.0 - std::f64::consts::PI / 4.0) * 10.0, 1e-3), "{v}");
    let b = h(&s.execute("box", &json!({"corner1": [20, 0], "corner2": [30, 10], "height": 10})).unwrap());
    // An edge picked in plan: the nearest edge seen from above.
    s.execute("chamferedge", &json!({"handle": b, "edges": [[30, 5, 10]], "distance": 1})).unwrap();
    assert!(near(solid(&s, &b).volume, 995.0, 1e-6));
    let c = h(&s.execute("box", &json!({"corner1": [40, 0], "corner2": [50, 10], "height": 10})).unwrap());
    s.execute("solidedit", &json!({"handle": c, "operation": "shell", "thickness": 1, "remove": [[45, 5]]})).unwrap();
    // Open at the top: 1000 − 8·8·9.
    assert!(near(solid(&s, &c).volume, 1000.0 - 576.0, 1e-6), "{}", solid(&s, &c).volume);
}

#[test]
fn interfere_reports_and_creates() {
    let mut s = Session::new();
    let a = h(&s.execute("box", &json!({"corner1": [0, 0], "corner2": [2, 2], "height": 2})).unwrap());
    let b = h(&s.execute("box", &json!({"corner1": [1, 1], "corner2": [3, 3], "height": 2})).unwrap());
    let r = s.execute("interfere", &json!({"first": [a, b]})).unwrap();
    assert_eq!(r["pairs"].as_array().unwrap().len(), 1);
    assert!(near(r["pairs"][0]["volume"].as_f64().unwrap(), 2.0, 1e-9));
    assert_eq!(count(&s, "3D Solid"), 2);
    s.execute("interfere", &json!({"first": [a], "second": [b], "create": true})).unwrap();
    assert_eq!(count(&s, "3D Solid"), 3);
}

#[test]
fn interfere_skips_solids_far_apart_and_scales_volumes() {
    // Review of PR 20: every pair went through the kernel. Boxes far apart are ruled out first;
    // a scaled solid's interference is in drawing units.
    let mut s = Session::new();
    let mut hs = Vec::new();
    for i in 0..30 {
        let x = f64::from(i) * 100.0;
        hs.push(h(&s.execute("box", &json!({"corner1": [x, 0], "corner2": [x + 2.0, 2], "height": 2})).unwrap()));
    }
    let r = s.execute("interfere", &json!({"first": hs})).unwrap();
    assert!(r["pairs"].as_array().unwrap().is_empty());
    let a = h(&s.execute("box", &json!({"corner1": [0, 50], "corner2": [2, 52], "height": 2})).unwrap());
    let b = h(&s.execute("box", &json!({"corner1": [1, 51], "corner2": [3, 53], "height": 2})).unwrap());
    s.execute("scale", &json!({"handles": [a, b], "base": [0, 50], "factor": 2})).unwrap();
    let r = s.execute("interfere", &json!({"first": [a, b]})).unwrap();
    // Twice as large each way: 2 × 2 × 2 × 2.
    assert!(near(r["pairs"][0]["volume"].as_f64().unwrap(), 16.0, 1e-9), "{r}");
}

#[test]
fn flatshot_draws_lines_and_hidden_lines() {
    let mut s = Session::new();
    s.execute("box", &json!({"corner1": [0, 0], "corner2": [4, 2], "height": 3})).unwrap();
    let r = s.execute("flatshot", &json!({"view": "front", "base": [100, 0]})).unwrap();
    let n = r["handles"].as_array().unwrap().len();
    assert_eq!(n, 4, "a box seen from the front is a rectangle");
    let r = s.execute("flatshot", &json!({"view": "top"})).unwrap();
    assert_eq!(r["handles"].as_array().unwrap().len(), 4);
    let hole = s.execute("cylinder", &json!({"center": [2, 1], "radius": 0.5, "height": 3})).unwrap();
    let r = s.execute("flatshot", &json!({"handles": [h(&hole)], "view": "front", "showHidden": true})).unwrap();
    assert!(!r["handles"].as_array().unwrap().is_empty());
}

#[test]
fn section_makes_regions() {
    let mut s = Session::new();
    let a = h(&s.execute("box", &json!({"corner1": [0, 0], "corner2": [10, 4], "height": 6})).unwrap());
    let c = h(&s.execute("cylinder", &json!({"center": [5, 2], "radius": 1, "height": 6})).unwrap());
    s.execute("subtract", &json!({"from": [a], "remove": [c]})).unwrap();
    let r = s.execute("section", &json!({"handles": [a], "plane": "xy", "origin": [0, 0, 3]})).unwrap();
    let hs = r["handles"].as_array().unwrap();
    assert_eq!(hs.len(), 1);
    let m = s.execute("massprop", &json!({"handles": [hs[0]]})).unwrap();
    let area = m["regions"][0]["area"].as_f64().unwrap();
    assert!(near(area, 40.0 - std::f64::consts::PI, 1e-2), "{area}");
    // A vertical cut through the middle of the hole: two 4 x 6 strips... less the hole: 10x6 − 2x6.
    let r = s.execute("section", &json!({"handles": [a], "points": [[0, 2], [10, 2]], "base": [50, 0]})).unwrap();
    let total: f64 = r["handles"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| s.execute("massprop", &json!({"handles": [x]})).unwrap()["regions"][0]["area"].as_f64().unwrap())
        .sum();
    assert!(near(total, 48.0, 1e-2), "{total}");
    // A plane that misses: an error.
    assert!(s.execute("section", &json!({"handles": [a], "plane": "xy", "origin": [0, 0, 30]})).is_err());
}

#[test]
fn move_rotate_mirror_scale_keep_the_body() {
    let mut s = Session::new();
    let a = h(&s.execute("box", &json!({"corner1": [0, 0], "corner2": [1, 2], "height": 3})).unwrap());
    let before = solid(&s, &a).body.clone();
    s.execute("move", &json!({"handles": [a], "from": [0, 0], "to": [100, 50]})).unwrap();
    s.execute("mirror", &json!({"handles": [a], "p1": [0, 0], "p2": [0, 1], "erase": true})).unwrap();
    let after = solid(&s, &a);
    assert_eq!(after.body, before);
    assert!(near(after.volume, 6.0, 1e-9));
    let w = after.world(Vec3::new(0.5, 1.0, 0.0));
    assert!(near(w.x, -100.5, 1e-9) && near(w.y, 51.0, 1e-9), "{w:?}");
}

#[test]
fn views_turn_and_go_back_to_plan_without_touching_the_drawing() {
    let mut s = Session::new();
    s.execute("box", &json!({"corner1": [0, 0], "corner2": [10, 10], "height": 10})).unwrap();
    let rev = s.state().unwrap().revision;
    assert!(s.view3d().is_none());
    let r = s.execute("vpoint", &json!({"view": "seiso"})).unwrap();
    assert_eq!(r["style"], "wireframe");
    let v = s.view3d().unwrap();
    // South-east, above: looking toward -x, +y, -z.
    assert!(v.dir.x < 0.0 && v.dir.y > 0.0 && v.dir.z < 0.0, "{:?}", v.dir);
    // Framed around the box (its far corners fit on screen).
    let (q, _) = v.to_plane(Vec3::new(10.0, 10.0, 10.0));
    assert!((q - v.center).len() < v.height, "{q:?} {v:?}");
    // VPOINT x,y,z is where the viewer stands.
    s.execute("vpoint", &json!({"point": [0, -1, 0]})).unwrap();
    assert!((s.view3d().unwrap().dir - Vec3::Y).len() < 1e-12);
    s.execute("vscurrent", &json!({"style": "Shaded with edges"})).unwrap();
    assert_eq!(s.view3d().unwrap().style, crate::view3d::VisualStyle::ShadedWithEdges);
    s.execute("3dorbit", &json!({"azimuth": 90})).unwrap();
    let d = s.view3d().unwrap().dir;
    assert!((d - Vec3::new(-1.0, 0.0, 0.0)).len() < 1e-9, "{d:?}");
    s.execute("plan", &json!({})).unwrap();
    assert!(s.view3d().is_none());
    // From the plan view a style starts at the top view; 2D Wireframe goes back to plan.
    s.execute("vscurrent", &json!({"style": "hidden"})).unwrap();
    assert!((s.view3d().unwrap().dir - Vec3::new(0.0, 0.0, -1.0)).len() < 1e-12);
    s.execute("vscurrent", &json!({"style": "2dwireframe"})).unwrap();
    assert!(s.view3d().is_none());
    assert_eq!(s.state().unwrap().revision, rev, "views never change the drawing");
    assert_eq!(s.state().unwrap().undo.len(), 1, "only the box is undoable");
    for bad in [json!({"view": "sideways"}), json!({"point": [0, 0, 0]}), json!({}), json!({"point": "x"})] {
        assert!(s.execute("vpoint", &bad).is_err(), "{bad}");
    }
    assert!(s.execute("vscurrent", &json!({"style": "sketchy-ish"})).is_err());
    // Huge angles still leave a usable view.
    s.execute("3dorbit", &json!({"azimuth": 1e308, "elevation": -1e308})).unwrap();
    assert!(s.view3d().unwrap().dir.is_finite());
}

/// The preset view and style commands behind the ribbon and the viewport controls.
#[test]
fn preset_views_and_styles_are_commands_and_name_the_view() {
    use crate::view3d::{PRESET_VIEWS, VisualStyle, preset_of};
    let mut s = Session::new();
    s.execute("box", &json!({"corner1": [0, 0], "corner2": [10, 10], "height": 10})).unwrap();
    for (id, label) in PRESET_VIEWS {
        s.execute(id, &json!({})).unwrap();
        assert_eq!(preset_of(s.view3d().unwrap().dir), Some((id, label)), "{id}");
    }
    s.execute("vpoint.front", &json!({})).unwrap();
    assert!((s.view3d().unwrap().dir - Vec3::Y).len() < 1e-12, "front looks toward +y");
    // A view between the presets is a custom one.
    s.execute("3dorbit", &json!({"azimuth": 10})).unwrap();
    assert_eq!(preset_of(s.view3d().unwrap().dir), None);
    for (id, style) in
        [("vscurrent.realistic", VisualStyle::Realistic), ("vscurrent.xray", VisualStyle::XRay), ("vscurrent.hidden", VisualStyle::Hidden)]
    {
        s.execute(id, &json!({})).unwrap();
        assert_eq!(s.view3d().unwrap().style, style, "{id}");
    }
    s.execute("vscurrent.2dwireframe", &json!({})).unwrap();
    assert!(s.view3d().is_none(), "2D Wireframe is the plan view");
    assert_eq!(s.state().unwrap().undo.len(), 1, "only the box is undoable");
}

#[test]
fn interactive_orbit_starts_a_3d_view_and_vpoint_takes_typed_points() {
    let mut s = Session::new();
    s.cmdline("3dorbit").unwrap();
    assert!(s.view3d().is_some(), "3DORBIT turns the plan view into the top view");
    s.cmdline("").unwrap();
    assert!(s.running.is_none());
    s.cmdline("vpoint").unwrap();
    s.cmdline("1,1,1").unwrap();
    let d = s.view3d().unwrap().dir;
    assert!(d.x < 0.0 && d.y < 0.0 && d.z < 0.0, "{d:?}");
    s.cmdline("vs").unwrap();
    s.cmdline("conceptual").unwrap();
    assert_eq!(s.view3d().unwrap().style, crate::view3d::VisualStyle::Conceptual);
}

fn last(s: &Session) -> String {
    s.doc().unwrap().model.last().unwrap().handle.hex()
}

#[test]
fn sweep_a_circle_along_paths() {
    use std::f64::consts::PI;
    let mut s = Session::new();
    // Along a straight 3D polyline up Z: a cylinder, the profile turned square to the path.
    let c = s.execute("circle", &json!({"center": [50, 0], "radius": 2})).unwrap();
    let p = s.execute("3dpoly", &json!({"points": [[0, 0, 0], [0, 0, 30]]})).unwrap();
    let r = s.execute("sweep", &json!({"handles": [h(&c)], "path": h(&p)})).unwrap();
    let so = solid(&s, r["handles"][0].as_str().unwrap());
    assert!(near(so.volume, PI * 4.0 * 30.0, 1e-6), "{}", so.volume);
    // The profile went to the path: the solid stands on the origin, up to Z 30.
    let zs: Vec<f64> = so.world_wires().flatten().map(|p| p.z).collect();
    assert!(zs.iter().all(|z| (-1e-6..=30.0 + 1e-6).contains(z)), "{zs:?}");
    // The profile and the path are erased (DELOBJ).
    assert_eq!(count(&s, "Circle"), 0);
    assert_eq!(count(&s, "3D Polyline"), 0);

    // Along an L-shaped polyline with a round corner: lines and an arc, exact.
    let c = s.execute("circle", &json!({"center": [0, 0], "radius": 1})).unwrap();
    let pl = s.execute("pline", &json!({"vertices": [[0, 0], {"p": [20, 0], "bulge": (PI / 8.0).tan()}, [30, 10], [30, 30]]})).unwrap();
    let r = s.execute("sweep", &json!({"handles": [h(&c)], "path": h(&pl), "keepProfiles": true})).unwrap();
    let so = solid(&s, r["handles"][0].as_str().unwrap());
    let len = 20.0 + PI / 2.0 * 10.0 + 20.0;
    assert!(near(so.volume, PI * len, 1e-4), "{} want {}", so.volume, PI * len);
    assert_eq!(count(&s, "Circle"), 1);

    // Along a helix: a spring, about the profile's area times the helix's length.
    let c = s.execute("circle", &json!({"center": [0, 0], "radius": 0.5})).unwrap();
    let hx = s.execute("helix", &json!({"center": [100, 0], "baseRadius": 10, "height": 20, "turns": 2})).unwrap();
    let r = s.execute("sweep", &json!({"handles": [h(&c)], "path": h(&hx)})).unwrap();
    let so = solid(&s, r["handles"][0].as_str().unwrap());
    let len = ((2.0 * PI * 10.0 * 2.0_f64).powi(2) + 400.0).sqrt();
    assert!(near(so.volume, PI * 0.25 * len, 2e-2), "{} want {}", so.volume, PI * 0.25 * len);
}

#[test]
fn sweep_at_the_command_line_and_its_errors() {
    let mut s = Session::new();
    s.execute("rectang", &json!({"p1": [-1, -1], "p2": [1, 1]})).unwrap();
    let prof = last(&s);
    s.execute("line", &json!({"points": [[0, 0], [0, 10]]})).unwrap();
    let path = last(&s);
    s.start("sweep").unwrap();
    s.input(crate::Input::Pick(vec![draftcraft_doc::Handle::parse_hex(&prof).unwrap()])).unwrap();
    s.input(crate::Input::Enter).unwrap();
    // Scale and Twist are not there yet: said, not crashed.
    s.input(crate::Input::Keyword("Twist".into())).unwrap();
    s.input(crate::Input::Pick(vec![draftcraft_doc::Handle::parse_hex(&path).unwrap()])).unwrap();
    assert_eq!(count(&s, "3D Solid"), 1);
    let d = s.doc().unwrap();
    let EntityKind::Solid3d(so) = &d.model.last().unwrap().kind else { panic!() };
    assert!(near(so.volume, 40.0, 1e-6), "{}", so.volume);

    // Errors, the drawing untouched.
    let c = s.execute("circle", &json!({"center": [0, 0], "radius": 1})).unwrap();
    let before = s.doc().unwrap().model.len();
    assert!(s.execute("sweep", &json!({"handles": [h(&c)]})).is_err(), "no path");
    assert!(s.execute("sweep", &json!({"handles": [h(&c)], "path": h(&c)})).is_err(), "the profile is not its own path");
    assert!(s.execute("sweep", &json!({"handles": [h(&c)], "path": "FFFFFF"})).is_err(), "no such path");
    assert!(s.execute("sweep", &json!({"handles": [h(&c)], "path": h(&c), "basePoint": ["x"]})).is_err());
    // A profile too big for a tight bend.
    let big = s.execute("circle", &json!({"center": [0, 0], "radius": 50})).unwrap();
    let tight = s.execute("pline", &json!({"vertices": [[0, 0], {"p": [10, 0], "bulge": 1.0}, [10, 2], [0, 2]]})).unwrap();
    assert!(s.execute("sweep", &json!({"handles": [h(&big)], "path": h(&tight)})).is_err());
    assert_eq!(s.doc().unwrap().model.len(), before + 2, "a failed sweep changes nothing");
}

/// ZOOM Extents in a 3D view frames what is there now, not what was there at the last view
/// change.
#[test]
fn zoom_extents_fits_a_3d_view() {
    let mut s = Session::new();
    s.viewport_px = (1600.0, 1000.0);
    let big = s.execute("box", &json!({"corner1": [0, 0], "corner2": [2000, 300], "height": 300})).unwrap();
    s.execute("box", &json!({"corner1": [0, 0], "corner2": [20, 20], "height": 20})).unwrap();
    s.execute("vpoint", &json!({"view": "swiso"})).unwrap();
    let before = s.view3d().unwrap();
    s.execute("erase", &json!({"handles": [h(&big)]})).unwrap();
    s.execute("zoom", &json!({"mode": "extents"})).unwrap();
    let after = s.view3d().unwrap();
    assert!(after.height < before.height / 20.0, "{} vs {}", after.height, before.height);
    let fresh = after.fitted(s.doc().unwrap(), 1.6);
    assert!((fresh.height - after.height).abs() < 1e-9 && (fresh.center - after.center).len() < 1e-9);
}

/// Sections that start at different places around their outlines are lined up before lofting:
/// the kernel joins the sections' pieces in order, and starts far apart twist the solid into a
/// waist.
#[test]
fn loft_lines_up_where_the_sections_start() {
    use std::f64::consts::PI;
    let mut s = Session::new();
    let up = |s: &mut Session, r: &Value, z: f64| {
        s.execute("3dmove", &json!({"handles": [h(r)], "from": [0, 0, 0], "to": [0, 0, z]})).unwrap();
    };
    // A circle, and a polyline circle above it starting on the far side: a cylinder.
    let a = s.execute("circle", &json!({"center": [0, 0], "radius": 10})).unwrap();
    let b = s.execute("pline", &json!({"vertices": [{"p": [-10, 0], "bulge": 1}, {"p": [10, 0], "bulge": 1}], "closed": true})).unwrap();
    up(&mut s, &b, 20.0);
    let r = s.execute("loft", &json!({"handles": [h(&a), h(&b)], "ruled": true})).unwrap();
    let want = PI * 100.0 * 20.0;
    assert!(near(solid(&s, &h(&r)).volume, want, 1e-3 * want), "{} vs {want}", solid(&s, &h(&r)).volume);

    // A circle to a square: the same solid whichever corner the square starts at.
    let mut vol = Vec::new();
    for start in 0..4 {
        let corners = [[15, -15], [15, 15], [-15, 15], [-15, -15]];
        let vs: Vec<_> = (0..4).map(|i| corners[(start + i) % 4]).collect();
        let c = s.execute("circle", &json!({"center": [0, 0], "radius": 25})).unwrap();
        let q = s.execute("pline", &json!({"vertices": vs, "closed": true})).unwrap();
        up(&mut s, &q, 30.0);
        let r = s.execute("loft", &json!({"handles": [h(&c), h(&q)], "ruled": true})).unwrap();
        vol.push(solid(&s, &h(&r)).volume);
    }
    // Each corner meets the circle at its own angle: the ruled solid computed by hand (42,140)
    // to well within a percent; a quarter turn of twist leaves 28,635, half of that 19,085.
    for v in &vol {
        assert!(near(*v, vol[0], 1e-6 * vol[0]) && near(*v, 42_140.0, 300.0), "{vol:?}");
    }
}

#[test]
fn loft_through_sections() {
    use std::f64::consts::PI;
    let mut s = Session::new();
    // Two equal squares 10 apart, ruled: a box.
    let a = s.execute("rectang", &json!({"p1": [0, 0], "p2": [4, 4]})).unwrap();
    let b = s.execute("rectang", &json!({"p1": [0, 0], "p2": [4, 4]})).unwrap();
    s.execute("3dmove", &json!({"handles": [h(&b)], "from": [0, 0, 0], "to": [0, 0, 10]})).unwrap();
    let r = s.execute("loft", &json!({"handles": [h(&a), h(&b)], "ruled": true})).unwrap();
    assert!(near(solid(&s, &h(&r)).volume, 160.0, 1e-6), "{}", solid(&s, &h(&r)).volume);
    assert_eq!(count(&s, "Polyline"), 0);

    // A circle lofted to a point above it: a cone.
    let c = s.execute("circle", &json!({"center": [20, 0], "radius": 3})).unwrap();
    let r = s.execute("loft", &json!({"handles": [h(&c)], "point": [20, 0, 9]})).unwrap();
    assert!(near(solid(&s, &h(&r)).volume, PI * 9.0 * 9.0 / 3.0, 1e-6), "{}", solid(&s, &h(&r)).volume);

    // Smooth through three circles at the command line.
    let mut hs = Vec::new();
    for (z, r) in [(0.0, 5.0), (10.0, 3.0), (20.0, 5.0)] {
        let c = s.execute("circle", &json!({"center": [50, 0], "radius": r})).unwrap();
        s.execute("3dmove", &json!({"handles": [h(&c)], "from": [0, 0, 0], "to": [0, 0, z]})).unwrap();
        hs.push(draftcraft_doc::Handle::parse_hex(&h(&c)).unwrap());
    }
    s.start("loft").unwrap();
    for x in &hs {
        s.input(crate::Input::Pick(vec![*x])).unwrap();
    }
    s.input(crate::Input::Enter).unwrap();
    s.input(crate::Input::Enter).unwrap();
    let d = s.doc().unwrap();
    let EntityKind::Solid3d(so) = &d.model.last().unwrap().kind else { panic!("{:?}", d.model.last().unwrap().kind) };
    assert!(so.volume > PI * 9.0 * 20.0 && so.volume < PI * 25.0 * 20.0, "{}", so.volume);

    // Errors.
    let c = s.execute("circle", &json!({"center": [0, 0], "radius": 1})).unwrap();
    assert!(s.execute("loft", &json!({"handles": [h(&c)]})).is_err(), "one section");
    assert!(s.execute("loft", &json!({"handles": [h(&c)], "point": [0, 0, 0]})).is_err(), "a point on the section's plane");
    assert!(s.execute("loft", &json!({"handles": []})).is_err());
}

#[test]
fn presspull_areas_and_faces() {
    let mut s = Session::new();
    // A rectangle pulled up: a new box.
    let r = s.execute("rectang", &json!({"p1": [0, 0], "p2": [10, 10]})).unwrap();
    let out = s.execute("presspull", &json!({"handle": h(&r), "height": 5})).unwrap();
    let bx = h(&out);
    assert!(near(solid(&s, &bx).volume, 500.0, 1e-9));
    // Its top face pulled up 3 more.
    s.execute("presspull", &json!({"handle": bx, "facePoint": [5, 5, 5], "height": 3})).unwrap();
    assert!(near(solid(&s, &bx).volume, 800.0, 1e-6), "{}", solid(&s, &bx).volume);
    // A circle drawn on the top face, pushed in: a pocket in the same solid.
    let c = s.execute("circle", &json!({"center": [5, 5], "radius": 2})).unwrap();
    s.execute("3dmove", &json!({"handles": [h(&c)], "from": [0, 0, 0], "to": [0, 0, 8]})).unwrap();
    let out = s.execute("presspull", &json!({"handle": h(&c), "height": -4})).unwrap();
    assert_eq!(h(&out), bx, "the pocket is cut in the solid the circle was on");
    let want = 800.0 - std::f64::consts::PI * 4.0 * 4.0;
    assert!(near(solid(&s, &bx).volume, want, 1e-4), "{} want {want}", solid(&s, &bx).volume);
    // A circle on the top beside the pocket, pulled out: a boss added to the same solid.
    let c = s.execute("circle", &json!({"center": [8, 8], "radius": 1})).unwrap();
    s.execute("3dmove", &json!({"handles": [h(&c)], "from": [0, 0, 0], "to": [0, 0, 8]})).unwrap();
    s.execute("presspull", &json!({"handle": h(&c), "height": 2})).unwrap();
    let want = want + std::f64::consts::PI * 2.0;
    assert!(near(solid(&s, &bx).volume, want, 1e-4), "{} want {want}", solid(&s, &bx).volume);
    assert_eq!(count(&s, "3D Solid"), 1);

    // At the command line: a click in the rectangle seen from above, then the height.
    s.execute("rectang", &json!({"p1": [20, 0], "p2": [24, 2]})).unwrap();
    s.start("presspull").unwrap();
    s.input(crate::Input::Point(draftcraft_geom::Vec2::new(22.0, 1.0))).unwrap();
    s.input(crate::Input::Text("3".into())).unwrap();
    s.input(crate::Input::Enter).unwrap();
    assert_eq!(count(&s, "3D Solid"), 2);

    // Errors.
    assert!(s.execute("presspull", &json!({"handle": bx, "height": 1})).is_err(), "a solid needs a face point");
    assert!(s.execute("presspull", &json!({"handle": bx, "facePoint": [5, 5, 8], "height": 0})).is_err());
    assert!(s.execute("presspull", &json!({"handle": bx, "facePoint": [5, 5, 8], "height": -1e9})).is_err());
    s.execute("line", &json!({"points": [[0, 0], [1, 1]]})).unwrap();
    assert!(s.execute("presspull", &json!({"handle": last(&s), "height": 1})).is_err(), "an open line");
}

// ---- SOLIDEDIT faces and body ----

fn box10(s: &mut Session, x: f64) -> String {
    h(&s.execute("box", &json!({"corner1": [x, 0], "corner2": [x + 10.0, 10], "height": 10})).unwrap())
}

#[test]
fn solidedit_extrude_faces() {
    let mut s = Session::new();
    // The top face, picked from above, pulled up 5.
    let a = box10(&mut s, 0.0);
    s.execute("solidedit", &json!({"handle": a, "operation": "extrude", "points": [[5, 5]], "height": 5})).unwrap();
    assert!(near(solid(&s, &a).volume, 1500.0, 1e-6), "{}", solid(&s, &a).volume);
    // Into the solid: a cut.
    let b = box10(&mut s, 20.0);
    s.execute("solidedit.extrude", &json!({"handle": b, "points": [[25, 5, 10]], "height": -3})).unwrap();
    assert!(near(solid(&s, &b).volume, 700.0, 1e-6), "{}", solid(&s, &b).volume);
    // Tapered 10°: a frustum of a square pyramid on top, 10×10 shrinking to (10 − 2·5·tan 10°)².
    let c = box10(&mut s, 40.0);
    s.execute("solidedit.extrude", &json!({"handle": c, "points": [[45, 5, 10]], "height": 5, "taper": 10})).unwrap();
    let top = 10.0 - 2.0 * 5.0 * 10f64.to_radians().tan();
    let frustum = 5.0 / 3.0 * (100.0 + top * top + 10.0 * top);
    assert!(near(solid(&s, &c).volume, 1000.0 + frustum, 1e-4), "{}", solid(&s, &c).volume);
    // Any face of a box by its number: the box grows by 5 × 100.
    let d = box10(&mut s, 60.0);
    s.execute("solidedit.extrude", &json!({"handle": d, "faces": [0], "height": 5})).unwrap();
    assert!(near(solid(&s, &d).volume, 1500.0, 1e-6), "{}", solid(&s, &d).volume);
    // A cylinder's top (a face bounded by a circle).
    let e = h(&s.execute("cylinder", &json!({"center": [100, 0], "radius": 2, "height": 4})).unwrap());
    s.execute("solidedit.extrude", &json!({"handle": e, "points": [[100, 0, 4]], "height": 1})).unwrap();
    assert!(near(solid(&s, &e).volume, std::f64::consts::PI * 4.0 * 5.0, 1e-3), "{}", solid(&s, &e).volume);
}

#[test]
fn solidedit_move_offset_rotate_taper() {
    let mut s = Session::new();
    let a = box10(&mut s, 0.0);
    s.execute("solidedit.move", &json!({"handle": a, "points": [[5, 5, 10]], "displacement": [0, 0, 3]})).unwrap();
    assert!(near(solid(&s, &a).volume, 1300.0, 1e-6), "{}", solid(&s, &a).volume);
    // Moving a face along itself changes nothing: refused, the solid kept.
    assert!(s.execute("solidedit.move", &json!({"handle": a, "points": [[5, 5, 13]], "from": [0, 0, 0], "to": [2, 0, 0]})).is_err());
    assert!(near(solid(&s, &a).volume, 1300.0, 1e-6));

    let b = box10(&mut s, 20.0);
    s.execute("solidedit.offset", &json!({"handle": b, "points": [[25, 5, 10]], "distance": 2})).unwrap();
    assert!(near(solid(&s, &b).volume, 1200.0, 1e-6));
    s.execute("solidedit", &json!({"handle": b, "operation": "offset", "points": [[25, 5, 12]], "distance": -4})).unwrap();
    assert!(near(solid(&s, &b).volume, 800.0, 1e-6));

    // The top turned 5° about the line x = 40, z = 10: a wedge of 10·10·tan 5°·10/2 more or less.
    let c = box10(&mut s, 40.0);
    s.execute("solidedit.rotate", &json!({"handle": c, "points": [[45, 5, 10]], "axis": [[40, 0, 10], [40, 10, 10]], "angle": 5})).unwrap();
    let wedge = 0.5 * 10.0 * 10.0 * 5f64.to_radians().tan() * 10.0;
    let v = solid(&s, &c).volume;
    assert!(near((v - 1000.0).abs(), wedge, 1e-4), "{v}");

    // The side x = 70 leaning in 10° going up from the base: 1000 − 10·(10·tan 10°)·10/2.
    let d = box10(&mut s, 60.0);
    s.execute("solidedit.taper", &json!({"handle": d, "points": [[70, 5, 5]], "base": [60, 0, 0], "along": [60, 0, 10], "angle": 10})).unwrap();
    let cut = 0.5 * 10.0 * 10.0 * 10f64.to_radians().tan() * 10.0;
    assert!(near(solid(&s, &d).volume, 1000.0 - cut, 1e-4), "{}", solid(&s, &d).volume);
}

#[test]
fn solidedit_delete_faces() {
    let mut s = Session::new();
    // A round taken away gives the box back.
    let a = box10(&mut s, 0.0);
    s.execute("filletedge", &json!({"handle": a, "edges": [[10, 5, 10]], "radius": 1})).unwrap();
    assert!(solid(&s, &a).volume < 1000.0);
    let m = 9.0 + std::f64::consts::FRAC_1_SQRT_2;
    s.execute("solidedit.delete", &json!({"handle": a, "points": [[m, 5, m]]})).unwrap();
    assert!(near(solid(&s, &a).volume, 1000.0, 1e-6), "{}", solid(&s, &a).volume);
    // A box's plain face can't be deleted: nothing closes the gap. The solid is kept.
    let b = box10(&mut s, 20.0);
    assert!(s.execute("solidedit.delete", &json!({"handle": b, "points": [[25, 5, 10]]})).is_err());
    assert!(near(solid(&s, &b).volume, 1000.0, 1e-6));
}

#[test]
fn solidedit_body_check_clean_separate() {
    let mut s = Session::new();
    let a = box10(&mut s, 0.0);
    let r = s.execute("solidedit.check", &json!({"handle": a})).unwrap();
    assert_eq!(r["valid"], true, "{r}");
    s.execute("solidedit.clean", &json!({"handle": a})).unwrap();
    assert!(near(solid(&s, &a).volume, 1000.0, 1e-6));
    // One piece: separate leaves it alone.
    let r = s.execute("solidedit.separate", &json!({"handle": a})).unwrap();
    assert_eq!(r["handles"].as_array().unwrap().len(), 1);
    // Two boxes apart, joined into one solid, separated again.
    let b = h(&s.execute("box", &json!({"corner1": [20, 0], "corner2": [22, 2], "height": 2})).unwrap());
    let c = h(&s.execute("box", &json!({"corner1": [30, 0], "corner2": [32, 2], "height": 2})).unwrap());
    s.execute("union", &json!({"handles": [b, c]})).unwrap();
    assert_eq!(count(&s, "3D Solid"), 2);
    let r = s.execute("solidedit", &json!({"handle": b, "operation": "separate"})).unwrap();
    let hs = r["handles"].as_array().unwrap();
    assert_eq!(hs.len(), 2, "{r}");
    assert_eq!(count(&s, "3D Solid"), 3);
    for x in hs {
        assert!(near(solid(&s, x.as_str().unwrap()).volume, 8.0, 1e-6));
    }
}

#[test]
fn solidedit_bad_input_is_an_error_not_a_crash() {
    let mut s = Session::new();
    let a = box10(&mut s, 0.0);
    s.execute("line", &json!({"points": [[0, 0], [1, 1]]})).unwrap();
    let line = s.doc().unwrap().model.iter().find(|e| e.kind.type_name() == "Line").unwrap().handle.hex();
    let many: Vec<Value> = (0..10_001).map(|_| json!([5, 5, 10])).collect();
    for p in [
        json!({"operation": "extrude", "points": [[5, 5]], "height": 5}),
        json!({"handle": line, "operation": "extrude", "points": [[5, 5]], "height": 5}),
        json!({"handle": a, "operation": "color", "faces": [0]}),
        json!({"handle": a, "operation": "extrude", "height": 5}),
        json!({"handle": a, "operation": "extrude", "faces": [-1], "height": 5}),
        json!({"handle": a, "operation": "extrude", "faces": ["a"], "height": 5}),
        json!({"handle": a, "operation": "extrude", "faces": [1_000_000], "height": 5}),
        json!({"handle": a, "operation": "extrude", "faces": 3, "height": 5}),
        json!({"handle": a, "operation": "extrude", "points": [["x", 5]], "height": 5}),
        json!({"handle": a, "operation": "extrude", "points": [[50, 50]], "height": 5}),
        json!({"handle": a, "operation": "extrude", "points": many, "height": 5}),
        json!({"handle": a, "operation": "extrude", "faces": [0], "height": 0}),
        json!({"handle": a, "operation": "extrude", "faces": [0], "height": 1e300}),
        json!({"handle": a, "operation": "extrude", "faces": [0], "height": 5, "taper": 90}),
        json!({"handle": a, "operation": "extrude", "faces": [0], "height": 5, "taper": "steep"}),
        json!({"handle": a, "operation": "move", "faces": [0], "displacement": [0, 0, 0]}),
        json!({"handle": a, "operation": "move", "faces": [0], "displacement": [1e300, 0, 0]}),
        json!({"handle": a, "operation": "move", "faces": [0]}),
        json!({"handle": a, "operation": "rotate", "faces": [0], "axis": [[0, 0, 0], [0, 0, 0]], "angle": 5}),
        json!({"handle": a, "operation": "rotate", "faces": [0], "axis": [[0, 0, 0]], "angle": 5}),
        json!({"handle": a, "operation": "rotate", "faces": [0], "axis": [[0, 0, 0], [0, 0, 1]], "angle": 0}),
        json!({"handle": a, "operation": "offset", "faces": [0], "distance": 0}),
        json!({"handle": a, "operation": "offset", "points": [[5, 5, 10]], "distance": -20}),
        json!({"handle": a, "operation": "taper", "faces": [0], "base": [0, 0, 0], "along": [0, 0, 0], "angle": 5}),
        json!({"handle": a, "operation": "taper", "faces": [0], "base": [0, 0, 0], "along": [0, 0, 10], "angle": 95}),
        json!({"handle": a, "operation": "delete", "faces": [0, 1, 2, 3, 4, 5]}),
    ] {
        assert!(s.execute("solidedit", &p).is_err(), "{p}");
        assert!(near(solid(&s, &a).volume, 1000.0, 1e-6), "{p} changed the solid");
    }
}

#[test]
fn solidedit_interactive_face_and_body_options() {
    let mut s = Session::new();
    let a = box10(&mut s, 0.0);
    s.set_selection(Vec::new());
    // Face ▸ Extrude, picking the top by a point on it, then back out.
    for t in ["solidedit", "face", "extrude", "5,5,10", "", "5", "", "x", "x"] {
        s.cmdline(t).unwrap();
    }
    assert!(s.running.is_none());
    assert!(near(solid(&s, &a).volume, 1500.0, 1e-6), "{}", solid(&s, &a).volume);
    // The ribbon's Offset Faces: done once offset.
    for t in ["solidedit.offset", "5,5,15", "", "-2"] {
        s.cmdline(t).unwrap();
    }
    assert!(s.running.is_none());
    assert!(near(solid(&s, &a).volume, 1300.0, 1e-6));
    // Move Faces with a base point and a second point; Undo drops a face picked by mistake.
    for t in ["solidedit.move", "5,5,13", "5,0,5", "u", "", "0,0,0", "0,0,2"] {
        s.cmdline(t).unwrap();
    }
    assert!(near(solid(&s, &a).volume, 1500.0, 1e-6), "{}", solid(&s, &a).volume);
    // Taper Faces: the side x = 10 leaning in 10° going up.
    let b = box10(&mut s, 20.0);
    for t in ["solidedit.taper", "30,5,5", "", "20,0,0", "20,0,10", "10"] {
        s.cmdline(t).unwrap();
    }
    let cut = 0.5 * 10.0 * 10.0 * 10f64.to_radians().tan() * 10.0;
    assert!(near(solid(&s, &b).volume, 1000.0 - cut, 1e-4), "{}", solid(&s, &b).volume);
    // Rotate Faces about the Y axis through a point.
    let c = box10(&mut s, 40.0);
    for t in ["solidedit.rotate", "45,5,10", "", "y", "40,0,10", "5"] {
        s.cmdline(t).unwrap();
    }
    assert!(!near(solid(&s, &c).volume, 1000.0, 1e-6));
    // Body ▸ Check, then Shell, through the option prompts.
    let d = box10(&mut s, 60.0);
    for t in ["solidedit", "body", "check", "60,5", "shell", "60,5", "65,5", "", "1", "", ""] {
        s.cmdline(t).unwrap();
    }
    assert!(s.running.is_none());
    assert!(near(solid(&s, &d).volume, 1000.0 - 576.0, 1e-6), "{}", solid(&s, &d).volume);
    // Colour: not available yet, said so; the command can carry on or end without a crash.
    s.cmdline("solidedit").unwrap();
    s.cmdline("face").unwrap();
    let _ = s.cmdline("color");
}

#[test]
fn solidedit_hostile_interactive_input_does_not_crash() {
    let mut s = Session::new();
    let _a = box10(&mut s, 0.0);
    s.set_selection(Vec::new());
    for t in ["solidedit.extrude", "1e308,1e308,1e308", "-5,-5,-5", "", "nonsense", "1e300", "", "x", ""] {
        let _ = s.cmdline(t);
    }
    for t in ["solidedit.taper", "5,5,10", "", "0,0,0", "0,0,0", "45"] {
        let _ = s.cmdline(t);
    }
    for t in ["solidedit", "q", "edge", "body", "imprint", "", "", ""] {
        let _ = s.cmdline(t);
    }
}

#[test]
fn solidedit_delete_a_blind_hole_but_not_yet_a_through_hole() {
    let mut s = Session::new();
    // A pocket: its wall and floor deleted, the box is whole again.
    let a = box10(&mut s, 0.0);
    let c = h(&s.execute("cylinder", &json!({"center": [5, 5, 4], "radius": 2, "height": 10})).unwrap());
    s.execute("subtract", &json!({"from": [a], "remove": [c]})).unwrap();
    s.execute("solidedit.delete", &json!({"handle": a, "points": [[7, 5, 7], [5, 5, 4]]})).unwrap();
    assert!(near(solid(&s, &a).volume, 1000.0, 1e-6), "{}", solid(&s, &a).volume);
    // A hole through the solid: refused for now, the solid kept as it was.
    let b = box10(&mut s, 20.0);
    let c = h(&s.execute("cylinder", &json!({"center": [25, 5, -1], "radius": 2, "height": 12})).unwrap());
    s.execute("subtract", &json!({"from": [b], "remove": [c]})).unwrap();
    let before = solid(&s, &b).volume;
    assert!(s.execute("solidedit.delete", &json!({"handle": b, "points": [[27, 5, 5]]})).is_err());
    assert!(near(solid(&s, &b).volume, before, 1e-9));
}
