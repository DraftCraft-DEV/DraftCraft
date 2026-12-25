// Copyright (c) 2026 DraftCraft Engineering Ventures {D.E.V.} and contributors.
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The NC1 file a part came from, kept so that an unedited part is written back byte for byte.

use crate::{Found, Group, VERSION, version};

const FORM: &str = "DEV nc1";
/// The longest file kept.
pub const MAX_NC1: usize = 16 * 1024 * 1024;
/// The longest line kept as text; a file with a longer one is kept as bytes.
const MAX_LINE: usize = 250;
/// Bytes in one binary group (its hexadecimal text is twice as long).
const CHUNK: usize = 127;

/// The file, and whether the part's geometry was changed since it was read: then the file no
/// longer describes the part, and only what the geometry doesn't say is taken from it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct KeptNc1 {
    pub bytes: Vec<u8>,
    pub changed: bool,
    /// What the 3D solid made from the file measured, for a part kept as a solid: a solid that
    /// measures otherwise was changed, whichever program changed it.
    pub solid: Option<SolidCheck>,
}

/// A 3D solid's face and edge counts and its volume (cubic mm).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SolidCheck {
    pub faces: u32,
    pub edges: u32,
    pub volume: f64,
}

impl SolidCheck {
    /// Whether two solids measure the same, to within what saving one changes.
    pub fn agrees(&self, o: &SolidCheck) -> bool {
        self.faces == o.faces && self.edges == o.edges && (self.volume - o.volume).abs() <= 1e-6 * self.volume.abs().max(1.0)
    }
}

impl KeptNc1 {
    /// The file as its XRECORD's groups: the form, whether the geometry changed (290), a solid's
    /// faces (90), edges (90) and volume (40) when it is one, then the file as lines (290 whether they end in CR LF, 290 whether the last one ends, a group 1 a
    /// line) when that gives it back exactly, else as bytes (310). `None` for one too long.
    pub fn encode(&self) -> Option<Vec<Group>> {
        if self.bytes.len() > MAX_NC1 {
            return None;
        }
        let mut out = vec![Group::new(1, format!("{FORM} {VERSION}")), flag(self.changed)];
        if let Some(s) = &self.solid {
            out.extend([Group::new(90, s.faces.to_string()), Group::new(90, s.edges.to_string()), Group::new(40, format!("{:?}", s.volume))]);
        }
        match lines(&self.bytes) {
            Some(l) => out.extend(l),
            None => out.extend(self.bytes.chunks(CHUNK).map(|c| Group::new(310, hex(c)))),
        }
        Some(out)
    }

    pub fn decode(groups: &[Group]) -> Found<KeptNc1> {
        let bad = |e: &str| Found::Damaged(e.to_string());
        let Some(v) = groups.first().filter(|g| g.code == 1).and_then(|g| version(g.value.trim(), FORM)) else {
            return bad("the record does not say what it is");
        };
        if v > VERSION {
            return Found::Newer(v);
        }
        let Some(changed) = read_flag(groups.get(1)) else { return bad("the record is cut short") };
        let mut body = groups.get(2..).unwrap_or_default();
        let mut solid = None;
        if let [faces, edges, volume, rest @ ..] = body
            && (faces.code, edges.code, volume.code) == (90, 90, 40)
        {
            let (Ok(f), Ok(e), Ok(v)) = (faces.value.trim().parse(), edges.value.trim().parse(), volume.value.trim().parse::<f64>()) else {
                return bad("the solid's measures can't be read");
            };
            solid = Some(SolidCheck { faces: f, edges: e, volume: v });
            body = rest;
        }
        let size: usize = body.iter().map(|g| g.value.len()).fold(0, usize::saturating_add);
        if size > MAX_NC1.saturating_mul(2) || body.len() > MAX_NC1 {
            return bad("the file is too long");
        }
        let bytes = if body.iter().all(|g| g.code == 310) { from_hex(body) } else { from_lines(body) };
        match bytes {
            Some(bytes) if bytes.len() <= MAX_NC1 => Found::Read(KeptNc1 { bytes, changed, solid }),
            _ => bad("the file can't be read back"),
        }
    }
}

fn flag(b: bool) -> Group {
    Group::new(290, if b { "1" } else { "0" })
}

fn read_flag(g: Option<&Group>) -> Option<bool> {
    match g.filter(|g| g.code == 290)?.value.trim() {
        "0" => Some(false),
        "1" => Some(true),
        _ => None,
    }
}

/// The file as lines, when they give it back exactly in every drawing format: plain ASCII, no
/// long line, one kind of line end.
fn lines(bytes: &[u8]) -> Option<Vec<Group>> {
    let text = std::str::from_utf8(bytes).ok().filter(|t| t.is_ascii() && !t.is_empty())?;
    let (crlf, ends) = (text.contains("\r\n"), text.ends_with('\n'));
    let sep = if crlf { "\r\n" } else { "\n" };
    let body = if ends { text.strip_suffix(sep)? } else { text };
    let mut out = vec![flag(crlf), flag(ends)];
    for l in body.split(sep) {
        if l.len() > MAX_LINE || l.chars().any(char::is_control) {
            return None;
        }
        out.push(Group::new(1, l));
    }
    (from_lines(&out).as_deref() == Some(bytes)).then_some(out)
}

fn from_lines(groups: &[Group]) -> Option<Vec<u8>> {
    let (crlf, ends) = (read_flag(groups.first())?, read_flag(groups.get(1))?);
    let rest = groups.get(2..).filter(|r| !r.is_empty() && r.iter().all(|g| g.code == 1))?;
    let sep = if crlf { "\r\n" } else { "\n" };
    let mut text = rest.iter().map(|g| g.value.as_str()).collect::<Vec<_>>().join(sep);
    if ends {
        text.push_str(sep);
    }
    Some(text.into_bytes())
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    bytes.iter().fold(String::with_capacity(bytes.len().saturating_mul(2)), |mut s, b| {
        let _ = write!(s, "{b:02X}");
        s
    })
}

fn from_hex(groups: &[Group]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    for g in groups {
        let t = g.value.trim().as_bytes();
        if t.len() % 2 != 0 {
            return None;
        }
        for pair in t.chunks_exact(2) {
            let digit = |i: usize| pair.get(i).and_then(|c| char::from(*c).to_digit(16));
            out.push(u8::try_from(digit(0)? * 16 + digit(1)?).ok()?);
        }
    }
    Some(out)
}
