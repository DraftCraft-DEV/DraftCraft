//! STEP files (ISO 10303-21; the AP203, AP214 and AP242 solid models): their solids, placed
//! where the file's parts and assemblies put them, with names and colours; and the drawing's
//! solids written back as one.
//!
//! Reading goes through `solidcore-step`: [`p21`] parses the exchange structure,
//! [`topology::read_solids_with`] reads each solid (the file's pcurves where it has them, the
//! kernel's fit where not: [`crate::acis::file_trims`]), and this module walks the product
//! structure: product definitions, their shape representations and the representations
//! related to them, component occurrences (`NEXT_ASSEMBLY_USAGE_OCCURRENCE`) with their
//! placements, mapped items, units and colours. The product walk is adapted from SolidCraft
//! (tangency-labs/solidcraft, MIT OR Apache-2.0), `crates/kernel/src/step_in`.
//!
//! STEP files are untrusted: every count, nesting depth and instance total is capped, and what
//! can't be read becomes a note while the rest of the file still opens.
//!
//! Writing goes through `solidcore_step::write::product`: an AP242 file whose root product
//! places one part per distinct body, so a body used many times is written once.

use std::collections::{BTreeMap, HashMap, HashSet};

use draftcraft_geom::{Mat4, Vec3};
use solidcore_ops as ops;
use solidcore_step::p21::{self, Exchange, Param};
use solidcore_step::write::product::{self, Colour, ExportBody, ExportProduct, Header};
use solidcore_step::{topology, units};

use crate::body::{Body, Result, SolidError};

/// The largest STEP text read (the drawing size limit).
pub const MAX_STEP_BYTES: usize = 512 << 20;
/// Deepest assembly nesting followed.
pub const MAX_ASSEMBLY_DEPTH: usize = 32;
/// Most solids placed in one import (a shared sub-assembly used at every level multiplies).
pub const MAX_INSTANCES: usize = 200_000;
/// Most component visits in one walk (bounds the work on a file that shares sub-assemblies).
const MAX_VISITS: usize = 1_000_000;
/// Deepest nesting of styles searched for a colour.
const MAX_STYLE_DEPTH: usize = 16;
/// Most notes kept; past it one says how many more there were.
const MAX_NOTES: usize = 200;

fn err(msg: impl Into<String>) -> SolidError {
    SolidError(msg.into())
}

/// A solid read from a STEP file: the body in millimetres, in its part's own coordinates.
pub struct StepBody {
    /// The solid's own name, else its part's.
    pub name: String,
    pub body: Body,
    /// The solid's colour (sRGB, 0 to 1), when the file styles it.
    pub colour: Option<[f32; 3]>,
    /// An open shell (a surface model) rather than a closed solid.
    pub sheet: bool,
}

/// One placed copy of a body: where the file's assemblies put it.
pub struct StepInstance {
    /// Index into [`StepModel::bodies`].
    pub body: usize,
    /// Where the body sits, in millimetres (`world = placement * p`).
    pub placement: Mat4,
    /// The names of the parts and assemblies above it, outermost first.
    pub path: Vec<String>,
}

/// What a STEP file holds, ready to place in a drawing.
pub struct StepModel {
    pub bodies: Vec<StepBody>,
    pub instances: Vec<StepInstance>,
    /// What was left out, repaired or approximated, for the person who opened the file.
    pub notes: Vec<String>,
    /// The application protocol the file names (`AP203`, `AP214`, `AP242`, or the schema as written).
    pub schema: String,
    /// The program that wrote the file, as its header says.
    pub originating_system: String,
}

/// Read a STEP file's solids, placed by its assemblies.
///
/// # Errors
///
/// The text is not a STEP file, or it holds no solid that could be read (the reasons are in the
/// message).
pub fn read_step(text: &str) -> Result<StepModel> {
    if text.len() > MAX_STEP_BYTES {
        return Err(err(format!("the file is larger than {} MB", MAX_STEP_BYTES >> 20)));
    }
    let ex = p21::parse(text).map_err(|e| err(format!("not a STEP file that can be read ({e})")))?;
    let mut notes = Notes::default();
    if !ex.duplicates.is_empty() {
        notes.push(format!("{} entities were defined twice; the first definition of each was used", ex.duplicates.len()));
    }
    let read = topology::read_solids_with(&ex, &crate::acis::file_trims());
    for f in &read.failures {
        notes.push(format!("a solid (#{}) couldn't be read: {}", f.item, f.message));
    }
    let colours = item_colours(&ex, &mut notes);
    let mut bodies = Vec::new();
    let mut item_body: HashMap<u64, usize> = HashMap::new();
    let mut repaired = 0usize;
    for s in &read.solids {
        repaired = repaired.saturating_add(s.notes.len());
        match from_file_record(&s.brep) {
            Ok(b) => {
                item_body.insert(s.item, bodies.len());
                let name = if s.name.trim().is_empty() { s.product.clone().unwrap_or_default() } else { s.name.clone() };
                bodies.push(StepBody { name: name.trim().to_string(), body: Body(b), colour: colours.get(&s.item).copied(), sheet: s.sheet });
            }
            Err(e) => notes.push(format!("a solid (#{}) couldn't be made: {e}", s.item)),
        }
    }
    if repaired > 0 {
        notes.push(format!("{repaired} faces or edges were repaired as they were read (orientation or tolerance)"));
    }
    if bodies.is_empty() {
        let why = match (read.failures.first(), notes.kept.iter().rev().find(|n| n.contains("couldn't be made"))) {
            (Some(f), _) => format!(": {}", f.message),
            (None, Some(n)) => format!(": {n}"),
            (None, None) if read.solids.is_empty() => ": no solid is placed in the file's shape representations".to_string(),
            (None, None) => String::new(),
        };
        return Err(err(format!("the file holds no solid that can be read{why}")));
    }
    let mut walk = Walk::new(&ex, &item_body, &mut notes);
    let instances = walk.instances();
    let schema = schema_of(&ex);
    let originating_system = ex.header.originating_system.trim().to_string();
    Ok(StepModel { bodies, instances, notes: notes.finish(), schema, originating_system })
}

/// The application protocol a file names.
fn schema_of(ex: &Exchange) -> String {
    let s = ex.schemas.first().map(|s| s.to_ascii_uppercase()).unwrap_or_default();
    if s.contains("AP242") || s.contains("MANAGED_MODEL_BASED_3D_ENGINEERING") {
        "AP242".into()
    } else if s.contains("AUTOMOTIVE_DESIGN") || s.contains("AP214") {
        "AP214".into()
    } else if s.contains("CONFIG_CONTROL_DESIGN") || s.contains("AP203") {
        "AP203".into()
    } else {
        s
    }
}

/// Notes for the person, capped.
#[derive(Default)]
struct Notes {
    kept: Vec<String>,
    more: usize,
    seen: HashSet<String>,
}

impl Notes {
    fn push(&mut self, n: String) {
        if !self.seen.insert(n.clone()) {
            return;
        }
        if self.kept.len() < MAX_NOTES {
            self.kept.push(n);
        } else {
            self.more = self.more.saturating_add(1);
        }
    }
    fn finish(mut self) -> Vec<String> {
        if self.more > 0 {
            self.kept.push(format!("and {} more notes", self.more));
        }
        self.kept
    }
}

/// A file's solid as a kernel body: healed as it is built, or, when that heal changes its
/// topology (the kernel then can't say which face is which, and refuses), built as the file
/// gives it, healed of its tolerance-scale defects and kept only if the kernel's check passes.
fn from_file_record(brep: &solidcore_record::brep::Brep) -> std::result::Result<ops::Body, String> {
    let first = match ops::Body::from_record(brep, false) {
        Ok((b, _)) => return Ok(b),
        Err(e) => e.to_string(),
    };
    if !first.contains("record order is not known") {
        return Err(first);
    }
    let (mut body, mut order) = ops::Body::from_record(brep, true).map_err(|_| first.clone())?;
    if let Ok((Some(h), _)) = ops::heal::repair_bad_gaps(&body, &order, MAX_HEALED_GAP) {
        body = h.body;
        order = body.to_record().map_err(|_| first.clone())?.1;
    }
    if let Ok((Some(h), _)) = ops::heal::heal_tolerance_defects(&body, &order) {
        body = h.body;
    }
    // The topology must pass and no gap may be left; warnings about the shape of a trim curve
    // (a near-cusp, repeated control points) are what the healing build accepts too.
    let topology = body.check(ops::CheckLevel::Basic).map(|r| r.is_valid()).unwrap_or(false);
    let gaps = body.check(ops::CheckLevel::Geometry).map(|r| r.text.contains("Bad Gap")).unwrap_or(true);
    if topology && !gaps { Ok(body) } else { Err(first) }
}

/// The widest gap between a file's edges and vertices that is closed when its solid is healed
/// (millimetres): a few times a modeller's usual tolerance, far below anything drawn.
const MAX_HEALED_GAP: f64 = 0.01;

// ------------------------------------------------------------------------------------- colours

/// The colour each styled item has: `STYLED_ITEM` (and `OVER_RIDING_STYLED_ITEM`) on a solid, the
/// colour found under its presentation styles. Face colours are counted, and the person told.
fn item_colours(ex: &Exchange, notes: &mut Notes) -> HashMap<u64, [f32; 3]> {
    let solid_items: HashSet<u64> = ex.entities.iter().filter(|(_, e)| topology::is_body_item(e.name())).map(|(id, _)| *id).collect();
    let mut out = HashMap::new();
    let mut face_colours = 0usize;
    for e in ex.entities.values() {
        let Some(p) = e.record("STYLED_ITEM").or_else(|| e.record("OVER_RIDING_STYLED_ITEM")) else { continue };
        let Some(item) = p.get(2).and_then(Param::as_ref_id) else { continue };
        let Some(styles) = p.get(1) else { continue };
        if !solid_items.contains(&item) {
            if ex.get(item).is_some_and(|i| matches!(i.name(), "ADVANCED_FACE" | "FACE_SURFACE")) {
                face_colours = face_colours.saturating_add(1);
            }
            continue;
        }
        let mut seen = HashSet::new();
        if let Some(c) = colour_in(ex, styles, 0, &mut seen) {
            out.insert(item, c);
        }
    }
    if face_colours > 0 {
        notes.push(format!("{face_colours} faces have colours of their own; each solid keeps one colour"));
    }
    out
}

/// The first colour under a style parameter.
fn colour_in(ex: &Exchange, p: &Param, depth: usize, seen: &mut HashSet<u64>) -> Option<[f32; 3]> {
    if depth > MAX_STYLE_DEPTH {
        return None;
    }
    if let Some(list) = p.as_list() {
        return list.iter().find_map(|q| colour_in(ex, q, depth + 1, seen));
    }
    let id = p.as_ref_id()?;
    if !seen.insert(id) {
        return None;
    }
    let e = ex.get(id)?;
    if let Some(rgb) = e.record("COLOUR_RGB") {
        let v = |i: usize| rgb.get(i).and_then(Param::as_f64).filter(|x| x.is_finite()).map(|x| x.clamp(0.0, 1.0) as f32);
        return Some([v(1)?, v(2)?, v(3)?]);
    }
    if let Some(named) = e.record("DRAUGHTING_PRE_DEFINED_COLOUR") {
        return named.first().and_then(Param::as_str).and_then(predefined);
    }
    e.records.iter().flat_map(|r| r.params.iter()).find_map(|q| colour_in(ex, q, depth + 1, seen))
}

/// The colours AP214 names (`DRAUGHTING_PRE_DEFINED_COLOUR`).
fn predefined(name: &str) -> Option<[f32; 3]> {
    Some(match name.trim().to_ascii_lowercase().as_str() {
        "red" => [1.0, 0.0, 0.0],
        "green" => [0.0, 1.0, 0.0],
        "blue" => [0.0, 0.0, 1.0],
        "yellow" => [1.0, 1.0, 0.0],
        "magenta" => [1.0, 0.0, 1.0],
        "cyan" => [0.0, 1.0, 1.0],
        "black" => [0.0, 0.0, 0.0],
        "white" => [1.0, 1.0, 1.0],
        _ => return None,
    })
}

// ---------------------------------------------------------------------------- the product walk

/// A representation: its items and the millimetres per its length unit.
struct Rep {
    items: Vec<u64>,
    mm: f64,
}

struct Walk<'a> {
    ex: &'a Exchange,
    item_body: &'a HashMap<u64, usize>,
    notes: &'a mut Notes,
    reps: BTreeMap<u64, Rep>,
    /// Representations related without a transformation (the same coordinates).
    linked: HashMap<u64, Vec<u64>>,
    /// Product definition → its shape representations.
    pd_reps: HashMap<u64, Vec<u64>>,
    /// Product definition → its component occurrences (`NEXT_ASSEMBLY_USAGE_OCCURRENCE` ids).
    children: BTreeMap<u64, Vec<u64>>,
    /// Occurrence → the representation relationship that places it.
    placements: HashMap<u64, u64>,
    visits: usize,
    out: Vec<StepInstance>,
    placed: HashSet<usize>,
}

/// The entity names whose first record is a representation (`name, items, context`).
fn is_representation(name: &str) -> bool {
    name.ends_with("REPRESENTATION") && !name.contains("RELATIONSHIP")
}

impl<'a> Walk<'a> {
    fn new(ex: &'a Exchange, item_body: &'a HashMap<u64, usize>, notes: &'a mut Notes) -> Walk<'a> {
        let mut w = Walk {
            ex,
            item_body,
            notes,
            reps: BTreeMap::new(),
            linked: HashMap::new(),
            pd_reps: HashMap::new(),
            children: BTreeMap::new(),
            placements: HashMap::new(),
            visits: 0,
            out: Vec::new(),
            placed: HashSet::new(),
        };
        w.index();
        w
    }

    /// Index the file's representations, their links, the products' shapes and the assemblies.
    fn index(&mut self) {
        let ex = self.ex;
        for (id, e) in &ex.entities {
            // Representations: a simple one, or a complex instance with a REPRESENTATION record.
            let rec = if e.is_complex() {
                e.record("REPRESENTATION")
            } else if is_representation(e.name()) {
                Some(e.params())
            } else {
                None
            };
            if let Some(p) = rec
                && let Some(items) = p.get(1).and_then(Param::as_list)
            {
                let items = items.iter().filter_map(Param::as_ref_id).collect();
                let mm = p.get(2).and_then(Param::as_ref_id).map_or(1.0, |c| units::context(ex, c).units.len);
                let mm = if mm.is_finite() && mm > 0.0 { mm } else { 1.0 };
                self.reps.insert(*id, Rep { items, mm });
            }
            match e.name() {
                "SHAPE_DEFINITION_REPRESENTATION" => {
                    let p = e.params();
                    let (Some(pds), Some(rep)) = (p.first().and_then(Param::as_ref_id), p.get(1).and_then(Param::as_ref_id)) else { continue };
                    if let Some(pd) = ex.get(pds).and_then(|x| x.params().get(2)).and_then(Param::as_ref_id) {
                        self.pd_reps.entry(pd).or_default().push(rep);
                    }
                }
                "NEXT_ASSEMBLY_USAGE_OCCURRENCE" => {
                    if let Some(parent) = e.params().get(3).and_then(Param::as_ref_id) {
                        self.children.entry(parent).or_default().push(*id);
                    }
                }
                "CONTEXT_DEPENDENT_SHAPE_REPRESENTATION" => {
                    let p = e.params();
                    let (Some(rel), Some(pds)) = (p.first().and_then(Param::as_ref_id), p.get(1).and_then(Param::as_ref_id)) else { continue };
                    if let Some(nauo) = ex.get(pds).and_then(|x| x.params().get(2)).and_then(Param::as_ref_id) {
                        self.placements.insert(nauo, rel);
                    }
                }
                _ => {}
            }
            // Representations in the same coordinates: a relationship with no transformation.
            if (e.name() == "SHAPE_REPRESENTATION_RELATIONSHIP" || e.name() == "REPRESENTATION_RELATIONSHIP") && !e.is_complex() {
                let p = e.params();
                if let (Some(a), Some(b)) = (p.get(2).and_then(Param::as_ref_id), p.get(3).and_then(Param::as_ref_id)) {
                    self.linked.entry(a).or_default().push(b);
                    self.linked.entry(b).or_default().push(a);
                }
            }
        }
    }

    /// Every body placed: the root products' trees, then any solid no product reached, where it is.
    fn instances(&mut self) -> Vec<StepInstance> {
        let child_pds: HashSet<u64> =
            self.children.values().flatten().filter_map(|n| self.ex.get(*n).and_then(|e| e.params().get(4)).and_then(Param::as_ref_id)).collect();
        let mut roots: Vec<u64> = self.pd_reps.keys().chain(self.children.keys()).copied().filter(|pd| !child_pds.contains(pd)).collect();
        roots.sort_unstable();
        roots.dedup();
        for pd in roots {
            let mut stack = Vec::new();
            self.product(pd, Mat4::IDENTITY, &[], 0, &mut stack);
        }
        // Solids no product's shape reaches: where they are.
        let mut loose: Vec<(u64, usize)> = self.item_body.iter().map(|(i, b)| (*i, *b)).filter(|(_, b)| !self.placed.contains(b)).collect();
        loose.sort_unstable();
        for (_, b) in loose {
            if self.out.len() >= MAX_INSTANCES {
                break;
            }
            self.out.push(StepInstance { body: b, placement: Mat4::IDENTITY, path: Vec::new() });
        }
        std::mem::take(&mut self.out)
    }

    fn stop(&mut self) -> bool {
        if self.out.len() >= MAX_INSTANCES {
            self.notes.push(format!("more than {MAX_INSTANCES} solids would be placed: the rest are left out"));
            return true;
        }
        if self.visits > MAX_VISITS {
            self.notes.push(format!("more than {MAX_VISITS} components: the rest are left out"));
            return true;
        }
        false
    }

    fn product_name(&self, pd: u64) -> String {
        let name = (|| {
            let pdf = self.ex.get(self.ex.get(pd)?.params().get(2)?.as_ref_id()?)?;
            let prod = self.ex.get(pdf.params().get(2)?.as_ref_id()?)?;
            let p = prod.params();
            let n = p.get(1).and_then(Param::as_str).filter(|s| !s.trim().is_empty()).or_else(|| p.first().and_then(Param::as_str))?;
            Some(n.trim().to_string())
        })();
        name.filter(|n| !n.is_empty()).unwrap_or_else(|| "Part".into())
    }

    /// The representations reached from `start` through links with no transformation.
    fn closure(&self, start: &[u64]) -> Vec<u64> {
        let mut seen: Vec<u64> = Vec::new();
        let mut todo: Vec<u64> = start.to_vec();
        while let Some(r) = todo.pop() {
            if seen.contains(&r) || seen.len() > 10_000 {
                continue;
            }
            seen.push(r);
            if let Some(n) = self.linked.get(&r) {
                todo.extend(n.iter().copied());
            }
        }
        seen
    }

    fn product(&mut self, pd: u64, world: Mat4, path: &[String], depth: usize, stack: &mut Vec<u64>) {
        if self.stop() {
            return;
        }
        if depth > MAX_ASSEMBLY_DEPTH || stack.contains(&pd) {
            self.notes.push("an assembly is nested too deeply or contains itself: some components were left out".into());
            return;
        }
        self.visits = self.visits.saturating_add(1);
        stack.push(pd);
        let mut path = path.to_vec();
        path.push(self.product_name(pd));
        let own = self.pd_reps.get(&pd).cloned().unwrap_or_default();
        let reps = self.closure(&own);
        for r in &reps {
            self.rep_items(*r, world, &path, 0);
        }
        let kids = self.children.get(&pd).cloned().unwrap_or_default();
        for nauo in kids {
            let Some(child) = self.ex.get(nauo).and_then(|e| e.params().get(4)).and_then(Param::as_ref_id) else { continue };
            let child_reps = self.closure(&self.pd_reps.get(&child).cloned().unwrap_or_default());
            let local = self.occurrence_matrix(nauo, &child_reps);
            let mut p = path.clone();
            if let Some(n) = self.ex.get(nauo).and_then(|e| e.params().get(1)).and_then(Param::as_str).map(str::trim).filter(|n| !n.is_empty()) {
                p.push(n.to_string());
            }
            self.product(child, world.mul(&local), &p, depth + 1, stack);
        }
        stack.pop();
    }

    /// The solids of a representation where `world` puts it, and its mapped items' solids.
    fn rep_items(&mut self, rep: u64, world: Mat4, path: &[String], depth: usize) {
        if depth > MAX_ASSEMBLY_DEPTH || self.stop() {
            return;
        }
        let Some(items) = self.reps.get(&rep).map(|r| r.items.clone()) else { return };
        let mm = self.reps.get(&rep).map_or(1.0, |r| r.mm);
        for item in items {
            if self.out.len() >= MAX_INSTANCES {
                return;
            }
            if let Some(&b) = self.item_body.get(&item) {
                self.placed.insert(b);
                self.out.push(StepInstance { body: b, placement: world, path: path.to_vec() });
                continue;
            }
            // MAPPED_ITEM(name, REPRESENTATION_MAP(origin, mapped representation), target).
            let Some(e) = self.ex.get(item).filter(|e| e.name() == "MAPPED_ITEM") else { continue };
            let p = e.params();
            let (Some(map), Some(target)) = (p.get(1).and_then(Param::as_ref_id), p.get(2).and_then(Param::as_ref_id)) else { continue };
            let Some(mp) = self.ex.get(map).map(|m| m.params()) else { continue };
            let (Some(origin), Some(mapped)) = (mp.first().and_then(Param::as_ref_id), mp.get(1).and_then(Param::as_ref_id)) else { continue };
            let inner_mm = self.reps.get(&mapped).map_or(1.0, |r| r.mm);
            let local = match (placement_matrix(self.ex, target, mm), placement_matrix(self.ex, origin, inner_mm)) {
                (Ok(t), Ok(o)) => t.mul(&rigid_inverse(&o)),
                (Err(e), _) | (_, Err(e)) => {
                    self.notes.push(format!("mapped item #{item}: {e} (placed where it is)"));
                    Mat4::IDENTITY
                }
            };
            self.visits = self.visits.saturating_add(1);
            for r in self.closure(&[mapped]) {
                self.rep_items(r, world.mul(&local), path, depth + 1);
            }
        }
    }

    /// Where an occurrence places its component in the assembly.
    fn occurrence_matrix(&mut self, nauo: u64, child_reps: &[u64]) -> Mat4 {
        let Some(&rel) = self.placements.get(&nauo) else { return Mat4::IDENTITY };
        match self.relationship_matrix(rel, child_reps) {
            Ok(m) => m,
            Err(e) => {
                self.notes.push(format!("component placement #{rel}: {e} (placed at the origin)"));
                Mat4::IDENTITY
            }
        }
    }

    fn relationship_matrix(&self, rel: u64, child_reps: &[u64]) -> std::result::Result<Mat4, String> {
        let ex = self.ex;
        let e = ex.get(rel).ok_or("missing placement")?;
        let rr = e.record("REPRESENTATION_RELATIONSHIP").ok_or("placement without representations")?;
        let (r1, r2) = (rr.get(2).and_then(Param::as_ref_id).ok_or("bad placement")?, rr.get(3).and_then(Param::as_ref_id).ok_or("bad placement")?);
        let op = e
            .record("REPRESENTATION_RELATIONSHIP_WITH_TRANSFORMATION")
            .and_then(|x| x.first())
            .and_then(Param::as_ref_id)
            .ok_or("placement without transformation")?;
        let ope = ex.get(op).ok_or("missing transformation")?;
        let (u1, u2) = (self.reps.get(&r1).map_or(1.0, |r| r.mm), self.reps.get(&r2).map_or(1.0, |r| r.mm));
        if ope.name() != "ITEM_DEFINED_TRANSFORMATION" {
            return placement_matrix(ex, op, u2);
        }
        let p = ope.params();
        let (mut i1, mut i2) =
            (p.get(2).and_then(Param::as_ref_id).ok_or("bad transformation")?, p.get(3).and_then(Param::as_ref_id).ok_or("bad transformation")?);
        // item_1 normally goes with rep_1 and item_2 with rep_2, but some writers cross them.
        // Where an item is listed says whose it is: swap only when the lists say so plainly.
        let (side1, side2) = (self.closure(&[r1]), self.closure(&[r2]));
        let lists = |side: &[u64], item: u64| side.iter().any(|r| self.reps.get(r).is_some_and(|rep| rep.items.contains(&item)));
        let (i1_in_1, i1_in_2, i2_in_1, i2_in_2) = (lists(&side1, i1), lists(&side2, i1), lists(&side1, i2), lists(&side2, i2));
        if (i1_in_2 && !i1_in_1 && !i2_in_2) || (i2_in_1 && !i2_in_2 && !i1_in_1) {
            std::mem::swap(&mut i1, &mut i2);
        }
        let m1 = placement_matrix(ex, i1, u1)?;
        let m2 = placement_matrix(ex, i2, u2)?;
        // rep_1 is normally the component: map its item onto the assembly's.
        let child_is_1 = child_reps.contains(&r1) || !child_reps.contains(&r2);
        Ok(if child_is_1 { m2.mul(&rigid_inverse(&m1)) } else { m1.mul(&rigid_inverse(&m2)) })
    }
}

/// An `AXIS2_PLACEMENT_3D` as a matrix (`world = m * p`), its location in millimetres (`mm` per
/// file unit).
fn placement_matrix(ex: &Exchange, id: u64, mm: f64) -> std::result::Result<Mat4, String> {
    let e = ex.get(id).ok_or("missing placement")?;
    if e.name() != "AXIS2_PLACEMENT_3D" {
        return Err(format!("a placement of type {} isn't read", e.name()));
    }
    let p = e.params();
    let point = |i: usize| -> Option<Vec3> {
        let c = ex.get(p.get(i)?.as_ref_id()?)?;
        let xyz = c.params().get(1)?.as_list()?;
        let v = |k: usize| xyz.get(k).and_then(Param::as_f64).filter(|x| x.is_finite());
        Some(Vec3::new(v(0)?, v(1).unwrap_or(0.0), v(2).unwrap_or(0.0)))
    };
    let origin = point(1).ok_or("a placement without a location")? * mm;
    let z = point(2).and_then(unit).unwrap_or(Vec3::new(0.0, 0.0, 1.0));
    let r = point(3).and_then(unit).unwrap_or(if z.x.abs() < 0.9 { Vec3::new(1.0, 0.0, 0.0) } else { Vec3::new(0.0, 1.0, 0.0) });
    let x = unit(r - z * r.dot(z)).ok_or("a placement whose axes are parallel")?;
    let y = z.cross(x);
    Ok(Mat4 { m: [[x.x, y.x, z.x, origin.x], [x.y, y.y, z.y, origin.y], [x.z, y.z, z.z, origin.z], [0.0, 0.0, 0.0, 1.0]] })
}

fn unit(v: Vec3) -> Option<Vec3> {
    let l = v.dot(v).sqrt();
    (l.is_finite() && l > 1e-12).then(|| v * (1.0 / l))
}

/// The inverse of a rotation and translation.
fn rigid_inverse(m: &Mat4) -> Mat4 {
    let r = |i: usize, j: usize| m.m.get(i).and_then(|row| row.get(j)).copied().unwrap_or(0.0);
    let t = Vec3::new(r(0, 3), r(1, 3), r(2, 3));
    let col = |j: usize| Vec3::new(r(0, j), r(1, j), r(2, j));
    let (a, b, c) = (col(0), col(1), col(2));
    Mat4 { m: [[a.x, a.y, a.z, -a.dot(t)], [b.x, b.y, b.z, -b.dot(t)], [c.x, c.y, c.z, -c.dot(t)], [0.0, 0.0, 0.0, 1.0]] }
}

// --------------------------------------------------------------------------------- the writer

/// A solid to write: its body in its own coordinates and where it sits.
pub struct StepSolid<'a> {
    pub name: String,
    pub body: &'a Body,
    /// Where the body sits (`world = placement * p`), in drawing units.
    pub placement: Mat4,
    pub colour: Option<[f32; 3]>,
    /// Solids with the same key share one body: it is written once and placed each time.
    pub key: usize,
}

/// What the header of a written file says.
pub struct StepHeader {
    pub file_name: String,
    pub time_stamp: String,
    pub author: String,
    pub organization: String,
    /// The program, e.g. "DraftCraft 2.2.4".
    pub program: String,
}

/// Most solids written to one file.
pub const MAX_WRITE_SOLIDS: usize = 200_000;

/// Write solids as an AP242 file in millimetres (`mm` millimetres per drawing unit): one part
/// per distinct body, placed by the root product once for each solid. A solid whose placement
/// is not a rotation and a translation (scaled or mirrored) is written as a part of its own,
/// moved into place.
///
/// # Errors
///
/// No solid, too many, a unit that is not a positive number, or a body the kernel can't write.
pub fn write_step(solids: &[StepSolid<'_>], mm: f64, header: &StepHeader) -> Result<String> {
    if solids.is_empty() {
        return Err(err("there are no 3D solids to write"));
    }
    if solids.len() > MAX_WRITE_SOLIDS {
        return Err(err(format!("more than {MAX_WRITE_SOLIDS} solids")));
    }
    if !(mm.is_finite() && mm > 0.0) {
        return Err(err("the drawing's unit has no size"));
    }
    let to_mm = Mat4::scale_about(Vec3::new(0.0, 0.0, 0.0), mm);
    // Parts: (name, body in mm, colour) for each distinct body, or each solid placed as is.
    let mut parts: Vec<(String, Body, Option<[f32; 3]>)> = Vec::new();
    let mut by_key: HashMap<usize, usize> = HashMap::new();
    let mut placed: Vec<(usize, [[f64; 4]; 4], String)> = Vec::new();
    for (i, s) in solids.iter().enumerate() {
        let name = if s.name.trim().is_empty() { format!("Solid {}", i + 1) } else { s.name.trim().to_string() };
        if let Some(rot) = rigid(&s.placement) {
            let part = match by_key.get(&s.key) {
                Some(&p) => p,
                None => {
                    let b = if (mm - 1.0).abs() > 1e-15 { s.body.transformed(&to_mm)? } else { Body(s.body.0.copy()?) };
                    parts.push((name.clone(), b, s.colour));
                    by_key.insert(s.key, parts.len() - 1);
                    parts.len() - 1
                }
            };
            let t = Vec3::new(rot.m[0][3], rot.m[1][3], rot.m[2][3]) * mm;
            let m = Mat4 {
                m: [
                    [rot.m[0][0], rot.m[0][1], rot.m[0][2], t.x],
                    [rot.m[1][0], rot.m[1][1], rot.m[1][2], t.y],
                    [rot.m[2][0], rot.m[2][1], rot.m[2][2], t.z],
                    [0.0, 0.0, 0.0, 1.0],
                ],
            };
            placed.push((part, column_major(&m), name));
        } else {
            let b = s.body.transformed(&to_mm.mul(&s.placement))?;
            parts.push((name.clone(), b, s.colour));
            placed.push((parts.len() - 1, column_major(&Mat4::IDENTITY), name));
        }
    }
    let mut records = Vec::with_capacity(parts.len());
    for (name, b, _) in &parts {
        let (r, _) = b.0.to_record().map_err(|e| err(format!("{name}: {e}")))?;
        records.push(r);
    }
    let mut products: Vec<ExportProduct<'_>> = Vec::with_capacity(parts.len() + 1);
    let root_name =
        std::path::Path::new(&header.file_name).file_stem().and_then(|s| s.to_str()).filter(|s| !s.is_empty()).unwrap_or("Drawing").to_string();
    products.push(ExportProduct { name: root_name, bodies: Vec::new(), children: placed.iter().map(|(p, m, n)| (p + 1, *m, n.clone())).collect() });
    for ((name, _, colour), record) in parts.iter().zip(&records) {
        let color = colour.map(|rgb| Colour { rgb, opacity: 1.0, name: String::new() });
        products.push(ExportProduct {
            name: name.clone(),
            bodies: vec![ExportBody { name: name.clone(), record, color, faces: Vec::new(), layer: String::new() }],
            children: Vec::new(),
        });
    }
    let h = Header {
        file_name: header.file_name.clone(),
        time_stamp: header.time_stamp.clone(),
        author: header.author.clone(),
        organization: header.organization.clone(),
        description: "DraftCraft 3D solids".into(),
        preprocessor_version: header.program.clone(),
        originating_system: header.program.clone(),
    };
    product::products(&products, 0, &h).map_err(|e| err(format!("the STEP file couldn't be written ({e})")))
}

/// The placement as a rotation and a translation, when it is one (no scale, no mirror).
fn rigid(m: &Mat4) -> Option<Mat4> {
    let r = |i: usize, j: usize| m.m.get(i).and_then(|row| row.get(j)).copied().unwrap_or(f64::NAN);
    let col = |j: usize| Vec3::new(r(0, j), r(1, j), r(2, j));
    let (a, b, c) = (col(0), col(1), col(2));
    let ok = |x: f64, want: f64| (x - want).abs() <= 1e-9;
    let bottom = ok(r(3, 0), 0.0) && ok(r(3, 1), 0.0) && ok(r(3, 2), 0.0) && ok(r(3, 3), 1.0);
    let ortho = ok(a.dot(a), 1.0) && ok(b.dot(b), 1.0) && ok(c.dot(c), 1.0) && ok(a.dot(b), 0.0) && ok(a.dot(c), 0.0) && ok(b.dot(c), 0.0);
    (bottom && ortho && a.cross(b).dot(c) > 0.0 && (0..3).all(|i| r(i, 3).is_finite())).then_some(*m)
}

/// The writer's placement: column-major, translation in the fourth column.
fn column_major(m: &Mat4) -> [[f64; 4]; 4] {
    let mut k = [[0.0; 4]; 4];
    for (i, row) in m.m.iter().enumerate() {
        for (j, v) in row.iter().enumerate() {
            if let Some(cell) = k.get_mut(j).and_then(|c| c.get_mut(i)) {
                *cell = *v;
            }
        }
    }
    k
}

#[cfg(test)]
mod tests;
