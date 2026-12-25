//! Parts (`draftcraft_doc::parts`): blocks that hold what a cutting machine or a nesting program
//! has to know about them.
//!
//! - MAKEPART makes a part of drawn objects, or puts the edited outline of an exploded part back
//!   into the part, so that every copy of it follows.
//! - PARTDATA reads and sets the data of parts, and of single copies.
//! - NC1IN brings NC1 files in as parts, laid out in a grid.
//!
//! NC1OUT (`nc1out.rs`) writes parts as NC1 files. EXPLODE, MIRROR, PURGE, REFEDIT, the Block
//! Editor and pasting know parts through the helpers here.

mod nc1in;
mod place;

pub(super) use nc1in::{is_nc1_name, resize};

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use draftcraft_doc::parts::{self, FIELDS, Field, Found, INSIDE, OUTSIDE, Part, PartCopy};
use draftcraft_doc::{Block, Drawing, Entity, EntityKind, EntityStore, Handle, Insert};
use draftcraft_geom::{Mat3, Vec2, Vec3};
use serde_json::{Map, Value, json};

use super::machines::{SelOutcome, SelectPhase};
use super::{CommandSpec, bad, bool_or, point_param, str_param, targets};
use crate::{Accept, Input, Interactive, Prompt, Result, Session, Step};

pub fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("makepart", "Make Part...", run_makepart)
            .menu(&["Modify", "Part", "Make Part..."])
            .params("{handles?, mark?, newPart?: bool, redefine?: bool (the objects are the new shape of the part `mark`, also when they carry no tag), quantity?: (default 1), layers?: bool (default true), base?: [x, y], and any part field: material?, grade?, thickness? (drawing units), grain? (degrees), mayRotate?, mayMirror?, priority?, order?, drawing?, phase?, revision?, profile?} → {part, block, insert, redefined, copies, message}: makes a part (a block with part data) of the objects, in their place. Objects exploded from a part (EXPLODE tags its outline with the part's mark) become that part's new shape and every other copy follows, unless `newPart` or another `mark` is given: then they are a separate part. `layers`: the outline goes on layer CUT-EXTERNAL and the closed contours inside it on CUT-INTERNAL")
            .interactive(|_| Ok(Box::new(MakePartM::default()))),
        CommandSpec::new("partdata", "Part Data...", run_partdata)
            .menu(&["Modify", "Part", "Part Data..."])
            .params("{handles?: copies of parts (default: the selected ones, else every part of the drawing), blocks?: [names], set?: {field: value, or null to clear it}, quantity?: how many of each of the copies} → {parts: [{block, mark, copies, handles, quantity, fields: {mark, material, grade, thickness (drawing units), grain, mayRotate, mayMirror, priority, order, drawing, phase, revision, profile, code}, nc1: \"original\" | \"changed\" | null, problem?}], common: {field: value}, varies: [fields], changed: bool}: reads the data of parts, and sets it with `set` and `quantity` (one undo step). `code` says what the geometry is and is read only")
            .interactive(|_| Ok(Box::new(PartDataM::default()))),
        nc1in::spec(),
    ]
}

/// The part a readable part block is; the reason when its data can't be read.
fn read_part(b: &Block) -> std::result::Result<Part, String> {
    match parts::part_of(b) {
        Some(Found::Read(p)) => Ok(p),
        Some(Found::Newer(v)) => {
            Err(format!("{} was made by a newer version of DraftCraft (part data version {v}); its data is kept as it is", b.name))
        }
        Some(Found::Damaged(e)) => Err(format!("the part data of {} is damaged ({e}); it is kept as it is", b.name)),
        None => Err(format!("{} is not a part", b.name)),
    }
}

/// The block of the part with this mark: the one named after it when several have the mark.
fn find_part(d: &Drawing, mark: &str) -> Option<String> {
    let has = |b: &Block| read_part(b).is_ok_and(|p| p.mark.eq_ignore_ascii_case(mark));
    d.block(mark).filter(|b| has(b)).or_else(|| d.blocks.values().find(|b| has(b))).map(|b| b.name.clone())
}

/// How many of `hs` are copies of a part that must not be mirrored.
pub(crate) fn unmirrorable(d: &Drawing, hs: &[Handle]) -> usize {
    let must_not = |b: &Arc<Block>| read_part(b).is_ok_and(|p| !p.may_mirror);
    hs.iter().filter(|h| d.entity(**h).and_then(|e| parts::part_block(d, e)).is_some_and(must_not)).count()
}

/// Tags the outline among a part's exploded objects with its mark, so that MAKEPART knows it.
pub(crate) fn tag_exploded(b: &Block, reference: &Entity, pieces: &mut [Entity]) {
    if !parts::is_part(b) {
        return;
    }
    let mark = read_part(b).ok().map(|p| p.mark).or_else(|| parts::mark_of(reference));
    if let (Some(mark), Some(e)) = (mark, parts::outline_index(pieces).and_then(|i| pieces.get_mut(i))) {
        parts::set_mark(e, Some(&mark));
    }
}

/// Which parts of `src` got another name in the drawing because a different part has theirs, for
/// the note that says so.
pub(crate) fn renamed_note(src: &Drawing, renames: &BTreeMap<String, String>) -> Option<String> {
    let list: Vec<String> = renames
        .iter()
        .filter(|(from, to)| from != to && src.blocks.get(*from).is_some_and(|b| parts::is_part(b)))
        .take(10)
        .map(|(from, to)| format!("{from} came in as {to}"))
        .collect();
    (!list.is_empty()).then(|| format!("The drawing has a different part of the same name: {}.", list.join(", ")))
}

/// Says that parts which must not be mirrored are being mirrored.
pub(crate) fn warn_mirrored(s: &mut Session, hs: &[Handle]) {
    let n = s.doc().map_or(0, |d| unmirrorable(d, hs));
    if n > 0 {
        s.echo(format!(
            "Warning: {n} part(s) are marked as not to be mirrored. A mirrored copy is another part: EXPLODE it and make it one with MAKEPART."
        ));
    }
}

/// A block about to take the place of the part `name` keeps the part's data, and its units (so
/// that the copies stay the size they are).
pub(crate) fn keep_part_data(d: &Drawing, name: &str, b: &mut Block) {
    let Some(old) = d.block(name).filter(|o| parts::is_part(o)) else { return };
    let k = d.insertion_factor(b.units) / d.insertion_factor(old.units);
    if k.is_finite() && k > 0.0 && (k - 1.0).abs() > 1e-12 {
        let m = Mat3::scale(k, k);
        for h in b.entities.handles() {
            b.entities.modify(h, |e| {
                e.kind.transform(&m);
                e.kind.scale_heights(0.0, k);
                e.common.thickness *= k;
            });
        }
        b.base = b.base * k;
    }
    b.units = old.units;
    b.xrecords = old.xrecords.clone();
    parts::mark_reshaped(old, b);
}

/// A copy of a part saved as another block is a part of its own, marked with the block's name.
pub(crate) fn rename_copy(b: &mut Block) {
    let Ok(mut part) = read_part(b) else { return };
    part.extra.retain(|(n, _)| n != parts::UNMARKED);
    if part.set("mark", Some(Field::Text(b.name.clone()))).is_ok() {
        parts::set_part(b, &part);
    }
}

/// The single references a block reference with rows and columns stands for; `None` when there are
/// more than `most`.
fn grid_cells(e: &Entity, most: usize) -> Option<Vec<Entity>> {
    let EntityKind::Insert(i) = &e.kind else { return Some(vec![e.clone()]) };
    let (rows, cols) = (i.rows.max(1), i.cols.max(1));
    if u64::from(rows) * u64::from(cols) > most as u64 {
        return None;
    }
    let cell = |r: u32, c: u32| {
        let off = Vec2::new(i.col_spacing * f64::from(c), i.row_spacing * f64::from(r)).rotate(i.rotation);
        let one = Insert { rows: 1, cols: 1, insert: i.insert + off.to3(0.0), ..i.clone() };
        Entity { kind: EntityKind::Insert(one), ..e.clone() }
    };
    Some((0..rows).flat_map(|r| (0..cols).map(move |c| (r, c))).map(|(r, c)| cell(r, c)).collect())
}

/// `e` as objects that hold one 3D solid each: itself when it does, else the references and solids
/// inside it. `None` when that makes more than `most`.
#[cfg(feature = "solids")]
pub(super) fn one_solid_each(d: &Drawing, e: &Entity, most: usize) -> Option<Vec<Entity>> {
    let mut known = HashMap::new();
    let mut out = Vec::new();
    let mut todo = vec![(e.clone(), 0usize)];
    let mut looked_at = 0usize;
    while let Some((e, depth)) = todo.pop() {
        looked_at += 1;
        if looked_at > MAX_PLAIN || out.len() > most {
            return None;
        }
        let held = super::file::solids_in(d, std::iter::once(&Arc::new(e.clone())), 2, &mut known);
        let grid = matches!(&e.kind, EntityKind::Insert(i) if i.rows > 1 || i.cols > 1);
        if held == 0 {
            continue;
        }
        if held == 1 && !grid {
            out.push(e);
        } else if grid {
            todo.extend(grid_cells(&e, most)?.into_iter().rev().map(|c| (c, depth)));
        } else if depth < draftcraft_doc::MAX_BLOCK_DEPTH {
            let pieces = super::blocks::burst::burst_pieces(d, &e)?;
            todo.extend(pieces.into_iter().rev().map(|p| (p, depth + 1)));
        }
    }
    Some(out)
}

/// Most objects a plain copy of a drawing makes.
const MAX_PLAIN: usize = 2_000_000;

/// The drawing as plain geometry: every block reference exploded (its attributes as text), and no
/// part data, no other extended data and no extension dictionaries. With it, how many references
/// stay references because the drawing has no such block (a drawing it refers to is missing).
pub(super) fn plain(d: &Drawing) -> std::result::Result<(Drawing, usize), String> {
    let mut out = d.clone();
    let mut made = 0usize;
    let mut left = 0usize;
    let mut flat = |out: &mut Drawing, store: &EntityStore| -> std::result::Result<EntityStore, String> {
        let mut to = EntityStore::new();
        // A stack, the first object on top, so that the drawing order stays.
        let mut todo: Vec<(Entity, usize)> = store.iter().map(|e| ((**e).clone(), 0)).collect();
        todo.reverse();
        while let Some((e, depth)) = todo.pop() {
            made += 1;
            if made > MAX_PLAIN {
                return Err(format!("the drawing's blocks hold more than {MAX_PLAIN} objects"));
            }
            if let EntityKind::Insert(i) = &e.kind {
                if i.rows > 1 || i.cols > 1 {
                    let cells = grid_cells(&e, MAX_PLAIN).ok_or_else(|| format!("the drawing's blocks hold more than {MAX_PLAIN} objects"))?;
                    todo.extend(cells.into_iter().map(|c| (c, depth)));
                    continue;
                }
                if depth < draftcraft_doc::MAX_BLOCK_DEPTH
                    && let Some(pieces) = super::blocks::burst::burst_pieces(d, &e)
                {
                    todo.extend(pieces.into_iter().rev().map(|p| (p, depth + 1)));
                    continue;
                }
                left += 1;
            }
            let handle = if depth == 0 { e.handle } else { out.new_handle() };
            to.push(Entity { handle, ..e });
        }
        Ok(to)
    };
    let model = flat(&mut out, &d.model)?;
    out.model = model;
    for (i, l) in d.layouts.iter().enumerate() {
        let entities = flat(&mut out, &l.entities)?;
        if let Some(to) = out.layouts.get_mut(i) {
            to.entities = entities;
        }
    }
    super::blocks::purge::purge_blocks(&mut out);
    let clean = |store: &mut EntityStore| {
        let marked: Vec<Handle> = store.iter().filter(|e| !e.common.xdata.is_empty() || !e.common.xrecords.is_empty()).map(|e| e.handle).collect();
        for h in marked {
            store.modify(h, |e| {
                e.common.xdata.clear();
                e.common.xrecords.clear();
            });
        }
    };
    clean(&mut out.model);
    out.layouts.iter_mut().for_each(|l| clean(&mut l.entities));
    for b in out.blocks.values_mut() {
        let b = Arc::make_mut(b);
        clean(&mut b.entities);
        b.xrecords.clear();
    }
    let f = Arc::make_mut(&mut out.foreign);
    for x in f.entities.values_mut().chain(f.records.values_mut()) {
        x.xdict = None;
        x.reactors.clear();
        x.xdata.clear();
        x.props.clear();
    }
    f.entities.retain(|_, x| !x.is_empty());
    f.records.retain(|_, x| !x.is_empty());
    f.dictionary.clear();
    f.objects.clear();
    Ok((out, left))
}

// ---------------- MAKEPART ----------------

/// A field's value from JSON: text for the text fields (a number is taken as text), a number (or a
/// text that is one) for the others, `null` to clear it. Lengths are in drawing units.
fn field_value(d: &Drawing, name: &str, v: &Value) -> std::result::Result<Option<Field>, String> {
    let number = || {
        v.as_f64()
            .or_else(|| v.as_str().and_then(super::machines::number))
            .filter(|x| x.is_finite())
            .ok_or_else(|| format!("`{name}` must be a number"))
    };
    let empty = v.is_null() || v.as_str().is_some_and(|t| t.trim().is_empty());
    if empty {
        return Ok(None);
    }
    Ok(Some(match name {
        "thickness" => Field::Real(number()? * d.mm_per_unit()),
        "grain" => Field::Real(number()?),
        "priority" => {
            let x = number()?;
            #[allow(clippy::cast_possible_truncation)]
            if x.fract() == 0.0 && x.abs() <= 1e9 { Field::Whole(x as i64) } else { return Err("`priority` must be a whole number".into()) }
        }
        "mayRotate" | "mayMirror" => Field::Flag(match v {
            Value::Bool(b) => *b,
            v => match v.as_str().map(|t| t.trim().to_ascii_lowercase()).as_deref() {
                Some("yes" | "y" | "true" | "1") => true,
                Some("no" | "n" | "false" | "0") => false,
                _ => return Err(format!("`{name}` must be true or false")),
            },
        }),
        _ => Field::Text(match v {
            Value::String(t) => t.clone(),
            Value::Number(n) => n.to_string(),
            _ => return Err(format!("`{name}` must be text")),
        }),
    }))
}

/// Sets the part fields given in `p` (`mark` aside).
fn set_fields(cmd: &str, d: &Drawing, part: &mut Part, p: &Map<String, Value>) -> Result<()> {
    for f in FIELDS.iter().filter(|f| !matches!(**f, "mark" | "code")) {
        if let Some(v) = p.get(*f) {
            let v = field_value(d, f, v).map_err(|e| bad(cmd, e))?;
            part.set(f, v).map_err(|e| bad(cmd, e))?;
        }
    }
    Ok(())
}

fn quantity_param(cmd: &str, p: &Value) -> Result<Option<i64>> {
    let wrong = || bad(cmd, format!("`quantity` must be a whole number from 1 to {}", 1_000_000));
    match p.get("quantity") {
        None | Some(Value::Null) => Ok(None),
        Some(v) => {
            let n = v.as_i64().or_else(|| v.as_str().and_then(|t| t.trim().parse().ok())).ok_or_else(wrong)?;
            PartCopy::default().set_quantity(n).map_err(|_| wrong())?;
            Ok(Some(n))
        }
    }
}

/// Puts the outline on [`OUTSIDE`] and the closed contours beside it on [`INSIDE`], but for
/// objects that are on one of the part layers already. Returns how many moved.
fn onto_layers(d: &mut Drawing, objects: &mut [Entity]) -> usize {
    if parts::outline_problem(objects).is_some() {
        return 0;
    }
    let own = [OUTSIDE, INSIDE, parts::ETCH, parts::PUNCH, parts::TEXT];
    let outline = parts::outline_index(objects);
    let mut moved = 0;
    for (i, e) in objects.iter_mut().enumerate() {
        let closed = match &e.kind {
            EntityKind::Circle(_) => true,
            EntityKind::LwPolyline(p) => p.closed,
            _ => false,
        };
        if !closed || own.iter().any(|l| e.common.layer.eq_ignore_ascii_case(l)) {
            continue;
        }
        let layer = if Some(i) == outline { OUTSIDE } else { INSIDE };
        parts::ensure_part_layer(d, layer);
        e.common.layer = layer.to_string();
        moved += 1;
    }
    moved
}

/// What MAKEPART says of a part whose outline NC1OUT can't write.
fn outline_note(objects: &[Entity]) -> String {
    parts::outline_problem(objects)
        .map_or_else(String::new, |why| format!(" Check its outline: {why}. JOIN the ends that don't meet; NC1OUT can't write it as it is."))
}

/// Puts a copy of the part `block` in the current space where `ins` says, on the current layer.
fn place_copy(s: &mut Session, ins: Insert, mark: &str, quantity: i64) -> Result<Handle> {
    let h = s.add_entity(EntityKind::Insert(ins))?;
    let mut copy = PartCopy::default();
    copy.set_quantity(quantity).map_err(|e| bad("makepart", e))?;
    s.doc_mut()?.modify_entity(h, |e| {
        parts::set_mark(e, Some(mark));
        parts::set_copy(e, &copy);
    })?;
    Ok(h)
}

/// How many references each block has anywhere in the drawing, inside other blocks included, by its
/// name in upper case.
fn all_copies(d: &Drawing) -> HashMap<String, usize> {
    let mut out: HashMap<String, usize> = HashMap::new();
    let stores = std::iter::once(&d.model).chain(d.layouts.iter().map(|l| &l.entities)).chain(d.blocks.values().map(|b| &b.entities));
    for e in stores.flat_map(EntityStore::iter) {
        if let EntityKind::Insert(i) = &e.kind {
            *out.entry(i.block.to_ascii_uppercase()).or_default() += 1;
        }
    }
    out
}

fn copies(d: &Drawing, block: &str) -> usize {
    all_copies(d).get(&block.to_ascii_uppercase()).copied().unwrap_or(0)
}

fn lower_left(d: &Drawing, objects: &[Entity]) -> Vec2 {
    let e = parts::outline_index(objects).and_then(|i| objects.get(i));
    e.map(|e| draftcraft_doc::entity_bounds(d, e, 0).min).filter(|p| p.x.is_finite() && p.y.is_finite()).unwrap_or(Vec2::ZERO)
}

/// The objects MAKEPART is given, and what they are.
struct Chosen {
    handles: Vec<Handle>,
    objects: Vec<Entity>,
    /// The mark their outline is tagged with.
    tag: Option<String>,
}

fn chosen(s: &mut Session, hs: &[Handle]) -> Result<Chosen> {
    if s.doc()?.refedit.is_some() {
        return Err(bad("makepart", "a block is being edited in place; finish with REFCLOSE first"));
    }
    let handles = super::modify::without_kept_foreign(s, hs, "made into a part")?;
    let d = s.doc()?;
    let mut objects: Vec<Entity> = handles.iter().filter_map(|h| d.entity(*h).map(|e| (**e).clone())).collect();
    if objects.is_empty() {
        return Err(bad("makepart", "no objects selected"));
    }
    let mut tags: Vec<String> = objects.iter().filter(|e| parts::part_block(d, e).is_none()).filter_map(parts::mark_of).collect();
    tags.sort_by_key(|t| t.to_ascii_lowercase());
    tags.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    if tags.len() > 1 {
        return Err(bad("makepart", format!("the objects are of {} parts ({}); make them one at a time", tags.len(), tags.join(", "))));
    }
    // An outline of loose lines and arcs is one contour of the part.
    parts::close_loose(&mut objects, parts::JOIN_MM / d.mm_per_unit());
    Ok(Chosen { handles, objects, tag: tags.pop() })
}

fn run_makepart(s: &mut Session, p: &Value) -> Result<Value> {
    let hs = targets(s, p)?;
    let c = chosen(s, &hs)?;
    let mark = str_param(p, "mark").map(str::trim).filter(|m| !m.is_empty()).map(str::to_string);
    let quantity = quantity_param("makepart", p)?;
    let fields = p.as_object().cloned().unwrap_or_default();
    let d = s.doc()?;
    let already = c.objects.iter().filter(|e| parts::part_block(d, e).is_some()).count();
    let other = |m: &String| c.tag.as_ref().is_some_and(|t| !t.eq_ignore_ascii_case(m));
    let new_part = bool_or(p, "newPart", false) || mark.as_ref().is_some_and(other);
    if already > 0 {
        return match (c.objects.as_slice(), new_part) {
            ([e], true) => branch_part(s, e, mark, &fields, quantity),
            _ => Err(bad(
                "makepart",
                format!("{already} of the objects are parts already: PARTDATA changes a part's data, and EXPLODE frees its geometry"),
            )),
        };
    }
    // Objects without a tag (another program exploded the part) are a part's when the caller says so.
    let named = mark.as_deref().filter(|_| bool_or(p, "redefine", false));
    if let Some(m) = named
        && find_part(d, m).is_none()
    {
        return Err(bad("makepart", format!("the drawing has no part {m}")));
    }
    match named.or(c.tag.as_deref().filter(|_| !new_part)).and_then(|t| find_part(d, t)) {
        Some(block) => reshape_part(s, &c, &block, &fields, quantity),
        None => new_from(s, &c, mark, new_part, p, &fields, quantity),
    }
}

fn checked_mark(d: &Drawing, mark: Option<String>) -> Result<String> {
    let mark = mark.ok_or_else(|| bad("makepart", "`mark` (the part's name) is required"))?;
    if find_part(d, &mark).is_some() {
        return Err(bad("makepart", format!("the drawing has a part {mark} already; give another mark")));
    }
    Ok(mark)
}

/// Makes a new part of the objects.
fn new_from(
    s: &mut Session,
    c: &Chosen,
    mark: Option<String>,
    new_part: bool,
    p: &Value,
    fields: &Map<String, Value>,
    quantity: Option<i64>,
) -> Result<Value> {
    let d = s.doc()?;
    // Of a part that is still there, the new one has everything but the mark.
    let source = c.tag.as_deref().and_then(|t| find_part(d, t)).and_then(|b| d.block(&b)).and_then(|b| read_part(b).ok());
    let mark = checked_mark(d, mark.or_else(|| c.tag.clone().filter(|_| !new_part)))?;
    let mut part = source.unwrap_or_default();
    part.extra.retain(|(n, _)| n != parts::UNMARKED);
    part.set("mark", Some(Field::Text(mark))).map_err(|e| bad("makepart", e))?;
    set_fields("makepart", d, &mut part, fields)?;
    let base = point_param(p, "base").unwrap_or_else(|| lower_left(d, &c.objects));
    let units = d.insertion_units();
    let d = s.doc_mut()?;
    let name = parts::block_name(&part.mark, |n| d.block(n).is_some());
    let mut objects = c.objects.clone();
    objects.iter_mut().for_each(|e| parts::set_mark(e, None));
    let moved = if bool_or(p, "layers", true) { onto_layers(d, &mut objects) } else { 0 };
    let check = outline_note(&objects);
    let mut b = Block::new(&name);
    b.base = base.to3(0.0);
    b.units = units;
    for mut e in objects {
        e.handle = d.new_handle();
        b.entities.push(e);
    }
    parts::set_part(&mut b, &part);
    d.blocks.insert(name.clone(), Arc::new(b));
    for h in &c.handles {
        d.remove_entity(*h);
    }
    let h = place_copy(s, Insert { block: name.clone(), insert: base.to3(0.0), ..Insert::default() }, &part.mark, quantity.unwrap_or(1))?;
    s.set_selection(vec![h]);
    let layers = if moved > 0 { format!(" {moved} contour(s) went onto the layers {OUTSIDE} and {INSIDE}.") } else { String::new() };
    Ok(json!({
        "part": part.mark, "block": name, "insert": h.hex(), "redefined": false, "copies": 1,
        "message": format!("Made the part {}.{layers}{check}", part.mark),
    }))
}

/// Makes the one selected copy a part of its own, under another mark.
fn branch_part(s: &mut Session, e: &Entity, mark: Option<String>, fields: &Map<String, Value>, quantity: Option<i64>) -> Result<Value> {
    let d = s.doc()?;
    let mark = checked_mark(d, mark)?;
    let old = parts::part_block(d, e).cloned().ok_or_else(|| bad("makepart", "not a part"))?;
    let mut part = read_part(&old).map_err(|m| bad("makepart", m))?;
    part.extra.retain(|(n, _)| n != parts::UNMARKED);
    part.set("mark", Some(Field::Text(mark))).map_err(|m| bad("makepart", m))?;
    set_fields("makepart", d, &mut part, fields)?;
    let d = s.doc_mut()?;
    let name = parts::block_name(&part.mark, |n| d.block(n).is_some());
    let mut b = (*old).clone();
    b.name = name.clone();
    b.entities = EntityStore::new();
    for e in old.entities.iter() {
        b.entities.push(Entity { handle: d.new_handle(), ..(**e).clone() });
    }
    parts::set_part(&mut b, &part);
    d.blocks.insert(name.clone(), Arc::new(b));
    let mut copy = parts::copy_of(e).and_then(Found::read).unwrap_or_default();
    if let Some(q) = quantity {
        copy.set_quantity(q).map_err(|m| bad("makepart", m))?;
    }
    d.modify_entity(e.handle, |e| {
        if let EntityKind::Insert(i) = &mut e.kind {
            i.block = name.clone();
        }
        parts::set_mark(e, Some(&part.mark));
        parts::set_copy(e, &copy);
    })?;
    Ok(json!({
        "part": part.mark, "block": name, "insert": e.handle.hex(), "redefined": false, "copies": 1,
        "message": format!("Made the part {}; the other copies are unchanged.", part.mark),
    }))
}

/// Makes the exploded and edited objects of a part its new shape.
fn reshape_part(s: &mut Session, c: &Chosen, block: &str, fields: &Map<String, Value>, quantity: Option<i64>) -> Result<Value> {
    let d = s.doc()?;
    let old = d.block(block).cloned().ok_or_else(|| bad("makepart", "the part is gone"))?;
    if super::blocks::references_block(d, &c.objects, &old.name) {
        return Err(bad("makepart", format!("one of the objects holds a copy of {}, so they can't be its shape", old.name)));
    }
    let mut part = read_part(&old).map_err(|m| bad("makepart", m))?;
    set_fields("makepart", d, &mut part, fields)?;
    let k = d.insertion_factor(old.units);
    let mut was: Vec<Entity> = old.entities.iter().map(|e| (**e).clone()).collect();
    // Nothing of the outline is as it was: its lower left corner goes where the old one's is.
    parts::close_loose(&mut was, parts::JOIN_MM / d.mm_per_unit() / k.max(f64::MIN_POSITIVE));
    let found = place::find(&was, &c.objects, k);
    let at = found.unwrap_or_else(|| place::Placement { at: lower_left(d, &c.objects) - lower_left(d, &was) * k, angle: 0.0, k, mirrored: false });
    let m = at.matrix();
    let back = m.inverse().ok_or_else(|| bad("makepart", "the part can't be placed"))?;
    let others = copies(d, block);
    let mut objects = c.objects.clone();
    for e in &mut objects {
        into_block(e, &back, k);
    }
    let d = s.doc_mut()?;
    onto_layers(d, &mut objects);
    let check = outline_note(&objects);
    let mut b = (*old).clone();
    b.entities = EntityStore::new();
    for mut e in objects {
        e.handle = d.new_handle();
        b.entities.push(e);
    }
    let same = parts::same_shape(&old.entities, &b.entities);
    if same {
        b.entities = old.entities.clone();
    }
    parts::mark_reshaped(&old, &mut b);
    parts::set_part(&mut b, &part);
    let base = b.base;
    d.blocks.insert(old.name.clone(), Arc::new(b));
    for h in &c.handles {
        d.remove_entity(*h);
    }
    let scale = Vec3::new(k, if at.mirrored { -k } else { k }, k);
    let ins = Insert { block: old.name.clone(), insert: m.apply(base.xy()).to3(0.0), scale, rotation: at.angle, ..Insert::default() };
    let h = place_copy(s, ins, &part.mark, quantity.unwrap_or(1))?;
    s.set_selection(vec![h]);
    let message = match (same, others) {
        (true, _) => format!("{} is a part again; its shape is unchanged.", part.mark),
        (false, 0) => format!("{} has its new shape.", part.mark),
        (false, n) => format!("{} has its new shape, and so have its {n} other copies.", part.mark),
    };
    let note = if found.is_none() { " Its outline shares no edge with the old one, so it was placed by its lower left corner." } else { "" };
    Ok(json!({
        "part": part.mark, "block": old.name, "insert": h.hex(), "redefined": !same, "copies": others + 1,
        "message": format!("{message}{note}{check}"),
    }))
}

/// An object of the drawing as the block's own: moved by `back`, its heights scaled back too, its
/// mark tag gone.
fn into_block(e: &mut Entity, back: &Mat3, k: f64) {
    e.kind.transform(back);
    if k != 1.0 && k > 0.0 {
        e.kind.scale_heights(0.0, 1.0 / k);
        e.common.thickness /= k;
    }
    parts::set_mark(e, None);
}

// ---------------- PARTDATA ----------------

/// A part among those PARTDATA (or NC1OUT) was given, and its chosen copies.
#[derive(Clone, Debug)]
pub(super) struct PartRef {
    pub block: String,
    pub copies: Vec<Handle>,
}

/// The parts `p` names (`handles`, `blocks`), else the selected ones, else, when nothing is
/// selected, every part of the drawing (with its copies in the current space). Objects that are
/// not parts are an error when named and left out when selected.
pub(super) fn part_refs(cmd: &str, s: &Session, p: &Value) -> Result<Vec<PartRef>> {
    let d = s.doc()?;
    let mut out: Vec<PartRef> = Vec::new();
    let mut add = |block: &str, h: Option<Handle>| match out.iter_mut().find(|r| r.block == block) {
        Some(r) => r.copies.extend(h),
        None => out.push(PartRef { block: block.to_string(), copies: h.into_iter().collect() }),
    };
    if let Some(v) = p.get("blocks").filter(|v| !v.is_null()) {
        let names: Vec<&str> = match v {
            Value::String(n) => vec![n],
            Value::Array(a) => a.iter().map(|n| n.as_str().ok_or_else(|| bad(cmd, "`blocks` must be block names"))).collect::<Result<_>>()?,
            _ => return Err(bad(cmd, "`blocks` must be block names")),
        };
        for n in names {
            let b = d.block(n).filter(|b| parts::is_part(b)).ok_or_else(|| bad(cmd, format!("there is no part `{n}`")))?;
            add(&b.name, None);
        }
        return Ok(out);
    }
    let named = ["handle", "handles"].iter().any(|k| p.get(*k).is_some_and(|v| !v.is_null()));
    let hs = targets(s, p)?;
    let everything = !named && hs.is_empty();
    let space = s.space();
    let all = if everything { d.space(&space).map(EntityStore::handles).unwrap_or_default() } else { hs };
    for h in all {
        match d.entity(h).and_then(|e| parts::part_block(d, e)) {
            Some(b) => add(&b.name, Some(h)),
            None if named => return Err(bad(cmd, format!("the object {} is not a part; MAKEPART makes one", h.hex()))),
            None => {}
        }
    }
    if everything && cmd == "partdata" {
        for b in d.blocks.values().filter(|b| parts::is_part(b)) {
            add(&b.name, None);
        }
        // `add` keeps the copies found first, and lists each part once.
    }
    Ok(out)
}

fn field_json(d: &Drawing, name: &str, v: Option<Field>) -> Value {
    match v {
        None => Value::Null,
        Some(Field::Text(t)) => json!(t),
        // To a billionth, so that 12.7 mm is half an inch.
        Some(Field::Real(x)) if name == "thickness" => json!((x / d.mm_per_unit() * 1e9).round() / 1e9),
        Some(Field::Real(x)) => json!(x),
        Some(Field::Whole(n)) => json!(n),
        Some(Field::Flag(b)) => json!(b),
    }
}

fn part_json(d: &Drawing, r: &PartRef, copies: &HashMap<String, usize>) -> Value {
    let Some(b) = d.block(&r.block) else { return Value::Null };
    let quantity: i64 = r.copies.iter().filter_map(|h| d.entity(*h)).map(|e| parts::quantity_of(e)).fold(0, i64::saturating_add);
    let mut out = json!({
        "block": b.name,
        "handles": r.copies.iter().map(|h| h.hex()).collect::<Vec<_>>(),
        "copies": copies.get(&b.name.to_ascii_uppercase()).copied().unwrap_or(0),
        "quantity": quantity,
        "nc1": match parts::nc1_of(b) {
            Some(Found::Read(k)) => json!(if k.changed { "changed" } else { "original" }),
            _ => Value::Null,
        },
    });
    match read_part(b) {
        Ok(p) => {
            out["mark"] = json!(p.mark);
            out["fields"] = Value::Object(FIELDS.iter().map(|f| ((*f).to_string(), field_json(d, f, p.get(f)))).collect());
        }
        Err(why) => out["problem"] = json!(why),
    }
    out
}

fn report(d: &Drawing, refs: &[PartRef], changed: bool) -> Value {
    let copies = all_copies(d);
    let list: Vec<Value> = refs.iter().map(|r| part_json(d, r, &copies)).collect();
    let mut common = Map::new();
    let mut varies = Vec::new();
    let mut read = list.iter().filter_map(|p| p.get("fields"));
    if let Some(first) = read.next().and_then(Value::as_object) {
        let rest: Vec<&Value> = read.collect();
        for (f, v) in first {
            if rest.iter().all(|o| o.get(f) == Some(v)) {
                common.insert(f.clone(), v.clone());
            } else {
                varies.push(f.clone());
            }
        }
    }
    let mut each = refs.iter().flat_map(|r| &r.copies).filter_map(|h| d.entity(*h)).map(|e| parts::quantity_of(e));
    if let Some(q) = each.next() {
        if each.all(|o| o == q) {
            common.insert("quantity".into(), json!(q));
        } else {
            varies.push("quantity".into());
        }
    }
    json!({ "parts": list, "common": common, "varies": varies, "changed": changed })
}

/// What PARTDATA reports of the objects `hs`, for the Properties panel; `None` unless every one is
/// a copy of a part.
pub fn describe(d: &Drawing, hs: &[Handle]) -> Option<Value> {
    let mut refs: Vec<PartRef> = Vec::new();
    let mut at: HashMap<&str, usize> = HashMap::new();
    for h in hs {
        let b = parts::part_block(d, d.entity(*h)?)?;
        let i = *at.entry(b.name.as_str()).or_insert(refs.len());
        match refs.get_mut(i) {
            Some(r) => r.copies.push(*h),
            None => refs.push(PartRef { block: b.name.clone(), copies: vec![*h] }),
        }
    }
    (!refs.is_empty()).then(|| report(d, &refs, false))
}

fn run_partdata(s: &mut Session, p: &Value) -> Result<Value> {
    let refs = part_refs("partdata", s, p)?;
    let set = match p.get("set") {
        None | Some(Value::Null) => Map::new(),
        Some(Value::Object(o)) => o.clone(),
        Some(_) => return Err(bad("partdata", "`set` must be an object of fields and values")),
    };
    let quantity = quantity_param("partdata", p)?;
    if set.is_empty() && quantity.is_none() {
        return Ok(report(s.doc()?, &refs, false));
    }
    let named = ["handle", "handles", "blocks"].iter().any(|k| p.get(*k).is_some_and(|v| !v.is_null()));
    if refs.is_empty() || (!named && s.selection().is_empty()) {
        return Err(bad("partdata", "select the parts to change"));
    }
    // Everything is worked out before anything changes.
    let d = s.doc()?;
    let mut new: Vec<(String, Part, Part)> = Vec::new();
    for r in &refs {
        let b = d.block(&r.block).ok_or_else(|| bad("partdata", "the part is gone"))?;
        let was = read_part(b).map_err(|m| bad("partdata", m))?;
        let mut part = was.clone();
        for (name, v) in &set {
            let f = parts::field_name(name)
                .ok_or_else(|| bad("partdata", format!("`{name}` is not a part field (the fields are {})", FIELDS.join(", "))))?;
            if f == "code" {
                return Err(bad("partdata", "`code` says what the part's geometry is and can't be changed"));
            }
            let v = field_value(d, f, v).map_err(|m| bad("partdata", m))?;
            part.set(f, v).map_err(|m| bad("partdata", m))?;
        }
        if part.mark != was.mark {
            if refs.len() > 1 {
                return Err(bad("partdata", "each part has a mark of its own; change one part's at a time"));
            }
            if find_part(d, &part.mark).is_some_and(|n| !n.eq_ignore_ascii_case(&r.block)) {
                return Err(bad("partdata", format!("the drawing has a part {} already", part.mark)));
            }
            part.extra.retain(|(n, _)| n != parts::UNMARKED);
        }
        if part != was {
            new.push((b.name.clone(), was, part));
        }
    }
    let mut copies: Vec<(Handle, PartCopy)> = Vec::new();
    if let Some(q) = quantity {
        for h in refs.iter().flat_map(|r| &r.copies) {
            let Some(e) = d.entity(*h) else { continue };
            let mut c = match parts::copy_of(e) {
                None => PartCopy::default(),
                Some(Found::Read(c)) => c,
                Some(_) => {
                    return Err(bad("partdata", "a copy's data can't be read (a newer version made it, or it is damaged); it is kept as it is"));
                }
            };
            c.set_quantity(q).map_err(|m| bad("partdata", m))?;
            if parts::quantity_of(e) != q {
                copies.push((*h, c));
            }
        }
        if refs.iter().all(|r| r.copies.is_empty()) {
            return Err(bad("partdata", "the quantity belongs to a placed copy; give `handles`"));
        }
    }
    let changed = !new.is_empty() || !copies.is_empty();
    let mut refs = refs;
    if changed {
        for (h, c) in copies {
            s.doc_mut()?.modify_entity(h, |e| parts::set_copy(e, &c))?;
        }
        for (block, was, part) in new {
            if let Some(b) = s.doc_mut()?.blocks.get_mut(&block) {
                parts::set_part(Arc::make_mut(b), &part);
            }
            if was.mark != part.mark {
                let now = remark(s, &block, &was.mark, &part.mark)?;
                refs.iter_mut().filter(|r| r.block == block).for_each(|r| r.block = now.clone());
            }
        }
    }
    Ok(report(s.doc()?, &refs, changed))
}

/// After a part got another mark: its copies' tags, and the block's name when it was the old mark.
/// Returns the block's name.
fn remark(s: &mut Session, block: &str, old: &str, mark: &str) -> Result<String> {
    let retag = |store: &mut EntityStore| {
        let is = |e: &Arc<Entity>| matches!(&e.kind, EntityKind::Insert(i) if i.block.eq_ignore_ascii_case(block));
        let hs: Vec<Handle> = store.iter().filter(|e| is(e)).map(|e| e.handle).collect();
        for h in hs {
            store.modify(h, |e| parts::set_mark(e, Some(mark)));
        }
    };
    let d = s.doc_mut()?;
    retag(&mut d.model);
    d.layouts.iter_mut().for_each(|l| retag(&mut l.entities));
    let users: Vec<String> = d
        .blocks
        .values()
        .filter(|b| b.entities.iter().any(|e| matches!(&e.kind, EntityKind::Insert(i) if i.block.eq_ignore_ascii_case(block))))
        .map(|b| b.name.clone())
        .collect();
    for n in users {
        if let Some(b) = d.blocks.get_mut(&n) {
            retag(&mut Arc::make_mut(b).entities);
        }
    }
    if !block.eq_ignore_ascii_case(&parts::block_name(old, |_| false)) {
        return Ok(block.to_string());
    }
    let to = parts::block_name(mark, |n| !n.eq_ignore_ascii_case(block) && d.block(n).is_some());
    if to != block {
        let spec = super::find_command("rename").ok_or_else(|| bad("partdata", "RENAME is not available"))?;
        (spec.run)(s, &json!({ "table": "block", "from": block, "to": to }))?;
    }
    Ok(to)
}

// ---------------- the prompts ----------------

/// Any text, spaces included; Enter alone skips it.
const LINE: Accept = Accept::TEXT;

#[derive(Default, PartialEq)]
enum MakeStage {
    #[default]
    Select,
    /// The objects are a part's: its new shape, or a new part?
    Which,
    /// The mark is a part's: are the objects its new shape?
    Same,
    Mark,
    Field(usize),
}

/// The fields MAKEPART asks for, and its prompts.
const ASKED: [(&str, &str); 4] =
    [("material", "Enter material"), ("grade", "Enter grade"), ("thickness", "Specify thickness"), ("quantity", "Enter quantity")];

/// MAKEPART at the command line: the objects, whether they are the part's new shape or a new part
/// when they were exploded from one, else the mark and the fields a cutting shop needs.
#[derive(Default)]
struct MakePartM {
    sel: SelectPhase,
    stage: MakeStage,
    handles: Vec<Handle>,
    params: Map<String, Value>,
}

impl MakePartM {
    fn take(&mut self, s: &mut Session, hs: Vec<Handle>) -> Result<Step> {
        let c = chosen(s, &hs)?;
        let d = s.doc()?;
        self.handles = hs;
        self.stage = match c.tag {
            Some(t) if find_part(d, &t).is_some() => {
                s.echo(format!("The objects are those of the part {t}."));
                MakeStage::Which
            }
            // The part was purged: made again under its mark.
            Some(t) => {
                s.echo(format!("The part {t} is no longer in the drawing; it is made again."));
                self.params.insert("mark".into(), json!(t));
                MakeStage::Field(0)
            }
            None if c.objects.len() == 1 && c.objects.first().is_some_and(|e| parts::part_block(d, e).is_some()) => {
                self.params.insert("newPart".into(), json!(true));
                self.params.insert("copy".into(), json!(true));
                MakeStage::Mark
            }
            None => MakeStage::Mark,
        };
        Ok(Step::Continue)
    }
    fn finish(&mut self, s: &mut Session) -> Result<Step> {
        let mut p = Value::Object(self.params.clone());
        p["handles"] = json!(self.handles.iter().map(|h| h.hex()).collect::<Vec<_>>());
        let r = run_makepart(s, &p)?;
        s.echo(r["message"].as_str().unwrap_or_default().to_string());
        Ok(Step::Done)
    }
}

impl Interactive for MakePartM {
    fn name(&self) -> &'static str {
        "MAKEPART"
    }
    fn begin(&mut self, s: &mut Session) -> Result<Step> {
        self.sel = SelectPhase::begin(s);
        if self.sel.done { self.take(s, self.sel.picked.clone()) } else { Ok(Step::Continue) }
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        match &self.stage {
            MakeStage::Select => self.sel.prompt(),
            MakeStage::Which => Prompt::new("Give the part these objects as its new shape, or make a new part", Accept::TEXT)
                .kw(&["Shape", "New part"])
                .default("Shape"),
            MakeStage::Same => Prompt::new("Are these objects that part's new shape?", Accept::TEXT).kw(&["Yes", "No"]).default("No"),
            MakeStage::Mark => Prompt::new("Enter part mark", LINE),
            MakeStage::Field(i) => {
                let (name, text) = ASKED.get(*i).copied().unwrap_or(("quantity", "Enter quantity"));
                Prompt::new(text, LINE).default(if name == "quantity" { "1" } else { "none" })
            }
        }
    }
    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        if i == Input::Cancel {
            return Ok(Step::Cancel);
        }
        match &self.stage {
            MakeStage::Select => match self.sel.feed(s, &i)? {
                SelOutcome::More => Ok(Step::Continue),
                SelOutcome::Empty => Ok(Step::Done),
                SelOutcome::Done(hs) => self.take(s, hs),
            },
            MakeStage::Which => {
                let new = match &i {
                    Input::Keyword(k) | Input::Text(k) => k.trim().to_ascii_uppercase().starts_with('N'),
                    _ => false,
                };
                if !new {
                    return self.finish(s);
                }
                self.params.insert("newPart".into(), json!(true));
                self.params.insert("copy".into(), json!(true));
                self.stage = MakeStage::Mark;
                Ok(Step::Continue)
            }
            MakeStage::Same => {
                let yes = matches!(&i, Input::Keyword(k) | Input::Text(k) if k.trim().to_ascii_uppercase().starts_with('Y'));
                if yes {
                    self.params.insert("redefine".into(), json!(true));
                    return self.finish(s);
                }
                self.stage = MakeStage::Mark;
                Ok(Step::Continue)
            }
            MakeStage::Mark => {
                let (Input::Text(t) | Input::Keyword(t)) = i else { return Ok(Step::Continue) };
                let mark = parts::clean_text(&t).map_err(|e| bad("makepart", format!("the mark {e}")))?;
                if mark.is_empty() {
                    return Ok(Step::Continue);
                }
                let taken = find_part(s.doc()?, &mark).is_some();
                self.params.insert("mark".into(), json!(mark));
                if taken && !self.params.contains_key("copy") {
                    s.echo(format!("The drawing has a part {mark} already."));
                    self.stage = MakeStage::Same;
                    return Ok(Step::Continue);
                }
                checked_mark(s.doc()?, Some(mark))?;
                // A new part made of another one has its data already.
                if self.params.remove("copy").is_some() {
                    return self.finish(s);
                }
                self.stage = MakeStage::Field(0);
                Ok(Step::Continue)
            }
            MakeStage::Field(n) => {
                let n = *n;
                let Some((name, _)) = ASKED.get(n).copied() else { return self.finish(s) };
                if let Input::Text(t) | Input::Keyword(t) = &i
                    && !t.trim().is_empty()
                {
                    let v = json!(t.trim());
                    // Checked now, so a slip is asked for again.
                    if name == "quantity" {
                        quantity_param("makepart", &json!({ "quantity": v }))?;
                    } else {
                        let f = field_value(s.doc()?, name, &v).map_err(|e| bad("makepart", e))?;
                        Part::default().set(name, f).map_err(|e| bad("makepart", e))?;
                    }
                    self.params.insert(name.into(), v);
                }
                if n + 1 < ASKED.len() {
                    self.stage = MakeStage::Field(n + 1);
                    return Ok(Step::Continue);
                }
                self.finish(s)
            }
        }
    }
}

/// The keywords of PARTDATA's fields, and `Quantity` for the copies.
const FIELD_KEYS: [(&str, &str); 14] = [
    ("Mark", "mark"),
    ("MAterial", "material"),
    ("Grade", "grade"),
    ("Thickness", "thickness"),
    ("GRain", "grain"),
    ("Rotate", "mayRotate"),
    ("MIrror", "mayMirror"),
    ("Priority", "priority"),
    ("Order", "order"),
    ("Drawing", "drawing"),
    ("PHase", "phase"),
    ("REvision", "revision"),
    ("PRofile", "profile"),
    ("Quantity", "quantity"),
];

/// PARTDATA at the command line: the parts, then a field and its value until Enter.
#[derive(Default)]
struct PartDataM {
    sel: SelectPhase,
    handles: Vec<Handle>,
    field: Option<&'static str>,
}

impl PartDataM {
    fn params(&self) -> Value {
        json!({ "handles": self.handles.iter().map(|h| h.hex()).collect::<Vec<_>>() })
    }
    fn take(&mut self, s: &mut Session, hs: Vec<Handle>) -> Result<Step> {
        let d = s.doc()?;
        self.handles = hs.into_iter().filter(|h| d.entity(*h).and_then(|e| parts::part_block(d, e)).is_some()).collect();
        if self.handles.is_empty() {
            s.echo("No parts selected. MAKEPART makes a part of drawn objects.");
            return Ok(Step::Done);
        }
        self.list(s)?;
        Ok(Step::Continue)
    }
    fn list(&self, s: &mut Session) -> Result<()> {
        let r = run_partdata(s, &self.params())?;
        for p in r["parts"].as_array().into_iter().flatten() {
            if let Some(why) = p["problem"].as_str() {
                s.echo(why.to_string());
            }
        }
        let text = |v: &Value| match v {
            Value::Null => "-".to_string(),
            Value::String(t) => t.clone(),
            Value::Bool(b) => if *b { "Yes" } else { "No" }.to_string(),
            v => v.to_string(),
        };
        let value = |f: &str| r["common"].get(f).map_or_else(|| "*VARIES*".to_string(), text);
        let line = FIELD_KEYS.iter().map(|(k, f)| format!("{k}: {}", value(f))).collect::<Vec<_>>().join(", ");
        s.echo(line);
        Ok(())
    }
}

impl Interactive for PartDataM {
    fn name(&self) -> &'static str {
        "PARTDATA"
    }
    fn begin(&mut self, s: &mut Session) -> Result<Step> {
        self.sel = SelectPhase::begin(s);
        if self.sel.done { self.take(s, self.sel.picked.clone()) } else { Ok(Step::Continue) }
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        if self.handles.is_empty() {
            return self.sel.prompt();
        }
        match self.field {
            None => {
                let keys: Vec<&str> = FIELD_KEYS.iter().map(|(k, _)| *k).chain(["eXit"]).collect();
                Prompt::new("Enter an option to change", Accept::TEXT).kw(&keys).default("eXit")
            }
            Some("mayRotate" | "mayMirror") => Prompt::new("May nesting do that?", Accept::TEXT).kw(&["Yes", "No"]).default("Yes"),
            Some(_) => Prompt::new("Enter new value", LINE).default("none"),
        }
    }
    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        if i == Input::Cancel {
            return Ok(Step::Cancel);
        }
        if self.handles.is_empty() {
            return match self.sel.feed(s, &i)? {
                SelOutcome::More => Ok(Step::Continue),
                SelOutcome::Empty => Ok(Step::Done),
                SelOutcome::Done(hs) => self.take(s, hs),
            };
        }
        let typed = match &i {
            Input::Text(t) | Input::Keyword(t) => t.trim().to_string(),
            _ => String::new(),
        };
        let Some(field) = self.field.take() else {
            if typed.is_empty() || typed.eq_ignore_ascii_case("exit") || typed.eq_ignore_ascii_case("x") {
                return Ok(Step::Done);
            }
            let short = |k: &str| k.chars().filter(char::is_ascii_uppercase).collect::<String>();
            self.field = FIELD_KEYS.iter().find(|(k, _)| k.eq_ignore_ascii_case(&typed) || short(k).eq_ignore_ascii_case(&typed)).map(|(_, f)| *f);
            if self.field.is_none() {
                return Err(bad("partdata", "Invalid option keyword."));
            }
            return Ok(Step::Continue);
        };
        let mut p = self.params();
        match field {
            "quantity" => p["quantity"] = json!(if typed.is_empty() { "1".to_string() } else { typed }),
            "mayRotate" | "mayMirror" if typed.is_empty() => p["set"] = json!({ field: true }),
            f => p["set"] = json!({ f: typed }),
        }
        run_partdata(s, &p)?;
        self.list(s)?;
        Ok(Step::Continue)
    }
}
