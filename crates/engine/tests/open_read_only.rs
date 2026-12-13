//! A drawing opened read-only (OPEN `readOnly`, Open Read-Only on the Start page) is never saved
//! over its file; SAVEAS saves it elsewhere and makes it an ordinary drawing.

use draftcraft_engine::Session;
use draftcraft_engine::cmd::file::{IoHooks, set_io};
use serde_json::json;

fn hooks() {
    set_io(IoHooks {
        read: |b, n| draftcraft_io::read(b, n).map_err(|e| e.to_string()),
        write: |d, n| draftcraft_io::write(d, n).map_err(|e| e.to_string()),
        plot: None,
    });
}

fn temp_dir(tag: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("draftcraft-ro-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn a_read_only_drawing_is_not_saved_over_its_file() {
    hooks();
    let dir = temp_dir("save");
    let file = dir.join("plan.dxf");
    let path = file.to_string_lossy().to_string();
    let mut s = Session::new();
    s.execute("line", &json!({ "points": [[0, 0], [10, 0]] })).unwrap();
    s.execute("saveas", &json!({ "path": path })).unwrap();
    let before = std::fs::read(&file).unwrap();

    s.execute("open", &json!({ "path": path, "readOnly": true })).unwrap();
    assert!(s.state().unwrap().read_only);
    s.execute("circle", &json!({ "center": [0, 0], "radius": 5 })).unwrap();
    assert!(s.execute("qsave", &json!({})).is_err(), "QSAVE must refuse a read-only drawing");
    assert!(s.execute("saveas", &json!({ "path": path })).is_err(), "SAVEAS over its own file too");
    assert_eq!(std::fs::read(&file).unwrap(), before, "the file is untouched");

    let copy = dir.join("copy.dxf").to_string_lossy().to_string();
    s.execute("saveas", &json!({ "path": copy })).unwrap();
    assert!(!s.state().unwrap().read_only, "saved elsewhere, it is an ordinary drawing");
    s.execute("qsave", &json!({})).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_ordinary_open_is_not_read_only() {
    hooks();
    let dir = temp_dir("plain");
    let path = dir.join("plain.dxf").to_string_lossy().to_string();
    let mut s = Session::new();
    s.execute("line", &json!({ "points": [[0, 0], [1, 1]] })).unwrap();
    s.execute("saveas", &json!({ "path": path })).unwrap();
    s.execute("open", &json!({ "path": path })).unwrap();
    assert!(!s.state().unwrap().read_only);
    s.execute("qsave", &json!({})).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}
