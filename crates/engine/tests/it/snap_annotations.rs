//! Snaps on dimensions, justified text and hatches; the snap grid's base and angle (#334).

use draftcraft_doc::{Common, EntityKind, HAlign, Space, Text, VAlign};
use draftcraft_engine::Session;
use draftcraft_engine::snap::{self, mode};
use draftcraft_geom::{Vec2, Vec3};
use serde_json::json;

/// The snap of `modes` near `p` (a hair off it, inside a 0.1 aperture).
fn snap_at(s: &Session, p: Vec2, modes: u32) -> Option<(Vec2, u32)> {
    snap::osnap(s.doc().unwrap(), &Space::Model, p + Vec2::new(0.02, -0.01), 0.1, modes, None, false).map(|h| (h.point, h.mode))
}

fn handle(s: &mut Session, cmd: &str, p: serde_json::Value) -> String {
    let r = s.execute(cmd, &p).unwrap();
    r.get("handle").unwrap_or(&r["handles"][0]).as_str().unwrap().to_string()
}

#[test]
fn dimensions_snap_to_their_lines_and_definition_points() {
    let mut s = Session::new();
    s.cmdline("dimlinear 0,0 10,0 5,3").unwrap();
    assert!(s.running.is_none());
    // Endpoint: the dimension line's end; Node: the extension line origins.
    assert_eq!(snap_at(&s, Vec2::new(10.0, 3.0), mode::END), Some((Vec2::new(10.0, 3.0), mode::END)));
    assert_eq!(snap_at(&s, Vec2::new(0.0, 0.0), mode::NOD), Some((Vec2::new(0.0, 0.0), mode::NOD)));
    assert_eq!(snap_at(&s, Vec2::new(10.0, 0.0), mode::NOD), Some((Vec2::new(10.0, 0.0), mode::NOD)));

    // A dimension with a block (as read from a file) snaps to the block's objects.
    let l = handle(&mut s, "line", json!({ "points": [[0, 7], [10, 7]] }));
    s.execute("block", &json!({ "name": "DIMGEOM", "base": [0, 0], "handles": [l], "keep": "delete" })).unwrap();
    let d = s.doc_mut().unwrap();
    let dim = d.model.iter().find(|e| matches!(e.kind, EntityKind::Dimension(_))).unwrap().handle;
    d.model.modify(dim, |e| {
        if let EntityKind::Dimension(dm) = &mut e.kind {
            dm.block = Some("DIMGEOM".into());
        }
    });
    assert_eq!(snap_at(&s, Vec2::new(10.0, 7.0), mode::END), Some((Vec2::new(10.0, 7.0), mode::END)));
}

#[test]
fn justified_text_snaps_and_grips_at_its_alignment_point() {
    let mut s = Session::new();
    // As read from DXF: a right-justified text keeps group 10 (start) and group 11 (alignment).
    let t = Text {
        insert: Vec3::new(0.0, 0.0, 0.0),
        align_pt: Some(Vec3::new(10.0, 0.0, 0.0)),
        height: 1.0,
        value: "ABCDEFGHIJ".into(),
        rotation: 0.0,
        width_factor: 1.0,
        oblique: 0.0,
        style: "Standard".into(),
        halign: HAlign::Right,
        valign: VAlign::Baseline,
        backwards: false,
        upside_down: false,
    };
    s.doc_mut().unwrap().add(&Space::Model, Common::default(), EntityKind::Text(t.clone())).unwrap();
    assert_eq!(snap_at(&s, Vec2::new(10.0, 0.0), mode::INS), Some((Vec2::new(10.0, 0.0), mode::INS)));
    assert_eq!(snap_at(&s, Vec2::new(0.0, 0.0), mode::INS), None);
    assert_eq!(EntityKind::Text(t.clone()).grips(), vec![Vec2::new(10.0, 0.0)]);
    // Left-baseline and fit text: the start point.
    for (h, v) in [(HAlign::Left, VAlign::Baseline), (HAlign::Fit, VAlign::Baseline)] {
        assert_eq!(Text { halign: h, valign: v, ..t.clone() }.justify_point(), Vec2::new(0.0, 0.0));
    }
    assert_eq!(Text { halign: HAlign::Left, valign: VAlign::Top, ..t.clone() }.justify_point(), Vec2::new(10.0, 0.0));
}

#[test]
fn hatches_snap_only_with_osnaphatch() {
    let mut s = Session::new();
    let r = handle(&mut s, "rectang", json!({ "p1": [0, 0], "p2": [10, 5] }));
    s.execute("hatch", &json!({ "handles": [r] })).unwrap();
    s.execute("erase", &json!({ "handles": [r] })).unwrap();
    assert!(matches!(s.doc().unwrap().model.iter().last().map(|e| &e.kind), Some(EntityKind::Hatch(_))));
    assert_eq!(snap_at(&s, Vec2::new(10.0, 5.0), mode::END), None);
    assert_eq!(s.execute("getvar", &json!({ "name": "OSNAPHATCH" })).unwrap()["value"], json!(0));
    s.cmdline("setvar osnaphatch 1").unwrap();
    assert!(s.settings.osnaphatch);
    let modes = mode::END | mode::HATCH;
    assert_eq!(snap_at(&s, Vec2::new(10.0, 5.0), modes).map(|h| h.0), Some(Vec2::new(10.0, 5.0)));
}

#[test]
fn grid_snap_follows_snapbase_and_snapang() {
    let mut s = Session::new();
    assert_eq!(snap::grid_frame(s.doc().unwrap()), (Vec2::ZERO, 0.0));
    s.cmdline("setvar snapbase 0.5,0.25").unwrap();
    s.cmdline("setvar snapang 30").unwrap();
    let (origin, angle) = snap::grid_frame(s.doc().unwrap());
    assert_eq!(origin, Vec2::new(0.5, 0.25));
    assert!((angle - 30f64.to_radians()).abs() < 1e-12);
    // Two units along the turned x axis and one along its y axis, nudged off the grid.
    let (u, v) = (Vec2::from_angle(angle), Vec2::from_angle(angle).perp());
    let on = origin + u * 2.0 + v * 1.0;
    let p = snap::grid_snap(on + Vec2::new(0.1, -0.15), Vec2::new(1.0, 1.0), origin, angle);
    assert!(p.near(on, 1e-12), "{p:?} vs {on:?}");
    // Unturned, from SNAPBASE.
    assert_eq!(snap::grid_snap(Vec2::new(1.4, 1.1), Vec2::new(1.0, 1.0), origin, 0.0), Vec2::new(1.5, 1.25));
}

/// The snap of `modes` at exactly `p`, in an aperture of `aperture`.
fn snap_exact(s: &Session, p: Vec2, aperture: f64, modes: u32) -> Option<(Vec2, u32)> {
    snap::osnap(s.doc().unwrap(), &Space::Model, p, aperture, modes, None, false).map(|h| (h.point, h.mode))
}

/// A part corner at (0, 0) and (10, 0) (a line up the right side too) with a dimension of the
/// bottom edge below it, in a drawing of `drawing`'s units.
fn dimensioned_part(drawing: draftcraft_doc::Drawing) -> Session {
    let mut s = Session::new();
    s.open_drawing(drawing, "part", None);
    s.execute("line", &json!({ "points": [[0, 0], [10, 0], [10, 5]] })).unwrap();
    s.cmdline("dimlinear 0,0 10,0 5,-3").unwrap();
    assert!(s.running.is_none());
    s
}

#[test]
fn the_corner_wins_near_an_extension_line_start() {
    // Standard (DIMEXO 0.0625) and ISO-25 (DIMEXO 0.625): the extension line starts that far
    // below the corner, and the cursor between the two used to snap to its start.
    for (drawing, exo, aperture, cursors) in [
        (draftcraft_doc::Drawing::default(), 0.0625, 0.2, vec![(10.0, -0.02), (10.0, -0.04), (10.0, -0.06), (10.0, -0.1), (0.0, -0.05)]),
        (draftcraft_doc::Drawing::new_metric(), 0.625, 1.0, vec![(10.0, -0.3), (10.0, -0.4), (10.0, -0.7), (0.0, -0.65)]),
    ] {
        let s = dimensioned_part(drawing);
        let dim = s.doc().unwrap().model.iter().find_map(|e| match &e.kind {
            EntityKind::Dimension(dm) => Some(dm.style.clone()),
            _ => None,
        });
        let style = s.doc().unwrap().dim_style(&dim.unwrap()).unwrap().clone();
        assert!((style.ext_offset - exo).abs() < 1e-9, "{}: DIMEXO {}", style.name, style.ext_offset);
        for modes in [4133, 4133 | mode::NOD, mode::END | mode::INT | mode::NOD | mode::NEA] {
            for (x, y) in &cursors {
                let corner = Vec2::new(*x, 0.0);
                assert_eq!(
                    snap_exact(&s, Vec2::new(*x, *y), aperture, modes),
                    Some((corner, mode::END)),
                    "{}: cursor ({x}, {y}), modes {modes}",
                    style.name
                );
            }
        }
    }
}

#[test]
fn extension_lines_give_no_snap_points() {
    let s = dimensioned_part(draftcraft_doc::Drawing::default());
    // The extension lines run from (0, -0.0625) and (10, -0.0625) to 0.18 past the dimension
    // line at y = -3: no Endpoint at either end, no Midpoint, nothing on them for Nearest,
    // Perpendicular or Intersection.
    let all = mode::END | mode::MID | mode::INT | mode::APP | mode::PER | mode::NEA | mode::EXT;
    for x in [0.0, 10.0] {
        for y in [-0.0625, -1.5, -3.18, -2.2] {
            let hit = snap_exact(&s, Vec2::new(x, y), 0.05, all);
            assert!(hit.is_none(), "({x}, {y}): {hit:?}");
        }
        // Perpendicular from a base point to the left of an extension line.
        let per = snap::osnap(s.doc().unwrap(), &Space::Model, Vec2::new(x, -1.5), 0.05, mode::PER, Some(Vec2::new(x - 4.0, -1.5)), false);
        assert!(per.is_none(), "{per:?}");
    }
    // The dimension line still crosses the extension line's path, but no intersection is found
    // with a line drawn across an extension line.
    let mut s = s;
    s.execute("line", &json!({ "points": [[-1, -1.5], [1, -1.5]] })).unwrap();
    assert_eq!(snap_exact(&s, Vec2::new(0.0, -1.5), 0.05, mode::INT), None);
    // The arrow tips (the dimension line's ends) and the definition points still snap.
    assert_eq!(snap_exact(&s, Vec2::new(10.0, -3.0), 0.05, mode::END), Some((Vec2::new(10.0, -3.0), mode::END)));
    assert_eq!(snap_exact(&s, Vec2::new(0.0, 0.0), 0.05, mode::NOD), Some((Vec2::new(0.0, 0.0), mode::NOD)));
}

#[test]
fn node_snaps_to_the_dimension_text() {
    let mut s = Session::new();
    s.cmdline("dimlinear 0,0 10,0 5,3").unwrap();
    let text = s.doc().unwrap().model.iter().find_map(|e| match &e.kind {
        EntityKind::Dimension(dm) => Some(dm.text_mid.xy()),
        _ => None,
    });
    let text = text.unwrap();
    assert!(text.dist(Vec2::new(5.0, 3.0)) < 0.5, "the text sits on the dimension line's middle: {text:?}");
    assert_eq!(snap_exact(&s, text + Vec2::new(0.01, 0.01), 0.1, mode::NOD), Some((text, mode::NOD)));
}

#[test]
fn extension_lines_of_a_dimension_read_from_a_file_give_no_snap_points() {
    // A dimension saved to DXF and read back is drawn from its `*D` block.
    let s = dimensioned_part(draftcraft_doc::Drawing::default());
    let dxf = draftcraft_io::write_dxf(s.doc().unwrap());
    let back = draftcraft_io::read_dxf(dxf.as_bytes()).unwrap();
    let mut s = Session::new();
    s.open_drawing(back, "part", None);
    let dim = s.doc().unwrap().model.iter().find_map(|e| match &e.kind {
        EntityKind::Dimension(dm) => Some(dm.clone()),
        _ => None,
    });
    let dim = dim.unwrap();
    let blk = s.doc().unwrap().block(dim.block.as_deref().unwrap()).unwrap();
    assert!(
        blk.entities.iter().any(|e| matches!(&e.kind, EntityKind::Line(l) if (l.a.y + 0.0625).abs() < 1e-9)),
        "the block has the extension lines"
    );
    assert_eq!(snap_exact(&s, Vec2::new(10.0, -0.06), 0.2, 4133), Some((Vec2::new(10.0, 0.0), mode::END)));
    for y in [-0.0625, -1.5, -3.18] {
        assert_eq!(snap_exact(&s, Vec2::new(10.0, y), 0.05, mode::END | mode::MID | mode::NEA), None, "y = {y}");
    }
    assert_eq!(snap_exact(&s, Vec2::new(10.0, -3.0), 0.05, mode::END), Some((Vec2::new(10.0, -3.0), mode::END)));
}

/// `s`'s drawing saved to DXF and read back, so its dimensions are drawn from their `*D` blocks.
fn through_dxf(s: &Session) -> Session {
    let back = draftcraft_io::read_dxf(draftcraft_io::write_dxf(s.doc().unwrap()).as_bytes()).unwrap();
    let mut s = Session::new();
    s.open_drawing(back, "part", None);
    s
}

#[test]
fn radial_dimensions_in_line_with_their_centre_mark_keep_their_snaps() {
    // A radius and a diameter dimension with the text outside, at 0° and 90°: the dimension line
    // runs in line with the centre mark's bar, and is no extension line.
    let mut s = Session::new();
    // Text aligned with the line (DIMTOH off), so the line stays straight at 90° too.
    s.execute("dimstyle", &json!({ "name": "Standard", "textOutsideHorizontal": false })).unwrap();
    s.script("circle 0,0 10\ndimradius 10,0 20,0\n").unwrap();
    s.script("circle 100,0 10\ndimradius 100,10 100,20\n").unwrap();
    s.script("circle 0,100 10\ndimdiameter 10,100 20,100\n").unwrap();
    s.script("circle 100,100 10\ndimdiameter 100,110 100,120\n").unwrap();
    assert!(s.running.is_none());
    let c = s.doc().unwrap().dim_style("Standard").unwrap().center_mark;
    assert!(c > 0.0, "DIMCEN {c}");
    let read = through_dxf(&s);
    let with_blocks = read.doc().unwrap().model.iter().filter(|e| matches!(&e.kind, EntityKind::Dimension(dm) if dm.block.is_some())).count();
    assert_eq!(with_blocks, 4, "read back, the dimensions are drawn from their blocks");
    for (what, s) in [("drawn", &s), ("read from DXF", &read)] {
        for (tip, centre, along) in [
            (Vec2::new(10.0, 0.0), Vec2::new(0.0, 0.0), Vec2::X),
            (Vec2::new(100.0, 10.0), Vec2::new(100.0, 0.0), Vec2::Y),
            (Vec2::new(10.0, 100.0), Vec2::new(0.0, 100.0), Vec2::X),
            (Vec2::new(100.0, 110.0), Vec2::new(100.0, 100.0), Vec2::Y),
        ] {
            // The arrow tip: Endpoint, and Nearest on the dimension line just outside it.
            assert_eq!(snap_exact(s, tip + along * 0.01, 0.05, mode::END), Some((tip, mode::END)), "{what}: tip {tip:?}");
            let near = snap_exact(s, tip + along * 2.0 + along.perp() * 0.01, 0.05, mode::NEA);
            assert!(near.is_some_and(|(p, _)| p.dist(tip + along * 2.0) < 1e-6), "{what}: Nearest beside {tip:?}: {near:?}");
            // The centre mark's ends snap: it isn't an extension line.
            let end = centre + along * c;
            assert_eq!(snap_exact(s, end + along * 0.005, 0.02, mode::END), Some((end, mode::END)), "{what}: centre mark at {centre:?}");
        }
    }
}

#[test]
fn a_moved_dimension_read_from_a_file_snaps_where_it_is_drawn() {
    // DXF group 12: a dimension moved by another program keeps its `*D` block where it was, with
    // the offset in its insertion point.
    let mut s = through_dxf(&dimensioned_part(draftcraft_doc::Drawing::default()));
    let off = Vec3::new(0.0, 20.0, 0.0);
    let d = s.doc_mut().unwrap();
    let dim = d.model.iter().find(|e| matches!(e.kind, EntityKind::Dimension(_))).unwrap().handle;
    d.model.modify(dim, |e| {
        if let EntityKind::Dimension(dm) = &mut e.kind {
            assert!(dm.block.is_some());
            dm.insertion_point = off;
            for p in [&mut dm.defpt, &mut dm.p13, &mut dm.p14, &mut dm.text_mid] {
                *p = *p + off;
            }
        }
    });
    // The arrow tip snaps where it is drawn, and the extension lines there give nothing.
    assert_eq!(snap_exact(&s, Vec2::new(10.0, 17.0), 0.05, mode::END), Some((Vec2::new(10.0, 17.0), mode::END)));
    assert_eq!(snap_exact(&s, Vec2::new(10.0, -3.0), 0.05, mode::END), None);
    for y in [19.9375, 18.5, 16.82] {
        assert_eq!(snap_exact(&s, Vec2::new(10.0, y), 0.05, mode::END | mode::MID | mode::NEA), None, "y = {y}");
    }
}
