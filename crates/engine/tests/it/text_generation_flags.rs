//! TEXT's own Backwards and Upside down (DXF 71 generation flags): new text and attribute
//! definitions take them from their style, later style changes leave existing text alone, the
//! Properties palette shows and sets them, and DXF keeps them.
//!
//! Ported from storytold/cadcraft@c6016720 (MIT OR Apache-2.0,
//! "ArtCraft Team and the CADCraft contributors"), changed: the palette test reads our
//! `properties` command (we have no `properties::describe`), and an attribute definition keeps
//! its own width factor here.

use draftcraft_engine::Session;
use draftcraft_engine::doc::{EntityKind, Text};
use serde_json::json;

fn texts(s: &Session) -> Vec<Text> {
    s.doc().unwrap().model.iter().filter_map(|e| if let EntityKind::Text(t) = &e.kind { Some(t.clone()) } else { None }).collect()
}

fn handles(s: &Session) -> Vec<String> {
    s.doc().unwrap().model.iter().map(|e| e.handle.hex()).collect()
}

#[test]
fn new_text_takes_its_styles_effects_and_keeps_them() {
    let mut s = Session::new();
    s.execute("style", &json!({ "name": "Mirror", "backwards": true, "upsideDown": true })).unwrap();
    for l in ["TEXT", "0,0", "1", "0", "Typed", ""] {
        s.cmdline(l).unwrap();
    }
    s.execute("text", &json!({ "at": [0, 5], "text": "Json" })).unwrap();
    for t in texts(&s) {
        assert!(t.backwards && t.upside_down, "{}", t.value);
    }
    // The style changing doesn't change text already placed.
    s.execute("style", &json!({ "name": "Mirror", "backwards": false, "upsideDown": false })).unwrap();
    assert!(texts(&s).iter().all(|t| t.backwards && t.upside_down));
    s.execute("text", &json!({ "at": [0, 10], "text": "Plain" })).unwrap();
    let plain = &texts(&s)[2];
    assert!(!plain.backwards && !plain.upside_down);
}

#[test]
fn attribute_definitions_take_the_style_too() {
    let mut s = Session::new();
    s.execute("style", &json!({ "name": "Tag", "backwards": true })).unwrap();
    s.execute("attdef", &json!({ "tag": "NO", "prompt": "Number", "at": [0, 0], "height": 1 })).unwrap();
    let d = s.doc().unwrap();
    let a = d.model.iter().find_map(|e| if let EntityKind::AttDef(a) = &e.kind { Some(a.clone()) } else { None }).unwrap();
    assert!(a.text.backwards && !a.text.upside_down);
}

#[test]
fn the_palette_shows_and_sets_them() {
    let mut s = Session::new();
    s.execute("text", &json!({ "at": [0, 0], "text": "a", "height": 1 })).unwrap();
    s.execute("text", &json!({ "at": [0, 5], "text": "b", "height": 1 })).unwrap();
    let hs = handles(&s);
    s.execute("properties.set", &json!({ "handles": [hs[0]], "backwards": true })).unwrap();
    let r = s.execute("properties", &json!({ "handles": hs })).unwrap();
    let flag = |i: usize, key: &str| r["objects"][i]["geometry"][key].clone();
    assert_eq!((flag(0, "backwards"), flag(1, "backwards")), (json!(true), json!(false)));
    assert_eq!((flag(0, "upsideDown"), flag(1, "upsideDown")), (json!(false), json!(false)));
    s.execute("properties.set", &json!({ "handles": hs, "upsideDown": true, "backwards": false })).unwrap();
    assert!(texts(&s).iter().all(|t| t.upside_down && !t.backwards));
}

#[test]
fn dxf_keeps_them() {
    let mut s = Session::new();
    s.execute("text", &json!({ "at": [0, 0], "text": "Plain", "height": 1 })).unwrap();
    s.execute("text", &json!({ "at": [0, 5], "text": "Both", "height": 1 })).unwrap();
    let both = handles(&s)[1].clone();
    s.execute("properties.set", &json!({ "handles": [both], "backwards": true, "upsideDown": true })).unwrap();
    let dxf = draftcraft_io::write_dxf(s.doc().unwrap());
    let back = draftcraft_io::read_dxf(dxf.as_bytes()).unwrap();
    let t: Vec<Text> = back.model.iter().filter_map(|e| if let EntityKind::Text(t) = &e.kind { Some(t.clone()) } else { None }).collect();
    let by = |v: &str| t.iter().find(|x| x.value == v).unwrap().clone();
    assert!(!by("Plain").backwards && !by("Plain").upside_down);
    assert!(by("Both").backwards && by("Both").upside_down);
    // Flags of 0 aren't written; 6 is both. A text's groups run from its value (group 1) to the
    // next entity (group 0).
    let lines: Vec<&str> = dxf.lines().map(str::trim).collect();
    let flags = |v: &str| -> Option<String> {
        let at = lines.iter().position(|l| *l == v).unwrap();
        let mut i = at + 1;
        while i + 1 < lines.len() && lines[i] != "0" {
            if lines[i] == "71" {
                return Some(lines[i + 1].to_string());
            }
            i += 2;
        }
        None
    };
    assert_eq!(flags("Both").as_deref(), Some("6"));
    assert_eq!(flags("Plain"), None);
}
