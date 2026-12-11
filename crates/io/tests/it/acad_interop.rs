//! What AutoCAD reads from DraftCraft's DWG and DXF as it is, without recomputing it: justified
//! text's insertion point (#1050), DIMPOST (#1053), the current dimension style and its header
//! variables (#1051), the colours of a dimension's `*D` block (#1052) and the stored measurement
//! of a rotated linear dimension (#1054) and of angular dimensions.

use draftcraft_color::Color;
use draftcraft_doc::{Common, DimKind, DimStyle, Dimension, Drawing, EntityKind, HAlign, Space, Text, VAlign};
use draftcraft_geom::Vec3;
use draftcraft_io::{SaveOptions, Version, read, read_dxf, write_dxf, write_with};

fn dwg_roundtrip(d: &Drawing) -> Drawing {
    let dwg = write_with(d, "case.dwg", &SaveOptions { version: Some(Version::R2018), binary: false }).unwrap();
    read(&dwg, "case.dwg").unwrap()
}

/// `(code, value)` pairs of a DXF, values trimmed.
fn tags(dxf: &str) -> Vec<(i32, String)> {
    let lines: Vec<&str> = dxf.lines().collect();
    lines.chunks(2).filter_map(|c| Some((c.first()?.trim().parse().ok()?, c.get(1)?.trim().to_string()))).collect()
}

fn text(value: &str, at: Vec3, h: HAlign, v: VAlign) -> EntityKind {
    EntityKind::Text(Text {
        insert: at,
        align_pt: Some(at),
        height: 5.0,
        value: value.into(),
        rotation: 0.0,
        width_factor: 1.0,
        oblique: 0.0,
        style: "Standard".into(),
        halign: h,
        valign: v,
        backwards: false,
        upside_down: false,
    })
}

#[test]
fn justified_text_is_written_with_its_baseline_start_as_insertion_point() {
    let mut d = Drawing::new_metric();
    d.add(&Space::Model, Common::default(), text("MIDDLE CENTER", Vec3::new(100.0, 50.0, 0.0), HAlign::Center, VAlign::Middle)).unwrap();
    d.add(&Space::Model, Common::default(), text("BOTTOM RIGHT", Vec3::new(100.0, 30.0, 0.0), HAlign::Right, VAlign::Bottom)).unwrap();
    let width = |s: &str| draftcraft_fonts::line_width(s, 5.0, 1.0);
    let near = |a: f64, b: f64| (a - b).abs() < 1e-6;

    // DXF: group 10 is where the baseline starts, group 11 the alignment point.
    let t = tags(&write_dxf(&d));
    let texts: Vec<usize> = t.iter().enumerate().filter(|(_, (c, v))| *c == 0 && v == "TEXT").map(|(i, _)| i).collect();
    let group = |start: usize, code: i32| -> f64 { t[start..].iter().find(|(c, _)| *c == code).unwrap().1.parse().unwrap() };
    assert_eq!(texts.len(), 2);
    assert!(near(group(texts[0], 10), 100.0 - width("MIDDLE CENTER") / 2.0), "{}", group(texts[0], 10));
    assert!(near(group(texts[0], 11), 100.0));
    assert!(near(group(texts[1], 10), 100.0 - width("BOTTOM RIGHT")), "{}", group(texts[1], 10));

    // DWG: the same, through the bridge.
    let back = dwg_roundtrip(&d);
    let starts: Vec<(f64, f64)> = back
        .model
        .iter()
        .filter_map(|e| match &e.kind {
            EntityKind::Text(t) => Some((t.insert.x, t.align_pt.map_or(f64::NAN, |a| a.x))),
            _ => None,
        })
        .collect();
    assert_eq!(starts.len(), 2);
    assert!(near(starts[0].0, 100.0 - width("MIDDLE CENTER") / 2.0) && near(starts[0].1, 100.0), "{starts:?}");
    assert!(near(starts[1].0, 100.0 - width("BOTTOM RIGHT")) && near(starts[1].1, 100.0), "{starts:?}");
}

/// A metric drawing whose current style is S25 (text 0.25, 2 decimals, DIMSCALE 25, red lines,
/// green text), with one dimension.
fn s25(kind: DimKind, p13: Vec3, p14: Vec3, defpt: Vec3) -> Drawing {
    let mut d = Drawing::new_metric();
    d.dim_styles.push(DimStyle {
        name: "S25".into(),
        scale: 25.0,
        text_height: 0.25,
        decimals: 2,
        dim_line_color: Color::from_aci(1),
        ext_line_color: Color::from_aci(1),
        text_color: Color::from_aci(3),
        ..DimStyle::default()
    });
    d.header.set_str("DIMSTYLE", "S25");
    let dm = Dimension {
        kind,
        defpt,
        text_mid: Vec3::ZERO,
        p13,
        p14,
        p15: Vec3::ZERO,
        p16: Vec3::ZERO,
        text: String::new(),
        style: "S25".into(),
        measurement: 0.0,
        text_rotation: 0.0,
        user_text_pos: false,
        block: None,
        overrides: Default::default(),
        assoc: Vec::new(),
        marks: Default::default(),
        insertion_point: Vec3::ZERO,
    };
    d.add(&Space::Model, Common::default(), EntityKind::Dimension(dm)).unwrap();
    d
}

fn linear(d_rotation: f64) -> Drawing {
    s25(DimKind::Linear { rotation: d_rotation }, Vec3::ZERO, Vec3::new(100.0, 0.0, 0.0), Vec3::new(50.0, -20.0, 0.0))
}

#[test]
fn the_current_dimension_style_and_its_variables_reach_autocad() {
    let d = linear(0.0);
    let t = tags(&write_dxf(&d));
    let var = |name: &str| t.windows(2).find(|w| w[0] == (9, name.to_string())).map(|w| w[1].1.clone());
    assert_eq!(var("$DIMSTYLE").as_deref(), Some("S25"));
    assert_eq!(var("$DIMTXT").and_then(|v| v.parse::<f64>().ok()), Some(0.25));
    assert_eq!(var("$DIMDEC").as_deref(), Some("2"));
    assert_eq!(var("$DIMCLRT").as_deref(), Some("3"));
    // DIMPOST is written even when empty (#1053).
    let back = dwg_roundtrip(&d);
    assert_eq!(back.header.str("DIMSTYLE", ""), "S25", "the DWG keeps the current style");
    for s in &back.dim_styles {
        assert_eq!(s.post, "", "{}: DIMPOST stays empty, not \"<>\"", s.name);
    }
}

#[test]
fn a_dimension_block_takes_the_style_colours() {
    let d = linear(0.0);
    let t = tags(&write_dxf(&d));
    let blocks = t.iter().position(|(c, v)| *c == 2 && v == "BLOCKS").unwrap();
    let start = blocks + t[blocks..].iter().position(|(c, v)| *c == 2 && v.starts_with("*D")).unwrap();
    let end = start + t[start..].iter().position(|(c, v)| *c == 0 && v == "ENDBLK").unwrap();
    let mut colors: Vec<(String, i64)> = Vec::new();
    let mut kind = String::new();
    for (c, v) in &t[start..end] {
        match c {
            0 => kind = v.clone(),
            62 => colors.push((kind.clone(), v.parse().unwrap())),
            _ => {}
        }
    }
    assert!(colors.iter().any(|(k, c)| k == "LINE" && *c == 1), "{colors:?}");
    assert!(colors.iter().any(|(k, c)| k == "MTEXT" && *c == 3), "{colors:?}");
    assert!(!colors.iter().any(|(_, c)| *c == 0), "nothing ByBlock: {colors:?}");
}

#[test]
fn a_rotated_linear_dimension_stores_its_projected_length() {
    let d = s25(
        DimKind::Linear { rotation: std::f64::consts::FRAC_PI_2 },
        Vec3::new(-5.0, 0.0, 0.0),
        Vec3::new(0.0, 210.0, 0.0),
        Vec3::new(-40.0, 105.0, 0.0),
    );
    let m = stored_measurement(&d);
    assert!((m - 210.0).abs() < 1e-9, "group 42 = {m}");
}

/// Group 10 and the value of every TEXT in a DXF, in file order.
fn text_starts(dxf: &str) -> Vec<(String, draftcraft_geom::Vec2)> {
    let t = tags(dxf);
    let mut out = Vec::new();
    for (i, (c, v)) in t.iter().enumerate() {
        if *c == 0 && v == "TEXT" {
            let end = t[i + 1..].iter().position(|(c, _)| *c == 0).map_or(t.len(), |k| i + 1 + k);
            let g = |code: i32| t[i + 1..end].iter().find(|(c, _)| *c == code).map(|(_, v)| v.clone());
            let num = |code: i32| g(code).and_then(|v| v.parse::<f64>().ok()).unwrap_or(f64::NAN);
            out.push((g(1).unwrap_or_default(), draftcraft_geom::Vec2::new(num(10), num(20))));
        }
    }
    out
}

/// Justified TEXT made in DraftCraft (insertion point = alignment point) is written with its
/// baseline start in group 10, for every justification and rotated too: placed baseline-left at
/// the written group 10, each text covers what DraftCraft draws for the justified one. Left Middle
/// and Left Bottom were kept at the alignment point, half or a third of a height off, because
/// that point passed for AutoCAD's own (test by @lee-cyrille-maskell, from their fix for #1050).
#[test]
fn justified_text_made_here_writes_its_baseline_start_for_every_justification() {
    use HAlign::{Center, Left, Right};
    use VAlign::{Baseline, Bottom, Top};
    let just = [
        (Left, Baseline),
        (Center, Baseline),
        (Right, Baseline),
        (HAlign::Middle, Baseline),
        (Left, Top),
        (Center, Top),
        (Right, Top),
        (Left, VAlign::Middle),
        (Center, VAlign::Middle),
        (Right, VAlign::Middle),
        (Left, Bottom),
        (Center, Bottom),
        (Right, Bottom),
    ];
    let mut d = Drawing::new_imperial();
    let mut made = Vec::new();
    for (i, &(h, v)) in just.iter().enumerate() {
        for rotation in [0.0, 0.5] {
            let at = Vec3::new(100.0, 400.0 - 22.0 * i as f64, 0.0);
            let left = h == Left && v == Baseline;
            let t = Text {
                insert: at,
                align_pt: if left { None } else { Some(at) },
                height: 5.0,
                value: format!("{h:?} {v:?} {rotation} Hxg"),
                rotation,
                width_factor: 0.8,
                oblique: 0.0,
                style: "Standard".into(),
                halign: h,
                valign: v,
                backwards: false,
                upside_down: false,
            };
            d.add(&Space::Model, Common::default(), EntityKind::Text(t.clone())).unwrap();
            made.push(t);
        }
    }
    let dxf = write_dxf(&d);
    let starts = text_starts(&dxf);
    assert_eq!(starts.len(), made.len());
    let near = |a: draftcraft_geom::Vec2, b: draftcraft_geom::Vec2| (a.x - b.x).abs() < 1e-6 && (a.y - b.y).abs() < 1e-6;
    for (t, (value, p)) in made.iter().zip(&starts) {
        assert_eq!(&t.value, value);
        let (_, want) = draftcraft_render::place_text_entity(&d, t, &t.value);
        let start = Text { insert: Vec3::new(p.x, p.y, 0.0), align_pt: None, halign: Left, valign: Baseline, ..t.clone() };
        let (_, got) = draftcraft_render::place_text_entity(&d, &start, &start.value);
        assert!(near(got.min, want.min) && near(got.max, want.max), "{value}: drawn {want:?}, from group 10 {got:?}");
    }
    // Read back and saved again, group 10 stays put.
    let back = read(dxf.as_bytes(), "t.dxf").unwrap();
    assert_eq!(text_starts(&write_dxf(&back)), starts);
}

/// The measurement (DXF group 42) the dimension of `d`'s DWG stores.
fn stored_measurement(d: &Drawing) -> f64 {
    let dwg = write_with(d, "case.dwg", &SaveOptions { version: Some(Version::R2018), binary: false }).unwrap();
    let all = crate::dwg_dimension_measurements(&dwg);
    assert_eq!(all.len(), 1, "{all:?}");
    all[0]
}

fn polar(deg: f64, r: f64) -> Vec3 {
    let a = deg.to_radians();
    Vec3::new(r * a.cos(), r * a.sin(), 0.0)
}

/// Angular dimensions store their angle too, in radians as AutoCAD does (0.0 in 0.6.2).
#[test]
fn an_angular_dimension_stores_its_angle_in_radians() {
    // Three points: vertex (p15) at the origin, legs through p13 and p14, the arc through defpt.
    for deg in [60.0, 174.0] {
        let d = s25(DimKind::Angular3P, polar(0.0, 20.0), polar(deg, 20.0), polar(deg / 2.0, 15.0));
        let m = stored_measurement(&d);
        assert!((m - f64::to_radians(deg)).abs() < 1e-9, "{deg}°: group 42 = {m}");
    }
    // Two lines, 120° apart: p13-p14 and defpt-p15, the arc through p16.
    let mut d = s25(DimKind::Angular, polar(0.0, 5.0), polar(0.0, 20.0), polar(120.0, 5.0));
    let h = d.model.iter().find(|e| matches!(e.kind, EntityKind::Dimension(_))).unwrap().handle;
    d.modify_entity(h, |e| {
        if let EntityKind::Dimension(dm) = &mut e.kind {
            dm.p15 = polar(120.0, 20.0);
            dm.p16 = polar(60.0, 15.0);
        }
    })
    .unwrap();
    let m = stored_measurement(&d);
    assert!((m - f64::to_radians(120.0)).abs() < 1e-9, "two lines: group 42 = {m}");
}

/// A justified text read from AutoCAD keeps AutoCAD's insertion point (exact for its own fonts)
/// when it is near DraftCraft's; only a stale one (the alignment point, or a text that has since
/// changed length) is replaced.
#[test]
fn an_insertion_point_from_autocad_is_kept() {
    let mut d = Drawing::new_metric();
    let at = Vec3::new(100.0, 50.0, 0.0);
    let ours = 100.0 - draftcraft_fonts::line_width("MIDDLE CENTER", 5.0, 1.0) / 2.0;
    let mut k = text("MIDDLE CENTER", at, HAlign::Center, VAlign::Middle);
    if let EntityKind::Text(t) = &mut k {
        // AutoCAD's font is a little narrower than DraftCraft's.
        t.insert = Vec3::new(ours + 2.5, 47.5, 0.0);
    }
    d.add(&Space::Model, Common::default(), k).unwrap();
    let t = tags(&write_dxf(&d));
    let i = t.iter().position(|(c, v)| *c == 0 && v == "TEXT").unwrap();
    let x: f64 = t[i..].iter().find(|(c, _)| *c == 10).unwrap().1.parse().unwrap();
    assert!((x - (ours + 2.5)).abs() < 1e-9, "kept: {x}");
}

/// The group 10 of the first TEXT of a DXF.
fn first_text_start(dxf: &str) -> f64 {
    let t = tags(dxf);
    let at = t.iter().position(|(c, v)| *c == 0 && v == "TEXT").unwrap();
    t[at..].iter().find(|(c, _)| *c == 10).unwrap().1.parse().unwrap()
}

/// A justified text keeps the baseline start its file stored while it is unedited, also one far
/// from where DraftCraft's font puts it: AutoCAD's fonts are wider or narrower than DraftCraft's,
/// and such texts moved on every save. Edited, it is computed again.
#[test]
fn an_unedited_justified_text_keeps_its_stored_baseline_start() {
    let mut d = Drawing::new_metric();
    let h = d.add(&Space::Model, Common::default(), text("TITLE", Vec3::new(100.0, 50.0, 0.0), HAlign::Center, VAlign::Middle)).unwrap();
    let computed = first_text_start(&write_dxf(&d));
    // The file stores a start 20 units further left: a font twice as wide (DraftCraft's test
    // keeps only points within a tenth of the width and half a height of its own).
    let stored = computed - 20.0;
    let mut first = true;
    let src: String = tags(&write_dxf(&d))
        .into_iter()
        .scan(false, |in_text, (c, v)| {
            if c == 0 {
                *in_text = v == "TEXT";
            }
            let v = if *in_text && c == 10 && std::mem::take(&mut first) { stored.to_string() } else { v };
            Some(format!("{c}\n{v}\n"))
        })
        .collect();
    let read_back = read(src.as_bytes(), "t.dxf").unwrap();
    assert!((first_text_start(&write_dxf(&read_back)) - stored).abs() < 1e-9, "DXF keeps it");
    let once = dwg_roundtrip(&read_back);
    assert!((first_text_start(&write_dxf(&once)) - stored).abs() < 1e-9, "DWG keeps it");
    assert!((first_text_start(&write_dxf(&dwg_roundtrip(&once))) - stored).abs() < 1e-9, "DWG saved twice keeps it");
    // Edited, the text is placed by DraftCraft's font again.
    let mut edited = read_back.clone();
    edited
        .modify_entity(h, |e| {
            if let EntityKind::Text(t) = &mut e.kind {
                t.value = "T".into();
            }
        })
        .unwrap();
    let width = draftcraft_fonts::line_width("T", 5.0, 1.0);
    let got = first_text_start(&write_dxf(&edited));
    assert!((got - (100.0 - width / 2.0)).abs() < 1e-6, "edited: computed, got {got}, stored {stored}, want {}", 100.0 - width / 2.0);
}

/// The header's DIM* values that differ from the current style (AutoCAD's style overrides) are
/// saved as they are, in DXF and DWG: writing the style's values instead resized every dimension
/// AutoCAD draws after the save (in up to 90 files of the corpus, text 0.18 became 10). Editing
/// the style makes it current again (`sync_dim_vars`), and its values are written.
#[test]
fn the_headers_dimension_overrides_survive_dxf_and_dwg() {
    let mut d = linear(0.0);
    d.header.set_f64("DIMTXT", 0.18);
    d.header.set_i64("DIMDEC", 4);
    let var = |text: &str, name: &str| {
        let t = tags(text);
        t.windows(2).find(|w| w[0] == (9, name.to_string())).map(|w| w[1].1.clone())
    };
    let dxf = write_dxf(&d);
    assert_eq!(var(&dxf, "$DIMTXT").and_then(|v| v.parse::<f64>().ok()), Some(0.18), "DXF");
    assert_eq!(var(&dxf, "$DIMDEC").as_deref(), Some("4"), "DXF");
    assert_eq!(var(&dxf, "$DIMCLRT").as_deref(), Some("3"), "the style's where the header has none");
    let back = dwg_roundtrip(&d);
    assert_eq!(back.header.get("DIMTXT").and_then(draftcraft_doc::HVal::as_f64), Some(0.18), "DWG");
    let dxf = write_dxf(&back);
    assert_eq!(var(&dxf, "$DIMTXT").and_then(|v| v.parse::<f64>().ok()), Some(0.18), "DWG, then DXF");
    // Edited, the style is current again.
    d.sync_dim_vars();
    assert_eq!(var(&write_dxf(&d), "$DIMTXT").and_then(|v| v.parse::<f64>().ok()), Some(0.25), "after an edit");
}

/// The header's dimension linetypes (`$DIMLTYPE`, `$DIMLTEX1`, `$DIMLTEX2`) are written by name,
/// as AutoCAD's DXF has them, and reach the DWG header: a DWG whose header names the ByBlock
/// linetype lost the reference when saved again. A name the drawing has no linetype for isn't
/// written.
#[test]
fn the_headers_dimension_linetypes_survive_dxf_and_dwg() {
    let mut d = linear(0.0);
    d.header.set("DIMLTYPE", draftcraft_doc::HVal::Str("ByBlock".into()));
    d.header.set("DIMLTEX1", draftcraft_doc::HVal::Str("Continuous".into()));
    d.header.set("DIMLTEX2", draftcraft_doc::HVal::Str("NO SUCH LINETYPE".into()));
    let var = |text: &str, name: &str| {
        let t = tags(text);
        t.windows(2).find(|w| w[0] == (9, name.to_string())).map(|w| (w[1].0, w[1].1.clone()))
    };
    let dxf = write_dxf(&d);
    assert_eq!(var(&dxf, "$DIMLTYPE"), Some((6, "ByBlock".to_string())), "DXF");
    assert_eq!(var(&dxf, "$DIMLTEX1"), Some((6, "Continuous".to_string())), "DXF");
    assert!(var(&dxf, "$DIMLTEX2").is_none_or(|(_, v)| v.is_empty()), "a linetype the drawing doesn't have");
    let from_dxf = read_dxf(dxf.as_bytes()).unwrap();
    assert_eq!(from_dxf.header.str("DIMLTEX1", ""), "Continuous", "DXF read back");
    let back = dwg_roundtrip(&d);
    let name = |v: &str| back.header.str(v, "");
    assert!(name("DIMLTYPE").eq_ignore_ascii_case("ByBlock"), "DWG: {:?}", name("DIMLTYPE"));
    assert!(name("DIMLTEX1").eq_ignore_ascii_case("Continuous"), "DWG: {:?}", name("DIMLTEX1"));
}

/// A header text style or arrowhead the drawing has no style or block for (left behind by a
/// rename or a deletion) isn't saved as an override: the current style's own is written, so
/// AutoCAD doesn't fall back to Standard text and DraftCraft doesn't read back an override to a
/// style that isn't there. Built-in arrowheads and styles the drawing has stay overrides.
#[test]
fn header_dimension_names_the_drawing_lacks_are_not_saved_as_overrides() {
    let mut d = linear(0.0);
    d.text_styles.push(draftcraft_doc::TextStyle { name: "Notes".into(), ..Default::default() });
    let own = d.dim_style("S25").map(|s| s.text_style.clone()).unwrap();
    let var = |text: &str, name: &str| {
        let t = tags(text);
        t.windows(2).find(|w| w[0] == (9, name.to_string())).map(|w| w[1].1.clone())
    };
    d.header.set_str("DIMTXSTY", "Gone");
    d.header.set_str("DIMBLK", "_DOT");
    d.header.set_str("DIMBLK1", "NO SUCH BLOCK");
    d.header.set_str("DIMLDRBLK", "Missing");
    let dxf = write_dxf(&d);
    assert_eq!(var(&dxf, "$DIMTXSTY"), Some(own.clone()), "the style's own text style");
    assert_eq!(var(&dxf, "$DIMBLK").as_deref(), Some("_DOT"), "a built-in arrowhead stays an override");
    assert!(var(&dxf, "$DIMBLK1").is_none_or(|v| v.is_empty()), "{:?}", var(&dxf, "$DIMBLK1"));
    assert!(var(&dxf, "$DIMLDRBLK").is_none_or(|v| v.is_empty()), "{:?}", var(&dxf, "$DIMLDRBLK"));
    let back = read_dxf(dxf.as_bytes()).unwrap();
    assert!(!back.dim_overrides().contains_key("textStyle"), "{:?}", back.dim_overrides());
    assert!(!back.dim_overrides().contains_key("arrowBlock1"), "{:?}", back.dim_overrides());
    assert!(dwg_roundtrip(&d).header.str("DIMTXSTY", "").eq_ignore_ascii_case(&own), "DWG");
    // A text style the drawing has is an override, saved as it is.
    d.header.set_str("DIMTXSTY", "notes");
    assert_eq!(var(&write_dxf(&d), "$DIMTXSTY").as_deref(), Some("notes"));
}

/// `$DIMSAH` (separate arrowheads) follows the current style, as its DIMSTYLE record's 173 does:
/// kept as read, AutoCAD ignored the style's DIMBLK1/DIMBLK2, or used them when it had none.
#[test]
fn the_headers_separate_arrowheads_follow_the_current_style() {
    let mut d = linear(0.0);
    let var = |text: &str| {
        let t = tags(text);
        t.windows(2).find(|w| w[0] == (9, "$DIMSAH".to_string())).map(|w| w[1].1.clone())
    };
    d.header.set_i64("DIMSAH", 1);
    assert_eq!(var(&write_dxf(&d)).as_deref(), Some("0"), "a style without separate arrowheads");
    d.header.set_i64("DIMSAH", 0);
    if let Some(s) = d.dim_styles.iter_mut().find(|s| s.name == "S25") {
        s.arrow_block1 = "_DOT".into();
    }
    assert_eq!(var(&write_dxf(&d)).as_deref(), Some("1"), "a style with them");
    assert_eq!(dwg_roundtrip(&d).header.i64("DIMSAH", -1), 1, "DWG");
    // A header override of DIMBLK2 sets it too.
    if let Some(s) = d.dim_styles.iter_mut().find(|s| s.name == "S25") {
        s.arrow_block1.clear();
    }
    d.header.set_str("DIMBLK2", "_OPEN");
    assert_eq!(var(&write_dxf(&d)).as_deref(), Some("1"), "an override");
}
