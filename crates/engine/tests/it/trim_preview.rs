//! While TRIM or EXTEND waits for a pick, the object under the cursor shows what the click would
//! do to it: the piece TRIM would take away, or the object as EXTEND would leave it (#216). Every
//! case is checked against the click itself.

use draftcraft_engine::Session;
use draftcraft_engine::doc::{Drawing, Entity, EntityKind, Handle, Space};
use draftcraft_engine::geom::{Bounds2, Vec2};
use serde_json::{Value, json};

fn session() -> Session {
    let mut s = Session::empty();
    s.open_drawing(Drawing::new_metric(), "Trim preview", None);
    s
}

fn add(s: &mut Session, cmd: &str, p: Value) -> Handle {
    let r = s.execute(cmd, &p).unwrap();
    let h = r.get("handle").or_else(|| r["handles"].get(0)).and_then(Value::as_str).unwrap();
    Handle::parse_hex(h).unwrap()
}

fn length(k: &EntityKind) -> f64 {
    k.prims()
        .iter()
        .map(|p| match p {
            draftcraft_engine::doc::Prim::Seg(s) => s.len(),
            draftcraft_engine::doc::Prim::Circle(c) => std::f64::consts::TAU * c.radius,
            draftcraft_engine::doc::Prim::Ellipse(e) => e.length(),
            draftcraft_engine::doc::Prim::Spline(s) => s.length(),
            _ => 0.0,
        })
        .sum()
}

fn total(s: &Session) -> f64 {
    s.doc().unwrap().space(&Space::Model).unwrap().iter().map(|e| length(&e.kind)).sum()
}

fn removed(s: &Session, h: Handle, at: (f64, f64)) -> Option<Entity> {
    let (removed, becomes) = s.pick_preview(h, Vec2::new(at.0, at.1)).expect("TRIM previews its picks");
    assert!(becomes.is_none());
    removed
}

/// The preview at `at` is what the click takes: as long, and the pick lies on it.
fn matches_the_click(s: &mut Session, h: Handle, at: (f64, f64)) -> EntityKind {
    let shown = removed(s, h, at).expect("a piece to take away");
    let before = total(s);
    s.cmdline(&format!("{},{}", at.0, at.1)).unwrap();
    let gone = before - total(s);
    assert!((length(&shown.kind) - gone).abs() < 1e-3 * (1.0 + gone), "shown {} but the click took {gone}", length(&shown.kind));
    let p = Vec2::new(at.0, at.1);
    let near = draftcraft_engine::select::entity_distance(s.doc().unwrap(), &shown, p, 1e-3);
    assert!(near < 0.01, "the piece shown is {near} from the pick");
    shown.kind
}

#[test]
fn the_piece_of_a_line_inside_a_circle_is_shown_and_then_the_arc_beside_it() {
    let mut s = session();
    let circle = add(&mut s, "circle", json!({"center": [100, 50], "radius": 20}));
    let line = add(&mut s, "line", json!({"points": [[100, 10], [100, 90]]}));
    s.start("trim").unwrap();
    let k = matches_the_click(&mut s, line, (100.0, 50.0));
    let EntityKind::Line(l) = k else { panic!("{k:?}") };
    let b = Bounds2::new(l.a.xy(), l.b.xy());
    assert!((b.min.y - 30.0).abs() < 1e-9 && (b.max.y - 70.0).abs() < 1e-9, "{b:?}");
    // The line trimmed: of the circle, the half under the cursor.
    let k = matches_the_click(&mut s, circle, (120.0, 50.0));
    assert!(matches!(k, EntityKind::Arc(_)));
}

#[test]
fn every_kind_of_object_shows_the_piece_the_click_takes() {
    // (the command that draws it, its parameters, the cutting lines' x, the pick)
    let cases: Vec<(&str, Value, Vec<f64>, (f64, f64))> = vec![
        ("arc", json!({"center": [0, 0], "radius": 10, "start": 0, "end": 180}), vec![-3.0, 4.0], (0.0, 10.0)),
        ("arc", json!({"center": [0, 0], "radius": 10, "start": 0, "end": 180}), vec![4.0], (-10.0, 0.0)),
        ("ellipse", json!({"center": [0, 0], "major": [10, 0], "ratio": 0.5}), vec![-3.0, 4.0], (0.0, 5.0)),
        ("pline", json!({"vertices": [[-10, 0], [10, 0], [10, 10]]}), vec![-3.0, 4.0], (0.0, 0.0)),
        ("pline", json!({"vertices": [[-10, 0], [10, 0], [10, 10], [-10, 10]], "closed": true}), vec![-3.0, 4.0], (0.0, 0.0)),
        ("spline", json!({"fit": [[-10, 0], [-4, 3], [3, -2], [10, 0]]}), vec![-6.0, 7.0], (-4.0, 3.0)),
    ];
    for (cmd, p, cuts, at) in cases {
        let mut s = session();
        let h = add(&mut s, cmd, p.clone());
        for x in cuts {
            add(&mut s, "line", json!({"points": [[x, -50], [x, 50]]}));
        }
        s.start("trim").unwrap();
        assert!(removed(&s, h, at).is_some(), "{cmd} {p}");
        matches_the_click(&mut s, h, at);
    }
}

#[test]
fn an_object_no_edge_meets_is_shown_going_whole_and_a_locked_one_not_at_all() {
    let mut s = session();
    let line = add(&mut s, "line", json!({"points": [[0, 0], [10, 0]]}));
    s.start("trim").unwrap();
    // A Quick-mode trim erases it.
    assert!((length(&removed(&s, line, (5.0, 0.0)).unwrap().kind) - 10.0).abs() < 1e-9);
    s.cancel();
    s.execute("layer.set", &json!({"name": "0", "locked": true})).unwrap();
    s.start("trim").unwrap();
    assert!(removed(&s, line, (5.0, 0.0)).is_none(), "the click would change nothing");
}

#[test]
fn extend_shows_the_object_run_on() {
    let mut s = session();
    let line = add(&mut s, "line", json!({"points": [[0, 0], [10, 0]]}));
    add(&mut s, "line", json!({"points": [[25, -5], [25, 5]]}));
    s.start("extend").unwrap();
    let (gone, becomes) = s.pick_preview(line, Vec2::new(9.0, 0.0)).unwrap();
    assert!(gone.is_none());
    assert!((length(&becomes.unwrap().kind) - 25.0).abs() < 1e-9);
    // Its other end meets nothing.
    assert!(matches!(s.pick_preview(line, Vec2::new(1.0, 0.0)), Some((None, None))));
}

#[test]
fn other_commands_highlight_the_object_whole() {
    let mut s = session();
    let line = add(&mut s, "line", json!({"points": [[0, 0], [10, 0]]}));
    assert!(s.pick_preview(line, Vec2::new(5.0, 0.0)).is_none());
    s.start("erase").unwrap();
    assert!(s.pick_preview(line, Vec2::new(5.0, 0.0)).is_none());
}
