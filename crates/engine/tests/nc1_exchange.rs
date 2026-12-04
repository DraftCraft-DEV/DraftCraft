//! NC1OUT and IMPORT of DSTV NC files through the real file formats (`draftcraft_io::nc1`): a plate
//! drawn in DraftCraft written as NC1 and brought back in at the drawing's units. The parts are
//! made up, not copied from any file.

use draftcraft_engine::Session;
use draftcraft_engine::cmd::file::{IoHooks, base64_encode, set_io};
use draftcraft_engine::doc::{Drawing, EntityKind};
use serde_json::json;

fn hooks() {
    fn read(bytes: &[u8], name: &str) -> Result<Drawing, String> {
        draftcraft_io::read(bytes, name).map_err(|e| e.to_string())
    }
    fn write(d: &Drawing, name: &str) -> Result<Vec<u8>, String> {
        draftcraft_io::write(d, name).map_err(|e| e.to_string())
    }
    set_io(IoHooks { read, write, plot: None });
}

/// A 200 × 100 plate with a 20 hole, drawn in a millimetre drawing.
fn drawn_plate() -> Session {
    let mut s = Session::new();
    s.doc_mut().unwrap().header.set_i64("INSUNITS", 4);
    s.execute("pline", &json!({ "vertices": [[0, 0], [200, 0], [200, 100], [0, 100]], "closed": true })).unwrap();
    s.execute("circle", &json!({ "center": [50, 50], "radius": 10 })).unwrap();
    s
}

#[test]
fn nc1out_writes_the_plate_and_its_holes() {
    let mut s = drawn_plate();
    let r = s.execute("nc1out", &json!({ "thickness": 12, "piece": "P1", "grade": "S355", "quantity": 4 })).unwrap();
    assert_eq!(r["holes"], 1, "{r}");
    let text = r["text"].as_str().unwrap();
    let part = draftcraft_dstv::read_nc1(text).unwrap();
    assert_eq!(part.header.piece, "P1");
    assert_eq!(part.header.quantity.as_ref().map(|q| q.value), Some(4.0));
    let plate = draftcraft_dstv::Plate::new(&part, None).unwrap();
    assert!((plate.thickness - 12.0).abs() < 1e-9);
    // Errors, not crashes.
    assert!(s.execute("nc1out", &json!({})).is_err());
    assert!(s.execute("nc1out", &json!({ "thickness": -1 })).is_err());
    assert!(Session::new().execute("nc1out", &json!({ "thickness": 5 })).is_err());
}

#[test]
fn an_nc1_file_imports_at_the_drawings_units() {
    hooks();
    let mut s = drawn_plate();
    let text = s.execute("nc1out", &json!({ "thickness": 12 })).unwrap()["text"].as_str().unwrap().to_string();
    // Into an inch drawing: 200 mm is 7.874 in.
    let mut inch = Session::new();
    inch.doc_mut().unwrap().header.set_i64("INSUNITS", 1);
    let r = inch.execute("import", &json!({ "data": base64_encode(text.as_bytes()), "name": "p1.nc1" })).unwrap();
    assert!(r["imported"].as_u64().unwrap() >= 1, "{r}");
    let d = inch.doc().unwrap();
    let solids: Vec<f64> = d
        .model
        .iter()
        .filter_map(|e| match &e.kind {
            EntityKind::Solid3d(so) => Some(so.volume),
            _ => None,
        })
        .collect();
    if cfg!(feature = "solids") {
        // The solid's volume in cubic inches: (200 × 100 × 12 − π 10² × 12) mm³.
        let mm3 = 200.0 * 100.0 * 12.0 - std::f64::consts::PI * 100.0 * 12.0;
        let in3 = mm3 / 25.4f64.powi(3);
        assert_eq!(solids.len(), 1);
        assert!((solids[0] - in3).abs() < in3 * 1e-6, "{solids:?} vs {in3}");
    } else {
        let e = d.extents(&draftcraft_engine::doc::Space::Model);
        assert!((e.max.x - e.min.x - 200.0 / 25.4).abs() < 1e-6, "{e:?}");
    }
}

/// An arc of more than a half turn (a 270° rounded end) is written in two halves: a reader takes
/// a radius the shorter way round, so written whole it would come back as the other 90°.
#[test]
fn nc1out_keeps_an_arc_of_more_than_a_half_turn() {
    let mut s = Session::new();
    s.doc_mut().unwrap().header.set_i64("INSUNITS", 4);
    let bulge = (270f64.to_radians() / 4.0).tan();
    s.execute("pline", &json!({ "vertices": [[0, 0], [100, 0], [100, 100], { "p": [0, 100], "bulge": bulge }], "closed": true })).unwrap();
    let r = s.execute("nc1out", &json!({ "thickness": 10 })).unwrap();
    let part = draftcraft_dstv::read_nc1(r["text"].as_str().unwrap()).unwrap();
    let plate = draftcraft_dstv::Plate::new(&part, None).unwrap();
    let (length, width) = draftcraft_dstv::plate::plate_extent(&plate.outline);
    // The arc's centre is 50 left of the edge, its radius 50√2: it reaches 120.71 left of it, and
    // a full diameter from bottom to top. Written whole, the 90° arc would reach 20.71 out.
    let r = 50.0 * 2f64.sqrt();
    let want = 100.0 + 50.0 + r;
    assert!((length - want).abs() < 0.05, "{length} vs {want}");
    assert!((width - 2.0 * r).abs() < 0.05, "{width}");
}
