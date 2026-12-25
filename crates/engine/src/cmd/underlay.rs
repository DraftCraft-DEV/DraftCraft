//! PDF underlays (PDFATTACH, ATTACH of a PDF) and PDFIMPORT.
//!
//! An underlay is an [`Image`] whose [`Image::underlay`] names the PDF page it shows: the page is
//! measured in points (1/72 inch) and placed at a scale in drawing units per inch, so at scale 1
//! an inch drawing shows the page at its true size (a millimetre drawing starts at 25.4). Its
//! pixels are the page rendered when the drawing opens or the PDF is attached, kept with the open
//! drawing ([`Drawing::rasters`]) and never in the file. A page that can't be read stays a frame.
//!
//! PDFIMPORT turns a PDF page (a file, or the page an underlay shows, in the underlay's place)
//! into DraftCraft objects: stroked paths become polylines and splines, filled areas solid
//! hatches and text single-line text, on the layers `PDF_Geometry`, `PDF_Solid Fills` and
//! `PDF_Text`, with the PDF's colours and line widths.
//!
//! The PDF reader is a lower layer (`draftcraft_io::pdf_read`); the app installs it with
//! [`super::file::set_pdf_hooks`].

use std::sync::Arc;

use draftcraft_color::{Color, Rgb};
use draftcraft_doc::{Common, Drawing, EntityKind, Handle, Image, ImportedShape, Lineweight, POINTS_PER_INCH, ShapeClass, Space, Underlay};
use draftcraft_geom::{Mat3, Vec2};
use serde_json::{Value, json};

use super::file::{base64_decode, base64_encode, pdf_hooks};
use super::{CommandSpec, bad, bool_or, f64_or, point_param, str_param};
use crate::{Accept, Input, Interactive, Prompt, Result, Session, Step};

/// Longest PDF path taken from a caller.
const MAX_PATH: usize = 4096;
/// The resolution underlays are rendered at (dots per inch of the page), at most.
pub const UNDERLAY_DPI: f64 = 150.0;
/// Upper cap for dynamic underlay re-rendering (PDF reader clamps pixels-per-point to 8).
pub const UNDERLAY_MAX_DPI: f64 = 576.0;
/// Most underlay pages rendered per drawing.
const MAX_PAGES_LOADED: usize = 200;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("pdfattach", "PDF Underlay...", run_pdfattach).alias(&["pdfat"]).menu(&["Insert", "PDF Underlay..."]).params(
            "{path: PDF file (a relative path is relative to this drawing's folder), pathType?: \"full\" | \"relative\" | \"none\" (the \
             path saved: the whole path, the way from this drawing's folder, or the file name; default: as given), data?: base64 file \
             contents (instead of reading `path`), page?: number from 1 (default 1), at?: [x,y] lower-left corner (default 0,0), scale?: drawing units per inch \
             (default: the drawing's insertion units, 25.4 for millimetres), fit?: true (instead of `scale`: the page fills most of the \
             current view, centred in it unless `at` is given), rotation? (degrees), name?} → {name, handle, path, page, pages, size: [w, h] \
             in drawing units}",
        )
        .interactive(|_| Ok(Box::<PdfAttachM>::default())),
        CommandSpec::new("pdfimport", "PDF Import", run_pdfimport).menu(&["Insert", "PDF Import"]).params(
            "{handle?: hex of a PDF underlay (imports the page it shows, where it is; `keep?: false` also removes the underlay), \
             path?: PDF file, data?: base64 contents, page?: from 1 (default 1), at?: [x,y] (default 0,0), scale?: drawing units per inch \
             (default as PDFATTACH), rotation?, vectors?: true, fills?: true, text?: true, lineweights?: true (PDF line widths as \
             lineweights)} → {handles: [hex], counts: {vectors, fills, text}, notes: [..]}",
        ),
        CommandSpec::new("ulayers", "Underlay Layers", run_ulayers)
            .params("{} → {underlays: [{handle, name, path, page, status: Loaded|Not Found|Not loaded}]}")
            .noundo(),
        // Internal: refresh underlay rasters for a target zoom. Not shown in menus.
        CommandSpec::new("pdfunderlay.refresh", "Refresh PDF underlay rasters", run_refresh)
            .params("{pxPerUnit: device pixels per drawing unit (>= 0), space?: \"Model\" | layout name, view?: [xmin, ymin, xmax, ymax] in drawing units} → {refreshed: number, dpi: number}")
            .noundo(),
        CommandSpec::new("pdfunderlay.thumb", "PDF Underlay Thumbnail", run_thumb)
            .params("{path: PDF file, data?: base64 file bytes, page?: number from 1 (default 1), maxSize?: pixels (longer side, default 256)} → {rgba: base64, width, height}")
            .noundo(),
        CommandSpec::new("pdfunderlay.pages", "PDF Underlay Pages", run_pages)
            .params("{path: PDF file, data?: base64 file bytes} → {pages: number}")
            .noundo(),
    ]
}

/// Whether `ext` (lower case, no dot) is a PDF.
pub(crate) fn is_pdf_ext(ext: &str) -> bool {
    ext == "pdf"
}

/// Drawing units per inch for the drawing's insertion units (INSUNITS); without units, by
/// MEASUREMENT (25.4 for a metric drawing).
pub fn units_per_inch(d: &Drawing) -> f64 {
    match d.header.i64("INSUNITS", 0) {
        1 => 1.0,
        2 => 1.0 / 12.0,
        3 => 1.0 / 63_360.0,
        4 => 25.4,
        5 => 2.54,
        6 => 0.0254,
        7 => 0.0000254,
        8 => 1_000_000.0,
        9 => 1000.0,
        10 => 1.0 / 36.0,
        14 => 254.0,
        _ if d.header.i64("MEASUREMENT", 0) == 1 => 25.4,
        _ => 1.0,
    }
}

/// Every underlay of `d` (model space, layouts, blocks) with its handle.
fn underlays(d: &Drawing) -> impl Iterator<Item = (Handle, &Image)> {
    let stores = std::iter::once(&d.model).chain(d.layouts.iter().map(|l| &l.entities)).chain(d.blocks.values().map(|b| &b.entities));
    stores.flat_map(|s| s.iter()).filter_map(|e| match &e.kind {
        EntityKind::Image(i) if i.underlay.is_some() => Some((e.handle, i)),
        _ => None,
    })
}

/// The file bytes: `data` when the caller hands them over, else the file at `path`.
fn file_bytes(s: &Session, cmd: &str, p: &Value, path: &str) -> Result<Arc<Vec<u8>>> {
    if let Some(data) = p.get("data") {
        let text = data.as_str().ok_or_else(|| bad(cmd, "`data` must be base64 text"))?;
        return base64_decode(text).map(Arc::new).ok_or_else(|| bad(cmd, "`data` is not valid base64"));
    }
    load_pdf_bytes(s.state()?, path).ok_or_else(|| bad(cmd, format!("{path}: file not found")))
}

/// Keep the PDF file `bytes` with the current drawing under the path its underlays save, `path`:
/// its pages are rendered again from them.
fn remember_pdf_bytes(s: &mut Session, path: &str, bytes: Arc<Vec<u8>>) -> Result<()> {
    s.state_mut()?.attached.keep_pdf(path, bytes);
    Ok(())
}

/// The PDF file `path` names in the drawing `st`: the one kept with it under that path, else the
/// file found for it (a relative path from the drawing's folder).
fn load_pdf_bytes(st: &crate::DocState, path: &str) -> Option<Arc<Vec<u8>>> {
    st.attached.pdf(path).or_else(|| super::image::read_file(path, st.path.as_deref()).ok().map(Arc::new))
}

fn view_raster_key(key: &str) -> String {
    format!("{key}#view")
}

fn path_param(cmd: &str, p: &Value) -> Result<String> {
    let path = str_param(p, "path").map(str::trim).filter(|x| !x.is_empty()).ok_or_else(|| bad(cmd, "`path` is required"))?;
    if path.len() > MAX_PATH {
        return Err(bad(cmd, "`path` is too long"));
    }
    Ok(path.to_string())
}

fn page_param(cmd: &str, p: &Value) -> Result<usize> {
    match p.get("page") {
        None | Some(Value::Null) => Ok(0),
        Some(v) => {
            let n =
                v.as_u64().or_else(|| v.as_str().and_then(|t| t.trim().parse().ok())).ok_or_else(|| bad(cmd, "`page` must be a number from 1"))?;
            usize::try_from(n).ok().and_then(|n| n.checked_sub(1)).ok_or_else(|| bad(cmd, "`page` must be a number from 1"))
        }
    }
}

/// Where and how large a page goes: lower-left corner, rotation (radians), drawing units per inch.
fn placement(s: &Session, cmd: &str, p: &Value) -> Result<(Vec2, f64, f64)> {
    let at = point_param(p, "at").unwrap_or(Vec2::ZERO);
    if !(at.x.is_finite() && at.y.is_finite()) {
        return Err(bad(cmd, "`at` must be a point"));
    }
    let scale = f64_or(p, "scale", units_per_inch(s.doc()?));
    if !(scale.is_finite() && scale > 0.0) {
        return Err(bad(cmd, "`scale` must be greater than zero"));
    }
    Ok((at, f64_or(p, "rotation", 0.0).to_radians(), scale))
}

/// The definition name for a new underlay: the file name without folders and extension.
fn stem(path: &str) -> String {
    let file = path.rsplit(['/', '\\']).next().unwrap_or(path);
    match file.rsplit_once('.') {
        Some((stem, _)) if !stem.is_empty() => stem.to_string(),
        _ => file.to_string(),
    }
}

const ATTACH: &str = "pdfattach";

pub(crate) fn run_pdfattach(s: &mut Session, p: &Value) -> Result<Value> {
    let hooks = pdf_hooks().ok_or_else(|| bad(ATTACH, "PDF files can't be read in this build"))?;
    let raw_path = path_param(ATTACH, p)?;
    let path = super::image::saved_path(s, ATTACH, &raw_path, p)?;
    if path.len() > MAX_PATH {
        return Err(bad(ATTACH, "`path` is too long"));
    }
    let index = page_param(ATTACH, p)?;
    let (at, rotation, scale) = placement(s, ATTACH, p)?;
    // Read the file where it was picked; the path saved with it follows `pathType`.
    let bytes = file_bytes(s, ATTACH, p, &raw_path)?;
    let pages = (hooks.pages)(&bytes).map_err(|e| bad(ATTACH, format!("{path}: {e}")))?;
    let &(w, h) = pages.get(index).ok_or_else(|| bad(ATTACH, format!("{path} has {} page(s)", pages.len())))?;
    let (at, scale) = if p.get("fit").and_then(Value::as_bool).unwrap_or(false) {
        let (centred, width) =
            super::image::fit_in_view(s, w, h, rotation).ok_or_else(|| bad(ATTACH, "the page would be too small or too large to draw"))?;
        let at = if p.get("at").is_some() { at } else { centred };
        (at, width / w * POINTS_PER_INCH)
    } else {
        (at, scale)
    };
    let point = scale / POINTS_PER_INCH;
    let u = Vec2::from_angle(rotation) * point;
    if !(point.is_normal() && (point * w.max(h)).is_finite()) {
        return Err(bad(ATTACH, "the page would be too small or too large to draw"));
    }
    let raster = (hooks.rasterize)(&bytes, index, UNDERLAY_DPI).map_err(|e| bad(ATTACH, format!("{path}: {e}")))?;
    // The page is read: the bytes are kept under the saved path, the one the underlay names
    // (rendering it again finds them there), which another file can't share.
    let source = if p.get("data").is_some() { None } else { super::image::source_of(s.state()?, &raw_path) };
    let path = super::image::distinct_path(s, path, source.as_deref())?;
    remember_pdf_bytes(s, &path, bytes)?;
    if let Some(source) = source {
        s.state_mut()?.attached.note_source(&path, source);
    }
    let name = str_param(p, "name").map(str::trim).filter(|n| !n.is_empty()).map(str::to_string).unwrap_or_else(|| stem(&path));
    let image = Image {
        insert: at.to3(0.0),
        u: u.to3(0.0),
        v: u.perp().to3(0.0),
        size: Vec2::new(w, h),
        path: path.clone(),
        name: name.clone(),
        contrast: Underlay::DEFAULT_CONTRAST,
        fade: Underlay::DEFAULT_FADE,
        underlay: Some(Underlay { page: (index + 1).to_string(), adjust_for_background: true, ..Underlay::default() }),
        ..Image::default()
    };
    let key = image.raster_key();
    s.doc_mut()?.rasters.insert(&key, Arc::new(raster));
    let handle = s.add_entity(EntityKind::Image(image))?;
    Ok(json!({
        "name": name, "handle": handle.hex(), "path": path, "page": index + 1, "pages": pages.len(),
        "size": [w * point, h * point],
    }))
}

/// Load the pages the underlays of drawing `i` show, just opened, and give each underlay its
/// page size (the file doesn't record it). Pages that can't be read are reported and their
/// underlays stay frames; opening never fails over an underlay.
pub(crate) fn after_open(s: &mut Session, i: usize) {
    let Some(hooks) = pdf_hooks() else { return };
    let (mut wanted, mut rasters) = {
        let Some(st) = s.docs.get(i) else { return };
        let mut wanted: Vec<(String, usize, String)> = Vec::new();
        for (_, img) in underlays(&st.doc) {
            let Some(page) = img.underlay.as_ref().and_then(Underlay::page_index) else { continue };
            let key = img.raster_key();
            if !wanted.iter().any(|(_, _, k)| *k == key) {
                wanted.push((img.path.clone(), page, key));
            }
        }
        (wanted, st.doc.rasters.clone())
    };
    if wanted.is_empty() {
        return;
    }
    let mut notes = Vec::new();
    if wanted.len() > MAX_PAGES_LOADED {
        wanted.truncate(MAX_PAGES_LOADED);
        notes.push(format!("PDF underlays: only the first {MAX_PAGES_LOADED} pages are shown"));
    }
    let mut sizes: Vec<(String, (f64, f64))> = Vec::new();
    let mut files: Vec<PdfFile> = Vec::new();
    for (path, page, key) in &wanted {
        let Some((_, pages, bytes)) = read_once(&mut files, s.docs.get(i), path, hooks.pages) else {
            notes.push(format!("PDF underlay {path}: file not found"));
            continue;
        };
        if let Some(size) = pages.as_ref().and_then(|pages| pages.get(*page).copied()) {
            sizes.push((key.clone(), size));
        }
        if rasters.get(key).is_none() {
            match (hooks.rasterize)(bytes, *page, UNDERLAY_DPI) {
                Ok(r) => rasters.insert(key, Arc::new(r)),
                Err(e) => notes.push(format!("PDF underlay {path}, page {}: {e}", page + 1)),
            }
        }
    }
    let Some(st) = s.docs.get_mut(i) else { return };
    // The files that read as PDFs stay with the drawing: a closer view renders their pages again.
    for (path, pages, bytes) in files {
        if pages.is_some() {
            st.attached.keep_pdf(&path, bytes);
        }
    }
    // Loading pages is not a change to the drawing (see `image::after_open`).
    let unchanged = Arc::ptr_eq(&st.doc, &st.saved);
    let d = Arc::make_mut(&mut st.doc);
    d.rasters = rasters;
    apply_sizes(d, &sizes);
    if unchanged {
        st.saved = st.doc.clone();
    }
    for n in notes {
        s.echo(n);
    }
}

/// A PDF file an opened drawing names: the path, its pages' sizes (`None`: it doesn't read as a
/// PDF) and its bytes.
type PdfFile = (String, Option<Vec<(f64, f64)>>, Arc<Vec<u8>>);

/// The PDF file the drawing `st` names as `path`, from `files`, where it is added the first time
/// (each file is read once, whatever pages of it are shown); `None` when there is no such file.
fn read_once<'a>(
    files: &'a mut Vec<PdfFile>,
    st: Option<&crate::DocState>,
    path: &str,
    pages: fn(&[u8]) -> std::result::Result<Vec<(f64, f64)>, String>,
) -> Option<&'a PdfFile> {
    match files.iter().position(|(p, ..)| p == path) {
        Some(at) => files.get(at),
        None => {
            let bytes = load_pdf_bytes(st?, path)?;
            files.push((path.to_string(), pages(&bytes).ok(), bytes));
            files.last()
        }
    }
}

/// Give underlays the page sizes of `sizes` (by raster key), and their display clip.
fn apply_sizes(d: &mut Drawing, sizes: &[(String, (f64, f64))]) {
    let fix = |store: &mut draftcraft_doc::EntityStore| {
        let hs: Vec<Handle> = store
            .iter()
            .filter(|e| matches!(&e.kind, EntityKind::Image(i) if i.underlay.is_some() && sizes.iter().any(|(k, _)| *k == i.raster_key())))
            .map(|e| e.handle)
            .collect();
        for h in hs {
            store.modify(h, |e| {
                if let EntityKind::Image(i) = &mut e.kind
                    && let Some((_, (w, h))) = sizes.iter().find(|(k, _)| *k == i.raster_key())
                {
                    i.size = Vec2::new(*w, *h);
                    i.clip = i.underlay_display_clip();
                }
            });
        }
    };
    fix(&mut d.model);
    for l in &mut d.layouts {
        fix(&mut l.entities);
    }
    for b in d.blocks.values_mut() {
        if underlays_in(&b.entities) {
            fix(&mut Arc::make_mut(b).entities);
        }
    }
}

fn underlays_in(store: &draftcraft_doc::EntityStore) -> bool {
    store.iter().any(|e| matches!(&e.kind, EntityKind::Image(i) if i.underlay.is_some()))
}

fn run_ulayers(s: &mut Session, _p: &Value) -> Result<Value> {
    let host = s.state()?.path.clone();
    let d = s.doc()?;
    let rows: Vec<Value> = underlays(d)
        .map(|(h, i)| {
            let loaded = d.rasters.get(&i.raster_key()).is_some();
            let found = super::blocks::xref::find_file(&i.path, host.as_deref()).is_some();
            let status = if loaded {
                "Loaded"
            } else if found {
                "Not loaded"
            } else {
                "Not Found"
            };
            json!({ "handle": h.hex(), "name": i.name, "path": i.path, "page": i.underlay.as_ref().map(|u| u.page.clone()), "status": status })
        })
        .collect();
    Ok(json!({ "underlays": rows }))
}

/// Quantise a desired dpi to a small set of useful values, capped to the reader's limits.
fn quantised_dpi(dpi: f64) -> f64 {
    if !dpi.is_finite() || dpi <= 0.0 {
        return UNDERLAY_DPI;
    }
    let capped = dpi.min(UNDERLAY_MAX_DPI);
    // Prefer familiar steps and avoid re-render churn on tiny zoom changes.
    let candidates = [96.0, 120.0, 150.0, 200.0, 240.0, 300.0, 360.0, 450.0, 576.0];
    *candidates.iter().min_by(|a, b| (**a - capped).abs().total_cmp(&(**b - capped).abs())).unwrap_or(&UNDERLAY_DPI)
}

/// Refresh underlay rasters to suit a target on-screen zoom (pxPerUnit device pixels per drawing unit).
///
/// Desired DPI uses each underlay's placed scale (drawing units per PDF inch), not the drawing's
/// INSUNITS. The whole page is upsampled while it still fits the raster cap; when a `view` is
/// given and the visible region needs more pixels than that cap allows, that region is re-rendered
/// at screen resolution and stored beside the page raster (`#view`).
fn run_refresh(s: &mut Session, p: &Value) -> Result<Value> {
    let Some(hooks) = pdf_hooks() else {
        return Ok(json!({ "refreshed": 0, "dpi": 0.0 }));
    };
    let px_per_unit = f64_or(p, "pxPerUnit", 0.0).max(0.0);
    if px_per_unit == 0.0 || !px_per_unit.is_finite() {
        return Ok(json!({ "refreshed": 0, "dpi": 0.0 }));
    }
    let space: Space = match str_param(p, "space") {
        None => s.space(),
        Some("Model") => Space::Model,
        Some(name) => Space::Paper(name.to_string()),
    };
    let view = parse_view(p);
    let (wanted, mut rasters) = {
        let d = s.doc()?;
        let store = d.space(&space).ok_or_else(|| bad("pdfunderlay.refresh", "no current space"))?;
        let mut wanted: Vec<(String, usize, String, Image)> = Vec::new();
        for e in store.iter() {
            let EntityKind::Image(img) = &e.kind else { continue };
            let Some(u) = &img.underlay else { continue };
            let Some(page) = u.page_index() else { continue };
            if !(img.size.x.is_finite() && img.size.x > 0.0 && img.size.y.is_finite() && img.size.y > 0.0) {
                continue;
            }
            let key = img.raster_key();
            if wanted.iter().any(|(_, _, k, _)| *k == key) {
                continue;
            }
            wanted.push((img.path.clone(), page, key, img.clone()));
        }
        (wanted, d.rasters.clone())
    };
    if wanted.is_empty() {
        return Ok(json!({ "refreshed": 0, "dpi": 0.0 }));
    }
    let mut refreshed = 0usize;
    let mut last_dpi = 0.0;
    for (path, page, key, img) in &wanted {
        let units_per_page_inch = img.u.xy().len() * POINTS_PER_INCH;
        if !(units_per_page_inch.is_finite() && units_per_page_inch > 0.0) {
            continue;
        }
        let want_dpi = quantised_dpi(px_per_unit * units_per_page_inch);
        last_dpi = want_dpi;
        let want_px_w = (img.size.x / POINTS_PER_INCH) * want_dpi;
        let ppp = px_per_unit * img.u.xy().len();
        let Some(bytes) = load_pdf_bytes(s.state()?, path) else { continue };
        remember_pdf_bytes(s, path, bytes.clone())?;
        let page_is_sharp = rasters.get(key).is_some_and(|r| f64::from(r.width()) >= want_px_w * 0.9);
        if !page_is_sharp && let Ok(r) = (hooks.rasterize)(&bytes, *page, want_dpi) {
            rasters.insert(key, Arc::new(r));
            refreshed = refreshed.saturating_add(1);
        }
        let vkey = view_raster_key(key);
        if let Some(world) = view {
            let Some(region) = page_region_for_view(img, world) else {
                rasters.remove(&vkey);
                continue;
            };
            let need_tile = base_too_soft_for_region(rasters.get(key).map(|r| r.as_ref()), img, region, ppp)
                && !view_tile_still_good(rasters.get(&vkey).map(|r| r.as_ref()), region, ppp);
            if need_tile && let Ok(r) = (hooks.rasterize_region)(&bytes, *page, ppp, region) {
                rasters.insert(&vkey, Arc::new(r));
                refreshed = refreshed.saturating_add(1);
            }
        }
    }
    if refreshed > 0 {
        s.doc_mut()?.rasters = rasters;
    }
    Ok(json!({ "refreshed": refreshed, "dpi": last_dpi }))
}

fn parse_view(p: &Value) -> Option<draftcraft_geom::Bounds2> {
    let a = p.get("view")?.as_array()?;
    if a.len() != 4 {
        return None;
    }
    let nums: Vec<f64> = a.iter().filter_map(Value::as_f64).filter(|v| v.is_finite()).collect();
    if nums.len() != 4 {
        return None;
    }
    let b = draftcraft_geom::Bounds2::new(Vec2::new(nums[0], nums[1]), Vec2::new(nums[2], nums[3]));
    if b.is_empty() { None } else { Some(b) }
}

/// The page rectangle (points, y up from the lower-left) that covers `world`, padded a little.
fn page_region_for_view(img: &Image, world: draftcraft_geom::Bounds2) -> Option<[f64; 4]> {
    let corners = [world.min, Vec2::new(world.max.x, world.min.y), world.max, Vec2::new(world.min.x, world.max.y)];
    let mut xs = Vec::new();
    let mut ys = Vec::new();
    for c in corners {
        let q = world_to_page(img, c)?;
        xs.push(q.x);
        ys.push(q.y);
    }
    let (mut x0, mut x1) = (xs.iter().copied().fold(f64::INFINITY, f64::min), xs.iter().copied().fold(f64::NEG_INFINITY, f64::max));
    let (mut y0, mut y1) = (ys.iter().copied().fold(f64::INFINITY, f64::min), ys.iter().copied().fold(f64::NEG_INFINITY, f64::max));
    let pad_x = (x1 - x0) * 0.1;
    let pad_y = (y1 - y0) * 0.1;
    x0 = (x0 - pad_x).max(0.0);
    y0 = (y0 - pad_y).max(0.0);
    x1 = (x1 + pad_x).min(img.size.x);
    y1 = (y1 + pad_y).min(img.size.y);
    if x1 - x0 < 1e-9 || y1 - y0 < 1e-9 {
        return None;
    }
    Some([x0, y0, x1 - x0, y1 - y0])
}

fn world_to_page(img: &Image, p: Vec2) -> Option<Vec2> {
    let o = img.insert.xy();
    let u = img.u.xy();
    let v = img.v.xy();
    let d = p - o;
    let det = u.x * v.y - u.y * v.x;
    if !det.is_finite() || det.abs() < 1e-18 {
        return None;
    }
    Some(Vec2::new((d.x * v.y - d.y * v.x) / det, (u.x * d.y - u.y * d.x) / det))
}

fn region_ppp(r: &draftcraft_doc::Raster, region_w: f64) -> f64 {
    if region_w <= 1e-12 { 0.0 } else { f64::from(r.width()) / region_w }
}

fn base_too_soft_for_region(base: Option<&draftcraft_doc::Raster>, img: &Image, region: [f64; 4], ppp: f64) -> bool {
    let Some(r) = base else { return true };
    let page_ppp = f64::from(r.width()) / img.size.x.max(1e-12);
    page_ppp < ppp * 0.9 || region[2] * ppp > 2.0 && page_ppp * region[2] < 32.0
}

fn view_tile_still_good(tile: Option<&draftcraft_doc::Raster>, region: [f64; 4], ppp: f64) -> bool {
    let Some(r) = tile else { return false };
    let Some((x, y, w, h)) = r.source() else { return false };
    let [vx, vy, vw, vh] = region;
    // The stored tile still covers this view, at nearly the requested sharpness.
    vx >= x - 1e-6 && vy >= y - 1e-6 && vx + vw <= x + w + 1e-6 && vy + vh <= y + h + 1e-6 && region_ppp(r, w) >= ppp * 0.9
}

const IMPORT: &str = "pdfimport";

/// A small RGBA thumbnail of one PDF page: rendered with a scale that fits `maxSize` pixels on the longer side.
fn run_thumb(s: &mut Session, p: &Value) -> Result<Value> {
    let hooks = pdf_hooks().ok_or_else(|| bad("pdfunderlay.thumb", "PDF files can't be read in this build"))?;
    let path = path_param("pdfunderlay.thumb", p)?;
    let index = page_param("pdfunderlay.thumb", p)?;
    let max_side = p.get("maxSize").and_then(Value::as_u64).unwrap_or(256).clamp(16, 4096) as f64;
    let bytes = file_bytes(s, "pdfunderlay.thumb", p, &path)?;
    let pages = (hooks.pages)(&bytes).map_err(|e| bad("pdfunderlay.thumb", format!("{path}: {e}")))?;
    let &(w_pt, h_pt) = pages.get(index).ok_or_else(|| bad("pdfunderlay.thumb", format!("{path} has {} page(s)", pages.len())))?;
    // Desired DPI to fit max_side pixels across the longer side (a large page too: the Attach PDF
    // Underlay dialog shows hundreds of pages this way).
    let want_ppp = if w_pt > h_pt { max_side / w_pt } else { max_side / h_pt }; // pixels per point
    let want_dpi = (want_ppp * POINTS_PER_INCH).clamp(1.0, UNDERLAY_MAX_DPI);
    let raster = (hooks.rasterize)(&bytes, index, want_dpi).map_err(|e| bad("pdfunderlay.thumb", format!("{path}: {e}")))?;
    Ok(json!({ "rgba": base64_encode(raster.rgba()), "width": raster.width(), "height": raster.height() }))
}

/// The transform taking a page point (x, y) to `origin + x·u + y·v`.
fn frame(u: Vec2, v: Vec2, origin: Vec2) -> Mat3 {
    Mat3 { a: u.x, b: u.y, c: v.x, d: v.y, e: origin.x, f: origin.y }
}

/// How many pages a PDF file has (the Attach PDF Underlay dialog lists them).
fn run_pages(s: &mut Session, p: &Value) -> Result<Value> {
    let hooks = pdf_hooks().ok_or_else(|| bad("pdfunderlay.pages", "PDF files can't be read in this build"))?;
    let path = path_param("pdfunderlay.pages", p)?;
    let bytes = file_bytes(s, "pdfunderlay.pages", p, &path)?;
    let pages = (hooks.pages)(&bytes).map_err(|e| bad("pdfunderlay.pages", format!("{path}: {e}")))?;
    Ok(json!({ "pages": pages.len() }))
}

/// The standard lineweights in hundredths of a millimetre.
const LINEWEIGHTS: [u16; 24] = [0, 5, 9, 13, 15, 18, 20, 25, 30, 35, 40, 50, 53, 60, 70, 80, 90, 100, 106, 120, 140, 158, 200, 211];

/// The standard lineweight nearest a width in points; `None` for a hairline (width 0).
fn lineweight(points: f64) -> Option<Lineweight> {
    if !(points.is_finite() && points > 0.0) {
        return None;
    }
    let mm100 = points / POINTS_PER_INCH * 2540.0;
    LINEWEIGHTS.iter().copied().min_by(|a, b| (f64::from(*a) - mm100).abs().total_cmp(&(f64::from(*b) - mm100).abs())).map(Lineweight::Mm100)
}

/// A PDF colour as a drawing colour: black and white follow the background (colour 7), others
/// stay true colours.
fn color(c: Option<Rgb>) -> Color {
    match c {
        None => Color::ByLayer,
        Some(Rgb(0, 0, 0)) => Color::Index(7),
        Some(rgb) => Color::True(rgb),
    }
}

fn layer_of(class: ShapeClass) -> &'static str {
    match class {
        ShapeClass::Vector => "PDF_Geometry",
        ShapeClass::Fill => "PDF_Solid Fills",
        ShapeClass::Text => "PDF_Text",
    }
}

fn run_pdfimport(s: &mut Session, p: &Value) -> Result<Value> {
    let hooks = pdf_hooks().ok_or_else(|| bad(IMPORT, "PDF files can't be read in this build"))?;
    let opts = (bool_or(p, "vectors", true), bool_or(p, "fills", true), bool_or(p, "text", true));
    // The page and where it goes: from an underlay, or from the parameters.
    let (bytes, page, place, from) = match str_param(p, "handle") {
        Some(hex) => {
            let h = Handle::parse_hex(hex.trim()).ok_or_else(|| bad(IMPORT, "`handle` must be a hex handle"))?;
            let d = s.doc()?;
            let space = s.space();
            let store = d.space(&space).ok_or_else(|| bad(IMPORT, "no current space"))?;
            let img = match store.get(h).map(|e| &e.kind) {
                Some(EntityKind::Image(i)) if i.underlay.is_some() => i.clone(),
                _ => return Err(bad(IMPORT, format!("{hex} is not a PDF underlay in the current space"))),
            };
            let page = img.underlay.as_ref().and_then(Underlay::page_index).unwrap_or(0);
            // A point of the page to the drawing: the underlay's own placement.
            let m = frame(img.u.xy(), img.v.xy(), img.insert.xy());
            let bytes = file_bytes(s, IMPORT, &json!({}), &img.path)?;
            (bytes, page, m, Some(h))
        }
        None => {
            let path = if p.get("data").is_some() { str_param(p, "path").unwrap_or("data.pdf").to_string() } else { path_param(IMPORT, p)? };
            let page = page_param(IMPORT, p)?;
            let (at, rotation, scale) = placement(s, IMPORT, p)?;
            let point = scale / POINTS_PER_INCH;
            let u = Vec2::from_angle(rotation) * point;
            let m = frame(u, u.perp(), at);
            (file_bytes(s, IMPORT, p, &path)?, page, m, None)
        }
    };
    let (shapes, images, truncated) = (hooks.import)(&bytes, page, opts.0, opts.1, opts.2).map_err(|e| bad(IMPORT, e))?;
    let lineweights = bool_or(p, "lineweights", true);
    let base = s.current_common();
    let space: Space = s.space();
    let mut handles = Vec::new();
    let (mut vectors, mut fills, mut texts) = (0usize, 0usize, 0usize);
    for ImportedShape { mut kind, color: c, width, class } in shapes {
        kind.transform(&place);
        let common = Common {
            layer: layer_of(class).to_string(),
            color: color(c),
            lineweight: if lineweights && class == ShapeClass::Vector {
                lineweight(width).unwrap_or(Lineweight::ByLayer)
            } else {
                Lineweight::ByLayer
            },
            ..base.clone()
        };
        match class {
            ShapeClass::Vector => vectors += 1,
            ShapeClass::Fill => fills += 1,
            ShapeClass::Text => texts += 1,
        }
        handles.push(s.doc_mut()?.add(&space, common, kind)?.hex());
    }
    let mut notes = Vec::new();
    if images > 0 {
        notes.push(format!("{images} raster image(s) of the page were not imported"));
    }
    if truncated {
        notes.push("the page has more content than PDFIMPORT reads; the rest was left out".to_string());
    }
    if let Some(h) = from
        && !bool_or(p, "keep", true)
    {
        s.doc_mut()?.space_mut(&space).map(|st| st.remove(h));
    }
    for n in &notes {
        s.echo(format!("PDFIMPORT: {n}"));
    }
    Ok(json!({ "handles": handles, "counts": { "vectors": vectors, "fills": fills, "text": texts }, "notes": notes }))
}

// ---------------- interactive PDFATTACH ----------------

/// PDFATTACH's prompts (-PDFATTACH typed, a script, or the Attach PDF Underlay dialog's "Specify
/// on screen", which answers the others itself): the file, how its path is saved, the page, the
/// insertion point, the scale (drawing units per inch: a number, or a point that far from the
/// insertion point) and the rotation (an angle, or a point in that direction). The page is
/// attached at the last answer, in one undo step: Esc before it leaves the drawing as it was.
#[derive(Default)]
struct PdfAttachM {
    path: Option<String>,
    /// How many pages the file has.
    pages: usize,
    /// `pathType`.
    path_type: Option<&'static str>,
    /// From 1.
    page: Option<usize>,
    at: Option<Vec2>,
    /// Drawing units per inch.
    scale: Option<f64>,
}

/// How many pages the PDF file `path` has: it is read when PDFATTACH is given it, so that a file
/// that can't be attached is said at once and the page number asked for is one it has.
fn page_count(s: &Session, path: &str) -> Result<usize> {
    use super::image::refused;
    let hooks = pdf_hooks().ok_or_else(|| refused("PDF files can't be read in this build"))?;
    let st = s.state()?;
    let bytes = Some(path).filter(|p| p.len() <= MAX_PATH).and_then(|p| load_pdf_bytes(st, p));
    let bytes = bytes.ok_or_else(|| refused(format!("{path}: file not found")))?;
    let pages = (hooks.pages)(&bytes).map_err(|e| refused(format!("{path}: {e}")))?.len();
    if pages == 0 {
        return Err(refused(format!("{path} has no pages")));
    }
    Ok(pages)
}

/// Why PDFATTACH would refuse page `page` (from 1) of the PDF file `path` (as picked or typed: a
/// relative path is from the current drawing's folder), as its prompts say it; `Ok` when it
/// attaches. The Attach PDF Underlay dialog asks before "Specify on screen" starts the prompts,
/// so that it can stay open and say why.
pub fn attach_check(s: &Session, path: &str, page: usize) -> std::result::Result<(), String> {
    let pages = page_count(s, path).map_err(|e| e.to_string())?;
    if !(1..=pages).contains(&page) {
        return Err(format!("Requires a page number from 1 to {pages}."));
    }
    Ok(())
}

/// A number for a prompt's default: no more than 4 decimals, without trailing zeros.
fn short(v: f64) -> String {
    let s = format!("{v:.4}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

impl PdfAttachM {
    /// Attach the page turned `rotation` degrees: the command's body, not `execute`, so that the
    /// command's end records the one undo step. A refusal is said and ends the command with
    /// nothing attached.
    fn attach(&self, s: &mut Session, rotation: f64) -> Result<Step> {
        let (Some(path), Some(page), Some(at), Some(scale)) = (&self.path, self.page, self.at, self.scale) else { return Ok(Step::Continue) };
        let p = json!({
            "path": path, "pathType": self.path_type.unwrap_or("full"), "page": page, "at": [at.x, at.y], "scale": scale, "rotation": rotation,
        });
        if let Err(e) = run_pdfattach(s, &p) {
            s.echo(e.to_string());
        }
        Ok(Step::Done)
    }

    fn page_input(&mut self, i: &Input) -> Result<()> {
        let page = match i {
            Input::Enter => 1,
            Input::Text(t) => t.trim().parse::<usize>().unwrap_or(0),
            _ => return Ok(()),
        };
        if !(1..=self.pages).contains(&page) {
            return Err(super::image::refused(format!("Requires a page number from 1 to {}.", self.pages)));
        }
        self.page = Some(page);
        Ok(())
    }
}

impl Interactive for PdfAttachM {
    fn name(&self) -> &'static str {
        "PDFATTACH"
    }
    fn prompt(&self, s: &Session) -> Prompt {
        match (&self.path, self.path_type, self.page, self.at, self.scale) {
            (None, ..) => Prompt::new("Enter PDF file path", Accept::TEXT),
            (Some(_), None, ..) => super::image::path_type_prompt(),
            (Some(_), Some(_), None, ..) => Prompt::new("Enter page number", Accept::NUMBER).default("1"),
            (Some(_), Some(_), Some(_), None, _) => Prompt::new("Specify insertion point", Accept::POINT),
            (Some(_), Some(_), Some(_), Some(at), None) => {
                let units = s.doc().map(units_per_inch).unwrap_or(25.4);
                Prompt::new("Specify scale (drawing units per inch)", Accept::POINT_OR_NUMBER).default(short(units)).base(at).distance()
            }
            (Some(_), Some(_), Some(_), Some(at), Some(_)) => Prompt::new("Specify rotation angle", Accept::POINT_OR_NUMBER).default("0").base(at),
        }
    }
    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        use super::image::{path_type_input, refused, rotation_input, size_input, typed_path};
        if self.path.is_none() {
            // Enter at the file prompt ends the command.
            if i == Input::Enter {
                return Ok(Step::Done);
            }
            if let Some(path) = typed_path(&i) {
                self.pages = page_count(s, &path)?;
                self.path = Some(path);
            }
        } else if self.path_type.is_none() {
            self.path_type = path_type_input(&i)?;
        } else if self.page.is_none() {
            self.page_input(&i)?;
        } else if let Some(at) = self.at {
            if self.scale.is_none() {
                self.scale = size_input(at, units_per_inch(s.doc()?), &i)?;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lineweights_round_to_the_standard_ones() {
        assert_eq!(lineweight(0.0), None);
        // 1 point is 0.3528 mm.
        assert_eq!(lineweight(1.0), Some(Lineweight::Mm100(35)));
        assert_eq!(lineweight(100.0), Some(Lineweight::Mm100(211)));
    }

    #[test]
    fn units_per_inch_follow_insunits() {
        let mut d = Drawing::new_metric();
        assert_eq!(units_per_inch(&d), 25.4);
        d.header.set_i64("INSUNITS", 1);
        assert_eq!(units_per_inch(&d), 1.0);
        d.header.set_i64("INSUNITS", 6);
        assert!((units_per_inch(&d) - 0.0254).abs() < 1e-12);
    }

    #[test]
    fn black_follows_the_background() {
        assert_eq!(color(Some(Rgb(0, 0, 0))), Color::Index(7));
        assert_eq!(color(Some(Rgb(1, 2, 3))), Color::True(Rgb(1, 2, 3)));
        assert_eq!(color(None), Color::ByLayer);
    }
}
