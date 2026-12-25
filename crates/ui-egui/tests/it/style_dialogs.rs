//! The style and settings dialogs (#126): typed or menu-invoked commands open them, JSON calls run
//! the command without one.

use draftcraft_engine::Session;
use draftcraft_ui_egui::{CadApp, Services, dialogs, menus};
use serde_json::json;

#[test]
fn menu_items_open_their_dialogs() {
    let mut app = CadApp::new(Session::new(), Services::default());
    let ctx = egui::Context::default();
    for (cmd, dialog) in [
        ("pagesetup", "pagesetup"),
        ("linetype", "linetype"),
        ("style", "textstyle"),
        ("tablestyle", "tablestyle"),
        ("mleaderstyle", "mleaderstyle"),
        ("ddptype", "ptype"),
        ("constraintsettings", "csettings"),
        ("plot", "plot"),
    ] {
        app.ui.dialog = None;
        menus::activate(&mut app, cmd);
        assert_eq!(app.ui.dialog.as_deref(), Some(dialog), "{cmd}");
        let mut out = ctx.run_ui(Default::default(), |ui| dialogs::show(&mut app, ui.ctx()));
        out.textures_delta.clear();
        assert_eq!(app.ui.dialog.as_deref(), Some(dialog), "{cmd} draws and stays open");
    }
    app.ui.dialog = None;
    app.cmdline("LT");
    assert_eq!(app.ui.dialog.as_deref(), Some("linetype"), "typed aliases open it too");
    app.ui.dialog = None;
    assert!(app.cmdline("PTYPE").is_none(), "bare PTYPE is not an error");
    assert_eq!(app.ui.dialog.as_deref(), Some("ptype"), "PTYPE opens the Point Style dialog");
    for typed in ["style", "ST"] {
        app.ui.dialog = None;
        assert!(app.cmdline(typed).is_none(), "bare {typed} is not an error");
        assert_eq!(app.ui.dialog.as_deref(), Some("textstyle"), "{typed}");
    }
}

#[test]
fn json_calls_never_open_the_dialogs() {
    let mut app = CadApp::new(Session::new(), Services::default());
    app.run("ddptype", json!({ "pdmode": 34, "pdsize": -5 })).unwrap();
    app.run("linetype", json!({ "load": "DASHED", "current": "DASHED" })).unwrap();
    app.run("tablestyle", json!({ "name": "Schedule", "current": false })).unwrap();
    app.run("style", json!({ "name": "SCHEM", "font": "Arial" })).unwrap();
    assert!(app.session.doc().unwrap().text_styles.iter().any(|s| s.name == "SCHEM"));
    assert!(app.ui.dialog.is_none());
    let d = app.session.doc().unwrap();
    assert_eq!((d.header.i64("PDMODE", 0), d.header.f64("PDSIZE", 0.0)), (34, -5.0));
    assert_eq!(d.header.str("CELTYPE", ""), "DASHED");
    assert!(d.table_styles.iter().any(|s| s.name == "Schedule"));
}

/// The Text Style dialog (STYLE) has a Font list: DraftCraft's stroke font first, then the fonts
/// found and each style's own; picking one sets the selected style's font.
#[test]
fn the_text_style_dialog_picks_a_font() {
    use egui::accesskit::Role;
    use egui_kittest::Harness;
    use egui_kittest::kittest::{NodeT, Queryable};

    let mut app = CadApp::new(Session::new(), Services::default());
    let current = app.session.doc().unwrap().header.str("TEXTSTYLE", "Standard");
    app.run("style", json!({ "name": current, "font": "romans.shx" })).unwrap();
    app.ui.dialog = Some("textstyle".into());
    let mut h = Harness::builder().with_size(egui::vec2(900.0, 700.0)).build_ui_state(
        |ui, app: &mut CadApp| {
            dialogs::show(app, ui.ctx());
        },
        app,
    );
    h.run_steps(3);
    let font = h.get_by_role_and_label(Role::ComboBox, "Font");
    assert_eq!(font.accesskit_node().value().as_deref(), Some("romans.shx"), "the style's own font");
    font.click();
    h.run_steps(3);
    h.get_by_label(draftcraft_fonts::BUILTIN_FONT).click();
    h.run_steps(3);
    let d = h.state().session.doc().unwrap();
    assert_eq!(d.text_style(&current).map(|s| s.font.as_str()), Some(draftcraft_fonts::BUILTIN_FONT));
    assert_eq!(h.state().ui.dialog.as_deref(), Some("textstyle"), "the dialog stays open");
}
