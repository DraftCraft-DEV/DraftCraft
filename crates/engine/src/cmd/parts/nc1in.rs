//! NC1IN: DSTV NC files brought in as parts, one a file, laid out in a grid.

use draftcraft_doc::{Drawing, EntityKind};
use draftcraft_geom::Vec2;
use serde_json::{Value, json};

use super::{CommandSpec, bad, point_param, str_param};
use crate::{Accept, Input, Interactive, Prompt, Result, Session, Step};

/// Most files read in one go.
const MAX_FILES: usize = 2000;
/// Longest file read: one that is longer is not an NC1 file.
#[cfg(not(target_arch = "wasm32"))]
const MAX_BYTES: usize = 16 * 1024 * 1024;

pub(super) fn spec() -> CommandSpec {
    CommandSpec::new("nc1in", "Import NC1 Parts...", run_nc1in)
        .menu(&["Insert", "NC1 Parts..."])
        .params("{paths?: [files], folder?: a folder whose .nc1 and .nc files are read, files?: [{name, data: base64}], at?: [x, y] (the grid's lower left corner, default 0,0), columns?} → {imported, handles, parts: [{file, mark, block, insert}], failed: [{file, error}], notes: [text], message}: each DSTV NC file as a part (a block with part data, in millimetres, brought to the drawing's units), laid out in a grid. A file that can't be read is reported and the others come in")
        .interactive(|_| Ok(Box::new(Nc1InM::default())))
}

/// Whether a file name is a DSTV NC file's (`.nc1`, `.nc`).
pub(in crate::cmd) fn is_nc1_name(name: &str) -> bool {
    let e = std::path::Path::new(name).extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    matches!(e.as_str(), "nc1" | "nc")
}

/// Sizes a read part's references for a drawing with `k` of its units in one of the file's.
pub(in crate::cmd) fn resize(src: &mut Drawing, k: f64) {
    for h in src.model.handles() {
        src.model.modify(h, |e| {
            if let EntityKind::Insert(i) = &mut e.kind {
                i.insert = i.insert * k;
                i.scale = i.scale * k;
            }
        });
    }
}

struct Incoming {
    file: String,
    src: Drawing,
    min: Vec2,
    size: Vec2,
}

fn file_of(path: &str) -> String {
    std::path::Path::new(path).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| path.to_string())
}

/// The NC1 files of a folder, by name.
#[cfg(not(target_arch = "wasm32"))]
fn folder_files(folder: &str) -> Result<Vec<String>> {
    let read = std::fs::read_dir(folder).map_err(|e| bad("nc1in", format!("{folder}: {e}")))?;
    let mut out: Vec<String> = read
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .map(|p| p.to_string_lossy().to_string())
        .filter(|p| is_nc1_name(p))
        .take(MAX_FILES + 1)
        .collect();
    out.sort_by_key(|p| p.to_lowercase());
    Ok(out)
}

#[cfg(target_arch = "wasm32")]
fn folder_files(_folder: &str) -> Result<Vec<String>> {
    Err(bad("nc1in", "folders are not available on the web; pass `files`"))
}

#[cfg(not(target_arch = "wasm32"))]
fn read(path: &str) -> std::result::Result<Vec<u8>, String> {
    crate::capped_read::read_capped(std::path::Path::new(path), MAX_BYTES).map_err(|e| e.to_string())
}

#[cfg(target_arch = "wasm32")]
fn read(_path: &str) -> std::result::Result<Vec<u8>, String> {
    Err("paths are not available on the web; pass `files`".to_string())
}

/// One file to read: its name, and its bytes when they were given.
type Source = (String, Option<Vec<u8>>);

fn sources(p: &Value) -> Result<Vec<Source>> {
    let mut out: Vec<Source> = Vec::new();
    match p.get("paths") {
        None | Some(Value::Null) => {}
        Some(Value::String(f)) => out.push((f.clone(), None)),
        Some(Value::Array(a)) => {
            for f in a.iter().take(MAX_FILES + 1) {
                out.push((f.as_str().ok_or_else(|| bad("nc1in", "`paths` must be file names"))?.to_string(), None));
            }
        }
        Some(_) => return Err(bad("nc1in", "`paths` must be file names")),
    }
    if let Some(folder) = str_param(p, "folder") {
        out.extend(folder_files(folder)?.into_iter().map(|f| (f, None)));
    }
    for f in p.get("files").and_then(Value::as_array).into_iter().flatten().take(MAX_FILES + 1) {
        let name = f.get("name").and_then(Value::as_str).unwrap_or("part.nc1").to_string();
        let data = f.get("data").and_then(Value::as_str).and_then(crate::cmd::file::base64_decode);
        out.push((name, Some(data.ok_or_else(|| bad("nc1in", "each of `files` must be {name, data: base64}"))?)));
    }
    if out.is_empty() {
        return Err(bad("nc1in", "there are no NC1 files; give `paths`, or a `folder` that holds some"));
    }
    if out.len() > MAX_FILES {
        return Err(bad("nc1in", format!("more than {MAX_FILES} files; bring them in part by part")));
    }
    Ok(out)
}

pub(super) fn run_nc1in(s: &mut Session, p: &Value) -> Result<Value> {
    let hooks = crate::cmd::file::io().ok_or_else(|| bad("nc1in", "file formats are not available in this build"))?;
    let at = point_param(p, "at").unwrap_or(Vec2::ZERO);
    let columns = p.get("columns").and_then(Value::as_u64).and_then(|c| usize::try_from(c).ok()).filter(|c| *c > 0);
    let to = s.doc()?.mm_per_unit();
    let mut incoming: Vec<Incoming> = Vec::new();
    let (mut failed, mut notes) = (Vec::new(), Vec::new());
    for (path, bytes) in sources(p)? {
        let file = file_of(&path);
        let read = if is_nc1_name(&path) { bytes.map_or_else(|| read(&path), Ok) } else { Err("its name doesn't end in .nc1 or .nc".to_string()) };
        match read.and_then(|b| (hooks.read)(&b, &path).map_err(|e| e.to_string())) {
            Ok(mut src) => {
                let k = src.mm_per_unit() / to;
                resize(&mut src, k);
                // The first says only what the file is.
                notes.extend(src.read_notes.iter().skip(1).map(|n| format!("{file}: {}", n.trim_start_matches("NC1: "))));
                let mut b = draftcraft_geom::Bounds2::EMPTY;
                src.model.iter().for_each(|e| b = b.union(&draftcraft_doc::entity_bounds(&src, e, 0)));
                let (min, size) = if b.is_empty() { (Vec2::ZERO, Vec2::ZERO) } else { (b.min, b.max - b.min) };
                incoming.push(Incoming { file, src, min, size });
            }
            Err(e) => failed.push(json!({ "file": file, "error": e })),
        }
    }
    if incoming.is_empty() {
        let first = failed.first().map(|f| format!("{}: {}", f["file"].as_str().unwrap_or_default(), f["error"].as_str().unwrap_or_default()));
        return Err(bad("nc1in", format!("none of the {} file(s) could be read. {}", failed.len(), first.unwrap_or_default())));
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::cast_precision_loss)]
    let columns = columns.unwrap_or_else(|| (incoming.len() as f64).sqrt().ceil() as usize).clamp(1, MAX_FILES);
    // The space between parts: a twentieth of the largest one, at least 10 mm.
    let gap = incoming.iter().fold(10.0 / to, |g, i| g.max(i.size.x.max(i.size.y) / 20.0));
    let count = incoming.len();
    let (mut handles, mut parts, mut renamed) = (Vec::new(), Vec::new(), Vec::new());
    let mut corner = at;
    for row in incoming.chunks(columns) {
        corner.x = at.x;
        for i in row {
            let r = crate::cmd::exchange::import_drawing(s, &i.src, corner - i.min, 1.0, 1.0, &i.file)?;
            renamed.extend(r.get("renamed").and_then(Value::as_str).map(str::to_string));
            for h in r["handles"].as_array().into_iter().flatten().filter_map(Value::as_str) {
                let d = s.doc()?;
                let e = draftcraft_doc::Handle::parse_hex(h).and_then(|h| d.entity(h));
                let block = e.and_then(|e| super::parts::part_block(d, e)).map(|b| b.name.clone());
                let mark = e.and_then(|e| super::parts::mark_of(e));
                parts.push(json!({ "file": i.file, "mark": mark, "block": block, "insert": h }));
                handles.push(json!(h));
            }
            corner.x += i.size.x + gap;
        }
        corner.y += row.iter().fold(0.0, |h: f64, i| h.max(i.size.y)) + gap;
    }
    let hs: Vec<draftcraft_doc::Handle> = handles.iter().filter_map(|h| h.as_str()).filter_map(draftcraft_doc::Handle::parse_hex).collect();
    s.set_selection(hs);
    let mut message = format!("{count} part(s) imported.");
    if !failed.is_empty() {
        message.push_str(&format!(" {} file(s) could not be read.", failed.len()));
    }
    for n in renamed {
        s.echo(n.clone());
        notes.push(n);
    }
    for f in failed.iter().take(20) {
        s.echo(format!("{}: {}", f["file"].as_str().unwrap_or_default(), f["error"].as_str().unwrap_or_default()));
    }
    Ok(json!({ "imported": count, "handles": handles, "parts": parts, "failed": failed, "notes": notes, "message": message }))
}

/// NC1IN at the command line: the file or folder, then where the grid starts.
#[derive(Default)]
struct Nc1InM {
    path: Option<String>,
}

impl Interactive for Nc1InM {
    fn name(&self) -> &'static str {
        "NC1IN"
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        match self.path {
            None => Prompt::new("Enter the name of an NC1 file, or of a folder of them", Accept::TEXT),
            Some(_) => Prompt::new("Specify the lower left corner", Accept::POINT).default("0,0"),
        }
    }
    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        if i == Input::Cancel {
            return Ok(Step::Cancel);
        }
        let Some(path) = &self.path else {
            if let Input::Text(t) = i {
                let t = t.trim().trim_matches('"').to_string();
                self.path = (!t.is_empty()).then_some(t);
            }
            return Ok(Step::Continue);
        };
        let at = match i {
            Input::Point(p) => p,
            Input::Enter => Vec2::ZERO,
            _ => return Ok(Step::Continue),
        };
        let mut p = json!({ "at": [at.x, at.y] });
        p[if is_nc1_name(path) { "paths" } else { "folder" }] = json!(path);
        let r = run_nc1in(s, &p)?;
        s.echo(r["message"].as_str().unwrap_or_default().to_string());
        Ok(Step::Done)
    }
}
