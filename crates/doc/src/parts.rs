//! Parts: blocks that say what a cutting machine, a nesting program or a parts list has to know.
//!
//! A part is a block definition that holds a [`draftcraft_part`] record (its mark, material,
//! thickness and so on) next to its geometry, and the NC1 file it came from when there is one. Each
//! block reference is a copy of it, with what belongs to that copy (how many to make) and a tag
//! with the mark. The records are XRECORDs ([`Block::xrecords`], [`crate::Common::xrecords`]) and
//! the tag is xdata, so DWG and DXF keep them, and other programs leave them alone.
//!
//! A plate's geometry lies flat on five layers named for what a machine does there ([`OUTSIDE`]
//! and the others). [`part_nc1`] writes a part as NC1: the very file it came from while nothing
//! changed, else a file made from the geometry.

mod draw;
mod loose;
mod write;

pub use draftcraft_part::{
    COPY_KEY, FIELDS, Field, Found, Group, KeptNc1, NC1_KEY, PART_KEY, Part, PartCopy, SolidCheck, TAG_APP, block_name, clean_text, field_name,
    file_name,
};
pub use draw::{ETCH, INSIDE, OUTSIDE, PUNCH, TEXT, ensure_part_layer, flat_objects};
pub use loose::close_loose;
pub use write::{JOIN_MM, Nc1Written, PlateShape, UNMARKED, outline_problem, part_from_header, part_nc1, plate_shape};

use std::sync::Arc;

use crate::{Block, Drawing, Entity, EntityKind, EntityStore, Insert, RawTag, XRecord};
use draftcraft_geom::Vec3;

fn groups(tags: &[RawTag]) -> Vec<Group> {
    tags.iter().map(|t| Group::new(t.code, t.value.clone())).collect()
}

fn tags(groups: Vec<Group>) -> Vec<RawTag> {
    groups.into_iter().map(|g| RawTag { code: g.code, value: g.value }).collect()
}

fn record<'a>(records: &'a [XRecord], key: &str) -> Option<&'a XRecord> {
    records.iter().find(|r| r.key.eq_ignore_ascii_case(key))
}

fn set_record(records: &mut Vec<XRecord>, key: &str, groups: Vec<Group>) {
    let r = XRecord { key: key.to_string(), cloning: 1, tags: tags(groups) };
    match records.iter_mut().find(|r| r.key.eq_ignore_ascii_case(key)) {
        Some(old) => *old = r,
        None => records.push(r),
    }
}

/// Whether a block is a part, one of a newer version or a damaged one included.
pub fn is_part(b: &Block) -> bool {
    record(&b.xrecords, PART_KEY).is_some()
}

/// The part a block is.
pub fn part_of(b: &Block) -> Option<Found<Part>> {
    record(&b.xrecords, PART_KEY).map(|r| Part::decode(&groups(&r.tags)))
}

pub fn set_part(b: &mut Block, part: &Part) {
    set_record(&mut b.xrecords, PART_KEY, part.encode());
}

/// The NC1 file a part keeps.
pub fn nc1_of(b: &Block) -> Option<Found<KeptNc1>> {
    record(&b.xrecords, NC1_KEY).map(|r| KeptNc1::decode(&groups(&r.tags)))
}

/// Keeps an NC1 file with a part; false when it is too long.
pub fn set_nc1(b: &mut Block, kept: &KeptNc1) -> bool {
    let Some(g) = kept.encode() else { return false };
    set_record(&mut b.xrecords, NC1_KEY, g);
    true
}

/// What belongs to one copy of a part.
pub fn copy_of(e: &Entity) -> Option<Found<PartCopy>> {
    record(&e.common.xrecords, COPY_KEY).map(|r| PartCopy::decode(&groups(&r.tags)))
}

pub fn set_copy(e: &mut Entity, copy: &PartCopy) {
    set_record(&mut e.common.xrecords, COPY_KEY, copy.encode());
}

/// How many of a part a copy asks for: 1 when it doesn't say.
pub fn quantity_of(e: &Entity) -> i64 {
    copy_of(e).and_then(Found::read).map_or(1, |c| c.quantity)
}

/// The mark an object is tagged with.
pub fn mark_of(e: &Entity) -> Option<String> {
    if e.common.xdata.is_empty() { None } else { draftcraft_part::tagged(&groups(&e.common.xdata)) }
}

/// Tags an object with a part's mark, or takes its tag away.
pub fn set_mark(e: &mut Entity, mark: Option<&str>) {
    let mut g = draftcraft_part::untagged(&groups(&e.common.xdata));
    g.extend(mark.map(draftcraft_part::tag).unwrap_or_default());
    e.common.xdata = tags(g);
}

/// The part an object is a copy of.
pub fn part_block<'a>(d: &'a Drawing, e: &Entity) -> Option<&'a Arc<Block>> {
    match &e.kind {
        EntityKind::Insert(i) => d.block(&i.block).filter(|b| is_part(b)),
        _ => None,
    }
}

/// The part and its reference when the drawing holds nothing else in model space.
pub fn single_part(d: &Drawing) -> Option<(&Entity, &Arc<Block>)> {
    let e = d.model.iter().next().filter(|_| d.model.len() == 1)?;
    part_block(d, e).map(|b| (&**e, b))
}

/// A copy of the part `b` at `at`, at its true size in `d`, tagged with its mark. The caller gives
/// it a handle.
pub fn part_reference(d: &Drawing, b: &Block, at: Vec3, quantity: i64) -> Entity {
    let k = d.insertion_factor(b.units);
    let ins = Insert { block: b.name.clone(), insert: at, scale: Vec3::new(k, k, k), ..Insert::default() };
    let mut e = Entity::new(crate::Handle(0), EntityKind::Insert(ins));
    let mark = part_of(b).and_then(Found::read).map(|p| p.mark);
    set_mark(&mut e, mark.as_deref());
    let mut copy = PartCopy::default();
    if copy.set_quantity(quantity).is_ok() {
        set_copy(&mut e, &copy);
    }
    e
}

/// Millimetres in one unit of a block's geometry (the drawing's unit when the block has none).
pub fn block_mm(d: &Drawing, b: &Block) -> f64 {
    d.insertion_factor(b.units) * d.mm_per_unit()
}

/// Whether two blocks' objects are the same shapes on the same layers, handles and looks aside.
pub fn same_shape(a: &EntityStore, b: &EntityStore) -> bool {
    a.len() == b.len() && a.iter().zip(b.iter()).all(|(x, y)| x.common.layer.eq_ignore_ascii_case(&y.common.layer) && same_kind(&x.kind, &y.kind))
}

/// Whether two blocks are the same part: the same data and the same shape.
pub fn same_part(a: &Block, b: &Block) -> bool {
    part_of(a) == part_of(b) && same_shape(&a.entities, &b.entities)
}

/// After a part's geometry was edited (`old` is the block before): the NC1 file it keeps no longer
/// describes it.
pub fn mark_reshaped(old: &Block, b: &mut Block) {
    if let Some(Found::Read(mut k)) = nc1_of(b)
        && !k.changed
        && !same_shape(&old.entities, &b.entities)
    {
        k.changed = true;
        set_nc1(b, &k);
    }
}

/// Which of a part's exploded objects is its outline: the largest closed contour on the
/// [`OUTSIDE`] layer, else the largest closed contour, else the first object.
pub fn outline_index(objects: &[Entity]) -> Option<usize> {
    let largest = |only_outside: bool| {
        objects
            .iter()
            .enumerate()
            .filter(|(_, e)| !only_outside || e.common.layer.eq_ignore_ascii_case(OUTSIDE))
            .filter_map(|(i, e)| write::closed_area(&e.kind).map(|a| (i, a)))
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    };
    largest(true).or_else(|| largest(false)).or((!objects.is_empty()).then_some(0))
}

/// What a solid measures, to tell a changed one ([`KeptNc1::solid`]).
pub fn solid_check(k: &EntityKind) -> Option<SolidCheck> {
    match k {
        EntityKind::Solid3d(s) => Some(SolidCheck { faces: s.faces, edges: s.edges, volume: s.volume }),
        _ => None,
    }
}

/// Whether two objects are the same geometry, to within what saving a drawing changes.
fn same_kind(a: &EntityKind, b: &EntityKind) -> bool {
    match (solid_check(a), solid_check(b)) {
        (Some(x), Some(y)) => x.agrees(&y),
        (None, None) => std::mem::discriminant(a) == std::mem::discriminant(b) && same_numbers(&format!("{a:?}"), &format!("{b:?}")),
        _ => false,
    }
}

/// Whether two debug texts are the same but for numbers that differ by rounding.
fn same_numbers(a: &str, b: &str) -> bool {
    fn split(s: &str) -> Vec<&str> {
        let mut out = Vec::new();
        let (mut start, mut in_num) = (0, false);
        for (i, c) in s.char_indices() {
            let num = c.is_ascii_digit() || c == '-' || (in_num && matches!(c, '.' | 'e' | 'E' | '+'));
            if num != in_num {
                out.extend(s.get(start..i));
                (start, in_num) = (i, num);
            }
        }
        out.extend(s.get(start..));
        out
    }
    let near = |m: f64, n: f64| (m - n).abs() <= 1e-6 + 1e-9 * m.abs().max(n.abs());
    let (x, y) = (split(a), split(b));
    x.len() == y.len() && x.iter().zip(&y).all(|(p, q)| p == q || matches!((p.parse(), q.parse()), (Ok(m), Ok(n)) if near(m, n)))
}

#[cfg(test)]
mod tests;
