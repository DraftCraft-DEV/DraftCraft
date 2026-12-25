//! INSERT and the attribute modes: Preset and constant attributes take their values without
//! asking, ATTREQ 0 gives every attribute its default, ATTDIA 0 asks at the command line (a Verify
//! attribute's value again once every value is in) and ATTDIA 1 (the default, AutoCAD's initial
//! value) asks for the values all at once in the Edit Attributes dialog
//! (`Session::attribute_entry`), typed answers still working. Only an INSERT a person started
//! asks in the dialog: scripts, LISP and the JSON form never do. ATTREQ and ATTDIA are
//! profile settings, as AutoCAD keeps both in the registry: the ATTDIA an old file's header
//! carries is ignored.
//!
//! Adapted from storytold/cadcraft#3411 (merge storytold/cadcraft@603852d4; MIT OR Apache-2.0,
//! "ArtCraft Team and the CADCraft contributors").

use std::sync::Arc;

use draftcraft_engine::doc::{Attrib, AttribModes, Block, Entity, EntityKind, Handle, Text};
use draftcraft_engine::geom::{Vec2, Vec3};
use draftcraft_engine::{AttribAsk, Input, Origin, Session};
use serde_json::json;

fn def(tag: &str, prompt: &str, default: &str, y: f64, constant: bool, modes: AttribModes) -> Attrib {
    Attrib {
        tag: tag.into(),
        text: Text {
            insert: Vec3::new(0.0, y, 0.0),
            align_pt: None,
            height: 1.0,
            value: default.into(),
            rotation: 0.0,
            width_factor: 1.0,
            oblique: 0.0,
            style: "Standard".into(),
            halign: Default::default(),
            valign: Default::default(),
            backwards: false,
            upside_down: false,
        },
        invisible: false,
        constant,
        prompt: prompt.into(),
        props: Default::default(),
        multiline: None,
        modes,
    }
}

fn set_attdia(s: &mut Session, v: i64) {
    s.execute("setvar", &json!({ "name": "ATTDIA", "value": v })).unwrap();
}

/// Block T with the definitions A (Verify), B (Preset), C (plain) and D (constant); ATTREQ and
/// ATTDIA as given (their defaults, ATTREQ 1 and ATTDIA 1, otherwise).
fn session(attreq: Option<bool>, attdia: Option<i64>) -> Session {
    let mut d = draftcraft_engine::doc::Drawing::new_imperial();
    let mut b = Block::new("T");
    let none = AttribModes::default();
    for a in [
        def("A", "First", "1", 2.0, false, AttribModes { verify: true, ..none }),
        def("B", "Second", "two", 4.0, false, AttribModes { preset: true, ..none }),
        def("C", "Third", "3", 6.0, false, none),
        def("D", "", "fixed", 8.0, true, none),
    ] {
        let h = d.new_handle();
        b.entities.push(Entity::new(h, EntityKind::AttDef(a)));
    }
    d.blocks.insert("T".into(), Arc::new(b));
    let mut s = Session::empty();
    s.open_drawing(d, "attribs", None);
    if let Some(v) = attreq {
        s.settings.attreq = v;
    }
    if let Some(v) = attdia {
        set_attdia(&mut s, v);
    }
    s
}

/// Start INSERT of T at 100,0 and answer the scale and rotation prompts.
fn insert_up_to_the_attributes(s: &mut Session) {
    s.start("insert").unwrap();
    s.cmdline("T").unwrap();
    s.input(Input::Point(Vec2::new(100.0, 0.0))).unwrap();
    s.input(Input::Enter).unwrap(); // X scale 1
    s.input(Input::Enter).unwrap(); // Y scale = X
    s.input(Input::Enter).unwrap(); // rotation 0
}

/// The attribute values of the last block reference, in order.
fn values(s: &Session) -> Vec<(String, String)> {
    let d = s.doc().unwrap();
    let Some(EntityKind::Insert(i)) = d.model.iter().filter(|e| matches!(e.kind, EntityKind::Insert(_))).last().map(|e| e.kind.clone()) else {
        panic!("no block reference")
    };
    i.attribs.iter().map(|a| (a.tag.clone(), a.text.value.clone())).collect()
}

fn pairs(v: &[(&str, &str)]) -> Vec<(String, String)> {
    v.iter().map(|(t, v)| (t.to_string(), v.to_string())).collect()
}

fn getvar(s: &mut Session, name: &str) -> serde_json::Value {
    s.execute("getvar", &json!({ "name": name })).unwrap()["value"].clone()
}

#[test]
fn attdia_starts_at_1_and_is_a_profile_setting_not_the_drawings() {
    // AutoCAD's ATTDIA page: Type Integer, Saved in Registry, Initial value 1 (the dialog).
    let mut s = session(None, None);
    assert_eq!(getvar(&mut s, "ATTDIA"), 1);
    assert_eq!(getvar(&mut s, "ATTREQ"), 1);
    // Set once, it holds for every drawing: the drawing's header is not written.
    set_attdia(&mut s, 0);
    assert!(!s.settings.attdia);
    assert!(s.doc().unwrap().header.get("ATTDIA").is_none(), "not kept with the drawing");
    s.execute("new", &json!({})).unwrap();
    assert_eq!(getvar(&mut s, "ATTDIA"), 0, "a new drawing keeps the setting");
    // The profile carries it between sessions, and Options reset puts it back to 1.
    let profile = draftcraft_engine::cmd::options::profile(&s);
    assert_eq!(profile["ATTDIA"], 0);
    s.execute("options", &json!({ "reset": true })).unwrap();
    assert_eq!(getvar(&mut s, "ATTDIA"), 1, "reset");
    let mut later = Session::empty();
    draftcraft_engine::cmd::options::restore(&mut later, &profile);
    assert_eq!(getvar(&mut later, "ATTDIA"), 0, "restored from the saved profile");
}

#[test]
fn a_file_header_attdia_0_is_ignored() {
    // R12 DXF ($ATTDIA) and R13-R14 DWG carry ATTDIA, often 0; AutoCAD 2000 and later ignore it.
    let mut s = session(None, None);
    s.doc_mut().unwrap().header.set_i64("ATTDIA", 0);
    assert_eq!(getvar(&mut s, "ATTDIA"), 1);
    insert_up_to_the_attributes(&mut s);
    assert!(s.attribute_entry().is_some(), "the profile's ATTDIA 1 opens the dialog");
}

#[test]
fn attreq_and_attdia_are_profile_settings() {
    // AutoCAD keeps both in the registry: the Options profile carries them between sessions.
    assert!(draftcraft_engine::cmd::options::PROFILE_VARS.contains(&"ATTREQ"));
    assert!(draftcraft_engine::cmd::options::PROFILE_VARS.contains(&"ATTDIA"));
}

#[test]
fn typed_insert_asks_verify_again_and_skips_preset_and_constant() {
    // ATTDIA 0 set explicitly, so the command line asks.
    let mut s = session(Some(true), Some(0));
    assert_eq!(getvar(&mut s, "ATTDIA"), 0);
    insert_up_to_the_attributes(&mut s);
    assert!(s.attribute_entry().is_none(), "ATTDIA 0: no dialog");
    assert_eq!(s.prompt_text(), "INSERT First <1>:", "A first");
    s.input(Input::Text("10".into())).unwrap();
    assert_eq!(s.prompt_text(), "INSERT Third <3>:", "B is Preset: not asked");
    s.input(Input::Enter).unwrap(); // C takes its default
    // Then the Verify attributes, with the values typed.
    assert_eq!(s.prompt_text(), "INSERT First <10>:");
    s.input(Input::Text("11".into())).unwrap(); // the value typed at Verify replaces it
    assert!(s.running.is_none(), "{}", s.prompt_text());
    assert_eq!(values(&s), pairs(&[("A", "11"), ("B", "two"), ("C", "3")]));

    // A script answers in turn too.
    s.script("-INSERT T 0,50 1 1 0\na\nc\nz\n").unwrap();
    assert!(s.running.is_none(), "{}", s.prompt_text());
    assert_eq!(values(&s), pairs(&[("A", "z"), ("B", "two"), ("C", "c")]));
}

#[test]
fn a_point_does_not_answer_an_attribute_prompt() {
    // A canvas click reaches INSERT as Input::Point while a text-only attribute prompt waits. It
    // is no answer: the prompt stays, and only Enter keeps the default.
    for attdia in [0, 1] {
        let mut s = session(Some(true), Some(attdia));
        insert_up_to_the_attributes(&mut s);
        assert_eq!(s.prompt_text(), "INSERT First <1>:");
        s.input(Input::Point(Vec2::new(20.0, 20.0))).unwrap();
        assert_eq!(s.prompt_text(), "INSERT First <1>:", "the click did not take A's default");
        assert_eq!(s.attribute_entry().is_some(), attdia == 1, "the dialog stays up after a click");
        s.input(Input::Text("10".into())).unwrap();
        assert_eq!(s.prompt_text(), "INSERT Third <3>:", "A was answered by the typed text");
        s.input(Input::Point(Vec2::new(20.0, 20.0))).unwrap();
        assert_eq!(s.prompt_text(), "INSERT Third <3>:");
        s.input(Input::Enter).unwrap(); // C takes its default
        assert_eq!(s.prompt_text(), "INSERT First <10>:", "then A's Verify");
        s.input(Input::Enter).unwrap(); // Verify keeps the value typed
        assert!(s.running.is_none(), "{}", s.prompt_text());
        assert_eq!(values(&s), pairs(&[("A", "10"), ("B", "two"), ("C", "3")]));
    }
}

#[test]
fn attreq_0_gives_every_attribute_its_default() {
    let mut s = session(Some(false), None);
    insert_up_to_the_attributes(&mut s);
    assert!(s.running.is_none(), "no attribute prompt: {}", s.prompt_text());
    assert!(s.attribute_entry().is_none());
    assert_eq!(values(&s), pairs(&[("A", "1"), ("B", "two"), ("C", "3")]));
    // SETVAR changes it.
    s.execute("setvar", &json!({ "name": "ATTREQ", "value": 1 })).unwrap();
    set_attdia(&mut s, 0);
    insert_up_to_the_attributes(&mut s);
    assert_eq!(s.prompt_text(), "INSERT First <1>:");
}

#[test]
fn attdia_1_asks_for_every_value_at_once_and_typed_answers_still_work() {
    let mut s = session(None, None);
    s.start("insert").unwrap();
    s.cmdline("T").unwrap();
    assert!(s.attribute_entry().is_none(), "not before the attribute prompts");
    s.input(Input::Point(Vec2::new(100.0, 0.0))).unwrap();
    s.input(Input::Enter).unwrap();
    s.input(Input::Enter).unwrap();
    s.input(Input::Enter).unwrap();
    let e = s.attribute_entry().expect("the dialog's rows");
    assert_eq!(e.block, "T");
    let ask =
        |tag: &str, prompt: &str, default: &str, verify: bool| AttribAsk { tag: tag.into(), prompt: prompt.into(), default: default.into(), verify };
    assert_eq!(e.rows, vec![ask("A", "First", "1", true), ask("C", "Third", "3", false)]);
    // The dialog's OK: every value, then the Verify attribute's again.
    let answers = e.answers(&["x".into(), String::new()]);
    assert_eq!(answers, ["x", "", "x"]);
    for a in answers {
        s.input(Input::Text(a)).unwrap();
    }
    assert!(s.running.is_none(), "OK placed the block at once: {}", s.prompt_text());
    assert_eq!(values(&s), pairs(&[("A", "x"), ("B", "two"), ("C", "")]));

    // Typed instead: the dialog goes away after the first answer.
    insert_up_to_the_attributes(&mut s);
    assert!(s.attribute_entry().is_some());
    s.input(Input::Text("typed".into())).unwrap();
    assert!(s.attribute_entry().is_none());
    s.input(Input::Enter).unwrap(); // C takes its default
    s.input(Input::Enter).unwrap(); // Verify keeps the value typed
    assert!(s.running.is_none(), "{}", s.prompt_text());
    assert_eq!(values(&s), pairs(&[("A", "typed"), ("B", "two"), ("C", "3")]));

    // Cancel from the dialog inserts nothing.
    let before = s.doc().unwrap().model.len();
    insert_up_to_the_attributes(&mut s);
    s.cancel();
    assert!(s.running.is_none());
    assert_eq!(s.doc().unwrap().model.len(), before);
}

#[test]
fn minsert_asks_in_the_dialog_too() {
    let mut s = session(None, None);
    s.cmdline("MINSERT T 0,50 1 1 0 2 1 10").unwrap();
    assert!(s.running.is_some(), "{}", s.prompt_text());
    let e = s.attribute_entry().expect("a person's MINSERT asks in the dialog");
    for a in e.answers(&["m".into(), "n".into()]) {
        s.input(Input::Text(a)).unwrap();
    }
    assert!(s.running.is_none(), "{}", s.prompt_text());
    assert_eq!(values(&s), pairs(&[("A", "m"), ("B", "two"), ("C", "n")]));
}

#[test]
fn json_insert_never_asks_whatever_attreq_and_attdia_say() {
    for (req, dia) in [(false, 0), (true, 1)] {
        let mut s = session(Some(req), Some(dia));
        let r = s.execute("insert", &json!({ "name": "T", "at": [0, 0], "attribs": { "a": "given", "B": "preset given" } })).unwrap();
        assert!(r["handle"].is_string());
        assert!(s.running.is_none() && s.attribute_entry().is_none());
        assert_eq!(values(&s), pairs(&[("A", "given"), ("B", "preset given"), ("C", "3")]));
    }
}

#[test]
fn hostile_values_never_panic() {
    let mut s = session(None, Some(1));
    insert_up_to_the_attributes(&mut s);
    let e = s.attribute_entry().expect("asks");
    // Too few answers take the defaults, too many are ignored.
    assert_eq!(e.answers(&[]), ["1", "3", "1"]);
    assert_eq!(e.answers(&["p".into(), "q".into(), "r".into()]), ["p", "q", "p"]);
    s.cancel();
    for bad in [json!(2), json!(-1), json!("x"), json!(null), json!(1.5), json!([1])] {
        assert!(s.execute("setvar", &json!({ "name": "ATTDIA", "value": bad })).is_err(), "{bad}");
        assert!(s.execute("setvar", &json!({ "name": "ATTREQ", "value": bad })).is_err(), "{bad}");
    }
    assert_eq!(getvar(&mut s, "ATTDIA"), 1, "a refused value changes nothing");
    assert!(s.settings.attreq);
    // A header value out of range (a hostile file) is ignored: the dialog.
    s.doc_mut().unwrap().header.set_i64("ATTDIA", i64::MIN);
    insert_up_to_the_attributes(&mut s);
    assert!(s.attribute_entry().is_some());
    s.cancel();
    // An INSERT of a block with only Preset and constant attributes asks nothing.
    let mut d = draftcraft_engine::doc::Drawing::new_imperial();
    let mut b = Block::new("P");
    let h: Handle = d.new_handle();
    b.entities.push(Entity::new(h, EntityKind::AttDef(def("P", "p", "v", 0.0, false, AttribModes { preset: true, ..AttribModes::default() }))));
    d.blocks.insert("P".into(), Arc::new(b));
    let mut s = Session::empty();
    s.open_drawing(d, "preset", None);
    s.cmdline("-INSERT P 0,0 1 1 0").unwrap();
    assert!(s.running.is_none() && s.attribute_entry().is_none());
    assert_eq!(values(&s), pairs(&[("P", "v")]));
}

#[test]
fn a_script_never_asks_in_the_dialog() {
    // A script cannot click a dialog: ATTDIA 1 keeps its prompts at the command line, even when
    // the script ends with INSERT still waiting for the first attribute.
    let mut s = session(None, Some(1));
    s.script("-INSERT T 0,50 1 1 0\n").unwrap();
    assert_eq!(s.prompt_text(), "INSERT First <1>:", "INSERT still waits after the script");
    assert!(s.attribute_entry().is_none(), "a scripted INSERT never opens the dialog");
    // The command the script started keeps answering at the command line.
    s.input(Input::Text("a".into())).unwrap();
    s.input(Input::Text("c".into())).unwrap();
    s.input(Input::Text("a".into())).unwrap(); // A's Verify
    assert!(s.running.is_none(), "{}", s.prompt_text());
    assert_eq!(values(&s), pairs(&[("A", "a"), ("B", "two"), ("C", "c")]));
    // A typed INSERT with ATTDIA 1 still asks in the dialog.
    insert_up_to_the_attributes(&mut s);
    assert!(s.attribute_entry().is_some(), "a typed INSERT asks in the dialog");
}

#[test]
fn a_lisp_insert_never_asks_in_the_dialog() {
    // (command "-INSERT" …) runs INSERT outside Session::script: the routine cannot click a
    // dialog, and it finishes before the first attribute answer.
    let mut s = session(None, Some(1));
    let r = s.execute("lisp", &json!({ "code": "(command \"-INSERT\" \"T\" \"0,50\" 1 1 0)" })).unwrap();
    assert!(r.get("error").is_none(), "{r}");
    assert_eq!(s.prompt_text(), "INSERT First <1>:", "INSERT waits at the command line");
    assert!(s.attribute_entry().is_none(), "a LISP-started INSERT never opens the dialog");
    assert_eq!(s.command_origin(), Origin::Program);
    // The command keeps answering at the command line after the routine ended.
    s.input(Input::Text("a".into())).unwrap();
    s.input(Input::Text("c".into())).unwrap();
    s.input(Input::Text("a".into())).unwrap(); // A's Verify
    assert!(s.running.is_none(), "{}", s.prompt_text());
    assert_eq!(values(&s), pairs(&[("A", "a"), ("B", "two"), ("C", "c")]));
    // A typed INSERT with ATTDIA 1 asks in the dialog again.
    insert_up_to_the_attributes(&mut s);
    assert_eq!(s.command_origin(), Origin::Person);
    assert!(s.attribute_entry().is_some(), "a typed INSERT asks in the dialog");
    s.cancel();

    // A LISP expression typed at the command line is the same program: no dialog.
    s.cmdline("(command \"-INSERT\" \"T\" \"0,60\" 1 1 0)").unwrap();
    assert_eq!(s.prompt_text(), "INSERT First <1>:");
    assert!(s.attribute_entry().is_none(), "a typed (command …) never opens the dialog");
    s.cancel();
}

/// A routine that types a command into a running LINE: `(command "LINE" "0,0" spelling …)`.
/// `extra` answers MINSERT's grid, and the arguments after it answer the attribute prompts.
fn lisp_token_replaces_line(spelling: &str, extra: &str) -> Session {
    let mut s = session(None, Some(1));
    let code = format!("(command \"LINE\" \"0,0\" \"{spelling}\" \"T\" \"0,50\" 1 1 0{extra})");
    let r = s.execute("lisp", &json!({ "code": code })).unwrap();
    assert!(r.get("error").is_none(), "{spelling}: {r}");
    s
}

/// Answer the attribute prompts the routine's INSERT left waiting, as the person at the command
/// line would.
fn answer_the_routines_insert(s: &mut Session) {
    s.input(Input::Text("a".into())).unwrap();
    s.input(Input::Text("c".into())).unwrap();
    s.input(Input::Text("a".into())).unwrap(); // A's Verify
    assert!(s.running.is_none(), "{}", s.prompt_text());
    assert_eq!(values(s), pairs(&[("A", "a"), ("B", "two"), ("C", "c")]));
}

#[test]
fn a_lisp_insert_token_replacing_a_command_never_asks_in_the_dialog() {
    // The token reaches the typed-input path while LINE runs, not the idle start: the INSERT that
    // replaces LINE is still the routine's, so ATTDIA 1 opens no dialog nobody can click.
    let mut s = lisp_token_replaces_line("'-INSERT", "");
    assert_eq!(s.prompt_text(), "INSERT First <1>:", "asked at the command line");
    assert!(s.attribute_entry().is_none(), "a LISP token never opens the dialog");
    answer_the_routines_insert(&mut s);
}

#[test]
fn a_lisp_minsert_token_replacing_a_command_never_asks_in_the_dialog() {
    let mut s = lisp_token_replaces_line("'MINSERT", " 1 1");
    assert_eq!(s.prompt_text(), "MINSERT First <1>:", "asked at the command line");
    assert!(s.attribute_entry().is_none(), "a LISP token never opens the dialog");
    answer_the_routines_insert(&mut s);
}

#[test]
fn a_person_typing_a_transparent_insert_still_asks_in_the_dialog() {
    // The tokens the routine feeds above, typed by a person: the INSERT that replaces LINE is
    // theirs, so ATTDIA 1 asks in the dialog.
    let mut s = session(None, Some(1));
    s.cmdline("LINE 0,0 '-INSERT T 0,50 1 1 0").unwrap();
    assert!(s.running.is_some(), "{}", s.prompt_text());
    assert!(s.attribute_entry().is_some(), "a typed transparent INSERT asks in the dialog");
    s.cancel();
}

/// A person typing `'NAME T …` while a routine waits in `(command "LINE" "0,0" pause)` cancels
/// it; the routine's `*error*` handler then starts a LINE of its own. The handler's command is
/// the program's, and it must not take the origin of the person's start. `extra` answers
/// MINSERT's rows and columns.
fn person_replaces_paused_lisp(spelling: &str, extra: &str) -> Session {
    let mut s = session(None, Some(1));
    s.cmdline("(defun *error* (msg) (command \"LINE\" \"1,1\" \"2,2\" \"\"))").unwrap();
    s.cmdline("(command \"LINE\" \"0,0\" pause)").unwrap();
    assert!(s.running.is_some(), "the routine's LINE waits for the person: {}", s.prompt_text());
    // The person replaces the waiting routine with their own command.
    s.cmdline(&format!("'{spelling} T 0,50 1 1 0{extra}")).unwrap();
    assert!(s.running.is_some(), "{}", s.prompt_text());
    s
}

#[test]
fn a_person_replacing_paused_lisp_keeps_their_insert_dialog() {
    let s = person_replaces_paused_lisp("-INSERT", "");
    assert_eq!(s.command_origin(), Origin::Person, "the person's INSERT is not the handler's command");
    let e = s.attribute_entry().expect("ATTDIA 1: the person's INSERT asks in the dialog");
    assert_eq!(e.command, s.commands_started, "the dialog belongs to the person's INSERT");
}

#[test]
fn a_person_replacing_paused_lisp_keeps_their_minsert_dialog() {
    let s = person_replaces_paused_lisp("MINSERT", " 1 1");
    assert_eq!(s.command_origin(), Origin::Person, "the person's MINSERT is not the handler's command");
    assert!(s.attribute_entry().is_some(), "ATTDIA 1: the person's MINSERT asks in the dialog");
}

#[test]
fn an_entry_belongs_to_the_drawing_and_command_that_asked() {
    let mut s = session(None, Some(1));
    insert_up_to_the_attributes(&mut s);
    let first = s.attribute_entry().expect("asks");
    assert_eq!(first.drawing, s.state().unwrap().uid);
    assert_eq!(first.command, s.commands_started);
    // Asked again in a later frame: the same owner.
    assert_eq!(s.attribute_entry().map(|e| (e.drawing, e.command)), Some((first.drawing, first.command)));
    // Cancelled and started again: a new number, so the old dialog's draft is not taken.
    s.cancel();
    insert_up_to_the_attributes(&mut s);
    let second = s.attribute_entry().expect("asks again");
    assert_eq!(second.block, "T");
    assert_ne!((second.drawing, second.command), (first.drawing, first.command));
    // Another drawing's INSERT is another owner too.
    let mut other = session(None, Some(1));
    insert_up_to_the_attributes(&mut other);
    let third = other.attribute_entry().expect("asks there");
    assert_eq!(third.drawing, other.state().unwrap().uid);
    assert_ne!(third.drawing, first.drawing);
}

#[test]
fn two_definitions_with_one_tag_are_both_asked_once_and_keep_their_own_values() {
    // INSERT counted its answers by tag: the second X was asked for ever. Then it kept them by
    // tag: both X took the last answer. AutoCAD gives each definition its own value.
    let mut d = draftcraft_engine::doc::Drawing::new_imperial();
    let mut b = Block::new("DUP");
    let none = AttribModes::default();
    for (prompt, y, modes) in
        [("first", 0.0, none), ("middle", 1.0, AttribModes { preset: true, ..none }), ("second", 2.0, AttribModes { verify: true, ..none })]
    {
        let h = d.new_handle();
        b.entities.push(Entity::new(h, EntityKind::AttDef(def("X", prompt, "d", y, false, modes))));
    }
    d.blocks.insert("DUP".into(), Arc::new(b));
    let mut s = Session::empty();
    s.open_drawing(d, "dup", None);
    // A script asks at the command line.
    s.script("-INSERT DUP 0,0 1 1 0\na\nb\n").unwrap();
    // Verify asks for the second X again with its own value; Enter keeps it.
    assert_eq!(s.prompt_text(), "INSERT second <b>:");
    s.input(Input::Enter).unwrap();
    assert!(s.running.is_none(), "{}", s.prompt_text());
    assert_eq!(values(&s), pairs(&[("X", "a"), ("X", "d"), ("X", "b")]), "the Preset one keeps its default");
    // At the command line (ATTDIA 0), a value typed at Verify replaces only the second X's.
    set_attdia(&mut s, 0);
    s.cmdline("-INSERT DUP 0,0 1 1 0").unwrap();
    assert_eq!(s.prompt_text(), "INSERT first <d>:");
    s.input(Input::Text("a".into())).unwrap();
    assert_eq!(s.prompt_text(), "INSERT second <d>:");
    s.input(Input::Text("b".into())).unwrap();
    assert_eq!(s.prompt_text(), "INSERT second <b>:");
    s.input(Input::Text("c".into())).unwrap();
    assert!(s.running.is_none(), "{}", s.prompt_text());
    assert_eq!(values(&s), pairs(&[("X", "a"), ("X", "d"), ("X", "c")]));
    // The dialog lists both, and its answers give each definition its own row's value.
    set_attdia(&mut s, 1);
    s.cmdline("-INSERT DUP 0,0 1 1 0").unwrap();
    let e = s.attribute_entry().expect("the person's INSERT asks in the dialog");
    assert_eq!(e.rows.len(), 2);
    for a in e.answers(&["p".into(), "q".into()]) {
        s.input(Input::Text(a)).unwrap();
    }
    assert!(s.running.is_none(), "{}", s.prompt_text());
    assert_eq!(values(&s), pairs(&[("X", "p"), ("X", "d"), ("X", "q")]));
}
