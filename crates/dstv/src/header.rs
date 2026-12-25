// Copyright (c) 2026 DraftCraft Engineering Ventures {D.E.V.} and contributors.
// SPDX-License-Identifier: MIT OR Apache-2.0

//! A file's text with another header: only the lines of its `ST` block whose field changed are
//! replaced, so the rest of the file stays as it is, byte for byte.

use crate::nc1::{Nc1Header, read_nc1_bytes, write_nc1};

/// `text` with the first seven fields of its header (order, drawing, phase, piece, grade,
/// quantity, profile) as in `new`: the text itself when they are its own already. When the block
/// can't be rewritten line by line (several fields on a line) the part is written again by
/// [`write_nc1`]. The result always reads as the same part with the new fields, or it is an error.
pub fn with_header(text: &[u8], new: &Nc1Header) -> Result<Vec<u8>, String> {
    let part = read_nc1_bytes(text)?;
    let mut want = part.clone();
    want.header = Nc1Header {
        order: new.order.clone(),
        drawing: new.drawing.clone(),
        phase: new.phase.clone(),
        piece: new.piece.clone(),
        steel_grade: new.steel_grade.clone(),
        quantity: new.quantity.clone(),
        profile: new.profile.clone(),
        ..part.header.clone()
    };
    if want.header == part.header {
        return Ok(text.to_vec());
    }
    // The same part: the writer makes the same of both (a field left out and one written as 0 are
    // the same to a machine).
    let wanted = write_nc1(&want);
    let same = |bytes: &[u8]| read_nc1_bytes(bytes).is_ok_and(|p| write_nc1(&p) == wanted);
    let lines = std::str::from_utf8(text).ok().and_then(|s| rewrite_lines(s, &part.header, &want.header));
    [lines, Some(wanted.clone().into_bytes())]
        .into_iter()
        .flatten()
        .find(|b| same(b))
        .ok_or_else(|| "NC1: the part's header couldn't be written with the new part data".to_string())
}

/// The text with the `ST` block's lines of the fields that changed replaced, each keeping its line
/// end and its indent. `None` when the block has fewer lines than the fields that changed.
fn rewrite_lines(s: &str, old: &Nc1Header, new: &Nc1Header) -> Option<Vec<u8>> {
    let quantity = new
        .quantity
        .as_ref()
        .map(|q| if q.suffix.is_empty() && q.value.fract() == 0.0 { format!("{:.0}", q.value) } else { format!("{}{}", q.value, q.suffix) });
    let text = |a: &String, b: &String| (a != b).then(|| b.clone());
    let changed: [Option<String>; 7] = [
        text(&old.order, &new.order),
        text(&old.drawing, &new.drawing),
        text(&old.phase, &new.phase),
        text(&old.piece, &new.piece),
        text(&old.steel_grade, &new.steel_grade),
        (old.quantity != new.quantity).then(|| quantity.unwrap_or_default()),
        text(&old.profile, &new.profile),
    ];
    let last = changed.iter().rposition(Option::is_some)?;
    let mut out = String::with_capacity(s.len().saturating_add(256));
    let (mut in_st, mut done, mut field) = (false, false, 0usize);
    for piece in s.split_inclusive('\n') {
        let content = piece.trim_end_matches('\n');
        let content = content.strip_suffix('\r').unwrap_or(content);
        let line = content.trim_end();
        if done || line.trim_start().starts_with("**") {
            out.push_str(piece);
        } else if !in_st {
            in_st = is_block(line) && line.starts_with("ST");
            out.push_str(piece);
        } else if is_block(line) {
            done = true;
            out.push_str(piece);
        } else {
            match changed.get(field).and_then(Option::as_ref) {
                Some(v) => {
                    let indent: String = content.chars().take_while(|c| c.is_whitespace()).collect();
                    if !v.is_empty() {
                        out.push_str(if indent.is_empty() { "  " } else { &indent });
                        out.push_str(v);
                    }
                    out.push_str(piece.get(content.len()..).unwrap_or("\n"));
                }
                None => out.push_str(piece),
            }
            field += 1;
        }
    }
    (field > last).then(|| out.into_bytes())
}

/// Whether a line opens a block, as the reader reads it: two capital letters at column 1, then
/// the end of the line, a space or a tab.
fn is_block(line: &str) -> bool {
    let mut c = line.chars();
    c.next().is_some_and(|a| a.is_ascii_uppercase())
        && c.next().is_some_and(|b| b.is_ascii_uppercase())
        && c.next().is_none_or(|x| x == ' ' || x == '\t')
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nc1::Nc1Num;

    const PLATE: &str = "** made up\r\nST\r\n** order next\r\n  o1\r\n  d1\r\n  p1\r\n  m1\r\n  S355\r\n  2\r\n  PL10\r\n  B\r\n  200.00\r\n  100.00\r\n  10\r\n  10\r\n  10\r\n  0\r\nBO\r\n  v  50.00s 50.00 20.00\r\nAK\r\n  v 0 0\r\n  v 200 0\r\n  v 200 100\r\n  v 0 100\r\n  v 0 0\r\nEN\r\n";

    fn header(text: &str) -> Nc1Header {
        read_nc1_bytes(text.as_bytes()).unwrap().header
    }

    #[test]
    fn only_the_changed_lines_change() {
        for text in [PLATE.to_string(), PLATE.replace("\r\n", "\n"), PLATE.trim_end().to_string()] {
            let mut h = header(&text);
            assert_eq!(with_header(text.as_bytes(), &h).unwrap(), text.as_bytes());
            h.piece = "P-104".into();
            h.quantity = Some(Nc1Num { value: 12.0, suffix: String::new() });
            let end = if text.contains('\r') { "\r\n" } else { "\n" };
            let want = text.replace(&format!("  m1{end}"), &format!("  P-104{end}")).replace(&format!("  2{end}"), &format!("  12{end}"));
            assert_eq!(String::from_utf8(with_header(text.as_bytes(), &h).unwrap()).unwrap(), want);
        }
    }

    #[test]
    fn a_header_that_cannot_hold_the_value_is_an_error() {
        for bad in ["a\nb", "** x"] {
            let h = Nc1Header { piece: bad.into(), ..header(PLATE) };
            if let Ok(b) = with_header(PLATE.as_bytes(), &h) {
                assert_eq!(read_nc1_bytes(&b).unwrap().holes.len(), 1, "{bad:?}: the part is still whole");
            }
        }
        assert!(with_header(b"not nc1", &header(PLATE)).is_err());
    }
}
