//! Insert > Raster Image Reference and Attach PDF through their dialogs in the real app shell:
//! a picked file whose path has spaces and a non-ASCII name ("£20.jpg" on an iCloud Desktop)
//! attaches, and "Specify on screen" asks for the point, the size and the rotation instead of
//! typing the dialog's answers at the command line (which ran them as commands).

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

fn harness(picked: String) -> Harness<'static, CadApp> {
    // The desktop app decodes images with draftcraft-io; the image crate does the same here.
    draftcraft_engine::cmd::file::set_image_decoder(|b| {
        let img = image::load_from_memory(b).map_err(|e| e.to_string())?.to_rgba8();
        draftcraft_engine::doc::Raster::new(img.width(), img.height(), img.into_raw()).ok_or_else(|| "bad image".to_string())
    });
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
}
