use draftcraft_geom::{Mat4, Vec3};

use super::*;
use crate::body::{BoolOp, boolean, box_solid, cone, cylinder, sphere, torus};

fn close(a: f64, b: f64, rel: f64) -> bool {
    (a - b).abs() <= rel * a.abs().max(b.abs()).max(1e-9)
}

/// Written as SAT and as SAB, each read back: the same volume and centroid.
fn round_trip(name: &str, body: &Body) {
    let mass = body.mass().expect("mass");
    let sat = write_sat(body).unwrap_or_else(|e| panic!("{name}: write SAT: {e}"));
    for (form, data) in [("SAT", sat.clone().into_bytes()), ("scrambled SAT", scramble(&sat).into_bytes()), ("SAB", write_sab(body).expect("SAB"))] {
        let back = read(&data).unwrap_or_else(|e| panic!("{name}: read {form}: {e}\n{sat}"));
        assert_eq!(back.len(), 1, "{name} {form}");
        let m = back[0].mass().expect("mass back");
        assert!(close(m.volume, mass.volume, 1e-5), "{name} {form}: volume {} → {}\n{sat}", mass.volume, m.volume);
        assert!((m.centroid - mass.centroid).len() <= 1e-5 * body.size().max(1.0), "{name} {form}: centroid {:?} → {:?}", mass.centroid, m.centroid);
        assert_eq!(back[0].face_count(), body.face_count(), "{name} {form}: faces\n{sat}");
    }
}

#[test]
fn primitives_round_trip_through_acis() {
    let z = Vec3::new(0.0, 0.0, 1.0);
    round_trip("box", &box_solid(Vec3::new(0.0, 0.0, 0.0), Vec3::new(100.0, 60.0, 40.0)).expect("box"));
    round_trip("cylinder", &cylinder(Vec3::new(200.0, 0.0, 0.0), z, 25.0, 50.0).expect("cylinder"));
    round_trip("cone", &cone(Vec3::new(300.0, 0.0, 0.0), z, 30.0, 0.0, 60.0).expect("cone"));
    round_trip("frustum", &cone(Vec3::new(300.0, 0.0, 0.0), z, 30.0, 10.0, 60.0).expect("frustum"));
    round_trip("sphere", &sphere(Vec3::new(400.0, 0.0, 30.0), 30.0).expect("sphere"));
    round_trip("torus", &torus(Vec3::new(500.0, 0.0, 0.0), 40.0, 10.0).expect("torus"));
}

#[test]
fn a_box_with_a_hole_round_trips_through_acis() {
    let b = box_solid(Vec3::new(0.0, 0.0, 0.0), Vec3::new(100.0, 100.0, 50.0)).expect("box");
    let c = cylinder(Vec3::new(50.0, 50.0, -10.0), Vec3::new(0.0, 0.0, 1.0), 20.0, 70.0).expect("cylinder");
    let holed = boolean(&b, &c, BoolOp::Subtract).expect("subtract").expect("a solid");
    round_trip("box with a hole", &holed);
}

#[test]
/// A cylinder cut at a slant has an elliptical edge. The reader took the ellipse's major axis from
/// `ref_direction`, which cadmpeg-asm names `major_direction`, and refused every such solid: our
/// own and AutoCAD's stayed unread on open.
fn a_slanted_cut_with_an_elliptical_edge_round_trips_through_acis() {
    let c = cylinder(Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 0.0, 1.0), 10.0, 40.0).expect("cylinder");
    let (below, _) = crate::body::slice(&c, Vec3::new(0.0, 0.0, 20.0), Vec3::new(1.0, 0.0, 1.0)).expect("slice");
    let cut = below.expect("the part below the plane");
    round_trip("cylinder cut at a slant", &cut);
}

#[test]
/// SAT is save format 400, as AutoCAD writes it in DWG 2000: AutoCAD 2027 discards a 700 solid
/// from a DWG 2000 to 2010 file (error 75003). Format 400 has no history fields after an entity's
/// attribute, and no parameters or convexity on an edge; the header counts the records.
fn sat_text_looks_like_acis_400() {
    let b = box_solid(Vec3::new(0.0, 0.0, 0.0), Vec3::new(1.0, 2.0, 3.0)).expect("box");
    let sat = write_sat(&b).expect("sat");
    let lines: Vec<&str> = sat.lines().collect();
    let records = lines.len() - 4;
    assert_eq!(lines.first().copied(), Some(format!("400 {records} 1 0 ").as_str()));
    assert!(lines.iter().any(|l| l.starts_with("body $-1 $1 $-1 $-1 #")), "{sat}");
    for edge in lines.iter().filter(|l| l.starts_with("edge ")) {
        let words: Vec<&str> = edge.split(' ').collect();
        assert_eq!(words.len(), 8, "edge $attrib $start $end $coedge $curve sense #: {edge}");
        assert!(!edge.contains("unknown"), "{edge}");
    }
    assert_eq!(lines.iter().filter(|l| l.starts_with("face ")).count(), 6);
    assert_eq!(lines.iter().filter(|l| l.starts_with("plane-surface ")).count(), 6);
    assert_eq!(lines.iter().filter(|l| l.starts_with("edge ")).count(), 12);
    assert_eq!(lines.iter().filter(|l| l.starts_with("vertex ")).count(), 8);
    assert_eq!(lines.last().copied(), Some("End-of-ACIS-data "));
    assert_eq!(scramble(&scramble(&sat)), sat);
}

#[test]
fn hostile_acis_is_an_error_not_a_panic() {
    for data in
        [&b""[..], b"700 0 1 0", b"ACIS BinaryFile", b"garbage\n#\n", b"700 0 1 0 \n4 x 4 y 4 z \n1 1e-06 1e-10 \nbody $5 -1 $-1 $9 $-1 $-1 #\n"]
    {
        let _ = read(data);
    }
    let b = box_solid(Vec3::new(0.0, 0.0, 0.0), Vec3::new(1.0, 2.0, 3.0)).expect("box");
    let sab = write_sab(&b).expect("sab");
    for cut in [1, 10, 40, sab.len() / 2, sab.len() - 1] {
        let _ = read(&sab[..cut]);
    }
    let sat = write_sat(&b).expect("sat");
    for cut in [5, 30, sat.len() / 3, sat.len() / 2] {
        let _ = read(&sat.as_bytes()[..cut]);
    }
}

/// A cone's apex is a loop of its own, as AutoCAD writes it: one coedge on an edge with no curve
/// that starts and ends at the apex vertex. Without it AutoCAD reports the cone as an invalid
/// solid of volume 0 (seen in AutoCAD 2027: SOLIDEDIT Check, MASSPROP).
#[test]
fn a_cone_apex_is_a_point_edge_loop() {
    let z = Vec3::new(0.0, 0.0, 1.0);
    let sat = write_sat(&cone(Vec3::new(300.0, 0.0, 0.0), z, 30.0, 0.0, 60.0).expect("cone")).expect("sat");
    let lines: Vec<&str> = sat.lines().collect();
    assert_eq!(lines.iter().filter(|l| l.starts_with("loop ")).count(), 3, "base face, cone side and apex\n{sat}");
    // edge $attrib $start $end $coedge $curve sense #
    let point_edges: Vec<Vec<&str>> = lines
        .iter()
        .filter(|l| l.starts_with("edge "))
        .map(|l| l.split_whitespace().collect::<Vec<_>>())
        .filter(|f| f.get(5) == Some(&"$-1"))
        .collect();
    assert_eq!(point_edges.len(), 1, "one edge with no curve\n{sat}");
    assert_eq!(point_edges[0].get(2), point_edges[0].get(3), "starts and ends at the apex\n{sat}");
    assert_eq!(lines.iter().filter(|l| l.starts_with("ellipse-curve ")).count(), 1, "{sat}");
    assert_eq!(lines.iter().filter(|l| l.starts_with("vertex ")).count(), 2, "{sat}");
    // The frustum and the sphere gain no point edge.
    for body in [cone(Vec3::new(0.0, 0.0, 0.0), z, 30.0, 10.0, 60.0).expect("frustum"), sphere(Vec3::new(0.0, 0.0, 0.0), 30.0).expect("sphere")] {
        let sat = write_sat(&body).expect("sat");
        assert!(sat.lines().filter(|l| l.starts_with("edge ")).all(|l| l.split_whitespace().nth(5) != Some("$-1")), "{sat}");
    }
}

/// The area of loops read back: outer loops counter-clockwise add, holes clockwise take away.
fn signed_area(loops: &[Vec<draftcraft_geom::PolyVertex>]) -> f64 {
    loops.iter().map(|l| draftcraft_geom::Polyline { vertices: l.clone(), closed: true }.area()).sum()
}

#[test]
fn regions_round_trip_through_acis() {
    use draftcraft_geom::{PolyVertex, Vec2};
    let p = |x: f64, y: f64, b: f64| PolyVertex::with_bulge(Vec2::new(x, y), b);
    // A 100 × 60 plate (drawn clockwise: written counter-clockwise) with a round end, a circular
    // hole of radius 10 and a square hole; and a separate disc of radius 5.
    let plate = vec![p(0.0, 0.0, 0.0), p(0.0, 60.0, 0.0), p(100.0, 60.0, -1.0), p(100.0, 0.0, 0.0)];
    let circle = vec![p(30.0, 30.0, 1.0), p(50.0, 30.0, 1.0)];
    let square = vec![p(60.0, 20.0, 0.0), p(70.0, 20.0, 0.0), p(70.0, 30.0, 0.0), p(60.0, 30.0, 0.0)];
    let disc = vec![p(200.0, 0.0, 1.0), p(210.0, 0.0, 1.0)];
    let loops = vec![(plate, true), (circle, false), (square, false), (disc, true)];
    let pi = std::f64::consts::PI;
    let want = 100.0 * 60.0 + pi * 30.0 * 30.0 / 2.0 - pi * 100.0 - 100.0 + pi * 25.0;
    let sat = write_region_sat(&loops).expect("SAT");
    assert!(sat.starts_with("400 ") && sat.contains("double out"), "{sat}");
    // One lump a face: the plate and the disc.
    assert_eq!(sat.lines().filter(|l| l.starts_with("lump ")).count(), 2, "{sat}");
    for (form, data) in
        [("SAT", sat.clone().into_bytes()), ("scrambled SAT", scramble(&sat).into_bytes()), ("SAB", write_region_sab(&loops).expect("SAB"))]
    {
        let back = read_region(&data).unwrap_or_else(|e| panic!("{form}: {e}\n{sat}"));
        assert_eq!(back.len(), 4, "{form}: {back:?}");
        let got = signed_area(&back);
        assert!(close(got, want, 1e-9), "{form}: area {got}, want {want}\n{sat}");
        // The bounds of every loop are what was written.
        let xs: Vec<f64> = back.iter().flatten().map(|v| v.p.x).collect();
        assert!(xs.iter().all(|x| (-1e-9..=210.0 + 1e-9).contains(x)), "{form}: {xs:?}");
    }
    // A region isn't a solid, and a solid isn't a region.
    assert!(read(sat.as_bytes()).is_err());
    let cube = write_sat(&box_solid(Vec3::new(0.0, 0.0, 0.0), Vec3::new(1.0, 1.0, 1.0)).expect("box")).expect("SAT");
    assert!(read_region(cube.as_bytes()).is_err());
}

#[test]
fn hostile_regions_never_crash() {
    use draftcraft_geom::{PolyVertex, Vec2};
    let p = |x: f64, y: f64, b: f64| PolyVertex::with_bulge(Vec2::new(x, y), b);
    // Nothing to write: no loops, degenerate loops, not-a-number corners.
    assert!(write_region_sat(&[]).is_err());
    assert!(write_region_sat(&[(vec![p(0.0, 0.0, 0.0)], true)]).is_err());
    assert!(write_region_sat(&[(vec![p(0.0, 0.0, 0.0), p(1.0, 0.0, 0.0)], true)]).is_err());
    assert!(write_region_sat(&[(vec![p(f64::NAN, 0.0, 0.0), p(1.0, f64::INFINITY, 0.0), p(0.0, 1.0, f64::NAN)], true)]).is_err());
    // A hole alone has no face to go in.
    assert!(write_region_sat(&[(vec![p(0.0, 0.0, 0.0), p(1.0, 0.0, 0.0), p(1.0, 1.0, 0.0)], false)]).is_err());
    // Garbled data: an error, never a panic.
    let sat = write_region_sat(&[(vec![p(0.0, 0.0, 0.0), p(10.0, 0.0, 0.5), p(10.0, 10.0, 0.0), p(0.0, 10.0, 0.0)], true)]).expect("SAT");
    for cut in (0..sat.len()).step_by(37) {
        let _ = read_region(sat.get(..cut).unwrap_or("").as_bytes());
        let garbled: String = sat.chars().enumerate().map(|(i, c)| if i >= cut && c.is_ascii_digit() { '9' } else { c }).collect();
        let _ = read_region(garbled.as_bytes());
    }
    assert!(read_region(&[]).is_err());
}

/// A solid of two pieces apart (AutoCAD's UNION of solids that don't meet) is one 3DSOLID with
/// two lumps, and reads back as one body of two pieces with the same volume (handoff A3).
#[test]
fn a_solid_of_separate_pieces_reads_as_one_body() {
    let a = box_solid(Vec3::new(0.0, 0.0, 0.0), Vec3::new(50.0, 50.0, 50.0)).unwrap();
    let b = box_solid(Vec3::new(200.0, 0.0, 0.0), Vec3::new(250.0, 50.0, 50.0)).unwrap();
    let both = crate::boolean(&a, &b, crate::BoolOp::Union).unwrap().unwrap();
    assert_eq!(both.solid_count().unwrap(), 2);
    for (form, bytes) in [("SAT", write_sat(&both).unwrap().into_bytes()), ("SAB", write_sab(&both).unwrap())] {
        let back = read(&bytes).unwrap();
        let [one] = back.as_slice() else { panic!("{form}: {} bodies", back.len()) };
        assert_eq!(one.solid_count().unwrap(), 2, "{form}");
        assert!((one.mass().unwrap().volume - 250_000.0).abs() < 1e-6, "{form}");
    }
}

#[test]
/// A standalone `.sat` or `.sab` file holds several bodies: each written after the others, its
/// references past theirs, and read back as separate bodies of the same size.
fn several_bodies_round_trip_as_one_acis_file() {
    let a = box_solid(Vec3::new(0.0, 0.0, 0.0), Vec3::new(100.0, 60.0, 40.0)).expect("box");
    let b = cylinder(Vec3::new(200.0, 0.0, 0.0), Vec3::new(0.0, 0.0, 1.0), 25.0, 50.0).expect("cylinder");
    let c = sphere(Vec3::new(400.0, 0.0, 30.0), 30.0).expect("sphere");
    let bodies = [&a, &b, &c];
    let sat = write_sat_bodies(&bodies).expect("SAT");
    assert!(sat.starts_with("400 "), "{}", sat.lines().next().unwrap_or_default());
    let sab = write_sab_bodies(&bodies).expect("SAB");
    for (form, data) in [("SAT", sat.clone().into_bytes()), ("SAB", sab)] {
        let (back, mm) = read_with_units(&data).unwrap_or_else(|e| panic!("read {form}: {e}"));
        assert!((mm - 1.0).abs() < 1e-12, "{form}: {mm} mm a unit");
        assert_eq!(back.len(), 3, "{form}");
        let mut volumes: Vec<f64> = back.iter().map(|b| b.mass().expect("mass").volume).collect();
        let mut want: Vec<f64> = bodies.iter().map(|b| b.mass().expect("mass").volume).collect();
        volumes.sort_by(f64::total_cmp);
        want.sort_by(f64::total_cmp);
        for (v, w) in volumes.iter().zip(&want) {
            assert!(close(*v, *w, 1e-5), "{form}: volume {w} → {v}");
        }
    }
    assert!(write_sat_bodies(&[]).is_err());
}

#[test]
/// A file in inches says so in its header (25.4 mm a unit): the bodies come back in the file's
/// own units and the scale says what they are.
fn an_acis_file_gives_its_unit() {
    let a = box_solid(Vec3::new(0.0, 0.0, 0.0), Vec3::new(4.0, 2.0, 1.0)).expect("box");
    let sat = write_sat_bodies(&[&a]).expect("SAT");
    let mut lines: Vec<String> = sat.lines().map(str::to_string).collect();
    let third = lines.get(2).cloned().unwrap_or_default();
    let rest: Vec<&str> = third.split_whitespace().skip(1).collect();
    lines[2] = format!("25.4 {} ", rest.join(" "));
    let inch = lines.join("\n") + "\n";
    let (back, mm) = read_with_units(inch.as_bytes()).expect("read");
    assert!((mm - 25.4).abs() < 1e-9, "{mm}");
    let v = back[0].mass().expect("mass").volume;
    assert!(close(v, 8.0, 1e-5), "{v}");
    // SAB says the same in its header's first double.
    let sab = write_sab_bodies(&[&a]).expect("SAB");
    let (_, mm) = read_with_units(&sab).expect("read SAB");
    assert!((mm - 1.0).abs() < 1e-12, "{mm}");
}

#[test]
/// A solid moved in a drawing in inches: AutoCAD keeps the move in a `transform` record, in inches
/// like the points, under a header that says 25.4 mm a unit. It reads back where the move put it.
fn a_moved_solid_in_inches_stays_where_it_was_put() {
    let a = box_solid(Vec3::new(0.0, 0.0, 0.0), Vec3::new(4.0, 2.0, 1.0)).expect("box");
    let m = Mat4::translation(Vec3::new(1000.0, -50.0, 7.0));
    let want = a.transformed(&m).and_then(|b| b.mass()).expect("moved").centroid;
    let sat = retransform_sat(&write_sat(&a).expect("SAT"), &m).expect("SAT moved");
    let sab = retransform_sab(&write_sab(&a).expect("SAB"), &m).expect("SAB moved");
    // The scale is the first number of a text's third line, and a binary stream's first double.
    let mut lines: Vec<String> = sat.lines().map(str::to_string).collect();
    let rest: Vec<String> = lines[2].split_whitespace().skip(1).map(str::to_string).collect();
    lines[2] = format!("25.4 {} ", rest.join(" "));
    let double = |v: f64| [&[0x06u8][..], &v.to_le_bytes()[..]].concat();
    let one = double(1.0);
    let at = sab.windows(one.len()).position(|w| w == one).expect("the header's scale");
    let mut inch_sab = sab.clone();
    inch_sab[at..at + one.len()].copy_from_slice(&double(25.4));
    let forms = [
        ("SAT", sat.into_bytes(), 1.0),
        ("SAB", sab, 1.0),
        ("SAT in inches", (lines.join("\n") + "\n").into_bytes(), 25.4),
        ("SAB in inches", inch_sab, 25.4),
    ];
    for (form, data, unit) in forms {
        let (back, mm) = read_with_units(&data).unwrap_or_else(|e| panic!("read {form}: {e}"));
        assert!((mm - unit).abs() < 1e-9, "{form}: {mm} mm a unit");
        let got = back[0].mass().expect("mass").centroid;
        assert!((got - want).len() < 1e-6, "{form}: at {got:?}, not {want:?}");
    }
}

#[test]
/// A small round solid a long way out, turned in plan (as in a drawing in site coordinates).
/// The corner points of its two end circles are rounded apart out there, and the kernel refused it
/// at some turns: it is read in its own coordinates then, and put in place after.
fn a_small_round_solid_far_from_the_origin_reads_back() {
    let solid = cone(Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 0.0, 1.0), 2.0, 1.5, 0.5).expect("frustum");
    let want = solid.mass().expect("mass").volume;
    let sab = write_sab(&solid).expect("SAB");
    // Laid on its side, then turned 7.5 degrees more each time.
    let side = Mat4::rotation_about(Vec3::ZERO, Vec3::new(0.0, 1.0, 0.0), std::f64::consts::FRAC_PI_2).expect("on its side");
    for step in 0..48 {
        let turn = Mat4::rotation_about(Vec3::ZERO, Vec3::new(0.0, 0.0, 1.0), f64::from(step) * 7.5f64.to_radians()).expect("turned");
        let place = Vec3::new(50000.0 + 3.17 * f64::from(step), 30000.0 - 2.39 * f64::from(step), 1000.0);
        let m = Mat4::translation(place).mul(&turn).mul(&side);
        let data = retransform_sab(&sab, &m).expect("SAB moved");
        let back = read(&data).unwrap_or_else(|e| panic!("turned {step} x 7.5 degrees: {}", e.0));
        let [b] = back.as_slice() else { panic!("turned {step} x 7.5 degrees: {} bodies", back.len()) };
        let mass = b.mass().expect("mass");
        assert!(close(mass.volume, want, 1e-6), "turned {step} x 7.5 degrees: volume {want} → {}", mass.volume);
        let middle = solid.transformed(&m).and_then(|b| b.mass()).expect("moved").centroid;
        assert!((mass.centroid - middle).len() < 1e-6, "turned {step} x 7.5 degrees: at {:?}, not {middle:?}", mass.centroid);
        // And its saved form opens again.
        let again = b.encode().and_then(|bytes| Body::decode(&bytes)).and_then(|b| b.mass()).expect("saved and opened").volume;
        assert!(close(again, want, 1e-6), "turned {step} x 7.5 degrees: saved as {again}");
    }
}

#[test]
fn a_sphere_cut_by_planes_reads_back_wherever_its_seam_falls() {
    // A ball cut by two or three box sides, the cuts on every side of its seam (the +x meridian)
    // and over its poles: each sphere face has several holes, or a seam the writer leaves out
    // between two of them.
    let s = sphere(Vec3::new(400.0, 200.0, 0.0), 40.0).expect("sphere");
    let at = |x: f64, y: f64, z: f64| Vec3::new(400.0 + x, 200.0 + y, z);
    let cases = [
        ("x- y-", at(-30.0, -30.0, -50.0), at(50.0, 50.0, 50.0)),
        ("x- y-, touching", at(-30.0, -30.0, -40.0), at(40.0, 40.0, 40.0)),
        ("x+ y-", at(-50.0, -30.0, -50.0), at(30.0, 50.0, 50.0)),
        ("x- z+", at(-30.0, -50.0, -50.0), at(50.0, 50.0, 30.0)),
        ("x+ z+", at(-50.0, -50.0, -50.0), at(30.0, 50.0, 30.0)),
        ("y- y+ x-", at(-30.0, -30.0, -50.0), at(50.0, 30.0, 50.0)),
    ];
    for (name, a, b) in cases {
        let bx = box_solid(a, b).expect("box");
        let body = boolean(&s, &bx, BoolOp::Intersect).expect("intersect").expect("solid");
        let want = body.mass().expect("mass").volume;
        for (form, data) in [("SAT", write_sat(&body).expect("sat").into_bytes()), ("SAB", write_sab(&body).expect("sab"))] {
            let back = read(&data).unwrap_or_else(|e| panic!("{name} {form}: {}", e.0));
            let [b] = back.as_slice() else { panic!("{name} {form}: {} bodies", back.len()) };
            let got = b.mass().unwrap_or_else(|e| panic!("{name} {form}: {}", e.0)).volume;
            assert!((got - want).abs() <= 1e-6 * want, "{name} {form}: {got} vs {want}");
        }
    }
}

#[test]
fn a_sweep_round_sharp_corners_reads_back() {
    use crate::{Carry, Curve3, Frame, Profile, Seg, sweep};
    use draftcraft_geom::Vec2;
    let disc = Profile { outer: vec![Seg::Arc { center: Vec2::ZERO, radius: 8.0, start: 0.0, sweep: std::f64::consts::TAU }], holes: Vec::new() };
    let up = Frame { origin: Vec3::new(300.0, 330.0, 0.0), x: Vec3::new(1.0, 0.0, 0.0), y: Vec3::new(0.0, 1.0, 0.0) };
    let a = Vec3::new(300.0, 330.0, 0.0);
    let b = Vec3::new(300.0, 330.0, 60.0);
    let paths = [
        ("3D polyline", vec![Curve3::Line { a, b }, Curve3::Line { a: b, b: Vec3::new(360.0, 380.0, 90.0) }]),
        (
            "line and arc",
            vec![
                Curve3::Line { a, b },
                Curve3::Arc {
                    center: Vec3::new(330.0, 360.0, 60.0),
                    axis: Vec3::Z,
                    reference: Vec3::new(-1.0, -1.0, 0.0),
                    radius: 30.0 * 2f64.sqrt(),
                    start: 0.0,
                    end: std::f64::consts::FRAC_PI_2,
                },
            ],
        ),
    ];
    let q = [Vec2::new(-6.0, -6.0), Vec2::new(6.0, -6.0), Vec2::new(6.0, 6.0), Vec2::new(-6.0, 6.0)];
    let square = Profile { outer: (0..4).map(|i| Seg::Line { a: q[i], b: q[(i + 1) % 4] }).collect(), holes: Vec::new() };
    for ((name, path), profile) in paths.iter().flat_map(|p| [(p, &disc), (p, &square)]) {
        let body = sweep(&up, profile, path, Carry::Follow).unwrap_or_else(|e| panic!("{name}: {}", e.0));
        let want = body.mass().expect("mass").volume;
        for (form, data) in [("SAT", write_sat(&body).expect("sat").into_bytes()), ("SAB", write_sab(&body).expect("sab"))] {
            let back = read(&data).unwrap_or_else(|e| panic!("{name} {form}: {}", e.0));
            let [b] = back.as_slice() else { panic!("{name} {form}: {} bodies", back.len()) };
            let got = b.mass().unwrap_or_else(|e| panic!("{name} {form}: {}", e.0)).volume;
            assert!((got - want).abs() <= 1e-6 * want, "{name} {form}: {got} vs {want}");
        }
    }
}

#[test]
/// The solids AutoCAD 2027 refused (75004/75005) while their round edges were B-spline
/// `intcurve`s: they are written with exact circles and lines now (`exact.rs`) and must still read
/// back. A tapered extrusion's circles came out of the fit 1e-15 off round and read back as
/// nothing until they were written round.
fn solids_with_round_spline_edges_read_back() {
    use crate::{Frame, Profile, Seg, extrude};
    use draftcraft_geom::Vec2;
    let up = Frame { origin: Vec3::new(0.0, 350.0, 0.0), x: Vec3::new(1.0, 0.0, 0.0), y: Vec3::new(0.0, 1.0, 0.0) };
    let disc = Profile { outer: vec![Seg::Arc { center: Vec2::ZERO, radius: 20.0, start: 0.0, sweep: std::f64::consts::TAU }], holes: Vec::new() };
    let bulged = Profile {
        outer: vec![
            Seg::Line { a: Vec2::new(0.0, 0.0), b: Vec2::new(40.0, 0.0) },
            Seg::Arc { center: Vec2::new(40.0, 15.0), radius: 15.0, start: -std::f64::consts::FRAC_PI_2, sweep: std::f64::consts::PI },
            Seg::Line { a: Vec2::new(40.0, 30.0), b: Vec2::new(0.0, 30.0) },
            Seg::Line { a: Vec2::new(0.0, 30.0), b: Vec2::new(0.0, 0.0) },
        ],
        holes: Vec::new(),
    };
    for (name, profile, taper) in [("tapered disc", &disc, 5f64.to_radians()), ("tapered bulge", &bulged, 10f64.to_radians())] {
        let bodies = extrude(&up, profile, 60.0, taper).unwrap_or_else(|e| panic!("{name}: {}", e.0));
        for b in &bodies {
            let sat = write_sat(b).expect("sat");
            assert!(!sat.contains("intcurve"), "{name}: a spline edge is left\n{sat}");
            round_trip(name, b);
        }
    }
}
