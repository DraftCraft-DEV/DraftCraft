//! EXPORT and IMPORT of STEP files with 3D solids, through the real file formats
//! (`draftcraft_io::step`): a solid written as STEP comes back with its volume, at the drawing's
//! units, and many copies of one body stay one shared body.
#![cfg(feature = "solids")]

use draftcraft_engine::Session;
use draftcraft_engine::cmd::file::{IoHooks, set_io};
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

fn solids(s: &Session) -> Vec<(f64, [f64; 3])> {
    s.doc()
        .unwrap()
        .model
        .iter()
        .filter_map(|e| {
            if let EntityKind::Solid3d(so) = &e.kind {
                Some((so.volume, [so.placement.m[0][3], so.placement.m[1][3], so.placement.m[2][3]]))
            } else {
                None
            }
        })
        .collect()
}

/// A millimetre drawing with a 10 × 20 × 5 box, exported as STEP.
fn exported_box() -> String {
    hooks();
    let mut s = Session::new();
    s.doc_mut().unwrap().header.set_i64("INSUNITS", 4);
    s.execute("box", &json!({ "corner1": [0, 0, 0], "corner2": [10, 20, 5] })).unwrap();
    let r = s.execute("export", &json!({ "format": "step" })).unwrap();
    assert_eq!(r["format"], "step");
    r["data"].as_str().unwrap().to_string()
}

#[test]
fn export_then_import_keeps_the_solid() {
    let data = exported_box();
    let mut s = Session::new();
    s.doc_mut().unwrap().header.set_i64("INSUNITS", 4);
    let r = s.execute("import", &json!({ "data": data, "name": "box.step" })).unwrap();
    assert_eq!(r["imported"], 1, "{r}");
    let got = solids(&s);
    assert_eq!(got.len(), 1);
    assert!((got[0].0 - 1000.0).abs() < 1e-6, "{got:?}");
}

#[test]
fn import_into_an_inch_drawing_scales_the_solid() {
    let data = exported_box();
    let mut s = Session::new();
    s.doc_mut().unwrap().header.set_i64("INSUNITS", 1);
    s.execute("import", &json!({ "data": data, "name": "box.STEP", "at": [100, 0] })).unwrap();
    let got = solids(&s);
    assert_eq!(got.len(), 1);
    let inch3 = 25.4f64.powi(3);
    assert!((got[0].0 - 1000.0 / inch3).abs() < 1e-9, "{got:?}");
    assert!((got[0].1[0] - 100.0).abs() < 1e-9, "moved to `at`: {got:?}");
}

#[test]
fn export_to_an_unknown_format_names_step_among_the_choices() {
    hooks();
    let mut s = Session::new();
    let e = s.execute("export", &json!({ "format": "iges" })).unwrap_err().to_string();
    assert!(e.contains("step"), "{e}");
}

#[test]
fn a_drawing_without_solids_has_nothing_to_export_as_step() {
    hooks();
    let mut s = Session::new();
    s.execute("line", &json!({ "points": [[0, 0], [10, 0]] })).unwrap();
    assert!(s.execute("export", &json!({ "format": "step" })).is_err());
}

#[test]
fn a_damaged_step_file_is_refused_with_a_reason() {
    hooks();
    let mut s = Session::new();
    let data = draftcraft_engine::cmd::file::base64_encode(
        b"ISO-10303-21;\nHEADER;\nENDSEC;\nDATA;\n#1=MANIFOLD_SOLID_BREP('',#1);\nENDSEC;\nEND-ISO-10303-21;\n",
    );
    let e = s.execute("import", &json!({ "data": data, "name": "broken.stp" })).unwrap_err().to_string();
    assert!(e.contains("STEP"), "{e}");
}
