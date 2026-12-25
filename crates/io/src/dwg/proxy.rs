//! Objects of other applications in a DWG file: an ACAD_PROXY_ENTITY, or an entity of a class
//! DraftCraft doesn't decode that saved a drawing of itself (proxy graphics). The drawing keeps
//! one as the groups a DXF file has for it (DXF Reference, ACAD_PROXY_ENTITY): the graphics, the
//! class's own fields as the file stores them, and its references, so it draws, and saving
//! writes it back unchanged. The layout of the fields is the Open Design Alliance's public DWG
//! specification ("PROXY ENTITY").

use draftcraft_doc::RawTag;
use draftcraft_dwg::DwgVersion as V;
use draftcraft_dwg::file::{ObjectReader, ObjectRef};
use draftcraft_dwg::records::Result as DwgResult;

/// Most references kept of one object.
pub(super) const MAX_REFS: usize = 1 << 16;

/// The DXF type the drawing keeps such an entity as.
pub(crate) const PROXY_ENTITY: &str = "ACAD_PROXY_ENTITY";

/// The number a proxy names a drawing format by (DXF group 95's low word; the maintenance
/// release is its high word): AutoCAD's own numbering of its DWG formats.
pub(crate) fn format_number(ver: V) -> u32 {
    match ver {
        V::R13 => 19,
        V::R14 => 21,
        V::R2000 => 23,
        V::R2004 => 25,
        V::R2007 => 27,
        V::R2010 => 29,
        V::R2013 => 31,
        V::R2018 => 33,
    }
}

/// An entity's fields kept as the file stores them, read before its references.
pub(super) struct Fields {
    /// Its class's type number (DXF group 91).
    class: u32,
    /// The drawing format its fields are in (group 95).
    format: u32,
    /// 0 when they are DWG fields (group 70).
    original: u8,
    graphics: Vec<u8>,
    /// The fields, and how many bits of them there are (group 93).
    data: (Vec<u8>, usize),
}

/// The fields of entity `o`, when it is an ACAD_PROXY_ENTITY or an entity of a class with a
/// drawing of itself that DraftCraft doesn't read otherwise. `format` is the file's (group 95).
pub(super) fn fields(r: &mut ObjectReader, o: &ObjectRef, format: u32) -> DwgResult<Option<Fields>> {
    let graphics = r.graphics().unwrap_or_default();
    if o.type_name == PROXY_ENTITY {
        let class = r.bl()?;
        let format = if r.version() >= V::R2000 { r.bl()? } else { format };
        let original = if r.version() >= V::R2018 { u8::from(r.b()?) } else { 0 };
        let data = r.raw_fields()?;
        return Ok(Some(Fields { class, format, original, graphics, data }));
    }
    if o.type_code >= 500 && !graphics.is_empty() {
        let data = r.raw_fields()?;
        return Ok(Some(Fields { class: u32::from(o.type_code), format, original: 0, graphics, data }));
    }
    Ok(None)
}

impl Fields {
    /// The groups after the entity's own (`AcDbEntity`) ones, with `refs`, its references after
    /// the common ones (code, handle), as a DXF file has them.
    pub(super) fn tags(self, refs: &[(u8, u64)]) -> Vec<RawTag> {
        let tag = |code: i32, value: String| RawTag { code, value };
        let mut t = vec![tag(100, "AcDbProxyEntity".into()), tag(90, "498".into()), tag(91, self.class.to_string())];
        t.extend(draftcraft_doc::proxy_graphics_tags(&self.graphics));
        let (bytes, bits) = self.data;
        t.push(tag(93, bits.to_string()));
        t.extend(bytes.chunks(127).map(|c| tag(310, c.iter().map(|b| format!("{b:02X}")).collect())));
        for (code, h) in refs {
            let group = match code {
                2 => 350,
                3 => 360,
                5 => 340,
                _ => 330,
            };
            t.push(tag(group, format!("{h:X}")));
        }
        t.extend([tag(94, "0".into()), tag(95, self.format.to_string()), tag(70, self.original.to_string())]);
        t
    }
}

/// Keep the classes the drawing's proxies name (group 91), and the file's class order by which
/// saving renumbers them, as the DXF reader keeps a DXF file's.
pub(super) fn keep_classes(file: &draftcraft_dwg::file::DwgFile, d: &mut draftcraft_doc::Drawing) {
    use draftcraft_doc::EntityKind;
    let mut numbers: Vec<u32> = Vec::new();
    let stores = std::iter::once(&d.model).chain(d.layouts.iter().map(|l| &l.entities)).chain(d.blocks.values().map(|b| &b.entities));
    let entities = stores.flat_map(|s| s.iter()).filter_map(|e| match &e.kind {
        EntityKind::Unknown(u) if u.dxf_type == PROXY_ENTITY => Some(&u.tags),
        _ => None,
    });
    let objects = d.foreign.objects.iter().filter(|o| o.kind == PROXY_OBJECT).map(|o| &o.tags);
    for tags in entities.chain(objects) {
        // The proxy's own class number, after its subclass marker.
        let from = tags.iter().position(|t| t.code == 100 && t.value.starts_with("AcDbProxy")).unwrap_or(0);
        if let Some(n) = tags.iter().skip(from).find(|t| t.code == 91).and_then(|t| t.value.trim().parse::<u32>().ok())
            && !numbers.contains(&n)
        {
            numbers.push(n);
        }
    }
    if numbers.is_empty() {
        return;
    }
    let classes: Vec<draftcraft_dwg::file::ClassInfo> = file.classes().take(MAX_REFS).collect();
    let last = classes.iter().map(|c| usize::from(c.number)).max().unwrap_or(0);
    let mut order = vec![String::new(); last.saturating_sub(499).min(MAX_REFS)];
    for c in &classes {
        if let Some(slot) = usize::from(c.number).checked_sub(500).and_then(|i| order.get_mut(i)) {
            *slot = c.dxf_name.to_ascii_uppercase();
        }
    }
    let f = std::sync::Arc::make_mut(&mut d.foreign);
    for n in numbers {
        let Some(c) = classes.iter().find(|c| u32::from(c.number) == n) else { continue };
        let named = |t: &Vec<RawTag>| t.iter().any(|g| g.code == 1 && g.value.eq_ignore_ascii_case(&c.dxf_name));
        if !f.classes.iter().any(named) {
            f.classes.push(super::carry::class_tags(c));
        }
    }
    if f.class_order.is_empty() {
        f.class_order = order;
    }
}

/// The parts of an ACAD_PROXY_ENTITY's own groups (after its `AcDbProxyEntity` marker), for
/// writing it back.
pub(crate) struct Parts<'a> {
    pub class: i64,
    pub graphics_size: usize,
    /// The graphics, the data: their 310 groups.
    pub graphics: Vec<&'a str>,
    pub data_bits: usize,
    pub data: Vec<&'a str>,
    /// The references as (DWG code, handle in hexadecimal).
    pub refs: Vec<(u8, &'a str)>,
    pub format: i64,
    pub original: i64,
}

impl<'a> Parts<'a> {
    /// From the groups as (code, text, number); `None` without a class number.
    pub(crate) fn of(groups: impl Iterator<Item = (i32, &'a str, i64)>) -> Option<Parts<'a>> {
        #[derive(PartialEq)]
        enum In {
            Nothing,
            Graphics,
            Data,
        }
        let mut p =
            Parts { class: -1, graphics_size: 0, graphics: Vec::new(), data_bits: 0, data: Vec::new(), refs: Vec::new(), format: -1, original: -1 };
        let mut at = In::Nothing;
        let size = |v: i64| usize::try_from(v).unwrap_or(0);
        for (code, s, v) in groups.take(1 << 24) {
            match code {
                1000.. => break,
                91 => p.class = v,
                92 | 160 if at == In::Nothing && p.graphics.is_empty() => {
                    p.graphics_size = size(v).min(draftcraft_doc::MAX_PROXY_GRAPHICS);
                    at = In::Graphics;
                }
                93 => {
                    p.data_bits = size(v);
                    at = In::Data;
                }
                310 => match at {
                    In::Graphics => p.graphics.push(s),
                    In::Data => p.data.push(s),
                    In::Nothing => {}
                },
                330 | 340 | 350 | 360 if p.refs.len() < MAX_REFS => {
                    let c = match code {
                        350 => 2,
                        360 => 3,
                        340 => 5,
                        _ => 4,
                    };
                    p.refs.push((c, s));
                    at = In::Nothing;
                }
                94 => at = In::Nothing,
                95 => p.format = v,
                70 => p.original = v,
                _ => {}
            }
        }
        (p.class >= 0).then_some(p)
    }

    /// Whether its fields can be written into a DWG file of version `ver`: they are DWG fields
    /// (group 70 is 0) in that version's format (group 95's low word).
    pub(crate) fn writes_in(&self, ver: V) -> bool {
        self.original == 0 && self.format >= 0 && (self.format & 0xFFFF) == i64::from(format_number(ver)) && self.class >= 500
    }
}

/// Whether a DWG file of version `code` (`AC1032`) keeps the kept entity `u` (an
/// ACAD_PROXY_ENTITY whose fields are in that version's format).
pub fn dwg_writes_proxy(u: &draftcraft_doc::Unknown, code: &str) -> bool {
    u.proxy_fits_dwg(code)
}

/// The DXF type the drawing keeps an object of another application as.
pub(crate) const PROXY_OBJECT: &str = "ACAD_PROXY_OBJECT";

/// An object of a class DraftCraft doesn't decode (`o`, of type 500 and up), kept as the groups a
/// DXF file has for it (ACAD_PROXY_OBJECT): its fields as the file stores them and its
/// references, after the references every object starts with. `format` is the file's (group 95).
pub(super) fn object(
    r: &mut ObjectReader,
    o: &ObjectRef,
    format: u32,
) -> DwgResult<(draftcraft_dwg::file::Groups, draftcraft_dwg::file::CommonRefs)> {
    use draftcraft_dwg::file::XrValue;
    // An ACAD_PROXY_OBJECT of the file names its class, format and kind of fields first.
    let (class, format, original) = if o.type_name == PROXY_OBJECT {
        let class = r.bl()?;
        let format = if r.version() >= V::R2000 { r.bl()? } else { format };
        let original = if r.version() >= V::R2018 { u8::from(r.b()?) } else { 0 };
        (class, format, original)
    } else {
        (u32::from(o.type_code), format, 0)
    };
    let data = r.raw_fields()?;
    let refs = r.common_refs()?;
    let own = r.raw_references(MAX_REFS);
    let fields = Fields { class, format, original, graphics: Vec::new(), data };
    let mut tags = fields.tags(&own);
    // An object's groups: its own marker, and no graphics.
    if let Some(first) = tags.first_mut() {
        first.value = "AcDbProxyObject".into();
    }
    if let Some(t) = tags.iter_mut().find(|t| t.code == 90) {
        t.value = "499".into();
    }
    tags.retain(|t| t.code != 92 || t.value != "0");
    let items = tags.into_iter().map(|t| (u16::try_from(t.code).unwrap_or(0), XrValue::Str(t.value))).collect();
    Ok((draftcraft_dwg::file::Groups { kind: PROXY_OBJECT.into(), items }, refs))
}
