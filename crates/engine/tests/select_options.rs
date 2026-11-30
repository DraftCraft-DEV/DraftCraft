//! The options typed at "Select objects" (cat-tax's feedback on 2.2.3): Previous, Last, Undo,
//! Remove, Add, BOX, ALL and `?`, each as AutoCAD offers them at every selection prompt.

use draftcraft_engine::doc::Handle;
use draftcraft_engine::{Input, Session};
use serde_json::json;

fn h(v: &serde_json::Value) -> Handle {
    Handle::parse_hex(v["handle"].as_str().unwrap()).unwrap()
}

fn circle(s: &mut Session, x: f64) -> Handle {
    h(&s.execute("circle", &json!({"center": [x, 0], "radius": 1})).unwrap())
}

fn exists(s: &Session, e: Handle) -> bool {
    s.doc().unwrap().entity(e).is_some()
}

#[test]
fn previous_selects_what_the_last_command_selected() {
    let mut s = Session::new();
    let a = circle(&mut s, 0.0);
    let b = circle(&mut s, 10.0);
    s.cmdline("move").unwrap();
    s.input(Input::Pick(vec![a])).unwrap();
    s.cmdline("").unwrap();
    s.cmdline("0,0").unwrap();
    s.cmdline("0,5").unwrap();
    s.cmdline("erase").unwrap();
    s.cmdline("p").unwrap();
    s.cmdline("").unwrap();
    assert!(!exists(&s, a), "P erases what MOVE moved");
    assert!(exists(&s, b));
}

#[test]
fn last_is_the_newest_object_that_can_be_seen() {
    let mut s = Session::new();
    let a = circle(&mut s, 0.0);
    s.execute("layer.new", &json!({"name": "Hidden", "current": true})).unwrap();
    let b = circle(&mut s, 10.0);
    s.execute("layer.current", &json!({"name": "0"})).ok();
    s.execute("layer.set", &json!({"name": "Hidden", "on": false})).unwrap();
    s.cmdline("erase").unwrap();
    s.cmdline("l").unwrap();
    s.cmdline("").unwrap();
    assert!(!exists(&s, a), "L skips the object on the layer turned off");
    assert!(exists(&s, b));
}

#[test]
fn undo_drops_the_last_pick_and_remove_takes_objects_out() {
    let mut s = Session::new();
    let a = circle(&mut s, 0.0);
    let b = circle(&mut s, 10.0);
    let c = circle(&mut s, 20.0);
    s.cmdline("erase").unwrap();
    s.input(Input::Pick(vec![a])).unwrap();
    s.input(Input::Pick(vec![b])).unwrap();
    s.cmdline("u").unwrap();
    s.cmdline("").unwrap();
    assert!(!exists(&s, a));
    assert!(exists(&s, b), "U undid the pick of b");

    s.cmdline("erase").unwrap();
    s.cmdline("all").unwrap();
    s.cmdline("r").unwrap();
    s.input(Input::Pick(vec![c])).unwrap();
    s.cmdline("a").unwrap();
    s.cmdline("").unwrap();
    assert!(!exists(&s, b));
    assert!(exists(&s, c), "R took c out of ALL");
}

#[test]
fn box_makes_a_window_from_the_next_point_even_on_an_object() {
    let mut s = Session::new();
    let a = circle(&mut s, 0.0);
    let b = circle(&mut s, 10.0);
    s.cmdline("erase").unwrap();
    s.cmdline("box").unwrap();
    // The first corner is on circle a's edge: without BOX that would pick it.
    s.input(Input::Point(draftcraft_engine::geom::Vec2::new(1.0, 0.0))).unwrap();
    // Right to left: a crossing box, so a (which it touches) is selected and b is not.
    s.input(Input::Point(draftcraft_engine::geom::Vec2::new(-2.0, 2.0))).unwrap();
    s.cmdline("").unwrap();
    assert!(!exists(&s, a));
    assert!(exists(&s, b));
}

/// BOX typed and then left unused (the objects came from a pick or a lasso instead) does not carry
/// over: the next command's first click on an object picks it.
#[test]
fn an_unused_box_ends_with_its_command() {
    let mut s = Session::new();
    let a = circle(&mut s, 0.0);
    let b = circle(&mut s, 10.0);
    s.cmdline("erase").unwrap();
    s.cmdline("box").unwrap();
    // BOX is typed, but the selection comes from a pick (a click on the object, or a lasso).
    s.input(Input::Pick(vec![b])).unwrap();
    s.cmdline("").unwrap();
    assert!(s.running.is_none() && !exists(&s, b), "ERASE ended without using BOX");
    s.cmdline("erase").unwrap();
    // A click on circle a's edge: a pick, not a window corner.
    s.input(Input::Point(draftcraft_engine::geom::Vec2::new(1.0, 0.0))).unwrap();
    s.cmdline("").unwrap();
    assert!(!exists(&s, a), "the click picked the circle");
}

#[test]
fn all_takes_layers_turned_off_but_not_frozen_ones() {
    let mut s = Session::new();
    s.execute("layer.new", &json!({"name": "Off", "current": true})).unwrap();
    let off = circle(&mut s, 0.0);
    s.execute("layer.new", &json!({"name": "Frozen", "current": true})).unwrap();
    let frozen = circle(&mut s, 10.0);
    s.execute("layer.current", &json!({"name": "0"})).ok();
    s.execute("layer.set", &json!({"name": "Off", "on": false})).unwrap();
    s.execute("layer.set", &json!({"name": "Frozen", "frozen": true})).unwrap();
    s.cmdline("erase").unwrap();
    s.cmdline("all").unwrap();
    s.cmdline("").unwrap();
    assert!(!exists(&s, off));
    assert!(exists(&s, frozen));
}

#[test]
fn question_mark_lists_the_options_and_keeps_selecting() {
    let mut s = Session::new();
    let a = circle(&mut s, 0.0);
    s.cmdline("erase").unwrap();
    s.cmdline("?").unwrap();
    assert!(s.log.iter().any(|l| l.contains("Window/Last/Crossing/BOX/ALL")), "{:?}", s.log.last());
    assert!(s.running.is_some());
    s.input(Input::Pick(vec![a])).unwrap();
    s.cmdline("").unwrap();
    assert!(!exists(&s, a));
}

fn lasso(s: &mut Session, pts: &[(f64, f64)]) {
    use draftcraft_engine::geom::Vec2;
    let (x, y) = pts[0];
    assert!(s.begin_lasso(Vec2::new(x, y)));
    for &(x, y) in &pts[1..] {
        s.lasso_to(Vec2::new(x, y));
    }
}

#[test]
fn a_lasso_dragged_right_is_a_window_and_left_a_crossing() {
    let mut s = Session::new();
    let a = circle(&mut s, 0.0);
    let b = circle(&mut s, 10.0);
    // Rightwards round a: a window lasso takes a, which is entirely inside.
    lasso(&mut s, &[(-2.0, -2.0), (2.0, -2.0), (2.0, 2.0), (-2.0, 2.0)]);
    assert_eq!(s.lasso_kind(), (false, false));
    s.finish_lasso(false).unwrap();
    assert_eq!(s.selection(), vec![a]);
    // Leftwards over half of b: a crossing lasso takes b, which it only touches.
    s.set_selection(Vec::new());
    lasso(&mut s, &[(11.5, 3.0), (9.5, 3.0), (9.5, -3.0), (11.5, -3.0)]);
    assert_eq!(s.lasso_kind(), (true, false));
    s.finish_lasso(false).unwrap();
    assert_eq!(s.selection(), vec![b]);
    // The same shape rightwards: a window, and b is not entirely inside.
    s.set_selection(Vec::new());
    lasso(&mut s, &[(9.5, 3.0), (11.5, 3.0), (11.5, -3.0), (9.5, -3.0)]);
    s.finish_lasso(false).unwrap();
    assert!(s.selection().is_empty());
}

#[test]
fn a_lasso_feeds_a_command_and_space_steps_to_fence() {
    let mut s = Session::new();
    let a = circle(&mut s, 0.0);
    let b = circle(&mut s, 10.0);
    s.cmdline("erase").unwrap();
    // A line through both circles, made a fence with Space twice (Crossing, then Fence).
    lasso(&mut s, &[(-3.0, 0.0), (5.0, 0.2), (13.0, 0.0)]);
    s.cycle_lasso_mode();
    s.cycle_lasso_mode();
    assert_eq!(s.lasso_kind(), (true, true));
    s.finish_lasso(false).unwrap();
    s.cmdline("").unwrap();
    assert!(!exists(&s, a) && !exists(&s, b));
}

#[test]
fn a_lasso_is_off_without_pickauto_4_and_a_tiny_one_is_a_click() {
    use draftcraft_engine::geom::Vec2;
    let mut s = Session::new();
    let a = circle(&mut s, 0.0);
    s.execute("setvar", &json!({"name": "PICKAUTO", "value": 1})).unwrap();
    assert!(!s.begin_lasso(Vec2::new(0.0, 0.0)));
    s.execute("setvar", &json!({"name": "PICKAUTO", "value": 5})).unwrap();
    // A press on a's edge without moving: a pick.
    assert!(s.begin_lasso(Vec2::new(1.0, 0.0)));
    s.finish_lasso(false).unwrap();
    assert_eq!(s.selection(), vec![a]);
}

#[test]
fn a_lasso_dragged_along_a_line_selects_as_a_window_corner_to_corner() {
    let mut s = Session::new();
    let a = circle(&mut s, 0.0);
    let b = circle(&mut s, 10.0);
    // Rightwards from below-left of a to above-right of a: the window round a, not b.
    lasso(&mut s, &[(-2.0, -2.0), (0.0, 0.1), (2.0, 2.0)]);
    s.finish_lasso(false).unwrap();
    assert_eq!(s.selection(), vec![a]);
    assert!(!s.selection().contains(&b));
}

/// A figure-eight lasso round two circles, ending where it began, selects both: its two lobes'
/// signed areas cancel, but it is a closed loop, not a drag along a line.
#[test]
fn a_figure_eight_lasso_selects_what_both_lobes_surround() {
    let mut s = Session::new();
    let a = circle(&mut s, 0.0);
    let b = circle(&mut s, 10.0);
    let right = [(8.0, 3.0), (12.0, 3.0), (12.0, -3.0), (8.0, -3.0)];
    let left = [(2.0, 3.0), (-2.0, 3.0), (-2.0, -3.0), (2.0, -3.0)];
    let mut pts = vec![(5.0, 0.0)];
    pts.extend(right);
    pts.push((5.0, 0.0));
    pts.extend(left);
    pts.push((5.0, 0.2));
    lasso(&mut s, &pts);
    s.finish_lasso(false).unwrap();
    let sel = s.selection();
    assert!(sel.contains(&a) && sel.contains(&b), "{sel:?}");
}
