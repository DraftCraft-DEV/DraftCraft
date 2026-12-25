//! The in-place editor's Text Editor tab sets the multiline text's justification, line spacing,
//! columns, background mask, text style, height and annotative as an object (DXF 71, 44/73,
//! 75…, 90/63/45, 7, 40): MTEXT takes them on the new text, TEXTEDIT on the one it edits, and
//! hostile values are kept in range.

use draftcraft_engine::doc::{EntityKind, MText, MTextBackground, MTextColumnType, MTextColumns};
use draftcraft_engine::geom::Vec2;
use draftcraft_engine::{Input, Session, TextProps};

fn only_mtext(s: &Session) -> (MText, bool) {
    let d = s.doc().unwrap();
    d.model
        .iter()
        .find_map(|e| match &e.kind {
            EntityKind::MText(m) => Some((m.clone(), draftcraft_engine::doc::is_annotative(e))),
            _ => None,
        })
        .expect("an MTEXT")
}

fn props(m: &MText) -> TextProps {
    TextProps {
        attach: 5,
        line_spacing: 1.5,
        line_spacing_exact: true,
        columns: Some(MTextColumns {
            kind: MTextColumnType::Static,
            count: 2,
            gutter: 1.0,
            height: 10.0,
            auto_height: false,
            heights: Vec::new(),
            flow_reversed: false,
        }),
        background: Some(MTextBackground { mask: 3, color: None, scale: 1.5 }),
        annotative: Some(true),
        ..TextProps::of(m)
    }
}

#[test]
fn mtext_takes_the_editors_object_properties() {
    let mut s = Session::new();
    s.start("mtext").unwrap();
    assert!(!s.set_text_props(&TextProps::of(&blank())), "no box yet");
    s.input(Input::Point(Vec2::new(0.0, 10.0))).unwrap();
    s.input(Input::Point(Vec2::new(20.0, 0.0))).unwrap();
    let m = s.editing_mtext().unwrap();
    assert!(s.set_text_props(&props(&m)));
    // The box shows them while the text is typed; Middle Center sits in the middle of the box
    // that was picked.
    let e = s.editing_mtext().unwrap();
    assert_eq!(e.attach, 5);
    assert!((e.insert.x - 10.0).abs() < 1e-9 && (e.insert.y - 5.0).abs() < 1e-9, "{:?}", e.insert);
    s.input(Input::Text("hello\\Pworld".into())).unwrap();
    s.input(Input::Enter).unwrap();
    let (m, anno) = only_mtext(&s);
    assert_eq!(m.attach, 5);
    assert!((m.line_spacing - 1.5).abs() < 1e-12 && m.line_spacing_exact);
    assert_eq!(m.columns.as_ref().map(|c| c.count), Some(2));
    assert_eq!(m.background.as_ref().map(|b| b.mask), Some(3));
    assert!(anno, "made annotative");
}

#[test]
fn textedit_sets_them_on_the_text_it_edits_and_undo_takes_them_back() {
    let mut s = Session::new();
    s.execute("mtext", &serde_json::json!({ "at": [0, 0], "text": "one", "height": 2.5, "width": 20 })).unwrap();
    s.start("textedit").unwrap();
    s.input(Input::Point(Vec2::new(1.0, -1.0))).unwrap();
    let m = s.text_editor().expect("an editor").mtext;
    let mut p = props(&m);
    p.annotative = None;
    // Hostile values are kept in range.
    p.line_spacing = f64::NAN;
    p.attach = 200;
    p.height = -3.0;
    p.background = Some(MTextBackground { mask: 0xFF, color: None, scale: 99.0 });
    assert!(s.set_text_props(&p));
    // Unchanged text with new properties: the editor answers with the text.
    s.input(Input::Text("one".into())).unwrap();
    let (m2, anno) = only_mtext(&s);
    assert_eq!(m2.attach, 9);
    assert!((m2.height - 2.5).abs() < 1e-12);
    assert!((m2.line_spacing - m.line_spacing).abs() < 1e-12);
    assert_eq!(m2.background.as_ref().map(|b| (b.mask, b.scale)), Some((0x13, 5.0)));
    assert!(!anno);
    s.input(Input::Keyword("Undo".into())).unwrap();
    let (m3, _) = only_mtext(&s);
    assert_eq!(m3.attach, m.attach);
    assert!(m3.background.is_none());
}

fn blank() -> MText {
    MText {
        insert: draftcraft_engine::geom::Vec3::new(0.0, 0.0, 0.0),
        height: 2.5,
        width: 10.0,
        attach: 1,
        rotation: 0.0,
        style: "Standard".into(),
        contents: String::new(),
        line_spacing: 1.0,
        line_spacing_exact: false,
        columns: None,
        background: None,
    }
}
