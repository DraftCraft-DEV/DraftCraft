// Copyright (c) 2026 DraftCraft Engineering Ventures {D.E.V.} and contributors.
// SPDX-License-Identifier: MIT OR Apache-2.0

//! NC1 (DSTV) reader and writer tests. The part below is made up in the shape the standard
//! describes; it is not a copy of any file.

use super::*;

const PLATE: &str = "\
** a plate
ST
  1001
  D-12
  P1
  B-7
  S355JR
  2
  PL10*200
  B
  400.0
  10.0
  200.0
  10.0
  10.0
  0.0
BO
  v   50.00  100.00  22.00
  v  350.00  100.00  22.00  12.0
AK
  v   0.00    0.00
  v 400.00    0.00
  v 400.00  200.00   5.0
  v   0.00  200.00
  v   0.00    0.00
SI
  v 20.00 20.00 0.0 10.0 B-7
EN
";

#[test]
fn a_plate_reads_with_its_holes_and_outline() {
    let p = read_nc1(PLATE).unwrap();
    assert_eq!(p.header.piece, "B-7");
    assert_eq!(p.header.code, "B");
    assert_eq!(p.header.length.as_ref().map(|n| n.value), Some(400.0));
    assert_eq!(p.holes.len(), 2);
    assert_eq!(p.holes[0].face, Some(Nc1Face::Front));
    assert_eq!(p.holes[0].diameter.value, 22.0);
    assert_eq!(p.holes[1].rest.len(), 1);
    assert_eq!(p.outlines.len(), 1);
    assert_eq!(p.outlines[0].points.len(), 5);
    assert_eq!(p.outlines[0].points[2].radius.as_ref().map(|n| n.value), Some(5.0));
    assert_eq!(p.other.len(), 1);
    assert_eq!(p.other[0].code, "SI");
    assert!(p.notes.is_empty(), "{:?}", p.notes);
}

#[test]
fn letters_after_a_number_are_kept() {
    let p = read_nc1("ST\n a\n b\n c\n d\n e\n 1\n f\n I\n 1000.0\nBO\n  o  120.0u  30.0  18.0\nEN\n").unwrap();
    assert_eq!(p.holes[0].face, Some(Nc1Face::Over));
    assert_eq!(p.holes[0].x.value, 120.0);
    assert_eq!(p.holes[0].x.suffix, "u");
}

#[test]
fn a_face_letter_stuck_to_the_first_number_is_read() {
    let p = read_nc1("ST\n a\nBO\n v50.0 10.0 9.0\nEN\n").unwrap();
    assert_eq!(p.holes[0].face, Some(Nc1Face::Front));
    assert_eq!(p.holes[0].x.value, 50.0);
}

#[test]
fn unknown_blocks_are_kept_as_text() {
    let p = read_nc1("ST\n a\nZZ\n some line\n other\nEN\n").unwrap();
    assert_eq!(p.other[0].code, "ZZ");
    assert_eq!(p.other[0].lines.len(), 2);
}

#[test]
fn a_bad_line_is_noted_and_the_rest_reads() {
    let p = read_nc1("ST\n a\nBO\n v nonsense\n v 1.0 2.0 3.0\nEN\n").unwrap();
    assert_eq!(p.holes.len(), 1);
    assert_eq!(p.notes.len(), 1);
}

#[test]
fn quoted_fields_keep_their_spaces() {
    let p = read_nc1("ST\n 'ORDER 1' d p m g 1 'HEA 200' I 100\nEN\n").unwrap();
    assert_eq!(p.header.order, "ORDER 1");
    assert_eq!(p.header.profile, "HEA 200");
    assert_eq!(p.header.code, "I");
}

/// The header as detailing programs write it: one field to a line, spaces inside a field, and blank
/// lines for empty fields (here the drawing and the four text fields). Made up, in the shape of the
/// real files.
#[test]
fn a_header_field_is_its_whole_line_and_a_blank_line_is_an_empty_field() {
    let text = "ST\r\n** made up\r\n  JOB 12 NORTH WING\r\n  \r\n  1\r\n  P7\r\n  A572-50\r\n  3\r\n  PL1 1/2X11 3/8\r\n  B\r\n    654.05\r\n    288.93\r\n     38.10\r\n     38.10\r\n     38.10\r\n      0.00\r\n     52.0\r\n      1.9\r\n      0.000\r\n      0.000\r\n      0.000\r\n      0.000\r\n\r\n\r\n\r\n\r\nAK\r\n  v  0.00u  0.00  0.00\r\n  654.05  0.00  0.00\r\nEN\r\n";
    let p = read_nc1(text).unwrap();
    let h = &p.header;
    assert_eq!(h.order, "JOB 12 NORTH WING");
    assert_eq!(h.drawing, "");
    assert_eq!(h.phase, "1");
    assert_eq!(h.piece, "P7");
    assert_eq!(h.steel_grade, "A572-50");
    assert_eq!(h.profile, "PL1 1/2X11 3/8");
    assert_eq!(h.code, "B");
    assert_eq!(h.height.as_ref().map(|n| n.value), Some(288.93));
    assert_eq!(h.web_thickness.as_ref().map(|n| n.value), Some(38.10));
    assert_eq!(h.rest.len(), 10, "weight, paint area, four end cuts and four blank text fields");
    let q = read_nc1(&write_nc1(&p)).unwrap();
    assert_eq!(q, p, "the round trip keeps the blank fields in place");
}

#[test]
fn a_file_without_a_start_block_is_refused() {
    assert!(read_nc1("BO\n v 1 2 3\nEN\n").is_err());
    assert!(read_nc1("").is_err());
}

#[test]
fn eight_bit_text_reads() {
    let mut b = b"ST\n Auftrag \xe4\xf6\n".to_vec();
    b.extend_from_slice(b"EN\n");
    assert!(read_nc1_bytes(&b).is_ok());
}

#[test]
fn hostile_input_is_an_error_or_a_note_not_a_panic() {
    for s in ["ST\n\u{0}\u{ffff}\nEN", "ST\nBO\n v 1e999 nan inf\nEN", "ST\nAK\n v - - -\nEN", "ST\n''''\nEN", "ST\nBO\nv\nEN", "ST"] {
        let _ = read_nc1(s);
    }
    let big = format!("ST\nBO\n{}EN\n", " v 1.0 2.0 3.0\n".repeat(1000));
    assert_eq!(read_nc1(&big).unwrap().holes.len(), 1000);
    let long = "ST\n".to_string() + &"x\n".repeat(MAX_NC1_LINES + 1);
    assert!(read_nc1(&long).is_err());
    assert!(read_nc1_bytes(&vec![b' '; MAX_NC1_BYTES + 1]).is_err());
}

#[test]
fn an_exponent_is_kept_as_a_suffix_not_read_as_infinity() {
    let p = read_nc1("ST\n a\nBO\n v 1e999 2.0 3.0\nEN\n").unwrap();
    assert_eq!(p.holes[0].x.value, 1.0);
    assert_eq!(p.holes[0].x.suffix, "e999");
}

#[test]
fn a_part_writes_and_reads_again_as_the_same_part() {
    let p = read_nc1(PLATE).unwrap();
    let text = write_nc1(&p);
    let q = read_nc1(&text).unwrap();
    assert_eq!(q, p, "{text}");
    // Writing is steady: the second round gives the same text.
    assert_eq!(write_nc1(&q), text);
}

#[test]
fn an_empty_or_spaced_text_field_survives_a_round_trip() {
    let mut p = read_nc1(PLATE).unwrap();
    p.header.order = String::new();
    p.header.profile = "HEA 200".into();
    p.header.drawing = "it's".into();
    let q = read_nc1(&write_nc1(&p)).unwrap();
    assert_eq!(q.header.order, "");
    assert_eq!(q.header.profile, "HEA 200");
    // A field is its whole line, so a quote stays as it is.
    assert_eq!(q.header.drawing, "it's");
    assert_eq!(q.header.piece, "B-7");
}

#[test]
fn suffixes_and_faces_survive_a_round_trip() {
    let p = read_nc1("ST\n a\nBO\n  o  120.0u  30.0  18.0  7.5\nAK\n h 0 0 2.5 9.0\n h 10 0\nEN\n").unwrap();
    let q = read_nc1(&write_nc1(&p)).unwrap();
    assert_eq!(q.holes, p.holes);
    assert_eq!(q.outlines, p.outlines);
    assert_eq!(q.holes[0].x.suffix, "u");
    assert_eq!(q.outlines[0].points[0].rest.len(), 1);
}

#[test]
fn a_default_part_writes_a_file_that_reads_back() {
    let q = read_nc1(&write_nc1(&Nc1Part::default())).unwrap();
    assert!(q.holes.is_empty() && q.outlines.is_empty());
}

/// The quantity is a count: it is written as a whole number.
#[test]
fn the_quantity_is_written_as_a_whole_number() {
    let part = read_nc1("ST\n 1\n D\n 1\n P\n S235\n 3\n PL10\n B\n 100\n 50\n 10\n 10\n 10\n 0\nEN\n").expect("read");
    let text = write_nc1(&part);
    assert!(text.lines().any(|l| l.trim() == "3"), "{text}");
    assert!(!text.contains("3.0\n"), "{text}");
}
