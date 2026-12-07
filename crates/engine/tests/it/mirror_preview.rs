//! MIRROR keeps showing the mirrored copy at "Erase source objects?" (#153): the copy used to
//! vanish as soon as the second point of the mirror line was picked.

use draftcraft_engine::doc::EntityKind;
use draftcraft_engine::geom::Vec2;
use draftcraft_engine::{Input, Session};
use serde_json::json;

/// The line's ends in the preview or drag, whatever the cursor does.
fn mirrored_ends(s: &Session, cursor: Vec2) -> (Vec<(Vec2, Vec2)>, usize) {
    let lines: Vec<(Vec2, Vec2)> = s
        .preview(cursor)
        .into_iter()
        .filter_map(|e| match e.kind {
            EntityKind::Line(l) => Some((l.a.xy(), l.b.xy())),
            _ => None,
        })
        .collect();
    let (drag, extra) = s.drag(cursor).expect("MIRROR drags the selection");
    assert_eq!(drag.handles.len(), 1);
    let (a, b) = (drag.matrix.apply(Vec2::new(2.0, 0.0)), drag.matrix.apply(Vec2::new(5.0, 0.0)));
    let mut out = lines;
    out.push((a, b));
    (out, extra.len())
}

fn near(p: Vec2, x: f64, y: f64) -> bool {
    (p.x - x).abs() < 1e-9 && (p.y - y).abs() < 1e-9
}

#[test]
fn the_mirrored_copy_stays_visible_until_keep_or_erase_is_answered() {
    let mut s = Session::new();
    s.execute("line", &json!({ "points": [[2, 0], [5, 0]] })).unwrap();
    let handle = s.doc().unwrap().model.iter().next().unwrap().handle;
    s.set_selection(vec![handle]);
    s.start("mirror").unwrap();
    s.input(Input::Point(Vec2::new(0.0, 0.0))).unwrap();
    s.input(Input::Point(Vec2::new(0.0, 10.0))).unwrap();
    assert!(s.prompt_text().contains("Erase source objects"), "{}", s.prompt_text());

    // The cursor wanders off: the copy stays mirrored about the line that was picked (x = 0),
    // and the rubber band from the first point to the cursor is gone.
    for cursor in [Vec2::new(30.0, -7.0), Vec2::new(-4.0, 12.0)] {
        let (ends, extra) = mirrored_ends(&s, cursor);
        assert!(!ends.is_empty(), "nothing shown at the Yes/No prompt");
        for (a, b) in &ends {
            assert!(near(*a, -2.0, 0.0) && near(*b, -5.0, 0.0), "{ends:?}");
        }
        assert_eq!(extra, 0);
    }

    // No: the copy is made where it was shown, the original stays.
    s.input(Input::Keyword("No".into())).unwrap();
    assert_eq!(s.prompt_text(), "Command:");
    let lines: Vec<(Vec2, Vec2)> = s
        .doc()
        .unwrap()
        .model
        .iter()
        .filter_map(|e| match &e.kind {
            EntityKind::Line(l) => Some((l.a.xy(), l.b.xy())),
            _ => None,
        })
        .collect();
    assert_eq!(lines.len(), 2);
    assert!(lines.iter().any(|(a, b)| near(*a, -2.0, 0.0) && near(*b, -5.0, 0.0)), "{lines:?}");
    // Nothing is left to preview once MIRROR has finished.
    assert!(s.preview(Vec2::new(1.0, 1.0)).is_empty());
}
