//! IMAGEATTACH and PDFATTACH at their prompts (-IMAGEATTACH typed, a script, the attach dialogs'
//! "Specify on screen") and the path type the file is saved with: the whole path, the way from the
//! drawing's folder, or the file name.

use std::path::{Path, PathBuf};

use draftcraft_engine::cmd::file::{IoHooks, set_io};
use draftcraft_engine::doc::{Drawing, EntityKind, Image, Raster};
use draftcraft_engine::{Session, doc::Space};
use serde_json::json;

fn hooks() {
    set_io(IoHooks {
        read: |b, name| draftcraft_io::read(b, name).map_err(|e| e.to_string()),
        write: |d, name| draftcraft_io::write(d, name).map_err(|e| e.to_string()),
        plot: None,
    });
    draftcraft_engine::cmd::file::set_image_decoder(|b| draftcraft_io::raster::decode(b).map_err(|e| e.to_string()));
    draftcraft_engine::cmd::file::set_pdf_hooks(draftcraft_engine::cmd::file::PdfHooks {
        pages: |b| draftcraft_io::pdf_read::pages(b).map_err(|e| e.to_string()),
        rasterize: |b, page, dpi| draftcraft_io::pdf_read::rasterize(b, page, dpi).map_err(|e| e.to_string()),
        rasterize_region: |b, page, ppp, r| draftcraft_io::pdf_read::rasterize_region(b, page, ppp, r).map_err(|e| e.to_string()),
        import: draftcraft_io::pdf_read::import_flat,
    });
}

/// A fresh folder for one test.
fn folder(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("draftcraft-attach-place-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A PNG file of 4 x 2 pixels.
fn png() -> Vec<u8> {
    let px: Vec<u8> = (0..8u8).flat_map(|i| [i * 30, 255 - i * 30, 7, 255]).collect();
    draftcraft_io::raster::encode_png(&Raster::new(4, 2, px).unwrap()).unwrap()
}

/// A one-page PDF file at `path`.
fn pdf(path: &Path) {
    pdf_of_line(path, [10, 0]);
}

/// A one-page PDF file at `path` showing a line from the origin to `to`.
fn pdf_of_line(path: &Path, to: [i32; 2]) {
    let mut s = Session::new();
    s.execute("line", &json!({"points": [[0, 0], to]})).unwrap();
    let bytes = draftcraft_io::pdf(s.doc().unwrap(), &Space::Model, &draftcraft_io::PdfOptions::default()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

/// The pixels the drawing shows for image or underlay `i`.
fn shown(s: &Session, i: &Image) -> Option<Vec<u8>> {
    s.doc().unwrap().rasters.get(&i.raster_key()).map(|r| r.rgba().to_vec())
}

/// The first page of the PDF file at `path`, rendered at `dpi`.
fn page_pixels(path: &Path, dpi: f64) -> Option<Vec<u8>> {
    Some(draftcraft_io::pdf_read::rasterize(&std::fs::read(path).unwrap(), 0, dpi).unwrap().rgba().to_vec())
}

fn images(s: &Session) -> Vec<Image> {
    s.doc().unwrap().model.iter().filter_map(|e| if let EntityKind::Image(i) = &e.kind { Some(i.clone()) } else { None }).collect()
}

fn last_image(s: &Session) -> Image {
    images(s).pop().expect("an image")
}

fn prompt(s: &Session) -> String {
    s.current_prompt().map(|p| p.message).unwrap_or_default()
}

fn open(s: &mut Session, path: &Path) {
    s.execute("open", &json!({ "path": path.to_string_lossy() })).unwrap();
}

fn asset_png() -> &'static str {
    concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/app-icon/draftcraft-64.png")
}

#[test]
fn imageattach_interactive_accepts_programmed_values() {
    hooks();
    let mut s = Session::new();
    // Start interactive IMAGEATTACH and feed path, pathType, at, width, rotation
    s.start("imageattach").unwrap();
    // A small PNG from the repository, read from its full path though only the name is stored
    s.cmdline(asset_png()).unwrap();
    s.cmdline("None").unwrap(); // store only file name
    s.cmdline("0,0").unwrap(); // at
    s.cmdline("4").unwrap(); // width
    s.cmdline("15").unwrap(); // rotation
    assert!(s.running.is_none(), "imageattach finished");
    let i = last_image(&s);
    assert_eq!(i.path, "draftcraft-64.png", "path stored");
    let ang = i.u.y.atan2(i.u.x);
    assert!((ang - 15f64.to_radians()).abs() < 1e-6, "rotation set");
    assert!((i.u.x.hypot(i.u.y) * i.size.x - 4.0).abs() < 1e-9, "4 units wide");
}

#[test]
fn imageattach_interactive_picks_scale_and_rotation() {
    hooks();
    let mut s = Session::new();
    s.start("imageattach").unwrap();
    s.cmdline(asset_png()).unwrap();
    s.cmdline("Full").unwrap();
    s.cmdline("1,1").unwrap(); // insertion
    s.cmdline("4,1").unwrap(); // width by point: 3 units
    s.cmdline("1,2").unwrap(); // rotation by point: 90 degrees from +x
    assert!(s.running.is_none(), "imageattach finished");
    let i = last_image(&s);
    assert!((i.insert.x - 1.0).abs() < 1e-9 && (i.insert.y - 1.0).abs() < 1e-9);
    assert!((i.u.x.hypot(i.u.y) * i.size.x - 3.0).abs() < 1e-9, "3 units wide");
    let ang = i.u.y.atan2(i.u.x);
    assert!((ang - 90f64.to_radians()).abs() < 1e-6, "rotation from point");
}

#[test]
fn pdfattach_interactive_programmed_values() {
    hooks();
    let mut s = Session::new();
    // A folder with a space and a non-ASCII file name, as on an iCloud Desktop.
    let dir = folder("pdf").join("Mobile Documents");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("£20 plan.pdf");
    pdf(&path);

    s.start("pdfattach").unwrap();
    s.cmdline(&path.to_string_lossy()).unwrap();
    s.cmdline("Relative").unwrap();
    s.cmdline("1").unwrap(); // page
    s.cmdline("0,0").unwrap(); // at
    s.cmdline("25.4").unwrap(); // scale
    s.cmdline("0").unwrap(); // rotation
    assert!(s.running.is_none(), "pdfattach finished");
    let i = last_image(&s);
    assert!(i.underlay.is_some(), "underlay");
    // A drawing not saved yet has no folder to start a relative path from: the whole path.
    assert_eq!(i.path, path.to_string_lossy());
}

#[test]
fn the_path_type_prompt_offers_its_options_once_and_enter_takes_the_defaults() {
    hooks();
    let mut s = Session::new();
    // Typed with a dash, as AutoCAD's command-line forms of dialog commands are.
    s.cmdline("-imageattach").unwrap();
    assert_eq!(prompt(&s), "Enter image file path");
    s.cmdline(&format!("\"{}\"", asset_png())).unwrap(); // quoted, as copied from a file manager
    assert_eq!(s.current_prompt().unwrap().display(), "Path type [Full/Relative/None] <Full>:");
    s.cmdline("").unwrap();
    s.cmdline("2,3").unwrap();
    assert_eq!(s.current_prompt().unwrap().display(), "Specify width <1>:");
    s.cmdline("").unwrap();
    assert_eq!(s.current_prompt().unwrap().display(), "Specify rotation angle <0>:");
    s.cmdline("").unwrap();
    assert!(s.running.is_none());
    let i = last_image(&s);
    assert_eq!(i.path, asset_png(), "Full keeps a whole path as given");
    assert!((i.u.x * i.size.x - 1.0).abs() < 1e-9 && i.u.y == 0.0, "1 unit wide, not turned: {:?}", i.u);
}

#[test]
fn esc_leaves_nothing_attached_and_attaching_is_one_undo_step() {
    hooks();
    let mut s = Session::new();
    s.start("imageattach").unwrap();
    s.cmdline(asset_png()).unwrap();
    s.cmdline("Full").unwrap();
    s.cmdline("1,1").unwrap();
    s.cmdline("5").unwrap();
    assert!(prompt(&s).starts_with("Specify rotation"), "{}", prompt(&s));
    s.cancel();
    assert!(s.running.is_none() && images(&s).is_empty());
    assert!(s.state().unwrap().undo.is_empty(), "nothing to undo");

    s.start("imageattach").unwrap();
    for answer in [asset_png(), "Full", "1,1", "5", "30"] {
        s.cmdline(answer).unwrap();
    }
    assert_eq!(images(&s).len(), 1);
    assert_eq!(s.state().unwrap().undo.len(), 1, "one undo step");
    s.execute("undo", &json!({})).unwrap();
    assert!(images(&s).is_empty());

    // PDFATTACH the same.
    let path = folder("undo").join("one.pdf");
    pdf(&path);
    s.start("pdfattach").unwrap();
    for answer in [&*path.to_string_lossy(), "", "", "0,0", "", ""] {
        s.cmdline(answer).unwrap();
    }
    assert!(s.running.is_none(), "{}", prompt(&s));
    assert_eq!(images(&s).len(), 1);
    assert_eq!(s.state().unwrap().undo.len(), 1, "one undo step: {:?}", s.log);
}

#[test]
fn bad_answers_are_refused_and_asked_again() {
    hooks();
    let mut s = Session::new();
    s.start("imageattach").unwrap();
    s.cmdline("no such file.png").unwrap();
    assert_eq!(prompt(&s), "Enter image file path");
    assert!(s.log.iter().any(|l| l.contains("no such file.png: file not found")), "{:?}", s.log);
    s.cmdline(asset_png()).unwrap();
    s.cmdline("Sideways").unwrap();
    assert_eq!(prompt(&s), "Path type");
    s.cmdline("R").unwrap();
    s.cmdline("wide").unwrap();
    assert_eq!(prompt(&s), "Specify insertion point");
    s.cmdline("0,0").unwrap();
    for bad in ["-2", "0", "wide"] {
        s.cmdline(bad).unwrap();
        assert_eq!(prompt(&s), "Specify width", "{bad}");
    }
    s.cmdline("2").unwrap();
    s.cmdline("left").unwrap();
    assert_eq!(prompt(&s), "Specify rotation angle");
    assert!(images(&s).is_empty());
    s.cmdline("0").unwrap();
    assert_eq!(images(&s).len(), 1);

    // A page the file doesn't have, and a file that is no PDF.
    let dir = folder("bad");
    let path = dir.join("one.pdf");
    pdf(&path);
    std::fs::write(dir.join("not.pdf"), b"not a PDF").unwrap();
    s.start("pdfattach").unwrap();
    s.cmdline(&dir.join("not.pdf").to_string_lossy()).unwrap();
    assert_eq!(prompt(&s), "Enter PDF file path");
    s.cmdline(&path.to_string_lossy()).unwrap();
    s.cmdline("Full").unwrap();
    s.cmdline("3").unwrap();
    assert_eq!(prompt(&s), "Enter page number");
    assert!(s.log.iter().any(|l| l.contains("from 1 to 1")), "{:?}", s.log);
    s.cmdline("1").unwrap();
    assert_eq!(prompt(&s), "Specify insertion point");
    // Enter without a point ends the command with nothing attached.
    s.cmdline("").unwrap();
    assert!(s.running.is_none());
    assert_eq!(images(&s).len(), 1);
}

#[test]
fn the_pdf_dialog_counts_the_pages_and_gets_thumbnails_no_larger_than_asked() {
    hooks();
    let path = folder("thumbs").join("one.pdf");
    pdf(&path);
    let mut s = Session::new();
    let path = path.to_string_lossy().into_owned();
    assert_eq!(s.execute("pdfunderlay.pages", &json!({ "path": path })).unwrap()["pages"], 1);
    // A Letter page (792 points across) used to come back 396 pixels across at least.
    for size in [96, 256] {
        let r = s.execute("pdfunderlay.thumb", &json!({ "path": path, "page": 1, "maxSize": size })).unwrap();
        let (w, h) = (r["width"].as_u64().unwrap(), r["height"].as_u64().unwrap());
        assert!(w.min(h) >= 1 && w.max(h) <= size + 1, "{size}: {w} x {h}");
        let rgba = draftcraft_engine::cmd::file::base64_decode(r["rgba"].as_str().unwrap()).unwrap();
        assert_eq!(rgba.len() as u64, w * h * 4);
    }
    assert!(s.execute("pdfunderlay.thumb", &json!({ "path": path, "page": 2 })).is_err(), "no page 2");
    assert!(s.execute("pdfunderlay.pages", &json!({ "path": "missing.pdf" })).is_err());
    assert_eq!(s.state().unwrap().undo.len(), 0, "nothing to undo");
}

#[test]
fn the_path_type_says_how_the_path_is_saved() {
    hooks();
    let dir = folder("types");
    let site = dir.join("site.png");
    std::fs::write(&site, png()).unwrap();
    let whole = site.to_string_lossy().into_owned();
    let mut s = Session::new();
    let saved = |s: &mut Session, path_type: &str| {
        s.execute("imageattach", &json!({ "path": whole, "pathType": path_type, "width": 1 })).unwrap()["path"].as_str().unwrap().to_string()
    };
    assert_eq!(saved(&mut s, "full"), whole);
    assert_eq!(saved(&mut s, "none"), "site.png");
    // A drawing not saved yet has no folder to start the way from.
    assert_eq!(saved(&mut s, "relative"), whole);
    assert_eq!(images(&s).len(), 3);
    assert!(s.execute("imageattach", &json!({ "path": whole, "pathType": "sideways" })).is_err());
    assert!(s.execute("imageattach", &json!({ "path": whole, "pathType": 3 })).is_err());
    assert_eq!(images(&s).len(), 3, "a refused path type adds nothing");
}

#[test]
fn a_relative_path_is_saved_from_the_drawings_folder_and_moves_with_it() {
    hooks();
    let dir = folder("relative");
    std::fs::create_dir_all(dir.join("plans")).unwrap();
    std::fs::create_dir_all(dir.join("images")).unwrap();
    std::fs::write(dir.join("images").join("site.png"), png()).unwrap();
    std::fs::write(dir.join("plans").join("beside.png"), png()).unwrap();
    let host = dir.join("plans").join("host.dxf");
    std::fs::write(&host, draftcraft_io::write(&Drawing::new_metric(), "host.dxf").unwrap()).unwrap();
    let mut s = Session::new();
    open(&mut s, &host);

    // Picked in a dialog: the whole path, saved as the way from the drawing's folder.
    let site = dir.join("images").join("site.png");
    let r = s.execute("imageattach", &json!({ "path": site.to_string_lossy(), "pathType": "relative", "width": 2 })).unwrap();
    let up = Path::new("..").join("images").join("site.png").to_string_lossy().into_owned();
    assert_eq!(r["path"], json!(up));
    // Typed at the prompts: a file beside the drawing.
    s.start("imageattach").unwrap();
    for answer in [&*dir.join("plans").join("beside.png").to_string_lossy(), "Relative", "0,0", "", ""] {
        s.cmdline(answer).unwrap();
    }
    let here = Path::new(".").join("beside.png").to_string_lossy().into_owned();
    assert_eq!(images(&s).iter().map(|i| i.path.clone()).collect::<Vec<_>>(), [up.clone(), here.clone()]);
    s.execute("qsave", &json!({})).unwrap();

    // The project moved to another folder: the drawing still finds both files.
    let moved = folder("relative-moved");
    std::fs::remove_dir(&moved).unwrap();
    std::fs::rename(&dir, &moved).unwrap();
    let mut s = Session::new();
    open(&mut s, &moved.join("plans").join("host.dxf"));
    assert_eq!(images(&s).len(), 2);
    for path in [&up, &here] {
        assert!(s.doc().unwrap().rasters.get(path).is_some(), "{path} loaded: {:?}", s.log);
    }
    let _ = std::fs::remove_dir_all(&moved);
}

/// Two different PDF files of the same name, attached with no path: each underlay shows its own
/// file, also when a closer view renders the pages again. The file name can't tell them apart,
/// so the second keeps its whole path.
#[test]
fn two_pdfs_of_the_same_name_each_show_their_own_file() {
    hooks();
    let (a, b) = (folder("same-name-a").join("plan.pdf"), folder("same-name-b").join("plan.pdf"));
    pdf_of_line(&a, [10, 0]);
    pdf_of_line(&b, [3, 8]);
    // Pixels are compared with `assert!`: a failing `assert_eq!` would print every byte of both.
    assert!(page_pixels(&a, 150.0) != page_pixels(&b, 150.0), "two different pages");
    let mut s = Session::new();
    for (path, x) in [(&a, 0), (&b, 100)] {
        s.execute("pdfattach", &json!({ "path": path.to_string_lossy(), "pathType": "none", "at": [x, 0], "scale": 1 })).unwrap();
    }
    let [first, second] = <[Image; 2]>::try_from(images(&s)).unwrap();
    assert_eq!(first.path, "plan.pdf");
    assert_eq!(second.path, b.to_string_lossy(), "the name is taken by another file");
    assert!(shown(&s, &first) == page_pixels(&a, 150.0), "the first shows its own file");
    assert!(shown(&s, &second) == page_pixels(&b, 150.0), "the second shows its own file");
    s.execute("pdfunderlay.refresh", &json!({ "pxPerUnit": 200 })).unwrap();
    assert!(shown(&s, &first) == page_pixels(&a, 200.0), "the first rendered again from its own file");
    assert!(shown(&s, &second) == page_pixels(&b, 200.0), "the second rendered again from its own file");
    // The same file again under its name is the same file: no whole path.
    let r = s.execute("pdfattach", &json!({ "path": a.to_string_lossy(), "pathType": "none", "scale": 1 })).unwrap();
    assert_eq!(r["path"], "plan.pdf");
}

/// A file PDFATTACH refuses (a page it doesn't have, or no PDF at all) changes nothing: the
/// underlay attached under that name keeps showing its own file.
#[test]
fn a_refused_pdf_leaves_the_one_attached_under_its_name_alone() {
    hooks();
    let (a, b, c) = (folder("refused-a").join("plan.pdf"), folder("refused-b").join("plan.pdf"), folder("refused-c").join("plan.pdf"));
    pdf_of_line(&a, [10, 0]);
    pdf_of_line(&b, [3, 8]);
    std::fs::write(&c, b"not a PDF").unwrap();
    let mut s = Session::new();
    s.execute("pdfattach", &json!({ "path": a.to_string_lossy(), "pathType": "none", "scale": 1 })).unwrap();
    assert!(s.execute("pdfattach", &json!({ "path": b.to_string_lossy(), "pathType": "none", "page": 5, "scale": 1 })).is_err());
    assert!(s.execute("pdfattach", &json!({ "path": c.to_string_lossy(), "pathType": "none", "scale": 1 })).is_err());
    let [first] = <[Image; 1]>::try_from(images(&s)).unwrap();
    s.execute("pdfunderlay.refresh", &json!({ "pxPerUnit": 200 })).unwrap();
    assert!(shown(&s, &first) == page_pixels(&a, 200.0), "the underlay shows another file");
}

/// A drawing that names `plan.pdf` shows the file beside it, not another drawing's file of that
/// name attached earlier in the session.
#[test]
fn each_drawing_shows_its_own_file_of_a_name() {
    hooks();
    let (one, two) = (folder("own-1"), folder("own-2"));
    pdf_of_line(&one.join("plan.pdf"), [10, 0]);
    pdf_of_line(&two.join("plan.pdf"), [3, 8]);
    let host = two.join("host.dxf");
    let mut first = Session::new();
    first.execute("pdfattach", &json!({ "path": two.join("plan.pdf").to_string_lossy(), "pathType": "none", "scale": 1 })).unwrap();
    std::fs::write(&host, draftcraft_io::write(first.doc().unwrap(), "host.dxf").unwrap()).unwrap();

    let mut s = Session::new();
    s.execute("pdfattach", &json!({ "path": one.join("plan.pdf").to_string_lossy(), "pathType": "none", "scale": 1 })).unwrap();
    open(&mut s, &host);
    let [img] = <[Image; 1]>::try_from(images(&s)).unwrap();
    assert_eq!(img.path, "plan.pdf");
    assert!(shown(&s, &img) == page_pixels(&two.join("plan.pdf"), 150.0), "another drawing's file: {:?}", s.log);
}

/// Two different images of the same name, attached with no path: each shows its own pixels.
#[test]
fn two_images_of_the_same_name_each_show_their_own_pixels() {
    hooks();
    let (a, b) = (folder("image-same-a").join("photo.png"), folder("image-same-b").join("photo.png"));
    std::fs::write(&a, png()).unwrap();
    let other = draftcraft_io::raster::encode_png(&Raster::new(3, 3, vec![90; 36]).unwrap()).unwrap();
    std::fs::write(&b, other).unwrap();
    let decoded = |p: &Path| Some(draftcraft_io::raster::decode(&std::fs::read(p).unwrap()).unwrap().rgba().to_vec());
    let mut s = Session::new();
    for path in [&a, &b] {
        s.execute("imageattach", &json!({ "path": path.to_string_lossy(), "pathType": "none", "width": 1 })).unwrap();
    }
    let [first, second] = <[Image; 2]>::try_from(images(&s)).unwrap();
    assert_eq!(first.path, "photo.png");
    assert!(shown(&s, &first) == decoded(&a), "the first shows its own pixels");
    assert!(shown(&s, &second) == decoded(&b), "the second shows its own pixels");
    assert_ne!(first.name, second.name, "two images, two names");
}
