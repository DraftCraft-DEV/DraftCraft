//! A typed `x,y,z` point puts a circle, an arc or a polyline in the plane at that height.

use draftcraft_engine::Session;
use draftcraft_engine::doc::EntityKind;

fn last(s: &Session) -> EntityKind {
    let d = s.doc().unwrap();
    d.model.last().map(|e| e.kind.clone()).expect("an entity")
}

#[test]
fn circle_takes_the_z_of_its_center() {
    let mut s = Session::new();
    s.cmdline("circle 1,2,7 3").unwrap();
    let EntityKind::Circle(c) = last(&s) else { panic!("circle") };
    assert_eq!((c.center.x, c.center.y, c.center.z, c.radius), (1.0, 2.0, 7.0, 3.0));
    // The next one, typed without a Z, is back at zero.
    s.cmdline("circle 0,0 1").unwrap();
    let EntityKind::Circle(c) = last(&s) else { panic!("circle") };
    assert_eq!(c.center.z, 0.0);
}

#[test]
fn arc_takes_the_z_of_its_first_point() {
    let mut s = Session::new();
    s.cmdline("arc 5,0,4 c 0,0,4 0,5,4").unwrap();
    let EntityKind::Arc(a) = last(&s) else { panic!("arc") };
    assert_eq!(a.center.z, 4.0);
}

#[test]
fn pline_takes_the_z_of_its_first_point() {
    let mut s = Session::new();
    s.cmdline("pline 0,0,6 5,0 5,5").unwrap();
    s.cmdline("").unwrap();
    let EntityKind::LwPolyline(p) = last(&s) else { panic!("lwpolyline") };
    assert_eq!(p.elevation, 6.0);
}

#[test]
fn move_and_copy_carry_a_typed_z() {
    let mut s = Session::new();
    s.cmdline("line 0,0,0 10,0,0").unwrap();
    s.cmdline("").unwrap();
    s.cmdline("copy all").unwrap();
    s.cmdline("").unwrap();
    s.cmdline("0,0,0").unwrap();
    s.cmdline("0,5,3").unwrap();
    s.cmdline("").unwrap();
    let EntityKind::Line(l) = last(&s) else { panic!("line") };
    assert_eq!((l.a.y, l.a.z, l.b.z), (5.0, 3.0, 3.0));
    s.cmdline("move all").unwrap();
    s.cmdline("").unwrap();
    s.cmdline("0,0,0").unwrap();
    s.cmdline("0,0,2").unwrap();
    let z: Vec<f64> = s.doc().unwrap().model.iter().filter_map(|e| if let EntityKind::Line(l) = &e.kind { Some(l.a.z) } else { None }).collect();
    assert_eq!(z, vec![2.0, 5.0]);
}
