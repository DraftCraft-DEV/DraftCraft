//! What is placed in a drawing of another unit keeps its true size: INSERT of a file and of a
//! block (JSON and typed), attached external references, IMPORT of a DXF or DWG, and objects
//! pasted from another drawing, scaled by INSUNITS as AutoCAD does.

use draftcraft_engine::Session;
use draftcraft_engine::cmd::file::{IoHooks, set_io};
use draftcraft_engine::doc::geom::{Vec2, Vec3};
use draftcraft_engine::doc::{Drawing, EntityKind, Space};
use serde_json::json;

#[path = "support/temp_dir.rs"]
mod temp_dir;

use temp_dir::TempDir;

fn drawing(insunits: i64) -> Session {
    fn read(bytes: &[u8], name: &str) -> Result<Drawing, String> {
        draftcraft_io::read(bytes, name).map_err(|e| e.to_string())
    }
    fn write(d: &Drawing, name: &str) -> Result<Vec<u8>, String> {
        draftcraft_io::write(d, name).map_err(|e| e.to_string())
    }
    set_io(IoHooks { read, write, plot: None });
    let mut s = Session::new();
    s.doc_mut().unwrap().header.set_i64("INSUNITS", insunits);
    s
}

fn length(s: &Session) -> f64 {
    let e = s.doc().unwrap().extents(&Space::Model);
    e.max.x - e.min.x
}

/// A file holding a line `long` units along X.
fn part(dir: &TempDir, insunits: i64, long: f64, name: &str) -> String {
    let mut s = drawing(insunits);
    s.execute("line", &json!({ "points": [[0, 0], [long, 0]] })).unwrap();
    dir.file(name, draftcraft_io::write(s.doc().unwrap(), name).unwrap())
}

#[test]
fn a_file_of_another_unit_is_placed_at_its_true_size() {
    let dir = TempDir::new("insert-units");
    // (the file's INSUNITS, its line's length, the drawing's INSUNITS, the length there)
    let foot = 1200.0 / 3937.0;
    for (from, long, to, want) in [
        (4, 101.6, 1, 4.0),
        (1, 4.0, 4, 101.6),
        (1, 4.0, 1, 4.0),
        (6, 1.0, 4, 1000.0),
        (2, 3.0, 1, 36.0),
        (21, 1.0, 6, foot),
        // Without a unit on either side nothing is scaled.
        (0, 7.0, 1, 7.0),
        (4, 7.0, 0, 7.0),
    ] {
        for ext in ["dxf", "dwg"] {
            let name = format!("part-{from}-{to}.{ext}");
            let file = part(&dir, from, long, &name);
            for command in ["insert", "typed", "exploded", "xattach", "import"] {
                let mut s = drawing(to);
                match command {
                    "insert" => drop(s.execute("insert", &json!({ "file": file, "at": [5, 5] })).unwrap()),
                    "typed" => s.script(&format!("-INSERT P={file} 5,5 1 1 0\n")).unwrap(),
                    "exploded" => drop(s.execute("insert", &json!({ "file": file, "at": [5, 5], "explode": true })).unwrap()),
                    "import" => drop(s.execute("import", &json!({ "path": file, "at": [5, 5] })).unwrap()),
                    _ => drop(s.execute("xattach", &json!({ "path": file, "at": [5, 5] })).unwrap()),
                }
                let got = length(&s);
                assert!((got / want - 1.0).abs() < 1e-9, "{name}, {command}: {got} for {want}");
            }
        }
    }
}

#[test]
fn a_scale_given_multiplies_the_unit_factor_and_a_block_of_the_drawing_is_unchanged() {
    let dir = TempDir::new("insert-units-scale");
    let file = part(&dir, 4, 25.4, "one-inch.dxf");
    let mut s = drawing(1);
    s.execute("insert", &json!({ "file": file, "at": [0, 0], "scale": 3 })).unwrap();
    assert!((length(&s) - 3.0).abs() < 1e-9, "{}", length(&s));

    let mut s = drawing(1);
    s.execute("line", &json!({ "points": [[0, 0], [10, 0]] })).unwrap();
    let h = s.doc().unwrap().model.last().unwrap().handle.hex();
    s.execute("block", &json!({ "name": "B", "base": [0, 0], "handles": [h], "units": 1 })).unwrap();
    assert!((length(&s) - 10.0).abs() < 1e-9, "BLOCK leaves the objects where they are");
    s.execute("insert", &json!({ "name": "B", "at": [0, 0] })).unwrap();
    assert!((length(&s) - 10.0).abs() < 1e-9);
}

/// A session with a drawing holding a line `long` along X at height `z`, copied with its start as
/// base point, and a second, active drawing in `to`.
fn copied(from: i64, long: f64, z: f64, to: i64) -> Session {
    let mut s = drawing(from);
    s.execute("line", &json!({ "points": [[10, 0], [10.0 + long, 0]] })).unwrap();
    let h = s.doc().unwrap().model.last().unwrap().handle;
    s.doc_mut().unwrap().model.modify(h, |e| {
        if let EntityKind::Line(l) = &mut e.kind {
            (l.a.z, l.b.z) = (z, z);
        }
    });
    let h = h.hex();
    s.execute("copybase", &json!({ "base": [10, 0], "handles": [h] })).unwrap();
    s.execute("new", &json!({})).unwrap();
    s.doc_mut().unwrap().header.set_i64("INSUNITS", to);
    s
}

fn line(s: &Session) -> (Vec3, Vec3) {
    let lines: Vec<_> =
        s.doc().unwrap().model.iter().filter_map(|e| if let EntityKind::Line(l) = &e.kind { Some((l.a, l.b)) } else { None }).collect();
    assert_eq!(lines.len(), 1);
    lines[0]
}

#[test]
fn objects_pasted_from_a_drawing_of_another_unit_keep_their_size() {
    for (from, long, to, k) in
        [(4, 101.6, 1, 1.0 / 25.4), (1, 4.0, 4, 25.4), (6, 2.0, 2, 1000.0 / 304.8), (1, 4.0, 1, 1.0), (0, 4.0, 1, 1.0), (4, 4.0, 0, 1.0)]
    {
        let near = |p: Vec3, x: f64, y: f64, what: &str| {
            assert!((p.x - x).abs() < 1e-9 && (p.y - y).abs() < 1e-9 && (p.z - 50.8 * k).abs() < 1e-9, "{from} to {to}, {what}: {p:?}");
        };
        let mut s = copied(from, long, 50.8, to);
        s.execute("pasteclip", &json!({ "at": [7, 3] })).unwrap();
        let (a, b) = line(&s);
        near(a, 7.0, 3.0, "pasted");
        near(b, 7.0 + long * k, 3.0, "pasted");

        // Typed: the drag shows it at the size it lands with.
        let mut s = copied(from, long, 50.8, to);
        s.start("pasteclip").unwrap();
        let (drag, _) = s.drag(Vec2::new(7.0, 3.0)).unwrap();
        assert!((drag.matrix.apply(Vec2::new(10.0 + long, 0.0)).x - 7.0 - long * k).abs() < 1e-9);
        s.cmdline("7,3").unwrap();
        near(line(&s).1, 7.0 + long * k, 3.0, "typed");

        let mut s = copied(from, long, 50.8, to);
        s.execute("pasteorig", &json!({})).unwrap();
        near(line(&s).0, 10.0 * k, 0.0, "at the original coordinates");

        let mut s = copied(from, long, 50.8, to);
        s.execute("pasteblock", &json!({ "at": [7, 3] })).unwrap();
        assert!((length(&s) - long * k).abs() < 1e-9, "{from} to {to}, as a block: {}", length(&s));
    }
}

#[test]
fn a_paste_into_the_same_drawing_and_pasted_words_are_never_scaled() {
    let mut s = drawing(4);
    s.execute("line", &json!({ "points": [[0, 0], [10, 0]] })).unwrap();
    let h = s.doc().unwrap().model.last().unwrap().handle.hex();
    s.execute("copybase", &json!({ "base": [0, 0], "handles": [h] })).unwrap();
    // The unit changed after the copy: the objects are still this drawing's.
    s.doc_mut().unwrap().header.set_i64("INSUNITS", 1);
    s.execute("erase", &json!({ "handles": [h] })).unwrap();
    s.execute("pasteclip", &json!({ "at": [0, 0] })).unwrap();
    assert!((length(&s) - 10.0).abs() < 1e-9);

    let mut s = drawing(4);
    assert!(draftcraft_engine::cmd::clipboard::load_plain_mtext(&mut s, "a note"));
    s.execute("pasteclip", &json!({ "at": [0, 0] })).unwrap();
    let heights: Vec<f64> =
        s.doc().unwrap().model.iter().filter_map(|e| if let EntityKind::MText(m) = &e.kind { Some(m.height) } else { None }).collect();
    assert_eq!(heights, [2.5]);
}

/// Every pair of the 24 units, both ways: a block comes in at the ratio of the two units' sizes.
#[test]
fn every_pair_of_units_keeps_a_block_at_its_true_size() {
    use draftcraft_engine::doc::dimunits::insunits_mm;
    let mut s = drawing(1);
    s.execute("line", &json!({ "points": [[0, 0], [1, 0]] })).unwrap();
    let h = s.doc().unwrap().model.last().unwrap().handle.hex();
    s.execute("block", &json!({ "name": "B", "base": [0, 0], "handles": [h], "keep": "delete" })).unwrap();
    for from in 0..=24u8 {
        std::sync::Arc::make_mut(s.doc_mut().unwrap().blocks.get_mut("B").unwrap()).units = from;
        for to in 0..=24u8 {
            s.doc_mut().unwrap().header.set_i64("INSUNITS", i64::from(to));
            let r = s.execute("insert", &json!({ "name": "B", "at": [0, 0] })).unwrap();
            let h = draftcraft_engine::doc::Handle(u64::from_str_radix(r["handle"].as_str().unwrap(), 16).unwrap());
            let got = match s.doc().unwrap().entity(h).map(|e| &e.kind) {
                Some(EntityKind::Insert(i)) => i.scale,
                other => panic!("{other:?}"),
            };
            let want = match (insunits_mm(i64::from(from)), insunits_mm(i64::from(to))) {
                (Some(a), Some(b)) => a / b,
                _ => 1.0,
            };
            for k in [got.x, got.y, got.z] {
                assert!((k / want - 1.0).abs() < 1e-12, "{from} into {to}: {got:?} for {want}");
            }
        }
    }
}

/// The faults this file tests came from several tables of units that drifted apart: there is one,
/// in `crates/doc/src/dimunits.rs`. The size of a mile or a yard anywhere else is another one
/// (but for the units typed in the calculator, which are not a drawing's).
#[test]
fn there_is_one_table_of_units() {
    fn sources(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                sources(&p, out);
            } else if p.extension().is_some_and(|x| x == "rs") && !p.ends_with("doc/src/dimunits.rs") && !p.ends_with("utility/calc.rs") {
                out.push(p);
            }
        }
    }
    let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files = Vec::new();
    for c in std::fs::read_dir(crates).unwrap() {
        let src = c.unwrap().path().join("src");
        if src.is_dir() {
            sources(&src, &mut files);
        }
    }
    assert!(files.len() > 100, "found the sources");
    for f in files {
        let text = std::fs::read_to_string(&f).unwrap().replace('_', "");
        for size in ["1609344", "1609.344", "914.4", "0.9144"] {
            assert!(!text.contains(size), "{} has the size of a unit ({size}): use draftcraft_doc::dimunits::insunits_mm", f.display());
        }
    }
}
