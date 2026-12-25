//! JUSTIFYTEXT keeps the text where it is drawn; SCALETEXT scales its height about a base point;
//! `properties.set` justifies text about the point it is placed by.
//!
//! The JUSTIFYTEXT and SCALETEXT tests are adapted from storytold/cadcraft#3329 (MIT OR
//! Apache-2.0, "ArtCraft Team and the CADCraft contributors").

use draftcraft_doc::{Drawing, EntityKind, HAlign, Handle, MText, Text, VAlign};
use draftcraft_engine::Session;
use draftcraft_geom::{Bounds2, Vec2};
use serde_json::{Value, json};

const ALL: [&str; 15] = ["Left", "Align", "Fit", "Center", "Middle", "Right", "TL", "TC", "TR", "ML", "MC", "MR", "BL", "BC", "BR"];

/// The justification TEXT's option of that name stands for.
fn expect(name: &str) -> (HAlign, VAlign) {
    match name {
        "Left" => (HAlign::Left, VAlign::Baseline),
        "Align" => (HAlign::Aligned, VAlign::Baseline),
        "Fit" => (HAlign::Fit, VAlign::Baseline),
        "Center" => (HAlign::Center, VAlign::Baseline),
        "Middle" => (HAlign::Middle, VAlign::Baseline),
        "Right" => (HAlign::Right, VAlign::Baseline),
        n => {
            let h = match &n[1..] {
                "L" => HAlign::Left,
                "C" => HAlign::Center,
                _ => HAlign::Right,
            };
            let v = match &n[..1] {
                "T" => VAlign::Top,
                "M" => VAlign::Middle,
                _ => VAlign::Bottom,
            };
            (h, v)
        }
    }
}

fn handle(v: &Value) -> Handle {
    let h = v.get("handle").or_else(|| v.get("handles").and_then(|a| a.get(0))).unwrap_or_else(|| panic!("no handle in {v}"));
    Handle::parse_hex(h.as_str().unwrap()).unwrap()
}

fn text_of(s: &Session, h: Handle) -> Text {
    match &s.doc().unwrap().entity(h).unwrap().kind {
        EntityKind::Text(t) => t.clone(),
        EntityKind::AttDef(a) => a.text.clone(),
        k => panic!("not text: {k:?}"),
    }
}

fn mtext_of(s: &Session, h: Handle) -> MText {
    match &s.doc().unwrap().entity(h).unwrap().kind {
        EntityKind::MText(m) => m.clone(),
        k => panic!("not mtext: {k:?}"),
    }
}

/// Every point of what the TEXT draws.
fn ink(d: &Drawing, t: &Text) -> Vec<Vec2> {
    draftcraft_render::place_text_entity(d, t, &t.value).0.strokes.into_iter().flatten().collect()
}

fn mink(d: &Drawing, m: &MText) -> Vec<Vec2> {
    draftcraft_render::layout_mtext_entity(d, m).strokes.into_iter().flatten().collect()
}

fn same(a: &[Vec2], b: &[Vec2], what: &str) {
    assert!(!a.is_empty(), "{what}: draws nothing");
    assert_eq!(a.len(), b.len(), "{what}");
    for (p, q) in a.iter().zip(b) {
        assert!(p.dist(*q) < 1e-6, "{what}: {p:?} moved to {q:?}");
    }
}

fn same_bounds(a: Bounds2, b: Bounds2, what: &str) {
    assert!(!a.is_empty(), "{what}: no bounds");
    assert!(a.min.dist(b.min) < 1e-6 && a.max.dist(b.max) < 1e-6, "{what}: {a:?} became {b:?}");
}

fn session_with_text(p: Value) -> (Session, Handle) {
    let mut s = Session::new();
    let h = handle(&s.execute("text", &p).unwrap());
    (s, h)
}

#[test]
fn justifytext_keeps_text_drawn_where_it_is_for_every_justification() {
    let (mut s, h) = session_with_text(json!({"at": [10, 5], "text": "Hello, World", "height": 2.5, "rotation": 30}));
    s.doc_mut()
        .unwrap()
        .modify_entity(h, |e| {
            if let EntityKind::Text(t) = &mut e.kind {
                t.width_factor = 0.8;
                t.oblique = 0.2;
            }
        })
        .unwrap();
    let before = ink(s.doc().unwrap(), &text_of(&s, h));
    // Round and round through every justification, each from the one before.
    for name in ALL.iter().chain(ALL.iter().rev()) {
        s.execute("justifytext", &json!({"handles": [h.hex()], "justify": name})).unwrap();
        let t = text_of(&s, h);
        same(&before, &ink(s.doc().unwrap(), &t), name);
        let (ha, va) = expect(name);
        assert_eq!((t.halign, t.valign), (ha, if matches!(ha, HAlign::Aligned | HAlign::Fit) { VAlign::Baseline } else { va }), "{name}");
    }
}

/// What JUSTIFYTEXT changes is only the point the text is placed by: the box the text draws in,
/// for TEXT and MTEXT alike, is the same box afterwards.
#[test]
fn justifytext_leaves_the_drawn_bounds_unchanged() {
    let (mut s, h) = session_with_text(json!({"at": [-4, 7], "text": "Bounds stay", "height": 3, "rotation": 20}));
    let m = handle(&s.execute("mtext", &json!({"at": [40, 9], "text": "Bounded note", "height": 2, "rotation": 15, "justify": "MC"})).unwrap());
    let bounds = |s: &Session| {
        let d = s.doc().unwrap();
        let t = text_of(s, h);
        (draftcraft_render::place_text_entity(d, &t, &t.value).1, draftcraft_render::layout_mtext_entity(d, &mtext_of(s, m)).bounds)
    };
    let (text_box, mtext_box) = bounds(&s);
    for name in ALL {
        let r = s.execute("justifytext", &json!({"handles": [h.hex(), m.hex()], "justify": name})).unwrap();
        assert_eq!(r["changed"], 2, "{name}: {r}");
        let (t, mt) = bounds(&s);
        same_bounds(text_box, t, &format!("TEXT {name}"));
        same_bounds(mtext_box, mt, &format!("MTEXT {name}"));
    }
}

/// A TEXT is mirrored by its own flags, not its style's, so a Backwards or Upside-down TEXT in a
/// plain style stays drawn where it is.
#[test]
fn justifytext_keeps_mirrored_text_in_a_plain_style_where_it_is() {
    for (backwards, upside_down) in [(true, false), (false, true), (true, true)] {
        let (mut s, h) = session_with_text(json!({"at": [10, 5], "text": "Mirror", "height": 2.5, "rotation": 15}));
        s.doc_mut()
            .unwrap()
            .modify_entity(h, |e| {
                if let EntityKind::Text(t) = &mut e.kind {
                    t.backwards = backwards;
                    t.upside_down = upside_down;
                }
            })
            .unwrap();
        let before = ink(s.doc().unwrap(), &text_of(&s, h));
        for name in ["Right", "TC", "MR", "BL"] {
            s.execute("justifytext", &json!({"handles": [h.hex()], "justify": name})).unwrap();
            same(&before, &ink(s.doc().unwrap(), &text_of(&s, h)), &format!("{name} backwards={backwards} upside_down={upside_down}"));
        }
    }
}

#[test]
fn justifytext_moves_the_alignment_point_not_the_text() {
    let (mut s, h) = session_with_text(json!({"at": [10, 5], "text": "ABCD", "height": 2}));
    let w = {
        let t = text_of(&s, h);
        draftcraft_render::place_text_entity(s.doc().unwrap(), &t, &t.value).0.width
    };
    let r = s.execute("justifytext", &json!({"handles": [h.hex()], "justify": "TR"})).unwrap();
    assert_eq!(r["changed"], 1);
    let t = text_of(&s, h);
    assert_eq!((t.halign, t.valign), (HAlign::Right, VAlign::Top));
    // Top right: the end of the baseline, a height above it.
    let at = t.justify_point();
    assert!((at.x - (10.0 + w)).abs() < 1e-9 && (at.y - 7.0).abs() < 1e-9, "{at:?}");
}

#[test]
fn justifytext_leaves_fit_text_drawn_as_it_was() {
    let (mut s, h) = session_with_text(json!({"at": [0, 0], "text": "Fit me", "height": 2, "justify": "F"}));
    s.doc_mut()
        .unwrap()
        .modify_entity(h, |e| {
            if let EntityKind::Text(t) = &mut e.kind {
                t.align_pt = Some(draftcraft_geom::Vec3::new(30.0, 40.0, 0.0));
            }
        })
        .unwrap();
    let before = ink(s.doc().unwrap(), &text_of(&s, h));
    for name in ["MC", "Align", "BR", "Fit"] {
        s.execute("justifytext", &json!({"handles": [h.hex()], "justify": name})).unwrap();
        same(&before, &ink(s.doc().unwrap(), &text_of(&s, h)), name);
    }
}

#[test]
fn justifytext_keeps_mtext_where_it_is() {
    let mut s = Session::new();
    let h = handle(&s.execute("mtext", &json!({"at": [4, 9], "text": "Single line note", "height": 2, "rotation": 40})).unwrap());
    let before = mink(s.doc().unwrap(), &mtext_of(&s, h));
    for (name, attach) in [
        ("BR", 9),
        ("MC", 5),
        ("TL", 1),
        ("TR", 3),
        ("BL", 7),
        ("Middle", 5),
        ("Center", 8),
        ("Right", 9),
        ("Left", 7),
        ("TC", 2),
        ("Align", 7),
        ("ML", 4),
        ("Fit", 7),
    ] {
        s.execute("justifytext", &json!({"handles": [h.hex()], "justify": name})).unwrap();
        let m = mtext_of(&s, h);
        assert_eq!(m.attach, attach, "{name}");
        same(&before, &mink(s.doc().unwrap(), &m), name);
    }
}

#[test]
fn justifytext_keeps_wrapped_mtext_lines_where_they_are() {
    let mut s = Session::new();
    let h = handle(&s.execute("mtext", &json!({"at": [0, 0], "text": "one two three four five six seven", "height": 1, "width": 12})).unwrap());
    let before = mink(s.doc().unwrap(), &mtext_of(&s, h));
    // The lines stay left aligned in the left column: nothing but the attachment point changes.
    for name in ["BL", "ML", "TL"] {
        s.execute("justifytext", &json!({"handles": [h.hex()], "justify": name})).unwrap();
        same(&before, &mink(s.doc().unwrap(), &mtext_of(&s, h)), name);
    }
}

/// The block of MTEXT in columns is all its columns and gutters, not one column.
#[test]
fn justifytext_keeps_mtext_in_columns_where_it_is() {
    use draftcraft_doc::{MTextColumnType, MTextColumns};
    let columns = |kind| MTextColumns { kind, count: 2, gutter: 2.0, height: 4.0, auto_height: true, ..MTextColumns::default() };
    for kind in [MTextColumnType::Static, MTextColumnType::Dynamic] {
        let mut s = Session::new();
        // Left-aligned paragraphs, so the lines don't follow the attachment point within a column.
        let text = "\\pql;one two three four five six seven eight nine ten";
        let h = handle(&s.execute("mtext", &json!({"at": [3, 5], "text": text, "height": 1, "width": 10, "rotation": 30})).unwrap());
        s.doc_mut()
            .unwrap()
            .modify_entity(h, |e| {
                if let EntityKind::MText(m) = &mut e.kind {
                    m.columns = Some(columns(kind));
                }
            })
            .unwrap();
        let before = mink(s.doc().unwrap(), &mtext_of(&s, h));
        let m = mtext_of(&s, h);
        let probe = MText { rotation: 0.0, ..m.clone() };
        let block = draftcraft_render::layout_mtext_entity(s.doc().unwrap(), &probe).bounds;
        assert!(block.width() > 1.5 * m.width, "{kind:?}: the text runs into a second column");
        for name in ["TC", "BR", "MC", "TL"] {
            s.execute("justifytext", &json!({"handles": [h.hex()], "justify": name})).unwrap();
            same(&before, &mink(s.doc().unwrap(), &mtext_of(&s, h)), &format!("{kind:?} {name}"));
        }
    }
}

#[test]
fn justifytext_skips_what_it_cannot_justify_and_counts_it() {
    let mut s = Session::new();
    let m = handle(&s.execute("mtext", &json!({"at": [0, 0], "text": "M", "height": 1})).unwrap());
    let line = handle(&s.execute("line", &json!({"points": [[0, 0], [1, 1]]})).unwrap());
    // Fit is bottom left for MTEXT, as in AutoCAD; the line is not text.
    let r = s.execute("justifytext", &json!({"handles": [m.hex(), line.hex()], "justify": "Fit"})).unwrap();
    assert_eq!((r["changed"].clone(), r["ignored"].clone()), (json!(1), json!(1)));
    assert_eq!(mtext_of(&s, m).attach, 7);
    // Existing leaves the justification as it is.
    let r = s.execute("justifytext", &json!({"handles": [m.hex()], "justify": "Existing"})).unwrap();
    assert_eq!(r["changed"], 0);
    assert_eq!(mtext_of(&s, m).attach, 7);
    assert!(s.execute("justifytext", &json!({"handles": [m.hex()], "justify": "Sideways"})).is_err());
    assert!(s.execute("justifytext", &json!({"handles": [m.hex()]})).is_err());
}

#[test]
fn justifytext_leaves_locked_layers_alone() {
    let mut s = Session::new();
    s.execute("layer.new", &json!({"name": "L", "current": true})).unwrap();
    let h = handle(&s.execute("text", &json!({"at": [0, 0], "text": "Locked", "height": 1})).unwrap());
    s.execute("layer.set", &json!({"name": "L", "locked": true})).unwrap();
    assert!(s.doc().unwrap().layer("L").unwrap().locked);
    let before = text_of(&s, h);
    let r = s.execute("justifytext", &json!({"handles": [h.hex()], "justify": "MC"})).unwrap();
    assert_eq!((r["changed"].clone(), r["locked"].clone()), (json!(0), json!(1)));
    assert_eq!(text_of(&s, h), before);
    let r = s.execute("scaletext", &json!({"handles": [h.hex()], "factor": 2})).unwrap();
    assert_eq!((r["changed"].clone(), r["locked"].clone()), (json!(0), json!(1)));
    assert_eq!(text_of(&s, h), before);
}

#[test]
fn justifytext_changes_attribute_definitions_and_block_attributes() {
    let mut s = Session::new();
    s.execute("attdef", &json!({"tag": "T", "default": "ADAPTER 01", "at": [0, 15], "height": 3})).unwrap();
    let def = s.doc().unwrap().model.last().unwrap().handle;
    let before_def = ink(s.doc().unwrap(), &text_of(&s, def));
    s.execute("justifytext", &json!({"handles": [def.hex()], "justify": "MC"})).unwrap();
    let t = text_of(&s, def);
    assert_eq!((t.halign, t.valign), (HAlign::Center, VAlign::Middle));
    same(&before_def, &ink(s.doc().unwrap(), &t), "attdef");

    let handles: Vec<_> = s.doc().unwrap().model.iter().map(|e| e.handle.hex()).collect();
    s.execute("block", &json!({"name": "Eq", "handles": handles, "base": [0, 0], "keep": "delete"})).unwrap();
    let ins = handle(&s.execute("insert", &json!({"name": "Eq", "at": [100, 200], "scale": 2, "rotation": 30})).unwrap());
    let attrib = |s: &Session| match &s.doc().unwrap().entity(ins).unwrap().kind {
        EntityKind::Insert(i) => i.attribs[0].text.clone(),
        k => panic!("{k:?}"),
    };
    let before = ink(s.doc().unwrap(), &attrib(&s));
    let r = s.execute("justifytext", &json!({"handles": [ins.hex()], "justify": "BR"})).unwrap();
    assert_eq!(r["changed"], 1);
    let t = attrib(&s);
    assert_eq!((t.halign, t.valign), (HAlign::Right, VAlign::Bottom));
    same(&before, &ink(s.doc().unwrap(), &t), "attribute");
}

/// A multiline attribute, and a block reference with no attributes, are counted as not changed,
/// so the tally accounts for every object and attribute it was given.
#[test]
fn justifytext_counts_what_a_block_reference_leaves_unchanged() {
    let mut s = Session::new();
    let mh = handle(&s.execute("mtext", &json!({"at": [0, 0], "text": "M", "height": 1})).unwrap());
    let m = mtext_of(&s, mh);
    s.execute("attdef", &json!({"tag": "T", "default": "ONE", "at": [0, 15], "height": 3})).unwrap();
    s.execute("line", &json!({"points": [[0, 0], [1, 1]]})).unwrap();
    let handles: Vec<_> = s.doc().unwrap().model.iter().map(|e| e.handle.hex()).collect();
    s.execute("block", &json!({"name": "Eq", "handles": handles, "base": [0, 0], "keep": "delete"})).unwrap();
    let ins = handle(&s.execute("insert", &json!({"name": "Eq", "at": [100, 200]})).unwrap());
    s.doc_mut()
        .unwrap()
        .modify_entity(ins, |e| {
            if let EntityKind::Insert(i) = &mut e.kind {
                let mut two = i.attribs[0].clone();
                two.multiline = Some(draftcraft_doc::MultilineAttrib { mtext: m, read_as: "M".into() });
                i.attribs.push(two);
            }
        })
        .unwrap();
    let r = s.execute("justifytext", &json!({"handles": [ins.hex()], "justify": "MC"})).unwrap();
    assert_eq!((r["changed"].clone(), r["ignored"].clone()), (json!(1), json!(1)), "{r}");

    let line = handle(&s.execute("line", &json!({"points": [[0, 0], [2, 2]]})).unwrap());
    s.execute("block", &json!({"name": "Bare", "handles": [line.hex()], "base": [0, 0], "keep": "delete"})).unwrap();
    let bare = handle(&s.execute("insert", &json!({"name": "Bare", "at": [0, 0]})).unwrap());
    let r = s.execute("justifytext", &json!({"handles": [bare.hex()], "justify": "MC"})).unwrap();
    assert_eq!((r["changed"].clone(), r["ignored"].clone()), (json!(0), json!(1)), "{r}");
}

#[test]
fn justifytext_at_the_command_line_is_one_undo_step() {
    let (mut s, h) = session_with_text(json!({"at": [10, 5], "text": "Line", "height": 2}));
    let before = text_of(&s, h);
    s.set_selection(vec![h]);
    s.script("JUSTIFYTEXT\nMC\n").unwrap();
    assert!(s.running.is_none(), "{}", s.prompt_text());
    assert_eq!((text_of(&s, h).halign, text_of(&s, h).valign), (HAlign::Center, VAlign::Middle));
    s.undo().unwrap();
    assert_eq!(text_of(&s, h), before);
}

/// The commands are where AutoCAD has them: Modify > Object > Text > Justify and Scale.
#[test]
fn justifytext_and_scaletext_are_in_modify_object_text() {
    for (id, item) in [("justifytext", "Justify"), ("scaletext", "Scale")] {
        let c = draftcraft_engine::find_command(id).unwrap();
        assert_eq!(c.menu, ["Modify", "Object", "Text", item], "{id}");
        assert!(c.interactive.is_some(), "{id}");
    }
}

// ---------------- SCALETEXT ----------------

fn about(p: Vec2, base: Vec2, k: f64) -> Vec2 {
    base + (p - base) * k
}

#[test]
fn scaletext_existing_scales_about_the_alignment_point() {
    let (mut s, h) = session_with_text(json!({"at": [10, 5], "text": "ABCD", "height": 2, "justify": "MC"}));
    let before = ink(s.doc().unwrap(), &text_of(&s, h));
    s.execute("scaletext", &json!({"handles": [h.hex()], "height": 6})).unwrap();
    let t = text_of(&s, h);
    assert_eq!((t.height, t.justify_point()), (6.0, Vec2::new(10.0, 5.0)));
    let want: Vec<_> = before.iter().map(|p| about(*p, Vec2::new(10.0, 5.0), 3.0)).collect();
    same(&want, &ink(s.doc().unwrap(), &t), "existing");
}

#[test]
fn scaletext_named_base_point_stays_put() {
    let (mut s, h) = session_with_text(json!({"at": [10, 5], "text": "ABCD", "height": 2}));
    let t0 = text_of(&s, h);
    let before = ink(s.doc().unwrap(), &t0);
    let w = draftcraft_render::place_text_entity(s.doc().unwrap(), &t0, &t0.value).0.width;
    let centre = Vec2::new(10.0 + w / 2.0, 5.0);
    let r = s.execute("scaletext", &json!({"handles": [h.hex()], "base": "Center", "factor": 2.5})).unwrap();
    assert_eq!(r["changed"], 1);
    let t = text_of(&s, h);
    assert_eq!((t.height, t.halign, t.valign), (5.0, HAlign::Left, VAlign::Baseline), "justification kept");
    let want: Vec<_> = before.iter().map(|p| about(*p, centre, 2.5)).collect();
    same(&want, &ink(s.doc().unwrap(), &t), "centre");
    s.undo().unwrap();
    assert_eq!(text_of(&s, h), t0);
}

#[test]
fn scaletext_match_object_takes_the_height_of_the_picked_text() {
    let mut s = Session::new();
    let a = handle(&s.execute("text", &json!({"at": [0, 0], "text": "A", "height": 1})).unwrap());
    let b = handle(&s.execute("text", &json!({"at": [0, 10], "text": "B", "height": 4})).unwrap());
    let m = handle(&s.execute("mtext", &json!({"at": [0, 20], "text": "C", "height": 0.5})).unwrap());
    s.execute("scaletext", &json!({"handles": [a.hex(), m.hex()], "match": b.hex()})).unwrap();
    assert_eq!(text_of(&s, a).height, 4.0);
    assert_eq!(mtext_of(&s, m).height, 4.0);
    assert_eq!(text_of(&s, b).height, 4.0);
    let line = handle(&s.execute("line", &json!({"points": [[0, 0], [1, 1]]})).unwrap());
    assert!(s.execute("scaletext", &json!({"handles": [a.hex()], "match": line.hex()})).is_err());
}

#[test]
fn scaletext_scales_mtext_about_its_attachment_point_and_keeps_its_wrapping() {
    let mut s = Session::new();
    let h = handle(&s.execute("mtext", &json!({"at": [5, 5], "text": "one two three four", "height": 1, "width": 6})).unwrap());
    let before = mink(s.doc().unwrap(), &mtext_of(&s, h));
    s.execute("scaletext", &json!({"handles": [h.hex()], "base": "TL", "factor": 2})).unwrap();
    let m = mtext_of(&s, h);
    assert_eq!((m.height, m.width, m.insert.x, m.insert.y), (2.0, 12.0, 5.0, 5.0));
    let want: Vec<_> = before.iter().map(|p| about(*p, Vec2::new(5.0, 5.0), 2.0)).collect();
    same(&want, &mink(s.doc().unwrap(), &m), "mtext");
    // About the bottom left corner instead: the corner stays, the insertion point moves up.
    s.execute("scaletext", &json!({"handles": [h.hex()], "base": "BL", "factor": 0.5})).unwrap();
    let m2 = mtext_of(&s, h);
    assert_eq!((m2.height, m2.width), (1.0, 6.0));
    assert!(m2.insert.y < 5.0 && m2.insert.x == 5.0, "{:?}", m2.insert);
}

#[test]
fn scaletext_checks_its_arguments() {
    let (mut s, h) = session_with_text(json!({"at": [0, 0], "text": "A", "height": 1}));
    let hs = json!([h.hex()]);
    assert!(s.execute("scaletext", &json!({"handles": hs})).is_err(), "no size");
    assert!(s.execute("scaletext", &json!({"handles": hs, "height": 2, "factor": 2})).is_err(), "two sizes");
    assert!(s.execute("scaletext", &json!({"handles": hs, "height": 0})).is_err());
    assert!(s.execute("scaletext", &json!({"handles": hs, "factor": -1})).is_err());
    assert!(s.execute("scaletext", &json!({"handles": hs, "factor": "lots"})).is_err());
    assert!(s.execute("scaletext", &json!({"handles": hs, "height": 2, "base": "Fit"})).is_err());
    assert!(s.execute("scaletext", &json!({"handles": hs, "height": 2, "base": "Nowhere"})).is_err());
    assert_eq!(text_of(&s, h).height, 1.0);
}

/// A factor that would take a height past what a number holds changes nothing.
#[test]
fn scaletext_refuses_a_height_that_is_not_finite() {
    let (mut s, h) = session_with_text(json!({"at": [3, 4], "text": "Huge", "height": 1e300}));
    let before = text_of(&s, h);
    let r = s.execute("scaletext", &json!({"handles": [h.hex()], "factor": 1e300})).unwrap();
    assert_eq!((r["changed"].clone(), r["ignored"].clone()), (json!(0), json!(1)), "{r}");
    assert_eq!(text_of(&s, h), before);
}

#[test]
fn scaletext_at_the_command_line_asks_base_then_height() {
    let (mut s, h) = session_with_text(json!({"at": [10, 5], "text": "ABCD", "height": 2}));
    s.set_selection(vec![h]);
    s.script("SCALETEXT\nExisting\n3\n").unwrap();
    assert!(s.running.is_none(), "{}", s.prompt_text());
    assert_eq!(text_of(&s, h).height, 3.0);
    s.set_selection(vec![h]);
    s.script("SCALETEXT\nExisting\nScale factor\n2\n").unwrap();
    assert!(s.running.is_none(), "{}", s.prompt_text());
    assert_eq!(text_of(&s, h).height, 6.0);
}

// ---------------- properties.set justify ----------------

/// The Properties palette's Justify keeps the point the text is placed by, as AutoCAD's does: the
/// text moves around it, whichever justification it had and gets.
#[test]
fn properties_justify_keeps_the_placement_point() {
    let (mut s, h) = session_with_text(json!({"at": [10, 5], "text": "Placed by", "height": 2.5, "rotation": 25}));
    for name in ["MC", "TR", "Center", "Middle", "BL", "Right", "Left", "ML", "BC"] {
        let at = text_of(&s, h).justify_point();
        s.execute("properties.set", &json!({"handles": [h.hex()], "justify": name})).unwrap();
        let t = text_of(&s, h);
        assert_eq!((t.halign, t.valign), expect(name), "{name}");
        assert!(t.justify_point().dist(at) < 1e-12, "{name}: {at:?} became {:?}", t.justify_point());
        assert!(t.justify_point().dist(Vec2::new(10.0, 5.0)) < 1e-9, "{name}");
    }
    // Undo takes each change back in one step.
    s.undo().unwrap();
    assert_eq!((text_of(&s, h).halign, text_of(&s, h).valign), (HAlign::Left, VAlign::Middle));
}

/// Align and Fit start at the point the text is placed by and end where the text as drawn ends:
/// a text made Fit from Left draws exactly as before.
#[test]
fn properties_align_and_fit_take_their_second_point_from_the_drawn_text() {
    for name in ["Fit", "Align"] {
        let (mut s, h) = session_with_text(json!({"at": [2, 3], "text": "Fit to width", "height": 1.5, "rotation": 35}));
        let t0 = text_of(&s, h);
        let before = ink(s.doc().unwrap(), &t0);
        let width = draftcraft_render::place_text_entity(s.doc().unwrap(), &t0, &t0.value).0.width;
        s.execute("properties.set", &json!({"handles": [h.hex()], "justify": name})).unwrap();
        let t = text_of(&s, h);
        assert_eq!((t.halign, t.valign), expect(name), "{name}");
        assert_eq!(t.insert.xy(), Vec2::new(2.0, 3.0), "{name}: the first point stays");
        let end = t.align_pt.unwrap().xy();
        assert!(end.dist(Vec2::polar(Vec2::new(2.0, 3.0), width, 35f64.to_radians())) < 1e-9, "{name}: {end:?}");
        same(&before, &ink(s.doc().unwrap(), &t), name);
        // Between aligned and fit both points stay.
        let other = if name == "Fit" { "Align" } else { "Fit" };
        s.execute("properties.set", &json!({"handles": [h.hex()], "justify": other})).unwrap();
        let t2 = text_of(&s, h);
        assert_eq!((t2.insert, t2.align_pt), (t.insert, t.align_pt), "{name} to {other}");
    }
}

/// MTEXT takes the nine attachments; its insertion point stays and the text moves around it.
#[test]
fn properties_justify_gives_mtext_an_attachment_and_keeps_its_insertion_point() {
    let mut s = Session::new();
    let m = handle(&s.execute("mtext", &json!({"at": [4, 9], "text": "Note", "height": 2})).unwrap());
    for (name, attach) in [("MC", 5), ("BR", 9), ("TC", 2), ("ML", 4), ("tl", 1)] {
        s.execute("properties.set", &json!({"handles": [m.hex()], "justify": name})).unwrap();
        let t = mtext_of(&s, m);
        assert_eq!(t.attach, attach, "{name}");
        assert_eq!((t.insert.x, t.insert.y), (4.0, 9.0), "{name}");
    }
    // TEXT's own justifications are not attachments: the MTEXT keeps its own.
    s.execute("properties.set", &json!({"handles": [m.hex()], "justify": "Fit"})).unwrap();
    assert_eq!(mtext_of(&s, m).attach, 1);
    assert!(s.execute("properties.set", &json!({"handles": [m.hex()], "justify": "Sideways"})).is_err());
    assert!(s.execute("properties.set", &json!({"handles": [m.hex()], "justify": 5})).is_err());
    assert_eq!(mtext_of(&s, m).attach, 1);
}

/// Several texts at once, as the palette sends them, and their style and obliquing with them.
#[test]
fn properties_set_style_justify_and_obliquing_of_several_texts() {
    let mut s = Session::new();
    s.execute("style", &json!({"name": "Notes", "font": "txt"})).unwrap();
    let a = handle(&s.execute("text", &json!({"at": [0, 0], "text": "A", "height": 1, "justify": "TR"})).unwrap());
    let b = handle(&s.execute("text", &json!({"at": [0, 10], "text": "B", "height": 1})).unwrap());
    let r = s.execute("properties.set", &json!({"handles": [a.hex(), b.hex()], "justify": "MC", "textStyle": "Notes", "oblique": 15})).unwrap();
    assert_eq!(r["changed"], 2);
    for (h, at) in [(a, Vec2::new(0.0, 0.0)), (b, Vec2::new(0.0, 10.0))] {
        let t = text_of(&s, h);
        assert_eq!((t.halign, t.valign, t.style.as_str()), (HAlign::Center, VAlign::Middle, "Notes"));
        assert!((t.oblique - 15f64.to_radians()).abs() < 1e-12);
        assert!(t.justify_point().dist(at) < 1e-12);
    }
    // Beyond AutoCAD's -85 to 85 degrees the obliquing stays as it was.
    s.execute("properties.set", &json!({"handles": [a.hex()], "oblique": 90})).unwrap();
    assert!((text_of(&s, a).oblique - 15f64.to_radians()).abs() < 1e-12);
}

/// A saved TEXT's group 10 (where its baseline starts) is worked out again from the point it is
/// placed by after Justify: the baseline start the file stored, for the old justification, is not
/// written back.
#[test]
fn properties_justify_makes_a_dxf_save_recompute_group_10() {
    let (mut s, h) = session_with_text(json!({"at": [100, 50], "text": "TITLE", "height": 5, "justify": "MC"}));
    // As read from a file whose font is wider than ours: its stored start is 20 units further left.
    let computed = point(&text_groups(&draftcraft_io::write_dxf(s.doc().unwrap())), 10);
    let stale = computed.x - 20.0;
    let mut first = true;
    let file: String = tags(&draftcraft_io::write_dxf(s.doc().unwrap()))
        .into_iter()
        .scan(false, |in_text, (c, v)| {
            if c == 0 {
                *in_text = v == "TEXT";
            }
            let v = if *in_text && c == 10 && std::mem::take(&mut first) { stale.to_string() } else { v };
            Some(format!("{c}\n{v}\n"))
        })
        .collect();
    let mut s2 = Session::empty();
    s2.open_drawing(draftcraft_io::read_dxf(file.as_bytes()).unwrap(), "Imported", None);
    // Unedited, the file's own start is saved as it was read.
    let kept = point(&text_groups(&draftcraft_io::write_dxf(s2.doc().unwrap())), 10);
    assert!((kept.x - stale).abs() < 1e-9, "{kept:?}");
    s.execute("properties.set", &json!({"handles": [h.hex()], "justify": "BR"})).unwrap();
    s2.execute("properties.set", &json!({"handles": [h.hex()], "justify": "BR"})).unwrap();
    for (s, what) in [(&s, "drawn here"), (&s2, "read with a stale start")] {
        let t = text_of(s, h);
        assert!(t.justify_point().dist(Vec2::new(100.0, 50.0)) < 1e-9, "{what}: {:?}", t.justify_point());
        let groups = text_groups(&draftcraft_io::write_dxf(s.doc().unwrap()));
        let (g10, g11) = (point(&groups, 10), point(&groups, 11));
        assert!(g11.dist(Vec2::new(100.0, 50.0)) < 1e-9, "{what}: group 11 {g11:?}");
        let d = s.doc().unwrap();
        let (ha, va) = draftcraft_render::text_align(t.halign, t.valign);
        let style = d.text_style(&t.style).unwrap();
        let want = draftcraft_fonts::baseline_start(
            &draftcraft_fonts::TextFont::resolve(&style.font),
            &t.value,
            &draftcraft_fonts::TextParams {
                insert: t.insert.xy(),
                align_pt: t.align_pt.map(|p| p.xy()),
                height: t.height,
                rotation: t.rotation,
                width_factor: t.width_factor,
                oblique: t.oblique,
                h: ha,
                v: va,
                backwards: t.backwards,
                upside_down: t.upside_down,
            },
        );
        assert!(g10.dist(want) < 1e-9, "{what}: group 10 {g10:?}, the baseline start is {want:?}");
        // Bottom right: the baseline ends at the point, a little above it.
        assert!(g10.x < 100.0 - 5.0 && g10.y > 50.0, "{what}: {g10:?}");
        // Read back, the text draws where it was drawn before the save.
        let back = draftcraft_io::read_dxf(draftcraft_io::write_dxf(d).as_bytes()).unwrap();
        let tb = match &back.entity(h).unwrap().kind {
            EntityKind::Text(t) => t.clone(),
            k => panic!("{k:?}"),
        };
        same(&ink(d, &t), &ink(&back, &tb), what);
    }
}

/// The group codes and values of a DXF file.
fn tags(dxf: &str) -> Vec<(i32, String)> {
    let lines: Vec<&str> = dxf.lines().collect();
    lines.chunks(2).filter_map(|c| Some((c.first()?.trim().parse().ok()?, c.get(1)?.trim().to_string()))).collect()
}

/// The group codes and values of the first TEXT of a DXF file.
fn text_groups(dxf: &str) -> Vec<(i32, String)> {
    let tags = tags(dxf);
    let at = tags.iter().position(|(c, v)| *c == 0 && v == "TEXT").unwrap();
    let end = tags[at + 1..].iter().position(|(c, _)| *c == 0).map_or(tags.len(), |n| at + 1 + n);
    tags[at..end].to_vec()
}

fn point(groups: &[(i32, String)], code: i32) -> Vec2 {
    let value = |c: i32| groups.iter().find(|(g, _)| *g == c).unwrap().1.parse::<f64>().unwrap();
    Vec2::new(value(code), value(code + 10))
}
