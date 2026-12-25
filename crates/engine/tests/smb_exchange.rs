//! SMBOUT and SMBIN (and EXPORT, IMPORT and SAVEAS of `.smb`) through the real file formats
//! (`draftcraft_io::smb_file`): one solid a file, exact, in millimetres whatever the drawing's
//! unit; several solids go to numbered files that never replace a file unasked.
#![cfg(feature = "solids")]

use draftcraft_engine::Session;
use draftcraft_engine::cmd::file::{IoHooks, set_io};
use draftcraft_engine::doc::{Drawing, EntityKind, Solid3d};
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

/// An empty drawing in `insunits` (1 inches, 4 millimetres).
fn drawing(insunits: i64) -> Session {
    hooks();
    let mut s = Session::new();
    s.doc_mut().unwrap().header.set_i64("INSUNITS", insunits);
    s
}

fn solids(s: &Session) -> Vec<Solid3d> {
    s.doc().unwrap().model.iter().filter_map(|e| if let EntityKind::Solid3d(so) = &e.kind { Some(so.clone()) } else { None }).collect()
}

/// A drawing with a 10 × 20 × 5 box and a 2 × 2 × 2 cube, and their handles.
fn two_solids(insunits: i64) -> (Session, String, String) {
    let mut s = drawing(insunits);
    let a = s.execute("box", &json!({ "corner1": [0, 0, 0], "corner2": [10, 20, 5] })).unwrap()["handle"].as_str().unwrap().to_string();
    let b = s.execute("box", &json!({ "corner1": [30, 0, 0], "corner2": [32, 2, 2] })).unwrap()["handle"].as_str().unwrap().to_string();
    (s, a, b)
}

/// A fresh folder for one test, removed when it ends.
struct Folder(std::path::PathBuf);

impl Folder {
    fn new(name: &str) -> Folder {
        let dir = std::env::temp_dir().join(format!("draftcraft-smb-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Folder(dir)
    }

    fn file(&self, name: &str) -> String {
        self.0.join(name).to_string_lossy().to_string()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn smbout_then_smbin_keeps_the_solid_exactly() {
    let (mut s, a, _) = two_solids(4);
    // A hole, so the body is more than a box.
    let hole = s.execute("cylinder", &json!({ "center": [5, 10, 0], "radius": 2, "height": 5 })).unwrap()["handle"].clone();
    s.execute("subtract", &json!({ "from": [a], "remove": [hole] })).unwrap();
    let part = s.doc().unwrap().model.iter().find(|e| matches!(&e.kind, EntityKind::Solid3d(so) if so.volume > 100.0)).unwrap().handle.hex();
    let r = s.execute("smbout", &json!({ "handles": [part] })).unwrap();
    assert_eq!((&r["solids"], &r["format"]), (&json!(1), &json!("smb")), "{r}");
    let data = r["data"].as_str().unwrap().to_string();

    let mut t = drawing(4);
    let r = t.execute("smbin", &json!({ "data": data })).unwrap();
    assert_eq!(r["imported"], 1, "{r}");
    let got = solids(&t);
    let want = 10.0 * 20.0 * 5.0 - std::f64::consts::PI * 4.0 * 5.0;
    assert!((got[0].volume - want).abs() < 1e-6, "{} for {want}", got[0].volume);
    // Written again it is the same file, byte for byte.
    assert_eq!(t.execute("smbout", &json!({})).unwrap()["data"].as_str().unwrap(), data);
}

#[test]
fn a_body_file_keeps_its_size_between_inches_and_millimetres() {
    let inch3 = 25.4f64.powi(3);
    for (from, to, share) in [(1, 4, inch3), (4, 1, 1.0 / inch3), (1, 1, 1.0), (4, 4, 1.0)] {
        let (mut s, a, _) = two_solids(from);
        let data = s.execute("smbout", &json!({ "handles": [a] })).unwrap()["data"].clone();
        for (cmd, p) in [("smbin", json!({ "data": data })), ("import", json!({ "data": data, "name": "PART.SMB" }))] {
            let mut t = drawing(to);
            t.execute(cmd, &p).unwrap();
            let (got, want) = (solids(&t)[0].volume, 1000.0 * share);
            assert!((got / want - 1.0).abs() < 1e-9, "{cmd}, unit {from} into {to}: {got} for {want}");
        }
    }
}

#[test]
fn several_solids_go_to_numbered_files_that_replace_nothing() {
    let (mut s, a, b) = two_solids(4);
    let dir = Folder::new("numbered");
    let path = dir.file("part.smb");
    let r = s.execute("smbout", &json!({ "path": path })).unwrap();
    assert_eq!(r["solids"], 2, "{r}");
    let (one, two) = (dir.file("part-1.smb"), dir.file("part-2.smb"));
    assert_eq!(r["files"][0]["path"], json!(one), "{r}");
    assert_eq!((&r["files"][0]["handle"], &r["files"][1]["handle"]), (&json!(a), &json!(b)));
    assert!(!std::path::Path::new(&path).exists(), "only the numbered files");
    for (file, want) in [(&one, 1000.0), (&two, 8.0)] {
        let mut t = drawing(4);
        t.execute("smbin", &json!({ "path": file })).unwrap();
        assert!((solids(&t)[0].volume - want).abs() < 1e-9, "{file}");
    }
    // A second time: part-1.smb is there. Nothing is written, also not the missing part-2.smb.
    std::fs::write(&one, "keep me").unwrap();
    std::fs::remove_file(&two).unwrap();
    let e = s.execute("smbout", &json!({ "path": path })).unwrap_err().to_string();
    assert!(e.contains("part-1.smb") && e.contains("already exists"), "{e}");
    assert_eq!(std::fs::read_to_string(&one).unwrap(), "keep me");
    assert!(!std::path::Path::new(&two).exists());
    s.execute("smbout", &json!({ "path": path, "overwrite": true })).unwrap();
    assert!(std::fs::metadata(&one).unwrap().len() > 100 && std::path::Path::new(&two).exists());
}

#[test]
fn smbout_writes_the_solids_asked_for_else_the_selection() {
    let (mut s, a, b) = two_solids(4);
    let r = s.execute("smbout", &json!({ "handles": [b] })).unwrap();
    assert_eq!((&r["solids"], &r["files"][0]["handle"]), (&json!(1), &json!(b)));
    s.execute("select", &json!({ "handles": [a] })).unwrap();
    let r = s.execute("smbout", &json!({})).unwrap();
    assert_eq!((&r["solids"], &r["files"][0]["handle"]), (&json!(1), &json!(a)), "the selected solid only");
    s.execute("select", &json!({ "clear": true })).unwrap();
    let r = s.execute("smbout", &json!({})).unwrap();
    assert_eq!((&r["solids"], r.get("data")), (&json!(2), None), "every solid, the data in `files`: {r}");
    assert!(r["files"][1]["data"].is_string());
    s.execute("line", &json!({ "points": [[0, 0], [5, 5]] })).unwrap();
    let l = s.doc().unwrap().model.last().unwrap().handle.hex();
    assert!(s.execute("smbout", &json!({ "handles": [l] })).is_err(), "a line is no solid");
    assert!(s.execute("smbout", &json!({ "path": "part.step" })).is_err());
    assert!(drawing(4).execute("smbout", &json!({})).is_err(), "no solids");
}

#[test]
fn export_and_save_as_write_one_solid_and_refuse_several() {
    let (mut s, _, b) = two_solids(4);
    let dir = Folder::new("saveas");
    let path = dir.file("part.smb");
    for cmd in ["export", "saveas"] {
        let e = s.execute(cmd, &json!({ "path": path })).unwrap_err().to_string();
        assert!(e.contains("SMBOUT"), "{cmd}: {e}");
        assert!(!std::path::Path::new(&path).exists(), "{cmd}");
    }
    s.execute("erase", &json!({ "handles": [b] })).unwrap();
    for cmd in ["export", "saveas"] {
        let _ = std::fs::remove_file(&path);
        s.execute(cmd, &json!({ "path": path })).unwrap();
        let mut t = drawing(4);
        t.execute("open", &json!({ "path": path })).unwrap();
        assert!((solids(&t)[0].volume - 1000.0).abs() < 1e-9, "{cmd}");
    }
}

#[test]
fn smbin_refuses_what_is_not_a_body() {
    let mut s = drawing(4);
    assert!(s.execute("smbin", &json!({ "path": "part.step" })).is_err());
    assert!(s.execute("smbin", &json!({ "data": "bm90IGEgYm9keQ==" })).is_err(), "text that is not a body");
    assert!(s.execute("smbin", &json!({})).is_err());
    assert!(solids(&s).is_empty());
}

/// Solids inside blocks (a steel part is a block) are solids to write: one file for each.
#[test]
fn solids_inside_blocks_are_written_too() {
    let (mut s, a, b) = two_solids(4);
    s.execute("block", &json!({ "name": "PAIR", "base": [0, 0], "handles": [a, b], "keep": "convert" })).unwrap();
    let hs = |s: &Session| -> Vec<String> { s.doc().unwrap().model.iter().map(|e| e.handle.hex()).collect() };
    let pair = hs(&s);
    assert_eq!(pair.len(), 1);
    let volumes = |r: &serde_json::Value| -> Vec<f64> {
        let files = r["files"].as_array().unwrap();
        let mut v: Vec<f64> = files
            .iter()
            .map(|f| {
                let mut t = drawing(4);
                t.execute("smbin", &json!({ "data": f["data"] })).unwrap();
                solids(&t)[0].volume
            })
            .collect();
        v.sort_by(f64::total_cmp);
        v
    };
    let near = |got: Vec<f64>, want: &[f64]| {
        assert!(got.len() == want.len() && got.iter().zip(want).all(|(g, w)| (g / w - 1.0).abs() < 1e-9), "{got:?} for {want:?}");
    };
    for p in [json!({}), json!({ "handles": pair })] {
        let r = s.execute("smbout", &p).unwrap();
        assert_eq!((&r["solids"], &r["files"][0]["handle"], &r["files"][1]["handle"]), (&json!(2), &json!(pair[0]), &json!(pair[0])), "{p}");
        near(volumes(&r), &[8.0, 1000.0]);
        let r = s.execute("acisout", &p).unwrap();
        assert_eq!(r["solids"], 2, "{p}");
        let mut t = drawing(4);
        t.execute("acisin", &json!({ "data": r["data"] })).unwrap();
        assert_eq!(solids(&t).len(), 2);
    }
    // At half the size, in two columns, beside a solid of its own.
    s.execute("minsert", &json!({ "name": "PAIR", "at": [100, 0], "scale": 0.5, "columns": 2, "columnSpacing": 50 })).unwrap();
    let r = s.execute("smbout", &json!({ "handles": hs(&s) })).unwrap();
    assert_eq!(r["solids"], 6);
    let got = volumes(&r);
    assert!((got[5] - 1000.0).abs() < 1e-6 && (got[2] - 8.0).abs() < 1e-6, "{got:?}");
    s.execute("line", &json!({ "points": [[0, 0], [5, 5]] })).unwrap();
    s.execute(
        "block",
        &json!({ "name": "FLAT", "base": [0, 0], "handles": [s.doc().unwrap().model.last().unwrap().handle.hex()], "keep": "convert" }),
    )
    .unwrap();
    let flat = s.doc().unwrap().model.last().unwrap().handle.hex();
    assert!(s.execute("smbout", &json!({ "handles": [flat] })).is_err(), "a block without solids");
}
