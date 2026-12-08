//! Annotative objects seen through layout viewports (#468): they draw at their paper size in
//! every viewport whose scale they support, and not at all in others when ANNOALLVISIBLE is 0.

use draftcraft_doc::{AnnoScale, Common, Drawing, EntityKind, Space, Text, Viewport};
use draftcraft_geom::{Bounds2, Vec3};
use draftcraft_render::{Options, VIEWPORT_CONTENT, build};

/// A viewport on Layout1, 100 × 100 paper units, showing a model window `100 × scale`.
fn viewport(x: f64, scale: f64) -> Viewport {
    serde_json::from_value(serde_json::json!({
        "center": [x, 50.0, 0.0],
        "width": 100.0,
        "height": 100.0,
        "viewCenter": [0.0, 0.0],
        "viewHeight": 100.0 * scale,
        "id": 2,
    }))
    .unwrap()
}

/// A metric drawing with annotative text 2.5 high on paper supporting 1:50 and 1:100, seen
/// through one viewport at `scale`.
fn drawing(scale: f64, all_visible: bool) -> Drawing {
    let mut d = Drawing::new_metric();
    d.header.set_i64("ANNOALLVISIBLE", i64::from(all_visible));
    let anno = Common { anno_scales: vec![AnnoScale::new("1:50", 1.0, 50.0), AnnoScale::new("1:100", 1.0, 100.0)], ..Default::default() };
    let text = Text {
        insert: Vec3::ZERO,
        align_pt: None,
        height: 2.5,
        value: "ROOM".into(),
        rotation: 0.0,
        width_factor: 1.0,
        oblique: 0.0,
        style: "Standard".into(),
        halign: Default::default(),
        valign: Default::default(),
        backwards: false,
        upside_down: false,
    };
    d.add(&Space::Model, anno, EntityKind::Text(text)).unwrap();
    d.add(&Space::Paper("Layout1".into()), Common::default(), EntityKind::Viewport(viewport(50.0, scale))).unwrap();
    d
}

/// Bounds of the model-space content drawn in the viewport, in paper units.
fn content(d: &Drawing) -> Bounds2 {
    let l = build(d, &Space::Paper("Layout1".into()), &Options::default());
    let mut b = Bounds2::EMPTY;
    for p in l.prims.iter().filter(|p| p.handle == VIEWPORT_CONTENT) {
        for q in l.points(p) {
            b.add(*q);
        }
    }
    b
}

#[test]
fn same_paper_height_at_every_supported_scale() {
    let at_50 = content(&drawing(50.0, false));
    let at_100 = content(&drawing(100.0, false));
    assert!(!at_50.is_empty() && !at_100.is_empty());
    assert!((at_50.height() / at_100.height() - 1.0).abs() < 1e-9, "{} vs {}", at_50.height(), at_100.height());
    assert!((at_50.width() / at_100.width() - 1.0).abs() < 1e-9);
    // Glyphs span most of the 2.5 text height on paper.
    assert!(at_50.height() > 1.5 && at_50.height() < 3.5, "{}", at_50.height());
}

#[test]
fn unsupported_viewport_scale_hides_or_shows_at_the_objects_scale() {
    assert!(content(&drawing(20.0, false)).is_empty());
    // ANNOALLVISIBLE 1: drawn at its first scale (1:50), so 50/20 = 2.5× its paper size here.
    let shown = content(&drawing(20.0, true));
    let at_50 = content(&drawing(50.0, false));
    assert!((shown.height() / at_50.height() - 2.5).abs() < 1e-9, "{} vs {}", shown.height(), at_50.height());
}

#[test]
fn model_space_uses_cannoscale() {
    let mut d = drawing(50.0, false);
    let list = |d: &Drawing| build(d, &Space::Model, &Options::default()).prims.len();
    // CANNOSCALE 1:1 isn't supported: hidden.
    assert_eq!(list(&d), 0);
    d.header.set_str("CANNOSCALE", "1:100");
    assert!(list(&d) > 0);
    let b = build(&d, &Space::Model, &Options::default()).bounds;
    assert!(b.height() > 150.0 && b.height() < 350.0, "{}", b.height());
}

#[test]
fn ext_line_clamps_when_offset_exceeds_extension_length() {
    use draftcraft_doc::{DimKind, DimMarks, DimStyle, Dimension};
    use draftcraft_render::dimension_geometry;

    let dm = Dimension {
        kind: DimKind::Linear { rotation: 0.0 },
        defpt: Vec3::new(100.0, 150.0, 0.0),
        p13: Vec3::new(0.0, 0.0, 0.0),
        p14: Vec3::new(100.0, 0.0, 0.0),
        p15: Vec3::ZERO,
        p16: Vec3::ZERO,
        text_mid: Vec3::new(50.0, 150.0, 0.0),
        insertion_point: Vec3::ZERO,
        user_text_pos: false,
        text: String::new(),
        style: "Standard".into(),
        measurement: 100.0,
        text_rotation: 0.0,
        block: None,
        overrides: Default::default(),
        assoc: Vec::new(),
        marks: DimMarks::default(),
    };
    let st = DimStyle { ext_offset: 2.0, ext_extend: 0.0, scale: 200.0, text_height: 2.0, arrow_size: 2.0, ..Default::default() };
    let g = dimension_geometry(&dm, &st, 1.0);
    // With ext_offset * 200 = 400 > 150 and ext_extend = 0, extension lines collapse to nothing
    // and never shoot past the dimension line at y = 150.
    for line in &g.lines {
        for pt in line {
            assert!(pt.y <= 150.0 + 1e-9 && pt.y >= 0.0 - 1e-9, "line overshot past dim line: {line:?}");
        }
    }
}

#[test]
fn user_moved_text_outside_with_text_move_0_extends_dim_line() {
    use draftcraft_doc::{DimKind, DimMarks, DimStyle, Dimension};
    use draftcraft_render::dimension_geometry;

    let dm = Dimension {
        kind: DimKind::Linear { rotation: 0.0 },
        defpt: Vec3::new(100.0, 50.0, 0.0),
        p13: Vec3::new(0.0, 0.0, 0.0),
        p14: Vec3::new(100.0, 0.0, 0.0),
        p15: Vec3::ZERO,
        p16: Vec3::ZERO,
        text_mid: Vec3::new(160.0, 50.0, 0.0),
        insertion_point: Vec3::ZERO,
        user_text_pos: true,
        text: String::new(),
        style: "Standard".into(),
        measurement: 100.0,
        text_rotation: 0.0,
        block: None,
        overrides: Default::default(),
        assoc: Vec::new(),
        marks: DimMarks::default(),
    };
    let st = DimStyle { text_move: 0, text_height: 2.0, text_gap: 1.0, scale: 1.0, ..Default::default() };
    let g = dimension_geometry(&dm, &st, 1.0);
    let max_x = g.lines.iter().flat_map(|l| l.iter()).map(|p| p.x).fold(f64::NEG_INFINITY, f64::max);
    assert!(max_x > 110.0, "dim line should extend past f2=100 toward outside text at 160, got max_x={max_x}");
}

#[test]
fn annotative_dimension_with_annotative_text_style_scales_model_height() {
    use draftcraft_doc::{DimKind, DimMarks, DimStyle, Dimension, TextStyle, anno_scaled};
    use draftcraft_render::dimension_in;

    let mut d = Drawing::new_metric();
    d.header.set_str("CANNOSCALE", "1:1");
    d.header.set_i64("ANNOALLVISIBLE", 1);
    d.scales = vec![AnnoScale::new("1:1", 1.0, 1.0), AnnoScale::new("1:200", 1.0, 200.0), AnnoScale::new("1:500", 1.0, 500.0)];
    d.text_styles.push(TextStyle { name: "AnnoDimTxt".into(), height: 2.0, annotative: true, ..TextStyle::default() });
    d.dim_styles.push(DimStyle {
        name: "AnnoDim".into(),
        scale: 1.0,
        text_style: "AnnoDimTxt".into(),
        text_height: 2.0,
        arrow_size: 2.0,
        arrow_block: "_ArchTick".into(),
        annotative: true,
        ..DimStyle::default()
    });
    let dm = Dimension {
        kind: DimKind::Linear { rotation: std::f64::consts::FRAC_PI_2 },
        defpt: Vec3::new(0.0, 0.0, 0.0),
        p13: Vec3::new(0.0, 0.0, 0.0),
        p14: Vec3::new(0.0, 10000.0, 0.0),
        p15: Vec3::ZERO,
        p16: Vec3::ZERO,
        text_mid: Vec3::new(0.0, 5000.0, 0.0),
        insertion_point: Vec3::ZERO,
        user_text_pos: false,
        text: "1:200".into(),
        style: "AnnoDim".into(),
        measurement: 10000.0,
        text_rotation: 0.0,
        block: None,
        overrides: Default::default(),
        assoc: Vec::new(),
        marks: DimMarks::default(),
    };
    let h = d
        .add(
            &Space::Model,
            Common { anno_scales: vec![AnnoScale::new("1:200", 1.0, 200.0)], anno_authored: Some(200.0), ..Common::default() },
            EntityKind::Dimension(dm),
        )
        .unwrap();

    let s200 = anno_scaled(d.entity(h).unwrap(), 200.0);
    let EntityKind::Dimension(d200) = &s200.kind else { panic!("expected Dimension") };
    assert!((dimension_in(&d, d200).text_height - 400.0).abs() < 1e-6);
    let l200 = build(&d, &Space::Model, &Options::default());

    // Swap 1:200 -> 1:500 while CANNOSCALE stays 1:1.
    d.modify_entity(h, |e| {
        e.common.anno_scales = vec![AnnoScale::new("1:500", 1.0, 500.0)];
        e.common.anno_contexts.clear();
    })
    .unwrap();
    let s500 = anno_scaled(
        d.entity(h).unwrap(),
        match d.anno_draw(d.entity(h).unwrap()) {
            draftcraft_doc::AnnoDraw::Scaled(f) => f,
            other => panic!("expected Scaled(500), got {other:?}"),
        },
    );
    let EntityKind::Dimension(d500) = &s500.kind else { panic!("expected Dimension") };
    assert!((dimension_in(&d, d500).text_height - 1000.0).abs() < 1e-6);
    let l500 = build(&d, &Space::Model, &Options::default());
    assert!(l500.bounds.height() > l200.bounds.height(), "1:500 bounds ({}) must exceed 1:200 ({})", l500.bounds.height(), l200.bounds.height());
}
