//! Fields: text that shows a value worked out from the drawing (its file name, the date, a
//! system variable, an object's area) and can be brought up to date (FIELD, UPDATEFIELD).
//!
//! A field is written in text as a field code, `%<\AcVar Date \f "d/M/yyyy">%` or
//! `%<\AcObjProp Object(%<\_ObjId 2A>%).Area \f "%pr2">%`. The text keeps the values, so every
//! program shows it; the codes are kept in the object's extended data under [`APP`], and
//! UPDATEFIELD works the values out again from them.
//!
//! Codes DraftCraft understands:
//! - `\AcVar NAME`: a named field of [`FIELDS`] (Date, Filename, Author…) or any system variable.
//! - `\AcObjProp Object(%<\_ObjId HANDLE>%).PROPERTY`: a property of the object with that handle
//!   (hex): Area, Length, Perimeter, Radius, Diameter, Circumference, Layer, Linetype, Color,
//!   Handle, Name (a block reference's block), Contents (text), Rotation.
//!
//! Formats (`\f "…"`): dates take a picture of `d dd ddd dddd M MM MMM MMMM yy yyyy h hh H HH m
//! mm s ss tt`; text takes `%tc1` (UPPERCASE), `%tc2` (lowercase), `%tc3` (First capital) or
//! `%tc4` (Title Case); numbers take `%luN` (the units as LUNITS numbers them) and `%prN` (the
//! decimal places); file names take `name`, `nameext` or `path`. A value that cannot be worked out
//! shows as `####`, an empty one as `----`.

use draftcraft_doc::{Common, Entity, EntityKind, RawTag};
use serde_json::Value;

use crate::Session;

/// Registered application of the extended data that keeps an object's field codes.
pub const APP: &str = "DRAFTCRAFT_FIELD";
/// Shown for a field whose value cannot be worked out (a deleted object, an unknown name).
pub const INVALID: &str = "####";
/// Shown for a field whose value is empty (a drawing property nobody filled in).
pub const EMPTY: &str = "----";

/// Most fields one text may hold, and how deep they nest.
const MAX_FIELDS: usize = 256;
const MAX_DEPTH: usize = 4;
/// Longest text kept as field codes.
const MAX_TEMPLATE: usize = 64 * 1024;
/// Longest string in one extended-data group (DXF caps them at 255 bytes).
const CHUNK: usize = 250;

/// The categories of the Field dialog.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Category {
    DateTime,
    Document,
    Objects,
    Other,
    Plot,
}

impl Category {
    pub const ALL: [Category; 5] = [Category::DateTime, Category::Document, Category::Objects, Category::Other, Category::Plot];

    pub fn label(self) -> &'static str {
        match self {
            Category::DateTime => "Date & Time",
            Category::Document => "Document",
            Category::Objects => "Objects",
            Category::Other => "Other",
            Category::Plot => "Plot",
        }
    }
}

/// What a field's value is, which decides its formats.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Date,
    Text,
    FileName,
    Number,
}

/// A named field of the Field dialog.
#[derive(Clone, Copy, Debug)]
pub struct FieldDef {
    pub name: &'static str,
    pub category: Category,
    pub kind: Kind,
}

const fn def(name: &'static str, category: Category, kind: Kind) -> FieldDef {
    FieldDef { name, category, kind }
}

/// The named fields, in the order the Field dialog lists them.
pub const FIELDS: &[FieldDef] = &[
    def("CreateDate", Category::DateTime, Kind::Date),
    def("Date", Category::DateTime, Kind::Date),
    def("SaveDate", Category::DateTime, Kind::Date),
    def("Author", Category::Document, Kind::Text),
    def("Comments", Category::Document, Kind::Text),
    def("Filename", Category::Document, Kind::FileName),
    def("HyperlinkBase", Category::Document, Kind::Text),
    def("Keywords", Category::Document, Kind::Text),
    def("LastSavedBy", Category::Document, Kind::Text),
    def("Subject", Category::Document, Kind::Text),
    def("Title", Category::Document, Kind::Text),
    def("Object", Category::Objects, Kind::Text),
    def("SystemVariable", Category::Other, Kind::Text),
    def("DeviceName", Category::Plot, Kind::Text),
    def("Login", Category::Plot, Kind::Text),
    def("PageSetupName", Category::Plot, Kind::Text),
    def("PaperSize", Category::Plot, Kind::Text),
    def("PlotOrientation", Category::Plot, Kind::Text),
    def("PlotScale", Category::Plot, Kind::Text),
    def("PlotStyleTable", Category::Plot, Kind::Text),
];

/// The object properties a field can show, with the kind of value each is.
pub const OBJECT_PROPERTIES: &[(&str, Kind)] = &[
    ("Area", Kind::Number),
    ("Circumference", Kind::Number),
    ("Color", Kind::Text),
    ("Contents", Kind::Text),
    ("Diameter", Kind::Number),
    ("Handle", Kind::Text),
    ("Layer", Kind::Text),
    ("Length", Kind::Number),
    ("Linetype", Kind::Text),
    ("Name", Kind::Text),
    ("Perimeter", Kind::Number),
    ("Radius", Kind::Number),
    ("Rotation", Kind::Number),
];

/// The formats offered for a kind of value: (label, format code). The first is the default.
pub fn formats(kind: Kind) -> &'static [(&'static str, &'static str)] {
    match kind {
        Kind::Date => &[
            ("d/M/yyyy", "d/M/yyyy"),
            ("M/d/yyyy", "M/d/yyyy"),
            ("yyyy-MM-dd", "yyyy-MM-dd"),
            ("dd/MM/yy", "dd/MM/yy"),
            ("dddd, MMMM d, yyyy", "dddd, MMMM d, yyyy"),
            ("d MMMM yyyy", "d MMMM yyyy"),
            ("MMM d, yyyy", "MMM d, yyyy"),
            ("h:mm tt", "h:mm tt"),
            ("HH:mm:ss", "HH:mm:ss"),
            ("yyyy-MM-dd HH:mm", "yyyy-MM-dd HH:mm"),
        ],
        Kind::Text => &[("(none)", ""), ("Uppercase", "%tc1"), ("Lowercase", "%tc2"), ("First capital", "%tc3"), ("Title case", "%tc4")],
        Kind::FileName => &[("Name and extension", "nameext"), ("Name only", "name"), ("Full path", "path")],
        Kind::Number => &[
            ("Current units", ""),
            ("Decimal, 0 places", "%lu2%pr0"),
            ("Decimal, 1 place", "%lu2%pr1"),
            ("Decimal, 2 places", "%lu2%pr2"),
            ("Decimal, 3 places", "%lu2%pr3"),
            ("Decimal, 4 places", "%lu2%pr4"),
            ("Architectural", "%lu4"),
            ("Engineering", "%lu3"),
            ("Fractional", "%lu5"),
            ("Scientific", "%lu1"),
        ],
    }
}

/// The named field called `name` (any case).
pub fn field_named(name: &str) -> Option<&'static FieldDef> {
    FIELDS.iter().find(|f| f.name.eq_ignore_ascii_case(name.trim()))
}

/// The field code of a named field or system variable with a format (`""`: none).
pub fn var_code(name: &str, format: &str) -> String {
    with_format(format!("%<\\AcVar {}>%", name.trim()), format)
}

/// The field code of an object's property with a format (`""`: none).
pub fn object_code(handle: draftcraft_doc::Handle, property: &str, format: &str) -> String {
    with_format(format!("%<\\AcObjProp Object(%<\\_ObjId {}>%).{}>%", handle.hex(), property.trim()), format)
}

fn with_format(code: String, format: &str) -> String {
    let f = format.replace('"', "");
    if f.is_empty() {
        return code;
    }
    match code.strip_suffix(">%") {
        Some(head) => format!("{head} \\f \"{f}\">%"),
        None => code,
    }
}

/// Whether `text` holds a field code.
pub fn has_codes(text: &str) -> bool {
    text.contains("%<\\")
}

/// The spans (byte ranges, delimiters included) of the outermost field codes of `text`.
fn spans(text: &str) -> Vec<(usize, usize)> {
    let b = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    let mut start = None;
    let mut depth = 0usize;
    while i + 1 < b.len() && out.len() < MAX_FIELDS {
        let pair = (b.get(i).copied(), b.get(i + 1).copied());
        if pair == (Some(b'%'), Some(b'<')) {
            if depth == 0 {
                start = Some(i);
            }
            depth = depth.saturating_add(1);
            i += 2;
        } else if pair == (Some(b'>'), Some(b'%')) && depth > 0 {
            depth -= 1;
            i += 2;
            if depth == 0
                && let Some(s) = start.take()
            {
                out.push((s, i));
            }
        } else {
            i += 1;
        }
    }
    out
}

/// `text` with every field code replaced by its value. `mtext`: the value is escaped for
/// multiline text contents (and codes written with escaped backslashes are read).
/// MTEXT contents escape every backslash (`\\`), the in-place editor's included, so a field code
/// typed or inserted there reads `%<\\AcVar Date \\f "d/M/yyyy">%`. Inside each code, undo that
/// escape (the whole code, its format switch included); the rest of the text is left as it is.
fn unescape_codes(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    for (a, b) in spans(text) {
        out.push_str(text.get(at..a).unwrap_or_default());
        out.push_str(&text.get(a..b).unwrap_or_default().replace("\\\\", "\\"));
        at = b;
    }
    out.push_str(text.get(at..).unwrap_or_default());
    out
}

pub fn evaluate(s: &Session, text: &str, mtext: bool) -> String {
    let src = if mtext { unescape_codes(text) } else { text.to_string() };
    let mut out = String::with_capacity(src.len());
    let mut at = 0;
    for (a, b) in spans(&src) {
        out.push_str(src.get(at..a).unwrap_or_default());
        let value = src.get(a..b).and_then(|code| value_of(s, code, 0)).unwrap_or_else(|| INVALID.to_string());
        let value = if value.is_empty() { EMPTY.to_string() } else { value };
        if mtext {
            for c in value.chars() {
                match c {
                    '\\' | '{' | '}' => {
                        out.push('\\');
                        out.push(c);
                    }
                    '\n' => out.push_str("\\P"),
                    _ => out.push(c),
                }
            }
        } else {
            out.push_str(&value.replace('\n', " "));
        }
        at = b;
    }
    out.push_str(src.get(at..).unwrap_or_default());
    out
}

/// The value of one field code (`%<…>%`); `None` when it cannot be worked out.
pub fn value_of(s: &Session, code: &str, depth: usize) -> Option<String> {
    if depth > MAX_DEPTH {
        return None;
    }
    let inner = code.trim().strip_prefix("%<")?.strip_suffix(">%")?.trim();
    let (body, format) = split_format(inner);
    if let Some(rest) = body.strip_prefix("\\AcVar") {
        let name = rest.trim();
        // `\AcVar.17.0 Name` in newer files: the version is not part of the name.
        let name = name.strip_prefix('.').map_or(name, |n| n.split_once(' ').map_or("", |(_, b)| b).trim());
        return var_value(s, name, format);
    }
    if let Some(rest) = body.strip_prefix("\\AcObjProp") {
        let rest = rest.trim().strip_prefix('.').map_or(rest.trim(), |r| r.split_once(' ').map_or("", |(_, b)| b).trim());
        let rest = rest.strip_prefix("Object(")?;
        let close = rest.rfind(")")?;
        let id = rest.get(..close)?.trim();
        let prop = rest.get(close + 1..)?.trim().strip_prefix('.')?.trim();
        let id = id.strip_prefix("%<")?.strip_suffix(">%")?.trim().strip_prefix("\\_ObjId")?.trim();
        let h = draftcraft_doc::Handle::parse_hex(id)?;
        return object_value(s, h, prop, format);
    }
    None
}

/// `body \f "format"` → (body, format).
fn split_format(inner: &str) -> (&str, &str) {
    match inner.rfind("\\f") {
        Some(i) => {
            let body = inner.get(..i).unwrap_or(inner).trim();
            let f = inner.get(i + 2..).unwrap_or_default().trim();
            (body, f.trim_matches('"'))
        }
        None => (inner, ""),
    }
}

fn header_text(s: &Session, name: &str) -> String {
    s.doc().map(|d| d.header.str(name, "")).unwrap_or_default()
}

fn var_value(s: &Session, name: &str, format: &str) -> Option<String> {
    let d = s.doc().ok()?;
    match field_named(name).map(|f| f.name) {
        Some("Date") => Some(format_date(chrono::Local::now().naive_local(), format)),
        Some("CreateDate") => julian(d.header.f64("TDCREATE", 0.0)).map(|t| format_date(t, format)).or(Some(String::new())),
        Some("SaveDate") => julian(d.header.f64("TDUPDATE", 0.0)).map(|t| format_date(t, format)).or(Some(String::new())),
        Some("Filename") => {
            let st = s.state().ok()?;
            let path = st.path.clone().unwrap_or_else(|| st.title.clone());
            let file = std::path::Path::new(&path);
            Some(match format {
                "path" => path.clone(),
                "name" => file.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
                _ => file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            })
        }
        Some("LastSavedBy") => Some(text_format(&header_text(s, "LASTSAVEDBY"), format)),
        Some("HyperlinkBase") => Some(text_format(&header_text(s, "HYPERLINKBASE"), format)),
        Some(n @ ("Author" | "Comments" | "Keywords" | "Subject" | "Title")) => {
            Some(text_format(&header_text(s, &format!("DWGPROPS_{}", n.to_ascii_uppercase())), format))
        }
        Some("Login") => {
            let who = std::env::var("USER").or_else(|_| std::env::var("USERNAME")).unwrap_or_default();
            Some(text_format(&who, format))
        }
        Some(n @ ("DeviceName" | "PageSetupName" | "PaperSize" | "PlotOrientation" | "PlotScale" | "PlotStyleTable")) => {
            let space = s.space();
            let name = space.layout().unwrap_or("Model");
            let page = d.layout(name).map(|l| l.page.clone()).unwrap_or_default();
            let v = match n {
                "DeviceName" => page.device,
                "PageSetupName" => name.to_string(),
                "PaperSize" => page.paper,
                "PlotOrientation" => if page.landscape { "Landscape" } else { "Portrait" }.to_string(),
                "PlotScale" if page.scale_to_fit => "Scaled to Fit".to_string(),
                "PlotScale" => format!("1:{}", crate::units::fixed(if page.scale > 0.0 { 1.0 / page.scale } else { 1.0 }, 4)),
                _ => page.plot_style_table,
            };
            Some(text_format(&v, format))
        }
        // Object and SystemVariable are the dialog's names for the other kinds of code.
        Some(_) => None,
        None => {
            let v = crate::sysvars::get(s, name)?;
            let text = match v {
                Value::String(t) => t,
                Value::Null => return None,
                other => other.to_string(),
            };
            Some(text_format(&text, format))
        }
    }
}

/// A Julian date (TDCREATE, TDUPDATE) as a date and time; `None` for none.
fn julian(jd: f64) -> Option<chrono::NaiveDateTime> {
    if !jd.is_finite() || !(1_721_426.0..=5_373_484.0).contains(&jd) {
        return None;
    }
    let days = jd - 2_440_587.5;
    let secs = (days * 86_400.0).round();
    if !secs.is_finite() || secs.abs() > 1e14 {
        return None;
    }
    chrono::DateTime::from_timestamp(secs as i64, 0).map(|t| t.naive_utc())
}

/// A date with a format picture (see the module documentation); empty: `d/M/yyyy`.
pub fn format_date(t: chrono::NaiveDateTime, picture: &str) -> String {
    use chrono::{Datelike, Timelike};
    let picture = if picture.is_empty() { "d/M/yyyy" } else { picture };
    let chars: Vec<char> = picture.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while let Some(&c) = chars.get(i) {
        let mut n = 1;
        while chars.get(i + n) == Some(&c) {
            n += 1;
        }
        let hour12 = if t.hour().is_multiple_of(12) { 12 } else { t.hour() % 12 };
        let piece = match (c, n) {
            ('d', 1) => t.day().to_string(),
            ('d', 2) => format!("{:02}", t.day()),
            ('d', 3) => t.format("%a").to_string(),
            ('d', _) => t.format("%A").to_string(),
            ('M', 1) => t.month().to_string(),
            ('M', 2) => format!("{:02}", t.month()),
            ('M', 3) => t.format("%b").to_string(),
            ('M', _) => t.format("%B").to_string(),
            ('y', 1 | 2) => format!("{:02}", t.year().rem_euclid(100)),
            ('y', _) => format!("{:04}", t.year()),
            ('h', 1) => hour12.to_string(),
            ('h', _) => format!("{hour12:02}"),
            ('H', 1) => t.hour().to_string(),
            ('H', _) => format!("{:02}", t.hour()),
            ('m', 1) => t.minute().to_string(),
            ('m', _) => format!("{:02}", t.minute()),
            ('s', 1) => t.second().to_string(),
            ('s', _) => format!("{:02}", t.second()),
            ('t', 1) => if t.hour() < 12 { "A" } else { "P" }.to_string(),
            ('t', _) => if t.hour() < 12 { "AM" } else { "PM" }.to_string(),
            _ => std::iter::repeat_n(c, n).collect(),
        };
        out.push_str(&piece);
        i += n;
    }
    out
}

/// Text with a case format (`%tc1`…`%tc4`).
fn text_format(v: &str, format: &str) -> String {
    match format {
        "%tc1" => v.to_uppercase(),
        "%tc2" => v.to_lowercase(),
        "%tc3" => {
            let mut c = v.chars();
            c.next().map(|f| f.to_uppercase().chain(c.as_str().to_lowercase().chars()).collect()).unwrap_or_default()
        }
        "%tc4" => v
            .split(' ')
            .map(|w| {
                let mut c = w.chars();
                c.next().map(|f| f.to_uppercase().chain(c.as_str().to_lowercase().chars()).collect::<String>()).unwrap_or_default()
            })
            .collect::<Vec<_>>()
            .join(" "),
        _ => v.to_string(),
    }
}

/// The number after `key` in a format (`%pr3` → 3).
fn format_number(format: &str, key: &str) -> Option<i64> {
    let at = format.find(key)? + key.len();
    let digits: String = format.get(at..)?.chars().take_while(char::is_ascii_digit).take(2).collect();
    digits.parse().ok()
}

fn number_format(s: &Session, v: f64, format: &str, area: bool) -> String {
    let d = s.doc().ok();
    let lunits = format_number(format, "%lu").unwrap_or_else(|| d.map_or(2, |d| d.header.i64("LUNITS", 2))).clamp(1, 5);
    let prec = format_number(format, "%pr").unwrap_or_else(|| d.map_or(4, |d| d.header.i64("LUPREC", 4))).clamp(0, 8);
    if area || lunits == 2 {
        // An area in architectural feet and inches has no meaning: areas are decimal numbers.
        crate::units::fixed(v, usize::try_from(prec).unwrap_or(4))
    } else {
        crate::units::format_distance(v, lunits, prec)
    }
}

fn object_value(s: &Session, h: draftcraft_doc::Handle, prop: &str, format: &str) -> Option<String> {
    let d = s.doc().ok()?;
    let e = d.entity(h)?;
    let p = prop.to_ascii_lowercase();
    let num = |v: f64| Some(number_format(s, v, format, false));
    match p.as_str() {
        "area" => {
            let (a, _) = crate::cmd::object_area_of(s, h).ok()?;
            Some(number_format(s, a, format, true))
        }
        "perimeter" => num(crate::cmd::object_area_of(s, h).ok()?.1),
        "length" => match &e.kind {
            EntityKind::Circle(c) => num(c.radius * draftcraft_geom::TAU),
            k => num(crate::cmd::curves::Chain::of(k)?.len()),
        },
        "radius" | "diameter" | "circumference" => {
            let r = match &e.kind {
                EntityKind::Circle(c) => c.radius,
                EntityKind::Arc(a) => a.radius,
                _ => return None,
            };
            num(match p.as_str() {
                "radius" => r,
                "diameter" => 2.0 * r,
                _ => r * draftcraft_geom::TAU,
            })
        }
        "rotation" => {
            let a = match &e.kind {
                EntityKind::Text(t) => t.rotation,
                EntityKind::MText(t) => t.rotation,
                EntityKind::Insert(i) => i.rotation,
                _ => return None,
            };
            Some(crate::units::format_angle(a, d.header.i64("AUNITS", 0), d.header.i64("AUPREC", 0)))
        }
        "layer" => Some(text_format(&e.common.layer, format)),
        "linetype" => Some(text_format(&e.common.linetype, format)),
        "color" => Some(text_format(&e.common.color.name(), format)),
        "handle" => Some(h.hex()),
        "name" => match &e.kind {
            EntityKind::Insert(i) => Some(text_format(&i.block, format)),
            _ => None,
        },
        "contents" | "textstring" => match &e.kind {
            EntityKind::Text(t) => Some(text_format(&t.value, format)),
            EntityKind::MText(t) => Some(text_format(crate::mtext_edit::Formatted::from_contents(&t.contents).text(), format)),
            _ => None,
        },
        _ => None,
    }
}

/// The field codes kept on an object, if it has any.
pub fn template_of(c: &Common) -> Option<String> {
    let at = c.xdata.iter().position(|t| t.code == 1001 && t.value.trim().eq_ignore_ascii_case(APP))?;
    let s: String = c.xdata.iter().skip(at + 1).take_while(|t| t.code != 1001).filter(|t| t.code == 1000).map(|t| t.value.as_str()).collect();
    (!s.is_empty()).then_some(s)
}

/// Keep `template` as the object's field codes (`None`: it has none).
pub fn set_template(c: &mut Common, template: Option<&str>) {
    if let Some(at) = c.xdata.iter().position(|t| t.code == 1001 && t.value.trim().eq_ignore_ascii_case(APP)) {
        let end = c.xdata.iter().skip(at + 1).position(|t| t.code == 1001).map_or(c.xdata.len(), |n| at + 1 + n);
        c.xdata.drain(at..end);
    }
    let Some(t) = template.filter(|t| !t.is_empty() && t.len() <= MAX_TEMPLATE) else { return };
    c.xdata.push(RawTag { code: 1001, value: APP.to_string() });
    let mut piece = String::new();
    for ch in t.chars() {
        if piece.len() + ch.len_utf8() > CHUNK {
            c.xdata.push(RawTag { code: 1000, value: std::mem::take(&mut piece) });
        }
        piece.push(ch);
    }
    if !piece.is_empty() {
        c.xdata.push(RawTag { code: 1000, value: piece });
    }
}

/// The text of a kind that can hold fields, and whether it is multiline text.
fn text_of(k: &EntityKind) -> Option<(&str, bool)> {
    match k {
        EntityKind::Text(t) => Some((&t.value, false)),
        EntityKind::MText(t) => Some((&t.contents, true)),
        EntityKind::MLeader(m) => m.text.as_ref().map(|t| (t.contents.as_str(), true)),
        _ => None,
    }
}

fn set_text_of(k: &mut EntityKind, v: String) {
    match k {
        EntityKind::Text(t) => t.value = v,
        EntityKind::MText(t) => t.contents = v,
        EntityKind::MLeader(m) => {
            if let Some(t) = m.text.as_mut() {
                t.contents = v;
            }
        }
        _ => {}
    }
}

/// When the text of `kind` holds field codes: keep them on `common` and put their values in the
/// text. Text without codes is left alone (and keeps no codes).
pub fn capture(s: &Session, common: &mut Common, kind: &mut EntityKind) {
    let Some((text, mtext)) = text_of(kind) else { return };
    if !has_codes(text) || text.len() > MAX_TEMPLATE {
        return;
    }
    let template = if mtext { unescape_codes(text) } else { text.to_string() };
    let value = evaluate(s, &template, mtext);
    set_template(common, Some(&template));
    set_text_of(kind, value);
}

/// The object with its fields' values worked out again; `None` when it has no fields or they
/// are up to date.
pub fn refreshed(s: &Session, e: &Entity) -> Option<EntityKind> {
    let template = template_of(&e.common)?;
    let (now, mtext) = text_of(&e.kind)?;
    let value = evaluate(s, &template, mtext);
    if value == now {
        return None;
    }
    let mut k = e.kind.clone();
    set_text_of(&mut k, value);
    Some(k)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_take_the_picture() {
        let t = chrono::NaiveDate::from_ymd_opt(2026, 3, 7).and_then(|d| d.and_hms_opt(14, 5, 9)).unwrap();
        assert_eq!(format_date(t, "d/M/yyyy"), "7/3/2026");
        assert_eq!(format_date(t, "dd/MM/yy"), "07/03/26");
        assert_eq!(format_date(t, "dddd, MMMM d, yyyy"), "Saturday, March 7, 2026");
        assert_eq!(format_date(t, "h:mm tt"), "2:05 PM");
        assert_eq!(format_date(t, "HH:mm:ss"), "14:05:09");
    }

    #[test]
    fn julian_dates_convert() {
        let t = julian(2_440_588.0).unwrap();
        assert_eq!(t.to_string(), "1970-01-01 12:00:00");
        assert!(julian(f64::NAN).is_none());
        assert!(julian(0.0).is_none());
        assert!(julian(1e300).is_none());
    }

    #[test]
    fn escaped_codes_keep_their_format() {
        // As the in-place editor writes MTEXT contents: every backslash doubled.
        let escaped = "Date: %<\\\\AcVar Date \\\\f \"yyyy\">% and C:\\\\dir";
        assert_eq!(unescape_codes(escaped), "Date: %<\\AcVar Date \\f \"yyyy\">% and C:\\\\dir", "only inside the code");
        let nested = "%<\\\\AcObjProp Object(%<\\\\_ObjId 2A>%).Area \\\\f \"%lu2\">%";
        assert_eq!(unescape_codes(nested), "%<\\AcObjProp Object(%<\\_ObjId 2A>%).Area \\f \"%lu2\">%");
        let s = Session::new();
        let year = evaluate(&s, "%<\\\\AcVar Date \\\\f \"yyyy\">%", true);
        assert_eq!(year.len(), 4, "{year}");
        assert!(year.chars().all(|c| c.is_ascii_digit()), "{year}");
    }

    #[test]
    fn spans_find_nested_codes() {
        let t = "A %<\\AcObjProp Object(%<\\_ObjId 2A>%).Area>% B %<\\AcVar Date>%";
        let s = spans(t);
        assert_eq!(s.len(), 2);
        assert_eq!(t.get(s[1].0..s[1].1), Some("%<\\AcVar Date>%"));
        // Unclosed and hostile text finds nothing and does not loop.
        assert!(spans("%<%<%<").is_empty());
        assert!(spans(">%>%").is_empty());
    }

    #[test]
    fn templates_survive_long_text_and_replace_old_ones() {
        let mut c = Common::default();
        c.xdata.push(RawTag { code: 1001, value: "OTHER".into() });
        c.xdata.push(RawTag { code: 1000, value: "kept".into() });
        let long: String = "é%<\\AcVar Date>%".repeat(40);
        set_template(&mut c, Some(&long));
        assert_eq!(template_of(&c).as_deref(), Some(long.as_str()));
        assert!(c.xdata.iter().all(|t| t.value.len() <= 255));
        set_template(&mut c, Some("%<\\AcVar Filename>%"));
        assert_eq!(template_of(&c).as_deref(), Some("%<\\AcVar Filename>%"));
        set_template(&mut c, None);
        assert_eq!(template_of(&c), None);
        assert_eq!(c.xdata.len(), 2, "the other application's data stays");
    }

    #[test]
    fn codes_are_built_with_formats() {
        assert_eq!(var_code("Date", "M/d/yyyy"), "%<\\AcVar Date \\f \"M/d/yyyy\">%");
        assert_eq!(var_code("CLAYER", ""), "%<\\AcVar CLAYER>%");
        let h = draftcraft_doc::Handle(0x2A);
        assert_eq!(object_code(h, "Area", "%lu2%pr2"), "%<\\AcObjProp Object(%<\\_ObjId 2A>%).Area \\f \"%lu2%pr2\">%");
    }
}
