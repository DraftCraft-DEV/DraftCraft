//! Objects of other applications (ACAD_PROXY_ENTITY): drawn from their proxy graphics when a
//! DXF or DWG file is read, and written back unchanged. The graphics and the class's fields are
//! built here, small and synthetic.

use draftcraft_doc::{Drawing, EntityKind, Unknown};
use draftcraft_io::{Version, read, write, write_dwg_own};

/// A chunk of proxy graphics of type `kind`, its data padded to four bytes.
fn chunk(kind: u32, data: &[u8]) -> Vec<u8> {
    let mut d = data.to_vec();
    d.resize(d.len().div_ceil(4) * 4, 0);
    let mut out = ((8 + d.len()) as u32).to_le_bytes().to_vec();
    out.extend(kind.to_le_bytes());
    out.extend(d);
    out
}

fn doubles(v: &[f64]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}

/// A circle of radius 5 at (100, 50) on layer index 1, then a line from it, in red.
fn graphics() -> Vec<u8> {
    let circle = [doubles(&[100.0, 50.0, 0.0, 5.0, 0.0, 0.0, 1.0])].concat();
    let mut line = 2u32.to_le_bytes().to_vec();
    line.extend(doubles(&[105.0, 50.0, 0.0, 140.0, 50.0, 0.0]));
    let chunks = [chunk(16, &1u32.to_le_bytes()), chunk(14, &1u32.to_le_bytes()), chunk(2, &circle), chunk(6, &line)];
    let body: Vec<u8> = chunks.concat();
    let mut out = ((8 + body.len()) as u32).to_le_bytes().to_vec();
    out.extend((chunks.len() as u32).to_le_bytes());
    out.extend(body);
    out
}

/// A new drawing's DXF with a layer PIPES, an entity class of another application and one proxy
/// of it whose fields are in AutoCAD 2018's format (group 95): `fields`, 20 bits of them.
fn file_with(fields: &str) -> Vec<u8> {
    let mut d = Drawing::new_metric();
    d.layers.push(draftcraft_doc::Layer { name: "PIPES".into(), ..Default::default() });
    let text = String::from_utf8(write(&d, "p.dxf").unwrap()).unwrap();
    let mut lines: Vec<String> = text.lines().map(|l| l.trim().to_string()).collect();
    let at = |lines: &[String], value: &str| lines.iter().position(|l| l == value).unwrap();
    let classes = at(&lines, "CLASSES") + 1;
    let class = ["0", "CLASS", "1", "PIPEPART", "2", "AcSynthPipePart", "3", "SynthPlant", "90", "0", "91", "1", "280", "0", "281", "1"];
    lines.splice(classes..classes, class.iter().map(|s| s.to_string()));
    let model = {
        let recs = &lines;
        let i = recs.iter().position(|l| l == "*Model_Space").unwrap();
        // The block record's handle is its group 5, before the name.
        let five = (0..i).rev().find(|&j| recs[j] == "5" && j % 2 == 0).unwrap();
        recs[five + 1].clone()
    };
    let g = graphics();
    let mut proxy: Vec<String> =
        ["0", "ACAD_PROXY_ENTITY", "5", "AB01", "330", &model, "100", "AcDbEntity", "8", "0", "100", "AcDbProxyEntity", "90", "498"]
            .iter()
            .map(|s| s.to_string())
            .collect();
    // The class is the file's first, so its number is 500.
    let number = 500;
    // The graphics in 310 groups of up to 127 bytes, as AutoCAD writes them.
    proxy.extend(["91".into(), number.to_string()]);
    proxy.extend(draftcraft_doc::proxy_graphics_tags(&g).into_iter().flat_map(|t| [t.code.to_string(), t.value]));
    proxy.extend(["93", "20", "310", fields, "94", "0", "95", "33", "70", "0"].iter().map(|s| s.to_string()));
    let entities = at(&lines, "ENTITIES") + 1;
    lines.splice(entities..entities, proxy);
    let mut out = lines.join("\n");
    out.push('\n');
    out.into_bytes()
}

/// The proxy's fields end, as AutoCAD 2007 and later files end an object's fields, with the flag
/// of its text: its 20th bit, 0 (none).
fn file() -> Vec<u8> {
    file_with("A5C3E0")
}

fn proxy(d: &Drawing) -> Unknown {
    let found: Vec<Unknown> = d
        .model
        .iter()
        .filter_map(|e| match &e.kind {
            EntityKind::Unknown(u) if u.dxf_type == "ACAD_PROXY_ENTITY" => Some(u.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(found.len(), 1, "one proxy");
    found.into_iter().next().unwrap()
}

/// The proxy's own groups from its subclass marker on, without the class number (renumbered
/// with the classes on save).
fn own(u: &Unknown) -> Vec<(i32, String)> {
    let from = u.tags.iter().position(|t| t.code == 100 && t.value == "AcDbProxyEntity").unwrap();
    u.tags[from..].iter().filter(|t| t.code != 91).map(|t| (t.code, t.value.clone())).collect()
}

fn class_name(d: &Drawing, u: &Unknown) -> String {
    let n: usize = u.tags.iter().find(|t| t.code == 91).unwrap().value.parse().unwrap();
    d.foreign.class_order.get(n - 500).cloned().unwrap_or_default()
}

fn check_drawn(d: &Drawing, u: &Unknown) {
    assert_eq!(u.graphics.len(), 2, "{:?}", u.graphics);
    assert!(u.graphics.iter().all(|g| g.common.layer == d.layers[1].name && g.common.color == draftcraft_doc::color::Color::Index(1)));
    assert!(matches!(&u.graphics[0].kind, EntityKind::Circle(c) if c.radius == 5.0));
    let e = d.model.iter().find(|e| matches!(e.kind, EntityKind::Unknown(_))).unwrap();
    let b = draftcraft_doc::entity_bounds(d, e, 0);
    assert!((b.min.x - 95.0).abs() < 1e-9 && (b.max.x - 140.0).abs() < 1e-9, "{b:?}");
}

#[test]
fn a_dxf_proxy_draws_and_saves_unchanged() {
    let d = read(&file(), "p.dxf").unwrap();
    let u = proxy(&d);
    check_drawn(&d, &u);
    assert_eq!(class_name(&d, &u), "PIPEPART");
    let back = read(&write(&d, "out.dxf").unwrap(), "out.dxf").unwrap();
    let v = proxy(&back);
    assert_eq!(own(&v), own(&u));
    assert_eq!(class_name(&back, &v), "PIPEPART");
    check_drawn(&back, &v);
}

#[test]
fn a_proxy_goes_through_dwg_unchanged() {
    let d = read(&file(), "p.dxf").unwrap();
    let u = proxy(&d);
    let (bytes, unwritten) = write_dwg_own(&d, Version::R2018).unwrap();
    assert!(!unwritten.contains_key("ACAD_PROXY_ENTITY"), "{unwritten:?}");
    let back = read(&bytes, "out.dwg").unwrap();
    assert!(!back.read_notes.iter().any(|n| n.contains("PIPEPART")), "{:?}", back.read_notes);
    let v = proxy(&back);
    check_drawn(&back, &v);
    assert_eq!(class_name(&back, &v), "PIPEPART");
    // The graphics and the fields as they were; the drawing format becomes the file's, with its
    // maintenance release.
    let same = |t: &[(i32, String)]| t.iter().filter(|(c, _)| *c != 95).cloned().collect::<Vec<_>>();
    assert_eq!(same(&own(&v)), same(&own(&u)));
    let format: u32 = v.tags.iter().find(|t| t.code == 95).unwrap().value.parse().unwrap();
    assert_eq!(format & 0xFFFF, 33);
    // And once more, from the DWG.
    let (again, _) = write_dwg_own(&back, Version::R2018).unwrap();
    let w = proxy(&read(&again, "again.dwg").unwrap());
    assert_eq!(own(&w), own(&v));
}

#[test]
fn a_proxy_of_another_format_is_left_out_of_a_dwg_and_counted() {
    let d = read(&file(), "p.dxf").unwrap();
    let u = proxy(&d);
    assert!(draftcraft_io::dwg::proxy::dwg_writes_proxy(&u, "AC1032"));
    assert!(!draftcraft_io::dwg::proxy::dwg_writes_proxy(&u, "AC1027"));
    let (_, unwritten) = write_dwg_own(&d, Version::R2013).unwrap();
    assert_eq!(unwritten.get("ACAD_PROXY_ENTITY"), Some(&1), "{unwritten:?}");
}

/// Fields whose last bit says text comes before it, with a size that doesn't fit in them, would
/// make the object unreadable in an AutoCAD 2007 or later file: the proxy is left out of such a
/// DWG and counted, and the rest of the drawing is saved.
#[test]
fn a_proxy_whose_fields_end_badly_is_left_out_of_a_dwg_and_counted() {
    let d = read(&file_with("A5C3F0"), "p.dxf").unwrap();
    let u = proxy(&d);
    assert!(!draftcraft_io::dwg::proxy::dwg_writes_proxy(&u, "AC1032"));
    let (bytes, unwritten) = write_dwg_own(&d, Version::R2018).unwrap();
    assert_eq!(unwritten.get("ACAD_PROXY_ENTITY"), Some(&1), "{unwritten:?}");
    assert!(read(&bytes, "out.dwg").is_ok());
}

/// A proxy in a group stays in it through a DXF and a DWG save: the writer places such entities
/// after the groups are written, and the group still lists it. A proxy left out of the file (its
/// fields don't fit the version) leaves the group instead of being named by it.
#[test]
fn a_proxy_stays_in_its_group() {
    let grouped = |fields: &str| {
        let mut d = read(&file_with(fields), "p.dxf").unwrap();
        let h = d.model.iter().find(|e| matches!(e.kind, EntityKind::Unknown(_))).unwrap().handle;
        let line = d.new_handle();
        d.model.push(draftcraft_doc::Entity::new(
            line,
            EntityKind::Line(draftcraft_doc::Line { a: draftcraft_doc::geom::Vec3::ZERO, b: draftcraft_doc::geom::Vec3::new(1.0, 0.0, 0.0) }),
        ));
        d.groups.push(draftcraft_doc::Group { name: "PIPES".into(), description: String::new(), selectable: true, members: vec![h, line] });
        (d, h, line)
    };
    let members = |d: &Drawing| d.groups.iter().find(|g| g.name == "PIPES").map(|g| g.members.clone()).unwrap_or_default();
    let (d, h, line) = grouped("A5C3E0");
    let dxf = read(&write(&d, "out.dxf").unwrap(), "out.dxf").unwrap();
    assert_eq!(members(&dxf), [h, line]);
    let (bytes, _) = write_dwg_own(&d, Version::R2018).unwrap();
    let dwg = read(&bytes, "out.dwg").unwrap();
    assert_eq!(members(&dwg).len(), 2, "{:?}", members(&dwg));
    assert!(members(&dwg).iter().all(|m| dwg.entity(*m).is_some()));
    // Left out of an AutoCAD 2018 DWG: the group keeps only the line.
    let (d, _, _) = grouped("A5C3F0");
    let (bytes, _) = write_dwg_own(&d, Version::R2018).unwrap();
    let dwg = read(&bytes, "out.dwg").unwrap();
    assert_eq!(members(&dwg).len(), 1, "{:?}", members(&dwg));
}
