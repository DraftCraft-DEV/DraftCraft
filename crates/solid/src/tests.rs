#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use draftcraft_geom::{Mat4, Vec2, Vec3};

use crate::body::from_arr;
use crate::*;

fn rect(w: f64, h: f64) -> Profile {
    let p = [Vec2::new(0.0, 0.0), Vec2::new(w, 0.0), Vec2::new(w, h), Vec2::new(0.0, h)];
    Profile { outer: (0..4).map(|i| Seg::Line { a: p[i], b: p[(i + 1) % 4] }).collect(), holes: Vec::new() }
}

fn close(a: f64, b: f64, rel: f64) -> bool {
    (a - b).abs() <= rel * b.abs().max(1.0)
}

#[test]
fn spike_extrude_a_rectangle_tessellate_and_measure() {
    let b = extrude(&Frame::xy(0.0), &rect(10.0, 5.0), 2.0, 0.0).unwrap().pop().unwrap();
    let m = b.mass().unwrap();
    assert!(close(m.volume, 100.0, 1e-9), "volume {}", m.volume);
    assert!(close(m.area, 2.0 * (50.0 + 20.0 + 10.0), 1e-9), "area {}", m.area);
    let d = b.display(0.0).unwrap();
    assert!(d.triangles.len() >= 12);
    assert_eq!(d.wires.len(), 12, "a box has 12 edges");
    assert_eq!(b.face_count(), 6);
}

#[test]
fn primitives_have_their_volumes() {
    let pi = std::f64::consts::PI;
    let v = |b: Body| b.mass().unwrap().volume;
    assert!(close(v(box_solid(Vec3::new(0.0, 0.0, 0.0), Vec3::new(2.0, 3.0, 4.0)).unwrap()), 24.0, 1e-9));
    // Curved bodies are measured from a fine tessellation: to about 1e-4.
    assert!(close(v(cylinder(Vec3::ZERO, Vec3::Z, 1.0, 2.0).unwrap()), 2.0 * pi, 1e-3));
    assert!(close(v(sphere(Vec3::ZERO, 2.0).unwrap()), 4.0 / 3.0 * pi * 8.0, 1e-3));
    assert!(close(v(torus(Vec3::ZERO, 5.0, 1.0).unwrap()), 2.0 * pi * pi * 5.0, 1e-3));
    assert!(close(v(cone(Vec3::ZERO, Vec3::Z, 3.0, 0.0, 4.0).unwrap()), pi * 9.0 * 4.0 / 3.0, 1e-3));
}

#[test]
fn bad_input_is_an_error_not_a_panic() {
    assert!(box_solid(Vec3::ZERO, Vec3::ZERO).is_err());
    assert!(box_solid(Vec3::ZERO, Vec3::new(f64::NAN, 1.0, 1.0)).is_err());
    assert!(cylinder(Vec3::ZERO, Vec3::ZERO, 1.0, 1.0).is_err());
    assert!(sphere(Vec3::ZERO, -1.0).is_err());
    assert!(torus(Vec3::ZERO, 1.0, 2.0).is_err());
    assert!(extrude(&Frame::xy(0.0), &Profile::default(), 1.0, 0.0).is_err());
    assert!(extrude(&Frame::xy(0.0), &rect(1.0, 1.0), 0.0, 0.0).is_err());
    assert!(Body::decode(b"SCBREP04garbage").is_err());
    assert!(Body::decode(b"DCSMB001garbage").is_err());
    assert!(Body::decode(b"DCSMB001").is_err());
    assert!(Body::decode(&[]).is_err());
}

#[test]
fn booleans_and_their_volumes() {
    let a = box_solid(Vec3::ZERO, Vec3::new(10.0, 10.0, 10.0)).unwrap();
    let b = box_solid(Vec3::new(5.0, 5.0, 5.0), Vec3::new(15.0, 15.0, 15.0)).unwrap();
    let v = |b: Option<Body>| b.unwrap().mass().unwrap().volume;
    assert!(close(v(boolean(&a, &b, BoolOp::Union).unwrap()), 2000.0 - 125.0, 1e-9));
    assert!(close(v(boolean(&a, &b, BoolOp::Subtract).unwrap()), 1000.0 - 125.0, 1e-9));
    assert!(close(v(boolean(&a, &b, BoolOp::Intersect).unwrap()), 125.0, 1e-9));
    let far = box_solid(Vec3::new(50.0, 0.0, 0.0), Vec3::new(51.0, 1.0, 1.0)).unwrap();
    assert!(boolean(&a, &far, BoolOp::Intersect).unwrap().is_none());
    assert!(a.meets(&b).unwrap());
    assert!(!a.meets(&far).unwrap());
}

#[test]
fn a_hole_through_a_plate() {
    let plate = box_solid(Vec3::ZERO, Vec3::new(20.0, 20.0, 5.0)).unwrap();
    let hole = cylinder(Vec3::new(10.0, 10.0, -1.0), Vec3::Z, 3.0, 7.0).unwrap();
    let r = boolean(&plate, &hole, BoolOp::Subtract).unwrap().unwrap();
    let want = 2000.0 - std::f64::consts::PI * 9.0 * 5.0;
    assert!(close(r.mass().unwrap().volume, want, 1e-4), "{}", r.mass().unwrap().volume);
}

#[test]
fn native_round_trip_is_exact() {
    let a = box_solid(Vec3::ZERO, Vec3::new(10.0, 10.0, 10.0)).unwrap();
    let h = cylinder(Vec3::new(5.0, 5.0, -1.0), Vec3::Z, 2.0, 12.0).unwrap();
    let r = boolean(&a, &h, BoolOp::Subtract).unwrap().unwrap();
    let bytes = r.encode().unwrap();
    let back = Body::decode(&bytes).unwrap();
    assert_eq!(back.encode().unwrap(), bytes, "decode then encode gives the same bytes");
    let (m1, m2) = (back.mass().unwrap(), r.mass().unwrap());
    assert!(close(m1.volume, m2.volume, 1e-9) && close(m1.area, m2.area, 1e-9), "{m1:?} {m2:?}");
}

#[test]
fn slice_fillet_chamfer() {
    let a = box_solid(Vec3::ZERO, Vec3::new(10.0, 10.0, 10.0)).unwrap();
    let (pos, neg) = slice(&a, Vec3::new(0.0, 0.0, 4.0), Vec3::Z).unwrap();
    assert!(close(pos.unwrap().mass().unwrap().volume, 600.0, 1e-9));
    assert!(close(neg.unwrap().mass().unwrap().volume, 400.0, 1e-9));
    let f = fillet(&a, &[Vec3::new(5.0, 0.0, 10.0)], 1.0).unwrap();
    let cut = 1.0 - std::f64::consts::PI / 4.0;
    assert!(close(f.mass().unwrap().volume, 1000.0 - cut * 10.0, 1e-4), "{}", f.mass().unwrap().volume);
    let c = chamfer(&a, &[Vec3::new(5.0, 0.0, 10.0)], 1.0).unwrap();
    assert!(close(c.mass().unwrap().volume, 1000.0 - 5.0, 1e-9));
    let closed = shell(&a, &[], 1.0).unwrap();
    assert!(close(closed.mass().unwrap().volume, 1000.0 - 512.0, 1e-9), "walls inside: {}", closed.mass().unwrap().volume);
    let s = shell(&a, &[Vec3::new(5.0, 5.0, 10.0)], 1.0).unwrap();
    assert!(close(s.mass().unwrap().volume, 1000.0 - 8.0 * 8.0 * 9.0, 1e-9), "{}", s.mass().unwrap().volume);
}

/// At 0 degrees the rim of a cylinder meets the seam along which its round face is closed. Picked
/// there, the rim is meant, as it is anywhere else.
#[test]
fn a_rim_is_blended_wherever_it_is_picked() {
    use std::f64::consts::PI;
    let (r, h, s) = (8.0, 10.0, 2.0);
    let rod = cylinder(Vec3::ZERO, Vec3::Z, r, h).unwrap();
    // What is cut off, turned about the axis: a triangle, and a square less a quarter circle.
    let bevel = PI * s * s * (r - s / 3.0);
    let round = 2.0 * PI * (s * s * (r - s / 2.0) - PI * s * s / 4.0 * (r - s + 4.0 * s / (3.0 * PI)));
    for angle in [0.0, 1.0, PI] {
        let at = Vec3::new(r * f64::cos(angle), r * f64::sin(angle), h);
        let b = chamfer(&rod, &[at], s).unwrap().mass().unwrap().volume;
        assert!(close(b, PI * r * r * h - bevel, 1e-6), "bevelled at {angle}: {b}");
        let f = fillet(&rod, &[at], s).unwrap().mass().unwrap().volume;
        assert!(close(f, PI * r * r * h - round, 1e-6), "rounded at {angle}: {f}");
    }
}

fn cube(x: f64, y: f64, z: f64, s: f64) -> Body {
    box_solid(Vec3::new(x, y, z), Vec3::new(x + s, y + s, z + s)).unwrap()
}

fn volume(b: &Body) -> f64 {
    b.mass().unwrap().volume
}

/// UNION of solids that only touch, or lie apart, gives one body of several solids. What is done to
/// one of them comes out as it does on that solid by itself, and the other stays as it is.
#[test]
fn one_of_several_solids_is_changed_by_itself() {
    let round = 4.0 * 0.25 * 0.25 * (1.0 - std::f64::consts::FRAC_PI_4);
    let other = [
        ("at a corner", cube(4.0, 4.0, 4.0, 2.0)),
        ("along an edge", cube(4.0, 4.0, 0.0, 4.0)),
        ("at the middle of an edge", cube(-2.0, -2.0, 1.0, 2.0)),
        ("along a side", cylinder(Vec3::new(2.0, 6.0, 1.0), Vec3::Z, 2.0, 9.0).unwrap()),
        ("at a point of its top", sphere(Vec3::new(2.0, 2.0, 5.0), 1.0).unwrap()),
        ("nowhere", cube(9.0, 0.0, 0.0, 1.0)),
    ];
    for (place, other) in &other {
        let (a, rest) = (cube(0.0, 0.0, 0.0, 4.0), volume(other));
        for both in [boolean(&a, other, BoolOp::Union), boolean(other, &a, BoolOp::Union)] {
            let both = both.unwrap().unwrap();
            let check = |what: &str, made: Result<Body>, want: f64| {
                let made = made.unwrap_or_else(|e| panic!("{what}, touched {place}: {e}"));
                assert!(close(volume(&made), want + rest, 1e-6), "{what}, touched {place}: {} for {}", volume(&made), want + rest);
                assert_eq!(made.solid_count().unwrap(), 2, "{what}, touched {place}");
            };
            // An edge the other may have split in two, and faces it may touch.
            let edge = Vec3::new(0.0, 0.0, 0.5);
            check("rounded", fillet(&both, &[edge], 0.25), 64.0 - round);
            check("bevelled", chamfer(&both, &[edge], 0.25), 64.0 - 4.0 * 0.25 * 0.25 / 2.0);
            check("the bottom moved out", offset_faces(&both, &[Vec3::new(1.0, 1.0, 0.0)], 0.5), 72.0);
            check("the top moved in", offset_faces(&both, &[Vec3::new(1.0, 1.0, 4.0)], -0.5), 56.0);
            check("a side moved in", offset_faces(&both, &[Vec3::new(1.0, 4.0, 2.0)], -0.5), 56.0);
        }
    }
}

/// The walls of every solid of a body are made, inside it.
#[test]
fn each_solid_of_a_body_is_hollowed() {
    for (x, y, z) in [(4.0, 4.0, 4.0), (4.0, 4.0, 0.0), (9.0, 0.0, 0.0)] {
        let both = boolean(&cube(0.0, 0.0, 0.0, 4.0), &cube(x, y, z, 4.0), BoolOp::Union).unwrap().unwrap();
        let b = shell(&both, &[], 0.5).unwrap();
        assert!(close(volume(&b), 2.0 * (64.0 - 27.0), 1e-9), "{} with the second at {x},{y},{z}", volume(&b));
        // The first opened at a side, the second closed.
        let b = shell(&both, &[Vec3::new(0.0, 2.0, 2.0)], 0.5).unwrap();
        assert!(close(volume(&b), 2.0 * (64.0 - 27.0) - 9.0 * 0.5, 1e-9), "{} with the second at {x},{y},{z}", volume(&b));
    }
}

/// A solid with a cavity, and one inside that cavity, are each changed with what is theirs.
#[test]
fn a_solid_inside_another_is_changed_by_itself() {
    let hollow = shell(&cube(0.0, 0.0, 0.0, 10.0), &[], 1.0).unwrap();
    let both = boolean(&hollow, &cube(3.0, 3.0, 3.0, 4.0), BoolOp::Union).unwrap().unwrap();
    let all = 1000.0 - 512.0 + 64.0;
    assert!(close(volume(&both), all, 1e-9));
    let inner = offset_faces(&both, &[Vec3::new(3.0, 5.0, 5.0)], 1.0).unwrap();
    assert!(close(volume(&inner), all + 16.0, 1e-9), "{}", volume(&inner));
    let outer = chamfer(&both, &[Vec3::new(5.0, 0.0, 0.0)], 0.5).unwrap();
    assert!(close(volume(&outer), all - 10.0 * 0.125, 1e-9), "{}", volume(&outer));
    let cavity = offset_faces(&both, &[Vec3::new(1.0, 5.0, 5.0)], 0.5).unwrap();
    assert!(close(volume(&cavity), all + 64.0 * 0.5, 1e-9), "{}", volume(&cavity));
}

/// An edge two solids share is an edge of both.
#[test]
fn an_edge_two_solids_share_is_blended_on_both() {
    // The second beside the first, and half past its end.
    for z in [0.0, 2.0] {
        let both = boolean(&cube(0.0, 0.0, 0.0, 4.0), &cube(4.0, 4.0, z, 4.0), BoolOp::Union).unwrap().unwrap();
        let b = chamfer(&both, &[Vec3::new(4.0, 4.0, 3.0)], 0.5).unwrap();
        assert!(close(volume(&b), 128.0 - 2.0 * 4.0 * 0.125, 1e-9), "{z}: {}", volume(&b));
        // Where only the first is, it alone is meant.
        if z > 0.0 {
            let b = chamfer(&both, &[Vec3::new(4.0, 4.0, 1.0)], 0.5).unwrap();
            assert!(close(volume(&b), 128.0 - 4.0 * 0.125, 1e-9), "{}", volume(&b));
        }
    }
}

/// Where a solid only lies against another, the line of contact is no edge of a face it crosses: a
/// point picked there means the corner that lies there, if there is one, and nothing else.
#[test]
fn a_line_of_contact_is_no_edge_of_the_face_it_crosses() {
    let round = 0.25 * 0.25 * (1.0 - std::f64::consts::FRAC_PI_4);
    // A round rod along the side of a box: no corner on either.
    let rod = cylinder(Vec3::new(2.0, 6.0, 1.0), Vec3::Z, 2.0, 2.0).unwrap();
    let both = boolean(&cube(0.0, 0.0, 0.0, 4.0), &rod, BoolOp::Union).unwrap().unwrap();
    for made in [fillet(&both, &[Vec3::new(2.0, 4.0, 2.0)], 0.25), chamfer(&both, &[Vec3::new(2.0, 4.0, 2.0)], 0.25)] {
        let said = made.err().map(|e| e.to_string()).unwrap_or_default();
        assert!(said.contains("no corner there"), "{said}");
    }
    // A three-sided bar standing on its edge in the middle of the top: the bar's edge is meant.
    let tip = [(0.0, 0.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, y)| Vec2::new(x, y));
    let outer = (0..3).map(|i| Seg::Line { a: tip[i], b: tip[(i + 1) % 3] }).collect();
    let upright = Frame { origin: Vec3::new(0.0, 0.0, 4.0), x: Vec3::X, y: Vec3::Z };
    let bar = extrude(&upright, &Profile { outer, holes: Vec::new() }, 2.0, 0.0).unwrap().pop().unwrap();
    let both = boolean(&cube(-2.0, -3.0, 0.0, 4.0), &bar, BoolOp::Union).unwrap().unwrap();
    assert_eq!(both.solid_count().unwrap(), 2);
    let b = fillet(&both, &[Vec3::new(0.0, -1.0, 4.0)], 0.25).unwrap();
    assert!(close(volume(&b), 66.0 - 2.0 * round, 1e-6), "{}", volume(&b));
    // A ring that lies on the top of a box and crosses the middle of its edge: the whole edge is meant.
    let ring = torus(Vec3::new(-1.0, 2.0, 8.0), 4.0, 2.0).unwrap();
    let both = boolean(&box_solid(Vec3::new(-1.0, -3.0, 3.0), Vec3::new(0.0, -1.0, 6.0)).unwrap(), &ring, BoolOp::Union).unwrap().unwrap();
    let b = fillet(&both, &[Vec3::new(-1.0, -2.0, 6.0)], 0.25).unwrap();
    assert!(close(volume(&b), volume(&both) - 2.0 * round, 1e-6), "{}", volume(&b));
}

/// What encloses no volume never takes the place of a solid that does.
#[test]
fn what_encloses_no_volume_is_refused() {
    let a = cube(0.0, 0.0, 0.0, 4.0);
    let (_, order) = a.0.to_record().unwrap();
    let open = solidcore_ops::trim::remove_faces(&a.0, &order, &[0]).unwrap();
    assert!(crate::body::enclosing(&a, open).is_err());
    assert!(crate::body::enclosing(&a, a.0.copy().unwrap()).is_ok());
}

/// A corner drawn in the middle of a side parts it in two faces. Moving one leaves the other, also in
/// a body of several solids.
#[test]
fn a_side_in_two_faces_stays_so() {
    let p = [(0.0, 0.0), (5.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)].map(|(x, y)| Vec2::new(x, y));
    let outer = (0..5).map(|i| Seg::Line { a: p[i], b: p[(i + 1) % 5] }).collect();
    let a = extrude(&Frame::xy(0.0), &Profile { outer, holes: Vec::new() }, 2.0, 0.0).unwrap().pop().unwrap();
    let (beside, one, two) = (cube(10.0, 10.0, 0.0, 2.0), cube(20.0, 0.0, 0.0, 1.0), cube(30.0, 0.0, 0.0, 1.0));
    for (others, more) in [(vec![], 0.0), (vec![&beside], 8.0), (vec![&one, &two], 2.0), (vec![&one, &beside, &two], 10.0)] {
        let body = together(&others.into_iter().chain([&a]).collect::<Vec<_>>());
        let moved = offset_faces(&body, &[Vec3::new(2.0, 0.0, 1.0)], 1.0).unwrap();
        assert!(close(volume(&moved), 200.0 + more + 5.0 * 2.0, 1e-9), "{}", volume(&moved));
    }
}

/// The solids as one body, in that order.
fn together(solids: &[&Body]) -> Body {
    let first = solids[0].transformed(&Mat4::IDENTITY).unwrap();
    solids[1..].iter().fold(first, |body, b| boolean(&body, b, BoolOp::Union).unwrap().unwrap())
}

#[test]
fn a_solid_is_changed_by_itself_wherever_it_comes_in_its_body() {
    let (box_, rod) = (cube(0.0, 0.0, 0.0, 4.0), cylinder(Vec3::new(2.0, 6.0, 1.0), Vec3::Z, 2.0, 2.0).unwrap());
    let (far, corner) = (cylinder(Vec3::new(50.0, 0.0, 0.0), Vec3::Z, 0.5, 1.0).unwrap(), cube(4.0, 4.0, 4.0, 1.0));
    let rest = volume(&rod) + volume(&far) + volume(&corner);
    let orders: [[&Body; 4]; 4] =
        [[&box_, &rod, &far, &corner], [&far, &box_, &rod, &corner], [&rod, &corner, &box_, &far], [&corner, &far, &rod, &box_]];
    for (i, order) in orders.iter().enumerate() {
        let body = together(order);
        assert_eq!(body.solid_count().unwrap(), 4);
        let check = |what: &str, made: Result<Body>, want: f64| {
            let made = made.unwrap_or_else(|e| panic!("{what}, order {i}: {e}"));
            assert!(close(volume(&made), want + rest, 1e-6), "{what}, order {i}: {} for {}", volume(&made), want + rest);
            made
        };
        let side = Vec3::new(1.0, 4.0, 3.5);
        check("the bottom moved out", offset_faces(&body, &[Vec3::new(1.0, 1.0, 0.0)], 0.5), 72.0);
        let moved = check("the side with the rod moved in", offset_faces(&body, &[side], -0.5), 56.0);
        // The rod and the box touch no more, and neither keeps a line from the other.
        assert_eq!(moved.edge_count(), 12 + 3 + 3 + 12, "order {i}");
        let round = 4.0 * 0.25 * 0.25 * (1.0 - std::f64::consts::FRAC_PI_4);
        check("the edge at the corner cube rounded", fillet(&body, &[Vec3::new(4.0, 4.0, 1.0)], 0.25), 64.0 - round);
    }
}

#[test]
fn a_corner_two_solids_share_is_of_one_edge() {
    let both = together(&[&cube(0.0, 0.0, 0.0, 4.0), &cube(4.0, 4.0, 4.0, 4.0)]);
    let b = chamfer(&both, &[Vec3::new(4.0, 4.0, 4.0)], 0.5).unwrap();
    assert!(close(volume(&b), 128.0 - 4.0 * 0.125, 1e-9), "{}", volume(&b));
}

/// A cone whose side was moved in, and a cylinder that lies along its end. The kernel kept all the faces and
/// took the inside of one of the two for empty space: such a union must not come back.
#[test]
fn a_union_that_lost_a_solid_is_refused() {
    let cone = cone(Vec3::new(1.0, 7.0, 1.0), Vec3::Y, 2.0, 1.0, 5.0).unwrap();
    let cone = offset_faces(&cone, &[Vec3::new(1.0, 9.5, 2.5)], -0.25).unwrap();
    let rod = cylinder(Vec3::new(1.0, 16.0, -2.0), Vec3::Z, 4.0, 4.0).unwrap();
    for (a, b) in [(&cone, &rod), (&rod, &cone)] {
        if let Ok(both) = boolean(a, b, BoolOp::Union) {
            let v = volume(&both.unwrap());
            assert!(close(v, volume(a) + volume(b), 1e-9), "{v} for {} and {}", volume(a), volume(b));
        }
    }
}

/// Given a body of solids that touch, one version of the kernel turned what a cut left of the first inside out,
/// and the one before cut with one of them only: what comes of such a body is what comes of each solid.
#[test]
fn a_body_of_solids_that_touch_is_combined_as_each_of_them_is() {
    let cases = [
        // A rod under a ball, and a cone across both.
        (
            cylinder(Vec3::new(-2.0, 2.0, 2.0), Vec3::Z, 4.0, 4.0),
            sphere(Vec3::new(1.0, 3.0, 10.0), 4.0),
            cone(Vec3::new(2.0, -2.0, 3.0), -Vec3::X, 4.0, 2.0, 1.0),
        ),
        // A ring with a box standing on it, and a rod across both.
        (
            torus(Vec3::new(3.0, 2.0, 0.0), 6.0, 1.0),
            box_solid(Vec3::new(-3.0, 0.0, 1.0), Vec3::new(-2.0, 3.0, 5.0)),
            cylinder(Vec3::new(-3.0, 3.0, 3.0), Vec3::X, 3.0, 2.0),
        ),
    ];
    for (i, (a, b, tool)) in cases.into_iter().enumerate() {
        let (a, b, tool) = (a.unwrap(), b.unwrap(), tool.unwrap());
        let both = together(&[&a, &b]);
        assert_eq!(both.solid_count().unwrap(), 2);
        let of = |x: &Body, y: &Body, op: BoolOp| boolean(x, y, op).unwrap_or_else(|e| panic!("{op:?}, case {i}: {e}")).map_or(0.0, |b| volume(&b));
        let common = of(&a, &tool, BoolOp::Intersect) + of(&b, &tool, BoolOp::Intersect);
        let (all, alone) = (volume(&a) + volume(&b), volume(&tool));
        assert!(common > 0.5, "{common}");
        for (what, is, want) in [
            ("joined", of(&both, &tool, BoolOp::Union), all + alone - common),
            ("cut", of(&both, &tool, BoolOp::Subtract), all - common),
            ("in common", of(&both, &tool, BoolOp::Intersect), common),
            ("cut by them", of(&tool, &both, BoolOp::Subtract), alone - common),
        ] {
            assert!(close(is, want, 1e-6), "{what}, case {i}: {is} for {want}");
        }
    }
}

/// Joined at once, solids are what they are joined one after another: those apart, or edge to edge, stay
/// pieces of the body, and those that overlap are one.
#[test]
fn many_solids_are_joined_at_once() {
    let board = (0..25).filter(|i| i % 2 == 0).map(|i| cube(4.0 * f64::from(i % 5), 4.0 * f64::from(i / 5), 0.0, 4.0));
    let mut solids: Vec<Body> = board.collect();
    solids.push(cube(50.0, 0.0, 0.0, 4.0));
    solids.push(cylinder(Vec3::new(2.0, 2.0, -1.0), Vec3::Z, 1.0, 6.0).unwrap());
    let one_by_one = together(&solids.iter().collect::<Vec<_>>());
    let at_once = union(solids).unwrap();
    let want = 14.0 * 64.0 + 2.0 * std::f64::consts::PI;
    for body in [&one_by_one, &at_once] {
        assert!(close(volume(body), want, 1e-9), "{} for {want}", volume(body));
        assert_eq!((body.solid_count().unwrap(), body.face_count()), (14, one_by_one.face_count()));
    }
    assert!(close(volume(&union(vec![cube(0.0, 0.0, 0.0, 4.0)]).unwrap()), 64.0, 1e-12));
    assert!(union(Vec::new()).is_err());
}

/// The kernel can't take this cone from this cylinder ("every region of it is void"), but it can keep of
/// the cylinder what lies in the space around the cone.
#[test]
fn a_cut_the_kernel_refuses_is_made_the_other_way_round() {
    let rod = cylinder(Vec3::new(-2.0, 2.0, 2.0), Vec3::Z, 4.0, 4.0).unwrap();
    let tool = cone(Vec3::new(2.0, -2.0, 3.0), -Vec3::X, 4.0, 2.0, 1.0).unwrap();
    let cut = boolean(&rod, &tool, BoolOp::Subtract).unwrap().unwrap();
    let common = boolean(&rod, &tool, BoolOp::Intersect).unwrap().unwrap();
    assert!(close(volume(&cut), volume(&rod) - volume(&common), 1e-6), "{}", volume(&cut));
    let ((lo, hi), (p, q)) = (cut.bounds().unwrap(), rod.bounds().unwrap());
    assert!((lo - p).len() < 1e-6 && (hi - q).len() < 1e-6, "{lo:?} {hi:?}");
}

#[test]
fn an_edge_of_a_sheet_beside_solids_is_not_taken_for_one_of_theirs() {
    let (two, other) = (together(&[&cube(0.0, 0.0, 0.0, 4.0), &cube(9.0, 0.0, 0.0, 1.0)]), cube(20.0, 0.0, 0.0, 2.0));
    let (record, order) = other.0.to_record().unwrap();
    let sheet = solidcore_ops::trim::remove_faces(&other.0, &order, &[1, 2, 3, 4, 5]).unwrap();
    let edge = record.edges.iter().find(|e| e.uses.iter().any(|u| u.face == 0)).unwrap();
    let [a, b] = edge.vertices.map(|v| from_arr(record.vertices[v as usize].point));
    let all = Body(solidcore_ops::boolean::union_all(vec![two.0.copy().unwrap(), sheet]).unwrap());
    assert_eq!((all.solid_count().unwrap(), all.face_count()), (2, 13));
    assert!(fillet(&all, &[(a + b) * 0.5], 0.25).is_err());
    let b = fillet(&all, &[Vec3::new(0.0, 0.0, 2.0)], 0.25).unwrap();
    assert!(close(volume(&b), 65.0 - 4.0 * 0.25 * 0.25 * (1.0 - std::f64::consts::FRAC_PI_4), 1e-6), "{}", volume(&b));
    assert_eq!(b.face_count(), 14);
}

#[test]
fn solids_far_from_each_other_are_changed_as_one_by_itself_is() {
    // A plate 0.05 thick, with a cube a kilometre away: the plate's two edges are not one place.
    let plate = box_solid(Vec3::ZERO, Vec3::new(4.0, 4.0, 0.05)).unwrap();
    let both = together(&[&cube(1e6, 0.0, 0.0, 1.0), &plate]);
    let b = chamfer(&both, &[Vec3::new(2.0, 0.0, 0.05)], 0.01).unwrap();
    assert!(close(volume(&b), 1.8 - 4.0 * 0.01 * 0.01 / 2.0, 1e-9), "{}", volume(&b));
}

#[test]
fn revolve_a_rectangle_into_a_ring() {
    // A 1 x 2 rectangle from x = 4 to 5, turned about the plane's y axis: a tube.
    let p = Profile {
        outer: vec![
            Seg::Line { a: Vec2::new(4.0, 0.0), b: Vec2::new(5.0, 0.0) },
            Seg::Line { a: Vec2::new(5.0, 0.0), b: Vec2::new(5.0, 2.0) },
            Seg::Line { a: Vec2::new(5.0, 2.0), b: Vec2::new(4.0, 2.0) },
            Seg::Line { a: Vec2::new(4.0, 2.0), b: Vec2::new(4.0, 0.0) },
        ],
        holes: Vec::new(),
    };
    let frame = Frame { origin: Vec3::ZERO, x: Vec3::new(1.0, 0.0, 0.0), y: Vec3::Z };
    let b = revolve(&frame, &p, Vec2::new(0.0, 0.0), Vec2::new(0.0, 1.0), std::f64::consts::TAU).unwrap().pop().unwrap();
    let want = std::f64::consts::PI * (25.0 - 16.0) * 2.0;
    assert!(close(b.mass().unwrap().volume, want, 1e-3), "{}", b.mass().unwrap().volume);
}

#[test]
fn transforms_move_and_mirror() {
    let a = box_solid(Vec3::ZERO, Vec3::new(1.0, 2.0, 3.0)).unwrap();
    let mut m = Mat4::IDENTITY;
    m.m[0][3] = 100.0;
    let moved = a.transformed(&m).unwrap().mass().unwrap();
    assert!(close(moved.min.x, 100.0, 1e-12) && close(moved.volume, 6.0, 1e-9));
    let mut mirror = Mat4::IDENTITY;
    mirror.m[0][0] = -1.0;
    let mm = a.transformed(&mirror).unwrap().mass().unwrap();
    assert!(close(mm.volume, 6.0, 1e-9) && close(mm.min.x, -1.0, 1e-12), "{mm:?}");
}

// ---- section 5's spike checks ----

/// Units and scale: the same part in inches (small numbers), metres-as-millimetres (large) and at
/// survey coordinates (far from the origin) gives the same answers, relative to its size.
#[test]
fn units_and_scale() {
    let part = |s: f64, at: Vec3| -> f64 {
        let a = box_solid(at, at + Vec3::new(10.0, 10.0, 10.0) * s).unwrap();
        let h = cylinder(at + Vec3::new(5.0, 5.0, -1.0) * s, Vec3::Z, 2.0 * s, 12.0 * s).unwrap();
        boolean(&a, &h, BoolOp::Subtract).unwrap().unwrap().mass().unwrap().volume / s.powi(3)
    };
    let want = 1000.0 - std::f64::consts::PI * 4.0 * 10.0;
    // Measured volumes come from a tessellation whose finest chord has a floor in absolute
    // units, so a very small part measures less closely (4e-4 at 1/100 scale): docs/solids.md.
    for (s, rel) in [(0.01, 1e-3), (1.0, 1e-4), (1000.0, 1e-4)] {
        let v = part(s, Vec3::ZERO);
        assert!(close(v, want, rel), "scale {s}: {v}");
    }
    // Survey coordinates: 5e5 from the origin, a 10-unit part.
    let v = part(1.0, Vec3::new(500_000.0, 4_000_000.0, 0.0) * 0.1);
    assert!(close(v, want, 1e-3), "far from the origin: {v}");
}

/// Determinism: the same operations give the same bytes on every run (undo and the tests compare
/// drawings).
#[test]
fn determinism() {
    let run = || {
        let a = box_solid(Vec3::ZERO, Vec3::new(10.0, 10.0, 10.0)).unwrap();
        let b = sphere(Vec3::new(10.0, 10.0, 10.0), 6.0).unwrap();
        let c = cylinder(Vec3::new(2.0, 2.0, -1.0), Vec3::Z, 1.5, 12.0).unwrap();
        let r = boolean(&a, &b, BoolOp::Subtract).unwrap().unwrap();
        boolean(&r, &c, BoolOp::Subtract).unwrap().unwrap().encode().unwrap()
    };
    let first = run();
    for _ in 0..3 {
        assert_eq!(run(), first);
    }
}

// ---- drawings ----

#[test]
fn top_view_of_a_box_with_a_hole() {
    let a = box_solid(Vec3::ZERO, Vec3::new(10.0, 10.0, 5.0)).unwrap();
    let h = cylinder(Vec3::new(5.0, 5.0, -1.0), Vec3::Z, 2.0, 7.0).unwrap();
    let r = boolean(&a, &h, BoolOp::Subtract).unwrap().unwrap();
    let v = project(&[&r], Vec3::new(0.0, 0.0, -1.0), Vec3::new(0.0, 1.0, 0.0)).unwrap();
    assert_eq!(v.unsupported_faces, 0);
    let visible: Vec<&Seg> = v.pieces.iter().filter(|p| p.seen == Seen::Visible).flat_map(|p| &p.segs).collect();
    let len = |s: &&Seg| match s {
        Seg::Line { a, b } => a.dist(*b),
        Seg::Arc { radius, sweep, .. } => radius * sweep.abs(),
        Seg::Curve(c) => c.start().dist(c.end()),
    };
    // The square outline's edges are exact lines; the hole's rim is a circle (exact when the
    // kernel keeps the intersection as a circle, chords otherwise).
    let exact: f64 = v.pieces.iter().filter(|p| p.seen == Seen::Visible && p.exact).flat_map(|p| &p.segs).map(|s| len(&s)).sum();
    assert!(exact >= 40.0 - 1e-9, "the square outline is exact: {exact}");
    let total: f64 = visible.iter().map(len).sum();
    assert!(close(total - 40.0, 2.0 * std::f64::consts::PI * 2.0, 1e-3), "the hole's circle is visible once: {}", total - 40.0);
    // Seen from the top, the bottom of the hole is hidden behind its top.
    assert!(v.pieces.iter().all(|p| p.seen != Seen::Uncertain));
}

#[test]
fn front_view_has_hidden_lines() {
    let a = box_solid(Vec3::ZERO, Vec3::new(10.0, 10.0, 5.0)).unwrap();
    let h = cylinder(Vec3::new(5.0, 5.0, -1.0), Vec3::Z, 2.0, 7.0).unwrap();
    let r = boolean(&a, &h, BoolOp::Subtract).unwrap().unwrap();
    let v = project(&[&r], Vec3::new(0.0, 1.0, 0.0), Vec3::Z).unwrap();
    let hidden: f64 = v
        .pieces
        .iter()
        .filter(|p| p.seen == Seen::Hidden)
        .flat_map(|p| &p.segs)
        .filter_map(|s| if let Seg::Line { a, b } = s { Some(a.dist(*b)) } else { None })
        .sum();
    assert!(close(hidden, 10.0, 1e-6), "the hole's two sides, 5 tall each, are hidden: {hidden}");
}

#[test]
fn section_of_a_plate_with_a_hole() {
    let a = box_solid(Vec3::ZERO, Vec3::new(20.0, 10.0, 4.0)).unwrap();
    let h = cylinder(Vec3::new(10.0, 5.0, -1.0), Vec3::Z, 2.0, 6.0).unwrap();
    let r = boolean(&a, &h, BoolOp::Subtract).unwrap().unwrap();
    let loops = section(&r, &Frame::xy(2.0)).unwrap();
    assert_eq!(loops.len(), 2, "the outline and the hole");
    let len = |l: &Vec<Seg>| -> f64 {
        l.iter()
            .map(|s| match s {
                Seg::Line { a, b } => a.dist(*b),
                Seg::Arc { radius, sweep, .. } => radius * sweep.abs(),
                Seg::Curve(c) => c.start().dist(c.end()),
            })
            .sum()
    };
    let mut lens: Vec<f64> = loops.iter().map(len).collect();
    lens.sort_by(f64::total_cmp);
    assert!(close(lens[0], 4.0 * std::f64::consts::PI, 1e-6), "{lens:?}");
    assert!(close(lens[1], 60.0, 1e-9), "{lens:?}");
    // A plane that misses the part: nothing.
    assert!(section(&r, &Frame::xy(50.0)).unwrap().is_empty());
}

#[test]
fn cylinder_seams_are_not_drawn() {
    let c = cylinder(Vec3::ZERO, Vec3::Z, 2.0, 5.0).unwrap();
    // Two circles; the side's seam line is left out.
    assert_eq!(c.display(0.0).unwrap().wires.len(), 2);
    let v = project(&[&c], Vec3::new(0.0, 1.0, 0.0), Vec3::Z).unwrap();
    let sil = v.pieces.iter().filter(|p| p.silhouette && p.seen == Seen::Visible).count();
    assert_eq!(sil, 2, "a cylinder seen from the front shows its two outline lines: {:?}", v.pieces);
}

#[test]
fn tilted_cylinder_and_inertia() {
    let c = cylinder(Vec3::new(1.0, 2.0, 3.0), Vec3::new(1.0, 0.0, 0.0), 1.0, 4.0).unwrap();
    let m = c.mass().unwrap();
    assert!(close(m.min.x, 1.0, 1e-6) && close(m.max.x, 5.0, 1e-6), "{m:?}");
    assert!(close(m.centroid.x, 3.0, 1e-6) && close(m.centroid.y, 2.0, 1e-6));
    // About its own axis (X here): m r^2 / 2 with m = pi r^2 h.
    let ix = std::f64::consts::PI * 4.0 / 2.0;
    assert!(close(m.moments.x, ix, 1e-4), "{m:?}");
}

/// A profile with holes is extruded and its holes cut (circles as cylinders, others as prisms):
/// holes that overlap are both cut, on a tilted plane whose axes are not unit length, either way
/// along the normal.
#[test]
fn extrude_cuts_holes_including_overlapping_ones() {
    let circ = |c: Vec2, r: f64| {
        vec![
            Seg::Arc { center: c, radius: r, start: 0.0, sweep: std::f64::consts::PI },
            Seg::Arc { center: c, radius: r, start: std::f64::consts::PI, sweep: std::f64::consts::PI },
        ]
    };
    let sq = [Vec2::new(60.0, 10.0), Vec2::new(60.0, 30.0), Vec2::new(80.0, 30.0), Vec2::new(80.0, 10.0)];
    let mut p = rect(100.0, 40.0);
    p.holes = vec![
        circ(Vec2::new(20.0, 20.0), 5.0),
        circ(Vec2::new(21.0, 20.0), 5.0),
        (0..4).map(|i| Seg::Line { a: sq[i], b: sq[(i + 1) % 4] }).collect(),
    ];
    // Two circles of radius 5 one apart: their union's area.
    let (r, d) = (5.0f64, 1.0f64);
    let lens = 2.0 * r * r * (d / (2.0 * r)).acos() - d / 2.0 * (4.0 * r * r - d * d).sqrt();
    let union = 2.0 * std::f64::consts::PI * r * r - lens;
    let want = (4000.0 - union - 400.0) * 3.0;
    let tilted = Frame { origin: Vec3::new(5.0, -2.0, 7.0), x: Vec3::new(2.0, 0.0, 0.0), y: Vec3::new(0.0, 0.0, 3.0) };
    for (frame, h) in [(Frame::xy(0.0), 3.0), (Frame::xy(1.0), -3.0), (tilted, 3.0)] {
        let b = extrude(&frame, &p, h, 0.0).unwrap().pop().unwrap();
        let v = b.mass().unwrap().volume;
        assert!(close(v, want, 1e-6), "{v} vs {want}");
    }
}

/// Holes that touch or overlap each other, and one drawn past the plate's edge, which takes away only what
/// lies on the plate.
#[test]
fn extrude_cuts_holes_that_touch_and_one_past_the_edge() {
    let hole = |x: f64, y: f64, r: f64| {
        let arc = |start: f64| Seg::Arc { center: Vec2::new(x, y), radius: r, start, sweep: std::f64::consts::PI };
        vec![arc(0.0), arc(std::f64::consts::PI)]
    };
    let mut p = rect(60.0, 40.0);
    // In rows like a sieve, two of them touching at a point.
    p.holes = (0..12).map(|i| hole(10.0 + 7.0 * f64::from(i % 6) + 3.5 * f64::from(i / 6), 10.0 + 6.1 * f64::from(i / 6), 3.0)).collect();
    p.holes.push(hole(52.0, 30.0, 3.0));
    p.holes.push(hole(46.0, 30.0, 3.0));
    let each = std::f64::consts::PI * 9.0;
    for (past, want) in [(false, 2400.0 - 14.0 * each), (true, 2400.0 - 14.5 * each)] {
        if past {
            p.holes.push(hole(0.0, 30.0, 3.0));
        }
        let v = volume(&extrude(&Frame::xy(0.0), &p, 5.0, 0.0).unwrap().pop().unwrap());
        assert!(close(v, want * 5.0, 1e-6), "{v} for {}", want * 5.0);
    }
}

/// Many holes (more than two, joined into one cutter before the cut), two of them overlapping
/// and one square: the same volume as the holes taken away one by one.
#[test]
fn extrude_cuts_many_holes_at_once() {
    let circ = |c: Vec2, r: f64| {
        vec![
            Seg::Arc { center: c, radius: r, start: 0.0, sweep: std::f64::consts::PI },
            Seg::Arc { center: c, radius: r, start: std::f64::consts::PI, sweep: std::f64::consts::PI },
        ]
    };
    let mut p = rect(300.0, 40.0);
    let r = 4.0f64;
    let mut holes: Vec<Vec<Seg>> = (0..20).map(|i| circ(Vec2::new(10.0 + 12.0 * f64::from(i), 12.0), r)).collect();
    // One overlapping the first, one apart along the plate.
    holes.push(circ(Vec2::new(11.0, 12.0), r));
    let sq = [Vec2::new(100.0, 25.0), Vec2::new(100.0, 35.0), Vec2::new(110.0, 35.0), Vec2::new(110.0, 25.0)];
    holes.push((0..4).map(|i| Seg::Line { a: sq[i], b: sq[(i + 1) % 4] }).collect());
    p.holes = holes;
    let d = 1.0f64;
    let lens = 2.0 * r * r * (d / (2.0 * r)).acos() - d / 2.0 * (4.0 * r * r - d * d).sqrt();
    let circles = 21.0 * std::f64::consts::PI * r * r - lens;
    let want = (300.0 * 40.0 - circles - 100.0) * 5.0;
    let b = extrude(&Frame::xy(0.0), &p, 5.0, 0.0).unwrap().pop().unwrap();
    let v = b.mass().unwrap().volume;
    assert!(close(v, want, 1e-6), "{v} vs {want}");
}
