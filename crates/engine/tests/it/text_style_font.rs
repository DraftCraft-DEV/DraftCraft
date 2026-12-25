//! STYLE's font: a dimension read from a file, drawn from its `*D` block, is drawn again when the
//! text style its dimension style uses changes; setting a style current changes nothing.

use draftcraft_engine::Session;
use draftcraft_engine::doc::EntityKind;
use serde_json::json;

/// A session whose one dimension came back from a DXF file, with its `*D` block.
fn from_file() -> Session {
    let mut s = Session::new();
    s.execute("dimlinear", &json!({ "p1": [0, 0], "p2": [100, 0], "at": [50, 20] })).unwrap();
    let d = draftcraft_io::read(&draftcraft_io::write(s.doc().unwrap(), "a.dxf").unwrap(), "a.dxf").unwrap();
    let mut r = Session::empty();
    r.open_drawing(d, "from file", None);
    r
}

/// Whether each dimension is drawn from its block, and the text style of the first one's style.
fn drawn_from_blocks(s: &Session) -> (Vec<bool>, String) {
    let d = s.doc().unwrap();
    let dims: Vec<_> = d
        .model
        .iter()
        .filter_map(|e| match &e.kind {
            EntityKind::Dimension(dm) => Some(dm.clone()),
            _ => None,
        })
        .collect();
    let style = dims.first().and_then(|dm| d.dim_styles.iter().find(|ds| ds.name.eq_ignore_ascii_case(&dm.style))).map(|ds| ds.text_style.clone());
    (dims.iter().map(|dm| dm.block.is_some()).collect(), style.unwrap_or_default())
}

#[test]
fn a_new_font_redraws_the_dimensions_that_use_the_style() {
    let mut s = from_file();
    let (blocks, text_style) = drawn_from_blocks(&s);
    assert_eq!(blocks, [true], "drawn from its block");
    // Setting the style current, and changing another style, keep the block.
    s.execute("style", &json!({ "name": text_style })).unwrap();
    s.execute("style", &json!({ "name": "Notes", "font": "romans.shx", "current": false })).unwrap();
    assert_eq!(drawn_from_blocks(&s).0, [true]);
    s.execute("style", &json!({ "name": text_style, "font": "romans.shx", "current": false })).unwrap();
    assert_eq!(drawn_from_blocks(&s).0, [false], "drawn again from its definition points");
    assert_eq!(s.doc().unwrap().text_style(&text_style).map(|t| t.font.as_str()), Some("romans.shx"));
}

#[test]
fn a_dimension_that_overrides_its_text_style_follows_that_style() {
    let mut s = from_file();
    let (_, text_style) = drawn_from_blocks(&s);
    s.execute("style", &json!({ "name": "Notes", "font": "txt.shx", "current": false })).unwrap();
    // The dimension's own DIMTXSTY override names Notes.
    let d = s.doc_mut().unwrap();
    let dim = d.model.iter().find(|e| matches!(e.kind, EntityKind::Dimension(_))).unwrap().handle;
    d.model.modify(dim, |e| {
        if let EntityKind::Dimension(dm) = &mut e.kind {
            dm.overrides.insert("textStyle".into(), json!("Notes"));
        }
    });
    // Its dimension style's text style is not the one it draws with: no redraw.
    s.execute("style", &json!({ "name": text_style, "font": "romans.shx", "current": false })).unwrap();
    assert_eq!(drawn_from_blocks(&s).0, [true], "the style it overrides changed");
    s.execute("style", &json!({ "name": "Notes", "font": "romans.shx", "current": false })).unwrap();
    assert_eq!(drawn_from_blocks(&s).0, [false], "the style it uses changed");
}
