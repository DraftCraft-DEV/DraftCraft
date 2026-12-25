//! The Attach Image and Attach PDF Underlay dialogs (IMAGEATTACH, PDFATTACH and ATTACH from a menu,
//! the ribbon or the command line): the file with a preview (a PDF's pages as thumbnails to choose
//! from), the path type it is saved with, and where, how large and how turned it goes. Fit to view
//! sizes and centres it in the view; otherwise the insertion point, the scale and the rotation are
//! each typed in the dialog or picked on screen once it closes, at the command's own prompts
//! ([`feed_pending`] answers the others).

use egui::{Color32, ColorImage, Rect, Sense, Stroke, TextureHandle, pos2, vec2};
use serde_json::{Value, json};

use crate::CadApp;
use crate::theme::Tokens;

/// Most pages of a PDF shown as thumbnails (the page number reaches the others).
const MAX_THUMBS: usize = 500;
/// Thumbnails rendered per frame: a long file fills in while the dialog stays responsive.
const THUMBS_PER_FRAME: usize = 2;
/// A thumbnail's square on screen, and the page number under it.
const THUMB: f32 = 84.0;
const THUMB_LABEL: f32 = 16.0;
const THUMB_COLUMNS: usize = 3;
/// Pixels a thumbnail is rendered with (longer side).
const THUMB_PX: u32 = 96;
/// Pixels a preview is made with (longer side), and the box it is shown in.
const PREVIEW_PX: u32 = 256;
const PREVIEW_BOX: f32 = 220.0;

/// How the attached file's path is saved in the drawing (the commands' `pathType`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum PathType {
    #[default]
    Full,
    Relative,
    NoPath,
}

impl PathType {
    const ALL: [PathType; 3] = [PathType::Full, PathType::Relative, PathType::NoPath];

    /// The commands' `pathType` parameter.
    fn param(self) -> &'static str {
        match self {
            PathType::Full => "full",
            PathType::Relative => "relative",
            PathType::NoPath => "none",
        }
    }

    /// The keyword the commands' "Path type" prompt takes.
    fn keyword(self) -> &'static str {
        match self {
            PathType::Full => "Full",
            PathType::Relative => "Relative",
            PathType::NoPath => "None",
        }
    }

    fn label(self) -> &'static str {
        match self {
            PathType::Full => crate::tl!("Full path"),
            PathType::Relative => crate::tl!("Relative path"),
            PathType::NoPath => crate::tl!("No path"),
        }
    }
}

/// Where, how large and how turned the file goes: the same rows in both dialogs.
#[derive(Clone, Debug, PartialEq)]
struct Placement {
    /// Fill most of the view, centred (the insertion point and the scale are not used).
    fit: bool,
    at: [f64; 2],
    /// The image's width in drawing units, or the page's drawing units per inch.
    scale: f64,
    /// Degrees.
    rotation: f64,
    /// Specify on screen: the insertion point, the scale, the rotation.
    on_screen: [bool; 3],
}

impl Placement {
    fn new(scale: f64) -> Self {
        Placement { fit: true, at: [0.0, 0.0], scale, rotation: 0.0, on_screen: [false; 3] }
    }

    fn rows(&mut self, ui: &mut egui::Ui, scale_label: &str) {
        // Fitted, the file fills most of the view, centred: a size in drawing units means little
        // before you know the drawing's (one unit is a dot in a plan drawn in millimetres).
        ui.checkbox(&mut self.fit, crate::tl!("Fit to view"));
        ui.add_enabled_ui(!self.fit, |ui| {
            ui.horizontal(|ui| {
                let l = ui.label(crate::tl!("Insertion point (x, y)"));
                ui.add(egui::DragValue::new(&mut self.at[0]).speed(0.1)).labelled_by(l.id);
                ui.add(egui::DragValue::new(&mut self.at[1]).speed(0.1));
                ui.checkbox(&mut self.on_screen[0], crate::tl!("Specify on screen"));
            });
            ui.horizontal(|ui| {
                let l = ui.label(scale_label);
                ui.add(egui::DragValue::new(&mut self.scale).speed(0.1).range(0.000001..=1e9)).labelled_by(l.id);
                ui.checkbox(&mut self.on_screen[1], crate::tl!("Specify on screen"));
            });
        });
        ui.horizontal(|ui| {
            let l = ui.label(crate::tl!("Rotation (degrees)"));
            ui.add(egui::DragValue::new(&mut self.rotation).speed(1.0)).labelled_by(l.id);
            // A rotation picked on screen turns about the insertion point, which Fit to view places.
            ui.add_enabled(!self.fit, egui::Checkbox::new(&mut self.on_screen[2], crate::tl!("Specify on screen")));
        });
    }

    /// Whether something is picked on screen at the command's prompts.
    fn picks(&self) -> bool {
        !self.fit && self.on_screen.iter().any(|b| *b)
    }

    /// The dialog's answers to the prompts after the file's (the insertion point, the scale at
    /// `scale_prompt`, the rotation), leaving out those picked on screen.
    fn steps(&self, steps: &mut Vec<(&'static str, Feed)>, scale_prompt: &'static str) {
        if !self.on_screen[0] {
            steps.push(("Specify insertion point", Feed::Point(self.at)));
        }
        if !self.on_screen[1] {
            steps.push((scale_prompt, Feed::Text(self.scale.to_string())));
        }
        if !self.on_screen[2] {
            steps.push(("Specify rotation", Feed::Angle(self.rotation)));
        }
    }
}

/// The Attach Image dialog's choices, kept between frames.
#[derive(Clone)]
struct ImageDlg {
    path: String,
    path_type: PathType,
    /// `scale`: the image's width in drawing units.
    place: Placement,
    preview: Option<TextureHandle>,
    /// Why the file shows no preview.
    preview_error: Option<String>,
    /// Why the command refused the file: the dialog stays open.
    refused: Option<String>,
}

impl Default for ImageDlg {
    fn default() -> Self {
        ImageDlg { path: String::new(), path_type: PathType::Full, place: Placement::new(1.0), preview: None, preview_error: None, refused: None }
    }
}

/// A PDF page's thumbnail.
#[derive(Clone, Default)]
enum Thumb {
    #[default]
    Waiting,
    Shown(TextureHandle),
    /// The page could not be rendered (not tried again).
    Failed,
}

/// The Attach PDF Underlay dialog's choices, kept between frames.
#[derive(Clone)]
struct PdfDlg {
    path: String,
    path_type: PathType,
    /// From 1.
    page: i32,
    /// `scale`: drawing units per inch.
    place: Placement,
    /// How many pages the file has, once read.
    pages: Option<usize>,
    /// The first [`MAX_THUMBS`] pages' thumbnails.
    thumbs: Vec<Thumb>,
    /// Why the file's pages can't be listed.
    pages_error: Option<String>,
    preview: Option<TextureHandle>,
    /// The page the preview shows (0: none yet).
    preview_page: i32,
    /// Why the chosen page shows no preview.
    preview_error: Option<String>,
    /// Why the command refused the file: the dialog stays open.
    refused: Option<String>,
}

impl PdfDlg {
    /// The dialog as it opens: the page at its true size in the drawing's units.
    fn new(app: &CadApp) -> Self {
        let units = app.session.doc().map(draftcraft_engine::cmd::underlay::units_per_inch).unwrap_or(25.4);
        PdfDlg {
            path: String::new(),
            path_type: PathType::Full,
            page: 1,
            place: Placement::new(units),
            pages: None,
            thumbs: Vec::new(),
            pages_error: None,
            preview: None,
            preview_page: 0,
            preview_error: None,
            refused: None,
        }
    }

    /// Another file: its pages and preview are read again.
    fn file_changed(&mut self) {
        self.pages = None;
        self.thumbs.clear();
        self.pages_error = None;
        self.preview = None;
        self.preview_page = 0;
        self.preview_error = None;
        self.refused = None;
    }
}

/// The file box and Browse…; true when the file changed.
fn file_row(app: &CadApp, ui: &mut egui::Ui, path: &mut String, kind: &str, exts: &[&str]) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        let label = ui.label(crate::tl!("File"));
        changed |= ui.add(egui::TextEdit::singleline(path).desired_width(300.0)).labelled_by(label.id).changed();
        if let Some(pick) = app.services.pick_file.as_ref()
            && ui.button(crate::tl!("Browse…")).clicked()
            && let Some(picked) = pick(kind, exts)
        {
            *path = picked;
            changed = true;
        }
    });
    changed
}

/// The path type list.
fn path_type_row(ui: &mut egui::Ui, id: &str, path_type: &mut PathType) {
    ui.horizontal(|ui| {
        ui.label(crate::tl!("Path type"));
        craft_ui::ComboBox::from_id_salt(id).selected_text(path_type.label()).show_ui(ui, |ui| {
            for t in PathType::ALL {
                ui.selectable_value(path_type, t, t.label());
            }
        });
    });
}

/// OK and Cancel at the bottom right, as in Windows; OK only once there is a file.
fn buttons(ui: &mut egui::Ui, ready: bool) -> (bool, bool) {
    let (mut ok, mut cancel) = (false, false);
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        cancel = ui.add(egui::Button::new(crate::tl!("Cancel")).min_size(vec2(80.0, 0.0))).clicked();
        ok = ui.add_enabled(ready, egui::Button::new(crate::tl!("OK")).min_size(vec2(80.0, 0.0))).clicked();
    });
    (ok, cancel)
}

/// `size` shrunk (never grown) to fit in `bounds`, keeping its shape.
fn fit_size(size: egui::Vec2, bounds: egui::Vec2) -> egui::Vec2 {
    let k = (bounds.x / size.x).min(bounds.y / size.y).min(1.0);
    if k.is_finite() && k > 0.0 { size * k } else { bounds }
}

/// A `w` × `h` RGBA picture as a texture; `None` when the bytes are not that picture.
fn texture(ctx: &egui::Context, name: &str, w: usize, h: usize, rgba: &[u8]) -> Option<TextureHandle> {
    if w.checked_mul(h).and_then(|n| n.checked_mul(4)) != Some(rgba.len()) || w == 0 || h == 0 {
        return None;
    }
    Some(ctx.load_texture(name, ColorImage::from_rgba_unmultiplied([w, h], rgba), Default::default()))
}

/// Attach Image dialog: pick a raster image and set its path type, insertion, scale and rotation
/// with a live preview.
pub fn image_dialog(app: &mut CadApp, ctx: &egui::Context, open: &mut bool) {
    let id = egui::Id::unique("attach_image_state");
    let mut v = ctx.data_mut(|d| d.get_temp::<ImageDlg>(id)).unwrap_or_default();
    let (mut apply, mut cancel) = (false, false);
    egui::Window::new(crate::tl!("Attach Image")).id(egui::Id::unique("attach_image")).open(open).collapsible(false).resizable(false).show(
        ctx,
        |ui| {
            crate::rtl::body(ui, |ui| {
                if file_row(app, ui, &mut v.path, "Images (PNG, JPEG, BMP, TIFF)", &["png", "jpg", "jpeg", "bmp", "tif", "tiff"]) {
                    v.preview = None;
                    v.preview_error = None;
                    v.refused = None;
                }
                path_type_row(ui, "img_path_type", &mut v.path_type);
                v.place.rows(ui, crate::tl!("Scale (width in drawing units)"));
                ui.separator();
                image_preview(app, ui, &mut v);
                if let Some(e) = &v.refused {
                    ui.colored_label(Tokens::get().warn, e);
                }
                ui.add_space(6.0);
                (apply, cancel) = buttons(ui, !v.path.trim().is_empty());
            });
        },
    );
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        cancel = true;
    }
    let done = apply && attach_image(app, ctx, &mut v);
    if done || cancel || !*open {
        ctx.data_mut(|d| d.remove::<ImageDlg>(id));
        *open = false;
    } else {
        ctx.data_mut(|d| d.insert_temp(id, v));
    }
}

/// The image's preview, read once per file and made small: a large photo would make a texture
/// larger than the graphics card draws. The file is found as IMAGEATTACH finds it: a relative
/// path from the drawing's folder.
fn image_preview(app: &CadApp, ui: &mut egui::Ui, v: &mut ImageDlg) {
    let path = v.path.trim();
    if v.preview.is_none() && v.preview_error.is_none() && !path.is_empty() {
        let read = draftcraft_engine::cmd::image_file_bytes(&app.session, path).map_err(|_| crate::tl!("File not found."));
        match read.and_then(|bytes| image::load_from_memory(&bytes).map_err(|_| crate::tl!("Could not load the image file."))) {
            Ok(img) => {
                let img = if img.width().max(img.height()) > PREVIEW_PX { img.thumbnail(PREVIEW_PX, PREVIEW_PX) } else { img };
                let rgba = img.to_rgba8();
                v.preview = texture(ui.ctx(), "attach_image_preview", rgba.width() as usize, rgba.height() as usize, rgba.as_raw());
            }
            Err(e) => v.preview_error = Some(e.to_string()),
        }
    }
    if let Some(tex) = &v.preview {
        ui.label(crate::tl!("Preview"));
        ui.image((tex.id(), fit_size(tex.size_vec2(), vec2(PREVIEW_BOX, 160.0))));
    } else if let Some(e) = &v.preview_error {
        ui.colored_label(Tokens::get().warn, e);
    }
}

/// OK in the Attach Image dialog: attach now, or start IMAGEATTACH's prompts for what is picked on
/// screen. False when the command refused the file (the dialog stays open and says why).
fn attach_image(app: &mut CadApp, ctx: &egui::Context, v: &mut ImageDlg) -> bool {
    let path = v.path.trim().to_string();
    if v.place.picks() {
        // The file is read first, as without picks: one the command refuses keeps the dialog open
        // and says why, instead of leaving the user at the command's file prompt.
        if let Err(e) = draftcraft_engine::cmd::image_attach_check(&app.session, &path) {
            v.refused = Some(e);
            return false;
        }
        let mut steps = vec![("Enter image file path", Feed::Text(path)), ("Path type", Feed::Keyword(v.path_type.keyword()))];
        v.place.steps(&mut steps, "Specify width");
        start_with_steps(app, ctx, "imageattach", steps);
        return true;
    }
    match app.run("imageattach", image_params(&path, v.path_type, &v.place)) {
        Ok(_) => true,
        Err(e) => {
            v.refused = Some(e);
            false
        }
    }
}

/// Attach PDF Underlay dialog: pick a PDF, choose its page from the thumbnails, its path type,
/// insertion, scale and rotation, with a preview of the page.
pub fn pdf_dialog(app: &mut CadApp, ctx: &egui::Context, open: &mut bool) {
    let id = egui::Id::unique("attach_pdf_state");
    let mut v = match ctx.data_mut(|d| d.get_temp::<PdfDlg>(id)) {
        Some(v) => v,
        None => PdfDlg::new(app),
    };
    let (mut apply, mut cancel) = (false, false);
    egui::Window::new(crate::tl!("Attach PDF Underlay")).id(egui::Id::unique("attach_pdf")).open(open).collapsible(false).resizable(false).show(
        ctx,
        |ui| {
            crate::rtl::body(ui, |ui| {
                if file_row(app, ui, &mut v.path, "PDF files", &["pdf"]) {
                    v.file_changed();
                }
                read_pages(app, &mut v);
                path_type_row(ui, "pdf_path_type", &mut v.path_type);
                ui.horizontal(|ui| {
                    let l = ui.label(crate::tl!("Page"));
                    let last = v.pages.and_then(|n| i32::try_from(n).ok()).unwrap_or(9999);
                    ui.add(egui::DragValue::new(&mut v.page).range(1..=last).speed(1.0)).labelled_by(l.id);
                    if let Some(n) = v.pages {
                        ui.label(format!("/ {n}"));
                    }
                });
                v.place.rows(ui, crate::tl!("Scale (drawing units per inch)"));
                ui.separator();
                ui.horizontal_top(|ui| {
                    if !v.thumbs.is_empty() {
                        ui.vertical(|ui| {
                            ui.label(crate::tl!("Pages"));
                            page_thumbnails(app, ui, &mut v);
                        });
                    } else if let Some(e) = &v.pages_error {
                        ui.colored_label(Tokens::get().warn, e);
                    }
                    page_preview(app, ui, &mut v);
                });
                if let Some(e) = &v.refused {
                    ui.colored_label(Tokens::get().warn, e);
                }
                ui.add_space(6.0);
                (apply, cancel) = buttons(ui, !v.path.trim().is_empty());
            });
        },
    );
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        cancel = true;
    }
    let done = apply && attach_pdf(app, ctx, &mut v);
    if done || cancel || !*open {
        ctx.data_mut(|d| d.remove::<PdfDlg>(id));
        *open = false;
    } else {
        ctx.data_mut(|d| d.insert_temp(id, v));
    }
}

/// Count the file's pages, once per file.
fn read_pages(app: &mut CadApp, v: &mut PdfDlg) {
    let path = v.path.trim();
    if v.pages.is_some() || v.pages_error.is_some() || path.is_empty() {
        return;
    }
    let pages = app.session.execute("pdfunderlay.pages", &json!({ "path": path })).ok().and_then(|r| r["pages"].as_u64());
    match pages.and_then(|n| usize::try_from(n).ok()).filter(|n| *n > 0) {
        Some(n) => {
            v.pages = Some(n);
            v.thumbs = vec![Thumb::Waiting; n.min(MAX_THUMBS)];
            v.page = v.page.clamp(1, i32::try_from(n).unwrap_or(i32::MAX));
        }
        None => v.pages_error = Some(crate::tl!("Could not read PDF pages.").to_string()),
    }
}

/// Page `page` of the PDF at `path`, at most `px` pixels across, as a texture.
fn render_page(app: &mut CadApp, ctx: &egui::Context, name: &str, path: &str, page: usize, px: u32) -> Option<TextureHandle> {
    let r = app.session.execute("pdfunderlay.thumb", &json!({ "path": path, "page": page, "maxSize": px })).ok()?;
    let w = usize::try_from(r["width"].as_u64()?).ok()?;
    let h = usize::try_from(r["height"].as_u64()?).ok()?;
    let rgba = r["rgba"].as_str().and_then(draftcraft_engine::cmd::file::base64_decode)?;
    texture(ctx, name, w, h, &rgba)
}

/// The file's pages as thumbnails to choose from, rendered a few a frame as they scroll into view;
/// the chosen page is framed.
fn page_thumbnails(app: &mut CadApp, ui: &mut egui::Ui, v: &mut PdfDlg) {
    let rows = v.thumbs.len().div_ceil(THUMB_COLUMNS);
    let (mut budget, mut waiting, mut chosen) = (THUMBS_PER_FRAME, false, None);
    let path = v.path.trim().to_string();
    let current = usize::try_from(v.page).unwrap_or(0);
    let height = (THUMB + THUMB_LABEL + ui.spacing().item_spacing.y) * 2.5;
    egui::ScrollArea::vertical().id_salt("attach_pdf_pages").max_height(height).show_rows(ui, THUMB + THUMB_LABEL, rows, |ui, range| {
        for row in range {
            ui.horizontal(|ui| {
                for page in (row * THUMB_COLUMNS + 1)..=((row + 1) * THUMB_COLUMNS) {
                    let Some(thumb) = v.thumbs.get_mut(page - 1) else { break };
                    if matches!(thumb, Thumb::Waiting) {
                        if budget == 0 {
                            waiting = true;
                        } else {
                            budget -= 1;
                            let name = format!("attach_pdf_thumb_{page}");
                            *thumb = render_page(app, ui.ctx(), &name, &path, page, THUMB_PX).map_or(Thumb::Failed, Thumb::Shown);
                        }
                    }
                    if page_tile(ui, thumb, page, page == current).clicked() {
                        chosen = Some(page);
                    }
                }
            });
        }
    });
    if waiting {
        ui.ctx().request_repaint();
    }
    if let Some(page) = chosen.and_then(|p| i32::try_from(p).ok()) {
        v.page = page;
    }
}

/// One page's thumbnail with its number under it: framed when chosen, outlined under the pointer.
fn page_tile(ui: &mut egui::Ui, thumb: &Thumb, page: usize, chosen: bool) -> egui::Response {
    let t = Tokens::get();
    let (r, resp) = ui.allocate_exact_size(vec2(THUMB, THUMB + THUMB_LABEL), Sense::click());
    let label = format!("{} {page}", crate::tl!("Page"));
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, chosen, &label));
    let p = ui.painter();
    let square = Rect::from_min_size(r.min, vec2(THUMB, THUMB));
    p.rect_filled(square, 3.0, t.field);
    if let Thumb::Shown(tex) = thumb {
        let shown = Rect::from_center_size(square.center(), fit_size(tex.size_vec2(), square.shrink(4.0).size()));
        p.image(tex.id(), shown, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    }
    let border = match (chosen, resp.hovered()) {
        (true, _) => Stroke::new(2.0, t.accent),
        (false, true) => Stroke::new(1.0, t.accent),
        _ => Stroke::new(1.0, t.border),
    };
    p.rect_stroke(square, 3.0, border, egui::StrokeKind::Inside);
    let color = if chosen { t.accent } else { t.text_dim };
    p.text(pos2(square.center().x, square.max.y + 2.0), egui::Align2::CENTER_TOP, page.to_string(), crate::theme::small(), color);
    resp.on_hover_text(label)
}

/// The chosen page, larger: rendered again when another page is chosen.
fn page_preview(app: &mut CadApp, ui: &mut egui::Ui, v: &mut PdfDlg) {
    if v.preview_page != v.page {
        v.preview = None;
        v.preview_error = None;
    }
    let path = v.path.trim().to_string();
    if v.preview.is_none() && v.preview_error.is_none() && !path.is_empty() {
        v.preview_page = v.page;
        let page = usize::try_from(v.page).unwrap_or(1);
        v.preview = render_page(app, ui.ctx(), "attach_pdf_preview", &path, page, PREVIEW_PX);
        if v.preview.is_none() {
            v.preview_error = Some(crate::tl!("Could not render the PDF page.").to_string());
        }
    }
    ui.vertical(|ui| {
        if let Some(tex) = &v.preview {
            ui.label(crate::tl!("Page preview"));
            ui.image((tex.id(), fit_size(tex.size_vec2(), vec2(PREVIEW_BOX, PREVIEW_BOX))));
        } else if let Some(e) = &v.preview_error {
            ui.colored_label(Tokens::get().warn, e);
        }
    });
}

/// OK in the Attach PDF Underlay dialog (see [`attach_image`]).
fn attach_pdf(app: &mut CadApp, ctx: &egui::Context, v: &mut PdfDlg) -> bool {
    let path = v.path.trim().to_string();
    if v.place.picks() {
        let page = usize::try_from(v.page).unwrap_or(0);
        if let Err(e) = draftcraft_engine::cmd::underlay::attach_check(&app.session, &path, page) {
            v.refused = Some(e);
            return false;
        }
        let mut steps = vec![
            ("Enter PDF file path", Feed::Text(path)),
            ("Path type", Feed::Keyword(v.path_type.keyword())),
            ("Enter page number", Feed::Text(v.page.to_string())),
        ];
        v.place.steps(&mut steps, "Specify scale");
        start_with_steps(app, ctx, "pdfattach", steps);
        return true;
    }
    match app.run("pdfattach", pdf_params(&path, v.page, v.path_type, &v.place)) {
        Ok(_) => true,
        Err(e) => {
            v.refused = Some(e);
            false
        }
    }
}

/// IMAGEATTACH's parameters from the Attach Image dialog: fitted to the view, or where and how wide
/// the dialog says.
fn image_params(path: &str, path_type: PathType, place: &Placement) -> Value {
    let Placement { fit, at, scale, rotation, .. } = place;
    if *fit {
        json!({ "path": path, "pathType": path_type.param(), "fit": true, "rotation": rotation })
    } else {
        json!({ "path": path, "pathType": path_type.param(), "at": at, "width": scale, "rotation": rotation })
    }
}

/// PDFATTACH's parameters from the Attach PDF Underlay dialog (see [`image_params`]).
fn pdf_params(path: &str, page: i32, path_type: PathType, place: &Placement) -> Value {
    let Placement { fit, at, scale, rotation, .. } = place;
    if *fit {
        json!({ "path": path, "page": page, "pathType": path_type.param(), "fit": true, "rotation": rotation })
    } else {
        json!({ "path": path, "page": page, "pathType": path_type.param(), "at": at, "scale": scale, "rotation": rotation })
    }
}

/// One answer an Attach dialog gives its command's prompt for the user.
#[derive(Clone, Debug)]
enum Feed {
    /// Typed text (a path or a number), passed whole: spaces and non-ASCII names stay one answer.
    Text(String),
    Keyword(&'static str),
    Point([f64; 2]),
    /// Degrees counter-clockwise, given as a point in that direction from the prompt's base point,
    /// so the drawing's angle units and base angle don't change it.
    Angle(f64),
}

/// The command, and the answers still to give it by the prompt (message start) each answers.
type Steps = (String, Vec<(String, Feed)>);

fn steps_id() -> egui::Id {
    egui::Id::unique("attach_dialog_steps")
}

/// Start `cmd`'s prompts (the engine command itself: its typed name opens the dialog again) and
/// answer the ones the dialog already knows. "Specify on screen" ones are left to the user, and
/// the answers after them follow once the user has given theirs.
fn start_with_steps(app: &mut CadApp, ctx: &egui::Context, cmd: &str, steps: Vec<(&'static str, Feed)>) {
    if let Err(e) = app.session.start(cmd) {
        app.session.echo(e.to_string());
        return;
    }
    let steps: Steps = (cmd.to_string(), steps.into_iter().map(|(p, f)| (p.to_string(), f)).collect());
    ctx.data_mut(|d| d.insert_temp(steps_id(), steps));
    feed_pending(app, ctx);
}

/// The input that gives `feed` at a prompt whose base point is `base`.
fn input(feed: Feed, base: Option<draftcraft_geom::Vec2>) -> draftcraft_engine::Input {
    use draftcraft_engine::Input;
    match feed {
        Feed::Text(t) => Input::Text(t),
        Feed::Keyword(k) => Input::Keyword(k.into()),
        Feed::Point([x, y]) => Input::Point(draftcraft_geom::Vec2::new(x, y)),
        Feed::Angle(degrees) => match base {
            // As far from the base as it is from the origin: the direction keeps its precision.
            Some(b) => Input::Point(b + draftcraft_geom::Vec2::from_angle(degrees.to_radians()) * b.x.abs().max(b.y.abs()).max(1.0)),
            None => Input::Text(degrees.to_string()),
        },
    }
}

/// Give the Attach dialog answers whose prompt is up now (every frame). Stops when the command
/// ends; an answer the command refuses leaves its prompt to the user.
pub fn feed_pending(app: &mut CadApp, ctx: &egui::Context) {
    loop {
        let Some((cmd, mut steps)) = ctx.data(|d| d.get_temp::<Steps>(steps_id())) else { return };
        let running = app.session.running.as_ref().is_some_and(|r| r.id == cmd);
        let (Some(prompt), true, false) = (app.session.current_prompt(), running, steps.is_empty()) else {
            ctx.data_mut(|d| d.remove::<Steps>(steps_id()));
            return;
        };
        let Some((message, _)) = steps.first() else { return };
        if !prompt.message.starts_with(message.as_str()) {
            // Waiting for the user's answer on screen.
            return;
        }
        let (_, feed) = steps.remove(0);
        ctx.data_mut(|d| d.insert_temp(steps_id(), (cmd, steps)));
        if let Err(e) = app.session.input(input(feed, prompt.base)) {
            app.session.echo(e.to_string());
            ctx.data_mut(|d| d.remove::<Steps>(steps_id()));
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dialogs_fit_to_the_view_unless_told_otherwise() {
        let mut place = Placement::new(2.0);
        place.at = [5.0, 6.0];
        assert_eq!(image_params("a.png", PathType::Full, &place), json!({ "path": "a.png", "pathType": "full", "fit": true, "rotation": 0.0 }));
        place.fit = false;
        assert_eq!(
            image_params("a.png", PathType::Relative, &place),
            json!({ "path": "a.png", "pathType": "relative", "at": [5.0, 6.0], "width": 2.0, "rotation": 0.0 })
        );
        assert_eq!(
            pdf_params("a.pdf", 2, PathType::NoPath, &Placement::new(25.4)),
            json!({ "path": "a.pdf", "page": 2, "pathType": "none", "fit": true, "rotation": 0.0 })
        );
    }

    #[test]
    fn only_what_is_picked_on_screen_is_left_to_the_user() {
        let mut place = Placement::new(3.0);
        place.on_screen = [false, true, false];
        assert!(!place.picks(), "Fit to view picks nothing");
        place.fit = false;
        assert!(place.picks());
        let mut steps = Vec::new();
        place.steps(&mut steps, "Specify width");
        let prompts: Vec<&str> = steps.iter().map(|(p, _)| *p).collect();
        assert_eq!(prompts, ["Specify insertion point", "Specify rotation"]);
    }

    #[test]
    fn a_rotation_is_given_as_a_direction_from_the_base_point() {
        use draftcraft_engine::Input;
        let base = draftcraft_geom::Vec2::new(1.0e6, 5.0);
        let Input::Point(p) = input(Feed::Angle(90.0), Some(base)) else { panic!("a point") };
        let d = p - base;
        assert!((d.y.atan2(d.x).to_degrees() - 90.0).abs() < 1e-9, "{d:?}");
        assert_eq!(input(Feed::Angle(30.0), None), Input::Text("30".into()));
        assert_eq!(fit_size(vec2(400.0, 100.0), vec2(200.0, 200.0)), vec2(200.0, 50.0));
        assert_eq!(fit_size(vec2(40.0, 10.0), vec2(200.0, 200.0)), vec2(40.0, 10.0), "never grown");
        assert!(texture(&egui::Context::default(), "t", 2, 2, &[0; 15]).is_none(), "the wrong number of bytes is no picture");
    }
}
