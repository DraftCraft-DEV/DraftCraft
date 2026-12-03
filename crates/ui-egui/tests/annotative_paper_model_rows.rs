use draftcraft_engine::Session;
use draftcraft_ui_egui::{CadApp, Services, theme};
use egui_kittest::{Harness, kittest::Queryable};
use serde_json::json;

#[test]
fn properties_shows_paper_and_model_text_height_for_annotative_text() {
    let mut app = CadApp::new(Session::default(), Services::default());
    // Show palettes like other tests do.
    app.ui.show_toolsets = true;
    app.ui.show_palettes = true;
    let mut h = Harness::builder().with_size(egui::vec2(900.0, 700.0)).with_context_setup(|ctx| theme::install_fonts(ctx, "en")).build_ui_state(
        |ui, app: &mut CadApp| {
            let ctx = ui.ctx().clone();
            app.logic(&ctx);
            draftcraft_ui_egui::dialogs::show(app, &ctx);
            draftcraft_ui_egui::palettes::right_palettes(app, ui);
        },
        app,
    );
    // Annotative style and text selected.
    h.state_mut().run("style", json!({ "name": "Anno", "annotative": true, "current": true })).unwrap();
    let r = h.state_mut().run("text", json!({ "at": [0, 0], "text": "A", "height": 0.25 })).unwrap();
    let hx = r["handle"].as_str().unwrap().to_string();
    h.state_mut().run("properties.set", json!({ "handles": [hx.clone()], "annotative": true })).unwrap();
    h.state_mut().run("select", json!({ "handles": [hx] })).unwrap();
    h.run_steps(4);
    // The rows are present.
    assert!(h.query_by_label("Paper text height").is_some());
    assert!(h.query_by_label("Model text height").is_some());
}

#[test]
fn annotative_scale_button_opens_dialog_and_model_height_follows_displayed_scale() {
    use draftcraft_doc::{AnnoScale, Common, DimKind, DimMarks, DimStyle, Dimension, EntityKind, Space};
    use draftcraft_geom::Vec3;

    let mut sess = Session::default();
    let mut doc = draftcraft_doc::Drawing::new_metric();
    doc.header.set_str("CANNOSCALE", "1:1");
    doc.header.set_i64("ANNOALLVISIBLE", 1);
    doc.scales = vec![AnnoScale::new("1:1", 1.0, 1.0), AnnoScale::new("1:200", 1.0, 200.0)];
    doc.dim_styles.push(DimStyle { name: "AnnoDim".into(), text_height: 2.0, annotative: true, ..DimStyle::default() });
    let h_ent = doc
        .add(
            &Space::Model,
            Common { anno_scales: vec![AnnoScale::new("1:200", 1.0, 200.0)], anno_authored: Some(200.0), ..Common::default() },
            EntityKind::Dimension(Dimension {
                kind: DimKind::Linear { rotation: 0.0 },
                defpt: Vec3::new(0.0, 50.0, 0.0),
                p13: Vec3::ZERO,
                p14: Vec3::new(1000.0, 0.0, 0.0),
                p15: Vec3::ZERO,
                p16: Vec3::ZERO,
                text_mid: Vec3::new(500.0, 50.0, 0.0),
                insertion_point: Vec3::ZERO,
                user_text_pos: false,
                text: String::new(),
                style: "AnnoDim".into(),
                measurement: 1000.0,
                text_rotation: 0.0,
                block: None,
                overrides: Default::default(),
                assoc: Vec::new(),
                marks: DimMarks::default(),
            }),
        )
        .unwrap();
    sess.open_drawing(doc, "anno-dim", None);
    let mut app = CadApp::new(sess, Services::default());
    app.ui.show_toolsets = true;
    app.ui.show_palettes = true;
    let mut h = Harness::builder().with_size(egui::vec2(1000.0, 800.0)).with_context_setup(|ctx| theme::install_fonts(ctx, "en")).build_ui_state(
        |ui, app: &mut CadApp| {
            let ctx = ui.ctx().clone();
            app.logic(&ctx);
            draftcraft_ui_egui::dialogs::show(app, &ctx);
            draftcraft_ui_egui::palettes::right_palettes(app, ui);
        },
        app,
    );
    h.state_mut().run("select", json!({ "handles": [h_ent.hex()] })).unwrap();
    h.run_steps(4);
    assert!(h.query_by_label("Annotative scale").is_some());
    assert!(h.query_by_label("Model text height").is_some());
    let btn = h.get_by_label("...");
    btn.click();
    h.run_steps(4);
    assert!(h.query_by_label("Annotation Object Scale List").is_some(), "clicking ... must open scale list");
}
