//! Annotative scaling survives DXF (#468): the scale list (ACAD_SCALELIST of SCALE objects), the
//! multileader style's annotative flag (group 296), and DraftCraft's own record of CANNOSCALE,
//! ANNOALLVISIBLE, annotative blocks and each object's scales.

use std::sync::Arc;

use draftcraft_doc::{AnnoScale, Block, Common, Drawing, EntityKind, Insert, MLeaderStyle, Space, Text};
use draftcraft_geom::Vec3;
use draftcraft_io::{read_dxf, write_dxf};

fn text(value: &str) -> EntityKind {
    EntityKind::Text(Text {
        insert: Vec3::ZERO,
        align_pt: None,
        height: 2.5,
        value: value.into(),
        rotation: 0.0,
        width_factor: 1.0,
        oblique: 0.0,
        style: "Standard".into(),
        halign: Default::default(),
        valign: Default::default(),
        backwards: false,
        upside_down: false,
    })
}

fn drawing() -> Drawing {
    let mut d = Drawing::new_metric();
    d.scales.push(AnnoScale::new("Site plan", 1.0, 250.0));
    d.header.set_str("CANNOSCALE", "1:50");
    d.header.set_i64("ANNOALLVISIBLE", 0);
    let anno = Common { anno_scales: vec![AnnoScale::new("1:50", 1.0, 50.0), AnnoScale::new("Site plan", 1.0, 250.0)], ..Default::default() };
    d.add(&Space::Model, anno, text("ROOM")).unwrap();
    d.add(&Space::Model, Common::default(), text("PLAIN")).unwrap();
    let mut b = Block::new("TAG");
    b.annotative = true;
    b.entities.push(draftcraft_doc::Entity::new(draftcraft_doc::Handle(0x9000), text("T")));
    d.blocks.insert("TAG".into(), Arc::new(b));
    let ins = Insert {
        block: "TAG".into(),
        insert: Vec3::new(10.0, 0.0, 0.0),
        scale: Vec3::new(1.0, 1.0, 1.0),
        rotation: 0.0,
        attribs: Vec::new(),
        cols: 1,
        rows: 1,
        col_spacing: 0.0,
        row_spacing: 0.0,
        clip: None,
    };
    let on_paper = Common { anno_scales: vec![AnnoScale::unit()], ..Default::default() };
    d.add(&Space::Paper("Layout1".into()), on_paper, EntityKind::Insert(ins)).unwrap();
    d.mleader_styles.push(MLeaderStyle { name: "Callout".into(), annotative: true, ..Default::default() });
    d
}

fn scales_of(d: &Drawing, value: &str) -> Vec<String> {
    let e = d.model.iter().find(|e| matches!(&e.kind, EntityKind::Text(t) if t.value == value)).unwrap();
    e.common.anno_scales.iter().map(|s| s.name.clone()).collect()
}

#[test]
fn annotative_scaling_round_trips() {
    let d = drawing();
    let text = write_dxf(&d);
    assert!(text.contains("ACAD_SCALELIST") && text.contains("AcDbScale") && text.contains("DRAFTCRAFT_ANNOTATION"));
    let r = read_dxf(text.as_bytes()).unwrap();
    assert_eq!(r.scales, d.scales);
    assert_eq!(r.header.str("CANNOSCALE", ""), "1:50");
    assert_eq!(r.header.i64("ANNOALLVISIBLE", 1), 0);
    assert_eq!(scales_of(&r, "ROOM"), ["1:50", "Site plan"]);
    assert!(scales_of(&r, "PLAIN").is_empty());
    assert!(r.block("TAG").unwrap().annotative);
    let ins = r.layouts.iter().flat_map(|l| l.entities.iter()).find(|e| matches!(e.kind, EntityKind::Insert(_))).unwrap();
    assert_eq!(ins.common.anno_scales, [AnnoScale::unit()]);
    assert!(r.mleader_styles.iter().find(|s| s.name == "Callout").unwrap().annotative);
    assert!(!r.mleader_styles.iter().find(|s| s.name == "Standard").unwrap().annotative);
}

#[test]
fn plain_drawings_write_no_annotation_record_and_keep_their_default_list() {
    let d = Drawing::new_metric();
    let text = write_dxf(&d);
    assert!(!text.contains("DRAFTCRAFT_ANNOTATION"));
    let r = read_dxf(text.as_bytes()).unwrap();
    assert_eq!(r.scales, draftcraft_doc::metric_scales());
    assert_eq!(read_dxf(write_dxf(&Drawing::new_imperial()).as_bytes()).unwrap().scales, draftcraft_doc::imperial_scales());
}

#[test]
fn hostile_scales_and_records_are_ignored() {
    let text = write_dxf(&drawing());
    // A SCALE with zero paper units, and a broken annotation record.
    let bad = text.replacen("Site plan\r\n140\r\n1.0\r\n", "Site plan\r\n140\r\n0.0\r\n", 1);
    assert_ne!(bad, text, "the scale was written as expected");
    let r = read_dxf(bad.as_bytes()).unwrap();
    assert!(r.anno_scale("Site plan").is_none() && r.anno_scale("1:50").is_some());
    let start = text.find("{\"version\":1,\"cannoscale\"").unwrap();
    for junk in [
        "{\"version\":2}",
        "{\"version\":1,\"objects\":[{\"handle\":\"ZZ\",\"scales\":[{\"name\":\"x\",\"paperUnits\":-1,\"drawingUnits\":1}]}]}",
        "[[[[",
    ] {
        let end = start + text[start..].find("\r\n").unwrap();
        let t = format!("{}{}{}", &text[..start], junk, &text[end..]);
        let r = read_dxf(t.as_bytes()).unwrap();
        assert!(scales_of(&r, "ROOM").is_empty(), "{junk}");
    }
}

#[test]
fn autocad_context_data_and_annotative_xdata_load_and_roundtrip() {
    use draftcraft_doc::AnnoContextData;
    use draftcraft_io::{read, write};

    // Synthetic R2007+ DXF with:
    // - SCALE objects 1:20 (500) and 1:50 (501) in ACAD_SCALELIST
    // - An annotative DIMENSION (600) with xdictionary (610) -> AcDbContextDataManager (611)
    //   -> ACDB_ANNOTATIONSCALES (612) -> two ACDB_ALDIMOBJECTCONTEXTDATA_CLASS records (620, 621)
    // - An annotative TEXT (700) carrying only AcadAnnotative xdata with trailing NUL ("AnnotativeData\0")
    let dxf = "\
0\r\nSECTION\r\n2\r\nHEADER\r\n\
9\r\n$ACADVER\r\n1\r\nAC1021\r\n\
9\r\n$CANNOSCALE\r\n1\r\n1:20\r\n\
0\r\nENDSEC\r\n\
0\r\nSECTION\r\n2\r\nENTITIES\r\n\
0\r\nDIMENSION\r\n5\r\n600\r\n102\r\n{ACAD_XDICTIONARY\r\n360\r\n610\r\n102\r\n}\r\n100\r\nAcDbEntity\r\n8\r\n0\r\n100\r\nAcDbDimension\r\n2\r\n*D1\r\n10\r\n0.0\r\n20\r\n50.0\r\n30\r\n0.0\r\n11\r\n50.0\r\n21\r\n50.0\r\n31\r\n0.0\r\n70\r\n32\r\n3\r\nStandard\r\n100\r\nAcDbAlignedDimension\r\n13\r\n0.0\r\n23\r\n0.0\r\n33\r\n0.0\r\n14\r\n100.0\r\n24\r\n0.0\r\n34\r\n0.0\r\n\
0\r\nTEXT\r\n5\r\n700\r\n100\r\nAcDbEntity\r\n8\r\n0\r\n100\r\nAcDbText\r\n10\r\n1.0\r\n20\r\n2.0\r\n30\r\n0.0\r\n40\r\n2.5\r\n1\r\nTAG\r\n100\r\nAcDbText\r\n1001\r\nAcadAnnotative\r\n1000\r\nAnnotativeData\0\r\n1002\r\n{\r\n1070\r\n1\r\n1070\r\n1\r\n1002\r\n}\r\n\
0\r\nENDSEC\r\n\
0\r\nSECTION\r\n2\r\nOBJECTS\r\n\
0\r\nDICTIONARY\r\n5\r\nC\r\n3\r\nACAD_SCALELIST\r\n350\r\n4F0\r\n\
0\r\nDICTIONARY\r\n5\r\n4F0\r\n3\r\nA0\r\n350\r\n500\r\n3\r\nA1\r\n350\r\n501\r\n\
0\r\nSCALE\r\n5\r\n500\r\n100\r\nAcDbScale\r\n70\r\n0\r\n300\r\n1:20\r\n140\r\n1.0\r\n141\r\n20.0\r\n290\r\n0\r\n\
0\r\nSCALE\r\n5\r\n501\r\n100\r\nAcDbScale\r\n70\r\n0\r\n300\r\n1:50\r\n140\r\n1.0\r\n141\r\n50.0\r\n290\r\n0\r\n\
0\r\nDICTIONARY\r\n5\r\n610\r\n3\r\nAcDbContextDataManager\r\n350\r\n611\r\n\
0\r\nDICTIONARY\r\n5\r\n611\r\n3\r\nACDB_ANNOTATIONSCALES\r\n350\r\n612\r\n\
0\r\nDICTIONARY\r\n5\r\n612\r\n3\r\n*A1\r\n350\r\n620\r\n3\r\n*A2\r\n350\r\n621\r\n\
0\r\nACDB_ALDIMOBJECTCONTEXTDATA_CLASS\r\n5\r\n620\r\n100\r\nAcDbObjectContextData\r\n70\r\n3\r\n290\r\n1\r\n100\r\nAcDbAnnotScaleObjectContextData\r\n340\r\n500\r\n100\r\nAcDbDimensionObjectContextData\r\n2\r\n*D1\r\n293\r\n1\r\n10\r\n50.0\r\n20\r\n50.0\r\n30\r\n0.0\r\n294\r\n1\r\n140\r\n0.0\r\n280\r\n0\r\n100\r\nAcDbAlignedDimensionObjectContextData\r\n11\r\n0.0\r\n21\r\n50.0\r\n31\r\n0.0\r\n\
0\r\nACDB_ALDIMOBJECTCONTEXTDATA_CLASS\r\n5\r\n621\r\n100\r\nAcDbObjectContextData\r\n70\r\n3\r\n290\r\n0\r\n100\r\nAcDbAnnotScaleObjectContextData\r\n340\r\n501\r\n100\r\nAcDbDimensionObjectContextData\r\n2\r\n*D2\r\n293\r\n1\r\n10\r\n125.0\r\n20\r\n75.0\r\n30\r\n0.0\r\n294\r\n0\r\n140\r\n1.5707963267948966\r\n298\r\n1\r\n280\r\n1\r\n100\r\nAcDbAlignedDimensionObjectContextData\r\n11\r\n0.0\r\n21\r\n75.0\r\n31\r\n0.0\r\n\
0\r\nENDSEC\r\n\
0\r\nEOF\r\n";

    let d = read_dxf(dxf.as_bytes()).unwrap();
    let dim = d.model.iter().find(|e| matches!(e.kind, EntityKind::Dimension(_))).unwrap();
    assert_eq!(dim.common.anno_scales.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["1:20", "1:50"]);
    assert_eq!(dim.common.anno_authored, Some(20.0));
    assert_eq!(dim.common.anno_contexts.len(), 2);
    let c50 = dim.common.anno_context_for(50.0).unwrap();
    assert!(!c50.is_default);
    let AnnoContextData::Dimension { defpt, text_mid, user_text_pos, text_rotation, block, overrides, .. } = &c50.data else {
        panic!("expected Dimension context data");
    };
    assert_eq!(*defpt, Some(Vec3::new(0.0, 75.0, 0.0)));
    assert_eq!(*text_mid, Vec3::new(125.0, 75.0, 0.0));
    assert!(*user_text_pos);
    assert!((*text_rotation - std::f64::consts::FRAC_PI_2).abs() < 1e-12);
    assert_eq!(block.as_deref(), Some("*D2"));
    assert_eq!(overrides.get("forceLineInside").and_then(|v| v.as_bool()), Some(true));

    let txt = d.model.iter().find(|e| matches!(e.kind, EntityKind::Text(_))).unwrap();
    assert_eq!(txt.common.anno_scales.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["1:20"]);

    // Survives DXF and DWG roundtrips via DRAFTCRAFT_ANNOTATION.
    let dxf_back = read_dxf(write_dxf(&d).as_bytes()).unwrap();
    let dim_dxf = dxf_back.model.iter().find(|e| matches!(e.kind, EntityKind::Dimension(_))).unwrap();
    assert_eq!(dim_dxf.common.anno_contexts.len(), 2);
    assert!(dim_dxf.common.anno_context_for(50.0).is_some());

    let dwg_bytes = write(&d, "anno_ctx.dwg").unwrap();
    let dwg_back = read(&dwg_bytes, "anno_ctx.dwg").unwrap();
    let dim_dwg = dwg_back.model.iter().find(|e| matches!(e.kind, EntityKind::Dimension(_))).unwrap();
    assert_eq!(dim_dwg.common.anno_contexts.len(), 2);
    assert!(dim_dwg.common.anno_context_for(50.0).is_some());
}

#[test]
fn annotative_objects_inside_blocks_keep_their_scales() {
    // A title block's annotative text: its scales and the scale it was authored at are kept in
    // DXF and DWG, like those of an object in model space.
    let mut d = drawing();
    let scales = vec![AnnoScale::new("1:50", 1.0, 50.0)];
    let b = Arc::make_mut(d.blocks.get_mut("TAG").unwrap());
    b.entities.modify(draftcraft_doc::Handle(0x9000), |e| {
        e.common.anno_scales = scales.clone();
        e.common.anno_authored = Some(50.0);
    });
    let in_block = |d: &Drawing| {
        let e = d.block("TAG").unwrap().entities.iter().next().unwrap().clone();
        (e.common.anno_scales.iter().map(|s| s.name.clone()).collect::<Vec<_>>(), e.common.anno_authored)
    };
    let want = (vec!["1:50".to_string()], Some(50.0));
    let back = read_dxf(write_dxf(&d).as_bytes()).unwrap();
    assert_eq!(in_block(&back), want, "DXF");
    let dwg = draftcraft_io::write(&back, "x.dwg").unwrap();
    assert_eq!(in_block(&draftcraft_io::read(&dwg, "x.dwg").unwrap()), want, "DWG");
}

/// An object's annotative flag in AutoCAD's own form (`AcadAnnotative` extended data) is read
/// from DWG like the rest of its annotation, so the reader does not report it as left out: 71 of
/// the corpus's DWG files were said to lose it.
#[test]
fn autocad_annotative_data_is_not_reported_as_left_out_of_a_dwg() {
    let mut d = Drawing::new_metric();
    let tag = |code: i32, value: &str| draftcraft_doc::RawTag { code, value: value.into() };
    let xdata = vec![tag(1001, "AcadAnnotative"), tag(1000, "AnnotativeData"), tag(1002, "{"), tag(1070, "1"), tag(1070, "1"), tag(1002, "}")];
    d.add(&Space::Model, Common { xdata, ..Default::default() }, text("ROOM")).unwrap();
    let dwg = draftcraft_io::write(&d, "x.dwg").unwrap();
    let back = draftcraft_io::read(&dwg, "x.dwg").unwrap();
    assert!(back.read_notes.is_empty(), "{:?}", back.read_notes);
}

/// Lines of a DXF file as (code, value) pairs.
fn pairs(text: &str) -> Vec<(String, String)> {
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    lines.chunks(2).filter_map(|c| Some((c.first()?.to_string(), c.get(1)?.to_string()))).collect()
}

/// The record (from its `5` group to the next `0`) with handle `h`, and its type.
fn record_of(p: &[(String, String)], h: &str) -> Option<(String, Vec<(String, String)>)> {
    let i = p.iter().position(|(c, v)| c == "5" && v == h)?;
    let end = p.get(i..)?.iter().position(|(c, _)| c == "0").map_or(p.len(), |e| i + e);
    Some((p.get(i - 1)?.1.clone(), p.get(i..end)?.to_vec()))
}

/// The name of the SCALE the XRECORD under the named object dictionary's `ACME_SCALE` names.
fn named_scale(text: &str) -> Option<String> {
    let p = pairs(text);
    let at = p.iter().position(|(c, v)| c == "3" && v == "ACME_SCALE")?;
    let (_, x) = record_of(&p, &p.get(at + 1)?.1)?;
    let target = x.iter().find(|(c, _)| c == "340")?.1.clone();
    let (kind, s) = record_of(&p, &target)?;
    (kind == "SCALE").then(|| s.iter().find(|(c, _)| c == "300").map(|r| r.1.clone()))?
}

/// Kept data that names an annotation scale (here an XRECORD; in AutoCAD's files the scale lists
/// of annotative objects) still names it after saving: AutoCAD keys the scale list `A0`, `A1`…,
/// DraftCraft writes it under keys of its own, and the reference used to become null (272 files
/// of the corpus, 1,500 records).
#[test]
fn a_reference_to_an_annotation_scale_survives_dxf_and_dwg() {
    let text = String::from_utf8(draftcraft_io::write(&Drawing::new_imperial(), "x.dxf").unwrap()).unwrap();
    let mut p = pairs(&text);
    // AutoCAD's keys for the scale list, and the second scale's handle and name.
    let list = p.iter().position(|(c, v)| c == "3" && v == "ACAD_SCALELIST").unwrap();
    let list = p[list + 1].1.clone();
    let start = p.iter().position(|(c, v)| c == "5" && *v == list).unwrap();
    let mut n = 0;
    for (c, v) in p[start..].iter_mut().take_while(|(c, _)| c != "0") {
        if c == "3" {
            *v = format!("A{n}");
            n += 1;
        }
    }
    assert!(n >= 2, "the new drawing's scale list");
    let entry = p[start..].iter().position(|(c, v)| c == "3" && v == "A1").unwrap() + start;
    let scale = p[entry + 1].1.clone();
    let name = record_of(&p, &scale).unwrap().1.iter().find(|(c, _)| c == "300").unwrap().1.clone();
    // An entry of the named object dictionary, an XRECORD naming that scale.
    let nod = p.iter().position(|(c, v)| c == "0" && v == "DICTIONARY").unwrap();
    let root = p[nod + 1].1.clone();
    let end = p[nod + 1..].iter().position(|(c, _)| c == "0").unwrap() + nod + 1;
    p.splice(end..end, [("3", "ACME_SCALE"), ("350", "2001")].map(|(c, v)| (c.to_string(), v.to_string())));
    let mut src: String = p.iter().map(|(c, v)| format!("{c}\n{v}\n")).collect();
    let objects = src.rfind("0\nENDSEC").unwrap();
    src.insert_str(objects, &format!("0\nXRECORD\n5\n2001\n330\n{root}\n100\nAcDbXrecord\n280\n1\n340\n{scale}\n"));
    assert_eq!(named_scale(&src).as_deref(), Some(name.as_str()), "the fixture");

    let d = draftcraft_io::read(src.as_bytes(), "x.dxf").unwrap();
    let dxf = |d: &Drawing| String::from_utf8(draftcraft_io::write(d, "x.dxf").unwrap()).unwrap();
    assert_eq!(named_scale(&dxf(&d)).as_deref(), Some(name.as_str()), "DXF");
    let dwg = draftcraft_io::read(&draftcraft_io::write(&d, "x.dwg").unwrap(), "x.dwg").unwrap();
    assert_eq!(named_scale(&dxf(&dwg)).as_deref(), Some(name.as_str()), "DWG");
}
