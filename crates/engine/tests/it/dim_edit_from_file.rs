//! Dimensions read from a DXF or DWG file (they carry their `*D` block, often override text such
//! as `\A1;<>`,) take every kind of value edit the same as new ones, and open in the in-place
//! editor as new ones do.

use std::sync::Arc;

use draftcraft_engine::Session;
use draftcraft_engine::doc::{Dimension, Drawing, EntityKind, Handle, Space};
use draftcraft_engine::geom::{Bounds2, Mat3, Vec2, Vec3};
use draftcraft_engine::grips::GripMode;
use draftcraft_engine::{EditorKind, Input};
use serde_json::json;

/// A session whose one dimension came back from a file of `format`, drawn from its block.
fn from_file(format: &str, text: &str) -> (Session, Handle) {
    let mut s = Session::new();
    let r = s.execute("dimlinear", &json!({ "p1": [0, 0], "p2": [100, 0], "at": [50, 20], "text": text })).unwrap();
    let h = Handle::parse_hex(r["handle"].as_str().unwrap()).unwrap();
    let d = draftcraft_io::read(&draftcraft_io::write(s.doc().unwrap(), format!("a.{format}")).unwrap(), format!("a.{format}")).unwrap();
    let mut r = Session::empty();
    r.open_drawing(d, "from file", None);
    let h = r.doc().unwrap().model.iter().find(|e| matches!(e.kind, EntityKind::Dimension(_))).map(|e| e.handle).unwrap_or(h);
    (r, h)
}

fn dim(s: &Session, h: Handle) -> Dimension {
    match s.doc().unwrap().entity(h).map(|e| e.kind.clone()) {
        Some(EntityKind::Dimension(d)) => d,
        other => panic!("not a dimension: {other:?}"),
    }
}

fn shown(s: &Session, h: Handle) -> String {
    draftcraft_render::dimension_in(s.doc().unwrap(), &dim(s, h)).value
}

const FORMATS: [&str; 2] = ["dxf", "dwg"];

#[test]
fn text_edits_take_effect_on_a_dimension_from_a_file() {
    for f in FORMATS {
        for text in ["", "<>", "\\A1;<> TYP", "ABC"] {
            let (mut s, h) = from_file(f, text);
            assert!(dim(&s, h).block.is_some(), "{f}: keeps its block");
            // TEXTEDIT (JSON form).
            s.execute("textedit", &json!({ "handle": h.hex(), "text": "NEW" })).unwrap();
            assert!(dim(&s, h).block.is_none(), "{f} {text:?}: redrawn");
            assert_eq!(shown(&s, h), "NEW", "{f} {text:?}");
            // TEXTEDIT typed at the prompt: pick the dimension on its line, then the text.
            let (mut s, h) = from_file(f, text);
            s.script("textedit 20,20\nPROMPTED\n").unwrap();
            assert_eq!(shown(&s, h), "PROMPTED", "{f} {text:?}: {}", s.prompt_text());
            // DIMEDIT New, Properties, DIMEDIT back to the measurement.
            let (mut s, h) = from_file(f, text);
            s.execute("dimedit", &json!({ "handles": [h.hex()], "mode": "new", "text": "X<>Y" })).unwrap();
            assert_eq!(shown(&s, h), "X100.0000Y", "{f} {text:?}");
            s.execute("properties.set", &json!({ "handles": [h.hex()], "textOverride": "PAL" })).unwrap();
            assert_eq!(shown(&s, h), "PAL", "{f} {text:?}");
            s.execute("dimedit", &json!({ "handles": [h.hex()], "mode": "new", "text": "<>" })).unwrap();
            assert_eq!(shown(&s, h), "100.0000", "{f} {text:?}");
        }
    }
}

#[test]
fn moving_a_definition_point_updates_the_value_of_a_dimension_from_a_file() {
    for f in FORMATS {
        let (mut s, h) = from_file(f, "");
        let before = s.grips_of(h).unwrap();
        assert!(before.len() >= 3, "{f}: grips are offered: {before:?}");
        s.grip_edit(h, 1, draftcraft_engine::geom::Vec2::new(150.0, 0.0), GripMode::Stretch).unwrap();
        assert!(dim(&s, h).block.is_none(), "{f}");
        assert_eq!(shown(&s, h), "150.0000", "{f}");
        // STRETCH with a window over the second point.
        let (mut s, h) = from_file(f, "");
        s.execute("stretch", &json!({ "window": [[90, -5], [110, 25]], "from": [100, 0], "to": [120, 0] })).unwrap();
        assert_eq!(shown(&s, h), "120.0000", "{f}: stretch");
        // SCALE changes the measurement of a dimension with no override.
        let (mut s, h) = from_file(f, "");
        s.execute("scale", &json!({ "handles": [h.hex()], "base": [0, 0], "factor": 2 })).unwrap();
        assert_eq!(shown(&s, h), "200.0000", "{f}: scale");
        // MOVE keeps the value.
        let (mut s, h) = from_file(f, "");
        s.execute("move", &json!({ "handles": [h.hex()], "from": [0, 0], "to": [10, 5] })).unwrap();
        assert_eq!(shown(&s, h), "100.0000", "{f}: move");
    }
}

/// TEXTEDIT on a dimension from a file opens the one-line box at its text with its override
/// text, or `<>` for none, as on a new one; Enter with the text unchanged keeps the dimension as
/// read, its block included, and makes no undo step (what the box sends for unchanged text).
#[test]
fn a_dimension_from_a_file_opens_in_the_box_and_an_unchanged_enter_keeps_its_block() {
    for f in FORMATS {
        for (text, contents) in [("", "<>"), ("<>", "<>"), ("\\A1;<> TYP", "\\A1;<> TYP"), ("ABC", "ABC")] {
            let (mut s, h) = from_file(f, text);
            let before = s.doc().unwrap().entity(h).unwrap().clone();
            let undo = s.state().unwrap().undo.len();
            s.cmdline("textedit").unwrap();
            s.input(Input::Point(Vec2::new(20.0, 20.0))).unwrap();
            let ed = s.text_editor().unwrap_or_else(|| panic!("{f} {text:?}: no box: {}", s.prompt_text()));
            assert_eq!(ed.mtext.contents, contents, "{f} {text:?}");
            assert_eq!(ed.kind, EditorKind::Dimension { measured: "100.0000".into() }, "{f} {text:?}");
            // At the text the block draws, covering it.
            let d = s.doc().unwrap();
            let blk = d.block(dim(&s, h).block.as_deref().unwrap()).unwrap();
            let words = blk.entities.iter().find(|e| matches!(e.kind, EntityKind::MText(_)));
            let Some(EntityKind::MText(t)) = words.map(|e| &e.kind) else { panic!("{f} {text:?}: the block has its text") };
            let words = words.unwrap();
            assert!(
                (ed.mtext.insert.xy() - t.insert.xy()).len() < 2.0 * ed.mtext.height,
                "{f} {text:?}: box at {:?}, text at {:?}",
                ed.mtext.insert,
                t.insert
            );
            assert_eq!(ed.extents, Some(draftcraft_engine::doc::entity_bounds(d, words, 1)), "{f} {text:?}: the box covers the block's text");
            s.input(Input::Enter).unwrap();
            s.cancel();
            assert_eq!(s.doc().unwrap().entity(h).unwrap(), &before, "{f} {text:?}: kept as read");
            assert_eq!(s.state().unwrap().undo.len(), undo, "{f} {text:?}: no undo step");
        }
    }
}

/// The extents of what the renderer draws for `h` in model space.
fn drawn(d: &Drawing, h: Handle) -> Bounds2 {
    let list = draftcraft_engine::render::build(d, &Space::Model, &Default::default());
    let mut b = Bounds2::EMPTY;
    for p in list.prims.iter().filter(|p| p.handle == h) {
        for q in list.points(p) {
            b.add(*q);
        }
    }
    assert!(!b.is_empty(), "drawn");
    b
}

fn near(a: Bounds2, b: Bounds2, what: &str) {
    let d = [a.min.x - b.min.x, a.min.y - b.min.y, a.max.x - b.max.x, a.max.y - b.max.y];
    assert!(d.iter().all(|v| v.abs() < 0.5), "{what}: drawn at {a:?}, was at {b:?}");
}

/// A dimension moved by an older AutoCAD keeps its `*D` block where it was measured and the move
/// in its insertion point (DXF group 12), and is drawn translated by it. Its text edited, it is
/// drawn from its definition points where it was, and saved as DXF and as DWG and opened again it
/// is still there: the regenerated block carries no offset (no group 12 is written for it).
#[test]
fn a_dimension_moved_by_its_group_12_stays_where_it_is_drawn_when_its_text_changes() {
    let (s, h) = from_file("dxf", "");
    let mut d: Drawing = s.doc().unwrap().clone();
    // As an older AutoCAD leaves it: the block's contents 150 right and 80 up, the offset back.
    let name = dim(&s, h).block.unwrap();
    let mut blk = (**d.block(&name).unwrap()).clone();
    let off = Mat3::translate(Vec2::new(150.0, 80.0));
    for be in blk.entities.iter().map(|e| e.handle).collect::<Vec<_>>() {
        blk.entities.modify(be, |e| e.transform(&off));
    }
    d.blocks.insert(name.clone(), Arc::new(blk));
    d.modify_entity(h, |e| {
        if let EntityKind::Dimension(dm) = &mut e.kind {
            dm.insertion_point = Vec3::new(-150.0, -80.0, 0.0);
        }
    })
    .unwrap();
    let dxf = draftcraft_io::write(&d, "moved.dxf").unwrap();
    // The DIMENSION's own groups carry the offset as group 12.
    let text = String::from_utf8_lossy(&dxf);
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let pairs: Vec<(&str, &str)> = lines.chunks(2).filter_map(|c| Some((*c.first()?, *c.get(1)?))).collect();
    let at = pairs.iter().position(|p| *p == ("0", "DIMENSION")).expect("a DIMENSION");
    let mut own = pairs.iter().skip(at + 1).take_while(|(c, _)| *c != "0");
    assert!(own.any(|(c, v)| *c == "12" && v.parse::<f64>() == Ok(-150.0)), "the file has the offset in group 12");
    let read = draftcraft_io::read(&dxf, "moved.dxf").unwrap();
    let EntityKind::Dimension(dm) = &read.entity(h).unwrap().kind else { panic!("not a dimension") };
    assert_eq!(dm.insertion_point, Vec3::new(-150.0, -80.0, 0.0));
    let mut s = Session::empty();
    s.open_drawing(read, "moved", None);
    let was = drawn(s.doc().unwrap(), h);
    assert!(was.min.x > -10.0 && was.max.x < 110.0 && was.min.y > -10.0 && was.max.y < 40.0, "drawn at its definition points: {was:?}");

    // The box opens over the text as drawn (the block's, moved by the offset), and its new text
    // goes back as the box sends it.
    s.cmdline("textedit").unwrap();
    s.input(Input::Point(Vec2::new(20.0, 20.0))).unwrap();
    let ed = s.text_editor().unwrap_or_else(|| panic!("no box: {}", s.prompt_text()));
    let words = ed.extents.expect("the drawn text's extents");
    assert!(was.contains_box(&words) && words.min.y > 15.0, "box over {words:?}, the dimension drawn at {was:?}");
    s.input(Input::Text("NEW".into())).unwrap();
    s.cancel();
    assert_eq!(shown(&s, h), "NEW");
    near(drawn(s.doc().unwrap(), h), was, "edited");
    for f in FORMATS {
        let name = format!("edited.{f}");
        let back = draftcraft_io::read(&draftcraft_io::write(s.doc().unwrap(), &name).unwrap(), &name).unwrap();
        let EntityKind::Dimension(dm) = &back.entity(h).unwrap().kind else { panic!("{f}: not a dimension") };
        assert_eq!(dm.insertion_point, Vec3::ZERO, "{f}: no offset for the regenerated block");
        assert!(dm.block.is_some(), "{f}: saved with its block");
        assert_eq!(draftcraft_engine::render::dimension_in(&back, dm).value, "NEW", "{f}");
        near(drawn(&back, h), was, f);
    }
}
