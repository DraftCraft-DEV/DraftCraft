//! ACISOUT and ACISIN (and EXPORT and IMPORT of `.sat` and `.sab`) through the real file formats
//! (`draftcraft_io::acis_file`): solids written as an ACIS file come back with their volumes, at
//! the drawing's units; ACISOUT writes the solids asked for, else the selected ones, else all.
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

fn volumes(s: &Session) -> Vec<f64> {
    let mut v: Vec<f64> =
        s.doc().unwrap().model.iter().filter_map(|e| if let EntityKind::Solid3d(so) = &e.kind { Some(so.volume) } else { None }).collect();
    v.sort_by(f64::total_cmp);
    v
}

/// A millimetre drawing with a 10 × 20 × 5 box and a 2 × 2 × 2 cube.
fn two_solids() -> (Session, String, String) {
    hooks();
    let mut s = Session::new();
    s.doc_mut().unwrap().header.set_i64("INSUNITS", 4);
    let a = s.execute("box", &json!({ "corner1": [0, 0, 0], "corner2": [10, 20, 5] })).unwrap()["handle"].as_str().unwrap().to_string();
    let b = s.execute("box", &json!({ "corner1": [30, 0, 0], "corner2": [32, 2, 2] })).unwrap()["handle"].as_str().unwrap().to_string();
    (s, a, b)
}

#[test]
fn acisout_then_acisin_keeps_the_solids_in_sab_and_sat() {
    for format in ["sab", "sat"] {
        let (mut s, _, _) = two_solids();
        let r = s.execute("acisout", &json!({ "format": format })).unwrap();
        assert_eq!(r["format"], format);
        assert_eq!(r["solids"], 2, "{r}");
        let data = r["data"].as_str().unwrap().to_string();
        let mut t = Session::new();
        t.doc_mut().unwrap().header.set_i64("INSUNITS", 4);
        let r = t.execute("acisin", &json!({ "data": data })).unwrap();
        assert_eq!(r["imported"], 2, "{format}: {r}");
        let v = volumes(&t);
        assert!((v[0] - 8.0).abs() < 1e-6 && (v[1] - 1000.0).abs() < 1e-6, "{format}: {v:?}");
    }
}

#[test]
fn acisout_writes_the_solids_asked_for_else_the_selection() {
    let (mut s, a, b) = two_solids();
    let r = s.execute("acisout", &json!({ "handles": [b] })).unwrap();
    assert_eq!(r["solids"], 1);
    s.execute("select", &json!({ "handles": [a] })).unwrap();
    assert_eq!(s.selection().len(), 1);
    let r = s.execute("acisout", &json!({})).unwrap();
    assert_eq!(r["solids"], 1, "the selected solid only");
    s.execute("select", &json!({ "clear": true })).unwrap();
    let r = s.execute("acisout", &json!({})).unwrap();
    assert_eq!(r["solids"], 2, "nothing selected: every solid");
    // Something that is not a solid is refused, and so is a format that isn't ACIS.
    s.execute("line", &json!({ "points": [[0, 0], [5, 5]] })).unwrap();
    let l = s.doc().unwrap().model.last().unwrap().handle.hex();
    assert!(s.execute("acisout", &json!({ "handles": [l] })).is_err());
    assert!(s.execute("acisout", &json!({ "format": "step" })).is_err());
}

#[test]
fn an_acis_file_comes_into_an_inch_drawing_at_its_size() {
    let (mut s, _, _) = two_solids();
    let data = s.execute("export", &json!({ "format": "sab" })).unwrap()["data"].as_str().unwrap().to_string();
    let mut t = Session::new();
    t.doc_mut().unwrap().header.set_i64("INSUNITS", 1);
    let r = t.execute("import", &json!({ "data": data, "name": "parts.sab" })).unwrap();
    assert_eq!(r["imported"], 2, "{r}");
    let v = volumes(&t);
    let inch3 = 25.4f64.powi(3);
    assert!((v[1] - 1000.0 / inch3).abs() < 1e-9, "{v:?}");
}

#[test]
fn acisin_refuses_a_file_that_is_not_acis() {
    hooks();
    let mut s = Session::new();
    assert!(s.execute("acisin", &json!({ "path": "drawing.dxf" })).is_err());
    assert!(s.execute("acisin", &json!({ "data": "bm90IGFjaXM=" })).is_err(), "text that is not ACIS");
}
