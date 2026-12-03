use std::f64::consts::FRAC_PI_2;

use draftcraft_doc::{
    AnnoContext, AnnoContextData, AnnoDraw, AnnoScale, Common, DimKind, DimMarks, Dimension, Entity, EntityKind, Handle, anno_draw, anno_scaled,
};
use draftcraft_geom::Vec3;
use serde_json::{Map, json};

#[test]
fn dimension_anno_scaled_uses_view_and_selects_matching_context() {
    let mut overrides = Map::new();
    overrides.insert("scale".into(), json!(0.0));
    let dm = Dimension {
        kind: DimKind::Linear { rotation: 0.0 },
        defpt: Vec3::new(0.0, 50.0, 0.0),
        p13: Vec3::new(0.0, 0.0, 0.0),
        p14: Vec3::new(100.0, 0.0, 0.0),
        p15: Vec3::ZERO,
        p16: Vec3::ZERO,
        text_mid: Vec3::new(50.0, 50.0, 0.0),
        insertion_point: Vec3::ZERO,
        user_text_pos: false,
        text: String::new(),
        style: "Standard".into(),
        measurement: 100.0,
        text_rotation: 0.0,
        block: Some("*D1".into()),
        overrides,
        assoc: Vec::new(),
        marks: DimMarks::default(),
    };
    let mut ctx50_ov = Map::new();
    ctx50_ov.insert("forceLineInside".into(), json!(true));
    let e = Entity {
        handle: Handle(1),
        common: Common {
            anno_scales: vec![AnnoScale::new("1:20", 1.0, 20.0), AnnoScale::new("1:50", 1.0, 50.0)],
            anno_authored: Some(100.0),
            anno_contexts: vec![
                AnnoContext {
                    scale: "1:20".into(),
                    factor: Some(20.0),
                    is_default: true,
                    data: AnnoContextData::Dimension {
                        defpt: Some(Vec3::new(0.0, 50.0, 0.0)),
                        p13: None,
                        p14: None,
                        p15: None,
                        text_mid: Vec3::new(50.0, 50.0, 0.0),
                        user_text_pos: false,
                        text_rotation: 0.0,
                        block: Some("*D1".into()),
                        overrides: Map::new(),
                    },
                },
                AnnoContext {
                    scale: "1:50".into(),
                    factor: Some(50.0),
                    is_default: false,
                    data: AnnoContextData::Dimension {
                        defpt: Some(Vec3::new(0.0, 75.0, 0.0)),
                        p13: None,
                        p14: None,
                        p15: None,
                        text_mid: Vec3::new(120.0, 75.0, 0.0),
                        user_text_pos: true,
                        text_rotation: FRAC_PI_2,
                        block: Some("*D2".into()),
                        overrides: ctx50_ov,
                    },
                },
            ],
            ..Common::default()
        },
        kind: EntityKind::Dimension(dm),
    };

    let s20 = anno_scaled(&e, 20.0);
    let EntityKind::Dimension(d20) = &s20.kind else { panic!("expected Dimension") };
    assert_eq!(d20.block.as_deref(), Some("*D1"));
    assert_eq!(d20.overrides.get("scale").and_then(|v| v.as_f64()), Some(20.0));
    assert_eq!(d20.text_rotation, 0.0);

    let s50 = anno_scaled(&e, 50.0);
    let EntityKind::Dimension(d50) = &s50.kind else { panic!("expected Dimension") };
    assert_eq!(d50.block.as_deref(), Some("*D2"));
    assert_eq!(d50.overrides.get("scale").and_then(|v| v.as_f64()), Some(50.0));
    assert_eq!(d50.overrides.get("forceLineInside").and_then(|v| v.as_bool()), Some(true));
    assert_eq!(d50.defpt, Vec3::new(0.0, 75.0, 0.0));
    assert_eq!(d50.text_mid, Vec3::new(120.0, 75.0, 0.0));
    assert!(d50.user_text_pos);
    assert!((d50.text_rotation - FRAC_PI_2).abs() < 1e-12);

    // Unsupported scale has no stored context: clears `*D` block and uses `view = 200.0` (not `200 / 100`).
    let s200 = anno_scaled(&e, 200.0);
    let EntityKind::Dimension(d200) = &s200.kind else { panic!("expected Dimension") };
    assert_eq!(d200.block, None);
    assert_eq!(d200.overrides.get("scale").and_then(|v| v.as_f64()), Some(200.0));
}

#[test]
fn unmatched_view_uses_default_context_geometry_and_overrides() {
    // Scales are listed 1:20 first, but the default context (group 290) is 1:50.
    let mut ctx50_ov = Map::new();
    ctx50_ov.insert("forceLineInside".into(), json!(true));
    ctx50_ov.insert("suppressExt1".into(), json!(true));
    ctx50_ov.insert("suppressExt2".into(), json!(true));
    let dm = Dimension {
        kind: DimKind::Linear { rotation: 0.0 },
        defpt: Vec3::new(0.0, 50.0, 0.0),
        p13: Vec3::new(0.0, 0.0, 0.0),
        p14: Vec3::new(100.0, 0.0, 0.0),
        p15: Vec3::ZERO,
        p16: Vec3::ZERO,
        text_mid: Vec3::new(50.0, 50.0, 0.0),
        insertion_point: Vec3::ZERO,
        user_text_pos: false,
        text: String::new(),
        style: "Standard".into(),
        measurement: 100.0,
        text_rotation: 0.0,
        block: Some("*D1".into()),
        overrides: Map::new(),
        assoc: Vec::new(),
        marks: DimMarks::default(),
    };
    let e = Entity {
        handle: Handle(1),
        common: Common {
            anno_scales: vec![AnnoScale::new("1:20", 1.0, 20.0), AnnoScale::new("1:50", 1.0, 50.0)],
            anno_authored: Some(20.0),
            anno_contexts: vec![
                AnnoContext {
                    scale: "1:20".into(),
                    factor: Some(20.0),
                    is_default: false,
                    data: AnnoContextData::Dimension {
                        defpt: Some(Vec3::new(0.0, 50.0, 0.0)),
                        p13: None,
                        p14: None,
                        p15: None,
                        text_mid: Vec3::new(50.0, 50.0, 0.0),
                        user_text_pos: false,
                        text_rotation: 0.0,
                        block: Some("*D1".into()),
                        overrides: Map::new(),
                    },
                },
                AnnoContext {
                    scale: "1:50".into(),
                    factor: Some(50.0),
                    is_default: true,
                    data: AnnoContextData::Dimension {
                        defpt: Some(Vec3::new(0.0, 75.0, 0.0)),
                        p13: None,
                        p14: None,
                        p15: None,
                        text_mid: Vec3::new(120.0, 75.0, 0.0),
                        user_text_pos: true,
                        text_rotation: FRAC_PI_2,
                        block: Some("*D2".into()),
                        overrides: ctx50_ov,
                    },
                },
            ],
            ..Common::default()
        },
        kind: EntityKind::Dimension(dm),
    };

    // CANNOSCALE 1:1 is not in the object's list; ANNOALLVISIBLE 1 uses the default (1:50) context.
    assert_eq!(anno_draw(&e, 1.0, true), AnnoDraw::Scaled(50.0));
    assert_eq!(anno_draw(&e, 1.0, false), AnnoDraw::Hidden);
    assert_eq!(e.common.displayed_anno_scale("1:1"), Some("1:50"));
    assert_eq!(e.common.displayed_anno_scale("1:20"), Some("1:20"));

    let AnnoDraw::Scaled(f) = anno_draw(&e, 1.0, true) else { panic!("expected Scaled") };
    let s = anno_scaled(&e, f);
    let EntityKind::Dimension(d) = &s.kind else { panic!("expected Dimension") };
    assert_eq!(d.block.as_deref(), Some("*D2"));
    assert_eq!(d.text_mid, Vec3::new(120.0, 75.0, 0.0));
    assert!(d.user_text_pos);
    assert!((d.text_rotation - FRAC_PI_2).abs() < 1e-12);
    assert_eq!(d.overrides.get("suppressExt1").and_then(|v| v.as_bool()), Some(true));
    assert_eq!(d.overrides.get("suppressExt2").and_then(|v| v.as_bool()), Some(true));
    assert_eq!(d.overrides.get("scale").and_then(|v| v.as_f64()), Some(50.0));
}

#[test]
fn removed_authored_scale_falls_back_to_remaining_scale() {
    let mut e = Entity {
        handle: Handle(2),
        common: Common {
            anno_scales: vec![AnnoScale::new("1:500", 1.0, 500.0)],
            anno_authored: Some(200.0),
            anno_contexts: Vec::new(),
            ..Common::default()
        },
        kind: EntityKind::Dimension(Dimension {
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
            style: "Standard".into(),
            measurement: 1000.0,
            text_rotation: 0.0,
            block: Some("*D1".into()),
            overrides: Map::new(),
            assoc: Vec::new(),
            marks: DimMarks::default(),
        }),
    };
    // Stale `anno_authored` (200) was removed from `anno_scales`; fallback must pick 1:500.
    assert_eq!(anno_draw(&e, 1.0, true), AnnoDraw::Scaled(500.0));
    assert_eq!(e.common.displayed_anno_scale("1:1"), Some("1:500"));
    let s = anno_scaled(&e, 500.0);
    let EntityKind::Dimension(d) = &s.kind else { panic!("expected Dimension") };
    assert_eq!(d.overrides.get("scale").and_then(|v| v.as_f64()), Some(500.0));
    // Re-adding 1:200 keeps `anno_authored` matching if present again.
    e.common.anno_scales.push(AnnoScale::new("1:200", 1.0, 200.0));
    assert_eq!(anno_draw(&e, 1.0, true), AnnoDraw::Scaled(200.0));
}

#[test]
fn angular_two_line_context_point_is_the_arc_location_and_keeps_entity_block() {
    // ANGDIM group 11 is the arc point (p16). An unresolved context *D must not drop the
    // entity's block or overwrite the second line's start (defpt).
    let arc_pt = Vec3::new(3.0, 0.5, 0.0);
    let defpt = Vec3::new(2.0, 0.7, 0.0);
    let dm = Dimension {
        kind: DimKind::Angular,
        defpt,
        p13: Vec3::new(-2.0, 0.0, 0.0),
        p14: Vec3::new(-1.0, 0.0, 0.0),
        p15: Vec3::new(1.8, 0.7, 0.0),
        p16: Vec3::new(3.0, 1.0, 0.0),
        text_mid: Vec3::new(3.2, 0.6, 0.0),
        insertion_point: Vec3::ZERO,
        user_text_pos: false,
        text: String::new(),
        style: "Standard".into(),
        measurement: 21.0_f64.to_radians(),
        text_rotation: 0.0,
        block: Some("*D7".into()),
        overrides: Map::new(),
        assoc: Vec::new(),
        marks: DimMarks::default(),
    };
    let e = Entity {
        handle: Handle(1),
        common: Common {
            anno_scales: vec![AnnoScale::new("1:20", 1.0, 20.0)],
            anno_authored: Some(20.0),
            anno_contexts: vec![AnnoContext {
                scale: "1:20".into(),
                factor: Some(20.0),
                is_default: true,
                data: AnnoContextData::Dimension {
                    defpt: Some(arc_pt),
                    p13: None,
                    p14: None,
                    p15: None,
                    text_mid: Vec3::new(3.2, 0.6, 0.0),
                    user_text_pos: false,
                    text_rotation: 0.0,
                    block: None,
                    overrides: Map::new(),
                },
            }],
            ..Common::default()
        },
        kind: EntityKind::Dimension(dm),
    };
    let s = anno_scaled(&e, 20.0);
    let EntityKind::Dimension(d) = &s.kind else { panic!("expected Dimension") };
    assert_eq!(d.block.as_deref(), Some("*D7"));
    assert_eq!(d.p16, arc_pt);
    assert_eq!(d.defpt, defpt);
}

#[test]
fn angular_three_point_context_point_stays_on_defpt() {
    let arc_pt = Vec3::new(-3.0, -3.0, 0.0);
    let dm = Dimension {
        kind: DimKind::Angular3P,
        defpt: Vec3::new(-2.0, -2.0, 0.0),
        p13: Vec3::new(10.0, 0.0, 0.0),
        p14: Vec3::new(0.0, 2.0, 0.0),
        p15: Vec3::ZERO,
        p16: Vec3::ZERO,
        text_mid: Vec3::new(-2.0, -2.0, 0.0),
        insertion_point: Vec3::ZERO,
        user_text_pos: false,
        text: String::new(),
        style: "Standard".into(),
        measurement: 270.0_f64.to_radians(),
        text_rotation: 0.0,
        block: Some("*D3".into()),
        overrides: Map::new(),
        assoc: Vec::new(),
        marks: DimMarks::default(),
    };
    let e = Entity {
        handle: Handle(2),
        common: Common {
            anno_scales: vec![AnnoScale::new("1:20", 1.0, 20.0)],
            anno_authored: Some(20.0),
            anno_contexts: vec![AnnoContext {
                scale: "1:20".into(),
                factor: Some(20.0),
                is_default: true,
                data: AnnoContextData::Dimension {
                    defpt: Some(arc_pt),
                    p13: None,
                    p14: None,
                    p15: None,
                    text_mid: Vec3::new(-2.0, -2.0, 0.0),
                    user_text_pos: false,
                    text_rotation: 0.0,
                    block: None,
                    overrides: Map::new(),
                },
            }],
            ..Common::default()
        },
        kind: EntityKind::Dimension(dm),
    };
    let s = anno_scaled(&e, 20.0);
    let EntityKind::Dimension(d) = &s.kind else { panic!("expected Dimension") };
    assert_eq!(d.block.as_deref(), Some("*D3"));
    assert_eq!(d.defpt, arc_pt);
    assert_eq!(d.p16, Vec3::ZERO);
}
