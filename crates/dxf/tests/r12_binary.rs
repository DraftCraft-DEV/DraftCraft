//! Binary DXF written by R12 and earlier (1-byte group codes, 255 escaping a 2-byte code) reads,
//! and the R13+ layout (2-byte codes, 255 an ordinary code) reads as before. Ported from
//! storytold/craft-libs#847 (storytold/cadcraft#1499).

use draftcraft_dxf::{Tag, parse, write_binary};

const SENTINEL: &[u8] = b"AutoCAD Binary DXF\r\n\x1a\0";

#[test]
fn group_code_255_is_an_ordinary_code_in_binary_dxf() {
    // Code 255 used to be read as an R12 escape (`FF 00 <code>`), so a file with that code could
    // not be read back.
    let tags = vec![Tag::s(255, "x"), Tag::s(0, "EOF")];
    let back = parse(&write_binary(&tags, true)).unwrap();
    assert_eq!(back.len(), 2);
    assert_eq!((back[0].code, back[0].str()), (255, "x".to_string()));
}

#[test]
fn r13_binary_reads_unchanged() {
    let tags = vec![
        Tag::s(0, "SECTION"),
        Tag::s(2, "ENTITIES"),
        Tag::s(0, "LINE"),
        Tag::s(8, "0"),
        Tag::f(10, 1.5),
        Tag::i(62, 3),
        Tag::s(1001, "APP"),
        Tag::s(0, "ENDSEC"),
        Tag::s(0, "EOF"),
    ];
    assert_eq!(parse(&write_binary(&tags, false)).unwrap(), tags);
}

#[test]
fn hostile_r12_binary_is_an_error_not_a_panic() {
    for body in [&[][..], &[0], &[255], &[255, 0xE9], &[0, b'L', 0, 255, 0xE9, 0x03], &[0, b'L', 0, 10, 1, 2]] {
        let mut b = SENTINEL.to_vec();
        b.extend_from_slice(body);
        assert!(parse(&b).is_err(), "{body:?}");
    }
}
