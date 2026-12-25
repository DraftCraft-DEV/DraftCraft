//! Insert > Raster Image Reference and Attach PDF through their dialogs in the real app shell:
//! a picked file whose path has spaces and a non-ASCII name ("£20.jpg" on an iCloud Desktop)
//! attaches, and "Specify on screen" asks for the point, the size and the rotation instead of
//! typing the dialog's answers at the command line (which ran them as commands). A PDF's page is
//! chosen by clicking its thumbnail; a file the command refuses keeps the dialog open.

use draftcraft_engine::{Session, doc::EntityKind, geom::Vec2};
use draftcraft_ui_egui::{CadApp, Services};
use egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

/// A small JPEG at `<tmp>/Mobile Documents/com~apple~CloudDocs/Desktop/£20.jpg`.
fn icloud_jpeg(tag: &str) -> String {
    let dir = std::env::temp_dir().join(format!("dc-attach-{tag}-{}", std::process::id())).join("Mobile Documents/com~apple~CloudDocs/Desktop");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("£20.jpg");
    image::RgbImage::from_pixel(40, 20, image::Rgb([200, 30, 30])).save(&path).unwrap();
    path.to_string_lossy().into_owned()
}

/// A stand-in PDF reader (the app installs draftcraft-io's): a file starting `%PDF` has three
/// Letter pages, each rendered as a small grey square.
fn fake_pdf_reader() {
    use draftcraft_engine::doc::Raster;
    draftcraft_engine::cmd::file::set_pdf_hooks(draftcraft_engine::cmd::file::PdfHooks {
        pages: |b| if b.starts_with(b"%PDF") { Ok(vec![(612.0, 792.0); 3]) } else { Err("not a PDF".into()) },
        rasterize: |_, page, _| Raster::new(6, 8, vec![u8::try_from(page * 60).unwrap_or(0) | 0x0f; 6 * 8 * 4]).ok_or_else(|| "no".into()),
        rasterize_region: |_, _, _, _| Raster::new(2, 2, vec![255; 16]).ok_or_else(|| "no".into()),
        import: |_, _, _, _, _| Err("not here".into()),
    });
}

fn harness(picked: String) -> Harness<'static, CadApp> {
    // The desktop app decodes images with draftcraft-io; the image crate does the same here.
    draftcraft_engine::cmd::file::set_image_decoder(|b| {
        let img = image::load_from_memory(b).map_err(|e| e.to_string())?.to_rgba8();
        draftcraft_engine::doc::Raster::new(img.width(), img.height(), img.into_raw()).ok_or_else(|| "bad image".to_string())
    });
    fake_pdf_reader();
    let services = Services { pick_file: Some(Box::new(move |_, _| Some(picked.clone()))), ..Services::default() };
    let mut app = CadApp::new(Session::default(), services);
    app.ui.in_window_menu = false;
    let mut h = Harness::builder().with_size(vec2(1280.0, 800.0)).build_ui_state(
        |ui, app: &mut CadApp| {
            app.logic(&ui.ctx().clone());
            app.ui(ui);
        },
        app,
    );
    h.run_steps(5);
    h
}

fn running(h: &Harness<'_, CadApp>) -> Option<String> {
    h.state().session.running.as_ref().map(|r| r.id.clone())
}

fn prompt(h: &Harness<'_, CadApp>) -> String {
    h.state().session.current_prompt().map(|p| p.message).unwrap_or_default()
}

/// The user's pick on the canvas.
fn pick(h: &mut Harness<'_, CadApp>, x: f64, y: f64) {
    h.state_mut().session.input(draftcraft_engine::Input::Point(Vec2::new(x, y))).unwrap();
    h.run_steps(2);
}

fn images(h: &Harness<'_, CadApp>) -> Vec<draftcraft_engine::doc::Image> {
    let st = h.state().session.state().unwrap();
    st.doc.model.iter().filter_map(|e| if let EntityKind::Image(i) = &e.kind { Some(i.clone()) } else { None }).collect()
}

fn history_has(h: &Harness<'_, CadApp>, needle: &str) -> bool {
    h.state().session.log.iter().any(|l| l.contains(needle))
}

/// Open Insert > Raster Image Reference, Browse to the file, tick `on_screen` boxes (by index:
/// point, scale, rotation), and press OK.
fn attach_image(h: &mut Harness<'_, CadApp>, on_screen: &[usize]) {
    h.state_mut().start("imageattach");
    h.run_steps(3);
    h.get_by_label("Browse…").click();
    h.run_steps(3);
    if !on_screen.is_empty() {
        // Fit to view (on by default) places and sizes the image itself: picks need it off.
        h.get_by_label("Fit to view").click();
        h.run_steps(1);
    }
    for &i in on_screen {
        h.get_all_by_label("Specify on screen").nth(i).unwrap().click();
        h.run_steps(1);
    }
    h.get_by_label("OK").click();
    h.run_steps(3);
}

#[test]
fn attach_image_specify_on_screen_prompts_for_point_scale_and_rotation() {
    let path = icloud_jpeg("all");
    let mut h = harness(path.clone());
    let undo = h.state().session.state().unwrap().undo.len();
    attach_image(&mut h, &[0, 1, 2]);
    assert!(!history_has(&h, "Unknown command") && !history_has(&h, "unknown command"), "{:?}", h.state().session.log);
    assert_eq!(running(&h).as_deref(), Some("imageattach"));
    assert!(prompt(&h).starts_with("Specify insertion point"), "{}", prompt(&h));
    pick(&mut h, 10.0, 5.0);
    assert!(prompt(&h).starts_with("Specify width"), "{}", prompt(&h));
    pick(&mut h, 30.0, 5.0);
    assert!(prompt(&h).starts_with("Specify rotation"), "{}", prompt(&h));
    pick(&mut h, 10.0, 25.0);
    assert_eq!(running(&h), None);
    let imgs = images(&h);
    assert_eq!(imgs.len(), 1, "{:?}", h.state().session.log);
    assert_eq!(imgs[0].path, path);
    assert!((imgs[0].insert.x - 10.0).abs() < 1e-9 && (imgs[0].insert.y - 5.0).abs() < 1e-9);
    assert!((imgs[0].u.x.hypot(imgs[0].u.y) * 40.0 - 20.0).abs() < 1e-6, "20 units wide");
    assert!(imgs[0].u.x.abs() < 1e-9, "rotated 90°");
    assert_eq!(h.state().session.state().unwrap().undo.len(), undo + 1, "one undo step");
}

#[test]
fn attach_image_point_on_screen_keeps_the_dialogs_other_values() {
    let path = icloud_jpeg("point");
    let mut h = harness(path.clone());
    attach_image(&mut h, &[0]);
    assert!(prompt(&h).starts_with("Specify insertion point"), "{}", prompt(&h));
    pick(&mut h, -3.0, 4.0);
    // Width (1) and rotation (0) come from the dialog once the point is picked.
    assert_eq!(running(&h), None, "{}", prompt(&h));
    let imgs = images(&h);
    assert_eq!(imgs.len(), 1, "{:?}", h.state().session.log);
    assert_eq!(imgs[0].path, path);
    assert!((imgs[0].u.x * 40.0 - 1.0).abs() < 1e-9 && imgs[0].u.y.abs() < 1e-9);
}

#[test]
fn attach_image_without_on_screen_places_at_once() {
    let path = icloud_jpeg("direct");
    let mut h = harness(path.clone());
    attach_image(&mut h, &[]);
    assert_eq!(running(&h), None);
    assert_eq!(images(&h).len(), 1, "{:?}", h.state().session.log);
    assert_eq!(h.state().ui.dialog, None, "the dialog closed");
}

#[test]
fn the_dialog_opens_from_the_command_line_and_attaches_in_every_interface_mode() {
    let path = icloud_jpeg("modes");
    let mut h = harness(path.clone());
    // 3D Modeling needs a build with 3D solids.
    for (n, mode) in ["2D Drafting", "Classic", "Command Line"].into_iter().enumerate() {
        h.state_mut().run("workspace", serde_json::json!({ "name": mode })).unwrap();
        h.run_steps(3);
        assert_eq!(h.state_mut().cmdline("imageattach"), None, "{mode}");
        h.run_steps(3);
        assert_eq!(h.state().ui.dialog.as_deref(), Some("attach.image"), "{mode}");
        h.get_by_label("Browse…").click();
        h.run_steps(3);
        h.get_by_label("OK").click();
        h.run_steps(3);
        assert_eq!(images(&h).len(), n + 1, "{mode}: {:?}", h.state().session.log);
        assert_eq!(h.state().ui.dialog, None, "{mode}");
    }
}

#[test]
fn a_file_the_command_refuses_keeps_the_dialog_open_and_esc_closes_it() {
    let dir = std::env::temp_dir().join(format!("dc-attach-refused-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("notes.png");
    std::fs::write(&path, b"not a picture").unwrap();
    let mut h = harness(path.to_string_lossy().into_owned());
    attach_image(&mut h, &[]);
    assert!(images(&h).is_empty());
    assert_eq!(h.state().ui.dialog.as_deref(), Some("attach.image"), "still open to choose another file");
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    assert_eq!(h.state().ui.dialog, None);
    assert!(images(&h).is_empty());
}

/// Open Insert > PDF Underlay, Browse to the file, tick `on_screen` boxes (see [`attach_image`]),
/// and press OK.
fn attach_pdf(h: &mut Harness<'_, CadApp>, on_screen: &[usize]) {
    h.state_mut().start("pdfattach");
    h.run_steps(3);
    h.get_by_label("Browse…").click();
    h.run_steps(3);
    if !on_screen.is_empty() {
        h.get_by_label("Fit to view").click();
        h.run_steps(1);
    }
    for &i in on_screen {
        h.get_all_by_label("Specify on screen").nth(i).unwrap().click();
        h.run_steps(1);
    }
    h.get_by_label("OK").click();
    h.run_steps(3);
}

/// "Specify on screen" with a file that isn't there, or that is no image or PDF: the dialog
/// stays open and says why, as it does without on-screen picks, instead of closing and leaving
/// the user at the command's file prompt.
#[test]
fn specify_on_screen_checks_the_file_before_the_prompts() {
    let dir = std::env::temp_dir().join(format!("dc-attach-on-screen-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("notes.png"), b"not a picture").unwrap();
    std::fs::write(dir.join("notes.pdf"), b"not a PDF").unwrap();
    for (file, pdf) in [("gone.png", false), ("notes.png", false), ("gone.pdf", true), ("notes.pdf", true)] {
        let mut h = harness(dir.join(file).to_string_lossy().into_owned());
        if pdf {
            attach_pdf(&mut h, &[0]);
        } else {
            attach_image(&mut h, &[0]);
        }
        let dialog = if pdf { "attach.pdf" } else { "attach.image" };
        assert_eq!(running(&h), None, "{file}: no prompt is left waiting: {}", prompt(&h));
        assert_eq!(h.state().ui.dialog.as_deref(), Some(dialog), "{file}: the dialog stays open");
        assert!(images(&h).is_empty(), "{file}");
        h.key_press(egui::Key::Escape);
        h.run_steps(2);
        assert_eq!(h.state().ui.dialog, None, "{file}");
    }
}

/// A relative path in the Attach Image dialog is found as IMAGEATTACH finds it, from the drawing's
/// folder: the preview shows the picture the command attaches.
#[test]
fn the_image_preview_finds_a_relative_path_from_the_drawings_folder() {
    let dir = std::env::temp_dir().join(format!("dc-attach-relative-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    image::RgbImage::from_pixel(8, 4, image::Rgb([20, 120, 40])).save(dir.join("beside.png")).unwrap();
    let mut h = harness("beside.png".into());
    let host = dir.join("host.dxf").to_string_lossy().into_owned();
    h.state_mut().session.open_drawing(draftcraft_engine::doc::Drawing::new_metric(), "host", Some(host));
    h.run_steps(3);
    h.state_mut().start("imageattach");
    h.run_steps(3);
    h.get_by_label("Browse…").click();
    h.run_steps(3);
    assert!(h.query_by_label("File not found.").is_none(), "the preview finds the file beside the drawing");
    assert!(h.query_by_label("Preview").is_some());
    h.get_by_label("OK").click();
    h.run_steps(3);
    assert_eq!(images(&h).len(), 1, "{:?}", h.state().session.log);
}

#[test]
fn a_pdf_page_is_chosen_by_clicking_its_thumbnail() {
    let dir = std::env::temp_dir().join(format!("dc-attach-pdf-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("three pages.pdf");
    std::fs::write(&path, b"%PDF-1.4 three pages").unwrap();
    let mut h = harness(path.to_string_lossy().into_owned());
    h.state_mut().start("pdfattach");
    h.run_steps(3);
    assert_eq!(h.state().ui.dialog.as_deref(), Some("attach.pdf"));
    h.get_by_label("Browse…").click();
    // The thumbnails are rendered a few a frame.
    h.run_steps(6);
    h.get_by_label("Page 2").click();
    h.run_steps(2);
    h.get_by_label("OK").click();
    h.run_steps(3);
    assert_eq!(h.state().ui.dialog, None);
    let imgs = images(&h);
    assert_eq!(imgs.len(), 1, "{:?}", h.state().session.log);
    assert_eq!(imgs[0].underlay.as_ref().map(|u| u.page.as_str()), Some("2"));
    assert_eq!(imgs[0].path, path.to_string_lossy());
}
