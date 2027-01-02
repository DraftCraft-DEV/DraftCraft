//! Dimensioning a row of holes: aiming at a hole whose centre the previous dimension measures
//! finds the centre, not the start of that dimension's extension line beside it (#214).

use draftcraft_engine::Session;
use draftcraft_engine::doc::{Drawing, EntityKind, Space};
use draftcraft_engine::geom::Vec2;
use draftcraft_engine::snap::{self, mode};
use serde_json::json;

#[test]
fn the_next_dimension_starts_at_the_centre_of_the_hole() {
    let mut s = Session::empty();
    s.open_drawing(Drawing::new_metric(), "Holes", None);
    for x in [20, 50, 80, 110] {
        s.execute("circle", &json!({"center": [x, 20], "radius": 4})).unwrap();
    }
    s.cmdline("dimlinear 20,20 50,20 35,40").unwrap();
    // Just above the centre, on the start of the extension line; the aperture takes in both.
    let modes = s.settings.osmode | s.settings.snap_extras();
    assert_ne!(modes & (mode::END | mode::CEN), 0);
    let at = |s: &Session, modes: u32| snap::osnap(s.doc().unwrap(), &Space::Model, Vec2::new(50.0, 20.625), 1.0, modes, None, false).unwrap();
    let hit = at(&s, modes);
    assert_eq!((hit.mode, hit.point), (mode::CEN, Vec2::new(50.0, 20.0)));
    s.execute("dimaligned", &json!({"p1": [hit.point.x, hit.point.y], "p2": [80, 20], "at": [65, 40]})).unwrap();
    let d = s.doc().unwrap();
    let Some(EntityKind::Dimension(dim)) = d.space(&Space::Model).unwrap().iter().last().map(|e| e.kind.clone()) else { panic!("no dimension") };
    assert!((dim.p13.xy().dist(dim.p14.xy()) - 30.0).abs() < 1e-9);
}

#[test]
fn osoptions_is_typed_at_the_command_line() {
    let mut s = Session::new();
    s.cmdline("OSOPTIONS 1").unwrap();
    assert!(s.settings.osnap_dim_ext, "extension lines are found");
    s.cmdline("OSOPTIONS 5").unwrap();
    assert!(!s.settings.osnap_dim_ext, "and left out again");
}
