//! A drawing read from a file and saved again, as DWG or DXF, reads back as it was read: what a
//! test of real customer drawings found changing (each case here is a small drawing made in the
//! test, never a customer's file):
//!
//! - the spelling of built-in names (`CONTINUOUS`, `BYBLOCK`, `STANDARD`) on the references a
//!   DWG makes by handle;
//! - a viewport copied into a block keeps the entity that clips it;
//! - an attribute set ByLayer keeps ByLayer under a definition of another colour, and stays on
//!   its block reference's layer when the definition is on another;
//! - an older file's dimension keeps the block it was drawn with, and its measurement;
//! - an entity whose normal points down (ELLIPSE, LEADER, MTEXT) keeps it.

use std::sync::Arc;

use draftcraft_color::Color;
use draftcraft_doc::{Block, Common, Drawing, Entity, EntityKind, LwPolyline, Space, Viewport};
use draftcraft_geom::{PolyVertex, Vec2, Vec3};
use draftcraft_io::{read, read_dxf, write, write_dxf};

/// The drawing saved as DXF and as DWG, each read back.
fn both(d: &Drawing) -> [(&'static str, Drawing); 2] {
    let dxf = read_dxf(write_dxf(d).as_bytes()).unwrap();
    let dwg = read(&write(d, "x.dwg").unwrap(), "x.dwg").unwrap();
    [("DXF", dxf), ("DWG", dwg)]
}

/// DXF text of the groups `g` (code, value), one per line.
fn dxf(g: &[(i32, &str)]) -> String {
    g.iter().map(|(c, v)| format!("{c}\n{v}\n")).collect()
}

fn model(d: &Drawing) -> Vec<Arc<Entity>> {
    d.model.iter().cloned().collect()
}

/// An older file's spelling of built-in names: its LTYPE record `CONTINUOUS`, its text style
/// `STANDARD`, a layer and an entity naming `CONTINUOUS`, an entity naming `BYBLOCK`, an entity
/// on a layer the file doesn't define, and a TEXT naming no style.
fn spelled_file(with_ltype: bool) -> String {
    let mut g: Vec<(i32, &str)> = vec![(0, "SECTION"), (2, "HEADER"), (9, "$ACADVER"), (1, "AC1009"), (0, "ENDSEC"), (0, "SECTION"), (2, "TABLES")];
    if with_ltype {
        g.extend([
            (0, "TABLE"),
            (2, "LTYPE"),
            (70, "1"),
            (0, "LTYPE"),
            (2, "CONTINUOUS"),
            (70, "0"),
            (3, "Solid line"),
            (72, "65"),
            (73, "0"),
            (40, "0"),
            (0, "ENDTAB"),
        ]);
    }
    g.extend([
        (0, "TABLE"),
        (2, "LAYER"),
        (70, "1"),
        (0, "LAYER"),
        (2, "CUT"),
        (70, "0"),
        (62, "1"),
        (6, "CONTINUOUS"),
        (0, "ENDTAB"),
        (0, "TABLE"),
        (2, "STYLE"),
        (70, "1"),
        (0, "STYLE"),
        (2, "STANDARD"),
        (70, "0"),
        (40, "0"),
        (41, "1"),
        (50, "0"),
        (71, "0"),
        (42, "0.2"),
        (3, "txt"),
        (4, ""),
        (0, "ENDTAB"),
        (0, "ENDSEC"),
        (0, "SECTION"),
        (2, "ENTITIES"),
        (0, "LINE"),
        (8, "CUT"),
        (6, "CONTINUOUS"),
        (10, "0"),
        (20, "0"),
        (11, "10"),
        (21, "0"),
        (0, "LINE"),
        (8, "UNDEFINED"),
        (10, "0"),
        (20, "1"),
        (11, "10"),
        (21, "1"),
        (0, "LINE"),
        (8, "0"),
        (6, "BYBLOCK"),
        (10, "0"),
        (20, "2"),
        (11, "10"),
        (21, "2"),
        (0, "TEXT"),
        (8, "0"),
        (10, "0"),
        (20, "3"),
        (40, "0.2"),
        (1, "note"),
        (0, "ENDSEC"),
        (0, "EOF"),
    ]);
    dxf(&g)
}

/// The names the case is about, in a drawing: the Continuous record, the layers' linetypes,
/// the entities' linetypes and text styles, and the default styles' text style.
fn spellings(d: &Drawing) -> Vec<String> {
    let mut out: Vec<String> =
        d.linetypes.iter().filter(|l| l.name.eq_ignore_ascii_case("Continuous")).map(|l| format!("ltype {}", l.name)).collect();
    for name in ["0", "CUT", "UNDEFINED"] {
        out.push(format!("layer {name} {}", d.layer(name).map(|l| l.linetype.clone()).unwrap_or_default()));
    }
    for e in model(d) {
        out.push(format!("{} {}", e.kind.type_name(), e.common.linetype));
        if let EntityKind::Text(t) = &e.kind {
            out.push(format!("text style {}", t.style));
        }
    }
    out.extend(d.dim_styles.iter().map(|s| format!("dimstyle {} {}", s.name, s.text_style)));
    out.extend(d.mleader_styles.iter().map(|s| format!("mleaderstyle {} {}", s.name, s.text_style)));
    out
}

#[test]
fn built_in_names_keep_the_files_spelling() {
    for with_ltype in [true, false] {
        let d = read_dxf(spelled_file(with_ltype).as_bytes()).unwrap();
        let read = spellings(&d);
        // The file's spelling throughout: the layer it doesn't define and the defaults that
        // name no style included, ByBlock as the drawing spells it.
        for want in ["ltype CONTINUOUS", "layer 0 CONTINUOUS", "layer CUT CONTINUOUS", "layer UNDEFINED CONTINUOUS", "text style STANDARD"] {
            assert!(read.iter().any(|s| s == want), "ltype table {with_ltype}: {want} in {read:?}");
        }
        assert!(read.iter().any(|s| s == "Line ByBlock"), "{read:?}");
        assert!(read.iter().filter(|s| s.starts_with("dimstyle") || s.starts_with("mleaderstyle")).all(|s| s.ends_with(" STANDARD")), "{read:?}");
        for (how, back) in both(&d) {
            assert_eq!(spellings(&back), read, "ltype table {with_ltype}, {how}");
        }
    }
}

#[test]
fn a_viewport_in_a_block_keeps_its_clip() {
    let mut d = Drawing::new_metric();
    let outline = LwPolyline {
        vertices: [[0.0, 0.0], [40.0, 0.0], [40.0, 20.0], [20.0, 30.0], [0.0, 20.0]].iter().map(|p| PolyVertex::new(Vec2::new(p[0], p[1]))).collect(),
        closed: true,
        const_width: 0.0,
        elevation: 0.0,
        plinegen: false,
    };
    let clip = d.new_handle();
    let vp = d.new_handle();
    let mut b = Block::new("SHEET_COPY");
    b.entities.push(Entity::new(clip, EntityKind::LwPolyline(outline)));
    let view =
        Viewport { center: Vec3::new(20.0, 15.0, 0.0), width: 40.0, height: 30.0, view_height: 30.0, id: 2, clip: Some(clip), ..Viewport::default() };
    b.entities.push(Entity::new(vp, EntityKind::Viewport(view)));
    d.blocks.insert("SHEET_COPY".into(), Arc::new(b));
    for (how, back) in both(&d) {
        let b = back.block("SHEET_COPY").unwrap_or_else(|| panic!("{how}: the block"));
        let got = b.entities.iter().find_map(|e| if let EntityKind::Viewport(v) = &e.kind { Some(v.clip) } else { None });
        assert_eq!(got, Some(Some(clip)), "{how}");
        assert!(b.entities.contains(clip), "{how}: the clip entity");
    }
}

/// A block with an attribute definition in red on layer `def_layer`, referenced on layer PARTS
/// with the attribute ByLayer on PARTS (no colour of its own: as AutoCAD writes it).
fn attribute_file(def_layer: &str) -> String {
    dxf(&[
        (0, "SECTION"),
        (2, "BLOCKS"),
        (0, "BLOCK"),
        (8, "0"),
        (2, "TAG"),
        (70, "2"),
        (10, "0"),
        (20, "0"),
        (30, "0"),
        (3, "TAG"),
        (0, "ATTDEF"),
        (8, def_layer),
        (62, "1"),
        (10, "0"),
        (20, "0"),
        (30, "0"),
        (40, "1"),
        (1, ""),
        (3, "Number"),
        (2, "NUM"),
        (70, "0"),
        (0, "ENDBLK"),
        (8, "0"),
        (0, "ENDSEC"),
        (0, "SECTION"),
        (2, "ENTITIES"),
        (0, "INSERT"),
        (8, "PARTS"),
        (66, "1"),
        (2, "TAG"),
        (10, "5"),
        (20, "5"),
        (30, "0"),
        (0, "ATTRIB"),
        (8, "PARTS"),
        (10, "5"),
        (20, "5"),
        (30, "0"),
        (40, "1"),
        (1, "A1"),
        (2, "NUM"),
        (70, "0"),
        (0, "SEQEND"),
        (8, "0"),
        (0, "ENDSEC"),
        (0, "EOF"),
    ])
}

/// Each attribute's own colour, and the layer it is on.
fn attributes(d: &Drawing) -> Vec<(Option<Color>, String)> {
    let mut out = Vec::new();
    for e in model(d) {
        if let EntityKind::Insert(i) = &e.kind {
            out.extend(i.attribs.iter().map(|a| (a.props.color, a.props.layer.clone().unwrap_or_else(|| e.common.layer.clone()))));
        }
    }
    out
}

#[test]
fn an_attribute_set_bylayer_stays_bylayer() {
    for def_layer in ["0", "NOTES"] {
        let d = read_dxf(attribute_file(def_layer).as_bytes()).unwrap();
        // ByLayer, not the definition's red, and on the reference's layer, not the definition's.
        let want = vec![(Some(Color::ByLayer), "PARTS".to_string())];
        assert_eq!(attributes(&d), want, "{def_layer}");
        for (how, back) in both(&d) {
            assert_eq!(attributes(&back), want, "{def_layer}: {how}");
            // Saved again, it stays as it is.
            for (again, b2) in both(&back) {
                assert_eq!(attributes(&b2), want, "{def_layer}: {how} then {again}");
            }
        }
    }
}

/// An R12 file's linear dimension, its geometry in a block of its own name (`_D`), with no
/// measurement stored (R12 has none).
fn old_dimension_file() -> String {
    dxf(&[
        (0, "SECTION"),
        (2, "HEADER"),
        (9, "$ACADVER"),
        (1, "AC1009"),
        (0, "ENDSEC"),
        (0, "SECTION"),
        (2, "BLOCKS"),
        (0, "BLOCK"),
        (8, "0"),
        (2, "_D"),
        (70, "0"),
        (10, "0"),
        (20, "0"),
        (30, "0"),
        (3, "_D"),
        (0, "LINE"),
        (8, "0"),
        (10, "0"),
        (20, "5"),
        (11, "10"),
        (21, "5"),
        (0, "LINE"),
        (8, "0"),
        (10, "0"),
        (20, "0.5"),
        (11, "0"),
        (21, "5.5"),
        (0, "LINE"),
        (8, "0"),
        (10, "10"),
        (20, "0.5"),
        (11, "10"),
        (21, "5.5"),
        (0, "ENDBLK"),
        (8, "0"),
        (0, "ENDSEC"),
        (0, "SECTION"),
        (2, "ENTITIES"),
        (0, "DIMENSION"),
        (8, "0"),
        (2, "_D"),
        (10, "10"),
        (20, "5"),
        (30, "0"),
        (11, "5"),
        (21, "5.5"),
        (31, "0"),
        (70, "0"),
        (13, "0"),
        (23, "0"),
        (33, "0"),
        (14, "10"),
        (24, "0"),
        (34, "0"),
        (50, "0"),
        (0, "ENDSEC"),
        (0, "EOF"),
    ])
}

fn dimension(d: &Drawing) -> draftcraft_doc::Dimension {
    model(d).iter().find_map(|e| if let EntityKind::Dimension(dm) = &e.kind { Some(dm.clone()) } else { None }).unwrap()
}

#[test]
fn an_older_files_dimension_keeps_its_block() {
    let d = read_dxf(old_dimension_file().as_bytes()).unwrap();
    let dm = dimension(&d);
    assert_eq!(dm.block.as_deref(), Some("_D"));
    // The measurement AutoCAD computes on opening it.
    assert!((dm.measurement - 10.0).abs() < 1e-9, "{}", dm.measurement);
    let extents = d.extents(&Space::Model);
    for (how, back) in both(&d) {
        let got = dimension(&back);
        assert_eq!(got.block.as_deref(), Some("_D"), "{how}");
        assert!((got.measurement - dm.measurement).abs() < 1e-9, "{how}: {}", got.measurement);
        // No block generated in its place: the drawing is as it was, extents and all.
        assert!(back.blocks.keys().all(|k| !k.starts_with("*D")), "{how}: {:?}", back.blocks.keys().collect::<Vec<_>>());
        assert_eq!(back.block("_D").map(|b| b.entities.len()), Some(3), "{how}");
        assert_eq!(back.extents(&Space::Model), extents, "{how}");
    }
}

/// An ELLIPSE arc, a LEADER and an MTEXT whose normal points down (0, 0, -1).
fn downward_file() -> String {
    dxf(&[
        (0, "SECTION"),
        (2, "ENTITIES"),
        (0, "ELLIPSE"),
        (8, "0"),
        (10, "1"),
        (20, "2"),
        (30, "0"),
        (11, "4"),
        (21, "0"),
        (31, "0"),
        (210, "0"),
        (220, "0"),
        (230, "-1"),
        (40, "0.5"),
        (41, "0.3"),
        (42, "2"),
        (0, "LEADER"),
        (8, "0"),
        (3, "Standard"),
        (71, "1"),
        (72, "0"),
        (73, "3"),
        (76, "2"),
        (10, "0"),
        (20, "0"),
        (30, "0"),
        (10, "5"),
        (20, "5"),
        (30, "0"),
        (210, "0"),
        (220, "0"),
        (230, "-1"),
        (0, "MTEXT"),
        (8, "0"),
        (10, "1"),
        (20, "1"),
        (30, "0"),
        (40, "1"),
        (41, "10"),
        (71, "1"),
        (72, "5"),
        (1, "Down"),
        (7, "Standard"),
        (210, "0"),
        (220, "0"),
        (230, "-1"),
        (50, "30"),
        (0, "ENDSEC"),
        (0, "EOF"),
    ])
}

/// Each entity's type, normal and what the normal turns: an ellipse's parameters, a text's
/// rotation and attachment.
fn downward(d: &Drawing) -> Vec<(String, f64, Vec<f64>)> {
    let round = |x: f64| (x * 1e9).round() / 1e9;
    model(d)
        .iter()
        .map(|e| {
            let what = match &e.kind {
                EntityKind::Ellipse(el) => vec![el.start, el.end],
                EntityKind::MText(t) => vec![t.rotation, f64::from(t.attach)],
                _ => Vec::new(),
            };
            (e.kind.type_name().to_string(), e.common.extrusion.z, what.into_iter().map(round).collect())
        })
        .collect()
}

#[test]
fn a_normal_pointing_down_is_kept() {
    let d = read_dxf(downward_file().as_bytes()).unwrap();
    let read = downward(&d);
    assert_eq!(read.len(), 3);
    assert!(read.iter().all(|(_, z, _)| *z == -1.0), "{read:?}");
    for (how, back) in both(&d) {
        assert_eq!(downward(&back), read, "{how}");
        // And the ellipse is the same curve: its points where they were.
        let at = |d: &Drawing, t: f64| {
            model(d)
                .iter()
                .find_map(|e| {
                    if let EntityKind::Ellipse(el) = &e.kind {
                        Some(el.center + el.major * t.cos() + Vec3::Z.cross(el.major) * el.ratio * t.sin())
                    } else {
                        None
                    }
                })
                .unwrap()
        };
        for t in [0.3, 1.0, 2.0] {
            assert!((at(&back, t) - at(&d, t)).len() < 1e-9, "{how}");
        }
    }
}

/// The entity kinds are compared by what each holds, so a drawing made in code doesn't change
/// either: an ellipse with the plain normal is written without one.
#[test]
fn a_normal_pointing_up_is_left_out() {
    let mut d = Drawing::new_metric();
    let el = draftcraft_doc::Ellipse { center: Vec3::ZERO, major: Vec3::new(3.0, 0.0, 0.0), ratio: 0.5, start: 0.2, end: 1.5 };
    d.add(&Space::Model, Common::default(), EntityKind::Ellipse(el.clone())).unwrap();
    let text = write_dxf(&d);
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let pairs: Vec<(&str, &str)> = lines.chunks(2).filter_map(|c| Some((*c.first()?, *c.get(1)?))).collect();
    let at = pairs.iter().position(|p| *p == ("0", "ELLIPSE")).unwrap();
    let record: Vec<&(&str, &str)> = pairs.iter().skip(at + 1).take_while(|p| p.0 != "0").collect();
    assert!(!record.iter().any(|p| p.0 == "210"), "no normal written: {record:?}");
    for (how, back) in both(&d) {
        let got = model(&back).iter().find_map(|e| if let EntityKind::Ellipse(x) = &e.kind { Some((x.clone(), e.common.extrusion)) } else { None });
        assert_eq!(got, Some((el.clone(), Vec3::Z)), "{how}");
    }
}
