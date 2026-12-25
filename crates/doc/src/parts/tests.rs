//! Part tests. The parts are made up in the shape the DSTV standard describes.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use super::*;
use crate::{Circle, LwPolyline};
use draftcraft_dstv::{marks, member, read_nc1_bytes};
use draftcraft_geom::{PolyVertex, Vec2};

const PLATE: &str = "ST\n o1\n d1\n p1\n m1\n S355\n 2\n PL10\n B\n 200\n 100\n 10\n 10\n 10\n 0\nBO\n v 50 50 20\nAK\n v 0 0\n v 200 0\n v 200 100\n v 0 100\n v 0 0\nIK\n v 100 20\n v 140 20\n v 140 40\n v 100 20\nKO\n v 10s 10 0\n v 90s 10 0\nPU\n v 20s 80 0\nSI\n v 30u 70 0 8 P104\nEN\n";

/// A drawing with `text` opened as a part, as the file reader makes it.
fn opened(text: &str) -> (Drawing, String) {
    let file = read_nc1_bytes(text.as_bytes()).unwrap();
    let m = member(&file, None, None).unwrap();
    let (part, _) = part_from_header(&file.header, m.faces.first().map(|f| f.plate.thickness));
    let mut d = Drawing::new_metric();
    let mut b = Block::new(&part.mark);
    b.units = 4;
    for (layer, kind) in flat_objects(&m, &marks(&file)) {
        ensure_part_layer(&mut d, layer);
        let mut e = Entity::new(d.new_handle(), kind);
        e.common.layer = layer.into();
        b.entities.push(e);
    }
    set_part(&mut b, &part);
    assert!(set_nc1(&mut b, &KeptNc1 { bytes: text.as_bytes().to_vec(), ..KeptNc1::default() }));
    let name = b.name.clone();
    d.blocks.insert(name.clone(), Arc::new(b));
    (d, name)
}

fn edit(d: &mut Drawing, name: &str, f: impl FnOnce(&mut Block)) {
    let b = d.blocks.get_mut(name).unwrap();
    let old = b.clone();
    let b = Arc::make_mut(b);
    f(b);
    mark_reshaped(&old, b);
}

fn written(d: &Drawing, name: &str, quantity: i64) -> Result<Nc1Written, String> {
    part_nc1(d, d.block(name).unwrap(), quantity)
}

fn circle(x: f64, y: f64, radius: f64) -> EntityKind {
    EntityKind::Circle(Circle { center: Vec3::new(x, y, 0.0), radius })
}

fn poly(points: &[(f64, f64, f64)]) -> EntityKind {
    let vertices = points.iter().map(|(x, y, bulge)| PolyVertex { bulge: *bulge, ..PolyVertex::new(Vec2::new(*x, *y)) }).collect();
    EntityKind::LwPolyline(LwPolyline { vertices, closed: true, const_width: 0.0, elevation: 0.0, plinegen: false })
}

#[test]
fn an_unchanged_part_is_written_as_the_file_it_came_from() {
    let (d, name) = opened(PLATE);
    let w = written(&d, &name, 2).unwrap();
    assert!(w.original);
    assert_eq!(w.bytes, PLATE.as_bytes());
    // Another quantity changes that line alone.
    let w = written(&d, &name, 7).unwrap();
    assert!(w.original);
    assert_eq!(String::from_utf8(w.bytes).unwrap(), PLATE.replace("\n 2\n", "\n 7\n"));
}

#[test]
fn changed_data_changes_its_header_lines_and_a_changed_thickness_the_plate() {
    let (mut d, name) = opened(PLATE);
    edit(&mut d, &name, |b| {
        let mut p = part_of(b).unwrap().read().unwrap();
        p.set("grade", Some(Field::Text("S275".into()))).unwrap();
        p.set("mark", Some(Field::Text("P-9".into()))).unwrap();
        set_part(b, &p);
    });
    let w = written(&d, &name, 2).unwrap();
    assert!(w.original);
    assert_eq!(String::from_utf8(w.bytes).unwrap(), PLATE.replace(" S355\n", " S275\n").replace(" m1\n", " P-9\n"));
    edit(&mut d, &name, |b| {
        let mut p = part_of(b).unwrap().read().unwrap();
        p.set("thickness", Some(Field::Real(12.0))).unwrap();
        set_part(b, &p);
    });
    let w = written(&d, &name, 2).unwrap();
    assert!(!w.original);
    let back = read_nc1_bytes(&w.bytes).unwrap();
    assert_eq!((back.header.profile.as_str(), back.header.steel_grade.as_str()), ("PL12", "S275"));
    assert_eq!(draftcraft_dstv::Plate::new(&back, None).unwrap().thickness, 12.0);
}

#[test]
fn an_edited_part_is_written_from_its_geometry_whoever_edited_it() {
    let (d, name) = opened(PLATE);
    // An edit DraftCraft marks, and one another program made without saying so.
    for told in [true, false] {
        let mut d = d.clone();
        let h = d.new_handle();
        let add = |b: &mut Block| {
            let mut e = Entity::new(h, circle(170.0, 70.0, 6.0));
            e.common.layer = INSIDE.into();
            b.entities.push(e);
        };
        if told {
            edit(&mut d, &name, add)
        } else {
            add(Arc::make_mut(d.blocks.get_mut(&name).unwrap()))
        }
        assert_eq!(nc1_of(d.block(&name).unwrap()).unwrap().read().unwrap().changed, told);
        let w = written(&d, &name, 2).unwrap();
        assert!(!w.original);
        assert_eq!((w.skipped, w.left_out.len()), (0, 0));
        let back = read_nc1_bytes(&w.bytes).unwrap();
        assert_eq!((back.holes.len(), back.cutouts.len(), back.header.piece.as_str()), (2, 1, "m1"));
        // Its marks are written too, and draw the same again.
        let m = member(&back, None, None).unwrap();
        let drawn = flat_objects(&m, &marks(&back));
        let on = |l: &str| drawn.iter().filter(|(x, _)| *x == l).map(|(_, k)| format!("{k:?}")).collect::<Vec<_>>();
        let b = d.block(&name).unwrap();
        let had = |l: &str| b.entities.iter().filter(|e| e.common.layer == l).map(|e| format!("{:?}", e.kind)).collect::<Vec<_>>();
        for layer in [ETCH, PUNCH, TEXT] {
            assert_eq!(on(layer), had(layer), "{layer}");
        }
    }
}

#[test]
fn what_the_geometry_does_not_hold_is_named() {
    let (mut d, name) = opened(&PLATE.replace("EN\n", "KA\n v 100 0 5 90 0\nEN\n"));
    edit(&mut d, &name, |b| {
        let h = b.entities.iter().find(|e| matches!(e.kind, EntityKind::Circle(_))).unwrap().handle;
        b.entities.remove(h);
        b.entities.push(Entity::new(h, circle(900.0, 900.0, 5.0)));
    });
    let w = written(&d, &name, 1).unwrap();
    assert_eq!((w.left_out, w.skipped), (vec!["KA".to_string()], 1), "a circle outside the plate is not a hole");
}

#[test]
fn a_part_that_cannot_be_written_says_why() {
    let (d, name) = opened(PLATE);
    let why = |f: &dyn Fn(&mut Block)| {
        let mut d = d.clone();
        edit(&mut d, &name, f);
        written(&d, &name, 1).unwrap_err()
    };
    let reshape = |b: &mut Block| b.entities = EntityStore::new();
    let set = |b: &mut Block, f: &str, v: Option<Field>| {
        let mut p = part_of(b).unwrap().read().unwrap();
        p.set(f, v).unwrap();
        set_part(b, &p);
    };
    assert!(why(&|b| reshape(b)).contains("outline"));
    assert!(why(&|b| set(b, "thickness", None)).contains("PARTDATA"));
    assert!(
        why(&|b| {
            reshape(b);
            set(b, "code", Some(Field::Text("I".into())));
        })
        .contains("only plates")
    );
    assert!(why(&|b| b.xrecords.clear()).contains("not a part"));
    assert!(why(&|b| b.xrecords.first_mut().unwrap().tags.first_mut().unwrap().value = "DEV part 9".into()).contains("newer"));
    assert!(why(&|b| b.xrecords.first_mut().unwrap().tags.truncate(2)).contains("damaged"));
}

#[test]
fn a_file_without_a_mark_is_still_written_as_it_was() {
    let text = PLATE.replace("\n m1\n", "\n\n");
    let (mut d, name) = opened(&text.replace("\n\n", "\n x\n"));
    edit(&mut d, &name, |b| {
        assert!(set_nc1(b, &KeptNc1 { bytes: text.as_bytes().to_vec(), ..KeptNc1::default() }));
        let mut p = part_of(b).unwrap().read().unwrap();
        p.mark = "from the file name".into();
        p.extra.push((UNMARKED.into(), Field::Flag(true)));
        set_part(b, &p);
    });
    assert_eq!(String::from_utf8(written(&d, &name, 2).unwrap().bytes).unwrap(), text);
}

#[test]
fn a_plate_with_arcs_and_inch_units_measures_right() {
    // A 4 x 2 inch slot-ended plate: its ends are half circles, one of its holes in the round end.
    let mut d = Drawing::new_imperial();
    d.header.set_i64("INSUNITS", 1);
    let mut b = Block::new("P");
    for (h, k) in
        [(1, poly(&[(0.0, 0.0, 0.0), (4.0, 0.0, 1.0), (4.0, 2.0, 0.0), (0.0, 2.0, 1.0)])), (2, circle(4.6, 1.0, 0.25)), (3, circle(2.0, 1.0, 0.5))]
    {
        b.entities.push(Entity::new(crate::Handle(h), k));
    }
    let part = Part { mark: "P".into(), thickness: Some(12.7), ..Part::default() };
    set_part(&mut b, &part);
    d.blocks.insert("P".into(), Arc::new(b));
    let w = written(&d, "P", 3).unwrap();
    let back = read_nc1_bytes(&w.bytes).unwrap();
    let plate = draftcraft_dstv::Plate::new(&back, None).unwrap();
    let pi = std::f64::consts::PI;
    let want = (4.0 * 2.0 + pi - pi * (0.25f64.powi(2) + 0.5f64.powi(2))) * 25.4 * 25.4;
    assert!((plate.area() - want).abs() < want * 1e-4, "{} vs {want}", plate.area());
    assert_eq!((plate.holes.len(), plate.thickness), (2, 12.7));
    assert_eq!(back.header.quantity.map(|q| q.value), Some(3.0));
}

#[test]
fn a_round_plate_and_an_arc_past_a_half_turn_are_written() {
    let pi = std::f64::consts::PI;
    // A disc, and a disc with a flat: one arc of three quarters.
    let flat = poly(&[(10.0, 0.0, (3.0 * pi / 8.0).tan()), (0.0, -10.0, 0.0)]);
    for (k, want) in [(circle(0.0, 0.0, 10.0), pi * 100.0), (flat, pi * 75.0 + 50.0)] {
        let e = Entity::new(crate::Handle(1), k);
        let shape = plate_shape(&[&e], None, 1.0, true).unwrap();
        let made = shape.nc1(&Default::default(), 5.0).unwrap();
        let back = draftcraft_dstv::read_nc1(&draftcraft_dstv::write_nc1(&made)).unwrap();
        let area = draftcraft_dstv::Plate::new(&back, None).unwrap().area();
        assert!((area - want).abs() < 0.2, "{area} vs {want}");
    }
}

#[test]
fn hostile_geometry_is_an_error_not_a_crash() {
    for k in [
        poly(&[(f64::NAN, 0.0, 0.0), (1.0, 0.0, 0.0), (1.0, 1.0, 0.0)]),
        poly(&[(0.0, 0.0, f64::INFINITY), (1.0, 0.0, f64::NAN), (1.0, 1.0, 1e300)]),
        poly(&[(1e300, 0.0, 0.0), (-1e300, 0.0, 0.0), (1.0, 1e300, 0.0)]),
        poly(&[(0.0, 0.0, 0.0), (0.0, 0.0, 0.0)]),
        circle(f64::NAN, 0.0, 1.0),
        circle(0.0, 0.0, -1.0),
    ] {
        let e = Entity::new(crate::Handle(1), k);
        for whole in [true, false] {
            if let Ok(s) = plate_shape(&[&e], None, 1.0, whole) {
                let _ = s.nc1(&Default::default(), 5.0).map(|p| draftcraft_dstv::write_nc1(&p));
            }
        }
    }
}

#[test]
fn a_copy_carries_its_tag_and_quantity_at_true_size() {
    let (d, name) = opened(PLATE);
    let mut inch = Drawing::new_imperial();
    inch.header.set_i64("INSUNITS", 1);
    inch.blocks = d.blocks.clone();
    let e = part_reference(&inch, inch.block(&name).unwrap(), Vec3::ZERO, 5);
    let EntityKind::Insert(i) = &e.kind else { panic!() };
    assert!((i.scale.x - 1.0 / 25.4).abs() < 1e-12 && i.scale.x == i.scale.z);
    assert_eq!((mark_of(&e).as_deref(), quantity_of(&e)), (Some("m1"), 5));
    assert!(part_block(&inch, &e).is_some());
    inch.model.push(Entity { handle: crate::Handle(900), ..e });
    assert!(single_part(&inch).is_some());
    inch.model.push(Entity::new(crate::Handle(901), circle(0.0, 0.0, 1.0)));
    assert!(single_part(&inch).is_none());
}

#[test]
fn the_outline_of_exploded_objects_is_the_largest_outside_cut() {
    let (d, name) = opened(PLATE);
    let mut objects: Vec<Entity> = d.block(&name).unwrap().entities.iter().map(|e| (**e).clone()).collect();
    objects.reverse();
    let i = outline_index(&objects).unwrap();
    assert_eq!(objects[i].common.layer, OUTSIDE);
    // Without the layers, the largest closed contour.
    objects.iter_mut().for_each(|e| e.common.layer = "0".into());
    assert_eq!(outline_index(&objects), Some(i));
    assert_eq!(outline_index(&[]), None);
}

/// A plate drawn with half circles whose radius the file rounds up is written so that every reader
/// gives the same shape: no arc of the file is wide enough for the rounding to matter.
#[test]
fn half_circles_survive_the_rounding_of_the_file() {
    // A disc of 47.63 with a slot of 14.29 (radii 23.815 and 7.145).
    let disc = Entity::new(crate::Handle(1), circle(50.0, 50.0, 23.815));
    let slot = poly(&[(45.0, 42.855, 0.0), (55.0, 42.855, 1.0), (55.0, 57.145, 0.0), (45.0, 57.145, 1.0)]);
    let shape = plate_shape(&[&disc, &Entity::new(crate::Handle(2), slot)], None, 1.0, true).unwrap();
    let made = shape.nc1(&Default::default(), 5.0).unwrap();
    for c in made.outlines.iter().chain(&made.cutouts) {
        for w in c.points.windows(2) {
            let r = w[0].radius.as_ref().map_or(0.0, |r| r.value.abs());
            let chord = (w[1].x.value - w[0].x.value).hypot(w[1].y.value - w[0].y.value);
            assert!(r == 0.0 || chord < 1.75 * r, "{r} {chord}");
        }
    }
    let back = draftcraft_dstv::read_nc1(&draftcraft_dstv::write_nc1(&made)).unwrap();
    let plate = draftcraft_dstv::Plate::new(&back, None).unwrap();
    let pi = std::f64::consts::PI;
    let area = pi * 23.815 * 23.815 - (pi * 7.145 * 7.145 + 10.0 * 14.29);
    assert!((plate.area() - area).abs() < 1.5, "{} {area}", plate.area());
}

fn line(a: (f64, f64), b: (f64, f64)) -> EntityKind {
    EntityKind::Line(crate::Line { a: Vec3::new(a.0, a.1, 0.0), b: Vec3::new(b.0, b.1, 0.0) })
}

fn arc(x: f64, y: f64, radius: f64, start: f64, end: f64) -> EntityKind {
    EntityKind::Arc(crate::Arc { center: Vec3::new(x, y, 0.0), radius, start: start.to_radians(), end: end.to_radians() })
}

fn loose(kinds: Vec<EntityKind>) -> Vec<Entity> {
    kinds.into_iter().enumerate().map(|(i, k)| Entity::new(crate::Handle(i as u64 + 1), k)).collect()
}

/// Lines and arcs whose ends meet are one closed contour, whichever way each runs and in whatever
/// order they were drawn.
#[test]
fn loose_lines_and_arcs_become_closed_contours() {
    // A 100 x 50 plate with one corner rounded to 10, and a hole beside a slot of loose pieces.
    let mut v = loose(vec![
        line((100.0, 0.0), (0.0, 0.0)),
        circle(20.0, 25.0, 5.0),
        line((0.0, 50.0), (0.0, 0.0)),
        arc(90.0, 40.0, 10.0, 0.0, 90.0),
        line((90.0, 50.0), (0.0, 50.0)),
        line((100.0, 0.0), (100.0, 40.0)),
        arc(50.0, 25.0, 5.0, 90.0, 270.0),
        arc(70.0, 25.0, 5.0, 270.0, 90.0),
        line((50.0, 20.0), (70.0, 20.0)),
        line((70.0, 30.0), (50.0, 30.0)),
        // A bend line meets nothing.
        line((30.0, 0.0), (30.0, 50.0)),
    ]);
    assert_eq!(close_loose(&mut v, 0.01), 2);
    assert_eq!(v.len(), 4);
    let pi = std::f64::consts::PI;
    let area = |k: &EntityKind| write::closed_area(k).unwrap();
    assert!((area(&v[0].kind) - (5000.0 - 100.0 * (1.0 - pi / 4.0))).abs() < 1e-9, "{}", area(&v[0].kind));
    assert_eq!(v[0].handle, crate::Handle(1));
    assert!((area(&v[2].kind) - (pi * 25.0 + 200.0)).abs() < 1e-9, "{}", area(&v[2].kind));
    assert_eq!(outline_problem(&v), None);
    let shape = plate_shape(&v.iter().collect::<Vec<_>>(), None, 1.0, true).unwrap();
    assert_eq!((shape.cutouts.len(), shape.holes.len(), shape.skipped), (1, 1, 1));
}

#[test]
fn only_what_closes_without_doubt_is_joined() {
    let square = |n: usize| {
        let p = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0), (0.0, 0.0)];
        p.windows(2).take(n).map(|w| line(w[0], w[1])).collect::<Vec<_>>()
    };
    // A side is missing; a diagonal meets two corners; every side is drawn twice; a gap.
    let mut diagonal = square(4);
    diagonal.push(line((0.0, 0.0), (10.0, 10.0)));
    let twice = [square(4), square(4)].concat();
    let mut gap = square(3);
    gap.push(line((0.0, 10.0), (0.0, 0.02)));
    // Two lines over each other enclose nothing, nor does a line of no length.
    let over = vec![line((0.0, 0.0), (5.0, 0.0)), line((5.0, 0.0), (0.0, 0.0)), line((9.0, 9.0), (9.0, 9.0))];
    for kinds in [square(3), diagonal, twice, gap, over] {
        let mut v = loose(kinds);
        let was = v.clone();
        assert_eq!(close_loose(&mut v, 0.01), 0);
        assert_eq!(v, was);
        assert!(outline_problem(&v).is_some_and(|p| p.contains("no closed outline")));
    }
    // A polyline that ends where it starts closes on itself; etched lines are not the outline.
    let mut open = poly(&[(0.0, 0.0, 0.0), (10.0, 0.0, 0.0), (10.0, 10.0, 0.0), (0.0, 0.0, 0.0)]);
    if let EntityKind::LwPolyline(p) = &mut open {
        p.closed = false;
    }
    let mut v = loose(vec![open]);
    assert_eq!(close_loose(&mut v, 0.01), 1);
    assert!(matches!(&v[0].kind, EntityKind::LwPolyline(p) if p.closed && p.vertices.len() == 3));
    let mut v = loose(square(4));
    v.iter_mut().for_each(|e| e.common.layer = ETCH.into());
    assert_eq!(close_loose(&mut v, 0.01), 0);
}

/// Of a plate whose outline is not closed, a hole is the largest closed contour. That is no plate.
#[test]
fn a_hole_is_never_written_as_the_plate() {
    let v = loose(vec![line((0.0, 0.0), (100.0, 0.0)), line((100.0, 0.0), (100.0, 50.0)), circle(20.0, 25.0, 5.0)]);
    assert!(outline_problem(&v).is_some_and(|p| p.starts_with("2 of its lines and arcs lie outside")));
    let e = plate_shape(&v.iter().collect::<Vec<_>>(), None, 1.0, true).unwrap_err();
    assert!(e.contains("outside its outline"), "{e}");
}

#[test]
fn hostile_loose_objects_are_left_as_they_are() {
    let bad = [f64::NAN, f64::INFINITY, 1e300, -1e300];
    let mut kinds: Vec<EntityKind> = bad.iter().flat_map(|b| [line((*b, 0.0), (0.0, *b)), arc(*b, 0.0, *b, *b, 0.0), circle(*b, 0.0, *b)]).collect();
    kinds.push(poly(&[]));
    if let Some(EntityKind::LwPolyline(p)) = kinds.last_mut() {
        p.closed = false;
    }
    // Thousands of ends at one point are a junction, and quick to tell.
    kinds.extend((0..20_000).map(|i| line((0.0, 0.0), (f64::from(i), 1.0))));
    let mut v = loose(kinds);
    let n = v.len();
    assert_eq!(close_loose(&mut v, 0.01), 0);
    assert_eq!(v.len(), n);
    for tol in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(close_loose(&mut v, tol), 0);
    }
    let _ = outline_problem(&v);
}
