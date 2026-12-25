//! What the DXF and DWG readers do last, once every record is in the drawing, so that saving the
//! drawing again writes what the file held:
//!
//! - references to table records take the records' spelling: a DWG names a record by its
//!   handle, so a layer that says `Continuous` beside a linetype record called `CONTINUOUS`
//!   would come back from a saved DWG as `CONTINUOUS` (and the drawing's own `Standard`
//!   defaults as the file's `STANDARD`). A DXF's references to other records keep the file's
//!   spelling, as a DXF saves it: only the built-in names are respelt;
//! - an attribute set ByLayer while its definition is not stays ByLayer, and one on its block
//!   reference's layer stays there (an attribute takes an unset property from its definition,
//!   which a save would then write);
//! - a dimension stored without a measurement (older files) gets the one it measures, which a
//!   save writes.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use draftcraft_color::Color;
use draftcraft_doc::{Common, Drawing, Entity, EntityKind, EntityStore, Handle, Lineweight};

/// Finish reading `d`. `named_linetypes`: the lower-case names of the linetype records a DXF
/// defines; `None` for a DWG, whose references name records by handle, not by spelling.
pub(crate) fn finish(d: &mut Drawing, named_linetypes: Option<&HashSet<String>>) {
    if let Some(named) = named_linetypes {
        adopt_spelling(d, named);
    }
    respell(d, named_linetypes.is_some());
    attribute_props(d);
    measurements(d);
}

/// The built-in linetypes, lower case: those every drawing has, whose spelling differs between
/// files and versions.
const BUILT_IN_LINETYPES: &[&str] = &["continuous", "bylayer", "byblock"];
/// The built-in text and dimension styles, lower case.
const BUILT_IN_STYLES: &[&str] = &["standard", "annotative"];

/// The drawing's own linetype records that a DXF doesn't define (it names `CONTINUOUS` on its
/// layers but has no LTYPE record for it) take the spelling its layers give them. ByLayer and
/// ByBlock keep the drawing's.
fn adopt_spelling(d: &mut Drawing, named: &HashSet<String>) {
    for lt in d.linetypes.iter_mut() {
        let key = lt.name.to_ascii_lowercase();
        if named.contains(&key) || key == "bylayer" || key == "byblock" {
            continue;
        }
        if let Some(n) = d.layers.iter().map(|l| &l.linetype).find(|n| n.eq_ignore_ascii_case(&lt.name) && **n != lt.name) {
            lt.name.clone_from(n);
        }
    }
}

/// One table's record names, to spell a reference as its record is spelled.
struct Names {
    exact: HashSet<String>,
    lower: HashMap<String, String>,
}

impl Names {
    /// The records `names`; with `only`, a reference is respelt only to one of those names.
    fn new<'a>(names: impl Iterator<Item = &'a str>, only: Option<&[&str]>) -> Names {
        let mut n = Names { exact: HashSet::new(), lower: HashMap::new() };
        for name in names.filter(|x| !x.is_empty()) {
            n.exact.insert(name.to_string());
            let key = name.to_ascii_lowercase();
            if only.is_none_or(|o| o.contains(&key.as_str())) {
                n.lower.entry(key).or_insert_with(|| name.to_string());
            }
        }
        n
    }
    /// The record's spelling of `name`, when the reference spells it otherwise.
    fn respelt(&self, name: &str) -> Option<&str> {
        if name.is_empty() || self.exact.contains(name) {
            return None;
        }
        self.lower.get(&name.to_ascii_lowercase()).map(String::as_str)
    }
    fn differs(&self, name: &str) -> bool {
        self.respelt(name).is_some()
    }
    fn fix(&self, name: &mut String) {
        if let Some(n) = self.respelt(name) {
            *name = n.to_string();
        }
    }
}

/// The records references are spelled by.
struct Spelling {
    linetypes: Names,
    text_styles: Names,
    dim_styles: Names,
}

impl Spelling {
    fn needed(&self, e: &Entity) -> bool {
        self.linetypes.differs(&e.common.linetype)
            || match &e.kind {
                EntityKind::Text(t) => self.text_styles.differs(&t.style),
                EntityKind::MText(t) => self.text_styles.differs(&t.style),
                EntityKind::AttDef(a) => self.text_styles.differs(&a.text.style),
                EntityKind::Insert(i) => i
                    .attribs
                    .iter()
                    .any(|a| self.text_styles.differs(&a.text.style) || a.props.linetype.as_deref().is_some_and(|l| self.linetypes.differs(l))),
                EntityKind::Dimension(dm) => self.dim_styles.differs(&dm.style),
                EntityKind::Leader(l) => self.dim_styles.differs(&l.style),
                _ => false,
            }
    }
    fn apply(&self, e: &mut Entity) {
        self.linetypes.fix(&mut e.common.linetype);
        match &mut e.kind {
            EntityKind::Text(t) => self.text_styles.fix(&mut t.style),
            EntityKind::MText(t) => self.text_styles.fix(&mut t.style),
            EntityKind::AttDef(a) => self.text_styles.fix(&mut a.text.style),
            EntityKind::Insert(i) => {
                for a in &mut i.attribs {
                    self.text_styles.fix(&mut a.text.style);
                    if let Some(l) = a.props.linetype.as_mut() {
                        self.linetypes.fix(l);
                    }
                }
            }
            EntityKind::Dimension(dm) => self.dim_styles.fix(&mut dm.style),
            EntityKind::Leader(l) => self.dim_styles.fix(&mut l.style),
            _ => {}
        }
    }
}

/// `s` with the entities `fix` changes in their place in the draw order (`fix` returns `None`
/// for those it leaves alone); `None` when it changes none.
fn rewritten(s: &EntityStore, fix: &dyn Fn(&Entity) -> Option<Entity>) -> Option<EntityStore> {
    let changed: HashMap<Handle, Entity> = s.iter().filter_map(|e| fix(e).map(|x| (e.handle, x))).collect();
    if changed.is_empty() {
        return None;
    }
    let mut out = EntityStore::new();
    for e in s.iter() {
        match changed.get(&e.handle) {
            Some(x) => out.push(x.clone()),
            None => out.push_arc(e.clone()),
        }
    }
    Some(out)
}

/// [`rewritten`] over every entity store of the drawing: model space, the layouts', the blocks'.
fn rewrite_all(d: &mut Drawing, fix: &dyn Fn(&Entity) -> Option<Entity>) {
    if let Some(s) = rewritten(&d.model, fix) {
        d.model = s;
    }
    for l in &mut d.layouts {
        if let Some(s) = rewritten(&l.entities, fix) {
            l.entities = s;
        }
    }
    for b in d.blocks.values_mut() {
        if let Some(s) = rewritten(&b.entities, fix) {
            Arc::make_mut(b).entities = s;
        }
    }
}

/// References to linetypes, text styles and dimension styles spelled as their records are: with
/// `built_in_only` (a DXF), references to the built-in records alone.
fn respell(d: &mut Drawing, built_in_only: bool) {
    let (lt, st) = if built_in_only { (Some(BUILT_IN_LINETYPES), Some(BUILT_IN_STYLES)) } else { (None, None) };
    let sp = Spelling {
        linetypes: Names::new(d.linetypes.iter().map(|x| x.name.as_str()), lt),
        text_styles: Names::new(d.text_styles.iter().map(|x| x.name.as_str()), st),
        dim_styles: Names::new(d.dim_styles.iter().map(|x| x.name.as_str()), st),
    };
    for l in d.layers.iter_mut() {
        sp.linetypes.fix(&mut l.linetype);
    }
    for s in &mut d.dim_styles {
        sp.text_styles.fix(&mut s.text_style);
        sp.linetypes.fix(&mut s.dim_linetype);
        sp.linetypes.fix(&mut s.ext_linetype1);
        sp.linetypes.fix(&mut s.ext_linetype2);
    }
    for s in &mut d.mleader_styles {
        sp.text_styles.fix(&mut s.text_style);
    }
    rewrite_all(d, &|e: &Entity| {
        sp.needed(e).then(|| {
            let mut x = e.clone();
            sp.apply(&mut x);
            x
        })
    });
}

/// Whether an attribute definition's colour, linetype and lineweight are all ByLayer, on layer 0:
/// an attribute that leaves them unset is saved as it was read.
fn all_by_layer(c: &Common) -> bool {
    c.layer == "0" && c.color == Color::ByLayer && c.linetype.eq_ignore_ascii_case("ByLayer") && c.lineweight == Lineweight::ByLayer
}

/// An attribute whose colour, linetype or lineweight is ByLayer while its definition's is not
/// keeps ByLayer, and one on its block reference's layer while its definition is on another
/// (not 0) keeps that layer: left unset, it would be drawn, and saved, with the definition's.
fn attribute_props(d: &mut Drawing) {
    // The attribute definitions by tag, of each block (upper-case name) with one that isn't
    // all ByLayer on layer 0.
    let mut defs: HashMap<String, Vec<(String, Common)>> = HashMap::new();
    for b in d.blocks.values() {
        let list: Vec<(String, Common)> = b
            .entities
            .iter()
            .filter_map(|e| match &e.kind {
                EntityKind::AttDef(a) => Some((a.tag.clone(), e.common.clone())),
                _ => None,
            })
            .collect();
        if list.iter().any(|(_, c)| !all_by_layer(c)) {
            defs.insert(b.name.to_ascii_uppercase(), list);
        }
    }
    if defs.is_empty() {
        return;
    }
    // The definition an attribute takes its unset properties from, as the writer finds it
    // (`attrib_common`): the first of its tag.
    let def_of = |block: &str, tag: &str| -> Option<&Common> {
        defs.get(&block.to_ascii_uppercase())?.iter().find(|(t, _)| t.eq_ignore_ascii_case(tag)).map(|(_, c)| c)
    };
    // The writer puts an attribute that names no layer on its definition's, or on the
    // reference's when the definition is on layer 0.
    let other_layer =
        |a: &draftcraft_doc::Attrib, def: &Common, layer: &str| a.props.layer.is_none() && def.layer != "0" && !def.layer.eq_ignore_ascii_case(layer);
    let unset = |a: &draftcraft_doc::Attrib, def: &Common, layer: &str| {
        other_layer(a, def, layer)
            || (a.props.color.is_none() && def.color != Color::ByLayer)
            || (a.props.linetype.is_none() && !def.linetype.eq_ignore_ascii_case("ByLayer"))
            || (a.props.lineweight.is_none() && def.lineweight != Lineweight::ByLayer)
    };
    rewrite_all(d, &|e: &Entity| {
        let EntityKind::Insert(i) = &e.kind else { return None };
        let layer = e.common.layer.as_str();
        if !i.attribs.iter().any(|a| def_of(&i.block, &a.tag).is_some_and(|def| unset(a, def, layer))) {
            return None;
        }
        let mut x = e.clone();
        if let EntityKind::Insert(xi) = &mut x.kind {
            let block = xi.block.clone();
            for a in &mut xi.attribs {
                let Some(def) = def_of(&block, &a.tag) else { continue };
                if other_layer(a, def, layer) {
                    a.props.layer = Some(layer.to_string());
                }
                if a.props.color.is_none() && def.color != Color::ByLayer {
                    a.props.color = Some(Color::ByLayer);
                }
                if a.props.linetype.is_none() && !def.linetype.eq_ignore_ascii_case("ByLayer") {
                    a.props.linetype = Some("ByLayer".into());
                }
                if a.props.lineweight.is_none() && def.lineweight != Lineweight::ByLayer {
                    a.props.lineweight = Some(Lineweight::ByLayer);
                }
            }
        }
        Some(x)
    });
}

/// A dimension stored without its measurement (0: R12, R13 and R14 files have none) gets the
/// one it measures, as AutoCAD computes it on opening and as a save writes it.
fn measurements(d: &mut Drawing) {
    let dimscale = d.header.f64("DIMSCALE", 1.0);
    let styles = d.dim_styles.clone();
    rewrite_all(d, &|e: &Entity| {
        let EntityKind::Dimension(dm) = &e.kind else { return None };
        if dm.measurement != 0.0 {
            return None;
        }
        // As the writer computes it (`write_dimension_entity`), with `Drawing::dim_style`.
        let style = styles.iter().find(|s| s.name.eq_ignore_ascii_case(&dm.style)).cloned().unwrap_or_default();
        let m = draftcraft_render::dimension_geometry(dm, &style, dimscale).measurement;
        if !m.is_finite() || m == 0.0 {
            return None;
        }
        let mut x = e.clone();
        if let EntityKind::Dimension(dm) = &mut x.kind {
            dm.measurement = m;
        }
        Some(x)
    });
}
