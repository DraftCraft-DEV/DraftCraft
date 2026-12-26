use std::f64::consts::PI;

use draftcraft_geom::Vec2;
use solidcore_record as rec;

use super::*;
use crate::{Frame, Profile, Seg, box_solid, cylinder, extrude};

fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

fn header() -> StepHeader {
    StepHeader {
        file_name: "test.step".into(),
        time_stamp: String::new(),
        author: String::new(),
        organization: String::new(),
        program: "DraftCraft test".into(),
    }
}

fn near(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol * a.abs().max(b.abs()).max(1.0)
}

fn solid<'a>(name: &str, body: &'a Body, placement: Mat4, key: usize) -> StepSolid<'a> {
    StepSolid { name: name.into(), body, placement, colour: None, key }
}

/// The bounding box of a model's instances, each body moved where its instance puts it.
fn world_bounds(m: &StepModel) -> (Vec3, Vec3) {
    let mut lo = v(f64::MAX, f64::MAX, f64::MAX);
    let mut hi = v(f64::MIN, f64::MIN, f64::MIN);
    for i in &m.instances {
        let b = m.bodies.get(i.body).map(|b| b.body.transformed(&i.placement)).and_then(|b| b.ok()).and_then(|b| b.bounds().ok());
        if let Some((a, c)) = b {
            lo = v(lo.x.min(a.x), lo.y.min(a.y), lo.z.min(a.z));
            hi = v(hi.x.max(c.x), hi.y.max(c.y), hi.z.max(c.z));
        }
    }
    (lo, hi)
}

#[test]
fn solids_round_trip_with_their_volumes() {
    let bx = box_solid(v(0.0, 0.0, 0.0), v(10.0, 20.0, 5.0)).unwrap();
    let cyl = cylinder(v(30.0, 0.0, 0.0), v(0.0, 0.0, 1.0), 2.0, 8.0).unwrap();
    let text = write_step(&[solid("Block", &bx, Mat4::IDENTITY, 0), solid("Pin", &cyl, Mat4::IDENTITY, 1)], 1.0, &header()).unwrap();
    assert!(text.starts_with("ISO-10303-21;"), "{}", &text[..60.min(text.len())]);
    let m = read_step(&text).unwrap();
    assert_eq!(m.bodies.len(), 2, "notes: {:?}", m.notes);
    assert_eq!(m.instances.len(), 2);
    let mut vols: Vec<f64> = m.bodies.iter().map(|b| b.body.mass().unwrap().volume).collect();
    vols.sort_by(f64::total_cmp);
    assert!(near(vols[0], std::f64::consts::PI * 4.0 * 8.0, 1e-6), "{vols:?}");
    assert!(near(vols[1], 1000.0, 1e-9), "{vols:?}");
    let names: HashSet<&str> = m.bodies.iter().map(|b| b.name.as_str()).collect();
    assert!(names.contains("Block") && names.contains("Pin"), "{names:?}");
    assert_eq!(m.schema, "AP242");
    let (lo, hi) = world_bounds(&m);
    assert!(near(lo.x, 0.0, 1e-9) && near(hi.x, 32.0, 1e-9) && near(hi.y, 20.0, 1e-9) && near(hi.z, 8.0, 1e-9), "{lo:?} {hi:?}");
}

/// Other programs tell a file's parts apart by their ids: each part's id is its name, none is empty.
#[test]
fn every_part_is_identified_by_its_name() {
    let bx = box_solid(v(0.0, 0.0, 0.0), v(10.0, 20.0, 5.0)).unwrap();
    let cyl = cylinder(v(30.0, 0.0, 0.0), v(0.0, 0.0, 1.0), 2.0, 8.0).unwrap();
    let text = write_step(&[solid("Block", &bx, Mat4::IDENTITY, 0), solid("Pin", &cyl, Mat4::IDENTITY, 1)], 1.0, &header()).unwrap();
    for name in ["test", "Block", "Pin"] {
        let product = format!("PRODUCT('{name}','{name}'");
        assert!(text.contains(product.as_str()), "{product}");
    }
}

#[test]
fn a_shared_body_is_written_once_and_placed_each_time() {
    let bolt = cylinder(v(0.0, 0.0, 0.0), v(0.0, 0.0, 1.0), 1.0, 10.0).unwrap();
    let placements: Vec<Mat4> = (0..5).map(|i| Mat4::translation(v(f64::from(i) * 20.0, 0.0, 0.0))).collect();
    let solids: Vec<StepSolid<'_>> = placements.iter().map(|p| solid("Bolt", &bolt, *p, 7)).collect();
    let text = write_step(&solids, 1.0, &header()).unwrap();
    assert_eq!(text.matches("MANIFOLD_SOLID_BREP").count(), 1, "the bolt's body is written once");
    let m = read_step(&text).unwrap();
    assert_eq!(m.bodies.len(), 1, "notes: {:?}", m.notes);
    assert_eq!(m.instances.len(), 5);
    let mut xs: Vec<f64> = m.instances.iter().map(|i| i.placement.m[0][3]).collect();
    xs.sort_by(f64::total_cmp);
    for (k, x) in xs.iter().enumerate() {
        assert!(near(*x, k as f64 * 20.0, 1e-9), "{xs:?}");
    }
    assert!(m.instances.iter().all(|i| i.path.first().is_some_and(|p| p == "test")), "{:?}", m.instances.first().map(|i| &i.path));
}

#[test]
fn a_rotated_placement_comes_back_where_it_was() {
    let bx = box_solid(v(0.0, 0.0, 0.0), v(10.0, 2.0, 1.0)).unwrap();
    // Turned a quarter about Z, then moved.
    let p =
        Mat4::translation(v(100.0, 50.0, 5.0)).mul(&Mat4::rotation_about(v(0.0, 0.0, 0.0), v(0.0, 0.0, 1.0), std::f64::consts::FRAC_PI_2).unwrap());
    let text = write_step(&[solid("Bar", &bx, p, 0)], 1.0, &header()).unwrap();
    let m = read_step(&text).unwrap();
    let (lo, hi) = world_bounds(&m);
    assert!(near(lo.x, 98.0, 1e-9) && near(hi.x, 100.0, 1e-9), "{lo:?} {hi:?}");
    assert!(near(lo.y, 50.0, 1e-9) && near(hi.y, 60.0, 1e-9), "{lo:?} {hi:?}");
    assert!(near(lo.z, 5.0, 1e-9) && near(hi.z, 6.0, 1e-9), "{lo:?} {hi:?}");
}

#[test]
fn drawing_units_are_written_as_millimetres() {
    // A drawing in inches: a one-inch cube is 25.4 mm a side in the file.
    let bx = box_solid(v(0.0, 0.0, 0.0), v(1.0, 1.0, 1.0)).unwrap();
    let text = write_step(&[solid("Cube", &bx, Mat4::translation(v(2.0, 0.0, 0.0)), 0)], 25.4, &header()).unwrap();
    let m = read_step(&text).unwrap();
    let (lo, hi) = world_bounds(&m);
    assert!(near(lo.x, 50.8, 1e-9) && near(hi.x, 76.2, 1e-9), "{lo:?} {hi:?}");
    assert!(near(m.bodies[0].body.mass().unwrap().volume, 25.4f64.powi(3), 1e-9));
}

#[test]
fn a_file_in_metres_is_read_in_millimetres() {
    let bx = box_solid(v(0.0, 0.0, 0.0), v(2.0, 3.0, 4.0)).unwrap();
    let text = write_step(&[solid("Cube", &bx, Mat4::IDENTITY, 0)], 1.0, &header()).unwrap();
    assert!(text.contains("SI_UNIT(.MILLI.,.METRE.)"), "the writer's length unit changed");
    let metres = text.replace("SI_UNIT(.MILLI.,.METRE.)", "SI_UNIT($,.METRE.)");
    let m = read_step(&metres).unwrap();
    assert!(near(m.bodies[0].body.mass().unwrap().volume, 24.0 * 1e9, 1e-9), "notes: {:?}", m.notes);
}

#[test]
fn colours_round_trip() {
    let bx = box_solid(v(0.0, 0.0, 0.0), v(1.0, 1.0, 1.0)).unwrap();
    let s = StepSolid { colour: Some([1.0, 0.5, 0.0]), ..solid("Orange", &bx, Mat4::IDENTITY, 0) };
    let text = write_step(&[s], 1.0, &header()).unwrap();
    let m = read_step(&text).unwrap();
    let c = m.bodies[0].colour.unwrap();
    assert!((c[0] - 1.0).abs() < 1e-6 && (c[1] - 0.5).abs() < 1e-6 && c[2].abs() < 1e-6, "{c:?}");
}

#[test]
fn a_mirrored_or_scaled_placement_is_written_moved_into_place() {
    let bx = box_solid(v(1.0, 0.0, 0.0), v(3.0, 1.0, 1.0)).unwrap();
    let mirror = Mat4::mirror_plane(v(0.0, 0.0, 0.0), v(1.0, 0.0, 0.0)).unwrap();
    let scaled = Mat4::scale_about(v(0.0, 0.0, 0.0), 2.0);
    let text = write_step(&[solid("Mirrored", &bx, mirror, 0), solid("Scaled", &bx, scaled, 0)], 1.0, &header()).unwrap();
    let m = read_step(&text).unwrap();
    assert_eq!(m.instances.len(), 2);
    let mut vols: Vec<f64> = m.bodies.iter().map(|b| b.body.mass().unwrap().volume).collect();
    vols.sort_by(f64::total_cmp);
    assert!(near(vols[0], 2.0, 1e-9) && near(vols[1], 16.0, 1e-9), "{vols:?}");
    let (lo, hi) = world_bounds(&m);
    assert!(near(lo.x, -3.0, 1e-9) && near(hi.x, 6.0, 1e-9), "{lo:?} {hi:?}");
}

#[test]
fn nothing_to_write_is_an_error() {
    assert!(write_step(&[], 1.0, &header()).is_err());
    let bx = box_solid(v(0.0, 0.0, 0.0), v(1.0, 1.0, 1.0)).unwrap();
    for mm in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert!(write_step(&[solid("A", &bx, Mat4::IDENTITY, 0)], mm, &header()).is_err(), "{mm}");
    }
}

#[test]
fn hostile_step_is_an_error_not_a_panic() {
    let bx = box_solid(v(0.0, 0.0, 0.0), v(1.0, 1.0, 1.0)).unwrap();
    let good = write_step(&[solid("A", &bx, Mat4::IDENTITY, 0)], 1.0, &header()).unwrap();
    let mut cases: Vec<String> = vec![
        String::new(),
        "ISO-10303-21;".into(),
        "not a step file at all".into(),
        "ISO-10303-21;\nHEADER;\nENDSEC;\nDATA;\n#1=MANIFOLD_SOLID_BREP('',#1);\nENDSEC;\nEND-ISO-10303-21;\n".into(),
        "ISO-10303-21;\nHEADER;\nENDSEC;\nDATA;\n#1=CARTESIAN_POINT('',(1E999,NaN,-1E999));\n#2=AXIS2_PLACEMENT_3D('',#1,#1,#1);\nENDSEC;\nEND-ISO-10303-21;\n".into(),
    ];
    for cut in [10, 100, good.len() / 3, good.len() / 2, good.len().saturating_sub(40)] {
        cases.push(good.chars().take(cut).collect());
    }
    // Every reference made to point at itself or nowhere.
    cases.push(good.replace("#1,", "#999999,"));
    cases.push(good.replace("(#", "(#0,#"));
    for (k, t) in cases.iter().enumerate() {
        let r = std::panic::catch_unwind(|| read_step(t).map(|m| m.bodies.len()));
        assert!(r.is_ok(), "case {k} panicked");
    }
}

#[test]
fn an_assembly_that_contains_itself_is_cut_short() {
    let bolt = cylinder(v(0.0, 0.0, 0.0), v(0.0, 0.0, 1.0), 1.0, 10.0).unwrap();
    let text = write_step(&[solid("Bolt", &bolt, Mat4::IDENTITY, 0)], 1.0, &header()).unwrap();
    // Make the part an occurrence of itself: its NEXT_ASSEMBLY_USAGE_OCCURRENCE names its own
    // product definition as both assembly and component.
    let nauo = text.lines().find(|l| l.contains("NEXT_ASSEMBLY_USAGE_OCCURRENCE")).unwrap().to_string();
    let refs: Vec<&str> = nauo.split([',', ')']).filter(|s| s.trim_start().starts_with('#')).collect();
    let (parent, child) = (refs[refs.len() - 2].trim(), refs[refs.len() - 1].trim());
    let looped = text.replace(&nauo, &nauo.replacen(parent, child, 1));
    let m = read_step(&looped).unwrap();
    assert!(m.instances.len() <= MAX_INSTANCES);
    assert!(!m.instances.is_empty(), "the bolt is still placed somewhere");
}

#[test]
fn predefined_colours() {
    assert_eq!(predefined("Red"), Some([1.0, 0.0, 0.0]));
    assert_eq!(predefined(" white "), Some([1.0, 1.0, 1.0]));
    assert_eq!(predefined("chartreuse"), None);
}

#[test]
fn a_solid_with_a_small_gap_is_healed_not_refused() {
    let bx = box_solid(v(0.0, 0.0, 0.0), v(10.0, 20.0, 5.0)).unwrap();
    let (mut rec, _) = bx.0.to_record().unwrap();
    // One corner a few microns off its edges: wider than its tolerance, far below anything drawn.
    let p = &mut rec.vertices[0].point;
    p[0] += 0.004;
    let (b, _) = crate::body::from_record(&rec).unwrap();
    assert!(near(b.mass().unwrap().volume, 1000.0, 1e-4));
}

/// A slot whose side ends 0.001 beside its round end has a face 0.001 wide there. Where the file's own
/// numbers are no better than that, the kernel takes the face away as it reads the solid. It then can't
/// tell which face of the file is which any more, which is no reason to refuse the solid.
#[test]
fn a_solid_with_a_face_of_no_width_is_read() {
    let p = |x: f64, y: f64| Vec2::new(x, y);
    let line = |a: (f64, f64), b: (f64, f64)| Seg::Line { a: p(a.0, a.1), b: p(b.0, b.1) };
    let slot = vec![
        line((5.0, 5.0), (4.999, 17.0)),
        line((4.999, 17.0), (5.0, 17.0)),
        Seg::Arc { center: p(7.0, 17.0), radius: 2.0, start: PI, sweep: -PI },
        line((9.0, 17.0), (9.0, 5.0)),
        Seg::Arc { center: p(7.0, 5.0), radius: 2.0, start: 0.0, sweep: -PI },
    ];
    let c = [(0.0, 0.0), (20.0, 0.0), (20.0, 30.0), (0.0, 30.0)];
    let outer = (0..4).map(|i| line(c[i], c[(i + 1) % 4])).collect();
    let plate = extrude(&Frame::xy(0.0), &Profile { outer, holes: vec![slot] }, 3.0, 0.0).unwrap().pop().unwrap();
    assert_eq!(plate.face_count(), 11);
    let (mut rec, _) = plate.0.to_record().unwrap();
    // The plane of the slot's side is given upright, as such files have it: its far end lies beside it.
    for f in &mut rec.faces {
        if let rec::brep::Surface::Plane { u_axis, v_axis, .. } = &mut f.surface {
            for a in [u_axis, v_axis] {
                if a[1].abs() > 0.5 {
                    *a = [0.0, a[1].signum(), 0.0];
                }
            }
        }
    }
    rec.tolerance = 5e-4;
    rec.edges.iter_mut().for_each(|e| e.tolerance = 5e-4);
    rec.vertices.iter_mut().for_each(|v| v.tolerance = 5e-4);
    let want = 3.0 * (600.0 - 48.0 - 4.0 * PI);
    let (healed, as_given) = crate::body::from_record(&rec).unwrap();
    assert!(!as_given);
    assert_eq!(healed.face_count(), 10);
    assert!(near(healed.mass().unwrap().volume, want, 1e-4));
    // The same from a file.
    let as_given = Body(solidcore_ops::Body::from_record(&rec, true).unwrap().0);
    let text = write_step(&[solid("plate", &as_given, Mat4::IDENTITY, 0)], 1.0, &header()).unwrap();
    let back = read_step(&text).unwrap();
    assert_eq!(back.bodies[0].body.face_count(), 10);
    assert!(near(back.bodies[0].body.mass().unwrap().volume, want, 1e-4));
    assert!(back.notes.iter().any(|n| n.contains("repaired")), "{:?}", back.notes);
}

#[test]
fn a_file_with_no_solid_says_why() {
    let e = read_step(
        "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\nFILE_NAME('a','',(''),(''),'','','');\nFILE_SCHEMA(('AUTOMOTIVE_DESIGN'));\nENDSEC;\nDATA;\n#1=CARTESIAN_POINT('',(0.,0.,0.));\nENDSEC;\nEND-ISO-10303-21;\n",
    );
    let msg = format!("{}", e.err().unwrap());
    assert!(msg.contains("no solid is placed"), "{msg}");
}
