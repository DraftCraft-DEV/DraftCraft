//! R12 DWG files built here, field by field as the format lays them out (see `dwg_r12`).

use draftcraft_doc::{EntityKind, HAlign};

/// One record with its CRC: the bytes given, then the CRC-16 of them.
fn sealed(mut rec: Vec<u8>) -> Vec<u8> {
    let crc = draftcraft_dwg::crc::crc16(0xC0C1, &rec);
    rec.extend(crc.to_le_bytes());
    rec
}

/// An entity record: type, flags, length, layer, optional-field word, fields, CRC.
fn ent(kind: u8, flags: u8, layer: u16, opts: u16, fields: &[u8]) -> Vec<u8> {
    let len = u16::try_from(8 + fields.len() + 2).unwrap();
    let mut r = vec![kind, flags];
    r.extend(len.to_le_bytes());
    r.extend(layer.to_le_bytes());
    r.extend(opts.to_le_bytes());
    r.extend(fields);
    sealed(r)
}

/// A table record of `size` bytes: flags, the name in 32 bytes, a word, the fields, CRC.
fn table_rec(size: usize, name: &str, fields: &[u8]) -> Vec<u8> {
    let mut r = vec![0u8];
    let mut n = name.as_bytes().to_vec();
    n.resize(32, 0);
    r.extend(n);
    r.extend([0xFF, 0xFF]);
    r.extend(fields);
    r.resize(size - 2, 0);
    sealed(r)
}

fn f(v: f64) -> [u8; 8] {
    v.to_le_bytes()
}

fn cat(parts: &[&[u8]]) -> Vec<u8> {
    parts.concat()
}

fn text(s: &[u8]) -> Vec<u8> {
    let mut v = u16::try_from(s.len()).unwrap().to_le_bytes().to_vec();
    v.extend(s);
    v
}

/// A drawing: two layers, a block BOLT (a circle in colour BYBLOCK, base 1,2) and, in model
/// space, a line with a handle, an arc, a text, an insert of BOLT turned 90°, a closed polyline
/// with a bulge, a 3DFACE (not read) and a record whose CRC is wrong.
fn drawing() -> Vec<u8> {
    // A linetype: the description in 48 bytes, the alignment 'A', the dash count, the pattern
    // length and the dashes.
    let ltype = table_rec(191, "CONTINUOUS", &cat(&[&[0u8; 48], &[b'A', 0], &f(0.0)]));
    let mut hidden_text = b"__ __ __".to_vec();
    hidden_text.resize(48, 0);
    let hidden = table_rec(191, "HIDDEN", &cat(&[&hidden_text, &[b'A', 2], &f(0.75), &f(0.5), &f(-0.25)]));
    let layer0 = table_rec(41, "0", &cat(&[&7i16.to_le_bytes(), &0i16.to_le_bytes()]));
    let parts = table_rec(41, "PARTS", &cat(&[&1i16.to_le_bytes(), &0i16.to_le_bytes()]));
    let style = table_rec(198, "STANDARD", &cat(&[&f(0.0), &f(1.0), &f(0.0), &[0], &f(0.2), b"txt"]));

    // The block section: BOLT.
    let blocks = cat(&[
        &ent(12, 0x20, 0, 0, &cat(&[&[1, 0x40], &f(1.0), &f(2.0)])),
        &ent(3, 0x01, 0, 0, &cat(&[&[0], &f(0.0), &f(0.0), &f(0.5)])),
        &ent(13, 0, 0, 0, &[]),
    ]);
    let block = table_rec(45, "BOLT", &0x4000_0000u32.to_le_bytes());

    let entities = cat(&[
        &ent(1, 0x24, 1, 0, &cat(&[&[1, 0x2A], &f(0.0), &f(0.0), &f(10.0), &f(0.0)])),
        &ent(8, 0, 0, 0, &cat(&[&f(5.0), &f(5.0), &f(2.0), &f(0.0), &f(std::f64::consts::FRAC_PI_2)])),
        // Width factor, centred on an alignment point.
        &ent(7, 0, 0, 0x62, &cat(&[&f(1.0), &f(1.0), &f(0.25), &text(b"\xD810"), &f(0.8), &[1], &f(3.0), &f(1.0)])),
        &ent(14, 0, 0, 0x04, &cat(&[&0u16.to_le_bytes(), &f(20.0), &f(0.0), &f(std::f64::consts::FRAC_PI_2)])),
        &ent(19, 0x80, 0, 0x01, &[1]),
        &ent(20, 0, 0, 0x04, &cat(&[&f(0.0), &f(0.0), &f(1.0)])),
        &ent(20, 0, 0, 0, &cat(&[&f(4.0), &f(0.0)])),
        &ent(20, 0, 0, 0, &cat(&[&f(4.0), &f(3.0)])),
        &ent(17, 0, 0, 0, &0u32.to_le_bytes()),
        &ent(22, 0, 0, 0, &[0; 64]),
        &{
            let mut bad = ent(1, 0x04, 0, 0, &cat(&[&f(0.0), &f(0.0), &f(1.0), &f(1.0)]));
            if let Some(b) = bad.last_mut() {
                *b ^= 0xFF;
            }
            bad
        },
    ]);

    let mut file = b"AC1009".to_vec();
    file.resize(0x600, 0);
    let at = |file: &Vec<u8>| u32::try_from(file.len()).unwrap();
    let put = |file: &mut Vec<u8>, off: usize, v: &[u8]| file[off..off + v.len()].copy_from_slice(v);
    let table = |file: &mut Vec<u8>, desc: usize, size: u16, recs: &[&Vec<u8>]| {
        let from = at(file);
        for r in recs {
            file.extend(r.iter());
        }
        let mut d = size.to_le_bytes().to_vec();
        d.extend(u16::try_from(recs.len()).unwrap().to_le_bytes());
        d.extend([0, 0]);
        d.extend(from.to_le_bytes());
        put(file, desc, &d);
    };
    table(&mut file, 0x4A, 191, &[&ltype, &hidden]);
    table(&mut file, 0x36, 41, &[&layer0, &parts]);
    table(&mut file, 0x40, 198, &[&style]);
    table(&mut file, 0x2C, 45, &[&block]);
    let start = at(&file);
    file.extend(&entities);
    let end = at(&file);
    let blocks_at = at(&file);
    file.extend(&blocks);
    let size = u32::try_from(blocks.len()).unwrap() | 0x4000_0000;
    let mut put = |off: usize, v: u32| file[off..off + 4].copy_from_slice(&v.to_le_bytes());
    put(0x14, start);
    put(0x18, end);
    put(0x1C, blocks_at);
    put(0x20, size);
    file
}

#[test]
fn an_r12_dwg_opens_with_its_entities_blocks_and_tables() {
    let d = crate::read(&drawing(), "r12.dwg").unwrap();
    let model: Vec<_> = d.model.iter().collect();
    assert_eq!(model.len(), 5);

    let EntityKind::Line(l) = &model[0].kind else { panic!("{:?}", model[0].kind) };
    assert_eq!((l.a.x, l.a.y, l.b.x, l.b.y), (0.0, 0.0, 10.0, 0.0));
    assert_eq!(model[0].common.layer, "PARTS");
    assert_eq!(model[0].handle.hex(), "2A");

    let EntityKind::Arc(a) = &model[1].kind else { panic!() };
    assert_eq!((a.center.x, a.center.y, a.radius), (5.0, 5.0, 2.0));
    assert!((a.end - std::f64::consts::FRAC_PI_2).abs() < 1e-9 || (a.end - 90.0).abs() < 1e-9, "{}", a.end);

    let EntityKind::Text(t) = &model[2].kind else { panic!() };
    assert_eq!(t.value, "Ø10");
    assert_eq!((t.height, t.width_factor, t.halign), (0.25, 0.8, HAlign::Center));
    assert_eq!(t.align_pt.map(|p| (p.x, p.y)), Some((3.0, 1.0)));

    let EntityKind::Insert(i) = &model[3].kind else { panic!() };
    assert_eq!(i.block, "BOLT");
    assert!((i.rotation - std::f64::consts::FRAC_PI_2).abs() < 1e-9 || (i.rotation - 90.0).abs() < 1e-9, "{}", i.rotation);
    let bolt = d.block("BOLT").unwrap();
    assert_eq!((bolt.base.x, bolt.base.y), (1.0, 2.0));
    let circles: Vec<_> = bolt.entities.iter().filter(|e| matches!(e.kind, EntityKind::Circle(_))).collect();
    assert_eq!(circles.len(), 1);
    assert_eq!(circles[0].common.color, draftcraft_color::Color::ByBlock);

    let EntityKind::LwPolyline(p) = &model[4].kind else { panic!("{:?}", model[4].kind) };
    assert!(p.closed);
    assert_eq!(p.vertices.len(), 3);
    assert_eq!(p.vertices[0].bulge, 1.0);

    assert!(d.layers.iter().any(|l| l.name == "PARTS"));
    assert_eq!(d.read_notes.len(), 1, "{:?}", d.read_notes);
    let note = &d.read_notes[0];
    assert!(note.contains("3DFACE × 1") && note.contains("damaged record × 1"), "{note}");

    // The linetypes keep their own dashes, and nothing more.
    assert!(d.linetype("CONTINUOUS").unwrap().pattern.is_empty());
    let hidden = d.linetype("HIDDEN").unwrap();
    assert_eq!(hidden.description, "__ __ __");
    assert_eq!(hidden.pattern.iter().map(|e| e.length).collect::<Vec<_>>(), [0.5, -0.25]);
}

/// The groups of the first table record named `name`, up to the next record.
fn record_tags<'a>(tags: &'a [draftcraft_dxf::Tag], name: &str) -> Vec<&'a draftcraft_dxf::Tag> {
    let at = tags.iter().position(|t| t.code == 2 && t.str() == name).unwrap();
    tags[at..].iter().take_while(|t| t.code != 0).collect()
}

#[test]
fn an_r12_linetype_reads_its_alignment_count_length_and_dashes() {
    let file = drawing();
    let mut r = super::Reader::new(&file, usize::MAX, super::MAX_RECORDS);
    let tags = r.tags().unwrap();
    let hidden = record_tags(&tags, "HIDDEN");
    let num = |code: i32| hidden.iter().filter(|t| t.code == code).map(|t| t.f64()).collect::<Vec<_>>();
    assert_eq!(num(72), [65.0], "{hidden:?}");
    assert_eq!(num(73), [2.0], "{hidden:?}");
    assert_eq!(num(40), [0.75], "{hidden:?}");
    assert_eq!(num(49), [0.5, -0.25], "{hidden:?}");
    let continuous = record_tags(&tags, "CONTINUOUS");
    assert!(continuous.iter().all(|t| t.code != 49), "{continuous:?}");
}

#[test]
fn an_r12_dwg_stops_making_groups_past_the_limit() {
    let file = drawing();
    let mut all = super::Reader::new(&file, usize::MAX, super::MAX_RECORDS);
    let tags = all.tags().unwrap();
    // Room for the BLOCK of BOLT, but not for its circle: reading stops there.
    let blocks = tags.iter().position(|t| t.code == 2 && t.str() == "BLOCKS").unwrap();
    let mut r = super::Reader::new(&file, blocks + 9, super::MAX_RECORDS);
    assert!(r.tags().is_err());
    assert!(r.records < all.records, "{} of {} records walked", r.records, all.records);
    assert_eq!(r.read, 1);
}

#[test]
fn records_past_the_limit_are_named_in_the_note() {
    let file = drawing();
    let mut all = super::Reader::new(&file, usize::MAX, super::MAX_RECORDS);
    all.tags().unwrap();
    // The 6 table records, then BOLT's BLOCK and circle: its ENDBLK and the 11 entity
    // records are past the limit.
    let d = super::read_with(&file, usize::MAX, 8).unwrap();
    assert!(d.model.iter().next().is_none());
    let note = d.read_notes.join("\n");
    assert!(note.contains("records past the limit × 12"), "{note}");
    assert!(note.contains(&format!("of {} records", all.records)), "{note}");
}

#[test]
fn a_damaged_r12_dwg_never_panics() {
    let file = drawing();
    for n in 0..file.len() {
        let _ = crate::read(&file[..n], "r12.dwg");
    }
    for k in (0..file.len()).step_by(3) {
        for v in [0x00, 0xFF, 0x7F, 0x80] {
            let mut bad = file.clone();
            bad[k] = v;
            let _ = crate::read(&bad, "r12.dwg");
        }
    }
}
