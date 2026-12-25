//! Parts (`draftcraft_doc::parts`) through the commands and the real file formats: MAKEPART,
//! PARTDATA, NC1IN and NC1OUT, and what EXPLODE, MIRROR, PURGE, REFEDIT, the Block Editor, pasting,
//! WBLOCK, INSERT and EXPORT do with parts. The parts are made up, not copied from any file.

#[path = "support/temp_dir.rs"]
mod temp_dir;

use draftcraft_engine::cmd::file::{IoHooks, base64_decode, base64_encode, set_io};
use draftcraft_engine::doc::{Drawing, EntityKind, Handle, Space, parts};
use draftcraft_engine::{Input, Session};
use serde_json::{Value, json};
use temp_dir::TempDir;

fn hooks() {
    fn read(bytes: &[u8], name: &str) -> Result<Drawing, String> {
        draftcraft_io::read(bytes, name).map_err(|e| e.to_string())
    }
    fn write(d: &Drawing, name: &str) -> Result<Vec<u8>, String> {
        draftcraft_io::write(d, name).map_err(|e| e.to_string())
    }
    set_io(IoHooks { read, write, plot: None });
}

fn drawing(unit: i64) -> Session {
    hooks();
    let mut s = Session::new();
    let h = &mut s.doc_mut().unwrap().header;
    h.set_i64("INSUNITS", unit);
    h.set_i64("MEASUREMENT", i64::from(unit != 1));
    s
}

fn run(s: &mut Session, cmd: &str, p: Value) -> Value {
    s.execute(cmd, &p).unwrap_or_else(|e| panic!("{cmd} {p}: {e}"))
}

fn fails(s: &mut Session, cmd: &str, p: Value) -> String {
    let before = s.doc().unwrap().clone();
    let e = s.execute(cmd, &p).expect_err(cmd).to_string();
    assert_eq!(s.doc().unwrap().model.len(), before.model.len(), "{cmd} failed and changed the drawing");
    e
}

/// An outline with a notch (so it lies only one way) and one hole, at `x`,`y`, drawn `k` times.
fn draw(s: &mut Session, x: f64, y: f64, k: f64) -> Vec<String> {
    let at = |p: [f64; 2]| json!([(p[0] + x) * k, (p[1] + y) * k]);
    let vs: Vec<Value> = [[0.0, 0.0], [200.0, 0.0], [200.0, 60.0], [150.0, 100.0], [0.0, 100.0]].into_iter().map(at).collect();
    let before = s.doc().unwrap().model.handles();
    run(s, "pline", json!({ "vertices": vs, "closed": true }));
    run(s, "circle", json!({ "center": at([30.0, 30.0]), "radius": 10.0 * k }));
    s.doc().unwrap().model.handles().iter().filter(|h| !before.contains(h)).map(|h| h.hex()).collect()
}

fn make(s: &mut Session, mark: &str) -> Value {
    let hs = draw(s, 0.0, 0.0, 1.0 / s.doc().unwrap().mm_per_unit());
    let t = 10.0 / s.doc().unwrap().mm_per_unit();
    run(s, "makepart", json!({ "handles": hs, "mark": mark, "material": "Steel", "grade": "S355", "thickness": t, "quantity": 2 }))
}

fn part(s: &Session, block: &str) -> parts::Part {
    parts::part_of(s.doc().unwrap().block(block).expect("the block")).and_then(parts::Found::read).expect("a readable part")
}

fn plate(text: &str) -> (draftcraft_dstv::Nc1Part, draftcraft_dstv::Plate) {
    let p = draftcraft_dstv::read_nc1(text).unwrap();
    let plate = draftcraft_dstv::Plate::new(&p, None).unwrap();
    (p, plate)
}

/// NC1OUT with nothing selected, so that it means every part unless `p` names some.
fn nc1(s: &mut Session, p: Value) -> (Value, String) {
    unselect(s);
    let r = run(s, "nc1out", p);
    let t = r["files"][0]["text"].as_str().unwrap().to_string();
    (r, t)
}

fn unselect(s: &mut Session) {
    run(s, "select", json!({ "clear": true }));
}

fn inserts(s: &Session) -> Vec<Handle> {
    s.doc().unwrap().model.iter().filter(|e| matches!(e.kind, EntityKind::Insert(_))).map(|e| e.handle).collect()
}

fn plain_objects(s: &Session) -> Vec<String> {
    s.doc().unwrap().model.iter().filter(|e| !matches!(e.kind, EntityKind::Insert(_))).map(|e| e.handle.hex()).collect()
}

fn size(s: &Session) -> (f64, f64) {
    let e = s.doc().unwrap().extents(&Space::Model);
    (e.max.x - e.min.x, e.max.y - e.min.y)
}

fn said(s: &Session, text: &str) -> bool {
    s.log.iter().any(|l| l.contains(text))
}

/// A made-up NC1 plate, 300 Ã— 150 Ã— 12 with one hole.
fn plate_file(mark: &str, quantity: u32, length: f64) -> String {
    let mut s = drawing(4);
    run(&mut s, "pline", json!({ "vertices": [[0, 0], [length, 0], [length, 150], [0, 150]], "closed": true }));
    run(&mut s, "circle", json!({ "center": [40, 40], "radius": 9 }));
    run(&mut s, "nc1out", json!({ "thickness": 12, "piece": mark, "grade": "S275", "quantity": quantity }))["text"].as_str().unwrap().to_string()
}

fn import(s: &mut Session, name: &str, text: &str) -> Value {
    run(s, "import", json!({ "data": base64_encode(text.as_bytes()), "name": name }))
}

#[test]
fn makepart_makes_a_part_where_the_objects_are() {
    for unit in [4, 1] {
        let mut s = drawing(unit);
        let mm = s.doc().unwrap().mm_per_unit();
        let hs = draw(&mut s, 500.0, 70.0, 1.0 / mm);
        let was = s.doc().unwrap().extents(&Space::Model);
        let r = run(
            &mut s,
            "makepart",
            json!({ "handles": hs, "mark": "P-104", "grade": "S355", "thickness": 10.0 / mm, "quantity": 3, "mayMirror": false }),
        );
        assert_eq!((r["part"].as_str(), r["block"].as_str(), r["redefined"].as_bool()), (Some("P-104"), Some("P-104"), Some(false)), "{r}");
        let now = s.doc().unwrap().extents(&Space::Model);
        assert!(was.min.dist(now.min) < 1e-9 && was.max.dist(now.max) < 1e-9);
        let p = part(&s, "P-104");
        assert!((p.thickness.unwrap() - 10.0).abs() < 1e-9 && !p.may_mirror && p.may_rotate, "{p:?}");
        let layers: Vec<String> = s.doc().unwrap().block("P-104").unwrap().entities.iter().map(|e| e.common.layer.clone()).collect();
        assert_eq!(layers, ["CUT-EXTERNAL", "CUT-INTERNAL"]);
        let (r, text) = nc1(&mut s, json!({}));
        let (n, pl) = plate(&text);
        assert_eq!((n.header.piece.as_str(), n.header.steel_grade.as_str(), n.header.quantity.unwrap().value), ("P-104", "S355", 3.0), "{r}");
        assert!((pl.thickness - 10.0).abs() < 1e-9 && pl.holes.len() == 1);
        let (l, w) = draftcraft_dstv::plate::plate_extent(&pl.outline);
        assert!((l - 200.0).abs() < 0.02 && (w - 100.0).abs() < 0.02, "{l} Ã— {w}");
        // One undo step.
        run(&mut s, "undo", json!({}));
        assert!(inserts(&s).is_empty() && s.doc().unwrap().block("P-104").is_none());
    }
}

#[test]
fn makepart_says_what_it_needs() {
    let mut s = drawing(4);
    assert!(fails(&mut s, "makepart", json!({ "handles": [], "mark": "A" })).contains("no objects"));
    let r = make(&mut s, "A");
    let hs = draw(&mut s, 500.0, 0.0, 1.0);
    assert!(fails(&mut s, "makepart", json!({ "handles": hs })).contains("mark"));
    assert!(fails(&mut s, "makepart", json!({ "handles": hs, "mark": "a" })).contains("already"));
    assert!(fails(&mut s, "makepart", json!({ "handles": hs, "mark": "B", "quantity": 0 })).contains("quantity"));
    assert!(fails(&mut s, "makepart", json!({ "handles": hs, "mark": "B", "thickness": -5 })).to_lowercase().contains("thickness"));
    assert!(fails(&mut s, "makepart", json!({ "handles": [r["insert"]], "mark": "B" })).contains("PARTDATA"));
}

/// EXPLODE, edit, MAKEPART: every copy follows, however the exploded one was turned, mirrored or
/// moved, in a drawing of any unit.
#[test]
fn an_exploded_part_is_edited_and_made_the_part_again() {
    for (unit, mirrored) in [(4, false), (1, false), (4, true), (1, true)] {
        let mut s = drawing(4);
        make(&mut s, "P1");
        // Into a drawing of the unit, so the part stays in millimetres.
        let placed: Vec<String> = inserts(&s).iter().map(|h| h.hex()).collect();
        run(&mut s, "copyclip", json!({ "handles": placed }));
        let mut t = s;
        run(&mut t, "new", json!({}));
        t.doc_mut().unwrap().header.set_i64("INSUNITS", unit);
        run(&mut t, "pasteclip", json!({ "at": [0, 0] }));
        let mm = t.doc().unwrap().mm_per_unit();
        let first = inserts(&t)[0].hex();
        run(&mut t, "copy", json!({ "handles": [first], "from": [0, 0], "to": [1000.0 / mm, 0] }));
        let second = inserts(&t).iter().map(|h| h.hex()).find(|h| *h != first).unwrap();
        run(&mut t, "rotate", json!({ "handles": [second], "base": [0, 0], "angle": 33 }));
        if mirrored {
            run(&mut t, "mirror", json!({ "handles": [second], "p1": [0, 0], "p2": [1, 2], "erase": true }));
            assert_eq!(inserts(&t).len(), 2);
        }
        let second = inserts(&t).iter().map(|h| h.hex()).find(|h| *h != first).unwrap();
        let placed = t.doc().unwrap().entity(Handle::parse_hex(&second).unwrap()).unwrap().clone();
        run(&mut t, "explode", json!({ "handles": [second] }));
        assert!(said(&t, "1 part(s) became plain geometry"), "{:?}", t.log);
        let objects = plain_objects(&t);
        assert_eq!(objects.len(), 2);
        // Another hole, 20 in diameter, where (100, 50) of the part lies.
        let EntityKind::Insert(i) = &placed.kind else { panic!("a reference") };
        let base = t.doc().unwrap().block("P1").unwrap().base.xy();
        let at = i.transform(base).apply(draftcraft_engine::geom::Vec2::new(100.0, 50.0));
        run(&mut t, "circle", json!({ "center": [at.x, at.y], "radius": 10.0 / mm }));
        let edited = plain_objects(&t);
        let r = run(&mut t, "makepart", json!({ "handles": edited }));
        assert_eq!((r["redefined"].as_bool(), r["copies"].as_u64()), (Some(true), Some(2)), "{r}");
        let b = t.doc().unwrap().block("P1").unwrap().clone();
        let holes: Vec<(f64, f64, f64)> = b
            .entities
            .iter()
            .filter_map(|e| if let EntityKind::Circle(c) = &e.kind { Some((c.center.x, c.center.y, c.radius)) } else { None })
            .collect();
        assert_eq!(holes.len(), 2, "{unit} {mirrored}");
        for ((x, y, r), (a, b)) in holes.iter().zip([(30.0, 30.0), (100.0, 50.0)]) {
            assert!((x - a).abs() < 1e-6 && (y - b).abs() < 1e-6 && (r - 10.0).abs() < 1e-6, "{unit} {mirrored}: {holes:?}");
        }
        // It stands where it stood.
        let now = t.doc().unwrap().entity(Handle::parse_hex(r["insert"].as_str().unwrap()).unwrap()).unwrap().clone();
        let EntityKind::Insert(j) = &now.kind else { panic!("a reference") };
        for p in [(0.0, 0.0), (200.0, 0.0), (0.0, 100.0)] {
            let p = draftcraft_engine::geom::Vec2::new(p.0, p.1);
            assert!(i.transform(base).apply(p).dist(j.transform(base).apply(p)) < 1e-6, "{unit} {mirrored}");
        }
        // Both ask for it: 2 and 1.
        let (r, text) = nc1(&mut t, json!({}));
        assert_eq!(r["files"][0]["quantity"], 3, "{r}");
        assert_eq!(plate(&text).1.holes.len(), 2);
    }
}

#[test]
fn a_new_part_can_be_made_of_an_old_one() {
    let mut s = drawing(4);
    let r = make(&mut s, "P1");
    run(&mut s, "copy", json!({ "handles": [r["insert"]], "from": [0, 0], "to": [500, 0] }));
    // From one copy.
    let r = run(&mut s, "makepart", json!({ "handles": [r["insert"]], "mark": "P2", "newPart": true, "thickness": 20 }));
    assert_eq!((r["block"].as_str(), part(&s, "P2").thickness, part(&s, "P1").thickness), (Some("P2"), Some(20.0), Some(10.0)));
    assert_eq!(part(&s, "P2").grade, "S355");
    // From an exploded one.
    run(&mut s, "explode", json!({ "handles": [r["insert"]] }));
    let objects = plain_objects(&s);
    let r = run(&mut s, "makepart", json!({ "handles": objects, "mark": "P3" }));
    assert_eq!((r["block"].as_str(), r["redefined"].as_bool()), (Some("P3"), Some(false)), "{r}");
    assert_eq!((part(&s, "P3").thickness, s.doc().unwrap().block("P2").unwrap().entities.len()), (Some(20.0), 2));
}

/// Another program's EXPLODE leaves no tag: the objects are the part's when the user says so.
#[test]
fn untagged_objects_become_the_part_that_is_named() {
    let mut s = drawing(4);
    make(&mut s, "P1");
    let hs = draw(&mut s, 700.0, 0.0, 1.0);
    run(&mut s, "circle", json!({ "center": [800, 50], "radius": 4 }));
    let mut hs: Vec<String> = hs;
    hs.push(s.doc().unwrap().model.iter().last().unwrap().handle.hex());
    assert!(fails(&mut s, "makepart", json!({ "handles": hs, "mark": "P7", "redefine": true })).contains("no part P7"));
    let r = run(&mut s, "makepart", json!({ "handles": hs, "mark": "P1", "redefine": true }));
    assert_eq!((r["redefined"].as_bool(), r["copies"].as_u64()), (Some(true), Some(2)), "{r}");
    let b = s.doc().unwrap().block("P1").unwrap();
    assert_eq!((b.entities.len(), part(&s, "P1").grade.as_str()), (3, "S355"));
    let (l, _) = size(&s);
    assert!((l - 900.0).abs() < 1e-6, "{l}");
}

/// A block that holds the part can't become the part's shape: it would hold itself.
#[test]
fn a_part_cannot_be_made_of_a_block_that_holds_it() {
    let mut s = drawing(4);
    let r = make(&mut s, "P1");
    run(&mut s, "block", json!({ "name": "KIT", "base": [0, 0], "handles": [r["insert"]], "keep": "convert" }));
    let kit = inserts(&s)[0].hex();
    assert!(fails(&mut s, "makepart", json!({ "handles": [kit], "mark": "P1", "redefine": true })).contains("holds a copy"));
}

#[test]
fn a_purged_part_is_made_again_under_its_mark() {
    let mut s = drawing(4);
    let r = make(&mut s, "P1");
    run(&mut s, "explode", json!({ "handles": [r["insert"]] }));
    let r = run(&mut s, "purge", json!({ "type": "blocks" }));
    assert!(r["message"].as_str().unwrap().contains("was a part"), "{r}");
    let objects = plain_objects(&s);
    let r = run(&mut s, "makepart", json!({ "handles": objects }));
    assert_eq!((r["part"].as_str(), r["redefined"].as_bool()), (Some("P1"), Some(false)), "{r}");
    assert!(part(&s, "P1").grade.is_empty());
}

#[test]
fn partdata_reads_and_sets_what_belongs_to_a_part() {
    let mut s = drawing(1);
    make(&mut s, "P1");
    let one = inserts(&s)[0].hex();
    run(&mut s, "copy", json!({ "handles": [one], "from": [0, 0], "to": [50, 0] }));
    let hs = draw(&mut s, 0.0, 500.0, 1.0);
    run(&mut s, "makepart", json!({ "handles": hs, "mark": "P2", "thickness": 0.5 }));
    // MAKEPART leaves the new part selected; with nothing selected it is every part.
    assert_eq!(run(&mut s, "partdata", json!({}))["parts"][0]["mark"], "P2");
    unselect(&mut s);
    let r = run(&mut s, "partdata", json!({}));
    assert_eq!(r["parts"].as_array().unwrap().len(), 2, "{r}");
    let p2 = r["parts"].as_array().unwrap().iter().find(|p| p["mark"] == "P2").unwrap().clone();
    assert_eq!((p2["fields"]["thickness"].as_f64(), part(&s, "P2").thickness), (Some(0.5), Some(12.7)));
    assert!(r["varies"].as_array().unwrap().contains(&json!("thickness")), "{r}");
    // A field, a quantity, a new mark: the block and every copy follow.
    let all: Vec<String> = inserts(&s).iter().map(|h| h.hex()).collect();
    let r = run(&mut s, "partdata", json!({ "handles": all, "set": { "order": "J-7", "mayMirror": false, "thickness": "3/4" }, "quantity": 5 }));
    assert_eq!((r["changed"].as_bool(), r["common"]["order"].as_str(), r["common"]["quantity"].as_i64()), (Some(true), Some("J-7"), Some(5)), "{r}");
    assert!((part(&s, "P1").thickness.unwrap() - 19.05).abs() < 1e-9);
    let r = run(&mut s, "partdata", json!({ "handles": [one], "set": { "mark": "GrÃ¶ÃŸe 9" } }));
    assert_eq!(r["parts"][0]["block"], "GrÃ¶ÃŸe 9", "{r}");
    let d = s.doc().unwrap();
    assert!(d.block("P1").is_none());
    let marks: Vec<Option<String>> =
        d.model.iter().filter(|e| matches!(&e.kind, EntityKind::Insert(i) if i.block == "GrÃ¶ÃŸe 9")).map(|e| parts::mark_of(e)).collect();
    assert_eq!(marks, vec![Some("GrÃ¶ÃŸe 9".to_string()); 2]);
    // What can't be done is said, and nothing changes.
    assert!(fails(&mut s, "partdata", json!({ "handles": all, "set": { "mark": "X" } })).contains("one part"));
    assert!(fails(&mut s, "partdata", json!({ "handles": [one], "set": { "mark": "P2" } })).contains("already"));
    assert!(fails(&mut s, "partdata", json!({ "handles": [one], "set": { "colour": "red" } })).contains("not a part field"));
    assert!(fails(&mut s, "partdata", json!({ "handles": [one], "set": { "code": "I" } })).contains("code"));
    assert!(fails(&mut s, "partdata", json!({ "handles": [one], "set": { "priority": 1.5 } })).contains("whole"));
    let line = run(&mut s, "line", json!({ "points": [[0, 0], [1, 1]] }));
    let _ = line;
    let h = plain_objects(&s);
    assert!(fails(&mut s, "partdata", json!({ "handles": h })).contains("not a part"));
}

/// An NC1 file is written back as it was, in a drawing of any unit, also after it was in a DWG or
/// DXF file; PARTDATA changes its header only; an edit writes the plate's geometry.
#[test]
fn an_imported_part_is_written_back_as_its_file() {
    let file = plate_file("m7", 4, 300.0);
    for unit in [4, 1, 6] {
        let mut s = drawing(unit);
        import(&mut s, "m7.nc1", &file);
        let mm = s.doc().unwrap().mm_per_unit();
        let (l, w) = size(&s);
        assert!((l * mm - 300.0).abs() < 1e-6 && (w * mm - 150.0).abs() < 1e-6, "{l} Ã— {w}");
        let (r, text) = nc1(&mut s, json!({}));
        assert_eq!((r["files"][0]["original"].as_bool(), text.as_str()), (Some(true), file.as_str()));
        for format in ["dwg", "dxf"] {
            let data = run(&mut s, "export", json!({ "format": format }))["data"].as_str().unwrap().to_string();
            let mut t = drawing(4);
            *t.doc_mut().unwrap() = draftcraft_io::read(&base64_decode(&data).unwrap(), format!("x.{format}")).unwrap();
            assert_eq!(nc1(&mut t, json!({})).1, file, "{unit} {format}");
        }
        let one = inserts(&s)[0].hex();
        run(&mut s, "partdata", json!({ "handles": [one], "set": { "order": "J 9" } }));
        let (r, text) = nc1(&mut s, json!({}));
        assert!(r["files"][0]["original"].as_bool().unwrap() && text != file && plate(&text).0.header.order == "J 9", "{text}");
        // Edited in place.
        run(&mut s, "explode", json!({ "handles": [one] }));
        run(&mut s, "circle", json!({ "center": [200.0 / mm, 100.0 / mm], "radius": 5.0 / mm }));
        let objects = plain_objects(&s);
        run(&mut s, "makepart", json!({ "handles": objects, "quantity": 4 }));
        let (r, text) = nc1(&mut s, json!({}));
        let (n, p) = plate(&text);
        assert_eq!((r["files"][0]["original"].as_bool(), p.holes.len(), n.header.quantity.unwrap().value), (Some(false), 2, 4.0));
    }
}

#[test]
fn nc1out_writes_a_file_for_each_part() {
    let dir = TempDir::new("nc1out-parts");
    let mut s = drawing(4);
    make(&mut s, "A/1");
    let r = make(&mut s, "B");
    run(&mut s, "copy", json!({ "handles": [r["insert"]], "from": [0, 0], "to": [500, 0] }));
    // The copy is selected: its part, as many as that copy asks for.
    let r = run(&mut s, "nc1out", json!({}));
    assert_eq!((r["files"].as_array().unwrap().len(), &r["files"][0]["mark"], &r["files"][0]["quantity"]), (1, &json!("B"), &json!(2)), "{r}");
    unselect(&mut s);
    let folder = dir.path_str("out");
    let r = run(&mut s, "nc1out", json!({ "folder": folder }));
    let files: Vec<(&str, i64)> =
        r["files"].as_array().unwrap().iter().map(|f| (f["mark"].as_str().unwrap(), f["quantity"].as_i64().unwrap())).collect();
    assert_eq!(files, [("A/1", 2), ("B", 4)], "{r}");
    let read = |n: &str| std::fs::read_to_string(std::path::Path::new(&folder).join(n)).unwrap();
    assert_eq!((plate(&read("A-1.nc1")).0.header.piece.as_str(), plate(&read("B.nc1")).0.header.piece.as_str()), ("A/1", "B"));
    // Files that are there stay, unless asked.
    assert!(fails(&mut s, "nc1out", json!({ "folder": folder })).contains("overwrite"));
    run(&mut s, "nc1out", json!({ "folder": folder, "overwrite": true, "blocks": ["B"] }));
    assert!(fails(&mut s, "nc1out", json!({ "path": dir.path_str("one.nc1") })).contains("folder"));
    // A scaled copy, and a mirrored one of a part that must not be, are other parts.
    let b = inserts(&s).last().unwrap().hex();
    run(&mut s, "scale", json!({ "handles": [b], "base": [0, 0], "factor": 2 }));
    assert!(fails(&mut s, "nc1out", json!({ "blocks": ["B"] })).contains("scaled"));
    let r = run(&mut s, "nc1out", json!({}));
    assert_eq!((r["files"].as_array().unwrap().len(), r["failed"][0]["block"].as_str()), (1, Some("B")), "{r}");
    let a = inserts(&s)[0].hex();
    run(&mut s, "partdata", json!({ "handles": [a], "set": { "mayMirror": false } }));
    run(&mut s, "mirror", json!({ "handles": [a], "p1": [0, 0], "p2": [0, 1], "erase": true }));
    assert!(said(&s, "not to be mirrored"), "{:?}", s.log);
    assert!(fails(&mut s, "nc1out", json!({ "blocks": ["A-1"] })).contains("mirrored"));
}

/// Copies in an array, a MINSERT grid or another block are pieces to cut too.
#[test]
fn nc1out_counts_the_copies_inside_arrays_and_blocks() {
    let mut s = drawing(4);
    let r = make(&mut s, "P1");
    run(&mut s, "copy", json!({ "handles": [r["insert"]], "from": [0, 0], "to": [0, 500] }));
    let hs: Vec<String> = inserts(&s).iter().map(|h| h.hex()).collect();
    run(&mut s, "block", json!({ "name": "KIT", "base": [0, 0], "handles": hs, "keep": "convert" }));
    run(&mut s, "insert", json!({ "name": "KIT", "at": [1000, 0] }));
    // Two kits of two copies that ask for two each.
    let (r, text) = nc1(&mut s, json!({}));
    assert_eq!((r["files"][0]["quantity"].as_i64(), plate(&text).0.header.quantity.unwrap().value), (Some(8), 8.0), "{r}");
    assert_eq!(nc1(&mut s, json!({ "blocks": ["P1"] })).0["files"][0]["quantity"], 8);
    // A kit at half its size holds parts at half their size.
    run(&mut s, "insert", json!({ "name": "KIT", "at": [2000, 0], "scale": 0.5 }));
    assert!(fails(&mut s, "nc1out", json!({})).contains("scaled"));
    let mut s = drawing(4);
    let r = make(&mut s, "P1");
    run(&mut s, "arrayrect", json!({ "handles": [r["insert"]], "rows": 3, "cols": 4, "rowSpacing": 200, "colSpacing": 300, "associative": true }));
    assert_eq!(nc1(&mut s, json!({})).0["files"][0]["quantity"], 24);
}

#[test]
fn nc1in_lays_a_folder_of_files_out_in_a_grid() {
    let dir = TempDir::new("nc1in");
    for i in 0..5u32 {
        dir.file(&format!("p{i}.nc1"), plate_file(&format!("P{i}"), i + 1, 200.0 + 40.0 * f64::from(i)));
    }
    dir.file("broken.nc1", "not an NC1 file");
    dir.file("notes.txt", "x");
    let mut s = drawing(1);
    let r = run(&mut s, "nc1in", json!({ "folder": dir.path_str(""), "at": [10, 20], "columns": 2 }));
    assert_eq!(
        (r["imported"].as_u64(), r["failed"].as_array().unwrap().len(), r["failed"][0]["file"].as_str()),
        (Some(5), 1, Some("broken.nc1")),
        "{r}"
    );
    let d = s.doc().unwrap();
    let boxes: Vec<_> = d.model.iter().map(|e| draftcraft_engine::doc::entity_bounds(d, e, 0)).collect();
    for (i, a) in boxes.iter().enumerate() {
        assert!(a.min.x > 10.0 - 1e-9 && a.min.y > 20.0 - 1e-9);
        for b in boxes.iter().skip(i + 1) {
            assert!(a.max.x < b.min.x || b.max.x < a.min.x || a.max.y < b.min.y || b.max.y < a.min.y, "parts overlap");
        }
    }
    assert_eq!(d.model.iter().map(|e| parts::quantity_of(e)).sum::<i64>(), 15);
    run(&mut s, "undo", json!({}));
    assert_eq!(s.doc().unwrap().model.len(), 0, "one undo step");
    let empty = TempDir::new("nc1in-empty");
    assert!(fails(&mut s, "nc1in", json!({ "folder": empty.path_str("") })).contains("no NC1 files"));
    assert!(fails(&mut s, "nc1in", json!({ "paths": [dir.path_str("broken.nc1")] })).contains("broken.nc1"));
}

/// Two shops' P1: a different part of the same name comes in beside the drawing's, the same one
/// uses it.
#[test]
fn a_different_part_of_the_same_name_gets_a_number() {
    let (one, other) = (plate_file("P1", 1, 300.0), plate_file("P1", 1, 310.0));
    let mut s = drawing(4);
    for f in [&one, &one, &other, &other, &one] {
        import(&mut s, "P1.nc1", f);
    }
    let blocks: Vec<String> = inserts(&s)
        .iter()
        .map(|h| match &s.doc().unwrap().entity(*h).unwrap().kind {
            EntityKind::Insert(i) => i.block.clone(),
            _ => String::new(),
        })
        .collect();
    assert_eq!(blocks, ["P1", "P1", "P1 (2)", "P1 (2)", "P1"]);
    assert!(said(&s, "P1 came in as P1 (2)"));
    unselect(&mut s);
    let r = run(&mut s, "nc1out", json!({}));
    let lengths: Vec<f64> =
        r["files"].as_array().unwrap().iter().map(|f| plate(f["text"].as_str().unwrap()).0.header.length.unwrap().value).collect();
    assert_eq!(lengths, [300.0, 310.0]);
    // Pasted in the drawing it was copied from, a part that has changed since is that part.
    let mut s = drawing(4);
    import(&mut s, "P1.nc1", &one);
    let h = inserts(&s)[0].hex();
    run(&mut s, "copyclip", json!({ "handles": [h] }));
    run(&mut s, "partdata", json!({ "handles": [h], "set": { "grade": "S460" } }));
    run(&mut s, "pasteclip", json!({ "at": [1000, 0] }));
    assert_eq!(s.doc().unwrap().blocks.keys().filter(|k| k.starts_with("P1")).count(), 1);
}

#[test]
fn a_part_goes_through_wblock_and_insert_as_a_part() {
    let dir = TempDir::new("part-library");
    let mut s = drawing(4);
    make(&mut s, "P1");
    let path = dir.path_str("P1.dwg");
    run(&mut s, "-wblock", json!({ "path": path, "name": "P1" }));
    let file = draftcraft_io::read(&std::fs::read(&path).unwrap(), "P1.dwg").unwrap();
    assert!(parts::single_part(&file).is_some());
    let mut t = drawing(1);
    t.cmdline("-insert").unwrap();
    t.cmdline(&path).unwrap();
    for a in ["0,0", "", "", ""] {
        let _ = t.cmdline(a);
    }
    assert_eq!(inserts(&t).len(), 1, "{:?}", t.log);
    assert_eq!(part(&t, "P1").grade, "S355");
    let (l, _) = size(&t);
    assert!((l * 25.4 - 200.0).abs() < 1e-6, "{l}");
    // Again, by its file alone: the same part.
    run(&mut t, "insert", json!({ "file": path, "at": [20, 0] }));
    assert_eq!(inserts(&t).len(), 2);
    assert_eq!(t.doc().unwrap().blocks.keys().filter(|k| k.starts_with("P1")).count(), 1);
    assert_eq!(plate(&nc1(&mut t, json!({})).1).0.header.piece, "P1");
}

#[test]
fn block_commands_keep_a_parts_data() {
    let file = plate_file("P1", 1, 300.0);
    // The Block Editor: BSAVE keeps the data, BSAVEAS makes a part of its own.
    let mut s = drawing(4);
    import(&mut s, "P1.nc1", &file);
    run(&mut s, "bedit", json!({ "name": "P1" }));
    run(&mut s, "circle", json!({ "center": [200, 100], "radius": 5 }));
    run(&mut s, "bsaveas", json!({ "name": "P9" }));
    run(&mut s, "bclose", json!({ "save": true }));
    assert_eq!((part(&s, "P9").mark.as_str(), part(&s, "P1").mark.as_str()), ("P9", "P1"));
    let (r, text) = nc1(&mut s, json!({ "blocks": ["P9"] }));
    assert_eq!((r["files"][0]["original"].as_bool(), plate(&text).1.holes.len(), plate(&text).0.header.piece.as_str()), (Some(false), 2, "P9"));
    assert_eq!(nc1(&mut s, json!({ "blocks": ["P1"] })).1, file);
    // REFEDIT, in an inch drawing.
    let mut s = drawing(1);
    import(&mut s, "P1.nc1", &file);
    let h = inserts(&s)[0].hex();
    run(&mut s, "refedit", json!({ "handle": h }));
    run(&mut s, "circle", json!({ "center": [200.0 / 25.4, 100.0 / 25.4], "radius": 5.0 / 25.4 }));
    let new = s.doc().unwrap().model.iter().last().unwrap().handle.hex();
    run(&mut s, "refset", json!({ "add": [new] }));
    run(&mut s, "refclose", json!({ "save": true }));
    let (r, text) = nc1(&mut s, json!({}));
    let p = plate(&text).1;
    assert_eq!((r["files"][0]["original"].as_bool(), p.holes.len()), (Some(false), 2), "{r}");
    // BLOCK over it: the copies keep their size.
    let mut s = drawing(1);
    import(&mut s, "P1.nc1", &file);
    let hs = draw(&mut s, 0.0, 800.0, 1.0 / 25.4);
    run(&mut s, "block", json!({ "name": "P1", "base": [0, 800.0 / 25.4], "handles": hs, "keep": "delete" }));
    assert_eq!(part(&s, "P1").grade, "S275");
    let (l, _) = size(&s);
    assert!((l * 25.4 - 200.0).abs() < 1e-6, "{}", l * 25.4);
    let (_, text) = nc1(&mut s, json!({}));
    assert!((draftcraft_dstv::plate::plate_extent(&plate(&text).1.outline).0 - 200.0).abs() < 0.02);
}

#[test]
fn a_plain_export_has_no_blocks_and_no_data() {
    let mut s = drawing(4);
    let r = make(&mut s, "P1");
    run(&mut s, "copy", json!({ "handles": [r["insert"]], "from": [0, 0], "to": [500, 0] }));
    let before = size(&s);
    for (cmd, p) in [("export", json!({ "format": "dxf", "plain": true })), ("exportplain", json!({})), ("exportplain", json!({ "format": "dwg" }))] {
        let r = run(&mut s, cmd, p);
        let bytes = base64_decode(r["data"].as_str().unwrap()).unwrap();
        let format = r["format"].as_str().unwrap().to_string();
        let text = String::from_utf8_lossy(&bytes);
        assert!(!text.contains("DEV_PART") && !text.contains("P1"), "{format}");
        let d = draftcraft_io::read(&bytes, format!("x.{format}")).unwrap();
        assert_eq!((d.model.len(), d.model.iter().filter(|e| matches!(e.kind, EntityKind::Insert(_))).count()), (4, 0));
        let e = d.extents(&Space::Model);
        assert!((e.max.x - e.min.x - before.0).abs() < 1e-9);
    }
    assert_eq!(inserts(&s).len(), 2, "the drawing itself is unchanged");
    assert!(fails(&mut s, "export", json!({ "format": "svg", "plain": true })).contains("DXF"));
}

/// Typed at the command line.
#[test]
fn the_prompts_make_read_and_write_parts() {
    let dir = TempDir::new("part-prompts");
    let mut s = drawing(4);
    let hs: Vec<Handle> = draw(&mut s, 0.0, 0.0, 1.0).iter().filter_map(|h| Handle::parse_hex(h)).collect();
    s.set_selection(Vec::new());
    s.cmdline("makepart").unwrap();
    s.input(Input::Pick(hs)).unwrap();
    for t in ["", "P 5", "Steel", "S355 J2", "10", "4"] {
        s.cmdline(t).unwrap();
    }
    let p = part(&s, "P 5");
    assert_eq!((p.material.as_str(), p.grade.as_str(), p.thickness), ("Steel", "S355 J2", Some(10.0)), "{:?}", s.log);
    let one = inserts(&s);
    assert_eq!(parts::quantity_of(s.doc().unwrap().entity(one[0]).unwrap()), 4);
    s.set_selection(one.clone());
    s.cmdline("partdata").unwrap();
    for t in ["order", "J 1", "mirror", "no", "q", "7", ""] {
        s.cmdline(t).unwrap();
    }
    assert_eq!(s.prompt_text(), "Command:", "PARTDATA ended");
    let p = part(&s, "P 5");
    assert_eq!((p.order.as_str(), p.may_mirror), ("J 1", false), "{:?}", s.log);
    // NC1OUT: Enter takes all the parts.
    s.set_selection(Vec::new());
    let file = dir.path_str("five");
    for t in ["nc1out", "", &file] {
        s.cmdline(t).unwrap();
    }
    let text = std::fs::read_to_string(format!("{file}.nc1")).unwrap();
    assert_eq!((plate(&text).0.header.order.as_str(), plate(&text).0.header.quantity.unwrap().value), ("J 1", 7.0));
    // Again: it asks first.
    std::fs::write(format!("{file}.nc1"), "mine").unwrap();
    for t in ["nc1out", "", &file, "no", "", &file, "yes"] {
        s.cmdline(t).unwrap();
        if t == "no" {
            assert_eq!(std::fs::read_to_string(format!("{file}.nc1")).unwrap(), "mine");
        }
    }
    assert_ne!(std::fs::read_to_string(format!("{file}.nc1")).unwrap(), "mine", "{:?}", s.log);
    // A new shape for the exploded part, and NC1IN.
    run(&mut s, "explode", json!({ "handles": [one[0].hex()] }));
    let objects: Vec<Handle> = plain_objects(&s).iter().filter_map(|h| Handle::parse_hex(h)).collect();
    s.set_selection(objects);
    s.cmdline("makepart").unwrap();
    s.cmdline("").unwrap();
    assert_eq!(inserts(&s).len(), 1, "{:?}", s.log);
    let mut t = drawing(4);
    for a in ["nc1in", &format!("{file}.nc1"), "100,100"] {
        t.cmdline(a).unwrap();
    }
    assert_eq!(inserts(&t).len(), 1, "{:?}", t.log);
    assert!((t.doc().unwrap().extents(&Space::Model).min.x - 100.0).abs() < 1e-9);
}

/// A rolled profile's solid keeps its three sizes when its part, in millimetres, is exploded in an
/// inch drawing.
#[cfg(feature = "solids")]
#[test]
fn an_exploded_profile_keeps_its_size() {
    let beam = "ST\n  O1\n  D1\n  1\n  B1\n  S355\n  1\n  I300\n  I\n  1000.00\n  300.00\n  150.00\n  10.00\n  6.00\n  0.00\n  42.000\n  1.200\n  0.000\n  0.000\n  0.000\n  0.000\n  -\n  -\n  -\n  -\nEN\n";
    let volume = |s: &Session| -> f64 {
        s.doc()
            .unwrap()
            .model
            .iter()
            .filter_map(|e| match &e.kind {
                EntityKind::Solid3d(so) => Some((so.volume, so.placement.det3().abs().cbrt())),
                _ => None,
            })
            .map(|(v, k)| {
                assert!((k - 1.0 / s.doc().unwrap().mm_per_unit()).abs() < 1e-9, "{k}");
                v
            })
            .sum()
    };
    let mm3 = {
        let mut s = drawing(4);
        import(&mut s, "b1.nc1", beam);
        let h = inserts(&s)[0].hex();
        run(&mut s, "explode", json!({ "handles": [h] }));
        volume(&s)
    };
    let steel = 1000.0 * (2.0 * 150.0 * 10.0 + 280.0 * 6.0);
    assert!((mm3 - steel).abs() < steel * 1e-6, "{mm3} vs {steel}");
    let mut s = drawing(1);
    import(&mut s, "b1.nc1", beam);
    assert_eq!(nc1(&mut s, json!({})).1, beam);
    let h = inserts(&s)[0].hex();
    run(&mut s, "explode", json!({ "handles": [h] }));
    let in3 = volume(&s);
    assert!((in3 * 25.4f64.powi(3) - mm3).abs() < mm3 * 1e-9, "{in3}");
}

/// A plate drawn with LINE and ARC is a part like one drawn with PLINE: its loose outline is closed,
/// and never is one of its holes taken for the plate.
#[test]
fn a_plate_of_loose_lines_is_a_part() {
    let mut s = drawing(4);
    let lines = |s: &mut Session, ps: &[[f64; 2]]| {
        for w in ps.windows(2) {
            run(s, "line", json!({ "points": [w[0], w[1]] }));
        }
        for x in [100.0, 300.0] {
            run(s, "circle", json!({ "center": [ps[0][0] + x, ps[0][1] + 100.0], "radius": 20.0 }));
        }
    };
    lines(&mut s, &[[50.0, 0.0], [450.0, 0.0], [450.0, 200.0], [50.0, 200.0], [50.0, 0.0]]);
    let all: Vec<String> = s.doc().unwrap().model.handles().iter().map(|h| h.hex()).collect();
    let r = run(&mut s, "makepart", json!({ "handles": all, "mark": "L1", "thickness": 10.0 }));
    assert!(r["message"].as_str().unwrap().contains("3 contour(s) went onto the layers"), "{r}");
    let d = s.doc().unwrap();
    let b = d.block("L1").unwrap();
    assert_eq!((b.entities.len(), b.base.x, b.base.y), (3, 50.0, 0.0));
    let (_, t) = nc1(&mut s, json!({}));
    let (_, p) = plate(&t);
    assert_eq!((p.holes.len(), p.cutouts.len()), (2, 0));
    let area = 80_000.0 - 2.0 * std::f64::consts::PI * 400.0;
    assert!((p.area() - area).abs() < 1.0, "{}", p.area());

    // With a gap in the outline the part is made and says what is wrong, and NC1OUT refuses it.
    let mut s = drawing(4);
    lines(&mut s, &[[0.0, 0.0], [400.0, 0.0], [400.0, 200.0], [0.0, 200.0], [0.0, 1.0]]);
    let all: Vec<String> = s.doc().unwrap().model.handles().iter().map(|h| h.hex()).collect();
    let r = run(&mut s, "makepart", json!({ "handles": all, "mark": "L2", "thickness": 10.0 }));
    let m = r["message"].as_str().unwrap();
    assert!(m.contains("4 of its lines and arcs lie outside its largest closed contour") && !m.contains("went onto"), "{m}");
    unselect(&mut s);
    let e = fails(&mut s, "nc1out", json!({}));
    assert!(e.contains("L2: 4 lines or arcs of the part lie outside its outline"), "{e}");
}

/// EXPLODE twice leaves lines and arcs. They are the part's shape again, and an edit of them too.
#[test]
fn a_part_exploded_into_lines_is_made_again() {
    let mut s = drawing(4);
    make(&mut s, "P1");
    let copy = inserts(&s)[0].hex();
    run(&mut s, "explode", json!({ "handles": [copy] }));
    let outline: Vec<String> = plain_handles(&s, |k| matches!(k, EntityKind::LwPolyline(_)));
    run(&mut s, "explode", json!({ "handles": outline }));
    assert_eq!(plain_handles(&s, |k| matches!(k, EntityKind::Line(_))).len(), 5);
    let all = plain_handles(&s, |_| true);
    let r = run(&mut s, "makepart", json!({ "handles": all, "mark": "P1", "redefine": true }));
    assert_eq!(r["part"], "P1");
    let b = s.doc().unwrap().block("P1").unwrap();
    assert_eq!(b.entities.len(), 2);
    let (_, t) = nc1(&mut s, json!({}));
    assert!((plate(&t).1.area() - (19_000.0 - std::f64::consts::PI * 100.0)).abs() < 1.0, "{t}");
}

fn plain_handles(s: &Session, of: impl Fn(&EntityKind) -> bool) -> Vec<String> {
    s.doc().unwrap().model.iter().filter(|e| of(&e.kind) && !matches!(e.kind, EntityKind::Insert(_))).map(|e| e.handle.hex()).collect()
}
