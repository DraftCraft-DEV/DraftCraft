//! TEXTEDIT edits text in place (cat-tax's feedback on 2.2.3): the in-place editor opens on
//! multiline text, a multileader's text and single-line text, and what it sends back replaces
//! the text.

use draftcraft_engine::doc::{EntityKind, Handle};
use draftcraft_engine::{EditorKind, Input, Session};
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
    assert_eq!(s.text_editor().map(|e| e.kind), Some(EditorKind::MText), "the multiline editor");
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
    let ed = s.text_editor().expect("the in-place editor is open on the text");
    assert_eq!((ed.kind, ed.mtext.contents.as_str()), (EditorKind::Line, "Room"));
    assert!(s.editing_mtext().is_none(), "not the multiline editor");
    s.input(Input::Text("Kitchen".into())).unwrap();
    let EntityKind::Text(t) = &s.doc().unwrap().entity(h).unwrap().kind else { panic!("not a text") };
    assert_eq!(t.value, "Kitchen");
}

/// OK in the in-place editor without a change keeps a multiline text's fields: the editor hands
/// the text back with `\P` line breaks, which is the same text, not a change.
#[test]
fn an_unchanged_multiline_text_keeps_its_fields() {
    let mut s = Session::new();
    let r = s.execute("mtext", &json!({"at": [0, 0], "text": "Layer: %<\\AcVar CLAYER>%\nSecond line"})).unwrap();
    let h = handle(&r);
    assert!(draftcraft_engine::fields::template_of(&s.doc().unwrap().entity(h).unwrap().common).is_some());
    s.set_selection(vec![h]);
    s.cmdline("textedit").unwrap();
    let unchanged = s.editing_mtext().expect("the editor is open").contents;
    assert!(unchanged.contains("\\P"), "{unchanged}");
    s.input(Input::Text(unchanged)).unwrap();
    let e = s.doc().unwrap().entity(h).unwrap().clone();
    assert!(draftcraft_engine::fields::template_of(&e.common).is_some(), "the field is kept");
}

/// TEXTEDIT's Undo option takes back the whole edit: the text and the field codes kept with it.
#[test]
fn undo_takes_back_the_text_and_its_fields() {
    let mut s = Session::new();
    let r = s.execute("text", &json!({"at": [0, 0], "height": 2.5, "text": "Room"})).unwrap();
    let h = handle(&r);
    s.cmdline("textedit").unwrap();
    s.input(Input::Point(draftcraft_engine::geom::Vec2::new(0.2, 0.5))).unwrap();
    s.input(Input::Text("%<\\AcVar CLAYER>%".into())).unwrap();
    let common = s.doc().unwrap().entity(h).unwrap().common.clone();
    assert!(draftcraft_engine::fields::template_of(&common).is_some(), "the new text is a field");
    s.input(Input::Keyword("Undo".into())).unwrap();
    let e = s.doc().unwrap().entity(h).unwrap().clone();
    let EntityKind::Text(t) = &e.kind else { panic!("not a text") };
    assert_eq!(t.value, "Room");
    assert!(draftcraft_engine::fields::template_of(&e.common).is_none(), "its field codes are gone too");
}
