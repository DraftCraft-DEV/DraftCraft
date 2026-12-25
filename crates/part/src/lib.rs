// Copyright (c) 2026 DraftCraft Engineering Ventures {D.E.V.} and contributors.
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Part data: what a part to be cut is (its mark, material, thickness, nesting rules...), as the
//! records a drawing keeps it in. DraftCraft writes and reads them; other D.E.V. apps share this
//! crate, so it knows nothing of drawings: a record is a list of [`Group`]s, a DXF group code and
//! its value as text.
//!
//! A part is a block. Four records belong to it:
//!
//! | Record | Kept as | Holds |
//! |---|---|---|
//! | [`PART_KEY`] | XRECORD of the block definition | The part ([`Part`]) |
//! | [`NC1_KEY`] | XRECORD of the block definition | The NC1 file it came from ([`KeptNc1`]) |
//! | [`COPY_KEY`] | XRECORD of a block reference | What belongs to that copy ([`PartCopy`]) |
//! | [`TAG_APP`] | xdata of a reference, or of an exploded outline | The part's mark ([`tag`]) |
//!
//! Every record starts with its form's name and version, for example `DEV part 1`. A record of a
//! newer version is told apart ([`Found::Newer`]) so that it is kept as it is, never rewritten or
//! dropped. Everything read is hostile: counts and lengths are capped, and a damaged record is
//! [`Found::Damaged`], never part data that is partly right.
//!
//! Values use the group codes an XRECORD can hold (1 to 369): a field is its name (group 3) and
//! then its value, text in group 1, a real number in 40, a whole number in 90 and yes or no in
//! 290. A field this version doesn't know is kept in [`Part::extra`] and written back.

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![forbid(unsafe_code)]

mod name;
mod nc1;

pub use name::{block_name, file_name};
pub use nc1::{KeptNc1, MAX_NC1, SolidCheck};

/// The block definition's XRECORD holding the part.
pub const PART_KEY: &str = "DEV_PART";
/// The block definition's XRECORD holding the NC1 file the part came from.
pub const NC1_KEY: &str = "DEV_NC1";
/// The block reference's XRECORD holding what belongs to that copy.
pub const COPY_KEY: &str = "DEV_PART_COPY";
/// The xdata application of the mark tag.
pub const TAG_APP: &str = "DEV_PART";

const PART_FORM: &str = "DEV part";
const COPY_FORM: &str = "DEV part copy";
const TAG_FORM: &str = "DEV part tag";
/// The version of each form this crate writes.
pub const VERSION: u32 = 1;

/// Longest text of a field, in characters (a DXF string holds 255 bytes).
pub const MAX_TEXT: usize = 100;
/// Most fields a record may hold.
pub const MAX_FIELDS: usize = 200;
/// Largest quantity, sheet number and nesting priority.
pub const MAX_COUNT: i64 = 1_000_000;
/// Largest thickness, in millimetres.
pub const MAX_THICKNESS: f64 = 10_000.0;

/// One group of a record: its DXF code and its value as text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    pub code: i32,
    pub value: String,
}

impl Group {
    pub fn new(code: i32, value: impl Into<String>) -> Group {
        Group { code, value: value.into() }
    }
}

/// What a record turned out to be.
#[derive(Clone, Debug, PartialEq)]
pub enum Found<T> {
    /// A record this version reads.
    Read(T),
    /// A record of a newer version (given): keep it as it is.
    Newer(u32),
    /// Not a sound record, and why: keep it as it is, and say so.
    Damaged(String),
}

impl<T> Found<T> {
    pub fn read(self) -> Option<T> {
        match self {
            Found::Read(v) => Some(v),
            _ => None,
        }
    }
}

/// A field's value.
#[derive(Clone, Debug, PartialEq)]
pub enum Field {
    Text(String),
    Real(f64),
    Whole(i64),
    Flag(bool),
}

/// The part: what every copy of it has in common.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    /// Its name on drawings, labels and files.
    pub mark: String,
    pub material: String,
    pub grade: String,
    /// In millimetres.
    pub thickness: Option<f64>,
    /// The grain's direction in the part's own geometry, in degrees from its X axis.
    pub grain: Option<f64>,
    /// Whether nesting may turn it.
    pub may_rotate: bool,
    /// Whether nesting may turn it over.
    pub may_mirror: bool,
    /// Higher is nested first.
    pub priority: i64,
    pub order: String,
    pub drawing: String,
    pub phase: String,
    pub revision: String,
    /// The stock's name, for example `PL10`.
    pub profile: String,
    /// The DSTV profile code (`B` a plate).
    pub code: String,
    /// Fields a later version added, in the order read.
    pub extra: Vec<(String, Field)>,
}

impl Default for Part {
    fn default() -> Part {
        Part {
            mark: String::new(),
            material: String::new(),
            grade: String::new(),
            thickness: None,
            grain: None,
            may_rotate: true,
            may_mirror: true,
            priority: 0,
            order: String::new(),
            drawing: String::new(),
            phase: String::new(),
            revision: String::new(),
            profile: String::new(),
            code: String::new(),
            extra: Vec::new(),
        }
    }
}

/// The part's fields by name, in the order they are written and shown.
pub const FIELDS: [&str; 14] = [
    "mark",
    "material",
    "grade",
    "thickness",
    "grain",
    "mayRotate",
    "mayMirror",
    "priority",
    "order",
    "drawing",
    "phase",
    "revision",
    "profile",
    "code",
];

/// The name of a field, whatever its case.
pub fn field_name(name: &str) -> Option<&'static str> {
    FIELDS.into_iter().find(|f| f.eq_ignore_ascii_case(name.trim()))
}

impl Part {
    /// A field's value; `None` for one it doesn't have, or that has no value.
    pub fn get(&self, name: &str) -> Option<Field> {
        let text = |v: &str| (!v.is_empty()).then(|| Field::Text(v.to_string()));
        match name {
            "mark" => text(&self.mark),
            "material" => text(&self.material),
            "grade" => text(&self.grade),
            "thickness" => self.thickness.map(Field::Real),
            "grain" => self.grain.map(Field::Real),
            "mayRotate" => Some(Field::Flag(self.may_rotate)),
            "mayMirror" => Some(Field::Flag(self.may_mirror)),
            "priority" => Some(Field::Whole(self.priority)),
            "order" => text(&self.order),
            "drawing" => text(&self.drawing),
            "phase" => text(&self.phase),
            "revision" => text(&self.revision),
            "profile" => text(&self.profile),
            "code" => text(&self.code),
            _ => None,
        }
    }

    /// Set a field, `None` to clear it. A value that is not what the field holds is an error, and
    /// nothing changes.
    pub fn set(&mut self, name: &str, value: Option<Field>) -> Result<(), String> {
        let field = field_name(name).ok_or_else(|| format!("`{name}` is not a part field (the fields are {})", FIELDS.join(", ")))?;
        let wrong = |what: &str| format!("`{field}` must be {what}");
        let real = |v: Option<Field>| match v {
            None => Ok(None),
            Some(Field::Real(x)) => Ok(Some(x)),
            #[allow(clippy::cast_precision_loss)]
            Some(Field::Whole(n)) if n.unsigned_abs() <= MAX_COUNT.unsigned_abs() => Ok(Some(n as f64)),
            Some(_) => Err(wrong("a number")),
        };
        match field {
            "thickness" => {
                let t = real(value)?;
                if t.is_some_and(|t| !(t.is_finite() && t > 0.0 && t <= MAX_THICKNESS)) {
                    return Err(wrong("more than 0 and at most 10000 mm"));
                }
                self.thickness = t;
            }
            "grain" => {
                let g = real(value)?;
                if g.is_some_and(|g| !(g.is_finite() && g.abs() <= 360.0)) {
                    return Err(wrong("an angle in degrees, -360 to 360"));
                }
                self.grain = g;
            }
            "mayRotate" | "mayMirror" => {
                let v = match value {
                    None => true,
                    Some(Field::Flag(b)) => b,
                    Some(_) => return Err(wrong("true or false")),
                };
                if field == "mayRotate" { self.may_rotate = v } else { self.may_mirror = v }
            }
            "priority" => {
                self.priority = match value {
                    None => 0,
                    Some(Field::Whole(n)) if n.unsigned_abs() <= MAX_COUNT.unsigned_abs() => n,
                    Some(_) => return Err(wrong("a whole number, -1000000 to 1000000")),
                }
            }
            _ => {
                let v = match value {
                    None => String::new(),
                    Some(Field::Text(t)) => clean_text(&t).map_err(|e| format!("`{field}` {e}"))?,
                    Some(_) => return Err(wrong("text")),
                };
                if field == "mark" && v.is_empty() {
                    return Err("a part needs a mark".into());
                }
                match field {
                    "mark" => self.mark = v,
                    "material" => self.material = v,
                    "grade" => self.grade = v,
                    "order" => self.order = v,
                    "drawing" => self.drawing = v,
                    "phase" => self.phase = v,
                    "revision" => self.revision = v,
                    "profile" => self.profile = v,
                    _ => self.code = v,
                }
            }
        }
        Ok(())
    }

    /// The part as its XRECORD's groups.
    pub fn encode(&self) -> Vec<Group> {
        let mut out = vec![Group::new(1, format!("{PART_FORM} {VERSION}"))];
        for f in FIELDS {
            if let Some(v) = self.get(f) {
                push(&mut out, f, &v);
            }
        }
        for (name, v) in &self.extra {
            push(&mut out, name, v);
        }
        out
    }

    /// The part an XRECORD's groups hold.
    pub fn decode(groups: &[Group]) -> Found<Part> {
        let fields = match open(groups, PART_FORM) {
            Found::Read(f) => f,
            Found::Newer(v) => return Found::Newer(v),
            Found::Damaged(e) => return Found::Damaged(e),
        };
        let mut part = Part::default();
        for (name, value) in fields {
            if FIELDS.contains(&name.as_str()) {
                if let Err(e) = part.set(&name, Some(value)) {
                    return Found::Damaged(e);
                }
            } else {
                part.extra.push((name, value));
            }
        }
        if part.mark.is_empty() { Found::Damaged("the part has no mark".into()) } else { Found::Read(part) }
    }
}

/// What belongs to one placed copy of a part.
#[derive(Clone, Debug, PartialEq)]
pub struct PartCopy {
    /// How many to make, in a drawing of parts.
    pub quantity: i64,
    /// The sheet it is nested on, in a nest.
    pub sheet: Option<i64>,
    /// Fields a later version added, in the order read.
    pub extra: Vec<(String, Field)>,
}

impl Default for PartCopy {
    fn default() -> PartCopy {
        PartCopy { quantity: 1, sheet: None, extra: Vec::new() }
    }
}

impl PartCopy {
    /// Set how many to make: a whole number from 1.
    pub fn set_quantity(&mut self, n: i64) -> Result<(), String> {
        if !(1..=MAX_COUNT).contains(&n) {
            return Err(format!("the quantity must be a whole number from 1 to {MAX_COUNT}"));
        }
        self.quantity = n;
        Ok(())
    }

    pub fn encode(&self) -> Vec<Group> {
        let mut out = vec![Group::new(1, format!("{COPY_FORM} {VERSION}"))];
        push(&mut out, "quantity", &Field::Whole(self.quantity));
        if let Some(s) = self.sheet {
            push(&mut out, "sheet", &Field::Whole(s));
        }
        for (name, v) in &self.extra {
            push(&mut out, name, v);
        }
        out
    }

    pub fn decode(groups: &[Group]) -> Found<PartCopy> {
        let fields = match open(groups, COPY_FORM) {
            Found::Read(f) => f,
            Found::Newer(v) => return Found::Newer(v),
            Found::Damaged(e) => return Found::Damaged(e),
        };
        let mut copy = PartCopy::default();
        for (name, value) in fields {
            match (name.as_str(), value) {
                ("quantity", Field::Whole(n)) => {
                    if let Err(e) = copy.set_quantity(n) {
                        return Found::Damaged(e);
                    }
                }
                ("sheet", Field::Whole(n)) if (0..=MAX_COUNT).contains(&n) => copy.sheet = Some(n),
                ("quantity" | "sheet", _) => return Found::Damaged(format!("`{name}` is not a whole number it can be")),
                (_, value) => copy.extra.push((name, value)),
            }
        }
        Found::Read(copy)
    }
}

/// The xdata groups that tag an object with its part's mark, the application's name (1001) first.
pub fn tag(mark: &str) -> Vec<Group> {
    let mark: String = mark.chars().filter(|c| !c.is_control()).take(MAX_TEXT).collect();
    vec![Group::new(1001, TAG_APP), Group::new(1000, format!("{TAG_FORM} {VERSION}")), Group::new(1000, mark)]
}

/// The mark an object's xdata tags it with. A newer version's tag still starts with its form and
/// the mark, so it is read too.
pub fn tagged(xdata: &[Group]) -> Option<String> {
    let at = xdata.iter().position(|g| g.code == 1001 && g.value.trim().eq_ignore_ascii_case(TAG_APP))?;
    let mut own = xdata.get(at.saturating_add(1)..)?.iter().take_while(|g| g.code != 1001);
    version(own.next().filter(|g| g.code == 1000)?.value.trim(), TAG_FORM)?;
    let mark = &own.next().filter(|g| g.code == 1000)?.value;
    clean_text(mark).ok().filter(|m| !m.is_empty())
}

/// `xdata` without the mark tag; the groups of other applications as they are.
pub fn untagged(xdata: &[Group]) -> Vec<Group> {
    let mut own = false;
    xdata
        .iter()
        .filter(|g| {
            if g.code == 1001 {
                own = g.value.trim().eq_ignore_ascii_case(TAG_APP);
            }
            !own
        })
        .cloned()
        .collect()
}

/// Text a field can hold: one line of at most [`MAX_TEXT`] characters, without spaces around it.
pub fn clean_text(t: &str) -> Result<String, String> {
    let t = t.trim();
    if t.chars().any(char::is_control) {
        return Err("must be one line, without control characters".into());
    }
    if t.chars().count() > MAX_TEXT {
        return Err(format!("must be at most {MAX_TEXT} characters"));
    }
    Ok(t.to_string())
}

/// The version in a form line such as `DEV part 1`.
fn version(line: &str, form: &str) -> Option<u32> {
    line.strip_prefix(form)?.strip_prefix(' ')?.parse().ok().filter(|v| *v > 0)
}

fn push(out: &mut Vec<Group>, name: &str, v: &Field) {
    out.push(Group::new(3, name));
    out.push(match v {
        Field::Text(t) => Group::new(1, t.clone()),
        Field::Real(x) => Group::new(40, format!("{x:?}")),
        Field::Whole(n) => Group::new(90, n.to_string()),
        Field::Flag(b) => Group::new(290, if *b { "1" } else { "0" }),
    });
}

/// A record's fields after its form line, which must be `form` in a version this crate reads.
fn open(groups: &[Group], form: &str) -> Found<Vec<(String, Field)>> {
    let bad = |e: &str| Found::Damaged(e.to_string());
    let Some((first, rest)) = groups.split_first() else { return bad("the record is empty") };
    let Some(v) = (first.code == 1).then(|| version(first.value.trim(), form)).flatten() else {
        return bad("the record does not say what it is");
    };
    if v > VERSION {
        return Found::Newer(v);
    }
    if rest.len() > MAX_FIELDS.saturating_mul(2) {
        return bad("the record has too many fields");
    }
    let mut out: Vec<(String, Field)> = Vec::new();
    let mut it = rest.iter();
    while let Some(name) = it.next() {
        if name.code != 3 || name.value.is_empty() || name.value.chars().count() > MAX_TEXT || name.value.chars().any(char::is_control) {
            return bad("a field has no name");
        }
        if out.iter().any(|(n, _)| *n == name.value) {
            return bad("a field is there twice");
        }
        let Some(value) = it.next() else { return bad("a field has no value") };
        let t = value.value.trim();
        let field = match value.code {
            1 => clean_text(&value.value).ok().map(Field::Text),
            40 => t.parse::<f64>().ok().filter(|x| x.is_finite()).map(Field::Real),
            90 => t.parse::<i32>().ok().map(|n| Field::Whole(n.into())),
            290 => match t {
                "0" => Some(Field::Flag(false)),
                "1" => Some(Field::Flag(true)),
                _ => None,
            },
            _ => None,
        };
        let Some(field) = field else { return bad(&format!("`{}` has a value that can't be read", name.value)) };
        out.push((name.value.clone(), field));
    }
    Found::Read(out)
}

#[cfg(test)]
mod tests;
