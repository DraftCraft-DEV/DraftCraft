//! The Start page's recent drawings: a preview of each (rendered from the file on a worker
//! thread), pinned drawings first, a menu on each (right-click or "⋯": Open, Open Read-Only, Pin,
//! Copy Full Path, Show in Finder/Explorer, Properties, Remove from List) and the Properties
//! window. The web build has no paths and shows no previews.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use egui::{Color32, Rect, Sense, Stroke, pos2, vec2};

use crate::CadApp;
use crate::theme::Tokens;

/// The most drawings that can be pinned.
pub const MAX_PINNED: usize = 24;

/// Preview images are rendered at this size (twice the card's, for sharp high-density screens).
const PREVIEW_W: u32 = 464;
const PREVIEW_H: u32 = 290;

/// Files larger than this get no preview: reading one would take long and much memory.
const PREVIEW_MAX_BYTES: u64 = 96 << 20;

/// What the file system says about a recent file.
#[derive(Clone, Debug, Default)]
pub struct FileInfo {
    pub exists: bool,
    pub size: u64,
    /// Seconds since 1970.
    pub modified: Option<u64>,
    pub created: Option<u64>,
}

impl FileInfo {
    #[cfg(not(target_arch = "wasm32"))]
    pub fn of(path: &str) -> FileInfo {
        // Natively web_time's SystemTime is the standard one, which file times are.
        let secs = |t: std::io::Result<web_time::SystemTime>| t.ok().and_then(|t| t.duration_since(web_time::UNIX_EPOCH).ok()).map(|d| d.as_secs());
        match std::fs::metadata(path) {
            Ok(m) => FileInfo { exists: m.is_file(), size: m.len(), modified: secs(m.modified()), created: secs(m.created()) },
            Err(_) => FileInfo::default(),
        }
    }

    /// The browser has no paths.
    #[cfg(target_arch = "wasm32")]
    pub fn of(_path: &str) -> FileInfo {
        FileInfo::default()
    }
}

/// A drawing's preview, as the worker made it.
struct Preview {
    image: egui::ColorImage,
    objects: usize,
    layers: usize,
}

enum Thumb {
    Loading,
    Ready { texture: egui::TextureHandle, objects: usize, layers: usize },
    Failed,
}

struct Entry {
    thumb: Thumb,
    /// The modified time the preview is of: a newer file is previewed again.
    stamp: Option<u64>,
}

#[cfg(not(target_arch = "wasm32"))]
struct Worker {
    tx: std::sync::mpsc::Sender<String>,
    rx: std::sync::mpsc::Receiver<(String, Result<Preview, String>)>,
}

/// The Start page's state for recent drawings.
#[derive(Default)]
pub struct Recent {
    thumbs: HashMap<String, Entry>,
    info: HashMap<String, FileInfo>,
    /// When `info` was last read (ms, [`crate::now_ms`]).
    info_at: f64,
    #[cfg(not(target_arch = "wasm32"))]
    worker: Option<Worker>,
    /// Files being opened read-only: marked when their read finishes.
    read_only: Vec<PathBuf>,
    /// The file whose Properties window is open.
    pub properties: Option<String>,
}

impl Recent {
    /// Note that `path`, about to be read, opens read-only.
    pub fn mark_read_only(&mut self, path: &Path) {
        self.read_only.push(path.to_path_buf());
    }

    /// Whether `path`, just read, was opened read-only (and forget it).
    pub fn take_read_only(&mut self, path: &Path) -> bool {
        match self.read_only.iter().position(|p| p == path) {
            Some(i) => {
                self.read_only.remove(i);
                true
            }
            None => false,
        }
    }

    /// What the file system says about `path`, read again every few seconds.
    pub fn info(&mut self, path: &str) -> FileInfo {
        if cfg!(target_arch = "wasm32") {
            return FileInfo { exists: true, ..FileInfo::default() };
        }
        self.info.entry(path.to_string()).or_insert_with(|| FileInfo::of(path)).clone()
    }

    /// Read the files' information again when it is older than a few seconds.
    fn refresh(&mut self) {
        let now = crate::now_ms();
        if now - self.info_at > 3000.0 {
            self.info.clear();
            self.info_at = now;
        }
    }

    /// Take the finished previews and ask for the ones missing or out of date.
    fn update(&mut self, ctx: &egui::Context, paths: &[String]) {
        self.refresh();
        #[cfg(not(target_arch = "wasm32"))]
        {
            if let Some(w) = &self.worker {
                while let Ok((path, r)) = w.rx.try_recv() {
                    let Some(e) = self.thumbs.get_mut(&path) else { continue };
                    e.thumb = match r {
                        Ok(p) => Thumb::Ready {
                            texture: ctx.load_texture(format!("start-preview:{path}"), p.image, egui::TextureOptions::LINEAR),
                            objects: p.objects,
                            layers: p.layers,
                        },
                        Err(_) => Thumb::Failed,
                    };
                }
            }
            let mut wanted = Vec::new();
            for path in paths {
                let info = self.info(path);
                if !info.exists {
                    continue;
                }
                let fresh = self.thumbs.get(path).is_some_and(|e| e.stamp == info.modified);
                if !fresh {
                    let thumb = if info.size > PREVIEW_MAX_BYTES { Thumb::Failed } else { Thumb::Loading };
                    let load = matches!(thumb, Thumb::Loading);
                    self.thumbs.insert(path.clone(), Entry { thumb, stamp: info.modified });
                    if load {
                        wanted.push(path.clone());
                    }
                }
            }
            if !wanted.is_empty() {
                if self.worker.is_none() {
                    self.worker = start_worker(ctx.clone());
                }
                match &self.worker {
                    Some(w) => {
                        for p in wanted {
                            if w.tx.send(p.clone()).is_err()
                                && let Some(e) = self.thumbs.get_mut(&p)
                            {
                                e.thumb = Thumb::Failed;
                            }
                        }
                    }
                    None => {
                        for p in wanted {
                            if let Some(e) = self.thumbs.get_mut(&p) {
                                e.thumb = Thumb::Failed;
                            }
                        }
                    }
                }
            }
            // Previews of files no longer listed are dropped with their textures.
            self.thumbs.retain(|p, _| paths.contains(p));
        }
        #[cfg(target_arch = "wasm32")]
        let _ = (ctx, paths);
    }
}

/// A thread that renders previews one at a time, so a list of large drawings doesn't read them
/// all at once.
#[cfg(not(target_arch = "wasm32"))]
fn start_worker(ctx: egui::Context) -> Option<Worker> {
    let (tx, jobs) = std::sync::mpsc::channel::<String>();
    let (done, rx) = std::sync::mpsc::channel();
    std::thread::Builder::new()
        .name("draftcraft-previews".into())
        .spawn(move || {
            for path in jobs {
                let r =
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| preview(&path))).unwrap_or_else(|_| Err("the preview failed".into()));
                if done.send((path, r)).is_err() {
                    return;
                }
                ctx.request_repaint();
            }
        })
        .ok()?;
    Some(Worker { tx, rx })
}

/// Read `path` and render its model space.
#[cfg(not(target_arch = "wasm32"))]
fn preview(path: &str) -> Result<Preview, String> {
    use draftcraft_render::raster::{RasterOptions, View, render};
    let f = draftcraft_engine::cmd::file::read_file(Path::new(path))?;
    let d = f.drawing();
    let list = draftcraft_render::build(
        d,
        &draftcraft_engine::doc::Space::Model,
        &draftcraft_render::Options { transparency: true, ..draftcraft_render::Options::default() },
    );
    let view = View::fit(&list.bounds, PREVIEW_W, PREVIEW_H, 0.08);
    let options = RasterOptions { hairline: 1.4, ..RasterOptions::default() };
    let pm = render(&list, &view, &options).ok_or("the preview could not be drawn")?;
    let size = [pm.width() as usize, pm.height() as usize];
    Ok(Preview { image: egui::ColorImage::from_rgba_premultiplied(size, pm.data()), objects: d.entity_count(), layers: d.layers.len() })
}

/// What can be done with a recent drawing.
#[derive(Clone, Debug, PartialEq)]
enum Act {
    Open(String),
    OpenReadOnly(String),
    Pin(String),
    Unpin(String),
    CopyPath(String),
    Reveal(String),
    Properties(String),
    Remove(String),
}

/// The name of the file manager's "show the file" command here.
pub fn reveal_label() -> &'static str {
    if cfg!(target_os = "macos") {
        crate::tl!("Show in Finder")
    } else if cfg!(windows) {
        crate::tl!("Show in Explorer")
    } else {
        crate::tl!("Open Containing Folder")
    }
}

/// Show `path` in the system's file manager, selected where it can be.
fn reveal(path: &str) -> Result<(), String> {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = path;
        Err("Not available in the browser.".into())
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let mut c;
        #[cfg(target_os = "macos")]
        {
            c = std::process::Command::new("open");
            c.arg("-R").arg(path);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            c = std::process::Command::new("explorer");
            c.raw_arg(format!("/select,\"{path}\""));
        }
        #[cfg(not(any(target_os = "macos", windows)))]
        {
            c = std::process::Command::new("xdg-open");
            c.arg(Path::new(path).parent().unwrap_or(Path::new(".")));
        }
        let mut child = c.spawn().map_err(|e| format!("{}: {e}", reveal_label()))?;
        // Reap it when it ends, so no finished process lingers.
        let _ = std::thread::Builder::new().name("draftcraft-reveal".into()).spawn(move || {
            let _ = child.wait();
        });
        Ok(())
    }
}

/// The drawings the Start page lists: pinned ones first, then the other recent ones.
pub fn listed(app: &CadApp) -> Vec<(String, bool)> {
    let mut v: Vec<(String, bool)> = app.ui.pinned_files.iter().map(|p| (p.clone(), true)).collect();
    v.extend(app.ui.recent_files.iter().filter(|p| !app.ui.pinned_files.contains(p)).map(|p| (p.clone(), false)));
    v
}

/// Remove `path` from the recent and pinned drawings.
pub fn remove(app: &mut CadApp, path: &str) {
    app.ui.recent_files.retain(|p| p != path);
    app.ui.pinned_files.retain(|p| p != path);
}

/// Pin `path` to the top of the list.
pub fn pin(app: &mut CadApp, path: &str) {
    if !app.ui.pinned_files.iter().any(|p| p == path) {
        app.ui.pinned_files.push(path.to_string());
        if app.ui.pinned_files.len() > MAX_PINNED {
            app.ui.pinned_files.remove(0);
        }
    }
}

/// The menu of a recent drawing; the choice lands in `act`.
fn menu(ui: &mut egui::Ui, path: &str, pinned: bool, exists: bool, act: &mut Option<Act>) {
    ui.set_min_width(200.0);
    let p = path.to_string();
    if ui.add_enabled(exists, egui::Button::new(crate::tl!("Open"))).clicked() {
        *act = Some(Act::Open(p.clone()));
    }
    if ui.add_enabled(exists, egui::Button::new(crate::tl!("Open Read-Only"))).clicked() {
        *act = Some(Act::OpenReadOnly(p.clone()));
    }
    ui.separator();
    if pinned {
        if ui.button(crate::tl!("Unpin from List")).clicked() {
            *act = Some(Act::Unpin(p.clone()));
        }
    } else if ui.button(crate::tl!("Pin to List")).clicked() {
        *act = Some(Act::Pin(p.clone()));
    }
    if ui.button(crate::tl!("Copy Full Path")).clicked() {
        *act = Some(Act::CopyPath(p.clone()));
    }
    if !cfg!(target_arch = "wasm32") && ui.add_enabled(exists, egui::Button::new(reveal_label())).clicked() {
        *act = Some(Act::Reveal(p.clone()));
    }
    if ui.add_enabled(exists, egui::Button::new(crate::tl!("Properties"))).clicked() {
        *act = Some(Act::Properties(p.clone()));
    }
    ui.separator();
    if ui.button(crate::tl!("Remove from List")).clicked() {
        *act = Some(Act::Remove(p));
    }
}

/// `secs` before now in words: "Just now", "5 minutes ago", "Yesterday", a date.
pub fn ago(secs: u64, now: u64) -> String {
    let d = now.saturating_sub(secs);
    match d {
        0..60 => crate::tl!("Just now").to_string(),
        60..3600 => crate::tf!("{n} min ago", n = d / 60),
        3600..86_400 => crate::tf!("{n} h ago", n = d / 3600),
        86_400..172_800 => crate::tl!("Yesterday").to_string(),
        172_800..2_592_000 => crate::tf!("{n} days ago", n = d / 86_400),
        _ => crate::autosave::utc(secs).chars().take(10).collect(),
    }
}

/// Seconds since 1970 now (wall clock, also on the web).
fn now_secs() -> u64 {
    web_time::SystemTime::now().duration_since(web_time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// A size in bytes in words: "840 B", "12.4 KB", "3.1 MB".
pub fn size_text(bytes: u64) -> String {
    match bytes {
        0..1024 => format!("{bytes} B"),
        1024..1_048_576 => format!("{:.1} KB", bytes as f64 / 1024.0),
        1_048_576..1_073_741_824 => format!("{:.1} MB", bytes as f64 / 1_048_576.0),
        _ => format!("{:.2} GB", bytes as f64 / 1_073_741_824.0),
    }
}

/// The kind of file `path` is, from its extension: "DWG drawing", "DXF drawing".
fn kind(path: &str) -> String {
    let ext = Path::new(path).extension().map(|e| e.to_string_lossy().to_uppercase()).unwrap_or_default();
    match ext.as_str() {
        "DWG" => crate::tl!("DWG drawing").to_string(),
        "DXF" => crate::tl!("DXF drawing").to_string(),
        "" => crate::tl!("File").to_string(),
        e => crate::tf!("{ext} file", ext = e),
    }
}

/// The Start page's list of recent drawings in `area`: a header with the view switch, then
/// preview cards (or rows), or a note when there are none.
pub fn show(app: &mut CadApp, ui: &mut egui::Ui, area: Rect) {
    let t = Tokens::get();
    let items = listed(app);
    let paths: Vec<String> = items.iter().map(|(p, _)| p.clone()).collect();
    app.start_recent.update(ui.ctx(), &paths);
    let mut act = None;
    ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(crate::tl!("Recent")).size(22.0).color(t.text));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(36.0);
                let mut list = app.ui.start_list_view;
                if view_button(ui, true, list, crate::tl!("List")).clicked() {
                    list = true;
                }
                if view_button(ui, false, !list, crate::tl!("Previews")).clicked() {
                    list = false;
                }
                app.ui.start_list_view = list;
            });
        });
        ui.add_space(10.0);
        if items.is_empty() {
            let c = area.center();
            ui.painter().text(c, egui::Align2::CENTER_CENTER, crate::tl!("There is nothing here yet."), egui::FontId::proportional(18.0), t.text);
            ui.painter().text(
                c + vec2(0.0, 26.0),
                egui::Align2::CENTER_CENTER,
                crate::tl!("To get started, create or open a drawing."),
                crate::theme::body(),
                t.text_dim,
            );
            return;
        }
        let now = now_secs();
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            if app.ui.start_list_view {
                for (path, pinned) in &items {
                    let info = app.start_recent.info(path);
                    row(app, ui, path, *pinned, &info, now, &mut act);
                }
            } else {
                let (w, gap) = (232.0, 16.0);
                let width = (ui.available_width() - 36.0).max(w);
                let columns = (((width + gap) / (w + gap)).floor() as usize).max(1);
                for chunk in items.chunks(columns) {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        for (path, pinned) in chunk {
                            let info = app.start_recent.info(path);
                            card(app, ui, path, *pinned, &info, now, w, &mut act);
                        }
                    });
                    ui.add_space(gap - 4.0);
                }
            }
        });
    });
    if let Some(a) = act {
        run(app, ui.ctx(), a);
    }
}

/// Do what was chosen for a recent drawing.
fn run(app: &mut CadApp, ctx: &egui::Context, a: Act) {
    match a {
        Act::Open(p) => {
            if app.start_recent.info(&p).exists || cfg!(target_arch = "wasm32") {
                app.open_path(Path::new(&p));
            } else {
                app.status = Some((
                    crate::tf!("{name} was not found: it was moved, renamed or deleted.", name = crate::menus::file_name(&p)),
                    crate::now_ms(),
                ));
            }
        }
        Act::OpenReadOnly(p) => app.open_path_read_only(Path::new(&p)),
        Act::Pin(p) => pin(app, &p),
        Act::Unpin(p) => app.ui.pinned_files.retain(|f| *f != p),
        Act::CopyPath(p) => {
            ctx.copy_text(p);
            app.status = Some((crate::tl!("Path copied.").to_string(), crate::now_ms()));
        }
        Act::Reveal(p) => {
            if let Err(e) = reveal(&p) {
                app.status = Some((e, crate::now_ms()));
            }
        }
        Act::Properties(p) => app.start_recent.properties = Some(p),
        Act::Remove(p) => remove(app, &p),
    }
}

/// The list/previews switch in the header.
fn view_button(ui: &mut egui::Ui, list: bool, on: bool, tip: &str) -> egui::Response {
    let t = Tokens::get();
    let (rect, resp) = ui.allocate_exact_size(vec2(28.0, 24.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, tip));
    let p = ui.painter();
    if on {
        p.rect_filled(rect, 5.0, t.control);
    } else if resp.hovered() {
        p.rect_filled(rect, 5.0, t.control_hover.gamma_multiply(0.5));
    }
    let c = if on { t.text } else { t.text_dim };
    let r = Rect::from_center_size(rect.center(), vec2(14.0, 12.0));
    if list {
        for i in 0..3 {
            let y = r.top() + 1.0 + i as f32 * 5.0;
            p.rect_filled(Rect::from_min_size(pos2(r.left(), y - 1.0), vec2(2.5, 2.5)), 0.5, c);
            p.line_segment([pos2(r.left() + 5.0, y), pos2(r.right(), y)], Stroke::new(1.5, c));
        }
    } else {
        for (dx, dy) in [(0.0, 0.0), (8.0, 0.0), (0.0, 7.0), (8.0, 7.0)] {
            p.rect_stroke(Rect::from_min_size(r.min + vec2(dx, dy), vec2(6.0, 5.0)), 1.0, Stroke::new(1.3, c), egui::StrokeKind::Inside);
        }
    }
    resp.on_hover_text(tip)
}

/// Paint the preview of `path` (or what stands in for it) in `rect`.
fn paint_preview(app: &CadApp, ui: &egui::Ui, rect: Rect, path: &str, exists: bool, small: bool) {
    let t = Tokens::get();
    let p = ui.painter();
    let bg = Color32::from_rgb(33, 40, 48);
    p.rect_filled(rect, 6.0, bg);
    if !exists {
        let text = if small { "?".to_string() } else { crate::tl!("File not found").to_string() };
        p.text(rect.center(), egui::Align2::CENTER_CENTER, text, crate::theme::body(), t.warn);
        return;
    }
    match app.start_recent.thumbs.get(path).map(|e| &e.thumb) {
        Some(Thumb::Ready { texture, .. }) => {
            egui::Image::new((texture.id(), rect.size())).corner_radius(6).paint_at(ui, rect);
        }
        Some(Thumb::Loading) => {
            let s = if small { 12.0 } else { 20.0 };
            egui::Spinner::new().size(s).color(Color32::from_gray(150)).paint_at(ui, Rect::from_center_size(rect.center(), vec2(s, s)));
        }
        _ => {
            // No preview: the file's type, as a document with its extension.
            let ext = Path::new(path).extension().map(|e| e.to_string_lossy().to_uppercase()).unwrap_or_default();
            let h = rect.height() * 0.55;
            let doc = Rect::from_center_size(rect.center(), vec2(h * 0.78, h));
            p.rect_stroke(doc, 3.0, Stroke::new(1.5, Color32::from_gray(140)), egui::StrokeKind::Inside);
            if !small {
                p.text(doc.center(), egui::Align2::CENTER_CENTER, ext, crate::theme::small(), Color32::from_gray(190));
            }
        }
    }
}

/// A pin, the mark of a pinned drawing.
fn paint_pin(p: &egui::Painter, at: egui::Pos2, color: Color32) {
    p.circle_filled(at + vec2(0.0, -2.5), 3.5, color);
    p.line_segment([at + vec2(0.0, 0.0), at + vec2(0.0, 6.0)], Stroke::new(1.6, color));
    p.line_segment([at + vec2(-4.0, 1.0), at + vec2(4.0, 1.0)], Stroke::new(1.6, color));
}

/// The "⋯" button over a card or at the end of a row: opens the drawing's menu.
#[allow(clippy::too_many_arguments)]
fn dots(ui: &mut egui::Ui, rect: Rect, id: egui::Id, show: bool, path: &str, pinned: bool, exists: bool, act: &mut Option<Act>) {
    let t = Tokens::get();
    let resp = ui.interact(rect, id, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, crate::tl!("More")));
    let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp));
    if show || open || resp.has_focus() {
        let p = ui.painter();
        let fill = if resp.hovered() || open { t.control_hover } else { t.control };
        p.circle_filled(rect.center(), rect.width() / 2.0, fill);
        for dx in [-5.0, 0.0, 5.0] {
            p.circle_filled(rect.center() + vec2(dx, 0.0), 1.6, t.text);
        }
    }
    egui::Popup::menu(&resp).show(|ui| menu(ui, path, pinned, exists, act));
}

/// A recent drawing as a card: its preview, its name and when it was changed.
#[allow(clippy::too_many_arguments)]
fn card(app: &CadApp, ui: &mut egui::Ui, path: &str, pinned: bool, info: &FileInfo, now: u64, w: f32, act: &mut Option<Act>) {
    let t = Tokens::get();
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 204.0), Sense::click());
    let name = crate::menus::file_name(path);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
    let exists = info.exists;
    let hovered = resp.hovered() || ui.rect_contains_pointer(rect);
    let p = ui.painter();
    p.rect_filled(rect, 10.0, if hovered { t.control } else { t.chrome_dark });
    p.rect_stroke(
        rect,
        10.0,
        Stroke::new(1.0, if hovered { t.accent.gamma_multiply(0.8) } else { t.border.gamma_multiply(0.7) }),
        egui::StrokeKind::Inside,
    );
    let preview = Rect::from_min_size(rect.min + vec2(6.0, 6.0), vec2(w - 12.0, 145.0));
    paint_preview(app, ui, preview, path, exists, false);
    let p = ui.painter();
    if pinned {
        let at = preview.left_top() + vec2(14.0, 14.0);
        p.circle_filled(at, 11.0, Color32::from_black_alpha(140));
        paint_pin(p, at + vec2(0.0, -0.5), Color32::WHITE);
    }
    let clip = p.with_clip_rect(rect.shrink(8.0));
    let name_color = if exists { t.text } else { t.text_dim };
    clip.text(pos2(rect.left() + 12.0, preview.bottom() + 16.0), egui::Align2::LEFT_CENTER, &name, egui::FontId::proportional(14.0), name_color);
    // The folder's own name; the whole path is in the tooltip and in Properties.
    let dir = Path::new(path).parent().and_then(|d| d.file_name()).map(|d| d.to_string_lossy().to_string()).unwrap_or_default();
    let when = info.modified.map(|m| ago(m, now));
    let detail = match when {
        Some(w) => format!("{w}  ·  {dir}"),
        None => dir,
    };
    clip.text(pos2(rect.left() + 12.0, preview.bottom() + 36.0), egui::Align2::LEFT_CENTER, detail, crate::theme::small(), t.text_faint);
    let dots_rect = Rect::from_center_size(preview.right_top() + vec2(-16.0, 16.0), vec2(24.0, 24.0));
    dots(ui, dots_rect, ui.scope_id().with(("recent-dots", path)), hovered, path, pinned, exists, act);
    let resp = resp.on_hover_text(path);
    resp.context_menu(|ui| menu(ui, path, pinned, exists, act));
    if resp.clicked() {
        *act = Some(Act::Open(path.to_string()));
    }
}

/// A recent drawing as a row: a small preview, name, folder, modified time and size.
fn row(app: &CadApp, ui: &mut egui::Ui, path: &str, pinned: bool, info: &FileInfo, now: u64, act: &mut Option<Act>) {
    let t = Tokens::get();
    let w = (ui.available_width() - 36.0).max(300.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 52.0), Sense::click());
    let name = crate::menus::file_name(path);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
    let hovered = resp.hovered() || ui.rect_contains_pointer(rect);
    if hovered {
        ui.painter().rect_filled(rect, 8.0, t.control);
    }
    let preview = Rect::from_min_size(rect.min + vec2(6.0, 6.0), vec2(64.0, 40.0));
    paint_preview(app, ui, preview, path, info.exists, true);
    let p = ui.painter();
    let text_x = preview.right() + 14.0;
    let right_w = 230.0;
    let clip = p.with_clip_rect(Rect::from_min_max(pos2(text_x, rect.top()), pos2((rect.right() - right_w).max(text_x), rect.bottom())));
    let mut name_x = text_x;
    if pinned {
        paint_pin(p, pos2(text_x + 5.0, rect.top() + 17.0), t.accent);
        name_x += 16.0;
    }
    clip.text(pos2(name_x, rect.top() + 17.0), egui::Align2::LEFT_CENTER, &name, crate::theme::body(), if info.exists { t.text } else { t.text_dim });
    let dir = Path::new(path).parent().map(|d| d.display().to_string()).unwrap_or_default();
    clip.text(pos2(text_x, rect.top() + 35.0), egui::Align2::LEFT_CENTER, dir, crate::theme::small(), t.text_faint);
    let (when, size) = if info.exists {
        (info.modified.map(|m| ago(m, now)).unwrap_or_default(), size_text(info.size))
    } else {
        (crate::tl!("File not found").to_string(), String::new())
    };
    let rx = rect.right() - right_w;
    p.text(pos2(rx, rect.center().y), egui::Align2::LEFT_CENTER, when, crate::theme::small(), if info.exists { t.text_dim } else { t.warn });
    p.text(pos2(rect.right() - 48.0, rect.center().y), egui::Align2::RIGHT_CENTER, size, crate::theme::small(), t.text_dim);
    let dots_rect = Rect::from_center_size(pos2(rect.right() - 20.0, rect.center().y), vec2(24.0, 24.0));
    dots(ui, dots_rect, ui.scope_id().with(("recent-dots", path)), hovered, path, pinned, info.exists, act);
    let resp = resp.on_hover_text(path);
    resp.context_menu(|ui| menu(ui, path, pinned, info.exists, act));
    if resp.clicked() {
        *act = Some(Act::Open(path.to_string()));
    }
}

/// The Properties window of a recent drawing: its preview and what the file system and the
/// drawing say about it.
pub fn properties(app: &mut CadApp, ctx: &egui::Context) {
    let Some(path) = app.start_recent.properties.clone() else { return };
    let t = Tokens::get();
    let info = app.start_recent.info(&path);
    let name = crate::menus::file_name(&path);
    let mut open = true;
    let mut act = None;
    egui::Window::new(crate::tf!("{name} Properties", name = name))
        .id(egui::Id::unique("start_recent_properties"))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .pivot(egui::Align2::CENTER_CENTER)
        .default_pos(ctx.content_rect().center())
        .show(ctx, |ui| {
            crate::rtl::body(ui, |ui| {
                ui.set_width(380.0);
                let (rect, _) = ui.allocate_exact_size(vec2(380.0, 220.0), Sense::hover());
                paint_preview(app, ui, rect, &path, info.exists, false);
                ui.add_space(6.0);
                ui.label(egui::RichText::new(&name).size(16.0).strong());
                ui.label(egui::RichText::new(kind(&path)).color(t.text_dim));
                ui.add_space(4.0);
                crate::ui_kit::section(ui, "", |ui| {
                    egui::Grid::new("start_recent_properties_grid").num_columns(2).spacing([16.0, 6.0]).show(ui, |ui| {
                        let mut line = |label: &str, value: String| {
                            ui.label(egui::RichText::new(label).color(t.text_dim));
                            ui.add(egui::Label::new(value).wrap());
                            ui.end_row();
                        };
                        let dir = Path::new(&path).parent().map(|d| d.display().to_string()).unwrap_or_default();
                        line(crate::tl!("Location"), dir);
                        if info.exists {
                            line(crate::tl!("Size"), format!("{}  ({} bytes)", size_text(info.size), info.size));
                            if let Some(m) = info.modified {
                                line(crate::tl!("Modified"), format!("{} UTC", crate::autosave::utc(m)));
                            }
                            if let Some(c) = info.created {
                                line(crate::tl!("Created"), format!("{} UTC", crate::autosave::utc(c)));
                            }
                        } else {
                            line(crate::tl!("Status"), crate::tl!("File not found").to_string());
                        }
                        if let Some(Entry { thumb: Thumb::Ready { objects, layers, .. }, .. }) = app.start_recent.thumbs.get(&path) {
                            line(crate::tl!("Objects"), objects.to_string());
                            line(crate::tl!("Layers"), layers.to_string());
                        }
                    });
                });
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if !cfg!(target_arch = "wasm32") && ui.add_enabled(info.exists, egui::Button::new(reveal_label())).clicked() {
                        act = Some(Act::Reveal(path.clone()));
                    }
                    if ui.button(crate::tl!("Copy Full Path")).clicked() {
                        act = Some(Act::CopyPath(path.clone()));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add_enabled(info.exists, egui::Button::new(egui::RichText::new(crate::tl!("Open")).color(Color32::WHITE)).fill(t.accent))
                            .clicked()
                        {
                            act = Some(Act::Open(path.clone()));
                        }
                    });
                });
            })
        });
    if matches!(act, Some(Act::Open(_))) || !open {
        app.start_recent.properties = None;
    }
    if let Some(a) = act {
        run(app, ctx, a);
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use draftcraft_engine::Session;

    #[test]
    fn pinned_drawings_come_first_and_once() {
        let mut app = CadApp::new(Session::empty(), crate::Services::default());
        app.ui.recent_files = vec!["/a.dwg".into(), "/b.dwg".into(), "/c.dwg".into()];
        pin(&mut app, "/c.dwg");
        pin(&mut app, "/c.dwg");
        let l = listed(&app);
        assert_eq!(l, vec![("/c.dwg".into(), true), ("/a.dwg".into(), false), ("/b.dwg".into(), false)]);
    }

    #[test]
    fn removing_a_drawing_takes_it_off_both_lists() {
        let mut app = CadApp::new(Session::empty(), crate::Services::default());
        app.ui.recent_files = vec!["/a.dwg".into(), "/b.dwg".into()];
        pin(&mut app, "/a.dwg");
        remove(&mut app, "/a.dwg");
        assert!(app.ui.pinned_files.is_empty());
        assert_eq!(app.ui.recent_files, vec!["/b.dwg".to_string()]);
    }

    #[test]
    fn pinned_drawings_are_kept_across_restarts() {
        let mut app = CadApp::new(Session::empty(), crate::Services::default());
        app.ui.recent_files = vec!["/a.dwg".into()];
        pin(&mut app, "/p.dxf");
        app.ui.start_list_view = true;
        let prefs = app.prefs_json();
        let mut again = CadApp::new(Session::empty(), crate::Services::default());
        again.load_prefs(&prefs);
        assert_eq!(again.ui.pinned_files, vec!["/p.dxf".to_string()]);
        assert!(again.ui.start_list_view);
    }

    #[test]
    fn sizes_and_times_read_as_words() {
        assert_eq!(size_text(512), "512 B");
        assert_eq!(size_text(2048), "2.0 KB");
        assert_eq!(size_text(5 * 1_048_576), "5.0 MB");
        assert_eq!(ago(1000, 1010), "Just now");
        assert_eq!(ago(0, 90_000), "Yesterday");
        assert_eq!(ago(0, 10 * 86_400 * 365), "1970-01-01");
    }

    #[test]
    fn a_read_only_open_is_remembered_once() {
        let mut r = Recent::default();
        r.mark_read_only(Path::new("/x.dwg"));
        assert!(r.take_read_only(Path::new("/x.dwg")));
        assert!(!r.take_read_only(Path::new("/x.dwg")));
    }
}
