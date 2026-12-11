//! Texts saved as they were read. A justified TEXT, an attribute definition and a block
//! reference's attributes carry the start of their baseline (group 10), which AutoCAD computes
//! from its own fonts. The writers recompute it from DraftCraft's fonts when the stored point
//! looks stale (`dxf_write::common::text_insert`), and AutoCAD's fonts differ enough that some
//! unedited texts failed that test and moved. The readers mark each such entity with a
//! fingerprint of what it held; while the entity still holds the same, its stored point is
//! written as read.

use std::collections::BTreeMap;
use std::hash::{Hash, Hasher};

use draftcraft_doc::{Drawing, Entity, EntityKind, HAlign, Handle, VAlign};

/// Most entities marked in one drawing.
const MAX_MARKS: usize = 4_000_000;

fn fingerprint(kind: &EntityKind) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    format!("{kind:?}").hash(&mut h);
    h.finish()
}

/// Whether the writers would compute `e`'s baseline start rather than take the stored one.
fn has_computed_baseline(e: &Entity) -> bool {
    let justified = |t: &draftcraft_doc::Text| {
        t.align_pt.is_some() && !matches!((t.halign, t.valign), (HAlign::Left, VAlign::Baseline) | (HAlign::Aligned | HAlign::Fit, _))
    };
    match &e.kind {
        EntityKind::Text(t) => justified(t),
        EntityKind::AttDef(a) => justified(&a.text) || a.text.value.is_empty(),
        EntityKind::Insert(i) => i.attribs.iter().any(|a| justified(&a.text)),
        _ => false,
    }
}

/// Mark the texts of a drawing just read (see the module comment).
pub(crate) fn record(d: &mut Drawing) {
    let mut marks: BTreeMap<Handle, u64> = BTreeMap::new();
    let spaces = std::iter::once(&d.model).chain(d.layouts.iter().map(|l| &l.entities)).chain(d.blocks.values().map(|b| &b.entities));
    for e in spaces.flat_map(|s| s.iter()).filter(|e| has_computed_baseline(e)).take(MAX_MARKS) {
        marks.insert(e.handle, fingerprint(&e.kind));
    }
    if !marks.is_empty() {
        std::sync::Arc::make_mut(&mut d.foreign).texts_as_read = marks;
    }
}

/// Whether `e` holds what it held when its drawing was read: its texts' stored baseline starts
/// are then written as they are.
pub(crate) fn as_read(d: &Drawing, e: &Entity) -> bool {
    d.foreign.texts_as_read.get(&e.handle).is_some_and(|f| *f == fingerprint(&e.kind))
}
