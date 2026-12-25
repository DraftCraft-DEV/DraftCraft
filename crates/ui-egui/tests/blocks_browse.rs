//! The Blocks palette's Browse (`ui.blocks.browse`) and `~` at -INSERT's block name prompt: the
//! file dialog chooses a drawing (DWG or DXF); Libraries shows it, first the whole drawing, which
//! INSERT's file form inserts, then the blocks in it; Recent remembers it. With FILEDIA 0, or where
//! there is no file dialog, the path is typed. A program's `~` never opens the dialog.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use draftcraft_engine::cmd::file::{IoHooks, set_io};
use draftcraft_engine::doc::geom::Vec3;
use draftcraft_engine::doc::{Block, Circle, Drawing, Entity, EntityKind, Handle, Line};
use draftcraft_engine::geom::Vec2;
use draftcraft_engine::{Input, Session};
use draftcraft_ui_egui::{CadApp, Services};
use egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::{Value, json};

#[path = "support/temp_dir.rs"]
mod temp_dir;

use temp_dir::TempDir;

/// Test drawings: any file holds a line in model space and the blocks BOLT and NUT.
fn read(_bytes: &[u8], _name: &str) -> Result<Drawing, String> {
    let mut d = Drawing::new_imperial();
    d.model.push(Entity::new(Handle(0x60), EntityKind::Line(Line { a: Vec3::ZERO, b: Vec3::new(10.0, 0.0, 0.0) })));
    for (name, h) in [("BOLT", 0x70), ("NUT", 0x71)] {
        let mut b = Block::new(name);
        b.entities.push(Entity::new(Handle(h), EntityKind::Circle(Circle { center: Vec3::ZERO, radius: 1.0 })));
        d.blocks.insert(name.into(), Arc::new(b));
    }
    Ok(d)
}

fn hooks() {
    set_io(IoHooks { read, write: |_, _| Err("no writer in this test".into()), plot: None });
}

/// An app whose file dialog answers `picked`, and how often the dialog was shown.
fn app_with_dialog(picked: Option<String>) -> (CadApp, Arc<AtomicUsize>) {
    let shown = Arc::new(AtomicUsize::new(0));
    let counter = shown.clone();
    let pick = move |label: &str, exts: &[&str]| {
        assert_eq!((label, exts), ("Drawings (DWG, DXF)", &["dwg", "dxf"][..]), "the dialog offers drawings");
        counter.fetch_add(1, Ordering::SeqCst);
        picked.clone()
    };
    (CadApp::new(Session::new(), Services { pick_file: Some(Box::new(pick)), ..Services::default() }), shown)
}

/// The whole app, the Blocks palette open.
fn harness(mut app: CadApp) -> Harness<'static, CadApp> {
    app.run("ui.toggle.palettes", json!({ "on": true })).unwrap();
    app.run("blockspalette", json!({})).unwrap();
    // The palette alone in its dock, tall enough for every tile.
    app.run("ui.dock", json!({ "operation": "close", "panel": "properties" })).unwrap();
    let mut h = Harness::builder().with_size(vec2(1400.0, 900.0)).build_ui_state(
        |ui, app: &mut CadApp| {
            app.logic(&ui.ctx().clone());
            app.ui(ui);
        },
        app,
    );
    h.run_steps(4);
    h
}

fn palette_prefs(app: &CadApp) -> Value {
    let prefs: Value = serde_json::from_str(&app.prefs_json()).unwrap();
    prefs["blocksPalette"].clone()
}

fn references(app: &CadApp) -> Vec<(String, f64, f64)> {
    app.session
        .doc()
        .unwrap()
        .model
        .iter()
        .filter_map(|e| match &e.kind {
            EntityKind::Insert(i) => Some((i.block.clone(), i.insert.x, i.insert.y)),
            _ => None,
        })
        .collect()
}

/// Answer INSERT's point, scale and rotation prompts.
fn place(h: &mut Harness<'static, CadApp>, at: Vec2) {
    let app = h.state_mut();
    assert!(app.session.prompt_text().contains("insertion point"), "{} {:?}", app.session.prompt_text(), app.session.log);
    for i in [Input::Point(at), Input::Enter, Input::Enter, Input::Enter] {
        app.session.input(i).unwrap();
    }
    assert!(app.session.running.is_none(), "{}", app.session.prompt_text());
    h.run_steps(2);
}

#[test]
fn browse_lists_the_drawing_whole_then_its_blocks_and_recent_remembers_it() {
    hooks();
    let dir = TempDir::new("blocks-browse");
    let path = dir.file("parts.dxf", "parts");
    let (app, shown) = app_with_dialog(Some(path.clone()));
    let mut h = harness(app);
    h.get_by_label("Browse for a drawing to insert").click();
    h.run_steps(3);
    assert_eq!(shown.load(Ordering::SeqCst), 1, "the file dialog, once");
    // Libraries: the whole drawing first, then its blocks.
    h.get_by_label("Whole drawing: parts.dxf");
    h.get_by_label("BOLT");
    h.get_by_label("NUT");
    let st = palette_prefs(h.state());
    assert_eq!(st["tab"], "Libraries");
    assert_eq!(st["recent"][0], json!({ "name": "parts", "file": path, "whole": true }), "Recent remembers the drawing");

    // The whole drawing inserts it with INSERT's file form: a block named after the file.
    h.get_by_label("Whole drawing: parts.dxf").click();
    h.run_steps(2);
    place(&mut h, Vec2::new(5.0, 5.0));
    assert!(h.state().session.doc().unwrap().block("parts").is_some(), "the file became block parts");
    assert_eq!(references(h.state()), vec![("parts".into(), 5.0, 5.0)]);

    // A block in it is copied into the drawing and inserted.
    h.get_by_label("BOLT").click();
    h.run_steps(2);
    place(&mut h, Vec2::new(20.0, 0.0));
    assert!(references(h.state()).contains(&("BOLT".into(), 20.0, 0.0)));
    let st = palette_prefs(h.state());
    assert_eq!(st["recent"][0], json!({ "name": "BOLT", "file": path }));
    assert_eq!(st["recent"][1]["whole"], true);

    // Recent shows the drawing by its file name and inserts it again; the block it made is
    // asked about before it is redefined, as when the path is typed.
    h.get_by_label("Recent").click();
    h.run_steps(2);
    h.get_by_label("parts.dxf").click();
    h.run_steps(2);
    assert!(h.state().session.prompt_text().contains("Redefine"), "{}", h.state().session.prompt_text());
    h.state_mut().session.cancel();
    h.run_steps(2);

    // A dialog closed without a file changes nothing.
    let (app, shown) = app_with_dialog(None);
    let mut h = harness(app);
    h.get_by_label("Browse for a drawing to insert").click();
    h.run_steps(3);
    assert_eq!(shown.load(Ordering::SeqCst), 1);
    assert!(h.query_by_label("Whole drawing: parts.dxf").is_none());
    assert_eq!(palette_prefs(h.state())["recent"], json!([]));
}

#[test]
fn with_filedia_0_or_no_file_dialog_the_path_is_typed() {
    hooks();
    let dir = TempDir::new("blocks-browse-typed");
    let path = dir.file("parts.dxf", "parts");
    // FILEDIA 0: the dialog is not shown; the path field takes the typed path.
    let (mut app, shown) = app_with_dialog(Some(path.clone()));
    app.run("setvar", json!({ "name": "FILEDIA", "value": 0 })).unwrap();
    let mut h = harness(app);
    h.get_by_label("Browse for a drawing to insert").click();
    h.run_steps(3);
    assert_eq!(shown.load(Ordering::SeqCst), 0, "FILEDIA 0: no file dialog");
    h.get_by_label("Type the drawing's path, then press Enter.");
    // The path field has the keyboard focus.
    h.input_mut().events.push(egui::Event::Text(path.clone()));
    h.run_steps(1);
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    h.get_by_label("Whole drawing: parts.dxf");
    h.get_by_label("NUT");
    assert_eq!(palette_prefs(h.state())["recent"][0]["file"], json!(path));

    // A program's call never opens the file dialog, FILEDIA 1 or not.
    let (mut app, shown) = app_with_dialog(Some(path.clone()));
    assert_eq!(app.run("ui.blocks.browse", json!({})).unwrap(), json!({ "typed": true }));
    assert_eq!(shown.load(Ordering::SeqCst), 0, "no dialog for a program");

    // No file dialog here (the browser): the same, through the command.
    let mut app = CadApp::new(Session::new(), Services::default());
    assert_eq!(app.run("ui.blocks.browse", json!({})).unwrap(), json!({ "typed": true }));
    let r = app.run("ui.blocks.browse", json!({ "path": path })).unwrap();
    assert_eq!(r, json!({ "file": path, "blocks": ["BOLT", "NUT"] }));
    assert_eq!(palette_prefs(&app)["recent"][0], json!({ "name": "parts", "file": path, "whole": true }));
    // Hostile parameters are refused, and a file that can't be read is reported.
    for bad in [json!({ "path": 5 }), json!({ "path": ["a"] }), json!({ "path": true })] {
        assert!(app.run("ui.blocks.browse", bad.clone()).is_err(), "{bad}");
    }
    assert!(app.run("ui.blocks.browse", json!({ "path": "/no/such/part.dxf" })).is_err());
    assert_eq!(palette_prefs(&app)["recent"].as_array().map(Vec::len), Some(1), "an unreadable file is not remembered");
}

#[test]
fn tilde_at_the_block_name_prompt_opens_the_file_dialog_once() {
    hooks();
    let dir = TempDir::new("insert-tilde-dialog");
    let path = dir.file("parts.dxf", "parts");
    // FILEDIA 0 does not matter for `~`.
    let (mut app, shown) = app_with_dialog(Some(path));
    app.run("setvar", json!({ "name": "FILEDIA", "value": 0 })).unwrap();
    app.cmdline("-INSERT");
    app.cmdline("~");
    let mut h = harness(app);
    h.run_steps(3);
    assert_eq!(shown.load(Ordering::SeqCst), 1, "the file dialog, once");
    place(&mut h, Vec2::new(1.0, 2.0));
    assert_eq!(references(h.state()), vec![("parts".into(), 1.0, 2.0)]);

    // Closed without a file: the block name is asked again, and the dialog is not shown again.
    let (mut app, shown) = app_with_dialog(None);
    app.cmdline("-INSERT ~");
    let mut h = harness(app);
    h.run_steps(5);
    assert_eq!(shown.load(Ordering::SeqCst), 1);
    assert!(h.state().session.prompt_text().contains("block name"), "{}", h.state().session.prompt_text());

    // A script cannot answer a dialog: it is asked for the file name at the command line.
    let (mut app, shown) = app_with_dialog(Some("never.dxf".into()));
    app.session.script("-INSERT ~\n").unwrap();
    let mut h = harness(app);
    h.run_steps(5);
    assert_eq!(shown.load(Ordering::SeqCst), 0, "no file dialog for a script");
    assert!(h.state().session.prompt_text().contains("Enter drawing file name"), "{}", h.state().session.prompt_text());

    // Where there is no file dialog the path is typed at that prompt.
    let mut app = CadApp::new(Session::new(), Services::default());
    app.cmdline("-INSERT ~");
    let mut h = harness(app);
    h.run_steps(3);
    assert!(h.state().session.prompt_text().contains("Enter drawing file name"), "{}", h.state().session.prompt_text());
}
