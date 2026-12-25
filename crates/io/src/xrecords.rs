//! Extension records that travel with their object.
//!
//! A file keeps an object's XRECORDs in its extension dictionary, apart from the object. Kept that
//! way (in [`draftcraft_doc::foreign::Foreign`], by handle) a copy of the object would lose them, so reading
//! moves those holding plain values into [`draftcraft_doc::Common::xrecords`], and saving puts
//! them back. Dictionaries, other object types and records that refer to other objects stay where
//! the file had them. Records named `ACAD…`, `ACDB…` or `DRAFTCRAFT…` stay too: they belong to
//! features that read them where they are.
//!
//! A block definition's records (in its BLOCK_RECORD's extension dictionary) are handled the same
//! way, in [`draftcraft_doc::Block::xrecords`].

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use draftcraft_doc::foreign::{Foreign, ForeignKey, ForeignObject};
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
    // A record with its own extension dictionary or reactors keeps its place: those point at it.
    if o.tags.get(..marker)?.iter().any(|t| matches!(t.code, 102 | 360)) {
        return None;
    }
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

/// What an extension dictionary belongs to: an entity, or a block definition by its upper-case
/// name.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Owner {
    Entity(Handle),
    Block(String),
}

/// A block definition's key in [`draftcraft_doc::foreign::Foreign::records`].
fn block_key(name: &str) -> ForeignKey {
    ("BLOCK_RECORD".to_string(), name.to_ascii_uppercase())
}

/// The extension dictionary kept for an owner.
fn kept_dict(f: &Foreign, owner: &Owner) -> Option<Handle> {
    match owner {
        Owner::Entity(h) => f.entities.get(h),
        Owner::Block(n) => f.records.get(&block_key(n)),
    }
    .and_then(|x| x.xdict)
}

/// The entity stores of a drawing: model space, layouts and blocks.
fn stores(d: &Drawing) -> impl Iterator<Item = &EntityStore> {
    std::iter::once(&d.model).chain(d.layouts.iter().map(|l| &l.entities)).chain(d.blocks.values().map(|b| &b.entities))
}

fn set_records(d: &mut Drawing, all: BTreeMap<Owner, Vec<XRecord>>) {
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
    let mut records = BTreeMap::new();
    for (owner, r) in all {
        match owner {
            Owner::Entity(h) => {
                records.insert(h, r);
            }
            Owner::Block(n) => {
                if let Some(b) = d.blocks.values_mut().find(|b| b.name.to_ascii_uppercase() == n) {
                    Arc::make_mut(b).xrecords.extend(r);
                }
            }
        }
    }
    if records.is_empty() {
        return;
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

/// Where each object is in `objects`: the first one with a handle, as a search from the start
/// finds it.
fn positions(objects: &[ForeignObject]) -> HashMap<Handle, usize> {
    let mut at = HashMap::with_capacity(objects.len());
    for (i, o) in objects.iter().enumerate() {
        at.entry(o.handle).or_insert(i);
    }
    at
}

/// After reading: move the plain extension records of entities and block definitions onto them.
pub(crate) fn lift(d: &mut Drawing) {
    // Blocks first: few have a dictionary.
    let mut owners: Vec<Owner> = d
        .blocks
        .values()
        .filter(|b| d.foreign.records.get(&block_key(&b.name)).is_some_and(|x| x.xdict.is_some()))
        .map(|b| Owner::Block(b.name.to_ascii_uppercase()))
        .collect();
    if owners.is_empty() && d.foreign.entities.values().all(|x| x.xdict.is_none()) {
        return;
    }
    owners.extend(stores(d).flat_map(|s| s.iter()).filter(|e| d.foreign.entities.contains_key(&e.handle)).map(|e| Owner::Entity(e.handle)));
    let mut index: BTreeMap<Handle, &ForeignObject> = BTreeMap::new();
    for o in &d.foreign.objects {
        index.entry(o.handle).or_insert(o);
    }
    // A dictionary that more than one owner names stays where it is: moving its records to one of
    // them would take them from the others.
    let mut users: HashMap<Handle, usize> = HashMap::new();
    for x in d.foreign.entities.values().chain(d.foreign.records.values()).filter_map(|x| x.xdict) {
        let n = users.entry(x).or_insert(0);
        *n = n.saturating_add(1);
    }
    let mut records: BTreeMap<Owner, Vec<XRecord>> = BTreeMap::new();
    let mut gone = BTreeSet::new();
    // Dictionaries that lose entries, with their new groups; `None` for one left empty.
    let mut dicts: BTreeMap<Handle, (Owner, Option<Vec<RawTag>>)> = BTreeMap::new();
    for owner in owners {
        let Some(x) = kept_dict(&d.foreign, &owner) else { continue };
        if users.get(&x) != Some(&1) {
            continue;
        }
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
                        records.entry(owner.clone()).or_default().push(r);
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
        if records.contains_key(&owner) {
            dicts.insert(x, (owner, entries_left.then_some(kept)));
        }
    }
    if records.is_empty() {
        return;
    }
    let f = Arc::make_mut(&mut d.foreign);
    let at = positions(&f.objects);
    for (x, (owner, tags)) in dicts {
        match tags {
            Some(tags) => {
                if let Some(o) = at.get(&x).and_then(|&i| f.objects.get_mut(i)) {
                    o.tags = tags;
                }
            }
            None => {
                gone.insert(x);
                match owner {
                    Owner::Entity(h) => {
                        if let Some(extra) = f.entities.get_mut(&h) {
                            extra.xdict = None;
                            if extra.is_empty() {
                                f.entities.remove(&h);
                            }
                        }
                    }
                    Owner::Block(n) => {
                        let key = block_key(&n);
                        if let Some(extra) = f.records.get_mut(&key) {
                            extra.xdict = None;
                            if extra.is_empty() {
                                f.records.remove(&key);
                            }
                        }
                    }
                }
            }
        }
    }
    f.objects.retain(|o| !gone.contains(&o.handle));
    set_records(d, records);
}

/// For saving: the drawing with the records of each entity and block definition back in its
/// extension dictionary.
pub(crate) fn lower(d: &Drawing) -> Cow<'_, Drawing> {
    // An xref's objects and data are its own file's.
    let blocks = d.blocks.values().filter(|b| !b.xrecords.is_empty() && b.xref_path.is_none());
    let with: Vec<(Owner, &Vec<XRecord>)> = stores(d)
        .flat_map(|s| s.iter())
        .filter(|e| e.handle.0 != 0 && !e.common.xrecords.is_empty())
        .map(|e| (Owner::Entity(e.handle), &e.common.xrecords))
        .chain(blocks.map(|b| (Owner::Block(b.name.to_ascii_uppercase()), &b.xrecords)))
        .collect();
    if with.is_empty() {
        return Cow::Borrowed(d);
    }
    let mut out = d.clone();
    let mut added: Vec<ForeignObject> = Vec::new();
    // `added` goes in after the loop, so these positions hold throughout.
    let at = positions(&out.foreign.objects);
    for (owner, records) in with {
        let old = kept_dict(&out.foreign, &owner).and_then(|x| at.get(&x).map(|&i| (x, i)));
        let dict = match old {
            Some((x, _)) => x,
            None => out.new_handle(),
        };
        let mut entries = Vec::new();
        // Names the dictionary already has stay its own: a kept entry is never doubled.
        let mut names: BTreeSet<String> = old
            .and_then(|(_, i)| out.foreign.objects.get(i))
            .map(|o| o.tags.iter().filter(|t| t.code == 3).map(|t| t.value.to_ascii_uppercase()).collect())
            .unwrap_or_default();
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
        // A block record gets its handle when it is written: this one stands for it.
        let owned_by = match &owner {
            Owner::Entity(h) => *h,
            Owner::Block(_) => out.new_handle(),
        };
        let f = Arc::make_mut(&mut out.foreign);
        match old.and_then(|(_, i)| f.objects.get_mut(i)) {
            Some(o) => o.tags.extend(entries),
            None => {
                let mut tags = vec![tag(5, dict.hex()), tag(330, owned_by.hex()), tag(100, "AcDbDictionary"), tag(280, "1"), tag(281, "1")];
                tags.extend(entries);
                added.push(ForeignObject { handle: dict, kind: "DICTIONARY".into(), tags });
                let extra = match owner {
                    Owner::Entity(h) => f.entities.entry(h).or_default(),
                    Owner::Block(n) => {
                        let key = block_key(&n);
                        f.targets.insert(owned_by, key.clone());
                        f.records.entry(key).or_default()
                    }
                };
                extra.xdict = Some(dict);
            }
        }
    }
    Arc::make_mut(&mut out.foreign).objects.extend(added);
    Cow::Owned(out)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use super::*;
    use draftcraft_doc::foreign::ForeignExtra;
    use draftcraft_doc::geom::Vec3;
    use draftcraft_doc::{EntityKind, Line};

    const LINE: Handle = Handle(0x100);
    const OTHER: Handle = Handle(0x101);
    const DICT: Handle = Handle(0x200);

    fn xrecord(h: u64, before: Vec<RawTag>, data: Vec<RawTag>) -> ForeignObject {
        let mut tags = vec![tag(5, Handle(h).hex())];
        tags.extend(before);
        tags.extend([tag(330, DICT.hex()), tag(100, "AcDbXrecord"), tag(280, "1")]);
        tags.extend(data);
        ForeignObject { handle: Handle(h), kind: "XRECORD".into(), tags }
    }

    fn plain_record(h: u64) -> ForeignObject {
        xrecord(h, vec![], vec![tag(1, "value"), tag(70, "4")])
    }

    /// A drawing whose line names `DICT`, holding `entries` (key, object) and the objects.
    fn drawing(entries: &[(&str, u64)], objects: Vec<ForeignObject>) -> Drawing {
        let mut d = Drawing::default();
        d.model.push(Entity::new(LINE, EntityKind::Line(Line { a: Vec3::ZERO, b: Vec3::new(1.0, 0.0, 0.0) })));
        let mut tags = vec![tag(5, DICT.hex()), tag(330, LINE.hex()), tag(100, "AcDbDictionary"), tag(280, "0"), tag(281, "1")];
        for (k, h) in entries {
            tags.push(tag(3, *k));
            tags.push(tag(360, Handle(*h).hex()));
        }
        let f = Arc::make_mut(&mut d.foreign);
        f.objects.push(ForeignObject { handle: DICT, kind: "DICTIONARY".into(), tags });
        f.objects.extend(objects);
        f.entities.insert(LINE, ForeignExtra { xdict: Some(DICT), ..ForeignExtra::default() });
        d
    }

    fn line(d: &Drawing) -> Entity {
        d.model.iter().find(|e| e.handle == LINE).map(|e| Entity::clone(e)).unwrap()
    }

    fn dict_keys(d: &Drawing) -> Vec<String> {
        let o = d.foreign.objects.iter().find(|o| o.handle == DICT).unwrap();
        o.tags.iter().filter(|t| t.code == 3).map(|t| t.value.clone()).collect()
    }

    #[test]
    fn records_that_must_stay_stay() {
        let long = "K".repeat(MAX_KEY + 1);
        let entries = [
            ("ACAD_THING", 0x300),
            ("AcDb_Thing", 0x301),
            ("DraftCraft_Part", 0x302),
            ("REFERS", 0x303),
            ("POINTER", 0x304),
            ("OWNS", 0x305),
            ("", 0x306),
            (long.as_str(), 0x307),
            ("NESTED", 0x308),
            ("REACTED", 0x309),
        ];
        let objects = vec![
            plain_record(0x300),
            plain_record(0x301),
            plain_record(0x302),
            xrecord(0x303, vec![], vec![tag(330, "1F")]),
            xrecord(0x304, vec![], vec![tag(340, "1F")]),
            xrecord(0x305, vec![], vec![tag(360, "1F")]),
            plain_record(0x306),
            plain_record(0x307),
            xrecord(0x308, vec![tag(102, "{ACAD_XDICTIONARY"), tag(360, "400"), tag(102, "}")], vec![tag(1, "v")]),
            xrecord(0x309, vec![tag(102, "{ACAD_REACTORS"), tag(330, "401"), tag(102, "}")], vec![tag(1, "v")]),
        ];
        let mut d = drawing(&entries, objects);
        let before = d.foreign.clone();
        lift(&mut d);
        assert_eq!(d.foreign, before);
        assert!(line(&d).common.xrecords.is_empty());
    }

    #[test]
    fn a_mixed_dictionary_keeps_what_stays() {
        let mut d = drawing(&[("MOVE", 0x300), ("ACAD_KEEP", 0x301)], vec![plain_record(0x300), plain_record(0x301)]);
        lift(&mut d);
        let e = line(&d);
        assert_eq!(e.common.xrecords.len(), 1);
        assert_eq!(e.common.xrecords[0].key, "MOVE");
        assert_eq!(e.common.xrecords[0].tags, vec![tag(1, "value"), tag(70, "4")]);
        assert_eq!(dict_keys(&d), vec!["ACAD_KEEP".to_string()]);
        assert_eq!(d.foreign.entities.get(&LINE).and_then(|x| x.xdict), Some(DICT));
        assert!(d.foreign.objects.iter().all(|o| o.handle != Handle(0x300)));
        assert!(d.foreign.objects.iter().any(|o| o.handle == Handle(0x301)));
    }

    #[test]
    fn an_emptied_dictionary_goes() {
        let mut d = drawing(&[("MOVE", 0x300)], vec![plain_record(0x300)]);
        lift(&mut d);
        assert_eq!(line(&d).common.xrecords.len(), 1);
        assert!(d.foreign.objects.is_empty());
        assert!(d.foreign.entities.get(&LINE).and_then(|x| x.xdict).is_none());
    }

    #[test]
    fn a_shared_dictionary_stays() {
        let mut d = drawing(&[("MOVE", 0x300)], vec![plain_record(0x300)]);
        d.model.push(Entity::new(OTHER, EntityKind::Line(Line { a: Vec3::ZERO, b: Vec3::new(0.0, 1.0, 0.0) })));
        Arc::make_mut(&mut d.foreign).entities.insert(OTHER, ForeignExtra { xdict: Some(DICT), ..ForeignExtra::default() });
        let before = d.foreign.clone();
        lift(&mut d);
        assert_eq!(d.foreign, before);
        assert!(d.model.iter().all(|e| e.common.xrecords.is_empty()));
    }

    #[test]
    fn saving_puts_records_back_once() {
        let mut d = drawing(
            &[("MOVE", 0x300), ("ACAD_KEEP", 0x301), ("TWICE", 0x302)],
            vec![plain_record(0x300), plain_record(0x301), xrecord(0x302, vec![], vec![tag(340, "1F")])],
        );
        lift(&mut d);
        // A record named like an entry the dictionary kept is not written a second time.
        let mut e = line(&d);
        e.common.xrecords.push(XRecord { key: "twice".into(), cloning: 1, tags: vec![tag(1, "x")] });
        d.model = EntityStore::new();
        d.model.push(e);
        let out = lower(&d);
        let mut keys = dict_keys(&out);
        keys.sort();
        assert_eq!(keys, vec!["ACAD_KEEP".to_string(), "MOVE".to_string(), "TWICE".to_string()]);
        let mv = out
            .foreign
            .objects
            .iter()
            .find(|o| o.kind == "XRECORD" && o.tags.contains(&tag(330, DICT.hex())) && o.handle != Handle(0x301) && o.handle != Handle(0x302));
        assert!(mv.is_some());
    }

    #[test]
    fn a_block_definitions_records_survive_dxf_and_dwg_and_follow_its_name() {
        use draftcraft_doc::Block;
        let record =
            |key: &str, v: &str| XRecord { key: key.into(), cloning: 1, tags: vec![tag(1, v), tag(40, "12.7"), tag(90, "3"), tag(290, "1")] };
        let mut d = Drawing::new_metric();
        for (name, v) in [("P-104", "first"), ("Größe 2", "second"), ("PLAIN", "")] {
            let mut b = Block::new(name);
            let h = d.new_handle();
            b.entities.push(Entity::new(h, EntityKind::Line(Line { a: Vec3::ZERO, b: Vec3::new(1.0, 0.0, 0.0) })));
            if !v.is_empty() {
                b.xrecords = vec![record("DEV_PART", v), record("DEV_NC1", "kept")];
            }
            d.blocks.insert(name.into(), Arc::new(b));
        }
        let mut now = d.clone();
        for file in ["a.dxf", "a.dwg", "b.dxf", "b.dwg"] {
            now = crate::read(&crate::write(&now, file).unwrap(), file).unwrap();
            for (name, v) in [("P-104", "first"), ("Größe 2", "second")] {
                let b = now.blocks.get(name).unwrap_or_else(|| panic!("{file}: {name}"));
                let got: BTreeMap<&str, &XRecord> = b.xrecords.iter().map(|r| (r.key.as_str(), r)).collect();
                assert_eq!(got.len(), 2, "{file}: {name}");
                assert_eq!(got["DEV_PART"].tags[0], tag(1, v), "{file}: {name}");
                let number = |i: usize| got["DEV_PART"].tags[i].value.trim().parse::<f64>().unwrap();
                assert_eq!((number(1), number(2), number(3)), (12.7, 3.0, 1.0), "{file}: {name}");
            }
            assert!(now.blocks["PLAIN"].xrecords.is_empty(), "{file}");
            // Renamed, the block keeps its data.
            if file == "a.dwg" {
                let mut b = Block::clone(&now.blocks.remove("P-104").unwrap());
                b.name = "MOVED".into();
                now.blocks.insert("MOVED".into(), Arc::new(b));
                now = crate::read(&crate::write(&now, file).unwrap(), file).unwrap();
                assert_eq!(now.blocks["MOVED"].xrecords.len(), 2);
                let mut b = Block::clone(&now.blocks.remove("MOVED").unwrap());
                b.name = "P-104".into();
                now.blocks.insert("P-104".into(), Arc::new(b));
            }
        }
    }

    #[test]
    fn saving_makes_a_dictionary_owned_by_the_entity() {
        let mut d = Drawing::default();
        let mut e = Entity::new(LINE, EntityKind::Line(Line { a: Vec3::ZERO, b: Vec3::new(1.0, 0.0, 0.0) }));
        e.common.xrecords.push(XRecord { key: "PART".into(), cloning: 1, tags: vec![tag(1, "x")] });
        d.model.push(e);
        let out = lower(&d);
        let x = out.foreign.entities.get(&LINE).and_then(|x| x.xdict).unwrap();
        let dict = out.foreign.objects.iter().find(|o| o.handle == x).unwrap();
        assert!(dict.tags.contains(&tag(330, LINE.hex())));
        let r = out.foreign.objects.iter().find(|o| o.kind == "XRECORD").unwrap();
        assert!(r.tags.contains(&tag(330, x.hex())));
    }
}
