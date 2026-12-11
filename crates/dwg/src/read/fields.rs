//! Fields (FIELD, §20.4.76) and the drawing's list of them (FIELDLIST, §20.4.77), to and from
//! the DXF groups the model keeps them as ([`Groups`]).
//!
//! A field is the evaluator and code of a field in a text, its child fields and the objects it
//! names, how and when it is evaluated, its data (named values) and its value. DXF gives the
//! data before the value, marks the value with `7 ACFD_FIELD_VALUE` and ends each value from 2007
//! with `304 ACVALUE_END`; the DWG record gives the value first. Long texts are split into DXF
//! chunks of 255 characters (the field code into `2` and `3`, the value text into `301` and `9`).

use super::streams::Streams;
use super::styles::{Cur, tz};
use super::version::DwgVersion as V;
use crate::compose::ObjW;
use crate::read::error::{Error, Result};
use crate::read::model::{Groups, Handle, XrValue};

/// Most child fields, objects, data items and list entries read from one record.
const MAX_ITEMS: u32 = 100_000;
/// Longest binary value read (a date takes 8 bytes).
const MAX_BYTES: u32 = 1 << 20;
/// The longest DXF text group: longer texts go on in further groups.
const CHUNK: usize = 255;

/// Value data types (§20.4.99).
const UNKNOWN: u32 = 0;
const LONG: u32 = 1;
const DOUBLE: u32 = 2;
const STRING: u32 = 4;
const DATE: u32 = 8;
const OBJECT_ID: u32 = 64;
const GENERAL: u32 = 512;

/// A value's data, by its type.
#[derive(Clone, Debug, PartialEq)]
enum Data {
    /// No data: the type is "general" with no bytes (flag 1).
    None,
    /// Unknown and long values: DXF 91.
    Long(i32),
    /// DXF 140.
    Double(f64),
    /// DXF 1.
    Text(String),
    /// Dates and general values: their size (DXF 92) and bytes (DXF 310).
    Bytes(Vec<u8>),
    /// DXF 330.
    Object(Handle),
}

/// A value (§20.4.99): from 2007 its flags, then its type and data, then (from 2007) its unit
/// type, format and text.
#[derive(Clone, Debug, PartialEq)]
struct Value {
    flags: u32,
    kind: u32,
    data: Data,
    unit: u32,
    format: String,
    text: String,
}

#[derive(Clone, Debug, PartialEq)]
struct Field {
    evaluator: String,
    code: String,
    children: Vec<Handle>,
    objects: Vec<Handle>,
    /// The format, a field's own until 2004; later the value's.
    format: Option<String>,
    evaluation: u32,
    filing: u32,
    state: u32,
    status: u32,
    error_code: u32,
    error: String,
    data: Vec<(String, Value)>,
    value: Value,
    text: String,
    length: u32,
}

fn count(n: u32, what: &str) -> Result<usize> {
    if n > MAX_ITEMS {
        return Err(Error::format(format!("FIELD: {n} {what}")));
    }
    Ok(n as usize)
}

fn read_value(s: &mut Streams, own: u64) -> Result<Value> {
    let flags = if s.ver >= V::R2007 { s.dat.bl()? } else { 0 };
    let kind = s.dat.bl()?;
    let data = if flags & 1 != 0 {
        Data::None
    } else {
        match kind {
            UNKNOWN | LONG => Data::Long(s.dat.bl()? as i32),
            DOUBLE => Data::Double(s.dat.bd()?),
            // From 2007 a text is its bytes, UTF-16 ending with a zero, like a general value.
            STRING if s.ver >= V::R2007 => Data::Text(utf16(&read_bytes(s)?)?),
            STRING => Data::Text(s.tv()?),
            DATE | GENERAL => Data::Bytes(read_bytes(s)?),
            OBJECT_ID => Data::Object(Handle(s.h_abs(own)?)),
            k => return Err(Error::unsupported(format!("FIELD: a value of type {k}"))),
        }
    };
    let (unit, format, text) = if s.ver >= V::R2007 { (s.dat.bl()?, s.tv()?, s.tv()?) } else { (0, String::new(), String::new()) };
    Ok(Value { flags, kind, data, unit, format, text })
}

/// A byte count and that many bytes.
fn read_bytes(s: &mut Streams) -> Result<Vec<u8>> {
    let n = s.dat.bl()?;
    if n > MAX_BYTES || (n as usize).saturating_mul(8) > s.dat.remaining() {
        return Err(Error::format(format!("FIELD: a value of {n} bytes")));
    }
    let mut bytes = Vec::with_capacity(n as usize);
    for _ in 0..n {
        bytes.push(s.dat.rc()?);
    }
    Ok(bytes)
}

fn write_bytes(w: &mut ObjW, bytes: &[u8]) -> Result<()> {
    let n = u32::try_from(bytes.len()).ok().filter(|n| *n <= MAX_BYTES).ok_or_else(|| Error::format("FIELD: value too long"))?;
    w.dat.bl(n);
    for b in bytes {
        w.dat.rc(*b);
    }
    Ok(())
}

/// A text value of 2007 and later: UTF-16 with a zero at the end, which an empty text may leave
/// out.
fn utf16(bytes: &[u8]) -> Result<String> {
    if !bytes.len().is_multiple_of(2) {
        return Err(Error::format("FIELD: a text of an odd number of bytes"));
    }
    let units: Vec<u16> = bytes.as_chunks::<2>().0.iter().map(|p| u16::from_le_bytes(*p)).collect();
    match units.split_last() {
        None => Ok(String::new()),
        Some((0, text)) if !text.contains(&0) => String::from_utf16(text).map_err(|_| Error::format("FIELD: a text that is not UTF-16")),
        _ => Err(Error::unsupported("FIELD: a text value with no zero at its end")),
    }
}

/// [`utf16`] the other way: a text and its ending zero.
fn utf16_bytes(text: &str) -> Vec<u8> {
    text.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()
}

fn write_value(w: &mut ObjW, v: &Value) -> Result<()> {
    if w.ver >= V::R2007 {
        w.dat.bl(v.flags);
    }
    w.dat.bl(v.kind);
    match &v.data {
        // From 2007 the flags say there is no data.
        Data::None if w.ver >= V::R2007 => {}
        // Before 2007 a value has no flags and always has data of its type: the empty data.
        Data::None => match v.kind {
            UNKNOWN | LONG => w.dat.bl(0),
            DOUBLE => w.dat.bd(0.0),
            STRING => tz(w, ""),
            DATE | GENERAL => w.dat.bl(0),
            OBJECT_ID => w.hdl.handle(5, 0),
            k => return Err(Error::unsupported(format!("FIELD: a value of type {k} before 2007"))),
        },
        Data::Long(n) => w.dat.bl(*n as u32),
        Data::Double(f) => w.dat.bd(*f),
        Data::Text(t) if w.ver >= V::R2007 => write_bytes(w, &utf16_bytes(t))?,
        Data::Text(t) => tz(w, t),
        Data::Bytes(b) => write_bytes(w, b)?,
        Data::Object(h) => w.hdl.handle(5, h.0),
    }
    if w.ver >= V::R2007 {
        w.dat.bl(v.unit);
        tz(w, &v.format);
        tz(w, &v.text);
    }
    Ok(())
}

fn read_field(s: &mut Streams, own: u64) -> Result<Field> {
    let evaluator = s.tv()?;
    let code = s.tv()?;
    let n = count(s.dat.bl()?, "child fields")?;
    let mut children = Vec::with_capacity(n.min(64));
    for _ in 0..n {
        children.push(Handle(s.h_abs(own)?));
    }
    let n = count(s.dat.bl()?, "objects")?;
    let mut objects = Vec::with_capacity(n.min(64));
    for _ in 0..n {
        objects.push(Handle(s.h_abs(own)?));
    }
    let format = if s.ver < V::R2007 { Some(s.tv()?) } else { None };
    let (evaluation, filing, state, status, error_code) = (s.dat.bl()?, s.dat.bl()?, s.dat.bl()?, s.dat.bl()?, s.dat.bl()?);
    let error = s.tv()?;
    let value = read_value(s, own)?;
    let text = s.tv()?;
    let length = s.dat.bl()?;
    let n = count(s.dat.bl()?, "data items")?;
    let mut data = Vec::with_capacity(n.min(64));
    for _ in 0..n {
        let key = s.tv()?;
        data.push((key, read_value(s, own)?));
    }
    Ok(Field { evaluator, code, children, objects, format, evaluation, filing, state, status, error_code, error, data, value, text, length })
}

fn write_field(w: &mut ObjW, f: &Field) -> Result<()> {
    tz(w, &f.evaluator);
    tz(w, &f.code);
    let n = |len: usize| u32::try_from(len).map_err(|_| Error::format("FIELD: too many items"));
    // A child or object that is not written (a null handle) is left out at the end of its list.
    // Within it the null stays: the field code names children and objects by their place.
    let written = |list: &[Handle]| list.len() - list.iter().rev().take_while(|h| h.is_null()).count();
    let children = f.children.get(..written(&f.children)).unwrap_or(&[]);
    let objects = f.objects.get(..written(&f.objects)).unwrap_or(&[]);
    w.dat.bl(n(children.len())?);
    for h in children {
        w.hdl.handle(3, h.0);
    }
    w.dat.bl(n(objects.len())?);
    for h in objects {
        w.hdl.handle(4, h.0);
    }
    if w.ver < V::R2007 {
        tz(w, f.format.as_deref().unwrap_or(&f.value.format));
    }
    for v in [f.evaluation, f.filing, f.state, f.status, f.error_code] {
        w.dat.bl(v);
    }
    tz(w, &f.error);
    // The format is the field's own until 2004 and its value's after: it moves to where the
    // version keeps it.
    let mut value = f.value.clone();
    if w.ver >= V::R2007
        && value.format.is_empty()
        && let Some(format) = &f.format
    {
        value.format = format.clone();
    }
    write_value(w, &value)?;
    tz(w, &f.text);
    w.dat.bl(f.length);
    w.dat.bl(n(f.data.len())?);
    for (key, v) in &f.data {
        tz(w, key);
        write_value(w, v)?;
    }
    Ok(())
}

/// A text as DXF splits it: the first 255 characters in `first`, the rest in `more` groups.
fn chunks(out: &mut Vec<(u16, XrValue)>, first: u16, more: u16, text: &str) {
    let chars: Vec<char> = text.chars().collect();
    let mut parts = chars.chunks(CHUNK).map(|c| c.iter().collect::<String>());
    out.push((first, XrValue::Str(parts.next().unwrap_or_default())));
    out.extend(parts.map(|p| (more, XrValue::Str(p))));
}

fn int(v: u32) -> XrValue {
    XrValue::Int32(i32::from_ne_bytes(v.to_ne_bytes()))
}

fn value_groups(out: &mut Vec<(u16, XrValue)>, v: &Value, ver: V) {
    if ver >= V::R2007 {
        out.push((93, int(v.flags)));
    }
    out.push((90, int(v.kind)));
    match &v.data {
        // AutoCAD's DXF gives a number with no data stored all the same.
        Data::None if matches!(v.kind, UNKNOWN | LONG) => out.push((91, XrValue::Int32(0))),
        Data::None => {}
        Data::Long(n) => out.push((91, XrValue::Int32(*n))),
        Data::Double(f) => out.push((140, XrValue::Real(*f))),
        Data::Text(t) => out.push((1, XrValue::Str(t.clone()))),
        Data::Bytes(b) => {
            out.push((92, int(b.len() as u32)));
            out.push((310, XrValue::Bytes(b.clone())));
        }
        Data::Object(h) => out.push((330, XrValue::Handle(*h))),
    }
    if ver >= V::R2007 {
        out.push((94, int(v.unit)));
        out.push((300, XrValue::Str(v.format.clone())));
        out.push((302, XrValue::Str(v.text.clone())));
        out.push((304, XrValue::Str("ACVALUE_END".into())));
    }
}

fn field_groups(f: &Field, ver: V) -> Vec<(u16, XrValue)> {
    let mut out = vec![(100, XrValue::Str("AcDbField".into())), (1, XrValue::Str(f.evaluator.clone()))];
    chunks(&mut out, 2, 3, &f.code);
    out.push((90, int(f.children.len() as u32)));
    out.extend(f.children.iter().map(|h| (360, XrValue::Handle(*h))));
    out.push((97, int(f.objects.len() as u32)));
    out.extend(f.objects.iter().map(|h| (331, XrValue::Handle(*h))));
    if let Some(format) = &f.format {
        out.push((4, XrValue::Str(format.clone())));
    }
    for (code, v) in [(91, f.evaluation), (92, f.filing), (94, f.state), (95, f.status), (96, f.error_code)] {
        out.push((code, int(v)));
    }
    out.push((300, XrValue::Str(f.error.clone())));
    out.push((93, int(f.data.len() as u32)));
    for (key, v) in &f.data {
        out.push((6, XrValue::Str(key.clone())));
        value_groups(&mut out, v, ver);
    }
    out.push((7, XrValue::Str("ACFD_FIELD_VALUE".into())));
    value_groups(&mut out, &f.value, ver);
    chunks(&mut out, 301, 9, &f.text);
    out.push((98, int(f.length)));
    out
}

/// A whole number of a field that DWG keeps unsigned.
fn word(c: &mut Cur<'_>, code: u16) -> Result<u32> {
    let v = c.int(code)?;
    // A 32-bit word either sign, as DXF writes it.
    u32::try_from(v.rem_euclid(1 << 32)).map_err(|_| Error::format(format!("FIELD: group {code} value {v}")))
}

/// A text DXF splits into `first` and `more` groups.
fn joined(c: &mut Cur<'_>, first: u16, more: u16) -> Result<String> {
    let mut s = c.str(first)?;
    while c.peek() == Some(more) {
        s.push_str(&c.str(more)?);
    }
    Ok(s)
}

fn value_from(c: &mut Cur<'_>) -> Result<Value> {
    let flags = if c.peek() == Some(93) { word(c, 93)? } else { 0 };
    let kind = word(c, 90)?;
    let data = match c.peek() {
        Some(91) => Data::Long(c.int(91)? as i32),
        Some(140) => Data::Double(c.real(140)?),
        Some(1) => Data::Text(c.str(1)?),
        Some(92) => {
            let n = word(c, 92)?;
            let bytes = match c.take(310)? {
                XrValue::Bytes(b) => b.clone(),
                other => return Err(Error::format(format!("FIELD: binary data expected, {other:?}"))),
            };
            if bytes.len() != n as usize {
                return Err(Error::format("FIELD: binary data of another size"));
            }
            Data::Bytes(bytes)
        }
        Some(330) => Data::Object(c.handle(330)?),
        _ => Data::None,
    };
    let data = if flags & 1 != 0 && data == Data::Long(0) { Data::None } else { data };
    // A value's data fits its type, or the record would not read back.
    let fits = match (&data, kind) {
        (Data::None, _) => flags & 1 != 0,
        (Data::Long(_), UNKNOWN | LONG) | (Data::Double(_), DOUBLE) | (Data::Text(_), STRING) => true,
        (Data::Bytes(_), DATE | GENERAL) | (Data::Object(_), OBJECT_ID) => true,
        _ => false,
    };
    if !fits || (flags & 1 != 0 && data != Data::None) {
        return Err(Error::unsupported(format!("FIELD: a value of type {kind} with data {data:?}")));
    }
    let (mut unit, mut format, mut text) = (0, String::new(), String::new());
    if c.peek() == Some(94) {
        unit = word(c, 94)?;
        format = c.str(300)?;
        text = c.str(302)?;
    }
    if c.peek() == Some(304) {
        c.word(304, "ACVALUE_END")?;
    }
    Ok(Value { flags, kind, data, unit, format, text })
}

fn field_from(g: &Groups) -> Result<Field> {
    let mut c = Cur::new(g);
    if c.str(100)? != "AcDbField" {
        return Err(Error::format("FIELD: subclass"));
    }
    let evaluator = c.str(1)?;
    let code = joined(&mut c, 2, 3)?;
    // Files from 2004 give the format here or after the objects.
    let mut format = if c.peek() == Some(4) { Some(c.str(4)?) } else { None };
    let n = count(word(&mut c, 90)?, "child fields")?;
    let children = (0..n.min(c.left())).map(|_| c.handle(360)).collect::<Result<Vec<_>>>()?;
    let n = count(word(&mut c, 97)?, "objects")?;
    let objects = (0..n.min(c.left())).map(|_| c.handle(331)).collect::<Result<Vec<_>>>()?;
    if c.peek() == Some(4) {
        format = Some(c.str(4)?);
    }
    let (evaluation, filing, state, status, error_code) =
        (word(&mut c, 91)?, word(&mut c, 92)?, word(&mut c, 94)?, word(&mut c, 95)?, word(&mut c, 96)?);
    let error = c.str(300)?;
    let n = count(word(&mut c, 93)?, "data items")?;
    let mut data = Vec::new();
    for _ in 0..n {
        let key = c.str(6)?;
        data.push((key, value_from(&mut c)?));
    }
    c.word(7, "ACFD_FIELD_VALUE")?;
    let value = value_from(&mut c)?;
    let text = joined(&mut c, 301, 9)?;
    let length = word(&mut c, 98)?;
    c.done()?;
    Ok(Field { evaluator, code, children, objects, format, evaluation, filing, state, status, error_code, error, data, value, text, length })
}

pub(crate) fn decode_field(s: &mut Streams, own: u64) -> Result<Vec<(u16, XrValue)>> {
    Ok(field_groups(&read_field(s, own)?, s.ver))
}

pub(crate) fn encode_field(w: &mut ObjW, g: &Groups) -> Result<()> {
    write_field(w, &field_from(g)?)
}

/// The drawing's fields: their count, a flag DXF does not give, and the fields.
pub(crate) fn decode_field_list(s: &mut Streams, own: u64) -> Result<Vec<(u16, XrValue)>> {
    let n = count(s.dat.bl()?, "fields in the list")?;
    if s.dat.b()? {
        return Err(Error::unsupported("FIELDLIST: flag set"));
    }
    let mut out = vec![(100, XrValue::Str("AcDbIdSet".into())), (90, int(n as u32))];
    for _ in 0..n {
        out.push((330, XrValue::Handle(Handle(s.h_abs(own)?))));
    }
    out.push((100, XrValue::Str("AcDbFieldList".into())));
    Ok(out)
}

pub(crate) fn encode_field_list(w: &mut ObjW, g: &Groups) -> Result<()> {
    let mut c = Cur::new(g);
    c.word(100, "AcDbIdSet")?;
    let n = count(word(&mut c, 90)?, "fields in the list")?;
    let mut fields = (0..n.min(c.left())).map(|_| c.handle(330)).collect::<Result<Vec<_>>>()?;
    c.word(100, "AcDbFieldList")?;
    c.done()?;
    // A field that is not written: the list leaves it out.
    fields.retain(|h| !h.is_null());
    w.dat.bl(fields.len() as u32);
    w.dat.b(false);
    for h in fields {
        w.hdl.handle(4, h.0);
    }
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::bits::BitReader;

    fn text(code: u16, s: &str) -> (u16, XrValue) {
        (code, XrValue::Str(s.into()))
    }
    fn int(code: u16, v: i32) -> (u16, XrValue) {
        (code, XrValue::Int32(v))
    }
    fn end() -> (u16, XrValue) {
        text(304, "ACVALUE_END")
    }

    /// The groups of `kind` from what `w` holds, every stream read to its end.
    fn read_back(w: ObjW, kind: &str) -> Result<Vec<(u16, XrValue)>> {
        let ver = w.ver;
        let (dat, strs, has_strings, hdl) = w.into_streams();
        let (dat, strs, hdl) = (dat.into_bytes(), strs.into_bytes(), hdl.into_bytes());
        let mut s = Streams {
            ver,
            codepage: 30,
            text: crate::records::text::TextDecoding::default(),
            dat: BitReader::new(&dat),
            strs: has_strings.then(|| BitReader::new(&strs)),
            hdl: Some(BitReader::new(&hdl)),
        };
        let items = if kind == "FIELD" { decode_field(&mut s, 0)? } else { decode_field_list(&mut s, 0)? };
        if s.dat.remaining() > 7 || s.handle_bits_left() > 7 {
            return Err(Error::format(format!("{} and {} bits left", s.dat.remaining(), s.handle_bits_left())));
        }
        Ok(items)
    }

    fn through(ver: V, g: &Groups) -> Vec<(u16, XrValue)> {
        let mut w = ObjW::new(ver);
        if g.kind == "FIELD" { encode_field(&mut w, g) } else { encode_field_list(&mut w, g) }.unwrap();
        read_back(w, &g.kind).unwrap()
    }

    /// A field of a variable as AutoCAD's DXF from 2007 gives it: its data a date, a number and a
    /// text, its value a text; and the field of a text holding it, whose value has no data stored
    /// (`91 0` in DXF all the same).
    fn fields() -> [Groups; 2] {
        let head = |evaluator: &str, code: &str| vec![text(100, "AcDbField"), text(1, evaluator), text(2, code)];
        let mut var = head("AcVar", "\\AcVar ctab");
        var.extend([int(90, 0), int(97, 0), int(91, 63), int(92, 0), int(94, 59), int(95, 2), int(96, 0), text(300, ""), int(93, 3)]);
        var.extend([text(6, "Stamp"), int(93, 0), int(90, 8), int(92, 8), (310, XrValue::Bytes(vec![0, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77]))]);
        var.extend([int(94, 0), text(300, ""), text(302, ""), end()]);
        var.extend([text(6, "Scale"), int(93, 4), int(90, 2), (140, XrValue::Real(0.5)), int(94, 1), text(300, "%lu2"), text(302, "0.5"), end()]);
        var.extend([text(6, "Variable"), int(93, 4), int(90, 4), text(1, "ctab"), int(94, 0), text(300, ""), text(302, "ctab"), end()]);
        var.extend([text(7, "ACFD_FIELD_VALUE"), int(93, 4), int(90, 4), text(1, "Model"), int(94, 12), text(300, ""), text(302, "Model"), end()]);
        var.extend([text(301, "Model"), int(98, 5)]);
        let mut holder = head("_text", "SHEET %<\\_FldIdx 0>%");
        holder.extend([int(90, 1), (360, XrValue::Handle(Handle(0x44))), int(97, 1), (331, XrValue::Handle(Handle(0x40)))]);
        holder.extend([int(91, 63), int(92, 0), int(94, 13), int(95, 2), int(96, 0), text(300, ""), int(93, 0)]);
        holder.extend([text(7, "ACFD_FIELD_VALUE"), int(93, 3), int(90, 0), int(91, 0), int(94, 0), text(300, ""), text(302, ""), end()]);
        holder.extend([text(301, ""), int(98, 0)]);
        [Groups { kind: "FIELD".into(), items: var }, Groups { kind: "FIELD".into(), items: holder }]
    }

    #[test]
    fn a_field_keeps_its_groups_from_2007() {
        for g in fields() {
            for ver in [V::R2007, V::R2010, V::R2013, V::R2018] {
                assert_eq!(through(ver, &g), g.items, "{ver:?}");
            }
        }
    }

    /// Before 2007 a value is its type and data alone, and the field has a format of its own.
    #[test]
    fn a_field_of_2004_has_its_own_format_and_plain_values() {
        let items = vec![
            text(100, "AcDbField"),
            text(1, "AcVar"),
            text(2, "\\AcVar Date \\f \"M/d/yyyy\""),
            int(90, 0),
            int(97, 0),
            text(4, "M/d/yyyy"),
            int(91, 1),
            int(92, 0),
            int(94, 27),
            int(95, 2),
            int(96, 0),
            text(300, ""),
            int(93, 1),
            text(6, "Days"),
            int(90, 1),
            int(91, 45_000),
            text(7, "ACFD_FIELD_VALUE"),
            int(90, 2),
            (140, XrValue::Real(45_000.25)),
            text(301, "3/15/2023"),
            int(98, 9),
        ];
        let g = Groups { kind: "FIELD".into(), items };
        for ver in [V::R2000, V::R2004] {
            assert_eq!(through(ver, &g), g.items, "{ver:?}");
        }
        // Saved from 2007 on, the values take their later form and the format moves into them.
        let later = through(V::R2018, &g);
        assert!(!later.iter().any(|(code, _)| *code == 4), "{later:?}");
        let value = later.iter().position(|(code, _)| *code == 7).unwrap();
        assert!(later[value..].contains(&text(300, "M/d/yyyy")), "the format moves into the value: {later:?}");
        assert_eq!(later.iter().filter(|(code, _)| *code == 304).count(), 2, "{later:?}");
    }

    /// A value with no data (flags 1, from 2007) saved before 2007, which has no flags: it gets the
    /// empty data of its type, so that what follows it reads back in its place. The field of a
    /// text holding a field has such a value.
    #[test]
    fn a_value_with_no_data_is_saved_before_2007_with_the_empty_data_of_its_type() {
        let [_, holder] = fields();
        let mut items = holder.items.clone();
        // A value text the misread would take apart.
        for (c, v) in &mut items {
            match c {
                301 => *v = XrValue::Str("SHEET Model".into()),
                98 => *v = XrValue::Int32(11),
                _ => {}
            }
        }
        let g = Groups { kind: "FIELD".into(), items };
        let expected = vec![
            text(100, "AcDbField"),
            text(1, "_text"),
            text(2, "SHEET %<\\_FldIdx 0>%"),
            int(90, 1),
            (360, XrValue::Handle(Handle(0x44))),
            int(97, 1),
            (331, XrValue::Handle(Handle(0x40))),
            text(4, ""),
            int(91, 63),
            int(92, 0),
            int(94, 13),
            int(95, 2),
            int(96, 0),
            text(300, ""),
            int(93, 0),
            text(7, "ACFD_FIELD_VALUE"),
            int(90, 0),
            int(91, 0),
            text(301, "SHEET Model"),
            int(98, 11),
        ];
        for ver in [V::R2000, V::R2004] {
            assert_eq!(through(ver, &g), expected, "{ver:?}");
        }
        // Every type of value, as the field's value and as a data item.
        let empty: [(u32, Vec<(u16, XrValue)>); 7] = [
            (UNKNOWN, vec![int(91, 0)]),
            (LONG, vec![int(91, 0)]),
            (DOUBLE, vec![(140, XrValue::Real(0.0))]),
            (STRING, vec![text(1, "")]),
            (DATE, vec![int(92, 0), (310, XrValue::Bytes(Vec::new()))]),
            (GENERAL, vec![int(92, 0), (310, XrValue::Bytes(Vec::new()))]),
            (OBJECT_ID, vec![(330, XrValue::Handle(Handle(0)))]),
        ];
        for (kind, data) in empty {
            let none = |items: &mut Vec<(u16, XrValue)>| {
                items.extend([int(93, 1), int(90, kind as i32), int(94, 0), text(300, ""), text(302, ""), end()]);
            };
            let mut items = vec![text(100, "AcDbField"), text(1, "AcVar"), text(2, "\\AcVar x"), int(90, 0), int(97, 0)];
            items.extend([int(91, 63), int(92, 0), int(94, 59), int(95, 2), int(96, 0), text(300, ""), int(93, 1), text(6, "Item")]);
            none(&mut items);
            items.push(text(7, "ACFD_FIELD_VALUE"));
            none(&mut items);
            items.extend([text(301, "value"), int(98, 5)]);
            let g = Groups { kind: "FIELD".into(), items };
            let mut expected = vec![text(100, "AcDbField"), text(1, "AcVar"), text(2, "\\AcVar x"), int(90, 0), int(97, 0), text(4, "")];
            expected.extend([int(91, 63), int(92, 0), int(94, 59), int(95, 2), int(96, 0), text(300, ""), int(93, 1), text(6, "Item")]);
            expected.push(int(90, kind as i32));
            expected.extend(data.clone());
            expected.extend([text(7, "ACFD_FIELD_VALUE"), int(90, kind as i32)]);
            expected.extend(data);
            expected.extend([text(301, "value"), int(98, 5)]);
            for ver in [V::R2000, V::R2004] {
                assert_eq!(through(ver, &g), expected, "type {kind}, {ver:?}");
            }
        }
    }

    /// A child field or object that is not written (a null handle, as the DWG writer gives one
    /// it leaves out) is left out at the end of its list; within the list it stays a null, so
    /// that the ones after it keep the place the field code names them by.
    #[test]
    fn a_child_or_object_not_written_is_left_out_at_the_end_of_its_list() {
        let [_, holder] = fields();
        let lists = |children: &[u64], objects: &[u64]| {
            let mut items: Vec<(u16, XrValue)> = holder.items.iter().take(3).cloned().collect();
            items.push(int(90, children.len() as i32));
            items.extend(children.iter().map(|h| (360, XrValue::Handle(Handle(*h)))));
            items.push(int(97, objects.len() as i32));
            items.extend(objects.iter().map(|h| (331, XrValue::Handle(Handle(*h)))));
            let rest = holder.items.iter().skip_while(|(c, _)| *c != 91);
            items.extend(rest.cloned());
            Groups { kind: "FIELD".into(), items }
        };
        for ver in [V::R2004, V::R2018] {
            let back = |g: &Groups| {
                let items = through(ver, g);
                let handles = |code: u16| items.iter().filter(|(c, _)| *c == code).cloned().collect::<Vec<_>>();
                (handles(360), handles(331), items)
            };
            let h = |code: u16, list: &[u64]| list.iter().map(|h| (code, XrValue::Handle(Handle(*h)))).collect::<Vec<_>>();
            let (children, objects, items) = back(&lists(&[0x44, 0], &[0x40, 0, 0]));
            assert_eq!((children, objects), (h(360, &[0x44]), h(331, &[0x40])), "{ver:?}");
            assert!(items.contains(&int(97, 1)), "{ver:?}: {items:?}");
            let (children, objects, _) = back(&lists(&[0, 0x44], &[0, 0x40]));
            assert_eq!((children, objects), (h(360, &[0, 0x44]), h(331, &[0, 0x40])), "{ver:?}");
            let (children, objects, items) = back(&lists(&[0], &[0]));
            assert_eq!((children, objects), (vec![], vec![]), "{ver:?}");
            assert!(items.contains(&int(90, 0)) && items.contains(&int(97, 0)), "{ver:?}: {items:?}");
        }
    }

    /// A field code and a value text longer than a DXF group are split as DXF splits them, and
    /// joined again in the record.
    #[test]
    fn long_texts_go_into_several_groups() {
        let code: String = "\\AcObjProp Object(%<\\_ObjId 1>%).TextString ".repeat(10);
        let value: String = "0123456789".repeat(30);
        let [mut g, _] = fields();
        for (c, v) in &mut g.items {
            match c {
                2 => *v = XrValue::Str(code.clone()),
                301 => *v = XrValue::Str(value.clone()),
                _ => {}
            }
        }
        let back = through(V::R2018, &g);
        let joined = |first: u16, more: u16| -> String {
            let at = back.iter().position(|(c, _)| *c == first).unwrap();
            back[at..]
                .iter()
                .take_while(|(c, _)| *c == first || *c == more)
                .map(|(_, v)| match v {
                    XrValue::Str(s) => s.clone(),
                    _ => String::new(),
                })
                .collect()
        };
        assert_eq!(joined(2, 3), code);
        assert_eq!(joined(301, 9), value);
        assert_eq!(back.iter().filter(|(c, _)| *c == 3).count(), 1);
        assert_eq!(back.iter().filter(|(c, _)| *c == 9).count(), 1);
        assert_eq!(through(V::R2018, &Groups { kind: "FIELD".into(), items: back.clone() }), back);
    }

    /// A field list names the drawing's fields; one that is not written (a null handle) is left
    /// out.
    #[test]
    fn a_field_list_names_the_fields_written() {
        let list = |handles: &[u64]| {
            let mut items = vec![text(100, "AcDbIdSet"), int(90, handles.len() as i32)];
            items.extend(handles.iter().map(|h| (330, XrValue::Handle(Handle(*h)))));
            items.push(text(100, "AcDbFieldList"));
            Groups { kind: "FIELDLIST".into(), items }
        };
        for ver in [V::R2000, V::R2018] {
            assert_eq!(through(ver, &list(&[0x43, 0x44])), list(&[0x43, 0x44]).items, "{ver:?}");
            assert_eq!(through(ver, &list(&[0x43, 0, 0x44])), list(&[0x43, 0x44]).items, "{ver:?}");
        }
    }

    /// Data that does not fit its type is refused rather than written as another record.
    #[test]
    fn a_value_whose_data_does_not_fit_its_type_is_refused() {
        let [mut g, _] = fields();
        // The field's own value: a text, given a number.
        let at = g.items.iter().rposition(|(c, _)| *c == 1).unwrap();
        g.items[at] = (140, XrValue::Real(1.0));
        assert!(encode_field(&mut ObjW::new(V::R2018), &g).is_err());
    }
}
