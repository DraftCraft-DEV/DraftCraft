//! ACAD_PROXY_ENTITY: an entity of another application, kept as read, written back as the object
//! of its class it was in the file it came from (Open Design Alliance specification, "PROXY
//! ENTITY"): its drawing of itself, its fields as that file stored them, its references.

use draftcraft_dwg::compose::ObjectWriter;

use super::Cx;
use super::common::{bytes_of, entity_start};
use super::rec::{Rec, hex, text};
use crate::dwg::proxy::Parts;

/// The class's own fields can be written only into a file of the format they are in (group 95's
/// low word), only when they are DWG fields (group 70 is 0), and, from AutoCAD 2007, only when
/// they end with the flag of the object's text (a reader takes the last bit for it).
fn fields<'a>(cx: &Cx<'_>, r: &Rec<'a>, marker: &str) -> Option<(Parts<'a>, u16, Vec<u8>, usize)> {
    let parts = Parts::of(r.sub(marker).0.iter().map(|t| (t.code, text(t), t.i64())))?;
    if !parts.writes_in(cx.ver) {
        return None;
    }
    let class = u16::try_from(parts.class).ok().filter(|n| *n >= 500 && cx.classes.values().any(|c| c == n))?;
    let data: Vec<u8> = parts.data.iter().flat_map(|h| bytes_of(h)).collect();
    let bits = parts.data_bits.min(data.len().saturating_mul(8));
    if cx.ver.has_string_stream() && !draftcraft_doc::proxy_string_tail_fits(&data, bits) {
        return None;
    }
    Some((parts, class, data, bits))
}

/// An ACAD_PROXY_ENTITY written as the object of its class, when its fields can be ([`fields`]).
pub(super) fn entity(cx: &Cx<'_>, r: &Rec<'_>) -> Option<ObjectWriter> {
    let (parts, class, data, bits) = fields(cx, r, "AcDbProxyEntity")?;
    let mut w = cx.writer(class, r);
    let graphics: Vec<u8> = parts.graphics.iter().flat_map(|h| bytes_of(h)).take(parts.graphics_size).collect();
    let mut start = entity_start(cx, r);
    start.graphics = (!graphics.is_empty()).then_some(graphics.as_slice());
    w.entity(&start);
    w.raw_fields(&data, bits);
    for (code, h) in &parts.refs {
        w.reference_coded(*code, cx.known(hex(h)));
    }
    Some(w)
}

/// ACAD_PROXY_OBJECT: an object of another application, kept as read, written back as the object
/// of its class it was, as [`entity`] writes an entity.
pub(super) fn object(cx: &Cx<'_>, r: &Rec<'_>) -> Option<ObjectWriter> {
    let (parts, class, data, bits) = fields(cx, r, "AcDbProxyObject")?;
    let mut w = cx.writer(class, r);
    w.object(r.owner, &r.reactors, r.xdict);
    w.raw_fields(&data, bits);
    for (code, h) in &parts.refs {
        w.reference_coded(*code, cx.known(hex(h)));
    }
    Some(w)
}
