//! A host reader for the system clipboard (no ownership check installed). Its own test binary:
//! the hook is process-wide, and the other clipboard tests paste without one.

use draftcraft_engine::Session;
use draftcraft_engine::cmd::clipboard;
use draftcraft_engine::doc::{Common, Drawing, EntityKind, Line, Space};
use draftcraft_engine::geom::Vec3;
use serde_json::json;

fn offer() -> Option<clipboard::SystemPaste> {
    Some(clipboard::SystemPaste::Text("Alpha\nBeta".into()))
}

#[test]
fn system_paste_hook_can_offer_text_or_drawing() {
    clipboard::set_system_paste(offer);
    let mut s = Session::empty();
    s.open_drawing(Drawing::new_metric(), "A", None);
    // Before Paste, the engine prepares a system paste; here we call it directly.
    assert!(clipboard::prepare_system_paste(&mut s));
    assert_eq!(s.clipboard.len(), 1);
    // PASTECLIP should insert an MTEXT at the given point.
    let r = s.execute("pasteclip", &json!({ "at": [1, 2] })).unwrap();
    assert_eq!(r["handles"].as_array().map(Vec::len), Some(1));
}

/// Without a host check of who owns the system clipboard, a copy from an open drawing is always
/// what PASTECLIP pastes (the system clipboard offer is not read over it).
#[test]
fn without_a_host_ownership_check_the_in_app_copy_wins() {
    clipboard::set_system_paste(offer);
    let mut d = Drawing::new_metric();
    d.add(&Space::Model, Common::default(), EntityKind::Line(Line { a: Vec3::new(0.0, 0.0, 0.0), b: Vec3::new(10.0, 0.0, 0.0) })).unwrap();
    let mut s = Session::empty();
    s.open_drawing(d, "A", None);
    let hs: Vec<String> = s.doc().unwrap().model.iter().map(|e| e.handle.hex()).collect();
    s.execute("copyclip", &json!({ "handles": hs })).unwrap();
    assert!(!clipboard::prepare_system_paste(&mut s));
    s.cmdline("pasteclip").unwrap();
    assert!(matches!(s.clipboard.first().map(|e| &e.kind), Some(EntityKind::Line(_))), "still the drawing's copy");
}
