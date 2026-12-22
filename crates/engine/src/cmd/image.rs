//! Raster images (IMAGEATTACH, IMAGE). An IMAGE entity names its file; the pixels are decoded
//! when the drawing opens or the image is attached and kept with the open drawing
//! ([`Drawing::rasters`]), never in the file. An image whose file can't be found or read stays in
//! the drawing as a crossed-out frame.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

use draftcraft_doc::{Drawing, EntityKind, Image, Raster};
use draftcraft_geom::Vec2;
use serde_json::{Value, json};

use super::file::base64_decode;
use super::{CommandSpec, bad, f64_or, point_param, str_param};
use crate::{Accept, EngineError, Input, Interactive, Prompt, Result, Session, Step};

/// Most image files loaded per drawing.
const MAX_IMAGE_FILES: usize = 1000;
/// Largest image file read (bytes).
#[cfg(not(target_arch = "wasm32"))]
const MAX_IMAGE_BYTES: u64 = 256 << 20;
/// Most decoded pixel bytes kept per drawing; images past it stay unloaded.
const MAX_LOADED_BYTES: u64 = 2 << 30;
/// Most image files decoded at the same time when a drawing opens.
const MAX_LOADERS: usize = 4;
/// Longest image path taken from a caller.
const MAX_PATH: usize = 4096;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("imageattach", "Raster Image Reference...", run_imageattach)
            .alias(&["iat"])
            .menu(&["Insert", "Raster Image Reference..."])
            .params(
                "{path: PNG/JPEG/BMP/TIFF file (a relative path is relative to this drawing's folder), pathType?: \"full\" | \"relative\" | \
             \"none\" (the path saved: the whole path, the way from this drawing's folder, or the file name; default: as given), data?: \
             base64 file contents (instead of reading `path`), at?: [x,y] lower-left corner, scale?: number (1: the image is one \
             drawing unit wide), width?: width in drawing units (instead of `scale`), fit?: true (the default when neither `scale` nor `width` is given: the image \
             fills most of the current view, centred in it unless `at` is given), rotation? (degrees), name? (default: the file name)} \
             → {name, handle, path, pixels: [w, h], size: [w, h]}",
            )
            .interactive(|_| Ok(Box::<ImageAttachM>::default())),
        CommandSpec::new("image", "Raster Images", run_image)
            .alias(&["im"])
            .params("{} → {images: [{name, path, foundAt, status: Loaded|Not Found|Not loaded, references, pixels?: [w, h]}]}")
            .noundo(),
    ]
}

/// Whether `ext` (lower case, no dot) is an image file type IMAGEATTACH reads.
pub(crate) fn is_image_ext(ext: &str) -> bool {
    matches!(ext, "png" | "jpg" | "jpeg" | "bmp" | "tif" | "tiff")
}

/// Every IMAGE entity of `d`: in model space, on the layouts and in the blocks.
fn images(d: &Drawing) -> impl Iterator<Item = &Image> {
    let model = std::iter::once(&d.model);
    let layouts = d.layouts.iter().map(|l| &l.entities);
    let blocks = d.blocks.values().map(|b| &b.entities);
    model.chain(layouts).chain(blocks).flat_map(|store| store.iter()).filter_map(|e| match &e.kind {
        // Underlays are PDF pages (`super::underlay`).
        EntityKind::Image(i) if i.underlay.is_none() => Some(i),
        _ => None,
    })
}

/// The image files `d` names, each once, in the order they are first used.
fn paths(d: &Drawing) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut paths = Vec::new();
    for i in images(d) {
        if !i.path.trim().is_empty() && seen.insert(i.path.as_str()) {
            paths.push(i.path.clone());
        }
    }
    paths
}

/// The files an open drawing's images and PDF underlays were attached from this session, by the
/// path saved with them, and the PDF files' contents (a page is rendered again from them for a
/// closer view, also when the file was handed over as data). Each drawing keeps its own: two
/// drawings that name `plan.pdf` each show the one beside them.
#[derive(Clone, Default)]
pub(crate) struct AttachedFiles {
    /// The whole path of the file each saved path was read from.
    from: HashMap<String, PathBuf>,
    pdf: HashMap<String, Arc<Vec<u8>>>,
}

impl AttachedFiles {
    /// The PDF file kept under the saved path `path`.
    pub(crate) fn pdf(&self, path: &str) -> Option<Arc<Vec<u8>>> {
        self.pdf.get(path).cloned()
    }

    /// Keep a PDF file under the saved path `path`.
    pub(crate) fn keep_pdf(&mut self, path: &str, bytes: Arc<Vec<u8>>) {
        self.pdf.insert(path.to_string(), bytes);
    }

    /// Note that the saved path `path` names the file at `source` (a whole path).
    pub(crate) fn note_source(&mut self, path: &str, source: PathBuf) {
        self.from.insert(path.to_string(), source);
    }
}

impl std::fmt::Debug for AttachedFiles {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "AttachedFiles({} files, {} PDF)", self.from.len(), self.pdf.len())
    }
}

/// The whole path of the file `raw` (a path as picked or typed, or one an image saves) is read
/// from in the drawing `st`: the one it was attached from this session, else the one found for it.
pub(crate) fn source_of(st: &crate::DocState, raw: &str) -> Option<PathBuf> {
    if let Some(f) = st.attached.from.get(raw) {
        return Some(f.clone());
    }
    let found = super::blocks::xref::find_file(raw, st.path.as_deref())?;
    std::path::absolute(found).ok().map(|f| lexical(&f))
}

/// Whether two whole paths name the same file (Windows names files without regard to case).
fn same_file(a: &Path, b: &Path) -> bool {
    let (a, b) = (lexical(a), lexical(b));
    if cfg!(windows) { a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase() } else { a == b }
}

/// Whether an image or underlay of `d` saves the path `path`.
fn names(d: &Drawing, path: &str) -> bool {
    let stores = std::iter::once(&d.model).chain(d.layouts.iter().map(|l| &l.entities)).chain(d.blocks.values().map(|b| &b.entities));
    stores.flat_map(|s| s.iter()).any(|e| matches!(&e.kind, EntityKind::Image(i) if i.path == path))
}

/// The path to save for a file read from `source` (`None`: handed over as data) that is to be
/// saved as `saved`: `saved`, unless an image or underlay of the drawing saves it already for
/// another file (two files of one name, attached with no path from two folders). That one can't
/// tell them apart: the new file keeps its whole path, so that each shows its own file, in this
/// session and when the drawing is opened again.
pub(crate) fn distinct_path(s: &mut Session, saved: String, source: Option<&Path>) -> Result<String> {
    let Some(source) = source else { return Ok(saved) };
    let st = s.state()?;
    if !names(&st.doc, &saved) {
        return Ok(saved);
    }
    match source_of(st, &saved) {
        Some(other) if !same_file(&other, source) => {
            let whole = source.to_string_lossy().into_owned();
            s.echo(format!("{saved}: another file of that name is attached already; this one is saved with its whole path, {whole}"));
            Ok(whole)
        }
        _ => Ok(saved),
    }
}

/// The contents of the image file `path` names (as picked or typed: a relative path is from the
/// current drawing's folder), read as IMAGEATTACH reads it. The Attach Image dialog's preview.
pub fn image_file_bytes(s: &Session, path: &str) -> std::result::Result<Vec<u8>, String> {
    let host = s.state().ok().and_then(|st| st.path.clone());
    read_file(path, host.as_deref())
}

/// Why IMAGEATTACH would refuse the image file `path` (not there, or not a picture it reads), as
/// its refusal says it; `Ok` when it attaches. The Attach Image dialog asks before "Specify on
/// screen" starts the command's prompts, so that it can stay open and say why.
pub fn image_attach_check(s: &Session, path: &str) -> std::result::Result<(), String> {
    if path.trim().is_empty() || path.len() > MAX_PATH {
        return Err(bad(ID, "`path` is required").to_string());
    }
    pixels(s, &Value::Null, path).map(|_| ()).map_err(|e| e.to_string())
}

/// The contents of the image file saved as `path` in a drawing at `host`.
pub(crate) fn read_file(path: &str, host: Option<&str>) -> std::result::Result<Vec<u8>, String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let file = super::blocks::xref::find_file(path, host).ok_or("file not found")?;
        let len = std::fs::metadata(&file).map_err(|e| e.to_string())?.len();
        if len > MAX_IMAGE_BYTES {
            return Err(format!("the file is larger than {} MB", MAX_IMAGE_BYTES >> 20));
        }
        // Read no more than the limit: the file can grow or change after the check above.
        let limit = usize::try_from(MAX_IMAGE_BYTES).unwrap_or(usize::MAX);
        crate::capped_read::read_capped(&file, limit).map_err(|e| {
            if e.kind() == std::io::ErrorKind::InvalidData { format!("the file is larger than {} MB", MAX_IMAGE_BYTES >> 20) } else { e.to_string() }
        })
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (path, host);
        Err("files are not available on the web".into())
    }
}

/// Decode an image file. A decoder that panics on a damaged file fails this image only: the
/// drawing it belongs to must still open.
fn decode(bytes: &[u8]) -> std::result::Result<Raster, String> {
    let hook = super::file::image_decoder().ok_or("image files can't be read in this build")?;
    match std::panic::catch_unwind(|| hook(bytes)) {
        Ok(r) => r,
        Err(_) => Err("the file is damaged and can't be read".into()),
    }
}

fn bytes_of(r: &Raster) -> u64 {
    u64::try_from(r.rgba().len()).unwrap_or(u64::MAX)
}

/// Load the images of drawing `i`, just opened. Those that can't be loaded are reported and
/// stay crossed-out frames; opening never fails over an image.
pub(crate) fn after_open(s: &mut Session, i: usize) {
    let Some(st) = s.docs.get_mut(i) else { return };
    let paths = paths(&st.doc);
    if paths.is_empty() {
        return;
    }
    let mut rasters = st.doc.rasters.clone();
    let notes = load_missing(&paths, st.path.as_deref(), &mut rasters);
    if !rasters.is_empty() {
        // Loading pixels is not a change to the drawing. A drawing counts as unchanged while
        // it is the very one that was saved, so the saved one follows.
        let unchanged = Arc::ptr_eq(&st.doc, &st.saved);
        Arc::make_mut(&mut st.doc).rasters = rasters;
        if unchanged {
            st.saved = st.doc.clone();
        }
    }
    for n in notes {
        s.echo(n);
    }
}

/// Read and decode into `rasters` the files of `paths` that are not in it yet, for a drawing at
/// `host`. Returns one message per file that could not be loaded.
fn load_missing(paths: &[String], host: Option<&str>, rasters: &mut draftcraft_doc::Rasters) -> Vec<String> {
    let mut notes = Vec::new();
    let mut missing: Vec<&str> = paths.iter().map(String::as_str).filter(|p| rasters.get(p).is_none()).collect();
    if missing.len() > MAX_IMAGE_FILES {
        missing.truncate(MAX_IMAGE_FILES);
        notes.push(format!("Images: only the first {MAX_IMAGE_FILES} image files are loaded"));
    }
    let decoded = decode_files(&missing, host);
    // Kept in the order the drawing uses them, up to the memory limit.
    let mut kept_bytes = 0u64;
    for (path, result) in missing.iter().zip(decoded) {
        match result {
            Ok(r) => {
                kept_bytes = kept_bytes.saturating_add(bytes_of(&r));
                if kept_bytes > MAX_LOADED_BYTES {
                    notes.push(over_limit(path));
                    break;
                }
                rasters.insert(path, Arc::new(r));
            }
            Err(e) => notes.push(format!("Image {path}: {e}")),
        }
    }
    notes
}

fn over_limit(path: &str) -> String {
    format!("Image {path}: not loaded (more than {} MB of images)", MAX_LOADED_BYTES >> 20)
}

/// Read and decode the image files `paths` of a drawing at `host`, a few at a time (decoding is
/// what opening a drawing with large images waits for). The results are in the order of `paths`.
fn decode_files(paths: &[&str], host: Option<&str>) -> Vec<std::result::Result<Raster, String>> {
    // Decoded bytes so far, shared by the loaders: past the limit no further file is started.
    let decoded_bytes = AtomicU64::new(0);
    let load = |path: &str| -> std::result::Result<Raster, String> {
        if decoded_bytes.load(Ordering::Relaxed) > MAX_LOADED_BYTES {
            return Err(format!("not loaded (more than {} MB of images)", MAX_LOADED_BYTES >> 20));
        }
        let r = read_file(path, host).and_then(|bytes| decode(&bytes))?;
        decoded_bytes.fetch_add(bytes_of(&r), Ordering::Relaxed);
        Ok(r)
    };
    let mut results: Vec<Option<std::result::Result<Raster, String>>> = paths.iter().map(|_| None).collect();
    let loaders = loader_count(paths.len());
    if loaders > 1 {
        // Each loader takes the next file nobody has started.
        let next = AtomicUsize::new(0);
        let work = || {
            let mut done = Vec::new();
            loop {
                let index = next.fetch_add(1, Ordering::Relaxed);
                let Some(path) = paths.get(index) else { break };
                done.push((index, load(path)));
            }
            done
        };
        let finished: Vec<_> = std::thread::scope(|scope| {
            let started: Vec<_> = (0..loaders).filter_map(|_| std::thread::Builder::new().spawn_scoped(scope, work).ok()).collect();
            started.into_iter().filter_map(|loader| loader.join().ok()).flatten().collect()
        });
        for (index, result) in finished {
            if let Some(slot) = results.get_mut(index) {
                *slot = Some(result);
            }
        }
    }
    // One loader, or files a loader that could not start or finish left behind.
    results.into_iter().zip(paths).map(|(result, path)| result.unwrap_or_else(|| load(path))).collect()
}

/// How many files are decoded at once: one per processor, at most [`MAX_LOADERS`] (each large
/// image needs several hundred megabytes while it is decoded) and no more than there are files.
fn loader_count(files: usize) -> usize {
    #[cfg(not(target_arch = "wasm32"))]
    let processors = std::thread::available_parallelism().map(std::num::NonZero::get).unwrap_or(1);
    #[cfg(target_arch = "wasm32")]
    let processors = 1;
    processors.min(MAX_LOADERS).min(files)
}

/// The file name without folders and extension (either separator).
fn stem(path: &str) -> String {
    let file = path.rsplit(['/', '\\']).next().unwrap_or(path);
    match file.rsplit_once('.') {
        Some((stem, _)) if !stem.is_empty() => stem.to_string(),
        _ => file.to_string(),
    }
}

/// The definition name for a new image of `path`: the name that file already has in `d`, else
/// `wanted`, numbered (`wanted_2`, `wanted_3`, …) when another file has taken it.
fn def_name(d: &Drawing, path: &str, wanted: &str) -> String {
    if let Some(i) = images(d).find(|i| i.path == path && !i.name.is_empty()) {
        return i.name.clone();
    }
    // The names other files have, compared without regard to case.
    let taken: BTreeSet<String> = images(d).filter(|i| i.path != path).map(|i| i.name.to_ascii_lowercase()).collect();
    let free = |name: &str| !taken.contains(&name.to_ascii_lowercase());
    if free(wanted) {
        return wanted.to_string();
    }
    // One of these is free: there are more candidates than names taken.
    let candidates = 2..taken.len().saturating_add(3);
    candidates.map(|n| format!("{wanted}_{n}")).find(|name| free(name)).unwrap_or_else(|| wanted.to_string())
}

const ID: &str = "imageattach";

/// The path saved with a file attached from `raw` (the path as picked or typed), by the `pathType`
/// of `p`: `"full"` the whole path, `"relative"` the way to the file from the drawing's folder,
/// `"none"` the file name alone (found next to the drawing). A relative `raw` is taken from the
/// drawing's folder, where the file is read from. Without `pathType`, or when there is no way to
/// tell (a relative path in a drawing not saved yet, a file on another drive than the drawing),
/// the path is saved as given or whole. `cmd` names the command in an error.
pub(crate) fn saved_path(s: &Session, cmd: &str, raw: &str, p: &Value) -> Result<String> {
    let kind = match p.get("pathType") {
        None | Some(Value::Null) => return Ok(raw.to_string()),
        Some(v) => v.as_str().map(|k| k.trim().to_ascii_lowercase()),
    };
    let host = s.state()?.path.clone();
    let whole = || whole_path(raw, host.as_deref());
    match kind.as_deref() {
        Some("none") => Ok(raw.rsplit(['/', '\\']).next().filter(|n| !n.is_empty()).unwrap_or(raw).to_string()),
        Some("full") => Ok(whole().map_or_else(|| raw.to_string(), |f| f.to_string_lossy().into_owned())),
        Some("relative") => {
            let folder = host.as_deref().and_then(|h| std::path::absolute(h).ok()).and_then(|h| h.parent().map(lexical));
            Ok(match (whole(), folder) {
                (Some(file), Some(folder)) => relative_path(&file, &folder).unwrap_or_else(|| file.to_string_lossy().into_owned()),
                (Some(file), None) => file.to_string_lossy().into_owned(),
                (None, _) => raw.to_string(),
            })
        }
        _ => Err(bad(cmd, "`pathType` must be \"full\", \"relative\" or \"none\"")),
    }
}

/// The whole path of the file `raw` names in the drawing saved at `host`: `raw` itself when it is
/// whole, else the file it is read from (beside the drawing), else where it would be. `None` when
/// a relative path has no drawing folder to start from.
fn whole_path(raw: &str, host: Option<&str>) -> Option<std::path::PathBuf> {
    let given = std::path::Path::new(raw);
    if given.is_absolute() {
        return Some(given.to_path_buf());
    }
    let found = super::blocks::xref::find_file(raw, host).and_then(|f| std::path::absolute(f).ok());
    found.or_else(|| crate::doc_path::resolve(raw, host.map(std::path::Path::new)).ok()).map(|f| lexical(&f))
}

/// `p` with each `.` left out and each `..` taking away the folder before it, as written (links
/// are not followed).
fn lexical(p: &std::path::Path) -> std::path::PathBuf {
    use std::path::Component;
    let mut out = std::path::PathBuf::new();
    for c in p.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir if matches!(out.components().next_back(), Some(Component::Normal(_))) => {
                out.pop();
            }
            // Above the root is the root.
            Component::ParentDir if out.has_root() => {}
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// The way from `folder` to `file`, both whole paths, as AutoCAD writes a relative path: `.\` for
/// the folder itself, `..\` for the one above it. `None` when they are on different drives or
/// shares.
fn relative_path(file: &std::path::Path, folder: &std::path::Path) -> Option<String> {
    use std::path::Component;
    let (file, folder) = (lexical(file), lexical(folder));
    let f: Vec<Component> = file.components().collect();
    let d: Vec<Component> = folder.components().collect();
    // Windows names files without regard to case.
    let same = |a: &Component, b: &Component| {
        if cfg!(windows) { a.as_os_str().to_string_lossy().to_lowercase() == b.as_os_str().to_string_lossy().to_lowercase() } else { a == b }
    };
    let root = |c: &[Component]| c.iter().take_while(|c| matches!(c, Component::Prefix(_) | Component::RootDir)).count();
    let roots = root(&f);
    if roots == 0 || roots != root(&d) || !f.iter().zip(&d).take(roots).all(|(a, b)| same(a, b)) {
        return None;
    }
    let common = f.iter().zip(&d).take_while(|(a, b)| same(a, b)).count();
    let mut out = std::path::PathBuf::from(if common == d.len() { "." } else { "" });
    for _ in common..d.len() {
        out.push("..");
    }
    for c in f.get(common..)? {
        out.push(c.as_os_str());
    }
    Some(out.to_string_lossy().into_owned())
}

pub(crate) fn run_imageattach(s: &mut Session, p: &Value) -> Result<Value> {
    let raw_path = str_param(p, "path").map(str::trim).filter(|x| !x.is_empty()).ok_or_else(|| bad(ID, "`path` is required"))?;
    if raw_path.len() > MAX_PATH {
        return Err(bad(ID, "`path` is too long"));
    }
    let path = saved_path(s, ID, raw_path, p)?;
    if path.len() > MAX_PATH {
        return Err(bad(ID, "`path` is too long"));
    }
    // Read the file where it was picked; the path saved with it follows `pathType`.
    let raster = pixels(s, p, raw_path)?;
    let (w, h) = (f64::from(raster.width()), f64::from(raster.height()));
    let place = placement(s, p, w, h)?;
    // One pixel in drawing units, along the image's bottom edge (`u`) and its left edge (`v`).
    let pixel = place.width / w;
    let u = Vec2::from_angle(place.rotation) * pixel;
    let v = u.perp();
    if !(pixel.is_normal() && (pixel * h).is_normal() && u.x.is_finite() && u.y.is_finite()) {
        return Err(bad(ID, "the image would be too small or too large to draw"));
    }
    // The pixels are keyed by the saved path: another file saved under it can't share it.
    let source = if p.get("data").is_some() { None } else { source_of(s.state()?, raw_path) };
    let path = distinct_path(s, path, source.as_deref())?;
    let wanted = str_param(p, "name").map(str::trim).filter(|n| !n.is_empty()).map(str::to_string).unwrap_or_else(|| stem(&path));
    let name = def_name(s.doc()?, &path, &wanted);
    let image = Image {
        insert: place.at.to3(0.0),
        u: u.to3(0.0),
        v: v.to3(0.0),
        size: Vec2::new(w, h),
        path: path.clone(),
        name: name.clone(),
        ..Image::default()
    };
    s.doc_mut()?.rasters.insert(&path, raster);
    if let Some(source) = source {
        s.state_mut()?.attached.note_source(&path, source);
    }
    let handle = s.add_entity(EntityKind::Image(image))?;
    Ok(json!({ "name": name, "handle": handle.hex(), "path": path, "pixels": [w, h], "size": [place.width, pixel * h] }))
}

/// Where and how large IMAGEATTACH puts the image.
struct Placement {
    /// The lower-left corner.
    at: Vec2,
    /// Radians, counter-clockwise.
    rotation: f64,
    /// The image's width in drawing units.
    width: f64,
}

/// `at`, `rotation` and the width of a `w` × `h` image: `width`, else `scale` (an image is one unit
/// wide at scale 1), else fitted to the current view ([`fit_in_view`]).
fn placement(s: &Session, p: &Value, w: f64, h: f64) -> Result<Placement> {
    let rotation = f64_or(p, "rotation", 0.0).to_radians();
    if !rotation.is_finite() {
        return Err(bad(ID, "`rotation` must be a number"));
    }
    let at = match p.get("at") {
        Some(_) => {
            let at = point_param(p, "at").ok_or_else(|| bad(ID, "`at` must be a point"))?;
            if !(at.x.is_finite() && at.y.is_finite()) {
                return Err(bad(ID, "`at` must be a point"));
            }
            Some(at)
        }
        None => None,
    };
    let given = match (p.get("width"), p.get("scale")) {
        (Some(v), _) => Some(v.as_f64().filter(|w| w.is_finite()).ok_or_else(|| bad(ID, "`width` must be a number"))?),
        (None, Some(v)) => Some(v.as_f64().filter(|w| w.is_finite()).ok_or_else(|| bad(ID, "`scale` must be a number"))?),
        (None, None) => None,
    };
    let fit = p.get("fit").and_then(Value::as_bool).unwrap_or(given.is_none());
    if fit {
        let (centred, width) = fit_in_view(s, w, h, rotation).ok_or_else(|| bad(ID, "the image would be too small or too large to draw"))?;
        return Ok(Placement { at: at.unwrap_or(centred), rotation, width });
    }
    let width = given.unwrap_or(1.0);
    if !(width.is_finite() && width > 0.0) {
        return Err(bad(ID, "`scale` and `width` must be greater than zero"));
    }
    Ok(Placement { at: at.unwrap_or(Vec2::ZERO), rotation, width })
}

/// Share of the current view's height a fitted image or PDF page may fill: at most this high and
/// [`FIT_WIDTH`] wide. The engine doesn't know the window's shape; any window wider than 4:3 shows
/// that box whole.
const FIT_HEIGHT: f64 = 0.6;
/// See [`FIT_HEIGHT`].
const FIT_WIDTH: f64 = 0.8;

/// A `w` × `h` picture (any units) turned by `rotation` (radians) sized to fill most of the current
/// view and centred in it: its lower-left corner and its width in drawing units. `None` when the
/// size isn't a usable number.
pub(crate) fn fit_in_view(s: &Session, w: f64, h: f64, rotation: f64) -> Option<(Vec2, f64)> {
    if !(w.is_finite() && h.is_finite() && w > 0.0 && h > 0.0 && rotation.is_finite()) {
        return None;
    }
    let view = s.state().ok()?.view();
    // The picture's box on screen once turned (the view's own twist turns everything alike).
    let (c, sn) = (rotation.cos().abs(), rotation.sin().abs());
    let (bw, bh) = (w * c + h * sn, w * sn + h * c);
    let k = (view.height * FIT_WIDTH / bw).min(view.height * FIT_HEIGHT / bh);
    let width = w * k;
    if !(k.is_normal() && width.is_normal() && (h * k).is_normal()) {
        return None;
    }
    // The picture's centre, from its lower-left corner, in the drawing.
    let half = Vec2::new(w * k / 2.0, h * k / 2.0).rotate(rotation);
    let at = view.center - half;
    (at.x.is_finite() && at.y.is_finite()).then_some((at, width))
}

/// The pixels of the image at `path`: decoded from `data` when the caller hands the file over,
/// else the ones already loaded for that path, else read from the file.
fn pixels(s: &Session, p: &Value, path: &str) -> Result<Arc<Raster>> {
    let bytes = match p.get("data") {
        Some(data) => {
            let text = data.as_str().ok_or_else(|| bad(ID, "`data` must be base64 text"))?;
            base64_decode(text).ok_or_else(|| bad(ID, "`data` is not valid base64"))?
        }
        None => {
            if let Some(loaded) = s.doc()?.rasters.get(path) {
                return Ok(loaded.clone());
            }
            let host = s.state()?.path.clone();
            read_file(path, host.as_deref()).map_err(|e| bad(ID, format!("{path}: {e}")))?
        }
    };
    Ok(Arc::new(decode(&bytes).map_err(|e| bad(ID, format!("{path}: {e}")))?))
}

fn run_image(s: &mut Session, _p: &Value) -> Result<Value> {
    let host = s.state()?.path.clone();
    let d = s.doc()?;
    // Per file: its definition name and how many images show it.
    let mut uses: BTreeMap<&str, (&str, usize)> = BTreeMap::new();
    for i in images(d) {
        uses.entry(i.path.as_str()).or_insert((i.name.as_str(), 0)).1 += 1;
    }
    let rows: Vec<Value> = paths(d)
        .iter()
        .map(|path| {
            let (name, references) = uses.get(path.as_str()).copied().unwrap_or_default();
            let mut row = describe(d, path, host.as_deref());
            row["name"] = json!(name);
            row["references"] = json!(references);
            row
        })
        .collect();
    Ok(json!({ "images": rows }))
}

/// The state of image file `path` of drawing `d` (saved at `host`): where it is and whether its
/// pixels are loaded.
fn describe(d: &Drawing, path: &str, host: Option<&str>) -> Value {
    let loaded = d.rasters.get(path);
    let found_at = super::blocks::xref::find_file(path, host).map(|f| f.to_string_lossy().into_owned());
    let status = match (loaded, &found_at) {
        (Some(_), _) => "Loaded",
        (None, None) => "Not Found",
        // The file is there but could not be read as an image.
        (None, Some(_)) => "Not loaded",
    };
    json!({ "path": path, "foundAt": found_at, "status": status, "pixels": loaded.map(|r| json!([r.width(), r.height()])) })
}

// ---------------- interactive IMAGEATTACH ----------------

/// The answers to the attach commands' path type prompt, and the `pathType` each stands for.
const PATH_TYPES: [(&str, &str); 3] = [("Full", "full"), ("Relative", "relative"), ("None", "none")];

/// An input that is not a valid answer: the command line says why and asks again.
pub(crate) fn refused(why: impl Into<String>) -> EngineError {
    EngineError::Other(why.into())
}

/// The file path typed at an attach command's first prompt, without the quotes a path copied from
/// a file manager has. `None` for anything else.
pub(crate) fn typed_path(i: &Input) -> Option<String> {
    match i {
        Input::Text(t) | Input::Keyword(t) => Some(t.trim().trim_matches('"').trim().to_string()).filter(|t| !t.is_empty()),
        _ => None,
    }
}

/// The attach commands' "Path type" prompt: how the file's path is saved (Enter: the whole path).
pub(crate) fn path_type_prompt() -> Prompt {
    Prompt::new("Path type", Accept::TEXT).kw(&PATH_TYPES.map(|(k, _)| k)).default("Full")
}

/// The `pathType` an answer to [`path_type_prompt`] chooses (`None`: no answer, such as a point).
pub(crate) fn path_type_input(i: &Input) -> Result<Option<&'static str>> {
    let word = match i {
        Input::Enter => return Ok(Some("full")),
        Input::Keyword(w) | Input::Text(w) => w.trim(),
        _ => return Ok(None),
    };
    match PATH_TYPES.iter().find(|(k, _)| k.eq_ignore_ascii_case(word)) {
        Some((_, t)) => Ok(Some(*t)),
        None => Err(refused("Invalid option keyword.")),
    }
}

/// A size typed, or shown by a point that far from `at`; `default` for Enter. `None`: no answer.
pub(crate) fn size_input(at: Vec2, default: f64, i: &Input) -> Result<Option<f64>> {
    let size = match i {
        Input::Enter => default,
        Input::Point(p) => p.dist(at),
        Input::Text(t) => crate::units::parse_distance(t).unwrap_or(f64::NAN),
        _ => return Ok(None),
    };
    if size.is_finite() && size > 0.0 { Ok(Some(size)) } else { Err(refused("Requires a positive number.")) }
}

/// A rotation in degrees: typed (in the drawing's angle units, as other commands read an angle),
/// or the direction of a point from `at`; 0 for Enter. `None`: no answer.
pub(crate) fn rotation_input(s: &Session, at: Vec2, i: &Input) -> Result<Option<f64>> {
    match i {
        Input::Enter => Ok(Some(0.0)),
        Input::Point(p) => {
            let d = *p - at;
            Ok(Some(d.y.atan2(d.x).to_degrees()))
        }
        Input::Text(t) => {
            s.angle_settings().direction(t).filter(|a| a.is_finite()).map(|a| Some(a.to_degrees())).ok_or_else(|| refused("Requires an angle."))
        }
        _ => Ok(None),
    }
}

/// IMAGEATTACH's prompts (-IMAGEATTACH typed, a script, or the Attach Image dialog's "Specify on
/// screen", which answers the others itself): the file, how its path is saved, the insertion
/// point, the width (a number, or a point that far from the insertion point) and the rotation (an
/// angle, or a point in that direction). The image is attached at the last answer, in one undo
/// step: Esc before it leaves the drawing as it was.
#[derive(Default)]
struct ImageAttachM {
    path: Option<String>,
    /// `pathType`.
    path_type: Option<&'static str>,
    at: Option<Vec2>,
    /// In drawing units.
    width: Option<f64>,
}

impl ImageAttachM {
    /// Attach the image turned `rotation` degrees: the command's body, not `execute`, so that the
    /// command's end records the one undo step. A refusal (a file that is not an image) is said
    /// and ends the command with nothing attached.
    fn attach(&self, s: &mut Session, rotation: f64) -> Result<Step> {
        let (Some(path), Some(at), Some(width)) = (&self.path, self.at, self.width) else { return Ok(Step::Continue) };
        let p = json!({ "path": path, "pathType": self.path_type.unwrap_or("full"), "at": [at.x, at.y], "width": width, "rotation": rotation });
        if let Err(e) = run_imageattach(s, &p) {
            s.echo(e.to_string());
        }
        Ok(Step::Done)
    }
}

/// Whether IMAGEATTACH can read `path`: its pixels are loaded already, or the file is there.
fn image_found(s: &Session, path: &str) -> bool {
    path.len() <= MAX_PATH
        && (s.doc().is_ok_and(|d| d.rasters.get(path).is_some())
            || s.state().is_ok_and(|st| super::blocks::xref::find_file(path, st.path.as_deref()).is_some()))
}

impl Interactive for ImageAttachM {
    fn name(&self) -> &'static str {
        "IMAGEATTACH"
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        match (&self.path, self.path_type, self.at, self.width) {
            (None, ..) => Prompt::new("Enter image file path", Accept::TEXT),
            (Some(_), None, ..) => path_type_prompt(),
            (Some(_), Some(_), None, _) => Prompt::new("Specify insertion point", Accept::POINT),
            (Some(_), Some(_), Some(at), None) => Prompt::new("Specify width", Accept::POINT_OR_NUMBER).default("1").base(at).distance(),
            (Some(_), Some(_), Some(at), Some(_)) => Prompt::new("Specify rotation angle", Accept::POINT_OR_NUMBER).default("0").base(at),
        }
    }
    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        if self.path.is_none() {
            // Enter at the file prompt ends the command.
            if i == Input::Enter {
                return Ok(Step::Done);
            }
            if let Some(path) = typed_path(&i) {
                if !image_found(s, &path) {
                    return Err(refused(format!("{path}: file not found")));
                }
                self.path = Some(path);
            }
        } else if self.path_type.is_none() {
            self.path_type = path_type_input(&i)?;
        } else if let Some(at) = self.at {
            if self.width.is_none() {
                self.width = size_input(at, 1.0, &i)?;
            } else if let Some(rotation) = rotation_input(s, at, &i)? {
                return self.attach(s, rotation);
            }
        } else {
            match i {
                Input::Point(p) => self.at = Some(p),
                // No point: the command ends with nothing attached.
                Input::Enter => return Ok(Step::Done),
                _ => return Err(refused("Requires a point.")),
            }
        }
        Ok(Step::Continue)
    }
}
