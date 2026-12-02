//! ADCENTER (DesignCenter): look inside another drawing file and bring its blocks, layers,
//! linetypes and styles into this one.
//!
//! The source is a drawing file (`path`) or another open drawing (`document`, its index among the
//! open drawings). Called with only the source it lists what it holds; with `kind` and `names` it copies those
//! definitions. A name this drawing already has keeps this drawing's definition, as when AutoCAD's
//! DesignCenter adds content. A copied block brings the blocks it references (to
//! [`MAX_BLOCK_DEPTH`] levels) and the layers and linetypes its objects use. The file is read
//! through the host's io hooks, like INSERT of a file.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use draftcraft_doc::{Drawing, EntityKind, EntityStore, Layout, MAX_BLOCK_DEPTH};
use serde_json::{Value, json};

use super::insert_file::{adopt, read_drawing};
use crate::cmd::merge::merge_named;
use crate::cmd::{CommandSpec, bad, find_command, str_param};
use crate::{Result, Session};

/// Most names one listing reports per kind, and one call copies.
const MAX_NAMES: usize = 10_000;

/// The kinds of content DesignCenter shows for a drawing, as `kind` names them.
pub const KINDS: &[&str] =
    &["blocks", "layers", "linetypes", "textStyles", "dimStyles", "tableStyles", "mleaderStyles", "mlineStyles", "layouts", "xrefs"];

pub(super) fn spec() -> CommandSpec {
    CommandSpec::new("adcenter", "DesignCenter", run_adcenter).menu(&["Tools", "Palettes", "DesignCenter"]).alias(&["adc", "dc", "dcenter"]).params(
        "{path: DXF/DWG/DWT file | document: index of another open drawing, kind?: blocks|layers|linetypes|textStyles|dimStyles|\
             tableStyles|mleaderStyles|mlineStyles|layouts|xrefs, names?: [names] (copy these into the drawing; names it has keep \
             their definitions; a layout brings its objects, an xref is attached from the same file)} → listing {path, document?, \
             blocks: [{name, description, objects}], layers: [names], linetypes, textStyles, dimStyles, tableStyles, mleaderStyles, \
             mlineStyles, layouts: [{name, objects}], xrefs: [{name, path}]} | copy {kind, added: [names], kept: [names]}",
    )
}

fn run_adcenter(s: &mut Session, p: &Value) -> Result<Value> {
    let (src, path, document) = match p.get("document") {
        Some(v) if !v.is_null() => {
            let i = v.as_u64().and_then(|i| usize::try_from(i).ok()).ok_or_else(|| bad("adcenter", "`document` is the index of an open drawing"))?;
            if i == s.active {
                return Err(bad("adcenter", "that is the current drawing"));
            }
            let ds = s.docs.get(i).ok_or_else(|| bad("adcenter", format!("no open drawing {i}")))?;
            (Arc::clone(&ds.doc), ds.path.clone().unwrap_or_else(|| ds.title.clone()), Some(i))
        }
        _ => {
            let path =
                str_param(p, "path").filter(|x| !x.trim().is_empty()).ok_or_else(|| bad("adcenter", "`path` names the drawing file to look in"))?;
            (Arc::new(read_drawing(path)?), path.to_string(), None)
        }
    };
    let Some(kind) = str_param(p, "kind") else {
        let mut out = listing(&src);
        out["path"] = json!(path);
        if let Some(i) = document {
            out["document"] = json!(i);
        }
        return Ok(out);
    };
    let kind = KINDS
        .iter()
        .find(|k| k.eq_ignore_ascii_case(kind))
        .copied()
        .ok_or_else(|| bad("adcenter", format!("unknown kind \"{kind}\" ({})", KINDS.join(", "))))?;
    let names: Vec<String> = match p.get("names") {
        Some(Value::Array(a)) => a.iter().filter_map(Value::as_str).take(MAX_NAMES).map(str::to_string).collect(),
        Some(Value::String(one)) => vec![one.clone()],
        _ => return Err(bad("adcenter", "`names` lists what to copy")),
    };
    if names.is_empty() {
        return Err(bad("adcenter", "`names` lists what to copy"));
    }
    if kind == "xrefs" {
        return attach_xrefs(s, &src, &path, &names);
    }
    let mut d = s.doc()?.clone();
    let (added, kept) = copy(&mut d, &src, kind, &names)?;
    if !added.is_empty() {
        *s.doc_mut()? = d;
    }
    let message = match (added.len(), kept.len()) {
        (0, _) => format!("Nothing added: the drawing already has {}.", kept.join(", ")),
        (n, 0) => format!("Added {n} item(s): {}.", added.join(", ")),
        (n, _) => format!("Added {n} item(s): {}; kept the drawing's {}.", added.join(", "), kept.join(", ")),
    };
    Ok(json!({ "kind": kind, "added": added, "kept": kept, "message": message }))
}

/// What a drawing holds, by kind. Generated (`*…`) blocks, layout blocks and xrefs aren't listed.
fn listing(src: &Drawing) -> Value {
    let blocks: Vec<Value> = src
        .blocks
        .values()
        .filter(|b| !b.anonymous && !b.name.starts_with('*') && b.xref_path.is_none())
        .take(MAX_NAMES)
        .map(|b| json!({ "name": b.name, "description": b.description, "objects": b.entities.len() }))
        .collect();
    let layouts: Vec<Value> = paper_layouts(src).iter().take(MAX_NAMES).map(|l| json!({ "name": l.name, "objects": l.entities.len() })).collect();
    let xrefs: Vec<Value> =
        src.blocks.values().filter_map(|b| b.xref_path.as_ref().map(|p| json!({ "name": b.name, "path": p }))).take(MAX_NAMES).collect();
    fn names<T>(v: &[T], name: fn(&T) -> &str) -> Vec<&str> {
        v.iter().take(MAX_NAMES).map(name).collect()
    }
    json!({
        "blocks": blocks,
        "layers": names(&src.layers, |l| &l.name),
        "linetypes": names(&src.linetypes, |l| &l.name),
        "textStyles": names(&src.text_styles, |t| &t.name),
        "dimStyles": names(&src.dim_styles, |t| &t.name),
        "tableStyles": names(&src.table_styles, |t| &t.name),
        "mleaderStyles": names(&src.mleader_styles, |t| &t.name),
        "mlineStyles": names(&src.mline_styles, |t| &t.name),
        "layouts": layouts,
        "xrefs": xrefs,
    })
}

/// The paper-space layouts of `src` (not Model), in tab order.
fn paper_layouts(src: &Drawing) -> Vec<&Layout> {
    let mut ls: Vec<&Layout> = src.layouts.iter().filter(|l| !l.name.eq_ignore_ascii_case("Model")).collect();
    ls.sort_by_key(|l| l.tab_order);
    ls
}

/// Attach the xrefs of `src` named in `names` from the files they reference (a relative path is
/// taken from `src`'s folder). An xref name the drawing has is kept.
fn attach_xrefs(s: &mut Session, src: &Drawing, src_path: &str, names: &[String]) -> Result<Value> {
    let mut chosen = Vec::new();
    for n in names {
        let b = src
            .blocks
            .values()
            .find(|b| b.xref_path.is_some() && b.name.eq_ignore_ascii_case(n))
            .ok_or_else(|| bad("adcenter", format!("the file has no xref \"{n}\"")))?;
        chosen.push((b.name.clone(), b.xref_path.clone().unwrap_or_default()));
    }
    let xattach = find_command("xattach").ok_or_else(|| bad("adcenter", "xrefs can't be attached in this build"))?;
    let folder = std::path::Path::new(src_path).parent().map(std::path::Path::to_path_buf);
    let (mut added, mut kept) = (Vec::new(), Vec::new());
    for (name, path) in chosen {
        if s.doc()?.blocks.keys().any(|k| k.eq_ignore_ascii_case(&name)) {
            kept.push(name);
            continue;
        }
        let file = match &folder {
            Some(f) if std::path::Path::new(&path).is_relative() => f.join(&path).to_string_lossy().into_owned(),
            _ => path,
        };
        (xattach.run)(s, &json!({ "path": file, "name": name }))?;
        added.push(name);
    }
    let message = match (added.len(), kept.len()) {
        (0, _) => format!("Nothing added: the drawing already has {}.", kept.join(", ")),
        (n, _) => format!("Attached {n} xref(s): {}.", added.join(", ")),
    };
    Ok(json!({ "kind": "xrefs", "added": added, "kept": kept, "message": message }))
}

/// Copy the named layouts with their objects, the blocks those reference and the layers and
/// linetypes they use. A layout name the drawing has is kept.
fn copy_layouts(d: &mut Drawing, src: &Drawing, names: &[String]) -> Result<(Vec<String>, Vec<String>)> {
    let ls = paper_layouts(src);
    let mut chosen = Vec::new();
    for n in names {
        chosen.push(*ls.iter().find(|l| l.name.eq_ignore_ascii_case(n)).ok_or_else(|| bad("adcenter", format!("the file has no layout \"{n}\"")))?);
    }
    let (mut added, mut kept) = (Vec::new(), Vec::new());
    for l in chosen {
        if d.layouts.iter().any(|x| x.name.eq_ignore_ascii_case(&l.name)) {
            kept.push(l.name.clone());
            continue;
        }
        let refs: BTreeSet<String> = l
            .entities
            .iter()
            .filter_map(|e| match &e.kind {
                EntityKind::Insert(i) => Some(i.block.clone()),
                EntityKind::Dimension(dm) => dm.block.clone(),
                _ => None,
            })
            // Block names match ignoring case, as everywhere else: a reference to "bolt" brings "BOLT".
            .filter_map(|b| src.blocks.keys().find(|k| k.eq_ignore_ascii_case(&b)).cloned())
            .collect();
        let renames = if refs.is_empty() { BTreeMap::new() } else { bring_blocks(d, src, &refs.into_iter().collect::<Vec<_>>())?.2 };
        let (mut layers, mut linetypes) = (BTreeSet::new(), BTreeSet::new());
        let mut store = EntityStore::new();
        for e in l.entities.iter() {
            layers.insert(e.common.layer.to_ascii_uppercase());
            linetypes.insert(e.common.linetype.clone());
            store.push(adopt(d, src, e, &renames));
        }
        let new_layers: Vec<_> = src.layers.iter().filter(|x| layers.contains(&x.name.to_ascii_uppercase())).cloned().collect();
        linetypes.extend(new_layers.iter().map(|x| x.linetype.clone()));
        merge_named(&mut d.layers, &new_layers, |x| &x.name);
        add_linetypes(d, src, linetypes);
        let order = d.layouts.iter().map(|x| x.tab_order).max().unwrap_or(0).saturating_add(1);
        d.layouts.push(Layout {
            name: l.name.clone(),
            tab_order: order,
            page: l.page.clone(),
            entities: store,
            view: l.view,
            ucs: l.ucs.clone(),
            ucs_previous: Vec::new(),
            limits: l.limits,
        });
        added.push(l.name.clone());
    }
    Ok((added, kept))
}

/// Copy the named definitions of `kind` from `src` into `d`. Returns (added, kept) names; a name
/// `src` lacks is an error and nothing is copied.
fn copy(d: &mut Drawing, src: &Drawing, kind: &str, names: &[String]) -> Result<(Vec<String>, Vec<String>)> {
    if kind == "blocks" {
        let (added, kept, _) = bring_blocks(d, src, names)?;
        return Ok((added, kept));
    }
    if kind == "layouts" {
        return copy_layouts(d, src, names);
    }
    fn pick<T: Clone>(ours: &mut Vec<T>, theirs: &[T], names: &[String], name: fn(&T) -> &str) -> Result<(Vec<String>, Vec<String>)> {
        let mut chosen = Vec::new();
        for n in names {
            let t = theirs.iter().find(|t| name(t).eq_ignore_ascii_case(n)).ok_or_else(|| bad("adcenter", format!("the file has no \"{n}\"")))?;
            chosen.push(t.clone());
        }
        let (mut added, mut kept) = (Vec::new(), Vec::new());
        for t in &chosen {
            if merge_named(ours, std::slice::from_ref(t), name) > 0 { added.push(name(t).to_string()) } else { kept.push(name(t).to_string()) }
        }
        Ok((added, kept))
    }
    match kind {
        "layers" => {
            let r = pick(&mut d.layers, &src.layers, names, |l| &l.name)?;
            // A copied layer brings its linetype.
            let lts: Vec<String> = r.0.iter().filter_map(|n| src.layers.iter().find(|l| &l.name == n)).map(|l| l.linetype.clone()).collect();
            add_linetypes(d, src, lts);
            Ok(r)
        }
        "linetypes" => pick(&mut d.linetypes, &src.linetypes, names, |l| &l.name),
        "textStyles" => pick(&mut d.text_styles, &src.text_styles, names, |t| &t.name),
        "dimStyles" => pick(&mut d.dim_styles, &src.dim_styles, names, |t| &t.name),
        "tableStyles" => pick(&mut d.table_styles, &src.table_styles, names, |t| &t.name),
        "mleaderStyles" => pick(&mut d.mleader_styles, &src.mleader_styles, names, |t| &t.name),
        "mlineStyles" => pick(&mut d.mline_styles, &src.mline_styles, names, |t| &t.name),
        _ => Err(bad("adcenter", format!("unknown kind \"{kind}\""))),
    }
}

/// Add the linetypes of `src` named in `names` that `d` lacks.
fn add_linetypes(d: &mut Drawing, src: &Drawing, names: impl IntoIterator<Item = String>) {
    let wanted: BTreeSet<String> = names.into_iter().map(|n| n.to_ascii_uppercase()).collect();
    let theirs: Vec<_> = src.linetypes.iter().filter(|l| wanted.contains(&l.name.to_ascii_uppercase())).cloned().collect();
    merge_named(&mut d.linetypes, &theirs, |l| &l.name);
}

/// Added and kept names, and the source block names with the names they have in `d`.
type Brought = (Vec<String>, Vec<String>, BTreeMap<String, String>);

/// Copy the named blocks, the blocks they reference and the layers and linetypes their objects
/// use. A block this drawing already has keeps its definition.
fn bring_blocks(d: &mut Drawing, src: &Drawing, names: &[String]) -> Result<Brought> {
    let mut roots = Vec::new();
    for n in names {
        let key = src.blocks.keys().find(|k| k.eq_ignore_ascii_case(n)).ok_or_else(|| bad("adcenter", format!("the file has no block \"{n}\"")))?;
        roots.push(key.clone());
    }
    // The blocks to bring: the named ones and what they reference, breadth first, to a bounded depth.
    let mut needed: BTreeSet<String> = BTreeSet::new();
    let mut level: Vec<String> = roots.clone();
    for _ in 0..=MAX_BLOCK_DEPTH {
        let mut next = Vec::new();
        for name in level {
            if !needed.insert(name.clone()) {
                continue;
            }
            let Some(b) = src.blocks.get(&name) else { continue };
            for e in b.entities.iter() {
                let refd = match &e.kind {
                    EntityKind::Insert(i) => Some(&i.block),
                    EntityKind::Dimension(dm) => dm.block.as_ref(),
                    _ => None,
                };
                if let Some(r) = refd.and_then(|r| src.blocks.keys().find(|k| k.eq_ignore_ascii_case(r))) {
                    next.push(r.clone());
                }
            }
        }
        if next.is_empty() {
            break;
        }
        level = next;
    }
    let renames: BTreeMap<String, String> =
        crate::cmd::merge::block_renames(d, src, None).into_iter().filter(|(from, _)| needed.contains(from)).collect();
    let (mut layers, mut linetypes) = (BTreeSet::new(), BTreeSet::new());
    for (from, to) in &renames {
        let Some(b) = src.blocks.get(from) else { continue };
        let mut nb = (**b).clone();
        nb.name = to.clone();
        nb.entities = Default::default();
        for e in b.entities.iter() {
            layers.insert(e.common.layer.to_ascii_uppercase());
            linetypes.insert(e.common.linetype.clone());
            nb.entities.push(adopt(d, src, e, &renames));
        }
        d.blocks.insert(to.clone(), Arc::new(nb));
    }
    let new_layers: Vec<_> = src.layers.iter().filter(|l| layers.contains(&l.name.to_ascii_uppercase())).cloned().collect();
    linetypes.extend(new_layers.iter().map(|l| l.linetype.clone()));
    merge_named(&mut d.layers, &new_layers, |l| &l.name);
    add_linetypes(d, src, linetypes);
    let (mut added, mut kept) = (Vec::new(), Vec::new());
    for r in roots {
        if renames.contains_key(&r) { added.push(r) } else { kept.push(r) }
    }
    Ok((added, kept, renames))
}

#[cfg(test)]
mod tests {
    use super::*;
    use draftcraft_doc::{Block, Circle, Entity, Handle, Insert, Layer};
    use draftcraft_geom::Vec3;

    fn source() -> Drawing {
        let mut d = Drawing::new_metric();
        let mut parts = Layer::new("PARTS");
        parts.linetype = "DASHED".into();
        d.layers.push(parts);
        d.linetypes.push(draftcraft_doc::Linetype::simple("DASHED", "", &[0.5, -0.25]));
        let mut nut = Block::new("NUT");
        let mut c = Entity::new(Handle(0x50), EntityKind::Circle(Circle { center: Vec3::ZERO, radius: 1.0 }));
        c.common.layer = "PARTS".into();
        nut.entities.push(c);
        d.blocks.insert("NUT".into(), Arc::new(nut));
        let mut bolt = Block::new("BOLT");
        let ins = Insert {
            block: "NUT".into(),
            insert: Vec3::ZERO,
            scale: Vec3::new(1.0, 1.0, 1.0),
            rotation: 0.0,
            attribs: Vec::new(),
            cols: 1,
            rows: 1,
            col_spacing: 0.0,
            row_spacing: 0.0,
            clip: None,
        };
        bolt.entities.push(Entity::new(Handle(0x51), EntityKind::Insert(ins)));
        d.blocks.insert("BOLT".into(), Arc::new(bolt));
        d
    }

    #[test]
    fn a_block_brings_what_it_references() {
        let src = source();
        let mut d = Drawing::new_metric();
        let (added, kept) = copy(&mut d, &src, "blocks", &["bolt".into()]).unwrap();
        assert_eq!((added, kept), (vec!["BOLT".to_string()], vec![]));
        assert!(d.block("NUT").is_some(), "the nested block comes along");
        assert!(d.layers.iter().any(|l| l.name == "PARTS"), "the layer its objects use");
        assert!(d.linetypes.iter().any(|l| l.name == "DASHED"), "and that layer's linetype");
        // A second copy keeps the drawing's definitions.
        let (added, kept) = copy(&mut d, &src, "blocks", &["BOLT".into()]).unwrap();
        assert!(added.is_empty());
        assert_eq!(kept, vec!["BOLT".to_string()]);
    }

    #[test]
    fn listing_and_missing_names() {
        let src = source();
        let l = listing(&src);
        let blocks: Vec<&str> = l["blocks"].as_array().unwrap().iter().filter_map(|b| b["name"].as_str()).collect();
        assert!(blocks.contains(&"BOLT") && blocks.contains(&"NUT"));
        assert!(l["layers"].as_array().unwrap().iter().any(|n| n == "PARTS"));
        let mut d = Drawing::new_metric();
        assert!(copy(&mut d, &src, "layers", &["NOPE".into()]).is_err());
        let (added, _) = copy(&mut d, &src, "layers", &["parts".into()]).unwrap();
        assert_eq!(added, vec!["PARTS".to_string()]);
        assert!(d.linetypes.iter().any(|l| l.name == "DASHED"));
    }

    #[test]
    fn a_layout_comes_with_its_objects_and_their_blocks() {
        let mut src = source();
        let mut sheet = Layout::new("Sheet A", 3);
        let ins = Insert {
            // In another case than the block's key: names match ignoring case.
            block: "bolt".into(),
            insert: Vec3::ZERO,
            scale: Vec3::new(1.0, 1.0, 1.0),
            rotation: 0.0,
            attribs: Vec::new(),
            cols: 1,
            rows: 1,
            col_spacing: 0.0,
            row_spacing: 0.0,
            clip: None,
        };
        sheet.entities.push(Entity::new(Handle(0x60), EntityKind::Insert(ins)));
        src.layouts.push(sheet);
        let l = listing(&src);
        assert!(l["layouts"].as_array().unwrap().iter().any(|x| x["name"] == "Sheet A" && x["objects"] == 1));
        let mut d = Drawing::new_metric();
        let (added, _) = copy(&mut d, &src, "layouts", &["sheet a".into()]).unwrap();
        assert_eq!(added, vec!["Sheet A".to_string()]);
        let got = d.layouts.iter().find(|x| x.name == "Sheet A").unwrap();
        assert_eq!(got.entities.len(), 1);
        assert!(d.block("BOLT").is_some() && d.block("NUT").is_some(), "the blocks it shows come along");
        let (added, kept) = copy(&mut d, &src, "layouts", &["Sheet A".into()]).unwrap();
        assert!(added.is_empty() && kept == vec!["Sheet A".to_string()]);
        assert!(copy(&mut d, &src, "layouts", &["Model".into()]).is_err(), "model space is not a layout to copy");
    }

    #[test]
    fn another_open_drawing_is_a_source_and_this_one_is_not() {
        let mut s = Session::new();
        s.execute("circle", &json!({"center": [0, 0], "radius": 1})).unwrap();
        let h = s.doc().unwrap().model.iter().next().unwrap().handle.hex();
        s.execute("block", &json!({"name": "Peg", "base": [0, 0], "handles": [h]})).unwrap();
        let first = s.active;
        s.new_drawing(true);
        assert_ne!(s.active, first);
        let l = s.execute("adcenter", &json!({"document": first})).unwrap();
        assert_eq!(l["document"], first);
        assert!(l["blocks"].as_array().unwrap().iter().any(|b| b["name"] == "Peg"));
        s.execute("adcenter", &json!({"document": first, "kind": "blocks", "names": ["Peg"]})).unwrap();
        assert!(s.doc().unwrap().block("Peg").is_some());
        let here = s.active;
        assert!(s.execute("adcenter", &json!({"document": here})).is_err());
        assert!(s.execute("adcenter", &json!({"document": 99})).is_err());
    }

    #[test]
    fn xrefs_are_listed_with_their_paths() {
        let mut src = source();
        let mut x = Block::new("SITE");
        x.xref_path = Some("site.dwg".into());
        src.blocks.insert("SITE".into(), Arc::new(x));
        let l = listing(&src);
        assert_eq!(l["xrefs"], json!([{"name": "SITE", "path": "site.dwg"}]));
        let blocks: Vec<&str> = l["blocks"].as_array().unwrap().iter().filter_map(|b| b["name"].as_str()).collect();
        assert!(!blocks.contains(&"SITE"), "an xref is not a block to insert");
    }
}
