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

/// A hash of what `e`'s computed baseline starts depend on: the entity itself and the
/// definition of each text style its texts use (a redefined font moves them).
fn fingerprint(d: &Drawing, e: &Entity) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    format!("{:?}", e.kind).hash(&mut h);
    let style = |name: &str, h: &mut std::collections::hash_map::DefaultHasher| match d.text_style(name) {
        Some(s) => {
            true.hash(h);
            s.font.hash(h);
            s.big_font.hash(h);
            s.width_factor.to_bits().hash(h);
            s.oblique.to_bits().hash(h);
            (s.backwards, s.upside_down, s.vertical).hash(h);
        }
        None => false.hash(h),
    };
    match &e.kind {
        EntityKind::Text(t) => style(&t.style, &mut h),
        EntityKind::AttDef(a) => style(&a.text.style, &mut h),
        EntityKind::Insert(i) => i.attribs.iter().for_each(|a| style(&a.text.style, &mut h)),
        _ => {}
    }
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
        marks.insert(e.handle, fingerprint(d, e));
    }
    if !marks.is_empty() {
        std::sync::Arc::make_mut(&mut d.foreign).texts_as_read = marks;
    }
}

/// Whether `e` holds what it held when its drawing was read: its texts' stored baseline starts
/// are then written as they are.
pub(crate) fn as_read(d: &Drawing, e: &Entity) -> bool {
    d.foreign.texts_as_read.get(&e.handle).is_some_and(|f| *f == fingerprint(d, e))
}

#[cfg(test)]
mod tests {
    use super::*;
    use draftcraft_doc::{Attrib, Common, Insert, Space, Text, TextStyle};
    use draftcraft_geom::Vec3;

    fn right_justified() -> Text {
        Text {
            insert: Vec3::new(1.0, 0.0, 0.0),
            align_pt: Some(Vec3::new(10.0, 0.0, 0.0)),
            height: 2.5,
            value: "NOTE".into(),
            rotation: 0.0,
            width_factor: 1.0,
            oblique: 0.0,
            style: "Notes".into(),
            halign: HAlign::Right,
            valign: VAlign::Baseline,
            backwards: false,
            upside_down: false,
        }
    }

    /// A drawing with a right-justified text and a block reference with such an attribute,
    /// both in style "Notes", marked as just read.
    fn drawing() -> (Drawing, Handle, Handle) {
        let mut d = Drawing::new_metric();
        d.text_styles.push(TextStyle { name: "Notes".into(), font: "Narrow".into(), ..TextStyle::default() });
        let text = d.add(&Space::Model, Common::default(), EntityKind::Text(right_justified())).unwrap();
        let attrib = Attrib {
            tag: "TAG".into(),
            text: right_justified(),
            invisible: false,
            constant: false,
            prompt: String::new(),
            props: Default::default(),
            multiline: None,
            modes: Default::default(),
        };
        let insert = Insert { block: "B".into(), attribs: vec![attrib], ..Insert::default() };
        let insert = d.add(&Space::Model, Common::default(), EntityKind::Insert(insert)).unwrap();
        record(&mut d);
        (d, text, insert)
    }

    fn marked(d: &Drawing, h: Handle) -> bool {
        as_read(d, d.entity(h).unwrap())
    }

    #[test]
    fn unchanged_texts_are_as_read() {
        let (d, text, insert) = drawing();
        assert!(marked(&d, text));
        assert!(marked(&d, insert));
    }

    #[test]
    fn redefining_the_style_font_ends_as_read() {
        let (mut d, text, insert) = drawing();
        d.text_styles.iter_mut().filter(|s| s.name == "Notes").for_each(|s| s.font = "Wide".into());
        assert!(!marked(&d, text));
        assert!(!marked(&d, insert));
    }

    #[test]
    fn redefining_the_style_width_ends_as_read() {
        let (mut d, text, _) = drawing();
        d.text_styles.iter_mut().filter(|s| s.name == "Notes").for_each(|s| s.width_factor = 2.0);
        assert!(!marked(&d, text));
    }
}
