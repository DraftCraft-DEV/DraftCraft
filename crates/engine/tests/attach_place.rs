use draftcraft_engine::{Session, doc::EntityKind};
use serde_json::json;

fn hooks() {
    draftcraft_engine::cmd::file::set_image_decoder(|b| draftcraft_io::raster::decode(b).map_err(|e| e.to_string()));
    draftcraft_engine::cmd::file::set_pdf_hooks(draftcraft_engine::cmd::file::PdfHooks {
        pages: |b| draftcraft_io::pdf_read::pages(b).map_err(|e| e.to_string()),
        rasterize: |b, page, dpi| draftcraft_io::pdf_read::rasterize(b, page, dpi).map_err(|e| e.to_string()),
        import: draftcraft_io::pdf_read::import_flat,
    });
}

fn last_kind(s: &Session) -> EntityKind {
    s.doc().unwrap().model.last().unwrap().kind.clone()
}

#[test]
fn imageattach_interactive_accepts_programmed_values() {
    hooks();
    let mut s = Session::new();
    // Start interactive IMAGEATTACH and feed path, pathType, at, width, rotation
    s.start("imageattach").unwrap();
    // A small PNG from the repository, read from its full path though only the name is stored
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/app-icon/draftcraft-64.png");
    s.cmdline(path).unwrap();
    s.cmdline("None").unwrap(); // store only file name
    s.cmdline("0,0").unwrap(); // at
    s.cmdline("4").unwrap(); // width
    s.cmdline("15").unwrap(); // rotation
    assert!(s.running.is_none(), "imageattach finished");
    match last_kind(&s) {
        EntityKind::Image(i) => {
            assert!(i.path.ends_with("draftcraft-64.png"), "path stored");
            let ang = i.u.y.atan2(i.u.x);
            assert!((ang - 15f64.to_radians()).abs() < 1e-6, "rotation set");
        }
        k => panic!("not an image: {k:?}"),
    }
}

#[test]
fn imageattach_interactive_picks_scale_and_rotation() {
    hooks();
    let mut s = Session::new();
    s.start("imageattach").unwrap();
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/app-icon/draftcraft-64.png");
    s.cmdline(path).unwrap();
    s.cmdline("Full").unwrap();
    s.cmdline("1,1").unwrap(); // insertion
    s.cmdline("4,1").unwrap(); // width by point: 3 units
    s.cmdline("1,2").unwrap(); // rotation by point: 90 degrees from +x
    assert!(s.running.is_none(), "imageattach finished");
    match last_kind(&s) {
        EntityKind::Image(i) => {
            assert!((i.insert.x - 1.0).abs() < 1e-9 && (i.insert.y - 1.0).abs() < 1e-9);
            let ang = i.u.y.atan2(i.u.x);
            assert!((ang - 90f64.to_radians()).abs() < 1e-6, "rotation from point");
        }
        k => panic!("not an image"),
    }
}

#[test]
fn pdfattach_interactive_programmed_values() {
    // Create a tiny one-page PDF via engine PREVIEW (model to PDF) and attach it.
    hooks();
    let mut s = Session::new();
    s.execute("line", &json!({"points":[[0,0],[10,0]]})).unwrap();
    let pdf = draftcraft_io::pdf(&s.doc().unwrap(), &draftcraft_engine::doc::Space::Model, &draftcraft_io::PdfOptions::default()).unwrap();
    // A folder with a space and a non-ASCII file name, as on an iCloud Desktop.
    let dir = std::env::temp_dir().join(format!("attach-place-{}/Mobile Documents", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("£20 plan.pdf");
    std::fs::write(&path, &pdf).unwrap();

    s.start("pdfattach").unwrap();
    s.cmdline(&path.to_string_lossy()).unwrap();
    s.cmdline("Relative").unwrap();
    s.cmdline("1").unwrap(); // page
    s.cmdline("0,0").unwrap(); // at
    s.cmdline("25.4").unwrap(); // scale
    s.cmdline("0").unwrap(); // rotation
    assert!(s.running.is_none(), "pdfattach finished");
    match last_kind(&s) {
        EntityKind::Image(i) => {
            assert!(i.underlay.is_some(), "underlay");
        }
        k => panic!("not an underlay"),
    }
}

