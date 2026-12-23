//! Extension records that travel with their object.
//!
//! A file keeps an object's XRECORDs in its extension dictionary, apart from the object. Kept that
//! way (in [`draftcraft_doc::Foreign`], by handle) a copy of the object would lose them, so reading
//! moves those holding plain values into [`draftcraft_doc::Common::xrecords`], and saving puts
//! them back. Dictionaries, other object types and records that refer to other objects stay where
//! the file had them. Records named `ACAD…`, `ACDB…` or `DRAFTCRAFT…` stay too: they belong to
//! features that read them where they are.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use draftcraft_doc::foreign::ForeignObject;
use draftcraft_doc::{Drawing, Entity, EntityStore, Handle, RawTag, XRecord};

/// The longest record name written or moved (a DXF symbol name).
const MAX_KEY: usize = 255;

fn tag(code: i32, value: impl Into<String>) -> RawTag {
    RawTag { code, value: value.into() }
}

fn handle_of(t: &RawTag) -> Option<Handle> {
    Handle::parse_hex(t.value.trim())
}

fn movable_key(key: &str) -> bool {
    let k = key.to_ascii_uppercase();
    !k.is_empty() && k.len() <= MAX_KEY && !["ACAD", "ACDB", "DRAFTCRAFT"].iter().any(|p| k.starts_with(p))
}

/// The record `o` holds, when it is an XRECORD of plain values.
fn plain(key: &str, o: &ForeignObject) -> Option<XRecord> {
    if !o.kind.eq_ignore_ascii_case("XRECORD") {
        return None;
    }
    let marker = o.tags.iter().position(|t| t.code == 100 && t.value.trim().eq_ignore_ascii_case("AcDbXrecord"))?;
    let mut data = o.tags.get(marker.saturating_add(1)..)?;
    let mut cloning = 1;
    if let Some((first, rest)) = data.split_first().filter(|(f, _)| f.code == 280) {
        cloning = first.value.trim().parse().unwrap_or(1);
        data = rest;
    }
    // Groups that are handles, and xdata on the record itself, can't be copied as plain values.
    let refers = |c: i32| matches!(c, 5 | 105 | 320..=369 | 390..=399 | 480..=481 | 1000..);
    (!data.iter().any(|t| refers(t.code))).then(|| XRecord { key: key.to_string(), cloning, tags: data.to_vec() })
}

/// The entity stores of a drawing: model space, layouts and blocks.
fn stores(d: &Drawing) -> impl Iterator<Item = &EntityStore> {
    std::iter::once(&d.model).chain(d.layouts.iter().map(|l| &l.entities)).chain(d.blocks.values().map(|b| &b.entities))
}

fn set_records(d: &mut Drawing, mut records: BTreeMap<Handle, Vec<XRecord>>) {
    fn apply(s: &mut EntityStore, records: &mut BTreeMap<Handle, Vec<XRecord>>) {
        if !s.iter().any(|e| records.contains_key(&e.handle)) {
            return;
        }
        let mut out = EntityStore::new();
        for e in s.iter() {
            let mut e = Entity::clone(e);
            if let Some(r) = records.remove(&e.handle) {
                e.common.xrecords.extend(r);
            }
            out.push(e);
        }
        *s = out;
    }
    apply(&mut d.model, &mut records);
    for l in &mut d.layouts {
        apply(&mut l.entities, &mut records);
    }
    let names: Vec<String> =
        d.blocks.iter().filter(|(_, b)| b.entities.iter().any(|e| records.contains_key(&e.handle))).map(|(n, _)| n.clone()).collect();
    for n in names {
        if let Some(b) = d.blocks.get_mut(&n) {
            apply(&mut Arc::make_mut(b).entities, &mut records);
        }
    }
}

/// After reading: move the plain extension records of entities onto the entities.
pub(crate) fn lift(d: &mut Drawing) {
    if d.foreign.entities.values().all(|x| x.xdict.is_none()) {
        return;
    }
    let mut index: BTreeMap<Handle, &ForeignObject> = BTreeMap::new();
    for o in &d.foreign.objects {
        index.entry(o.handle).or_insert(o);
    }
    let mut records: BTreeMap<Handle, Vec<XRecord>> = BTreeMap::new();
    let mut gone = BTreeSet::new();
    // Dictionaries that lose entries, with their new groups; `None` for one left empty.
    let mut dicts: BTreeMap<Handle, (Handle, Option<Vec<RawTag>>)> = BTreeMap::new();
    for e in stores(d).flat_map(|s| s.iter()) {
        let Some(x) = d.foreign.entities.get(&e.handle).and_then(|x| x.xdict) else { continue };
        let Some(dict) = index.get(&x).filter(|o| o.kind.eq_ignore_ascii_case("DICTIONARY")) else { continue };
        let mut kept = Vec::new();
        let mut entries_left = false;
        let mut tags = dict.tags.iter().peekable();
        while let Some(t) = tags.next() {
            if t.code == 3
                && let Some(to) = tags.next_if(|n| matches!(n.code, 350 | 360))
            {
                let target = handle_of(to).filter(|h| !gone.contains(h));
                let record = target.filter(|_| movable_key(&t.value)).and_then(|h| index.get(&h).and_then(|o| plain(&t.value, o)).map(|r| (h, r)));
                match record {
                    Some((h, r)) => {
                        gone.insert(h);
                        records.entry(e.handle).or_default().push(r);
                    }
                    None => {
                        entries_left = true;
                        kept.push(t.clone());
                        kept.push(to.clone());
                    }
                }
                continue;
            }
            kept.push(t.clone());
        }
        if records.contains_key(&e.handle) {
            dicts.insert(x, (e.handle, entries_left.then_some(kept)));
        }
    }
    if records.is_empty() {
        return;
    }
    let f = Arc::make_mut(&mut d.foreign);
    for (x, (entity, tags)) in dicts {
        match tags {
            Some(tags) => {
                if let Some(o) = f.objects.iter_mut().find(|o| o.handle == x) {
                    o.tags = tags;
                }
            }
            None => {
                gone.insert(x);
                if let Some(extra) = f.entities.get_mut(&entity) {
                    extra.xdict = None;
                    if extra.is_empty() {
                        f.entities.remove(&entity);
                    }
                }
            }
        }
    }
    f.objects.retain(|o| !gone.contains(&o.handle));
    set_records(d, records);
}

/// For saving: the drawing with each entity's records back in its extension dictionary.
pub(crate) fn lower(d: &Drawing) -> Cow<'_, Drawing> {
    let with: Vec<(Handle, &Vec<XRecord>)> = stores(d)
        .flat_map(|s| s.iter())
        .filter(|e| e.handle.0 != 0 && !e.common.xrecords.is_empty())
        .map(|e| (e.handle, &e.common.xrecords))
        .collect();
    if with.is_empty() {
        return Cow::Borrowed(d);
    }
    let mut out = d.clone();
    let mut added: Vec<ForeignObject> = Vec::new();
    for (entity, records) in with {
        let old = out.foreign.entities.get(&entity).and_then(|x| x.xdict).filter(|x| out.foreign.objects.iter().any(|o| o.handle == *x));
        let dict = old.unwrap_or_else(|| out.new_handle());
        let mut entries = Vec::new();
        let mut names = BTreeSet::new();
        for r in records.iter().filter(|r| !r.key.is_empty() && r.key.len() <= MAX_KEY) {
            if !names.insert(r.key.to_ascii_uppercase()) {
                continue;
            }
            let h = out.new_handle();
            let mut tags = vec![tag(5, h.hex()), tag(330, dict.hex()), tag(100, "AcDbXrecord"), tag(280, r.cloning.to_string())];
            tags.extend(r.tags.iter().cloned());
            added.push(ForeignObject { handle: h, kind: "XRECORD".into(), tags });
            entries.push(tag(3, r.key.clone()));
            entries.push(tag(360, h.hex()));
        }
        let f = Arc::make_mut(&mut out.foreign);
        match f.objects.iter_mut().find(|o| Some(o.handle) == old) {
            Some(o) => o.tags.extend(entries),
            None => {
                let mut tags = vec![tag(5, dict.hex()), tag(330, entity.hex()), tag(100, "AcDbDictionary"), tag(280, "1"), tag(281, "1")];
                tags.extend(entries);
                added.push(ForeignObject { handle: dict, kind: "DICTIONARY".into(), tags });
                f.entities.entry(entity).or_default().xdict = Some(dict);
            }
        }
    }
    Arc::make_mut(&mut out.foreign).objects.extend(added);
    Cow::Owned(out)
}
