//! Dimension styles and units reach the dimensions: a style or units change redraws dimensions
//! read from a file (they keep their DWG/DXF `*D` block until regenerated), fractional precision
//! survives a switch from decimal, and a style can be assigned (UPDATE, -DIMSTYLE Apply).

use draftcraft_engine::doc::{Drawing, EntityKind, Handle};
use draftcraft_engine::{Input, Session};
use serde_json::json;

/// 10 7/16 in: in sixteenths it is exact; in quarters it rounds to 10 1/2.
const LENGTH: f64 = 10.4375;

fn dim(s: &mut Session) -> Handle {
    let r = s.execute("dimlinear", &json!({ "p1": [0, 0], "p2": [LENGTH, 0], "at": [5, 2] })).unwrap();
    Handle::parse_hex(r["handle"].as_str().unwrap()).unwrap()
}

/// The drawing saved as DXF and opened again: its dimensions now carry their `*D` blocks.
fn reopened(s: &Session) -> Session {
    let bytes = draftcraft_io::write_dxf(s.doc().unwrap());
    let d = draftcraft_io::read_dxf(bytes.as_bytes()).unwrap();
    let mut r = Session::empty();
    r.open_drawing(d, "reopened", None);
    r
}

fn dimension(s: &Session, h: Handle) -> draftcraft_engine::doc::Dimension {
    match s.doc().unwrap().entity(h).map(|e| e.kind.clone()) {
        Some(EntityKind::Dimension(dm)) => dm,
        other => panic!("not a dimension: {other:?}"),
    }
}

/// The text the dimension shows, as it would be drawn from its style.
fn text(s: &Session, h: Handle) -> String {
    draftcraft_render::dimension_in(s.doc().unwrap(), &dimension(s, h)).value
}

/// The text of every MTEXT the saved DXF holds (dimension blocks included).
fn saved_texts(s: &Session) -> Vec<String> {
    let dxf = draftcraft_io::write_dxf(s.doc().unwrap());
    let lines: Vec<&str> = dxf.lines().map(str::trim).collect();
    let mut out = Vec::new();
    for (i, w) in lines.windows(2).enumerate() {
        if w == ["0", "MTEXT"] {
            let rest = lines.get(i + 2..).unwrap_or_default();
            if let Some(p) = rest.chunks(2).take(40).find(|c| c.first() == Some(&"1")) {
                out.push(p.get(1).copied().unwrap_or_default().to_string());
            }
        }
    }
    out
}

#[test]
fn a_style_change_redraws_dimensions_read_from_a_file() {
    let mut s = Session::new();
    let h = dim(&mut s);
    let mut s = reopened(&s);
    assert!(dimension(&s, h).block.is_some(), "a dimension read from a file keeps its block");
    assert_eq!(saved_texts(&s), ["10.4375"]);
    // Fractional with an inch mark, as the Dimension Style Manager sets it.
    s.execute("dimstyle", &json!({ "name": "Standard", "DIMLUNIT": 5, "DIMPOST": "<>\"" })).unwrap();
    assert!(dimension(&s, h).block.is_none(), "the dimension is redrawn from its style");
    assert_eq!(text(&s, h), "10 7/16\"");
    // The saved block keeps the stacked fraction.
    assert_eq!(saved_texts(&s), ["10\\S7/16;\""]);
    // And back to decimal.
    s.execute("dimstyle", &json!({ "name": "Standard", "DIMLUNIT": 2 })).unwrap();
    assert_eq!(text(&s, h), "10.4375\"");
}

#[test]
fn a_units_change_redraws_dimensions_read_from_a_file() {
    let mut s = Session::new();
    let h = dim(&mut s);
    let mut s = reopened(&s);
    // The status bar's format list runs UNITS.
    let r = s.execute("units", &json!({ "lunits": 5 })).unwrap();
    assert!(r["dimStyles"].as_array().unwrap().iter().any(|n| n == "Standard"), "{r}");
    assert!(dimension(&s, h).block.is_none());
    assert_eq!(text(&s, h), "10 7/16");
    s.execute("units", &json!({ "lunits": 4 })).unwrap();
    assert_eq!(text(&s, h), "10 7/16\"");
    s.execute("units", &json!({ "lunits": 2 })).unwrap();
    assert_eq!(text(&s, h), "10.4375");
}

/// Found by driving the app: a DWG or DXF header carries every DIM* variable, and after a units
/// change they still held the old format, so they read as overrides and new dimensions stayed
/// decimal while the style had gone fractional.
#[test]
fn new_dimensions_follow_a_units_change_in_a_drawing_from_a_file() {
    let mut s = Session::new();
    dim(&mut s);
    let mut s = reopened(&s);
    assert_eq!(s.doc().unwrap().header.i64("DIMLUNIT", 0), 2, "the file's header holds DIMLUNIT");
    // An override of the user's own, which a units change leaves alone.
    s.execute("setvar", &json!({ "name": "DIMPOST", "value": "<>\"" })).unwrap();
    s.execute("units", &json!({ "lunits": 5 })).unwrap();
    let d = s.doc().unwrap();
    assert_eq!((d.header.i64("DIMLUNIT", 0), d.header.i64("DIMDEC", 0)), (5, 4));
    assert_eq!(d.header.str("DIMPOST", ""), "<>\"");
    let h = dim(&mut s);
    assert_eq!(text(&s, h), "10 7/16\"");
    s.execute("units", &json!({ "lunits": 2 })).unwrap();
    let h = dim(&mut s);
    assert_eq!(text(&s, h), "10.4375\"");
}

#[test]
fn an_unchanged_style_keeps_the_dimensions_as_the_file_drew_them() {
    let mut s = Session::new();
    let h = dim(&mut s);
    let mut s = reopened(&s);
    let block = dimension(&s, h).block;
    assert!(block.is_some());
    // The manager's OK sends every field, changed or not.
    let st = serde_json::to_value(s.doc().unwrap().dim_style("Standard").unwrap()).unwrap();
    let mut body = st.as_object().unwrap().clone();
    body.insert("current".into(), json!(false));
    s.execute("dimstyle", &serde_json::Value::Object(body)).unwrap();
    assert_eq!(dimension(&s, h).block, block);
    // Another style changing leaves it alone too.
    s.execute("dimstyle", &json!({ "name": "Other", "DIMLUNIT": 4, "current": false })).unwrap();
    assert_eq!(dimension(&s, h).block, block);
}

#[test]
fn dimensions_inside_block_definitions_are_redrawn_too() {
    let mut s = Session::new();
    let h = dim(&mut s);
    s.execute("block", &json!({ "name": "PART", "base": [0, 0], "handles": [h.hex()] })).unwrap();
    // As a DWG gives it: the dimension in the definition drawn by its own `*D` block.
    {
        let d = s.doc_mut().unwrap();
        let b = std::sync::Arc::make_mut(d.blocks.get_mut("PART").unwrap());
        let inner = b.entities.iter().map(|e| e.handle).next().unwrap();
        b.entities.modify(inner, |e| {
            if let EntityKind::Dimension(dm) = &mut e.kind {
                dm.block = Some("*D1".into());
            }
        });
    }
    let inside = |s: &Session| {
        let b = s.doc().unwrap().block("PART").cloned().unwrap();
        b.entities.iter().find_map(|e| match &e.kind {
            EntityKind::Dimension(dm) => Some(dm.clone()),
            _ => None,
        })
    };
    assert!(inside(&s).unwrap().block.is_some());
    s.execute("dimstyle", &json!({ "name": "Standard", "DIMLUNIT": 5 })).unwrap();
    assert!(inside(&s).unwrap().block.is_none());
}

#[test]
fn fractional_inches_in_a_metric_drawing_keep_sixteenths() {
    let mut s = Session::empty();
    s.open_drawing(Drawing::new_metric(), "metric", None);
    s.execute("units", &json!({ "insunits": 1 })).unwrap();
    let h = dim(&mut s);
    // ISO-25: two decimal places, trailing zeros suppressed.
    assert_eq!(text(&s, h), "10.44");
    s.execute("units", &json!({ "lunits": 5 })).unwrap();
    // ISO-25's 2 places would be quarters (10 1/2); it takes the drawing's 1/16 instead.
    assert_eq!(s.doc().unwrap().dim_style("ISO-25").unwrap().decimals, 4);
    assert_eq!(text(&s, h), "10 7/16");
    let h = dim(&mut s);
    assert_eq!(text(&s, h), "10 7/16", "a new dimension too");
    // A style set to architectural on purpose, with its own precision, keeps both.
    s.execute("dimstyle", &json!({ "name": "Arch", "DIMLUNIT": 4, "DIMDEC": 5, "current": false })).unwrap();
    s.execute("units", &json!({ "lunits": 2 })).unwrap();
    let arch = s.doc().unwrap().dim_style("Arch").cloned().unwrap();
    assert_eq!((arch.linear_unit, arch.decimals), (4, 5));
}

#[test]
fn update_assigns_a_style_and_its_overrides() {
    let mut s = Session::new();
    let h = dim(&mut s);
    s.execute("dimstyle", &json!({ "name": "Frac", "DIMLUNIT": 5, "DIMPOST": "<>\"", "current": false })).unwrap();
    s.execute("dimoverride", &json!({ "handles": [h.hex()], "DIMDEC": 1 })).unwrap();
    let mut s = reopened(&s);
    // A named style: the dimension takes it and loses its own overrides.
    let r = s.execute("dimstyle.update", &json!({ "handles": [h.hex()], "name": "frac" })).unwrap();
    assert_eq!((r["updated"].as_i64(), r["style"].as_str()), (Some(1), Some("Frac")));
    let dm = dimension(&s, h);
    assert_eq!(dm.style, "Frac");
    assert!(dm.overrides.is_empty() && dm.block.is_none(), "{:?}", dm.overrides);
    assert_eq!(text(&s, h), "10 7/16\"");
    // The current style comes with the DIM* variables set apart from it.
    s.execute("setvar", &json!({ "name": "DIMPOST", "value": "<> in" })).unwrap();
    s.execute("dimstyle.update", &json!({ "handles": [h.hex()] })).unwrap();
    let dm = dimension(&s, h);
    assert_eq!(dm.style, "Standard");
    assert_eq!(dm.overrides.get("post").and_then(|v| v.as_str()), Some("<> in"));
    assert_eq!(text(&s, h), "10.4375 in");
    assert!(s.execute("dimstyle.update", &json!({ "handles": [h.hex()], "name": "Nope" })).is_err());
}

#[test]
fn dash_dimstyle_saves_restores_lists_and_applies() {
    let mut s = Session::new();
    let h = dim(&mut s);
    // Save: the current settings, overrides included, become a style and current.
    s.execute("setvar", &json!({ "name": "DIMLUNIT", "value": 5 })).unwrap();
    s.execute("-dimstyle", &json!({ "option": "save", "name": "Inch" })).unwrap();
    let d = s.doc().unwrap();
    assert_eq!(d.header.str("DIMSTYLE", ""), "Inch");
    assert_eq!(d.dim_style("Inch").unwrap().linear_unit, 5);
    assert!(d.dim_overrides().is_empty(), "the overrides went into the style");
    // Apply: the selected dimensions take the current style.
    let r = s.execute("-dimstyle", &json!({ "option": "apply", "handles": [h.hex()] })).unwrap();
    assert_eq!(r["updated"].as_i64(), Some(1));
    assert_eq!(text(&s, h), "10 7/16");
    // ?, STatus and Restore.
    let r = s.execute("-dimstyle", &json!({ "option": "?" })).unwrap();
    assert_eq!(r["styles"], json!(["Standard", "Inch"]));
    let r = s.execute("-dimstyle", &json!({ "option": "status" })).unwrap();
    assert_eq!(r["variables"]["DIMLUNIT"], json!(5));
    s.execute("-dimstyle", &json!({ "option": "restore", "name": "standard" })).unwrap();
    assert_eq!(s.doc().unwrap().header.str("DIMSTYLE", ""), "Standard");
    assert!(s.execute("-dimstyle", &json!({ "option": "restore", "name": "Nope" })).is_err());
    assert!(s.execute("-dimstyle", &json!({ "option": "bogus" })).is_err());
}

#[test]
fn dash_dimstyle_at_the_command_line() {
    let mut s = Session::new();
    let h = dim(&mut s);
    s.execute("dimstyle", &json!({ "name": "Frac", "DIMLUNIT": 5, "current": false })).unwrap();
    // Restore by name.
    s.start("-dimstyle").unwrap();
    assert!(s.prompt_text().contains("Enter a dimension style option"), "{}", s.prompt_text());
    s.input(Input::Keyword("Restore".into())).unwrap();
    s.input(Input::Text("Frac".into())).unwrap();
    assert!(s.running.is_none());
    assert_eq!(s.doc().unwrap().header.str("DIMSTYLE", ""), "Frac");
    // Apply to a picked dimension, in one undo step.
    let undo = s.state().unwrap().undo.len();
    s.start("-dimstyle").unwrap();
    s.input(Input::Keyword("Apply".into())).unwrap();
    assert!(s.prompt_text().contains("Select objects"), "{}", s.prompt_text());
    s.input(Input::Pick(vec![h])).unwrap();
    s.input(Input::Enter).unwrap();
    assert!(s.running.is_none());
    assert_eq!(dimension(&s, h).style, "Frac");
    assert_eq!(s.state().unwrap().undo.len(), undo + 1);
    // Restore from a dimension: Enter, then pick it.
    s.execute("dimstyle.current", &json!({ "name": "Standard" })).unwrap();
    s.start("-dimstyle").unwrap();
    s.input(Input::Enter).unwrap();
    s.input(Input::Enter).unwrap();
    s.input(Input::Pick(vec![h])).unwrap();
    assert_eq!(s.doc().unwrap().header.str("DIMSTYLE", ""), "Frac");
    // Save over an existing name asks first; No keeps it.
    s.start("-dimstyle").unwrap();
    s.input(Input::Keyword("Save".into())).unwrap();
    s.input(Input::Text("Standard".into())).unwrap();
    assert!(s.prompt_text().contains("redefine"), "{}", s.prompt_text());
    s.input(Input::Keyword("No".into())).unwrap();
    assert!(s.running.is_none());
    assert_eq!(s.doc().unwrap().dim_style("Standard").unwrap().linear_unit, 2);
}
