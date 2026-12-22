//! TEXTEDIT on a dimension opens the one-line in-place editor at the dimension's text, as a
//! double-click does: its contents are the override text, or `<>` (the measurement) when it has
//! none, and the editor shows what `<>` stands for. The description of the box is ported from
//! storytold/cadcraft#3345 (MIT OR Apache-2.0, "ArtCraft Team and the CADCraft contributors").

use draftcraft_engine::doc::{Dimension, EntityKind, Handle};
use draftcraft_engine::geom::{Bounds2, Vec2};
use draftcraft_engine::{EditorKind, Input, Session, TextEditor};
use serde_json::{Value, json};

fn handle(v: &Value) -> Handle {
    let h = v.get("handle").or_else(|| v.get("handles").and_then(|a| a.get(0))).and_then(Value::as_str).unwrap();
    Handle::parse_hex(h).unwrap()
}

fn dim(s: &Session, h: Handle) -> Dimension {
    match s.doc().unwrap().entity(h).map(|e| e.kind.clone()) {
        Some(EntityKind::Dimension(d)) => d,
        other => panic!("not a dimension: {other:?}"),
    }
}

/// A dimension 100 long whose dimension line is at y = 20.
fn with_dimension() -> (Session, Handle) {
    let mut s = Session::new();
    let r = s.execute("dimlinear", &json!({ "p1": [0, 0], "p2": [100, 0], "at": [50, 20] })).unwrap();
    let h = handle(&r);
    (s, h)
}

/// The editor open on the dimension picked at `at` (TEXTEDIT at its "Select" prompt).
fn pick(s: &mut Session, at: Vec2) -> TextEditor {
    s.input(Input::Point(at)).unwrap();
    s.text_editor().unwrap_or_else(|| panic!("no editor at {at:?}: {}", s.prompt_text()))
}

fn measured(ed: &TextEditor) -> String {
    match &ed.kind {
        EditorKind::Dimension { measured } => measured.clone(),
        k => panic!("not a dimension's editor: {k:?}"),
    }
}

/// The box of the dimension's text strokes as drawn.
fn drawn_text(s: &Session, h: Handle) -> Bounds2 {
    let g = draftcraft_engine::render::dimension_in(s.doc().unwrap(), &dim(s, h));
    let mut b = Bounds2::EMPTY;
    for p in g.text.iter().flatten().chain(g.text_glyphs.iter().flatten().flatten()) {
        b.add(*p);
    }
    assert!(!b.is_empty(), "the dimension draws its text");
    b
}

#[test]
fn a_dimension_opens_one_line_at_its_drawn_text_with_its_value() {
    let (mut s, h) = with_dimension();
    s.cmdline("textedit").unwrap();
    let ed = pick(&mut s, Vec2::new(25.0, 20.0));
    assert_eq!(ed.key, h.hex());
    assert_eq!(measured(&ed), "100.0000", "the value `<>` stands for, as the style writes it");
    assert_eq!(ed.mtext.contents, "<>", "no override: the measurement");
    assert!(s.editing_mtext().is_none(), "one line, not the multiline editor");
    // Middle-centre at the text as drawn, as high as it is drawn, in its style's text style.
    let text = drawn_text(&s, h);
    let g = draftcraft_engine::render::dimension_in(s.doc().unwrap(), &dim(&s, h));
    assert_eq!(ed.mtext.attach, 5);
    assert!((ed.mtext.insert.xy() - text.center()).len() < g.text_height, "box at {:?}, text drawn around {:?}", ed.mtext.insert, text.center());
    assert!((ed.mtext.height - g.text_height).abs() < 1e-9 && g.text_height > 0.0, "{} vs {}", ed.mtext.height, g.text_height);
    assert_eq!(ed.mtext.style, "Standard");
    // The box covers the text as drawn.
    assert_eq!(ed.extents, Some(text));

    // An override opens as it is; `<>` still stands for the value; the box covers the longer text.
    s.input(Input::Text("<> TYP".into())).unwrap();
    assert_eq!(dim(&s, h).text, "<> TYP");
    let ed = pick(&mut s, Vec2::new(25.0, 20.0));
    assert_eq!(ed.mtext.contents, "<> TYP");
    assert_eq!(measured(&ed), "100.0000");
    let longer = drawn_text(&s, h);
    assert_eq!(ed.extents, Some(longer));
    assert!(longer.width() > text.width(), "{longer:?} vs {text:?}");
    // `<>` alone is the measurement again.
    s.input(Input::Text("<>".into())).unwrap();
    assert_eq!(dim(&s, h).text, "");
}

/// TEXTEDIT's Multiple mode opens the box on each dimension picked in turn, and on the one
/// selected first (the shortcut menu's Edit Text).
#[test]
fn each_picked_dimension_and_one_selected_first_open_their_own_box() {
    let (mut s, first) = with_dimension();
    let second = handle(&s.execute("dimlinear", &json!({ "p1": [0, 50], "p2": [30, 50], "at": [15, 70] })).unwrap());
    s.cmdline("textedit").unwrap();
    let ed = pick(&mut s, Vec2::new(25.0, 20.0));
    assert_eq!((ed.key.as_str(), measured(&ed).as_str()), (first.hex().as_str(), "100.0000"));
    // Kept as it was: back to picking, no box.
    s.input(Input::Enter).unwrap();
    assert!(s.text_editor().is_none());
    assert!(s.prompt_text().contains("Select an annotation object"), "Multiple mode goes on: {}", s.prompt_text());
    let ed = pick(&mut s, Vec2::new(5.0, 70.0));
    assert_eq!((ed.key.as_str(), measured(&ed).as_str(), ed.mtext.contents.as_str()), (second.hex().as_str(), "30.0000", "<>"));
    s.input(Input::Text("X".into())).unwrap();
    assert_eq!((dim(&s, first).text.as_str(), dim(&s, second).text.as_str()), ("", "X"));
    s.cancel();

    s.set_selection(vec![second]);
    s.cmdline("textedit").unwrap();
    let ed = s.text_editor().expect("the dimension selected first opens at once");
    assert_eq!((ed.key, ed.mtext.contents), (second.hex(), "X".to_string()));
    assert_eq!(measured(&s.text_editor().unwrap()), "30.0000");
}

/// Programmatic calls never open dialogs: TEXTEDIT through `execute` changes the text at once
/// and leaves nothing for the in-place editor.
#[test]
fn textedit_through_execute_opens_no_editor() {
    let (mut s, h) = with_dimension();
    s.execute("textedit", &json!({ "handle": h.hex(), "text": "SCRIPTED" })).unwrap();
    assert!(s.running.is_none());
    assert!(s.text_editor().is_none());
    assert_eq!(dim(&s, h).text, "SCRIPTED");
}

/// Text the editor would cut short (past its 100,000 characters) is asked for at the command
/// line instead: OK in the box would have saved what it kept of it.
#[test]
fn text_too_long_for_the_editor_is_asked_for_at_the_command_line() {
    let long = "x".repeat(100_001);
    let (mut s, h) = with_dimension();
    s.execute("textedit", &json!({ "handle": h.hex(), "text": long })).unwrap();
    // Its first line runs from y = 200 down to 197.5.
    let r = s.execute("mtext", &json!({ "at": [0, 200], "text": long, "width": 50, "height": 2.5 })).unwrap();
    let m = handle(&r);
    for (at, what) in [(Vec2::new(25.0, 20.0), "dimension"), (Vec2::new(1.0, 199.0), "mtext")] {
        let said = s.log.len();
        s.cmdline("textedit").unwrap();
        s.input(Input::Point(at)).unwrap();
        assert!(s.text_editor().is_none() && s.editing_mtext().is_none(), "{what}: no box");
        assert!(s.prompt_text().contains("Enter new text"), "{what}: {}", s.prompt_text());
        assert!(s.log.iter().skip(said).any(|l| l.contains("too long for the editor")), "{what}: says why");
        s.input(Input::Text("SHORT".into())).unwrap();
        s.cancel();
    }
    assert_eq!(dim(&s, h).text, "SHORT");
    let Some(EntityKind::MText(t)) = s.doc().unwrap().entity(m).map(|e| e.kind.clone()) else { panic!("not an mtext") };
    assert_eq!(t.contents, "SHORT");
}
