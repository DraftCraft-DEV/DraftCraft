//! Cutting the text into blocks and reading the ones that are modelled.

use crate::{Contour, Error, Face, Header, Hole, MAX_BYTES, MAX_ITEMS, MAX_LINES, Num, Part, Point, RawBlock};

/// Reads a file from bytes: UTF-8 when it is, otherwise one byte per character (the files are old
/// 8-bit text).
pub fn parse_bytes(bytes: &[u8]) -> Result<Part, Error> {
    if bytes.len() > MAX_BYTES {
        return Err(Error::TooLarge);
    }
    match std::str::from_utf8(bytes) {
        Ok(s) => parse(s),
        Err(_) => parse(&bytes.iter().map(|&b| b as char).collect::<String>()),
    }
}

/// Reads a file from text.
pub fn parse(text: &str) -> Result<Part, Error> {
    if text.len() > MAX_BYTES {
        return Err(Error::TooLarge);
    }
    let mut part = Part::default();
    let mut seen_start = false;
    // The block being read: its code and its lines.
    let mut block: Option<(String, Vec<String>)> = None;
    for (n, raw) in text.lines().enumerate() {
        if n >= MAX_LINES {
            return Err(Error::TooManyLines);
        }
        let line = raw.trim_end();
        // `**` starts a comment line.
        if line.trim_start().starts_with("**") || line.trim().is_empty() {
            continue;
        }
        // A block begins on a line whose first two characters are letters at column 1 (data lines
        // are indented or start with a face letter followed by spaces).
        if let Some(code) = block_code(line) {
            if let Some((c, lines)) = block.take() {
                seen_start |= finish(&mut part, &c, lines);
            }
            if code == "EN" {
                break;
            }
            block = Some((code, Vec::new()));
        } else if let Some((_, lines)) = block.as_mut() {
            lines.push(line.to_string());
        } else {
            part.notes.push(format!("line {} is outside any block and was skipped", n + 1));
        }
    }
    if let Some((c, lines)) = block.take() {
        seen_start |= finish(&mut part, &c, lines);
    }
    if !seen_start {
        return Err(Error::NoStart);
    }
    Ok(part)
}

/// The block code a line opens, if it opens one: two upper-case letters at column 1 followed by the end of the
/// line or a space.
fn block_code(line: &str) -> Option<String> {
    let mut chars = line.chars();
    let a = chars.next()?;
    let b = chars.next()?;
    let rest = chars.next();
    if a.is_ascii_uppercase() && b.is_ascii_uppercase() && rest.is_none_or(|c| c == ' ' || c == '\t') { Some(format!("{a}{b}")) } else { None }
}

/// Files a finished block into the part. True when it was the ST block.
fn finish(part: &mut Part, code: &str, lines: Vec<String>) -> bool {
    match code {
        "ST" => {
            part.header = header(&lines);
            true
        }
        "BO" => {
            for l in &lines {
                if part.holes.len() >= MAX_ITEMS {
                    part.notes.push("holes past the limit were skipped".into());
                    break;
                }
                match hole(l) {
                    Some(h) => part.holes.push(h),
                    None => part.notes.push(format!("a BO line could not be read: {l}")),
                }
            }
            false
        }
        "AK" | "IK" => {
            let mut c = Contour::default();
            for l in &lines {
                if c.points.len() >= MAX_ITEMS {
                    part.notes.push("contour points past the limit were skipped".into());
                    break;
                }
                match point(l) {
                    Some(p) => c.points.push(p),
                    None => part.notes.push(format!("an {code} line could not be read: {l}")),
                }
            }
            if code == "AK" {
                part.outlines.push(c);
            } else {
                part.cutouts.push(c);
            }
            false
        }
        _ => {
            part.other.push(RawBlock { code: code.to_string(), lines });
            false
        }
    }
}

/// The ST block: one field per line in the standard's order, or several to a line; either way
/// fields are split on white space, and a field in single quotes may hold spaces.
fn header(lines: &[String]) -> Header {
    let fields: Vec<String> = lines.iter().flat_map(|l| fields(l)).collect();
    let s = |i: usize| fields.get(i).cloned().unwrap_or_default();
    let n = |i: usize| fields.get(i).and_then(|f| num(f));
    Header {
        order: s(0),
        drawing: s(1),
        phase: s(2),
        piece: s(3),
        steel_grade: s(4),
        quantity: n(5),
        profile: s(6),
        code: s(7),
        length: n(8),
        height: n(9),
        flange_width: n(10),
        flange_thickness: n(11),
        web_thickness: n(12),
        radius: n(13),
        rest: fields.iter().skip(14).cloned().collect(),
    }
}

/// Splits a line on white space; a field in single quotes keeps its spaces and loses the quotes.
fn fields(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    let mut any = false;
    for c in line.chars() {
        match c {
            '\'' => {
                quoted = !quoted;
                any = true;
            }
            c if c.is_whitespace() && !quoted => {
                if any {
                    out.push(std::mem::take(&mut cur));
                    any = false;
                }
            }
            c => {
                cur.push(c);
                any = true;
            }
        }
    }
    if any {
        out.push(cur);
    }
    out
}

/// A number with its trailing letters, or None when the field starts with no digits.
fn num(field: &str) -> Option<Num> {
    let end =
        field.char_indices().find(|&(i, c)| !(c.is_ascii_digit() || c == '.' || (i == 0 && (c == '-' || c == '+')))).map_or(field.len(), |(i, _)| i);
    let (digits, suffix) = field.split_at(end);
    let value: f64 = digits.parse().ok()?;
    value.is_finite().then(|| Num { value, suffix: suffix.to_string() })
}

fn face(f: &str) -> Option<Face> {
    match f {
        "v" => Some(Face::Front),
        "u" => Some(Face::Under),
        "o" => Some(Face::Over),
        "h" => Some(Face::Behind),
        _ => None,
    }
}

/// The face letter in front of a data line, then its numbers. A line may start with the face letter
/// as its own field or stuck to the first number (`v100.0`); the face is None when the line has none.
fn face_and_numbers(line: &str) -> (Option<Face>, Vec<Num>) {
    let mut f = fields(line);
    let mut fc = None;
    if let Some(first) = f.first().cloned() {
        if let Some(fa) = face(&first) {
            fc = Some(fa);
            f.remove(0);
        } else if let Some((head, tail)) = first.split_at_checked(1)
            && let Some(fa) = face(head)
            && num(tail).is_some()
        {
            fc = Some(fa);
            f[0] = tail.to_string();
        }
    }
    (fc, f.iter().filter_map(|x| num(x)).collect())
}

fn hole(line: &str) -> Option<Hole> {
    let (face, mut nums) = face_and_numbers(line);
    if nums.len() < 3 {
        return None;
    }
    let rest = nums.split_off(3);
    let mut it = nums.into_iter();
    Some(Hole { face, x: it.next()?, y: it.next()?, diameter: it.next()?, rest })
}

fn point(line: &str) -> Option<Point> {
    let (face, mut nums) = face_and_numbers(line);
    if nums.len() < 2 {
        return None;
    }
    let mut rest = nums.split_off(2);
    let radius = if rest.is_empty() { None } else { Some(rest.remove(0)) };
    let mut it = nums.into_iter();
    Some(Point { face, x: it.next()?, y: it.next()?, radius, rest })
}
