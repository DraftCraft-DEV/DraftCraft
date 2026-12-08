//! A DWG's draw order (DRAWORDER, kept in a SORTENTSTABLE) is the order its space draws in, as it
//! is when the same drawing is read from DXF: an entity sent to the back comes first.
//!
//! The DWG is written here from DXF records with a SORTENTSTABLE that reverses model space.
#![cfg(not(target_arch = "wasm32"))]

use draftcraft_doc::{Common, Drawing, EntityKind, Line, Space};
use draftcraft_dxf::{Tag, Version};
use draftcraft_geom::Vec3;
use draftcraft_io::dwg::write::{FileInfo, version_of, write};

/// The handle of the first record of type `kind` whose name (group 2) is `name`, or of any name.
fn handle_of(tags: &[Tag], kind: &str, name: Option<&str>) -> Vec<String> {
    let mut found = Vec::new();
    let starts: Vec<usize> = tags.iter().enumerate().filter(|(_, t)| t.code == 0 && t.str() == kind).map(|(i, _)| i).collect();
    for s in starts {
        let end = tags.iter().skip(s + 1).position(|t| t.code == 0).map_or(tags.len(), |n| s + 1 + n);
        let rec = &tags[s..end];
        if name.is_some_and(|n| !rec.iter().any(|t| t.code == 2 && t.str() == n)) {
            continue;
        }
        found.extend(rec.iter().find(|t| t.code == 5).map(|t| t.str().to_string()));
    }
    found
}

/// Three lines in model space, written to DWG with a draw-order table that draws them last to
/// first. The handles of the lines, in the order they were drawn.
fn dwg_with_reversed_draw_order(version: Version) -> (Vec<u8>, Vec<u64>) {
    let mut d = Drawing::new_metric();
    for i in 0..3 {
        let y = f64::from(i);
        d.add(&Space::Model, Common::default(), EntityKind::Line(Line { a: Vec3::new(0.0, y, 0.0), b: Vec3::new(10.0, y, 0.0) })).unwrap();
    }
    let opts = draftcraft_io::SaveOptions { version: Some(Version::R2018), binary: false };
    let dxf = draftcraft_io::write_with(&d, "x.dxf", &opts).unwrap();
    let mut tags = draftcraft_dxf::parse(&dxf).unwrap();
    let lines = handle_of(&tags, "LINE", None);
    assert_eq!(lines.len(), 3);
    let model = handle_of(&tags, "BLOCK_RECORD", Some("*Model_Space")).into_iter().next().unwrap();
    // The table's sort handles draw the first line last.
    let mut table = vec![Tag::s(0, "SORTENTSTABLE"), Tag::s(5, "7FFF0"), Tag::s(100, "AcDbSortentsTable"), Tag::s(330, &model)];
    for (line, sort) in lines.iter().zip(["7FFE3", "7FFE2", "7FFE1"]) {
        table.push(Tag::s(331, line));
        table.push(Tag::s(5, sort));
    }
    let objects = tags.iter().position(|t| t.code == 2 && t.str() == "OBJECTS").unwrap();
    let end = tags.iter().skip(objects).position(|t| t.code == 0 && t.str() == "ENDSEC").unwrap() + objects;
    tags.splice(end..end, table);
    let seed = tags.iter().position(|t| t.code == 9 && t.str() == "$HANDSEED").unwrap();
    tags[seed + 1] = Tag::s(5, "7FFF1");
    let info = FileInfo { app_name: "test", app_version: "0", preview_png: None, preview_bmp: None };
    let dwg = write(&tags, version_of(version.code()).unwrap(), &info).unwrap().0;
    let file = draftcraft_dwg::read_bytes(&dwg).unwrap();
    let written = file.objects.get(&draftcraft_dwg::records::model::Handle(0x7FFF0));
    assert!(written.is_some_and(|o| o.type_name == "SORTENTSTABLE"), "the table is in the file");
    let lines = lines.iter().map(|h| u64::from_str_radix(h, 16).unwrap()).collect();
    (dwg, lines)
}

#[test]
fn dwg_read_applies_the_draw_order_table() {
    for version in [Version::R2004, Version::R2018] {
        let (dwg, lines) = dwg_with_reversed_draw_order(version);
        let (drawing, unread) = draftcraft_io::dwg::read(&dwg).unwrap();
        let order: Vec<u64> = drawing.model.iter().map(|e| e.handle.0).collect();
        let reversed: Vec<u64> = lines.iter().rev().copied().collect();
        assert_eq!(order, reversed, "{version:?}: the last line drawn comes first");
        assert!(!unread.by_type.keys().any(|k| k.contains("SORTENTS")), "{version:?}: the table is read: {:?}", unread.by_type);
    }
}

/// An entity whose owner the file does not have (what a deleted block leaves behind; AutoCAD
/// shows it nowhere) is not read, and is not reported as left out of the drawing.
#[test]
fn dwg_entity_of_a_deleted_owner_is_not_reported_as_left_out() {
    let mut d = Drawing::new_metric();
    d.add(&Space::Model, Common::default(), EntityKind::Line(Line { a: Vec3::new(0.0, 0.0, 0.0), b: Vec3::new(10.0, 0.0, 0.0) })).unwrap();
    let opts = draftcraft_io::SaveOptions { version: Some(Version::R2018), binary: false };
    let dxf = draftcraft_io::write_with(&d, "x.dxf", &opts).unwrap();
    let mut tags = draftcraft_dxf::parse(&dxf).unwrap();
    let start = tags.iter().position(|t| t.code == 0 && t.str() == "LINE").unwrap();
    let end = tags.iter().skip(start + 1).position(|t| t.code == 0).unwrap() + start + 1;
    let mut orphan: Vec<Tag> = tags[start..end].to_vec();
    for t in &mut orphan {
        match t.code {
            5 => *t = Tag::s(5, "7FFF0"),
            330 => *t = Tag::s(330, "7FFE0"),
            _ => {}
        }
    }
    tags.splice(end..end, orphan);
    let seed = tags.iter().position(|t| t.code == 9 && t.str() == "$HANDSEED").unwrap();
    tags[seed + 1] = Tag::s(5, "7FFF1");
    let info = FileInfo { app_name: "test", app_version: "0", preview_png: None, preview_bmp: None };
    for version in [Version::R2004, Version::R2018] {
        let dwg = write(&tags, version_of(version.code()).unwrap(), &info).unwrap().0;
        let file = draftcraft_dwg::read_bytes(&dwg).unwrap();
        assert!(file.objects.get(&draftcraft_dwg::records::model::Handle(0x7FFF0)).is_some(), "{version:?}: the orphan is in the file");
        let (drawing, unread) = draftcraft_io::dwg::read(&dwg).unwrap();
        assert_eq!(drawing.model.len(), 1, "{version:?}");
        assert_eq!(unread.orphans, 1, "{version:?}");
        assert!(unread.note().is_none(), "{version:?}: {:?}", unread.note());
    }
}
