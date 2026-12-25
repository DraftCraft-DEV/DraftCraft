//! Double-clicking TEXT, an attribute definition or a dimension edits its text in place on the
//! canvas, in the text editor's one-line box, as in AutoCAD: the box covers the text as drawn and
//! opens with all of it selected; Enter or a click on the drawing outside the box keeps what was
//! typed, Esc cancels, and text left as it was is kept as it is. A double-clicked MTEXT opens the
//! same editor with its toolbar.
//!
//! Adapted from storytold/cadcraft#3345's `text_edit_in_place.rs` and `mtext_double_click.rs`
//! (MIT OR Apache-2.0, "ArtCraft Team and the CADCraft contributors"), changed for DraftCraft: our
//! one editor, TEXTEDIT's Multiple mode, dimensions read from a file and the measured value shown
//! under a dimension's text.

use draftcraft_engine::doc::{Entity, EntityKind, Handle};
use draftcraft_engine::geom::Vec2;
use draftcraft_engine::{EditorKind, Session};
use draftcraft_ui_egui::{CadApp, Services};
use egui::{Event, Key, Modifiers, PointerButton, Pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::{Value, json};

struct Drawing {
    text: Handle,
    attdef: Handle,
    dim: Handle,
}

fn handle(v: &Value) -> Handle {
    Handle::parse_hex(v["handle"].as_str().unwrap()).unwrap()
}

/// The app showing its drawing around (10, 0), 40 units high.
fn build(mut app: CadApp) -> Harness<'static, CadApp> {
    app.session.execute("view.set", &json!({ "center": [10, 0], "height": 40 })).unwrap();
    app.canvas.zoom_pending = false;
    // 60 frames a second: the default step (0.25 s) spreads two clicks past the double-click delay.
    let mut h = Harness::builder().with_size(vec2(1600.0, 1000.0)).with_step_dt(1.0 / 60.0).build_ui_state(
        |ui, app: &mut CadApp| {
            app.logic(ui.ctx());
            app.ui(ui);
        },
        app,
    );
    h.run_steps(5);
    h
}

fn harness() -> (Harness<'static, CadApp>, Drawing) {
    let mut app = CadApp::new(Session::new(), Services::default());
    let text = handle(&app.run("text", json!({ "at": [0, 0], "text": "HELLO", "height": 2.5 })).unwrap());
    let attdef = handle(&app.run("attdef", json!({ "tag": "TAG", "default": "D1", "at": [0, 10], "height": 2.5 })).unwrap());
    let dim = handle(&app.run("dimlinear", json!({ "p1": [0, -10], "p2": [20, -10], "at": [10, -14] })).unwrap());
    (build(app), Drawing { text, attdef, dim })
}

/// [`harness`]'s dimension with override `text`, saved as DXF and read back, as from a file: it
/// is drawn from the `*D` block it was read with.
fn dimension_from_a_file(text: &str) -> (Harness<'static, CadApp>, Handle) {
    let mut s = Session::new();
    s.execute("dimlinear", &json!({ "p1": [0, -10], "p2": [20, -10], "at": [10, -14], "text": text })).unwrap();
    let read = draftcraft_io::read(&draftcraft_io::write(s.doc().unwrap(), "a.dxf").unwrap(), "a.dxf").unwrap();
    let mut s = Session::empty();
    s.open_drawing(read, "from file", None);
    let dim = s.doc().unwrap().model.iter().find(|e| matches!(e.kind, EntityKind::Dimension(_))).map(|e| e.handle).unwrap();
    (build(CadApp::new(s, Services::default())), dim)
}

/// A click on the drawing at `at`.
fn click(h: &mut Harness<'_, CadApp>, at: Vec2) {
    let pos: Pos2 = h.state().canvas.xf.unwrap().to_screen(at);
    h.event(Event::PointerMoved(pos));
    h.run_steps(2);
    for pressed in [true, false] {
        h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
        h.run_steps(1);
    }
    h.run_steps(3);
}

fn double_click(h: &mut Harness<'_, CadApp>, at: Vec2) {
    // Far enough from any earlier click not to count as its second or third.
    h.run_steps(40);
    let pos: Pos2 = h.state().canvas.xf.unwrap().to_screen(at);
    h.event(Event::PointerMoved(pos));
    h.run_steps(2);
    for _ in 0..2 {
        for pressed in [true, false] {
            h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
            h.run_steps(1);
        }
    }
    h.run_steps(3);
}

fn entity(h: &Harness<'_, CadApp>, e: Handle) -> Entity {
    Entity::clone(h.state().session.doc().unwrap().entity(e).unwrap())
}

fn value(h: &Harness<'_, CadApp>, e: Handle) -> String {
    match entity(h, e).kind {
        EntityKind::Text(t) => t.value,
        EntityKind::AttDef(a) => a.text.value,
        EntityKind::Dimension(d) => d.text,
        EntityKind::MText(m) => m.contents,
        k => panic!("not text: {}", k.type_name()),
    }
}

/// The box open on the double-clicked object: its kind and starting text.
fn editor(h: &Harness<'_, CadApp>) -> Option<(EditorKind, String)> {
    h.state().session.text_editor().map(|e| (e.kind, e.mtext.contents))
}

/// Type into the box: the command line gets none of it.
fn type_text(h: &mut Harness<'_, CadApp>, s: &str) {
    h.event(Event::Text(s.into()));
    h.run_steps(2);
    assert!(h.state().cmd.buffer.is_empty(), "typed into the command line: {:?}", h.state().cmd.buffer);
}

fn press(h: &mut Harness<'_, CadApp>, key: Key) {
    h.key_press(key);
    h.run_steps(3);
}

fn undo_steps(h: &Harness<'_, CadApp>) -> usize {
    h.state().session.state().unwrap().undo.len()
}

fn prompt(h: &Harness<'_, CadApp>) -> Option<String> {
    h.state().session.current_prompt().map(|p| p.message)
}

const TEXT_AT: Vec2 = Vec2::new(4.0, 1.2);
const ATTDEF_AT: Vec2 = Vec2::new(2.5, 11.2);
const DIM_AT: Vec2 = Vec2::new(4.0, -14.0);
/// On the drawing, away from every object and from the box.
const OUTSIDE: Vec2 = Vec2::new(25.0, 15.0);

/// A double-clicked dimension opens its text in the box, `<>` standing for its measured value,
/// and what is typed there becomes its text override.
#[test]
fn double_clicked_dimension_edits_its_text_override() {
    let (mut h, d) = harness();
    double_click(&mut h, DIM_AT);
    let Some((EditorKind::Dimension { measured }, contents)) = editor(&h) else { panic!("no dimension editor: {:?}", editor(&h)) };
    assert_eq!(contents, "<>", "no override: the measured value");
    assert!(measured.starts_with("20"), "{measured}");
    type_text(&mut h, "<> TYP");
    press(&mut h, Key::Enter);
    assert_eq!(value(&h, d.dim), "<> TYP");
    assert!(editor(&h).is_none(), "the box closed");
    h.state_mut().session.cancel();

    double_click(&mut h, DIM_AT);
    assert_eq!(editor(&h).map(|e| e.1), Some("<> TYP".into()), "the box shows the override");
    type_text(&mut h, "<>");
    press(&mut h, Key::Enter);
    assert_eq!(value(&h, d.dim), "", "<> alone is the measured value again");
}

/// Under a dimension's text the box shows what `<>` stands for; under other text, nothing.
#[test]
fn the_dimension_box_shows_its_measured_value() {
    let (mut h, _) = harness();
    double_click(&mut h, DIM_AT);
    let Some((EditorKind::Dimension { measured }, _)) = editor(&h) else { panic!("no dimension editor: {:?}", editor(&h)) };
    assert!(h.query_by_label(&format!("<> = {measured}")).is_some(), "the measured value under the box");
    press(&mut h, Key::Escape);

    double_click(&mut h, TEXT_AT);
    assert_eq!(editor(&h).map(|e| e.0), Some(EditorKind::Line));
    assert!(h.query_by_label_contains("<> =").is_none(), "text has no measured value");
}

/// The box opens with its whole text selected, so typing replaces it; Enter keeps it, and one
/// undo takes the edit back.
#[test]
fn the_box_opens_with_its_whole_text_selected() {
    let (mut h, d) = harness();
    double_click(&mut h, TEXT_AT);
    assert_eq!(editor(&h), Some((EditorKind::Line, "HELLO".into())));
    type_text(&mut h, "WORLD");
    press(&mut h, Key::Enter);
    assert_eq!(value(&h, d.text), "WORLD", "typing replaced the whole text");
    assert!(editor(&h).is_none(), "the box closed");
    h.state_mut().session.cancel();
    h.state_mut().session.undo().unwrap();
    assert_eq!(value(&h, d.text), "HELLO", "one undo takes the edit back");

    double_click(&mut h, DIM_AT);
    type_text(&mut h, "9");
    press(&mut h, Key::Enter);
    assert_eq!(value(&h, d.dim), "9", "typing replaced `<>`");
}

/// Esc leaves the text as it was and ends the edit.
#[test]
fn escape_leaves_the_text_as_it_was() {
    let (mut h, d) = harness();
    for (at, e, was) in [(TEXT_AT, d.text, "HELLO"), (DIM_AT, d.dim, "")] {
        double_click(&mut h, at);
        assert!(editor(&h).is_some(), "{at:?}: no box");
        type_text(&mut h, "WORLD");
        press(&mut h, Key::Escape);
        assert_eq!(value(&h, e), was, "{at:?}");
        assert!(editor(&h).is_none(), "{at:?}: the box closed");
        assert!(h.state().session.running.is_none(), "{at:?}: Esc ends the edit");
    }
}

/// An emptied box keeps a text's old value, and gives a dimension back its measured value
/// (`<>`); a dimension that shows it already is left as it is, with no undo step.
#[test]
fn an_emptied_box_keeps_a_text_and_gives_a_dimension_its_value() {
    let (mut h, d) = harness();
    double_click(&mut h, TEXT_AT);
    press(&mut h, Key::Backspace);
    press(&mut h, Key::Enter);
    assert_eq!(value(&h, d.text), "HELLO", "an emptied box keeps the old text");
    h.state_mut().session.cancel();

    h.state_mut().run("textedit", json!({ "handle": d.dim.hex(), "text": "<> TYP" })).unwrap();
    double_click(&mut h, DIM_AT);
    assert_eq!(editor(&h).map(|e| e.1), Some("<> TYP".into()));
    press(&mut h, Key::Backspace);
    press(&mut h, Key::Enter);
    assert_eq!(value(&h, d.dim), "", "the measured value again");
    h.state_mut().session.cancel();

    let undo = undo_steps(&h);
    double_click(&mut h, DIM_AT);
    assert_eq!(editor(&h).map(|e| e.1), Some("<>".into()));
    press(&mut h, Key::Backspace);
    press(&mut h, Key::Enter);
    h.state_mut().session.cancel();
    assert_eq!(value(&h, d.dim), "");
    assert_eq!(undo_steps(&h), undo, "it showed its measured value already: no edit");
}

/// A dimension read from a file, its text left as it was: Enter keeps it as read, the block it
/// is drawn from included, and makes no undo step.
#[test]
fn an_unchanged_dimension_from_a_file_keeps_its_block_and_makes_no_undo_step() {
    for text in ["", "\\A1;<> TYP"] {
        let (mut h, dim) = dimension_from_a_file(text);
        let before = entity(&h, dim);
        assert!(matches!(&before.kind, EntityKind::Dimension(d) if d.block.is_some()), "{text:?}: drawn from its block");
        let undo = undo_steps(&h);
        double_click(&mut h, DIM_AT);
        let Some((EditorKind::Dimension { .. }, contents)) = editor(&h) else { panic!("{text:?}: no dimension editor: {:?}", editor(&h)) };
        assert_eq!(contents, if text.is_empty() { "<>" } else { text }, "{text:?}");
        press(&mut h, Key::Enter);
        assert!(editor(&h).is_none(), "{text:?}: the box closed");
        h.state_mut().session.cancel();
        assert_eq!(entity(&h, dim), before, "{text:?}: kept as read, its block included");
        assert_eq!(undo_steps(&h), undo, "{text:?}: no undo step");
    }
}

/// A click on the drawing outside the box keeps what was typed, as Enter does; the click is
/// spent on the box (TEXTEDIT then asks for the next object, with nothing picked or selected).
#[test]
fn a_click_outside_the_box_keeps_what_was_typed() {
    for (at, dimension) in [(TEXT_AT, false), (DIM_AT, true)] {
        let (mut h, d) = harness();
        let e = if dimension { d.dim } else { d.text };
        double_click(&mut h, at);
        type_text(&mut h, "OUTSIDE");
        click(&mut h, OUTSIDE);
        assert_eq!(value(&h, e), "OUTSIDE", "{at:?}");
        assert!(editor(&h).is_none(), "{at:?}: the box closed");
        assert_eq!(prompt(&h).as_deref(), Some("Select an annotation object"), "{at:?}");
        assert!(h.state().session.selection().is_empty(), "{at:?}");
    }
}

/// TEXTEDIT goes on asking for objects (its Multiple mode): a dimension picked next opens in the
/// box, and so does one selected before TEXTEDIT starts.
#[test]
fn the_next_object_and_one_selected_first_open_in_the_box() {
    let (mut h, d) = harness();
    double_click(&mut h, TEXT_AT);
    type_text(&mut h, "FIRST");
    press(&mut h, Key::Enter);
    assert_eq!(prompt(&h).as_deref(), Some("Select an annotation object"));
    h.run_steps(40);
    click(&mut h, DIM_AT);
    assert!(matches!(editor(&h), Some((EditorKind::Dimension { .. }, _))), "{:?}", editor(&h));
    type_text(&mut h, "NEXT");
    press(&mut h, Key::Enter);
    assert_eq!(value(&h, d.dim), "NEXT");
    assert_eq!(value(&h, d.text), "FIRST");
    h.state_mut().session.cancel();

    h.state_mut().session.set_selection(vec![d.dim]);
    h.state_mut().start("textedit");
    h.run_steps(3);
    assert_eq!(editor(&h).map(|e| e.1), Some("NEXT".into()), "the object selected first");
    type_text(&mut h, "<>");
    press(&mut h, Key::Enter);
    assert_eq!(value(&h, d.dim), "");
}

#[test]
fn double_clicked_attribute_definition_is_edited_in_place() {
    let (mut h, d) = harness();
    double_click(&mut h, ATTDEF_AT);
    // TEXTEDIT edits a definition's default value.
    assert_eq!(editor(&h), Some((EditorKind::Line, "D1".into())));
    type_text(&mut h, "D2");
    press(&mut h, Key::Enter);
    assert_eq!(value(&h, d.attdef), "D2");
    h.state_mut().session.cancel();

    double_click(&mut h, ATTDEF_AT);
    type_text(&mut h, "OTHER");
    press(&mut h, Key::Escape);
    assert_eq!(value(&h, d.attdef), "D2", "Esc keeps it");
}

#[test]
fn textedit_through_engine_execute_opens_no_editor() {
    let (mut h, d) = harness();
    for (e, text) in [(d.text, "SCRIPTED"), (d.dim, "<> SCRIPTED")] {
        h.state_mut().run("textedit", json!({ "handle": e.hex(), "text": text })).unwrap();
        h.run_steps(3);
        assert_eq!(value(&h, e), text);
        assert!(h.state().session.running.is_none());
        assert!(editor(&h).is_none());
    }
}

/// The box covers the text as drawn, from its drawn left edge, for left-justified and
/// middle-centre text and a dimension's text alike (not from a centred text's insertion point).
#[test]
fn the_box_covers_the_drawn_text_whatever_its_justification() {
    let (mut h, d) = harness();
    let mc = handle(&h.state_mut().run("text", json!({ "at": [16, 16], "text": "Middle centre", "height": 2.5, "justify": "MC" })).unwrap());
    h.run_steps(3);
    for (e, at) in [(d.text, TEXT_AT), (mc, Vec2::new(16.0, 16.0)), (d.dim, DIM_AT)] {
        double_click(&mut h, at);
        let ed = h.state().session.text_editor().unwrap_or_else(|| panic!("{e:?}: no editor"));
        // Text as the renderer places it; a dimension's as the engine measured it (its tests check
        // that against what is drawn).
        let b = match &entity(&h, e).kind {
            EntityKind::Text(t) => draftcraft_engine::render::place_text_entity(h.state().session.doc().unwrap(), t, &t.value).1,
            _ => ed.extents.unwrap_or_else(|| panic!("{e:?}: the drawn text's extents")),
        };
        let xf = h.state().canvas.xf.unwrap();
        let corners = [b.min, b.max, Vec2::new(b.min.x, b.max.y), Vec2::new(b.max.x, b.min.y)];
        let drawn = egui::Rect::from_points(&corners.map(|p| xf.to_screen(p)));
        let area = h.ctx.memory(|m| m.area_rect(egui::Id::unique("mtext_editor_area"))).expect("the box is shown");
        assert!(area.expand(0.5).contains_rect(drawn), "{e:?}: box {area:?} does not cover the drawn text {drawn:?}");
        // The text field's margin and the box's border, pixel-rounded.
        assert!((area.left() - drawn.left()).abs() <= 6.0, "{e:?}: box starts at {} but the text at {}", area.left(), drawn.left());
        press(&mut h, Key::Escape);
    }
}

/// Each box starts with no undo history: Ctrl+Z in a newly opened box can't bring back the text
/// typed into the last one.
#[test]
fn undo_in_a_new_box_does_not_bring_back_another_objects_text() {
    let (mut h, d) = harness();
    double_click(&mut h, TEXT_AT);
    type_text(&mut h, "WORLD");
    press(&mut h, Key::Enter);
    assert_eq!(value(&h, d.text), "WORLD");
    h.state_mut().session.cancel();

    double_click(&mut h, ATTDEF_AT);
    assert_eq!(editor(&h).map(|e| e.1), Some("D1".into()));
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run_steps(2);
    press(&mut h, Key::Enter);
    assert_eq!(value(&h, d.attdef), "D1", "Ctrl+Z took another object's text");
    assert_eq!(value(&h, d.text), "WORLD");
}

/// A double-clicked MTEXT opens the editor with its text and the caret at its end (not all of it
/// selected, as one line is): what is typed is added, and Ctrl+Enter keeps it.
#[test]
fn double_clicked_mtext_adds_what_is_typed() {
    let mut app = CadApp::new(Session::new(), Services::default());
    let m = handle(&app.run("mtext", json!({ "at": [0, 5], "text": "hello", "height": 1 })).unwrap());
    let mut h = build(app);
    double_click(&mut h, Vec2::new(0.5, 4.5));
    assert_eq!(h.state().session.running.as_ref().map(|r| r.id.as_str()), Some("textedit"));
    assert_eq!(editor(&h), Some((EditorKind::MText, "hello".into())), "the editor has the text");
    type_text(&mut h, "!");
    h.key_press_modifiers(Modifiers::COMMAND, Key::Enter);
    h.run_steps(3);
    assert_eq!(value(&h, m), "hello!");
    assert!(editor(&h).is_none(), "the editor closed");
}
