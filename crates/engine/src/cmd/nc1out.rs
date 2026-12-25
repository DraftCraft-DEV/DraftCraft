//! NC1OUT: DSTV NC files for a cutting machine, written by `draftcraft-dstv`, the same writer as
//! D.E.V.'s NC1 plugins.
//!
//! - Parts (`draftcraft_doc::parts`): one file each, with the quantity its copies ask for together.
//!   An unchanged part is the file it came from, byte for byte but for what PARTDATA changed; an
//!   edited plate is written from its geometry.
//! - A plate that is only drawn: the largest closed polyline in model space (or the one chosen) is
//!   the plate, the closed polylines inside it its cut-outs and the circles inside it its holes;
//!   the thickness is given.

use std::collections::HashMap;

use draftcraft_doc::parts::{self, Nc1Written};
use draftcraft_doc::{Block, Drawing, Entity, EntityKind, Handle};
use draftcraft_dstv::nc1::{Nc1Header, Nc1Num};
use serde_json::{Value, json};

use super::machines::{SelOutcome, SelectPhase};
use super::{CommandSpec, bad, bool_or, str_param};
use crate::{Result, Session};

pub fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("nc1out", "Export NC1 (DSTV)...", run_nc1out)
            .menu(&["File", "Export NC1 (DSTV)..."])
            .params("Parts: {handles?: copies of parts, blocks?: [names] (default: the selected parts, else every part in the current space), path?: the file of one part, or folder?: a folder that gets MARK.nc1 for each, overwrite?: bool (default false)} → {files: [{mark, block, quantity, path? | text, bytes, original: written as the file it came from, skipped: objects an NC1 file can't say, leftOut: [blocks of its file that are not in the geometry]}], failed: [{block, error}], message}: one DSTV NC file for each part, asking for as many as its copies do together. A plate that is only drawn: {thickness (in drawing units), path? (else returns the file's text as `text`), outline?: handle (a closed polyline; default the largest in model space), piece?, order?, drawing?, phase?, grade?, quantity?: (default 1)} → {path? | text, bytes, holes, cutouts, skipped}: the plate's outline, the closed polylines inside it as cut-outs and the circles inside it as holes, in millimetres")
            .interactive(|_| Ok(Box::new(Nc1OutM::default())))
            .noundo(),
    ]
}

/// What an NC1 file written from a drawing says about the part.
#[derive(Clone, Debug, Default)]
pub struct PlateInfo {
    pub order: String,
    pub drawing: String,
    pub phase: String,
    pub piece: String,
    pub grade: String,
    pub quantity: u32,
}

/// A plate drawn in model space as an NC1 file: `outline` (a closed polyline; else the largest
/// closed polyline in model space) is the plate, the closed polylines inside it its cut-outs, the
/// circles inside it its holes; `thickness` in drawing units. Coordinates are written in
/// millimetres, moved so the plate's lower left corner is at 0,0. Returns the file's text and how
/// many objects inside the outline were not written (open curves, text, other kinds).
pub fn write_plate(d: &Drawing, outline: Option<Handle>, thickness: f64, info: &PlateInfo) -> std::result::Result<(String, usize), String> {
    let mm = d.mm_per_unit();
    let objects: Vec<&Entity> = d.model.iter().map(|e| &**e).collect();
    let shape = parts::plate_shape(&objects, outline, mm, false)?;
    let s = |v: &str| v.trim().to_string();
    let header = Nc1Header {
        order: s(&info.order),
        drawing: s(&info.drawing),
        phase: s(&info.phase),
        piece: s(&info.piece),
        steel_grade: s(&info.grade),
        quantity: Some(Nc1Num { value: f64::from(info.quantity.max(1)), suffix: String::new() }),
        ..Nc1Header::default()
    };
    Ok((draftcraft_dstv::write_nc1(&shape.nc1(&header, thickness * mm)?), shape.skipped))
}

// ---------------- parts ----------------

/// A placed copy of a part, also one inside another block or an array.
struct Placed {
    /// Its scale along X, Y and Z, every block it is in included.
    scale: [f64; 3],
    mirrored: bool,
    /// How many pieces it asks for.
    pieces: i64,
}

/// A part to write, and its chosen copies.
struct Order {
    block: String,
    copies: Vec<Placed>,
}

/// Most references looked at in blocks inside blocks.
const MAX_NESTED: usize = 1_000_000;

/// The parts found so far.
#[derive(Default)]
struct Orders {
    list: Vec<Order>,
    at: HashMap<String, usize>,
    looked_at: usize,
}

impl Orders {
    fn part(&mut self, block: &str) -> Option<&mut Order> {
        let i = *self.at.entry(block.to_ascii_uppercase()).or_insert(self.list.len());
        if i == self.list.len() {
            self.list.push(Order { block: block.to_string(), copies: Vec::new() });
        }
        self.list.get_mut(i)
    }
    /// Adds the part `e` is a copy of, or the parts inside the block or array it refers to; false
    /// when there is none.
    fn add(&mut self, d: &Drawing, e: &Entity, outer: &Placed, depth: usize) -> bool {
        let EntityKind::Insert(i) = &e.kind else { return false };
        self.looked_at += 1;
        if self.looked_at > MAX_NESTED || depth > draftcraft_doc::MAX_BLOCK_DEPTH {
            return false;
        }
        let Some(b) = d.block(&i.block) else { return false };
        let cells = i64::from(i.rows.max(1)).saturating_mul(i64::from(i.cols.max(1)));
        let part = parts::is_part(b);
        let own = if part { parts::quantity_of(e) } else { 1 };
        let [x, y, z] = outer.scale;
        let here = Placed {
            scale: [x * i.scale.x, y * i.scale.y, z * i.scale.z],
            mirrored: outer.mirrored != (i.scale.x * i.scale.y < 0.0),
            pieces: outer.pieces.saturating_mul(cells).saturating_mul(own),
        };
        if part {
            if let Some(o) = self.part(&b.name) {
                o.copies.push(here);
            }
            return true;
        }
        let mut any = false;
        for e in b.entities.iter() {
            any |= self.add(d, e, &here, depth + 1);
        }
        any
    }
}

impl Orders {
    /// An error when not everything was looked at: the quantities would be too low.
    fn complete(self) -> Result<Orders> {
        if self.looked_at > MAX_NESTED {
            return Err(bad("nc1out", format!("the blocks hold more than {MAX_NESTED} copies; choose fewer at a time")));
        }
        Ok(self)
    }
}

/// A copy placed straight in the drawing.
const TOP: Placed = Placed { scale: [1.0; 3], mirrored: false, pieces: 1 };

/// How many pieces the copies ask for together. A copy that isn't the part at its true size and
/// the right way round is an error: the file would be of another part.
fn wanted(d: &Drawing, o: &Order, b: &Block) -> std::result::Result<i64, String> {
    let k = d.insertion_factor(b.units);
    let may_mirror = parts::part_of(b).and_then(parts::Found::read).is_none_or(|p| p.may_mirror);
    // The Z scale of a flat part's copy changes nothing about it.
    let axes = if b.entities.iter().any(|e| matches!(e.kind, EntityKind::Solid3d(_))) { 3 } else { 2 };
    for c in &o.copies {
        if !c.scale.iter().take(axes).all(|s| (s.abs() / k - 1.0).abs() < 1e-6) {
            return Err(format!("a copy of {} is scaled; an NC1 file is written at the part's own size", b.name));
        }
        if c.mirrored && !may_mirror {
            return Err(format!("a copy of {} is mirrored, and that part must not be; EXPLODE the copy and MAKEPART a part of its own", b.name));
        }
    }
    Ok(o.copies.iter().fold(0i64, |n, c| n.saturating_add(c.pieces)).max(1))
}

/// Which parts `p` means; empty when it means a plate that is only drawn.
fn chosen_parts(s: &Session, p: &Value) -> Result<Vec<Order>> {
    let given = |k: &str| p.get(k).is_some_and(|v| !v.is_null());
    if given("thickness") || given("outline") {
        return Ok(Vec::new());
    }
    let d = s.doc()?;
    let mut out = Orders::default();
    if given("handles") || given("handle") {
        for h in super::targets(s, p)? {
            if !d.entity(h).is_some_and(|e| out.add(d, e, &TOP, 0)) {
                return Err(bad("nc1out", format!("the object {} is not a part; MAKEPART makes one", h.hex())));
            }
        }
        return Ok(out.complete()?.list);
    }
    // The copies in the current space say how many of a part named by its block.
    let named = if given("blocks") { Some(super::parts::part_refs("nc1out", s, p)?) } else { None };
    let selected = s.selection();
    if named.is_none() && !selected.is_empty() {
        for e in selected.iter().filter_map(|h| d.entity(*h)) {
            out.add(d, e, &TOP, 0);
        }
        // Nothing selected is a part: every part is meant.
        if !out.list.is_empty() {
            return Ok(out.complete()?.list);
        }
    }
    let space = s.space();
    for e in d.space(&space).into_iter().flat_map(|st| st.iter()) {
        out.add(d, e, &TOP, 0);
    }
    let mut out = out.complete()?;
    let Some(named) = named else { return Ok(out.list) };
    let mut list = Vec::new();
    for r in named {
        let found = out.at.get(&r.block.to_ascii_uppercase()).and_then(|i| out.list.get_mut(*i)).map(|o| std::mem::take(&mut o.copies));
        list.push(Order { block: r.block, copies: found.unwrap_or_default() });
    }
    Ok(list)
}

struct Written {
    mark: String,
    block: String,
    quantity: i64,
    file: Nc1Written,
}

fn write_parts(s: &mut Session, refs: &[Order], p: &Value) -> Result<Value> {
    let d = s.doc()?;
    let (mut written, mut failed) = (Vec::new(), Vec::new());
    for r in refs {
        let Some(b) = d.block(&r.block) else { continue };
        let made = wanted(d, r, b).and_then(|n| parts::part_nc1(d, b, n).map(|w| (n, w)));
        match made {
            Ok((quantity, file)) => {
                let mark = parts::part_of(b).and_then(parts::Found::read).map_or_else(|| b.name.clone(), |p| p.mark);
                written.push(Written { mark, block: b.name.clone(), quantity, file });
            }
            Err(e) => failed.push((b.name.clone(), e.trim_start_matches("NC1: ").to_string())),
        }
    }
    if written.is_empty() {
        return Err(bad("nc1out", failed.first().map_or_else(|| "there are no parts to write".to_string(), |(_, e)| e.clone())));
    }
    let (path, folder) = (str_param(p, "path"), str_param(p, "folder"));
    if path.is_some() && written.len() + failed.len() > 1 {
        return Err(bad("nc1out", format!("there are {} parts; give a `folder` for their files", written.len() + failed.len())));
    }
    // Each part's file, named after its mark.
    let mut names: std::collections::HashSet<String> = std::collections::HashSet::new();
    let targets: Vec<Option<String>> = written
        .iter()
        .map(|w| {
            path.map(str::to_string).or_else(|| {
                let name = parts::file_name(&w.mark, |n| names.contains(&n.to_lowercase()));
                names.insert(name.to_lowercase());
                folder.map(|f| std::path::Path::new(f).join(format!("{name}.nc1")).to_string_lossy().to_string())
            })
        })
        .collect();
    let exists = |t: &&String| std::path::Path::new(t.as_str()).exists();
    if !bool_or(p, "overwrite", false) {
        let there: Vec<&String> = targets.iter().flatten().filter(exists).collect();
        if let Some(first) = there.first() {
            return Err(bad("nc1out", format!("{} file(s) exist already ({first}); give `overwrite` to replace them", there.len())));
        }
    }
    let new_folder = targets.iter().flatten().next().and_then(|t| super::file::new_folder(t));
    let mut files = Vec::new();
    for (w, t) in written.iter().zip(&targets) {
        let mut f = json!({
            "mark": w.mark, "block": w.block, "quantity": w.quantity, "bytes": w.file.bytes.len(),
            "original": w.file.original, "skipped": w.file.skipped, "leftOut": w.file.left_out,
        });
        match t {
            Some(t) => {
                super::exchange::write_file("nc1out", t, &w.file.bytes)?;
                f["path"] = json!(t);
            }
            None => f["text"] = json!(String::from_utf8_lossy(&w.file.bytes)),
        }
        files.push(f);
    }
    let mut message = match (targets.first(), written.len()) {
        (Some(Some(t)), 1) => format!("Wrote {t}"),
        (Some(Some(_)), n) => format!("Wrote {n} NC1 files to {}", folder.unwrap_or_default()),
        (_, n) => format!("{n} part(s) written as NC1"),
    };
    if !failed.is_empty() {
        message.push_str(&format!("; {} part(s) could not be written", failed.len()));
    }
    for w in written.iter().filter(|w| w.file.skipped > 0 || !w.file.left_out.is_empty()) {
        let mut what = Vec::new();
        if w.file.skipped > 0 {
            what.push(format!("{} object(s) that an NC1 file can't say", w.file.skipped));
        }
        if !w.file.left_out.is_empty() {
            what.push(format!("the {} data of the file it came from", w.file.left_out.join(", ")));
        }
        s.echo(format!("{} was edited, and its file is made from its geometry without {}.", w.mark, what.join(" and ")));
    }
    for (b, e) in &failed {
        s.echo(format!("{b}: {e}"));
    }
    let failed: Vec<Value> = failed.into_iter().map(|(b, e)| json!({ "block": b, "error": e })).collect();
    let mut r = json!({ "files": files, "failed": failed, "message": message });
    super::file::report_new_folder(s, &mut r, new_folder);
    Ok(r)
}

fn run_nc1out(s: &mut Session, p: &Value) -> Result<Value> {
    let refs = chosen_parts(s, p)?;
    if !refs.is_empty() {
        return write_parts(s, &refs, p);
    }
    let thickness = p
        .get("thickness")
        .and_then(Value::as_f64)
        .filter(|t| t.is_finite() && *t > 0.0)
        .ok_or_else(|| bad("nc1out", "`thickness` (the plate's thickness, in drawing units) is required"))?;
    let outline = match p.get("outline") {
        None | Some(Value::Null) => None,
        Some(v) => Some(
            v.as_str()
                .and_then(draftcraft_doc::Handle::parse_hex)
                .or_else(|| v.as_u64().map(draftcraft_doc::Handle))
                .ok_or_else(|| bad("nc1out", "`outline` must be a closed polyline's handle"))?,
        ),
    };
    let text = |k: &str| str_param(p, k).unwrap_or_default().chars().take(200).collect::<String>();
    let quantity = p.get("quantity").and_then(Value::as_u64).map_or(1, |q| u32::try_from(q.clamp(1, 1_000_000)).unwrap_or(1));
    let info =
        PlateInfo { order: text("order"), drawing: text("drawing"), phase: text("phase"), piece: text("piece"), grade: text("grade"), quantity };
    let (nc1, skipped) = write_plate(s.doc()?, outline, thickness, &info).map_err(|e| bad("nc1out", e))?;
    let part = draftcraft_dstv::read_nc1(&nc1).map_err(|e| bad("nc1out", e))?;
    let (holes, cutouts) = (part.holes.len(), part.cutouts.len());
    let path = str_param(p, "path");
    let folder = path.and_then(super::file::new_folder);
    let mut r = match path {
        Some(path) => {
            super::exchange::write_file("nc1out", path, nc1.as_bytes())?;
            json!({ "path": path, "bytes": nc1.len(), "holes": holes, "cutouts": cutouts, "skipped": skipped, "message": format!("Wrote the plate to {path}") })
        }
        None => json!({ "text": nc1, "bytes": nc1.len(), "holes": holes, "cutouts": cutouts, "skipped": skipped }),
    };
    if skipped > 0 {
        s.echo(format!("NC1OUT: {skipped} object(s) inside the plate are not holes or cut-outs and were not written."));
    }
    super::file::report_new_folder(s, &mut r, folder);
    Ok(r)
}

/// NC1OUT at the command line. With parts in the drawing: which parts, then the file, or the folder
/// for several. Else, and with the Plate option: the file's name, the plate's thickness, then its
/// outline (Enter takes the largest closed polyline).
#[derive(Default)]
struct Nc1OutM {
    sel: SelectPhase,
    stage: Stage,
    path: Option<String>,
    thickness: Option<f64>,
}

#[derive(Default, PartialEq)]
enum Stage {
    #[default]
    Plate,
    /// Choosing parts; how many the current space has.
    Parts(usize),
    /// Where these parts go.
    Target(Vec<Handle>, usize),
    /// Replace the files that are there?
    Replace(Vec<Handle>, usize),
}

impl Nc1OutM {
    /// Those of `hs` that are parts or hold some, and how many parts that makes.
    fn with_parts(s: &Session, hs: &[Handle]) -> Result<(Vec<Handle>, usize)> {
        let d = s.doc()?;
        let mut o = Orders::default();
        let hs: Vec<Handle> = hs.iter().copied().filter(|h| d.entity(*h).is_some_and(|e| o.add(d, e, &TOP, 0))).collect();
        Ok((hs, o.list.len()))
    }
    fn all(s: &Session) -> Result<Vec<Handle>> {
        Ok(s.doc()?.space(&s.space()).map(|st| st.handles()).unwrap_or_default())
    }
    /// The chosen objects' parts.
    fn take(&mut self, s: &mut Session, hs: &[Handle]) -> Result<crate::Step> {
        let (hs, n) = Self::with_parts(s, hs)?;
        if hs.is_empty() {
            s.echo("No parts selected.");
        } else {
            self.stage = Stage::Target(hs, n);
        }
        Ok(crate::Step::Continue)
    }
    fn write(&mut self, s: &mut Session, hs: Vec<Handle>, parts: usize, overwrite: bool) -> Result<crate::Step> {
        let Some(path) = self.path.clone() else { return Ok(crate::Step::Continue) };
        let mut p = json!({ "handles": hs.iter().map(|h| h.hex()).collect::<Vec<_>>(), "overwrite": overwrite });
        p[if parts == 1 { "path" } else { "folder" }] = json!(path);
        let r = match run_nc1out(s, &p) {
            Err(e) if !overwrite && e.to_string().contains("exist already") => {
                self.stage = Stage::Replace(hs, parts);
                return Ok(crate::Step::Continue);
            }
            r => r?,
        };
        s.echo(r["message"].as_str().unwrap_or_default().to_string());
        Ok(crate::Step::Done)
    }
}

/// `t` as a file name ending in .nc1.
fn nc1_path(t: &str) -> String {
    let nc1 = std::path::Path::new(t).extension().is_some_and(|e| e.eq_ignore_ascii_case("nc1"));
    if nc1 { t.to_string() } else { format!("{t}.nc1") }
}

impl crate::Interactive for Nc1OutM {
    fn name(&self) -> &'static str {
        "NC1OUT"
    }
    fn begin(&mut self, s: &mut Session) -> Result<crate::Step> {
        let (hs, _) = Self::with_parts(s, &Self::all(s)?)?;
        if !hs.is_empty() {
            self.stage = Stage::Parts(hs.len());
            let sel = SelectPhase::begin(s);
            if sel.done && !Self::with_parts(s, &sel.picked)?.0.is_empty() {
                return self.take(s, &sel.picked);
            }
        }
        Ok(crate::Step::Continue)
    }
    fn prompt(&self, _s: &Session) -> crate::Prompt {
        use crate::{Accept, Prompt};
        match (&self.stage, &self.path, self.thickness) {
            (Stage::Parts(n), ..) if self.sel.picked.is_empty() => {
                Prompt::new("Select parts to write", Accept::SELECT).kw(&["Plate"]).default(format!("all {n}"))
            }
            (Stage::Parts(_), ..) => self.sel.prompt(),
            (Stage::Target(_, 1), ..) => Prompt::new("Enter NC1 file name", Accept::TEXT),
            (Stage::Target(..), ..) => Prompt::new("Enter the folder for the NC1 files", Accept::TEXT),
            (Stage::Replace(..), ..) => {
                Prompt::new("There are files of that name already. Replace them?", Accept::TEXT).kw(&["Yes", "No"]).default("No")
            }
            (Stage::Plate, None, _) => Prompt::new("Enter NC1 file name", Accept::TEXT),
            (Stage::Plate, Some(_), None) => Prompt::new("Specify plate thickness", Accept::NUMBER),
            (Stage::Plate, Some(_), Some(_)) => Prompt::new("Select the plate outline <largest closed polyline>", Accept::SELECT),
        }
    }
    fn input(&mut self, s: &mut Session, i: crate::Input) -> Result<crate::Step> {
        use crate::{Input, Step};
        if i == Input::Cancel {
            return Ok(Step::Done);
        }
        let typed = |i: &Input| match i {
            Input::Text(t) | Input::Keyword(t) => Some(t.trim().trim_matches('"').to_string()).filter(|t| !t.is_empty()),
            _ => None,
        };
        match &self.stage {
            Stage::Parts(_) => {
                if typed(&i).is_some_and(|t| t.eq_ignore_ascii_case("plate") || t.eq_ignore_ascii_case("p")) {
                    self.stage = Stage::Plate;
                    return Ok(Step::Continue);
                }
                if i == Input::Enter && self.sel.picked.is_empty() {
                    let all = Self::all(s)?;
                    return self.take(s, &all);
                }
                return match self.sel.feed(s, &i)? {
                    SelOutcome::Done(hs) => {
                        self.sel = SelectPhase::default();
                        self.take(s, &hs)
                    }
                    _ => Ok(Step::Continue),
                };
            }
            Stage::Target(hs, n) => {
                let Some(t) = typed(&i) else { return Ok(Step::Continue) };
                let (hs, n) = (hs.clone(), *n);
                self.path = Some(if n == 1 { nc1_path(&t) } else { t });
                return self.write(s, hs, n, false);
            }
            Stage::Replace(hs, n) => {
                let (hs, n) = (hs.clone(), *n);
                if typed(&i).is_some_and(|t| t.to_ascii_uppercase().starts_with('Y')) {
                    return self.write(s, hs, n, true);
                }
                self.stage = Stage::Target(hs, n);
                return Ok(Step::Continue);
            }
            Stage::Plate => {}
        }
        let finish = |s: &mut Session, path: &str, t: f64, outline: Option<Handle>| -> Result<Step> {
            let mut p = json!({ "path": path, "thickness": t });
            if let Some(h) = outline {
                p["outline"] = json!(h.hex());
            }
            let r = run_nc1out(s, &p)?;
            s.echo(format!("Wrote {} with {} hole(s) and {} cut-out(s).", path, r["holes"], r["cutouts"]));
            Ok(Step::Done)
        };
        match (&self.path, self.thickness, i) {
            (None, _, i) => {
                self.path = typed(&i).map(|t| nc1_path(&t));
                Ok(Step::Continue)
            }
            (Some(_), None, Input::Text(t)) => {
                let v = super::machines::number(&t)
                    .filter(|v| v.is_finite() && *v > 0.0)
                    .ok_or_else(|| bad("nc1out", "Requires a thickness greater than 0."))?;
                self.thickness = Some(v);
                Ok(Step::Continue)
            }
            (Some(path), Some(t), Input::Enter) => {
                let path = path.clone();
                finish(s, &path, t, None)
            }
            (Some(path), Some(t), Input::Pick(hs)) => {
                let path = path.clone();
                finish(s, &path, t, hs.first().copied())
            }
            _ => Ok(Step::Continue),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use draftcraft_geom::{PolyVertex, Vec2, Vec3};

    /// A plate drawn off the origin, with a hole inside it and a circle outside it.
    #[test]
    fn a_plate_drawn_in_draftcraft_writes_and_reads_back() {
        let mut d = Drawing::new_metric();
        d.header.set_i64("INSUNITS", 4);
        let pts = [(10.0, 10.0), (310.0, 10.0), (310.0, 160.0), (10.0, 160.0)];
        let outline = draftcraft_doc::LwPolyline {
            vertices: pts.iter().map(|(x, y)| PolyVertex::new(Vec2::new(*x, *y))).collect(),
            closed: true,
            const_width: 0.0,
            elevation: 0.0,
            plinegen: false,
        };
        let h = d.new_handle();
        d.model.push(Entity::new(h, EntityKind::LwPolyline(outline)));
        for x in [60.0, 900.0] {
            let c = d.new_handle();
            d.model.push(Entity::new(c, EntityKind::Circle(draftcraft_doc::Circle { center: Vec3::new(x, 60.0, 0.0), radius: 11.0 })));
        }
        let info = PlateInfo { piece: "P7".into(), grade: "S355".into(), quantity: 3, ..PlateInfo::default() };
        let (text, skipped) = write_plate(&d, None, 12.0, &info).expect("writes");
        assert_eq!(skipped, 0);
        let back = draftcraft_dstv::read_nc1(&text).expect("reads back");
        assert_eq!(back.header.piece, "P7");
        assert_eq!(back.holes.len(), 1, "the circle outside the plate is not a hole");
        let plate = draftcraft_dstv::Plate::new(&back, None).expect("a plate");
        assert!((plate.thickness - 12.0).abs() < 1e-9);
        let area = 300.0 * 150.0 - std::f64::consts::PI * 11.0 * 11.0;
        assert!((plate.area() - area).abs() < 0.5, "{} vs {area}", plate.area());
        // Moved to 0,0.
        assert_eq!(plate.holes.first().map(|(p, _)| (p.x, p.y)), Some((50.0, 50.0)));
        // Chosen by its handle, the same plate.
        assert!(write_plate(&d, Some(h), 12.0, &info).is_ok());
        // No outline, or no thickness: errors, not crashes.
        assert!(write_plate(&Drawing::new_metric(), None, 12.0, &info).is_err());
        assert!(write_plate(&d, None, 0.0, &info).is_err());
        assert!(write_plate(&d, None, f64::NAN, &info).is_err());
    }

    /// A rounded corner (a bulge) is written as the arc's radius on the corner it leaves, and a
    /// cut-out drawn clockwise is written as the files write it.
    #[test]
    fn arcs_and_cutouts_write_as_the_files_write_them() {
        let mut d = Drawing::new_metric();
        d.header.set_i64("INSUNITS", 4);
        let mut vs: Vec<PolyVertex> =
            [(0.0, 0.0), (90.0, 0.0), (100.0, 10.0), (100.0, 100.0), (0.0, 100.0)].iter().map(|(x, y)| PolyVertex::new(Vec2::new(*x, *y))).collect();
        // A quarter circle from (90,0) to (100,10), counter-clockwise: bulge tan(90°/4).
        if let Some(v) = vs.get_mut(1) {
            v.bulge = (std::f64::consts::FRAC_PI_2 / 4.0).tan();
        }
        let h = d.new_handle();
        d.model.push(Entity::new(
            h,
            EntityKind::LwPolyline(draftcraft_doc::LwPolyline { vertices: vs, closed: true, const_width: 0.0, elevation: 0.0, plinegen: false }),
        ));
        let hole: Vec<PolyVertex> =
            [(40.0, 40.0), (40.0, 60.0), (60.0, 60.0), (60.0, 40.0)].iter().map(|(x, y)| PolyVertex::new(Vec2::new(*x, *y))).collect();
        let c = d.new_handle();
        d.model.push(Entity::new(
            c,
            EntityKind::LwPolyline(draftcraft_doc::LwPolyline { vertices: hole, closed: true, const_width: 0.0, elevation: 0.0, plinegen: false }),
        ));
        let (text, _) = write_plate(&d, Some(h), 10.0, &PlateInfo::default()).expect("writes");
        let part = draftcraft_dstv::read_nc1(&text).expect("reads");
        let plate = draftcraft_dstv::Plate::new(&part, None).expect("a plate");
        assert_eq!(plate.cutouts.len(), 1, "{:?}", plate.losses);
        let want = 10_000.0 - 100.0 * (1.0 - std::f64::consts::FRAC_PI_4) - 400.0;
        assert!((plate.area() - want).abs() < 0.05, "{} vs {want}", plate.area());
    }
}
