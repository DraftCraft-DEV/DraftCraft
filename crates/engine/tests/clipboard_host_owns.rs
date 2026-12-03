//! A copy made in another app (AutoCAD LT) after a DraftCraft copy is the one pasted. The host
//! (the macOS pasteboard's change count) tells the engine when the pasteboard still holds our own
//! copy: paste then uses the exact in-app clipboard, and only a newer copy from another app
//! replaces it. Its own test binary: the hooks are process-wide.

use std::sync::atomic::{AtomicBool, Ordering};

use draftcraft_engine::{Input, Session};
use draftcraft_engine::cmd::clipboard::{self, SystemPaste};
use draftcraft_engine::doc::{Common, Drawing, EntityKind, Line, Space};
use draftcraft_engine::geom::Vec3;
use serde_json::json;

static OURS: AtomicBool = AtomicBool::new(true);
/// The tests flip the shared ownership flag, so they run one at a time.
static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn offer() -> Option<SystemPaste> {
    Some(SystemPaste::Text("Words copied in another app".into()))
}

fn owns() -> bool {
    OURS.load(Ordering::SeqCst)
}

#[test]
fn a_copy_made_in_another_app_after_ours_is_pasted_and_not_published_back() {
    let _one = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    clipboard::set_system_paste(offer);
    clipboard::set_system_owns(owns);
    let mut d = Drawing::new_metric();
    d.add(&Space::Model, Common::default(), EntityKind::Line(Line { a: Vec3::new(0.0, 0.0, 0.0), b: Vec3::new(10.0, 0.0, 0.0) })).unwrap();
    let mut s = Session::empty();
    s.open_drawing(d, "A", None);
    let hs: Vec<String> = s.doc().unwrap().model.iter().map(|e| e.handle.hex()).collect();
    s.execute("copyclip", &json!({ "handles": hs })).unwrap();

    // The pasteboard still holds what we published: the in-app copy is pasted as it is.
    OURS.store(true, Ordering::SeqCst);
    assert!(clipboard::system_clipboard_is_ours());
    assert!(!clipboard::prepare_system_paste(&mut s), "the pasteboard holds our copy: nothing to load");
    assert!(matches!(s.clipboard.first().map(|e| &e.kind), Some(EntityKind::Line(_))));
    s.execute("pasteclip", &json!({ "at": [0, 5] })).unwrap();
    assert!(matches!(s.doc().unwrap().model.iter().last().map(|e| &e.kind), Some(EntityKind::Line(_))));

    // Another app copied since: PASTECLIP pastes its copy, not our older one.
    OURS.store(false, Ordering::SeqCst);
    s.execute("pasteclip", &json!({ "at": [0, 10] })).unwrap();
    assert!(matches!(s.doc().unwrap().model.iter().last().map(|e| &e.kind), Some(EntityKind::MText(_))));
    // What came from the pasteboard has no source drawing, so the host doesn't publish it back.
    assert_eq!(s.clipboard_source.as_ref().and_then(|c| c.uid), None);
}

/// Cmd+V runs the interactive PASTECLIP (insertion point picked): it must take the other app's
/// newer copy too, both for the drag preview and for what is pasted.
#[test]
fn interactive_pasteclip_takes_another_apps_newer_copy() {
    let _one = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    clipboard::set_system_paste(offer);
    clipboard::set_system_owns(owns);
    let mut d = Drawing::new_metric();
    d.add(&Space::Model, Common::default(), EntityKind::Line(Line { a: Vec3::new(0.0, 0.0, 0.0), b: Vec3::new(10.0, 0.0, 0.0) })).unwrap();
    let mut s = Session::empty();
    s.open_drawing(d, "A", None);
    let hs: Vec<String> = s.doc().unwrap().model.iter().map(|e| e.handle.hex()).collect();
    s.execute("copyclip", &json!({ "handles": hs })).unwrap();
    assert!(s.clipboard_source.as_ref().is_some_and(|c| c.uid.is_some()));

    OURS.store(false, Ordering::SeqCst);
    s.cmdline("pasteclip").unwrap();
    assert!(matches!(s.clipboard.first().map(|e| &e.kind), Some(EntityKind::MText(_))), "the drag shows the other app's copy");
    s.input(Input::Point(draftcraft_engine::geom::Vec2::new(0.0, 20.0))).unwrap();
    assert!(matches!(s.doc().unwrap().model.iter().last().map(|e| &e.kind), Some(EntityKind::MText(_))), "and pastes it");
}
