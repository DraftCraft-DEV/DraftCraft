//! AutoCAD R11 and R12 DWG files (`AC1009`), read into the groups an R12 DXF file of the same
//! drawing holds, then by the DXF reader.
//!
//! No public specification covers this format: the Open Design Alliance's starts at R13. The
//! layout below is the files' own, worked out from them and checked by the CRC every record
//! carries:
//!
//! - The file starts with its version, then where the entities are (start and end), where the
//!   blocks are (start, and size with the flag 0x40000000), and the tables: each a record size,
//!   a count, a word and where its records start. BLOCK, LAYER, STYLE, LTYPE and VIEW are
//!   described at 0x2C (10 bytes each), VPORT, APPID and DIMSTYLE at 0x500, 0x512 and 0x522.
//! - A table record: flags, its name in 32 bytes, a word, the table's fields and a CRC.
//! - An entity: its type, flags, its length, its layer, a word saying which optional fields
//!   follow, the fields, and a CRC-16 (seed 0xC0C1, as in later DWG files). Flags: 0x01 a colour
//!   byte, 0x02 a linetype word, 0x04 a line or point in 2D (an elevation for the others), 0x08
//!   a thickness, 0x20 a handle (a length byte and its bytes), 0x40 a second flag byte, which
//!   comes first (0x02 extended data, 0x04 a word after the handle). The optional fields come
//!   in the order the DXF Reference gives the entity's groups. Angles are in radians.
//!
//! What the reader doesn't know it leaves out and counts: a record is read only when its CRC
//! holds and its fields end where the record does.

use std::collections::BTreeMap;

use draftcraft_doc::Drawing;
use draftcraft_dxf::Tag;

use crate::{IoError, Result};

/// The version an R11 or R12 DWG file starts with.
const MAGIC: &[u8] = b"AC1009";
/// Most records read from one file, entities and table records together.
const MAX_RECORDS: usize = 2_000_000;
/// The code page of the file's text: AutoCAD R12 for Windows writes Windows-1252.
const CODE_PAGE: &str = "ANSI_1252";

/// True for an AutoCAD R11 or R12 DWG file.
pub(crate) fn is_r12(bytes: &[u8]) -> bool {
    bytes.starts_with(MAGIC)
}

/// Read an R11 or R12 DWG file. Its read notes count what was left out.
pub(crate) fn read(bytes: &[u8]) -> Result<Drawing> {
    let limit = draftcraft_dwg::Limits::DEFAULT.max_dwg_bytes;
    if bytes.len() > limit {
        return Err(IoError::Format(format!("DWG: the file is larger than the {} MB DraftCraft opens", limit >> 20)));
    }
    read_with(bytes, draftcraft_dxf::max_tags(), MAX_RECORDS)
}

/// Read with the given limits on the groups made and the records read.
fn read_with(bytes: &[u8], max_tags: usize, max_records: usize) -> Result<Drawing> {
    let mut r = Reader::new(bytes, max_tags, max_records);
    let tags = r.tags()?;
    let mut d = crate::dxf_read::read_tags(tags)?;
    d.read_notes.extend(r.note());
    Ok(d)
}

/// The tables the file describes at fixed offsets: name, offset of the description, size of a
/// record.
const TABLES: [(&str, usize, usize); 8] = [
    ("BLOCK", 0x2C, 45),
    ("LAYER", 0x36, 41),
    ("STYLE", 0x40, 198),
    ("LTYPE", 0x4A, 191),
    ("VIEW", 0x54, 153),
    ("VPORT", 0x500, 253),
    ("APPID", 0x512, 37),
    ("DIMSTYLE", 0x522, 324),
];

/// The DXF names of the entity types, by type byte.
fn type_name(t: u8) -> &'static str {
    match t {
        1 => "LINE",
        2 => "POINT",
        3 => "CIRCLE",
        4 => "SHAPE",
        7 => "TEXT",
        8 => "ARC",
        9 => "TRACE",
        11 => "SOLID",
        12 => "BLOCK",
        13 => "ENDBLK",
        14 => "INSERT",
        15 => "ATTDEF",
        16 => "ATTRIB",
        17 => "SEQEND",
        19 => "POLYLINE",
        20 => "VERTEX",
        21 => "3DLINE",
        22 => "3DFACE",
        23 => "DIMENSION",
        24 => "VIEWPORT",
        _ => "unknown entity",
    }
}

fn u16_at(b: &[u8], i: usize) -> Option<u16> {
    let s = b.get(i..i.checked_add(2)?)?;
    Some(u16::from_le_bytes([*s.first()?, *s.get(1)?]))
}

fn u32_at(b: &[u8], i: usize) -> Option<u32> {
    let s: [u8; 4] = b.get(i..i.checked_add(4)?)?.try_into().ok()?;
    Some(u32::from_le_bytes(s))
}

fn f64_at(b: &[u8], i: usize) -> Option<f64> {
    let s: [u8; 8] = b.get(i..i.checked_add(8)?)?.try_into().ok()?;
    Some(f64::from_le_bytes(s)).filter(|v| v.is_finite())
}

/// Text in the file's code page.
fn decode(bytes: &[u8]) -> String {
    draftcraft_dxf::decode_code_page(bytes, CODE_PAGE).unwrap_or_else(|| bytes.iter().map(|b| char::from(*b)).collect())
}

/// A name of up to `n` bytes, ended by a zero byte.
fn name_at(b: &[u8], i: usize, n: usize) -> Option<String> {
    let s = b.get(i..i.checked_add(n)?)?;
    let end = s.iter().position(|c| *c == 0).unwrap_or(s.len());
    Some(decode(s.get(..end)?))
}

/// A cursor over one record's fields, which ends before its CRC.
struct Cur<'a> {
    b: &'a [u8],
    i: usize,
}

impl Cur<'_> {
    fn u8(&mut self) -> Option<u8> {
        let v = *self.b.get(self.i)?;
        self.i += 1;
        Some(v)
    }
    fn u16(&mut self) -> Option<u16> {
        let v = u16_at(self.b, self.i)?;
        self.i += 2;
        Some(v)
    }
    fn i16(&mut self) -> Option<i16> {
        self.u16().map(|v| i16::from_le_bytes(v.to_le_bytes()))
    }
    fn u32(&mut self) -> Option<u32> {
        let v = u32_at(self.b, self.i)?;
        self.i += 4;
        Some(v)
    }
    fn f64(&mut self) -> Option<f64> {
        let v = f64_at(self.b, self.i)?;
        self.i += 8;
        Some(v)
    }
    fn p2(&mut self) -> Option<[f64; 2]> {
        Some([self.f64()?, self.f64()?])
    }
    fn p3(&mut self) -> Option<[f64; 3]> {
        Some([self.f64()?, self.f64()?, self.f64()?])
    }
    fn bytes(&mut self, n: usize) -> Option<&[u8]> {
        let s = self.b.get(self.i..self.i.checked_add(n)?)?;
        self.i += n;
        Some(s)
    }
    /// Text: a length word and the bytes.
    fn text(&mut self) -> Option<String> {
        let n = usize::from(self.u16()?);
        self.bytes(n).map(decode)
    }
    /// A handle: a length byte and its bytes, most significant first.
    fn handle(&mut self) -> Option<String> {
        let n = usize::from(self.u8()?);
        if n > 8 {
            return None;
        }
        let v = self.bytes(n)?.iter().fold(0u64, |h, b| (h << 8) | u64::from(*b));
        Some(format!("{v:X}"))
    }
    /// True when the fields ended where the record does: one byte to spare is allowed (a
    /// text record of the corpus carries one).
    fn done(&self) -> bool {
        self.b.len().saturating_sub(self.i) <= 1
    }
}

/// The names the entities refer to by index.
#[derive(Default)]
struct Names {
    layers: Vec<String>,
    ltypes: Vec<String>,
    styles: Vec<String>,
    blocks: Vec<String>,
    dimstyles: Vec<String>,
    apps: Vec<String>,
}

fn pick(list: &[String], i: impl TryInto<usize>) -> Option<&String> {
    i.try_into().ok().and_then(|i| list.get(i))
}

#[derive(Default)]
struct Reader<'a> {
    b: &'a [u8],
    names: Names,
    /// Each table's records, as (offset, bytes).
    tables: BTreeMap<&'static str, Vec<&'a [u8]>>,
    /// What was left out, by kind.
    left_out: BTreeMap<String, usize>,
    records: usize,
    read: usize,
    /// Most groups made: reading stops once they are more.
    max_tags: usize,
    /// Most records read; the rest are counted as left out.
    max_records: usize,
    /// True once the groups made are more than `max_tags`.
    too_big: bool,
}

/// One entity's common part: its type, flags, layer and the word of optional fields, and the
/// groups every entity takes from them.
struct Head {
    kind: u8,
    flags: u8,
    opts: u16,
    elevation: f64,
    common: Vec<Tag>,
    xdata: Vec<Tag>,
}

impl<'a> Reader<'a> {
    fn new(b: &'a [u8], max_tags: usize, max_records: usize) -> Self {
        Reader { b, max_tags, max_records, ..Reader::default() }
    }

    /// True, and reading stops, once `n` groups are more than the drawing may have.
    fn over(&mut self, n: usize) -> bool {
        if n > self.max_tags {
            self.too_big = true;
        }
        self.too_big
    }

    fn miss(&mut self, what: &str) {
        *self.left_out.entry(what.to_string()).or_default() += 1;
    }

    fn note(&self) -> Option<String> {
        if self.left_out.is_empty() {
            return None;
        }
        let n: usize = self.left_out.values().sum();
        let what = self.left_out.iter().map(|(k, n)| format!("{k} × {n}")).collect::<Vec<_>>().join(", ");
        Some(format!(
            "DWG R12: {n} of {} records couldn't be read and were left out ({what}); saving over the original file would lose them",
            self.records
        ))
    }

    /// The file as DXF groups: header, tables, blocks and entities.
    fn tags(&mut self) -> Result<Vec<Tag>> {
        let b = self.b;
        let bad = || IoError::Format("DWG R12: the file is damaged (its section offsets lie outside it)".into());
        let (start, end) = (u32_at(b, 0x14).ok_or_else(bad)?, u32_at(b, 0x18).ok_or_else(bad)?);
        let (blocks_at, blocks_size) = (u32_at(b, 0x1C).ok_or_else(bad)?, u32_at(b, 0x20).ok_or_else(bad)? & 0x00FF_FFFF);
        let to = |v: u32| usize::try_from(v).ok();
        let (start, end, blocks_at) = (to(start).ok_or_else(bad)?, to(end).ok_or_else(bad)?, to(blocks_at).ok_or_else(bad)?);
        let blocks_end = blocks_at.checked_add(to(blocks_size).ok_or_else(bad)?).ok_or_else(bad)?;
        if start > end || end > b.len() || blocks_end > b.len() {
            return Err(bad());
        }
        self.read_tables();
        let mut out = vec![
            Tag::s(0, "SECTION"),
            Tag::s(2, "HEADER"),
            Tag::s(9, "$ACADVER"),
            Tag::s(1, "AC1009"),
            Tag::s(9, "$DWGCODEPAGE"),
            Tag::s(3, CODE_PAGE),
            Tag::s(0, "ENDSEC"),
        ];
        self.table_tags(&mut out);
        out.extend([Tag::s(0, "SECTION"), Tag::s(2, "BLOCKS")]);
        self.blocks(blocks_at, blocks_end, &mut out);
        out.extend([Tag::s(0, "ENDSEC"), Tag::s(0, "SECTION"), Tag::s(2, "ENTITIES")]);
        self.entities(start, end, &mut out);
        out.extend([Tag::s(0, "ENDSEC"), Tag::s(0, "EOF")]);
        if self.too_big || out.len() > self.max_tags {
            return Err(IoError::Format("DWG R12: the drawing is larger than DraftCraft opens".into()));
        }
        Ok(out)
    }

    /// Each table's records, kept where its description has the size the format gives.
    fn read_tables(&mut self) {
        let b = self.b;
        for (name, at, size) in TABLES {
            let (Some(rec), Some(count), Some(from)) = (u16_at(b, at), u16_at(b, at + 2), u32_at(b, at + 6)) else { continue };
            if count == 0 {
                continue;
            }
            if usize::from(rec) != size {
                *self.left_out.entry(format!("{name} table")).or_default() += usize::from(count);
                continue;
            }
            let mut recs: Vec<&'a [u8]> = Vec::new();
            let from = usize::try_from(from).unwrap_or(usize::MAX);
            for k in 0..usize::from(count) {
                self.records += 1;
                let Some(r) = k.checked_mul(size).and_then(|o| o.checked_add(from)).and_then(|o| b.get(o..o.checked_add(size)?)) else {
                    self.miss(name);
                    continue;
                };
                if !crc_holds(r) {
                    self.miss(name);
                    // Keep the place: entities refer to records by index.
                    recs.push(&[]);
                    continue;
                }
                recs.push(r);
            }
            let names: Vec<String> = recs.iter().map(|r| name_at(r, 1, 32).unwrap_or_default()).collect();
            match name {
                "BLOCK" => self.names.blocks = names,
                "LAYER" => self.names.layers = names,
                "STYLE" => self.names.styles = names,
                "LTYPE" => self.names.ltypes = names,
                "DIMSTYLE" => self.names.dimstyles = names,
                "APPID" => self.names.apps = names,
                _ => {}
            }
            self.tables.insert(name, recs);
        }
    }

    /// The TABLES section: linetypes, layers, text styles, application names and dimension
    /// styles (by name: their settings are not read yet).
    fn table_tags(&mut self, out: &mut Vec<Tag>) {
        let recs = |t: &str| self.tables.get(t).map(|v| v.iter().filter(|r| !r.is_empty()).copied().collect::<Vec<_>>()).unwrap_or_default();
        out.extend([Tag::s(0, "SECTION"), Tag::s(2, "TABLES")]);
        let ltypes = recs("LTYPE");
        out.extend([Tag::s(0, "TABLE"), Tag::s(2, "LTYPE"), Tag::i(70, len(&ltypes))]);
        for r in ltypes {
            // After the description: the alignment byte ('A'), the dash count, the pattern
            // length and room for 12 dashes, which end where the CRC starts.
            let n = r.get(84).copied().unwrap_or(0).min(12);
            out.extend([
                Tag::s(0, "LTYPE"),
                Tag::s(2, name_at(r, 1, 32).unwrap_or_default()),
                Tag::i(70, i64::from(r.first().copied().unwrap_or(0) & 0x7F)),
                Tag::s(3, name_at(r, 35, 48).unwrap_or_default()),
                Tag::i(72, i64::from(r.get(83).copied().unwrap_or(b'A'))),
                Tag::i(73, i64::from(n)),
                Tag::f(40, f64_at(r, 85).unwrap_or(0.0)),
            ]);
            for k in 0..usize::from(n) {
                out.push(Tag::f(49, f64_at(r, 93 + 8 * k).unwrap_or(0.0)));
            }
        }
        out.push(Tag::s(0, "ENDTAB"));
        let layers = recs("LAYER");
        out.extend([Tag::s(0, "TABLE"), Tag::s(2, "LAYER"), Tag::i(70, len(&layers))]);
        for r in layers {
            let color = u16_at(r, 35).map_or(7, |v| i16::from_le_bytes(v.to_le_bytes()));
            let lt = u16_at(r, 37).and_then(|i| pick(&self.names.ltypes, i)).cloned().unwrap_or_else(|| "CONTINUOUS".into());
            out.extend([
                Tag::s(0, "LAYER"),
                Tag::s(2, name_at(r, 1, 32).unwrap_or_default()),
                Tag::i(70, i64::from(r.first().copied().unwrap_or(0) & 0x7F)),
                Tag::i(62, i64::from(color)),
                Tag::s(6, lt),
            ]);
        }
        out.push(Tag::s(0, "ENDTAB"));
        let styles = recs("STYLE");
        out.extend([Tag::s(0, "TABLE"), Tag::s(2, "STYLE"), Tag::i(70, len(&styles))]);
        for r in styles {
            out.extend([
                Tag::s(0, "STYLE"),
                Tag::s(2, name_at(r, 1, 32).unwrap_or_default()),
                Tag::i(70, i64::from(r.first().copied().unwrap_or(0) & 0x7F)),
                Tag::f(40, f64_at(r, 35).unwrap_or(0.0)),
                Tag::f(41, f64_at(r, 43).unwrap_or(1.0)),
                Tag::f(50, f64_at(r, 51).unwrap_or(0.0).to_degrees()),
                Tag::i(71, i64::from(r.get(59).copied().unwrap_or(0))),
                Tag::f(42, f64_at(r, 60).unwrap_or(0.0)),
                Tag::s(3, name_at(r, 68, 64).unwrap_or_default()),
                Tag::s(4, name_at(r, 132, 64).unwrap_or_default()),
            ]);
        }
        out.push(Tag::s(0, "ENDTAB"));
        out.extend([Tag::s(0, "TABLE"), Tag::s(2, "APPID"), Tag::i(70, len(&self.names.apps))]);
        for name in &self.names.apps {
            out.extend([Tag::s(0, "APPID"), Tag::s(2, name.clone()), Tag::i(70, 0)]);
        }
        out.push(Tag::s(0, "ENDTAB"));
        out.extend([Tag::s(0, "TABLE"), Tag::s(2, "DIMSTYLE"), Tag::i(70, len(&self.names.dimstyles))]);
        for name in &self.names.dimstyles {
            out.extend([Tag::s(0, "DIMSTYLE"), Tag::s(2, name.clone()), Tag::i(70, 0)]);
        }
        out.extend([Tag::s(0, "ENDTAB"), Tag::s(0, "ENDSEC")]);
    }

    /// The blocks: each from its BLOCK record to its ENDBLK, named by the block table record
    /// that points at it.
    fn blocks(&mut self, from: usize, to: usize, out: &mut Vec<Tag>) {
        let mut by_offset: BTreeMap<usize, (String, u8)> = BTreeMap::new();
        for r in self.tables.get("BLOCK").map(Vec::as_slice).unwrap_or_default() {
            if let Some(at) = u32_at(r, 35).and_then(|v| usize::try_from(v & 0x00FF_FFFF).ok()).and_then(|o| o.checked_add(from)) {
                by_offset.insert(at, (name_at(r, 1, 32).unwrap_or_default(), r.first().copied().unwrap_or(0)));
            }
        }
        let mut open = false;
        let mut skip = false;
        self.each_record(from, to, |me, at, rec| match rec.first().copied() {
            Some(12) => {
                let Some((name, flags)) = by_offset.get(&at).cloned() else {
                    me.miss("BLOCK");
                    skip = true;
                    return;
                };
                let Some(base) = me.head(rec).and_then(|(_, mut c)| c.p2()) else {
                    me.miss("BLOCK");
                    skip = true;
                    return;
                };
                if open {
                    out.extend([Tag::s(0, "ENDBLK"), Tag::s(8, "0")]);
                }
                let anonymous = if name.starts_with('*') { 1 } else { 0 };
                out.extend([
                    Tag::s(0, "BLOCK"),
                    Tag::s(8, "0"),
                    Tag::s(2, name.clone()),
                    Tag::i(70, i64::from(flags & 0x7E) | anonymous),
                    Tag::f(10, base[0]),
                    Tag::f(20, base[1]),
                    Tag::f(30, 0.0),
                    Tag::s(3, name),
                ]);
                me.over(out.len());
                open = true;
                skip = false;
                me.read += 1;
            }
            Some(13) => {
                if open {
                    out.extend([Tag::s(0, "ENDBLK"), Tag::s(8, "0")]);
                    me.read += 1;
                }
                open = false;
            }
            _ if skip || !open => me.miss(type_name(rec.first().copied().unwrap_or(0))),
            _ => me.entity(rec, out),
        });
        if open {
            out.extend([Tag::s(0, "ENDBLK"), Tag::s(8, "0")]);
        }
    }

    fn entities(&mut self, from: usize, to: usize, out: &mut Vec<Tag>) {
        self.each_record(from, to, |me, _, rec| me.entity(rec, out));
    }

    /// Call `f` with each record from `from` to `to` whose CRC holds, with its offset. Past
    /// the most records read, the rest are counted as left out.
    fn each_record(&mut self, from: usize, to: usize, mut f: impl FnMut(&mut Self, usize, &'a [u8])) {
        let b = self.b;
        let mut at = from;
        while at < to && !self.too_big {
            if self.records >= self.max_records {
                self.past_the_limit(at, to);
                return;
            }
            let Some(n) = u16_at(b, at + 2).map(usize::from) else { break };
            let Some(rec) = b.get(at..at.saturating_add(n).min(to)).filter(|r| r.len() == n && n >= 10) else {
                // A length that doesn't fit: nothing after it can be found.
                self.records += 1;
                self.miss("damaged record");
                break;
            };
            self.records += 1;
            if crc_holds(rec) {
                f(self, at, rec);
            } else {
                self.miss("damaged record");
            }
            at += n;
        }
    }

    /// Count the records from `at` to `to` as left out, by their lengths alone.
    fn past_the_limit(&mut self, mut at: usize, to: usize) {
        let mut rest = 0usize;
        while at < to {
            rest += 1;
            // Each record is at least 10 bytes, so this ends within the file's size.
            match u16_at(self.b, at.saturating_add(2)).map(usize::from) {
                Some(n) if n >= 10 => at = at.saturating_add(n),
                _ => break,
            }
        }
        self.records = self.records.saturating_add(rest);
        *self.left_out.entry("records past the limit".into()).or_default() += rest;
    }

    /// The common part of an entity record, and a cursor at its own fields.
    fn head(&self, rec: &'a [u8]) -> Option<(Head, Cur<'a>)> {
        let body = rec.get(..rec.len().checked_sub(2)?)?;
        let mut c = Cur { b: body, i: 0 };
        let kind = c.u8()?;
        let flags = c.u8()?;
        let _len = c.u16()?;
        let layer = c.u16()?;
        let opts = c.u16()?;
        let second = if flags & 0x40 != 0 { c.u8()? } else { 0 };
        // Only the second flags seen in files are known.
        if second & !0x06 != 0 {
            return None;
        }
        let mut common = Vec::new();
        common.push(Tag::s(8, pick(&self.names.layers, layer).cloned().unwrap_or_else(|| "0".into())));
        if flags & 0x01 != 0 {
            common.push(Tag::i(62, i64::from(c.u8()?)));
        }
        if flags & 0x02 != 0 {
            let lt = match c.u16()? {
                0x7FFF => Some("BYLAYER".to_string()),
                0x7FFE => Some("BYBLOCK".to_string()),
                i => pick(&self.names.ltypes, i).cloned(),
            };
            common.extend(lt.map(|lt| Tag::s(6, lt)));
        }
        // A line or point keeps its points in 2D; the others have an elevation.
        let elevation = if flags & 0x04 != 0 && !matches!(kind, 1 | 2) { c.f64()? } else { 0.0 };
        if flags & 0x08 != 0 {
            common.push(Tag::f(39, c.f64()?));
        }
        if flags & 0x10 != 0 {
            return None;
        }
        let mut handle = None;
        if flags & 0x20 != 0 {
            handle = Some(c.handle()?);
        }
        let mut xdata = Vec::new();
        if second & 0x02 != 0 {
            let n = usize::from(c.u16()?);
            let data = c.bytes(n)?;
            xdata = self.xdata(data)?;
        }
        if second & 0x04 != 0 {
            let _word = c.u16()?;
        }
        if let Some(h) = handle {
            common.insert(0, Tag::s(5, h));
        }
        Some((Head { kind, flags, opts, elevation, common, xdata }, c))
    }

    /// Extended data: each item a code byte (the DXF group less 1000) and its value.
    fn xdata(&self, data: &[u8]) -> Option<Vec<Tag>> {
        let mut c = Cur { b: data, i: 0 };
        let mut out = Vec::new();
        while c.i < c.b.len() {
            let code = c.u8()?;
            let group = 1000 + i32::from(code);
            match code {
                0 => {
                    let n = usize::from(c.u8()?);
                    out.push(Tag::s(group, c.bytes(n).map(decode)?));
                }
                1 => out.push(Tag::s(group, pick(&self.names.apps, c.u16()?)?.clone())),
                2 => out.push(Tag::s(group, if c.u8()? == 0 { "{" } else { "}" })),
                10..=13 => {
                    let p = c.p3()?;
                    out.extend([Tag::f(group, p[0]), Tag::f(group + 10, p[1]), Tag::f(group + 20, p[2])]);
                }
                40..=42 => out.push(Tag::f(group, c.f64()?)),
                70 => out.push(Tag::i(group, i64::from(c.i16()?))),
                71 => out.push(Tag::i(group, i64::from(i32::from_le_bytes(c.u32()?.to_le_bytes())))),
                _ => return None,
            }
        }
        Some(out)
    }

    /// One entity: its groups added to `out`, or counted as left out.
    fn entity(&mut self, rec: &'a [u8], out: &mut Vec<Tag>) {
        let kind = rec.first().copied().unwrap_or(0);
        match self.head(rec).and_then(|(h, mut c)| self.fields(&h, &mut c).filter(|_| c.done()).map(|t| (h, t))) {
            Some((h, fields)) => {
                let n = out.len().saturating_add(1 + h.common.len() + fields.len() + h.xdata.len());
                if self.over(n) {
                    return;
                }
                out.extend([Tag::s(0, type_name(h.kind))]);
                out.extend(h.common);
                out.extend(fields);
                out.extend(h.xdata);
                self.read += 1;
            }
            None => self.miss(type_name(kind)),
        }
    }

    /// An entity's own groups, from its fields.
    fn fields(&self, h: &Head, c: &mut Cur<'_>) -> Option<Vec<Tag>> {
        let mut t = Vec::new();
        match h.kind {
            1 | 2 => line_or_point(h, c, &mut t)?,
            // CIRCLE, ARC
            3 | 8 => {
                pt(&mut t, 10, flat(c.p2()?, h.elevation));
                t.push(Tag::f(40, c.f64()?));
                if h.kind == 8 {
                    t.extend([Tag::f(50, c.f64()?.to_degrees()), Tag::f(51, c.f64()?.to_degrees())]);
                }
                allowed(h.opts, 0x01)?;
                extrusion(h, c, &mut t, 0x01)?;
            }
            // TRACE, SOLID
            9 | 11 => {
                for k in 0..4 {
                    pt(&mut t, 10 + k, flat(c.p2()?, h.elevation));
                }
                allowed(h.opts, 0x01)?;
                extrusion(h, c, &mut t, 0x01)?;
            }
            7 | 15 | 16 => self.text(h, c, &mut t)?,
            14 => self.insert(h, c, &mut t)?,
            17 => {
                allowed(h.opts, 0)?;
                let _first = c.u32()?;
            }
            19 => polyline(h, c, &mut t)?,
            20 => vertex(h, c, &mut t)?,
            23 => self.dimension(h, c, &mut t)?,
            _ => return None,
        }
        Some(t)
    }

    /// INSERT: the block's index, the insertion point, then scales, rotation, the array and
    /// the extrusion as its options say.
    fn insert(&self, h: &Head, c: &mut Cur<'_>, t: &mut Vec<Tag>) -> Option<()> {
        let block = c.u16()?;
        t.push(Tag::s(2, pick(&self.names.blocks, block)?.clone()));
        if h.flags & 0x80 != 0 {
            t.push(Tag::i(66, 1));
        }
        pt(t, 10, flat(c.p2()?, h.elevation));
        allowed(h.opts, 0x1FF)?;
        for (bit, code) in [(0x01, 41), (0x02, 42), (0x04, 50), (0x08, 43)] {
            if h.opts & bit != 0 {
                let v = c.f64()?;
                t.push(Tag::f(code, if code == 50 { v.to_degrees() } else { v }));
            }
        }
        for (bit, code) in [(0x10, 70), (0x20, 71)] {
            if h.opts & bit != 0 {
                t.push(Tag::i(code, i64::from(c.u16()?)));
            }
        }
        optional_reals(h, c, t, &[(0x40, 44), (0x80, 45)])?;
        extrusion(h, c, t, 0x100)
    }

    /// TEXT, ATTDEF and ATTRIB. An attribute's fields after its tag come one bit later than
    /// text's: its field length is the first.
    fn text(&self, h: &Head, c: &mut Cur<'_>, t: &mut Vec<Tag>) -> Option<()> {
        let z = h.elevation;
        let p = c.p2()?;
        t.extend([Tag::f(10, p[0]), Tag::f(20, p[1]), Tag::f(30, z), Tag::f(40, c.f64()?), Tag::s(1, c.text()?)]);
        let shift = if h.kind == 7 {
            0
        } else {
            if h.kind == 15 {
                t.push(Tag::s(3, c.text()?));
            }
            t.extend([Tag::s(2, c.text()?), Tag::i(70, i64::from(c.u8()?))]);
            // The field length's size is not known.
            allowed(h.opts, 0x3FE)?;
            1
        };
        allowed(h.opts >> shift, 0x1FF)?;
        let o = |bit: u16| h.opts & (bit << shift) != 0;
        for (bit, code) in [(0x01, 50), (0x02, 41), (0x04, 51)] {
            if o(bit) {
                let v = c.f64()?;
                t.push(Tag::f(code, if code == 41 { v } else { v.to_degrees() }));
            }
        }
        if o(0x08) {
            t.push(Tag::s(7, pick(&self.names.styles, c.u8()?)?.clone()));
        }
        for (bit, code) in [(0x10, 71), (0x20, 72)] {
            if o(bit) {
                t.push(Tag::i(code, i64::from(c.u8()?)));
            }
        }
        if o(0x40) {
            let p = c.p2()?;
            t.extend([Tag::f(11, p[0]), Tag::f(21, p[1]), Tag::f(31, z)]);
        }
        if o(0x80) {
            let p = c.p3()?;
            t.extend([Tag::f(210, p[0]), Tag::f(220, p[1]), Tag::f(230, p[2])]);
        }
        if o(0x100) {
            t.push(Tag::i(if h.kind == 7 { 73 } else { 74 }, i64::from(c.u8()?)));
        }
        Some(())
    }

    /// DIMENSION: its block, definition point, text midpoint, then its optional fields (the
    /// clone insertion point in 2D, the type, the text, the points 13 to 16, the rotation, the
    /// dimension style).
    fn dimension(&self, h: &Head, c: &mut Cur<'_>, t: &mut Vec<Tag>) -> Option<()> {
        let o = |bit: u16| h.opts & bit != 0;
        let block = c.u16()?;
        t.push(Tag::s(2, pick(&self.names.blocks, block)?.clone()));
        let p10 = c.p3()?;
        let p11 = c.p2()?;
        t.extend([Tag::f(10, p10[0]), Tag::f(20, p10[1]), Tag::f(30, p10[2]), Tag::f(11, p11[0]), Tag::f(21, p11[1]), Tag::f(31, h.elevation)]);
        // Only the fields seen in files: the measurement's other angles and the extrusion are
        // not known yet.
        allowed(h.opts, 0x817F)?;
        if o(0x01) {
            let p = c.p2()?;
            t.extend([Tag::f(12, p[0]), Tag::f(22, p[1]), Tag::f(32, h.elevation)]);
        }
        t.push(Tag::i(70, if o(0x02) { i64::from(c.u8()?) } else { 0 }));
        if o(0x04) {
            t.push(Tag::s(1, c.text()?));
        }
        for (bit, code) in [(0x08, 13), (0x10, 14), (0x20, 15)] {
            if o(bit) {
                let p = c.p3()?;
                t.extend([Tag::f(code, p[0]), Tag::f(code + 10, p[1]), Tag::f(code + 20, p[2])]);
            }
        }
        if o(0x40) {
            let p = c.p2()?;
            t.extend([Tag::f(16, p[0]), Tag::f(26, p[1]), Tag::f(36, h.elevation)]);
        }
        if o(0x100) {
            t.push(Tag::f(50, c.f64()?.to_degrees()));
        }
        if o(0x8000) {
            t.push(Tag::s(3, pick(&self.names.dimstyles, c.u16()?)?.clone()));
        }
        Some(())
    }
}

/// LINE and POINT: their points are 2D with the flag 0x04, else 3D.
fn line_or_point(h: &Head, c: &mut Cur<'_>, t: &mut Vec<Tag>) -> Option<()> {
    let line = h.kind == 1;
    for k in 0..if line { 2 } else { 1 } {
        let p = if h.flags & 0x04 != 0 { flat(c.p2()?, h.elevation) } else { c.p3()? };
        pt(t, 10 + k, p);
    }
    allowed(h.opts, if line { 0x01 } else { 0 })?;
    if line {
        extrusion(h, c, t, 0x01)?;
    }
    Some(())
}

/// POLYLINE: its flags, default widths, mesh counts, smooth type and extrusion.
fn polyline(h: &Head, c: &mut Cur<'_>, t: &mut Vec<Tag>) -> Option<()> {
    t.push(Tag::i(66, 1));
    pt(t, 10, [0.0, 0.0, h.elevation]);
    allowed(h.opts, 0x1FF)?;
    t.push(Tag::i(70, if h.opts & 0x01 != 0 { i64::from(c.u8()?) } else { 0 }));
    optional_reals(h, c, t, &[(0x02, 40), (0x04, 41)])?;
    for (bit, code) in [(0x08, 71), (0x10, 72), (0x20, 73), (0x40, 74)] {
        if h.opts & bit != 0 {
            t.push(Tag::i(code, i64::from(c.i16()?)));
        }
    }
    if h.opts & 0x80 != 0 {
        t.push(Tag::i(75, i64::from(c.u8()?)));
    }
    extrusion(h, c, t, 0x100)
}

/// VERTEX: its point, widths, bulge, flags and tangent direction.
fn vertex(h: &Head, c: &mut Cur<'_>, t: &mut Vec<Tag>) -> Option<()> {
    pt(t, 10, flat(c.p2()?, h.elevation));
    allowed(h.opts, 0x1F)?;
    optional_reals(h, c, t, &[(0x01, 40), (0x02, 41), (0x04, 42)])?;
    if h.opts & 0x08 != 0 {
        t.push(Tag::i(70, i64::from(c.u8()?)));
    }
    if h.opts & 0x10 != 0 {
        t.push(Tag::f(50, c.f64()?.to_degrees()));
    }
    Some(())
}

/// A point's three groups (`code`, `code + 10`, `code + 20`).
fn pt(t: &mut Vec<Tag>, code: i32, p: [f64; 3]) {
    t.extend([Tag::f(code, p[0]), Tag::f(code + 10, p[1]), Tag::f(code + 20, p[2])]);
}

/// A 2D point at the entity's elevation.
const fn flat(p: [f64; 2], z: f64) -> [f64; 3] {
    [p[0], p[1], z]
}

/// The reals whose option bits are set, each as its group.
fn optional_reals(h: &Head, c: &mut Cur<'_>, t: &mut Vec<Tag>, bits: &[(u16, i32)]) -> Option<()> {
    for &(bit, code) in bits {
        if h.opts & bit != 0 {
            t.push(Tag::f(code, c.f64()?));
        }
    }
    Some(())
}

/// The extrusion direction (210), if its option bit is set.
fn extrusion(h: &Head, c: &mut Cur<'_>, t: &mut Vec<Tag>, bit: u16) -> Option<()> {
    if h.opts & bit != 0 {
        pt(t, 210, c.p3()?);
    }
    Some(())
}

/// `Some` when `opts` sets no bit outside `known`.
fn allowed(opts: u16, known: u16) -> Option<()> {
    (opts & !known == 0).then_some(())
}

fn len<T>(v: &[T]) -> i64 {
    i64::try_from(v.len()).unwrap_or(i64::MAX)
}

/// True when a record's last two bytes are the CRC of the rest.
fn crc_holds(rec: &[u8]) -> bool {
    let Some(n) = rec.len().checked_sub(2) else { return false };
    let (Some(body), Some(crc)) = (rec.get(..n), u16_at(rec, n)) else { return false };
    draftcraft_dwg::crc::crc16(0xC0C1, body) == crc
}

#[cfg(test)]
#[path = "dwg_r12_tests.rs"]
mod tests;
