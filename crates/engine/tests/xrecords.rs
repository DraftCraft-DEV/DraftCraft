//! An object's extension records (XRECORDs) follow its copies and survive DXF and DWG.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use draftcraft_doc::{Common, Entity, EntityKind, Handle, Line, RawTag, Space, XRecord, geom::Vec3};
use draftcraft_engine::Session;
use serde_json::json;

fn record() -> XRecord {
    let tag = |code, v: &str| RawTag { code, value: v.into() };
    XRecord { key: "DEV_PART".into(), cloning: 1, tags: vec![tag(1, "NC2 1"), tag(1, "grade=S355JR"), tag(70, "4"), tag(40, "6.0")] }
}

/// The record with numbers compared as numbers: files spell them their own way.
fn values(r: &XRecord) -> (String, Vec<(i32, String)>) {
    let value = |t: &RawTag| t.value.trim().parse::<f64>().map_or_else(|_| t.value.clone(), |v| v.to_string());
    (r.key.clone(), r.tags.iter().map(|t| (t.code, value(t))).collect())
}

fn session() -> (Session, Handle) {
    let mut s = Session::new();
    let line = EntityKind::Line(Line { a: Vec3::new(0.0, 0.0, 0.0), b: Vec3::new(10.0, 0.0, 0.0) });
    let common = Common { xrecords: vec![record()], ..Common::default() };
    let h = s.doc_mut().unwrap().add(&Space::Model, common, line).unwrap();
    (s, h)
}

fn model(s: &Session) -> Vec<Entity> {
    s.doc().unwrap().model.iter().map(|e| (**e).clone()).collect()
}

fn assert_all_carry(ents: &[Entity], count: usize, what: &str) {
    assert_eq!(ents.len(), count, "{what}: object count");
    for e in ents {
        assert_eq!(e.common.xrecords.iter().map(values).collect::<Vec<_>>(), vec![values(&record())], "{what}");
    }
}

#[test]
fn copies_carry_extension_records() {
    for (command, params, count) in [
        ("copy", json!({ "delta": [0, 5] }), 2),
        ("mirror", json!({ "p1": [0, 1], "p2": [1, 1] }), 2),
        ("arrayrect", json!({ "rows": 2, "cols": 2, "rowSpacing": 5, "colSpacing": 20, "associative": false }), 4),
    ] {
        let (mut s, h) = session();
        let mut params = params;
        params["handles"] = json!([h.hex()]);
        s.execute(command, &params).unwrap();
        assert_all_carry(&model(&s), count, command);
    }
}

#[test]
fn blocks_and_the_clipboard_carry_extension_records() {
    let (mut s, h) = session();
    s.execute("block", &json!({ "name": "P", "base": [0, 0], "handles": [h.hex()], "keep": "delete" })).unwrap();
    s.execute("insert", &json!({ "name": "P", "at": [0, 0], "explode": true })).unwrap();
    assert_all_carry(&model(&s), 1, "insert exploded");
    s.execute("insert", &json!({ "name": "P", "at": [0, 20] })).unwrap();
    let reference = model(&s).last().unwrap().handle;
    s.execute("explode", &json!({ "handles": [reference.hex()] })).unwrap();
    assert_all_carry(&model(&s), 2, "explode");

    let handles: Vec<String> = model(&s).iter().map(|e| e.handle.hex()).collect();
    s.execute("copyclip", &json!({ "handles": handles })).unwrap();
    s.execute("pasteclip", &json!({ "at": [50, 0] })).unwrap();
    assert_all_carry(&model(&s), 4, "paste");
}

#[test]
fn dxf_and_dwg_keep_extension_records() {
    for name in ["a.dxf", "a.dwg"] {
        let (s, _) = session();
        let first = draftcraft_io::write(s.doc().unwrap(), name).unwrap();
        let once = draftcraft_io::read(&first, name).unwrap();
        let ents: Vec<Entity> = once.model.iter().map(|e| (**e).clone()).collect();
        assert_all_carry(&ents, 1, name);
        // And again, from a file that already holds the records.
        let second = draftcraft_io::write(&once, name).unwrap();
        let twice = draftcraft_io::read(&second, name).unwrap();
        let ents: Vec<Entity> = twice.model.iter().map(|e| (**e).clone()).collect();
        assert_all_carry(&ents, 1, name);
    }
}

#[cfg(feature = "solids")]
#[test]
fn a_solid_keeps_extension_records() {
    for name in ["s.dxf", "s.dwg"] {
        let mut s = Session::new();
        s.execute("box", &json!({ "corner1": [0, 0, 0], "corner2": [10, 10], "height": 5 })).unwrap();
        let mut d = s.doc().unwrap().clone();
        let mut e = d.model.iter().next().map(|e| (**e).clone()).unwrap();
        e.common.xrecords = vec![record()];
        d.modify_entity(e.handle, |x| x.common = e.common.clone()).unwrap();
        let bytes = draftcraft_io::write(&d, name).unwrap();
        let again = draftcraft_io::read(&bytes, name).unwrap();
        let ents: Vec<Entity> = again.model.iter().map(|e| (**e).clone()).collect();
        assert!(matches!(ents.first().map(|e| &e.kind), Some(EntityKind::Solid3d(_))), "{name}");
        assert_all_carry(&ents, 1, name);
    }
}
