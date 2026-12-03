//! CETRANSPARENCY (the Properties palette's Transparency with nothing selected) applies to new
//! objects and is saved with them.
#![allow(clippy::unwrap_used)]

use draftcraft_doc::Transparency;
use draftcraft_engine::Session;
use serde_json::json;

fn last_transparency(s: &Session) -> Transparency {
    s.doc().unwrap().model.last().unwrap().common.transparency
}

#[test]
fn new_objects_get_the_current_transparency() {
    let mut s = Session::new();
    s.execute("line", &json!({ "points": [[0, 0], [10, 10]] })).unwrap();
    assert_eq!(last_transparency(&s), Transparency::ByLayer, "default");

    s.execute("setvar", &json!({ "name": "CETRANSPARENCY", "value": "50" })).unwrap();
    s.execute("line", &json!({ "points": [[0, 0], [10, 0]] })).unwrap();
    assert_eq!(last_transparency(&s), Transparency::Percent(50));

    s.execute("setvar", &json!({ "name": "CETRANSPARENCY", "value": "byblock" })).unwrap();
    s.execute("circle", &json!({ "center": [0, 0], "radius": 3 })).unwrap();
    assert_eq!(last_transparency(&s), Transparency::ByBlock);

    assert!(s.execute("setvar", &json!({ "name": "CETRANSPARENCY", "value": "95" })).is_err());
    assert!(s.execute("setvar", &json!({ "name": "CETRANSPARENCY", "value": "glass" })).is_err());

    // Saved with the object (both DXF and DWG).
    s.execute("setvar", &json!({ "name": "CETRANSPARENCY", "value": 30 })).unwrap();
    s.execute("line", &json!({ "points": [[0, 0], [0, 10]] })).unwrap();
    let h = s.doc().unwrap().model.last().unwrap().handle;
    for name in ["t.dxf", "t.dwg"] {
        let bytes = draftcraft_io::write(s.doc().unwrap(), name).unwrap();
        let back = draftcraft_io::read(&bytes, name).unwrap();
        assert_eq!(back.entity(h).unwrap().common.transparency, Transparency::Percent(30), "{name}");
    }
}

#[test]
fn typed_cetransparency_stores_the_value_and_stamps_new_objects() {
    let mut s = Session::new();
    assert!(draftcraft_engine::sysvars::known_names().iter().any(|n| n == "CETRANSPARENCY"));
    s.cmdline("CETRANSPARENCY").unwrap();
    assert!(s.prompt_text().contains("Enter new value for CETRANSPARENCY"), "{}", s.prompt_text());
    assert!(s.prompt_text().to_ascii_uppercase().contains("BYLAYER"), "{}", s.prompt_text());
    s.cmdline("50").unwrap();
    assert!(s.running.is_none(), "{}", s.prompt_text());
    assert_eq!(draftcraft_engine::sysvars::get(&s, "CETRANSPARENCY"), Some(json!(50)));

    s.cmdline("line").unwrap();
    s.cmdline("0,0").unwrap();
    s.cmdline("10,0").unwrap();
    s.cmdline("").unwrap();
    assert!(s.running.is_none(), "{}", s.prompt_text());
    assert_eq!(last_transparency(&s), Transparency::Percent(50));

    s.execute("circle", &json!({ "center": [0, 0], "radius": 3 })).unwrap();
    assert_eq!(last_transparency(&s), Transparency::Percent(50));
    s.execute("arc", &json!({ "center": [0, 0], "radius": 2, "start": 0, "end": 90 })).unwrap();
    assert_eq!(last_transparency(&s), Transparency::Percent(50));
    s.execute("pline", &json!({ "vertices": [[0, 0], [5, 0], [5, 5]] })).unwrap();
    assert_eq!(last_transparency(&s), Transparency::Percent(50));

    s.cmdline("cetransparency").unwrap();
    s.cmdline("byblock").unwrap();
    assert_eq!(draftcraft_engine::sysvars::get(&s, "CETRANSPARENCY"), Some(json!("BYBLOCK")));
    s.execute("line", &json!({ "points": [[1, 1], [2, 2]] })).unwrap();
    assert_eq!(last_transparency(&s), Transparency::ByBlock);
}

#[test]
fn a_bare_number_is_not_an_unknown_command_without_explanation() {
    let mut s = Session::new();
    let err = s.cmdline("50").unwrap_err().to_string();
    assert!(err.contains("unknown command `50`"), "{err}");
    assert!(err.contains("A number is not a command"), "{err}");
    assert!(err.contains("system variable"), "{err}");
    // A typo'd name stays a short unknown-command message.
    let err = s.cmdline("CENTRANSPARENCY").unwrap_err().to_string();
    assert_eq!(err, "unknown command `CENTRANSPARENCY`");
}
