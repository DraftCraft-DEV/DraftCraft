// Copyright (c) 2026 DraftCraft Engineering Ventures {D.E.V.} and contributors.
// SPDX-License-Identifier: MIT OR Apache-2.0

//! What a part's `KO` (marking and scribing), `PU` (punch) and `SI` (stamped text) blocks draw.
//!
//! - `KO` and `PU` lines are written like contour points: a face, `x` (with a letter saying what
//!   the file dimensioned from), `y` and a radius. The points of one block on one face are one open
//!   path.
//! - A `BO` line of diameter 0 is a punch mark too.
//! - An `SI` line is a face, `x`, `y`, the angle in degrees, the letter height and the text.
//!
//! `y` is taken as written, as it is for holes and contours.

use crate::nc1::{Nc1Block, Nc1Face, Nc1Num, Nc1Part};
use crate::plate::{Corner, P, half_circles};

/// The most mark points and texts taken from one part, together.
pub const MAX_MARKS: usize = 200_000;
/// The longest stamped text kept, in characters.
pub const MAX_MARK_TEXT: usize = 256;
/// The letter height used when a line gives none, or an impossible one (mm).
const DEFAULT_HEIGHT: f64 = 10.0;
/// The largest letter height taken (mm).
const MAX_HEIGHT: f64 = 1_000.0;

/// How a path is made on the machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathKind {
    /// `KO`: scribed or etched lines.
    Etch,
    /// `PU`: punch marks.
    Punch,
}

/// An open path on a face: its points, each with the radius of the arc that leaves it (as an
/// outline's corners). A path of one point is a single mark.
#[derive(Clone, Debug, PartialEq)]
pub struct MarkPath {
    pub face: Nc1Face,
    pub kind: PathKind,
    pub points: Vec<Corner>,
}

/// A stamped text on a face.
#[derive(Clone, Debug, PartialEq)]
pub struct MarkText {
    pub face: Nc1Face,
    pub at: P,
    /// Degrees, counter-clockwise from the member's length.
    pub angle: f64,
    pub height: f64,
    pub text: String,
}

/// Everything marked on a part.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Marks {
    pub paths: Vec<MarkPath>,
    pub texts: Vec<MarkText>,
    /// Lines that could not be read, and anything past [`MAX_MARKS`].
    pub skipped: usize,
}

/// A part's marks, in file order.
pub fn marks(part: &Nc1Part) -> Marks {
    let mut out = Marks::default();
    let mut taken = 0usize;
    for b in &part.other {
        match b.code.as_str() {
            "KO" => paths(b, PathKind::Etch, &mut out, &mut taken),
            "PU" => paths(b, PathKind::Punch, &mut out, &mut taken),
            "SI" => texts(b, &mut out, &mut taken),
            _ => {}
        }
    }
    // A `BO` line of diameter 0 marks a point (a centre punch), not a hole.
    for hole in part.holes.iter().filter(|h| h.diameter.value.abs() < 1e-9) {
        if taken >= MAX_MARKS {
            out.skipped += 1;
            continue;
        }
        taken += 1;
        let point = Corner { p: P { x: hole.x.value, y: hole.y.value }, r: 0.0 };
        out.paths.push(MarkPath { face: hole.face.unwrap_or(Nc1Face::Front), kind: PathKind::Punch, points: vec![point] });
    }
    out
}

/// The face in front of a data line and the words after it. The face letter may stand alone or be
/// stuck to the first number; a line without one is on the front.
fn split_face(line: &str) -> (Nc1Face, Vec<&str>) {
    let mut words: Vec<&str> = line.split_whitespace().collect();
    let letter = |c: &str| match c {
        "v" => Some(Nc1Face::Front),
        "u" => Some(Nc1Face::Under),
        "o" => Some(Nc1Face::Over),
        "h" => Some(Nc1Face::Behind),
        _ => None,
    };
    let Some(first) = words.first().copied() else { return (Nc1Face::Front, words) };
    if let Some(face) = letter(first) {
        words.remove(0);
        return (face, words);
    }
    if let Some((head, tail)) = first.split_at_checked(1)
        && let Some(face) = letter(head)
        && crate::nc1::num(tail).is_some()
        && let Some(w) = words.first_mut()
    {
        *w = tail;
        return (face, words);
    }
    (Nc1Face::Front, words)
}

fn value(word: Option<&&str>) -> Option<f64> {
    word.and_then(|w| crate::nc1::num(w)).map(|n: Nc1Num| n.value)
}

fn paths(b: &Nc1Block, kind: PathKind, out: &mut Marks, taken: &mut usize) {
    let mut open: Option<MarkPath> = None;
    for line in b.lines.iter().filter(|l| !l.trim().is_empty()) {
        let (face, words) = split_face(line);
        let (Some(x), Some(y), true) = (value(words.first()), value(words.get(1)), *taken < MAX_MARKS) else {
            out.skipped += 1;
            continue;
        };
        *taken += 1;
        let point = Corner { p: P { x, y }, r: value(words.get(2)).unwrap_or(0.0) };
        match open.as_mut() {
            Some(path) if path.face == face => path.points.push(point),
            _ => out.paths.extend(open.replace(MarkPath { face, kind, points: vec![point] })),
        }
    }
    out.paths.extend(open);
    for path in out.paths.iter_mut().filter(|p| p.kind == kind) {
        half_circles(&mut path.points, false);
    }
}

fn texts(b: &Nc1Block, out: &mut Marks, taken: &mut usize) {
    for line in b.lines.iter().filter(|l| !l.trim().is_empty()) {
        let (face, words) = split_face(line);
        let text: String = words.get(4..).unwrap_or_default().join(" ").chars().filter(|c| !c.is_control()).take(MAX_MARK_TEXT).collect();
        let (Some(x), Some(y), false, true) = (value(words.first()), value(words.get(1)), text.is_empty(), *taken < MAX_MARKS) else {
            out.skipped += 1;
            continue;
        };
        *taken += 1;
        let angle = value(words.get(2)).unwrap_or(0.0);
        let height = value(words.get(3)).filter(|h| *h > 0.0 && *h <= MAX_HEIGHT).unwrap_or(DEFAULT_HEIGHT);
        out.texts.push(MarkText { face, at: P { x, y }, angle, height, text });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nc1::read_nc1;

    fn part(blocks: &str) -> Nc1Part {
        read_nc1(&format!("ST\n  O\n  D\n  P\n  1\n  S355\n  1\n  PL10\n  B\n  200\n  100\n  10\n  10\n  10\n  0\n{blocks}EN\n")).unwrap()
    }

    #[test]
    fn marking_punch_and_text_lines_are_read() {
        let m = marks(&part(
            "KO\n  v  10.00s  20.00  0.00\n  v  30.00s  20.00  0.00\n  h  5.00u  5.00  0.00\nPU\n  v 40.00o 50.00 0.00\nSI\n  v  60.00u  70.00  90.00  12  P 104\n",
        ));
        assert_eq!(
            m.paths.iter().map(|p| (p.kind, p.face, p.points.len())).collect::<Vec<_>>(),
            vec![(PathKind::Etch, Nc1Face::Front, 2), (PathKind::Etch, Nc1Face::Behind, 1), (PathKind::Punch, Nc1Face::Front, 1),]
        );
        assert_eq!(m.texts, vec![MarkText { face: Nc1Face::Front, at: P { x: 60.0, y: 70.0 }, angle: 90.0, height: 12.0, text: "P 104".into() }]);
        assert_eq!(m.skipped, 0);
    }

    #[test]
    fn hostile_mark_lines_are_skipped() {
        let m = marks(&part("KO\n  v\n  v abc def\nSI\n  v 1 2\n  v 1 2 nan 1e999 x\n\u{e9}\n"));
        assert!(m.paths.is_empty());
        assert!(m.texts.iter().all(|t| t.angle.is_finite() && t.height > 0.0 && t.height <= MAX_HEIGHT), "{:?}", m.texts);
        assert!(m.skipped >= 3);
    }
}
