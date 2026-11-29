//! TEXTEDIT edits text in place (cat-tax's feedback on 2.2.3): the in-place editor opens on
//! multiline text, a multileader's text and single-line text, and what it sends back replaces
//! the text.

use draftcraft_engine::doc::{EntityKind, Handle};
use draftcraft_engine::{Input, Session};
use serde_json::json;

fn handle(v: &serde_json::Value) -> Handle {
    let h = v.get("handle").or_else(|| v.get("handles").and_then(|a| a.get(0))).and_then(|h| h.as_str()).unwrap();
    Handle::parse_hex(h).unwrap()
}

#[test]
fn a_multileader_text_is_edited_in_place() {
    let mut s = Session::new();
    let r = s.execute("mleader", &json!({"points": [[0, 0], [10, 5]], "text": "OLD"})).unwrap();
    let h = handle(&r);
    // Selected first, as the shortcut menu's Edit Text and a double-click do.
    s.set_selection(vec![h]);
    s.cmdline("textedit").unwrap();
    let m = s.editing_mtext().expect("the in-place editor is open on the multileader's text");
    assert_eq!(m.contents, "OLD");
    assert!(!s.editing_single_line());
    s.input(Input::Text("NEW\nLINE".into())).unwrap();
    let EntityKind::MLeader(ml) = &s.doc().unwrap().entity(h).unwrap().kind else { panic!("not a multileader") };
    assert_eq!(ml.text.as_ref().unwrap().contents, "NEW\\PLINE");
}

#[test]
fn single_line_text_opens_a_single_line_editor() {
    let mut s = Session::new();
    let r = s.execute("text", &json!({"at": [0, 0], "height": 2.5, "text": "Room"})).unwrap();
    let h = handle(&r);
    s.cmdline("textedit").unwrap();
    // Picked at the prompt, on the text's insertion point.
    s.input(Input::Point(draftcraft_engine::geom::Vec2::new(0.2, 0.5))).unwrap();
    assert!(s.editing_single_line());
    assert_eq!(s.editing_mtext().unwrap().contents, "Room");
    s.input(Input::Text("Kitchen".into())).unwrap();
    let EntityKind::Text(t) = &s.doc().unwrap().entity(h).unwrap().kind else { panic!("not a text") };
    assert_eq!(t.value, "Kitchen");
}
