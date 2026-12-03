use super::*;

/// A made-up part in the shape the standard describes (not a copy of any file): a plate with two holes.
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
    let p = parse(PLATE).unwrap();
    assert_eq!(p.header.piece, "B-7");
    assert_eq!(p.header.code, "B");
    assert_eq!(p.header.length.as_ref().map(|n| n.value), Some(400.0));
    assert_eq!(p.holes.len(), 2);
    assert_eq!(p.holes[0].face, Some(Face::Front));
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
    let p = parse("ST\n a\n b\n c\n d\n e\n 1\n f\n I\n 1000.0\nBO\n  o  120.0u  30.0  18.0\nEN\n").unwrap();
    assert_eq!(p.holes[0].face, Some(Face::Over));
    assert_eq!(p.holes[0].x.value, 120.0);
    assert_eq!(p.holes[0].x.suffix, "u");
}

#[test]
fn a_face_letter_stuck_to_the_first_number_is_read() {
    let p = parse("ST\n a\nBO\n v50.0 10.0 9.0\nEN\n").unwrap();
    assert_eq!(p.holes[0].face, Some(Face::Front));
    assert_eq!(p.holes[0].x.value, 50.0);
}

#[test]
fn unknown_blocks_are_kept_as_text() {
    let p = parse("ST\n a\nZZ\n some line\n other\nEN\n").unwrap();
    assert_eq!(p.other[0].code, "ZZ");
    assert_eq!(p.other[0].lines.len(), 2);
}

#[test]
fn a_bad_line_is_noted_and_the_rest_reads() {
    let p = parse("ST\n a\nBO\n v nonsense\n v 1.0 2.0 3.0\nEN\n").unwrap();
    assert_eq!(p.holes.len(), 1);
    assert_eq!(p.notes.len(), 1);
}

#[test]
fn quoted_fields_keep_their_spaces() {
    let p = parse("ST\n 'ORDER 1' d p m g 1 'HEA 200' I 100\nEN\n").unwrap();
    assert_eq!(p.header.order, "ORDER 1");
    assert_eq!(p.header.profile, "HEA 200");
    assert_eq!(p.header.code, "I");
}

#[test]
fn a_file_without_a_start_block_is_refused() {
    assert_eq!(parse("BO\n v 1 2 3\nEN\n"), Err(Error::NoStart));
    assert_eq!(parse(""), Err(Error::NoStart));
}

#[test]
fn eight_bit_text_reads() {
    let mut b = b"ST\n Auftrag \xe4\xf6\n".to_vec();
    b.extend_from_slice(b"EN\n");
    assert!(parse_bytes(&b).is_ok());
}

#[test]
fn hostile_input_is_an_error_or_a_note_not_a_panic() {
    for s in ["ST\n\u{0}\u{ffff}\nEN", "ST\nBO\n v 1e999 nan inf\nEN", "ST\nAK\n v - - -\nEN", "ST\n''''\nEN", "ST\nBO\nv\nEN", "ST"] {
        let _ = parse(s);
    }
    let big = format!("ST\nBO\n{}EN\n", " v 1.0 2.0 3.0\n".repeat(1000));
    assert_eq!(parse(&big).unwrap().holes.len(), 1000);
    let long = "ST\n".to_string() + &"x\n".repeat(MAX_LINES + 1);
    assert_eq!(parse(&long), Err(Error::TooManyLines));
}

#[test]
fn infinite_numbers_are_not_numbers() {
    let p = parse("ST\n a\nBO\n v 1e999 2.0 3.0\nEN\n").unwrap();
    // "1e999" reads as the digits "1" with the suffix "e999": finite, and kept as written.
    assert_eq!(p.holes[0].x.suffix, "e999");
}
