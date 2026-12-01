//! The web build's interface fonts, downloaded when a language needs one
//! (`draftcraft_ui_egui::web_fonts`), driven through a stand-in for the browser host's fetch.

use std::cell::RefCell;
use std::rc::Rc;

use draftcraft_engine::Session;
use draftcraft_ui_egui::{CadApp, Services, web_fonts};
use egui::vec2;
use egui_kittest::Harness;
use serde_json::json;

type Done = Box<dyn FnOnce(Result<Vec<u8>, String>)>;
type Asked = Rc<RefCell<Vec<(String, Option<Done>)>>>;

/// A script craft-fonts has no face for, so no build embeds one (CI builds with craft-fonts):
/// only the download can make Armenian show.
const ARMENIAN: &str = "fonts/notosansarmenian-0123456789abcdef.ttf";

/// The app with a host that records what it is asked to download, and the site's font list.
fn harness() -> (Harness<'static, CadApp>, Asked) {
    // Each test runs on its own thread, which has its own font state.
    web_fonts::set_index(&format!("Noto Sans Armenian | Regular | Armn | {ARMENIAN}\n"));
    let asked: Asked = Rc::default();
    let record = asked.clone();
    let services = Services {
        fetch: Some(Box::new(move |path: &str, done: Done| record.borrow_mut().push((path.to_string(), Some(done))))),
        ..Services::default()
    };
    assert!(!draftcraft_fonts::CRAFT_FONTS.iter().any(|f| f.scripts.contains(&"Armn")), "pick another script: this build embeds Armenian");
    let app = CadApp::new(Session::default(), services);
    let mut harness = Harness::builder().with_size(vec2(1280.0, 760.0)).build_ui_state(
        |ui, app: &mut CadApp| {
            app.logic(&ui.ctx().clone());
            app.ui(ui);
        },
        app,
    );
    harness.run_steps(3);
    (harness, asked)
}

fn answer(asked: &Asked, result: Result<Vec<u8>, String>) {
    let done = asked.borrow_mut().iter_mut().find_map(|(_, done)| done.take());
    if let Some(done) = done {
        done(result);
    }
}

fn status(h: &Harness<'_, CadApp>) -> String {
    h.state().status.as_ref().map(|(s, _)| s.clone()).unwrap_or_default()
}

#[test]
fn a_latin_language_downloads_nothing() {
    let (mut h, asked) = harness();
    h.state_mut().run("ui.language", json!({"lang": "fr"})).unwrap();
    h.run_steps(5);
    assert!(asked.borrow().is_empty());
    assert_eq!(h.state().language(), "fr");
}

#[test]
fn a_script_language_asks_once_and_says_so() {
    let (mut h, asked) = harness();
    h.state_mut().run("ui.language", json!({"lang": "hy"})).unwrap();
    assert!(status(&h).contains("Downloading"), "{}", status(&h));
    h.run_steps(5);
    let paths: Vec<String> = asked.borrow().iter().map(|(p, _)| p.clone()).collect();
    assert_eq!(paths, [ARMENIAN], "one file, asked for once");
    assert_eq!(h.state().language(), "en", "English until the font comes");
    // A face that lacks the language's letters (egui's own Ubuntu Light, which has no Armenian,
    // stands in): still English, and the status line says why.
    let latin = egui::FontDefinitions::default().font_data.get("Ubuntu-Light").map(|d| (*d.font).as_ref().to_vec()).unwrap_or_default();
    answer(&asked, Ok(latin));
    h.run_steps(3);
    assert_eq!(h.state().language(), "en");
    assert!(status(&h).contains("lacks some"), "{}", status(&h));
}

#[test]
fn a_failed_download_is_reported_and_not_retried() {
    let (mut h, asked) = harness();
    h.state_mut().run("ui.language", json!({"lang": "hy"})).unwrap();
    h.run_steps(3);
    answer(&asked, Err("HTTP 404".into()));
    h.run_steps(5);
    assert!(status(&h).contains("could not be downloaded (HTTP 404)"), "{}", status(&h));
    assert_eq!(asked.borrow().len(), 1, "not asked for again");
    assert_eq!(h.state().language(), "en");
}

#[test]
fn a_language_the_site_has_no_font_for_says_so() {
    let (mut h, asked) = harness();
    h.state_mut().run("ui.language", json!({"lang": "si"})).unwrap();
    h.run_steps(3);
    assert!(asked.borrow().is_empty());
    assert!(status(&h).contains("no font for this language yet"), "{}", status(&h));
}
