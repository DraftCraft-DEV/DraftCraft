//! The DesignCenter palette (ADCENTER): browse folders for drawings (Folders tab), look at the
//! other open drawings (Open Drawings tab) or the drawings looked at before (History tab), see a
//! drawing's blocks, layers, linetypes, styles, layouts and xrefs, and add the chosen ones to the
//! current drawing, insert a block, or make a tool palette of the drawing's blocks. Everything
//! goes through the engine's ADCENTER command.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use egui::vec2;
use serde_json::{Value, json};

use crate::CadApp;
use crate::theme::Tokens;

/// The content kinds with their labels, in ADCENTER's `kind` names.
pub(crate) const KINDS: &[(&str, &str)] = &[
    ("blocks", "Blocks"),
    ("layers", "Layers"),
    ("linetypes", "Linetypes"),
    ("textStyles", "Text Styles"),
    ("dimStyles", "Dimension Styles"),
    ("tableStyles", "Table Styles"),
    ("mleaderStyles", "Multileader Styles"),
    ("mlineStyles", "Multiline Styles"),
    ("layouts", "Layouts"),
    ("xrefs", "Xrefs"),
];

/// Most entries one folder shows.
const MAX_FOLDER: usize = 500;
/// Deepest folder level the tree opens.
const MAX_DEPTH: usize = 32;
/// Most drawings the History tab keeps.
const MAX_HISTORY: usize = 20;

/// The palette's tabs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Tab {
    #[default]
    Folders,
    OpenDrawings,
    History,
}

/// Where the content shown comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Source {
    File(String),
    /// Another open drawing, by its uid (its index changes as drawings close).
    Document(u64),
}

/// A folder's entries: sub-folders and drawings.
#[derive(Clone, Debug, Default)]
struct Entries {
    folders: Vec<PathBuf>,
    drawings: Vec<PathBuf>,
}

/// What the palette is looking at.
#[derive(Default)]
pub struct State {
    pub(crate) tab: Tab,
    /// The drawing file typed or picked.
    pub(crate) path: String,
    pub(crate) source: Option<Source>,
    /// ADCENTER's listing of the source.
    pub(crate) listing: Option<Value>,
    pub(crate) kind: usize,
    pub(crate) selected: BTreeSet<String>,
    /// The folder the tree starts at.
    root: Option<PathBuf>,
    /// Folders read so far (read when first opened in the tree).
    entries: BTreeMap<PathBuf, Entries>,
    /// Drawings looked at, newest first.
    pub(crate) history: Vec<String>,
    error: Option<String>,
}

impl State {
    /// The ADCENTER parameters naming the source, or `None` when it is gone.
    fn source_params(&self, app: &CadApp) -> Option<Value> {
        match self.source.as_ref()? {
            Source::File(p) => Some(json!({ "path": p })),
            Source::Document(uid) => app.session.docs.iter().position(|d| d.uid == *uid).map(|i| json!({ "document": i })),
        }
    }

    /// List `source` with ADCENTER; on success it becomes the source shown.
    pub(crate) fn load(&mut self, app: &mut CadApp, source: Source) {
        self.source = Some(source.clone());
        let Some(params) = self.source_params(app) else {
            self.error = Some(crate::i18n::t("That drawing is no longer open.").to_string());
            return;
        };
        match app.run("adcenter", params) {
            Ok(v) => {
                if let Source::File(p) = &source {
                    self.path.clone_from(p);
                    self.history.retain(|h| h != p);
                    self.history.insert(0, p.clone());
                    self.history.truncate(MAX_HISTORY);
                    if self.root.is_none() {
                        self.root = Path::new(p).parent().map(Path::to_path_buf);
                    }
                }
                self.listing = Some(v);
                self.selected.clear();
                self.error = None;
            }
            Err(e) => {
                self.listing = None;
                self.error = Some(e);
            }
        }
    }

    fn kind_id(&self) -> &'static str {
        KINDS.get(self.kind).map(|k| k.0).unwrap_or("blocks")
    }

    /// The names of the current kind in the listing, with their object counts.
    fn names(&self) -> Vec<(String, Option<u64>)> {
        let Some(l) = &self.listing else { return Vec::new() };
        let Some(items) = l.get(self.kind_id()).and_then(Value::as_array) else { return Vec::new() };
        items
            .iter()
            .filter_map(|v| match v {
                Value::String(s) => Some((s.clone(), None)),
                Value::Object(o) => o.get("name").and_then(Value::as_str).map(|n| (n.to_string(), o.get("objects").and_then(Value::as_u64))),
                _ => None,
            })
            .collect()
    }

    /// Copy the selected names into the drawing. Returns whether the command ran.
    fn add(&mut self, app: &mut CadApp, names: Vec<String>) -> bool {
        let Some(mut p) = self.source_params(app) else {
            self.error = Some(crate::i18n::t("That drawing is no longer open.").to_string());
            return false;
        };
        p["kind"] = json!(self.kind_id());
        p["names"] = json!(names);
        match app.run("adcenter", p) {
            Ok(v) => {
                if let Some(m) = v.get("message").and_then(Value::as_str) {
                    app.set_status(m.to_string());
                }
                self.error = None;
                true
            }
            Err(e) => {
                self.error = Some(e);
                false
            }
        }
    }

    /// The source's name, for the line above the content.
    fn source_name(&self, app: &CadApp) -> String {
        match &self.source {
            Some(Source::File(p)) => file_name(p).to_string(),
            Some(Source::Document(uid)) => app.session.docs.iter().find(|d| d.uid == *uid).map(|d| d.title.clone()).unwrap_or_default(),
            None => String::new(),
        }
    }
}

/// Whether DesignCenter lists `path` as a drawing (DWG, DXF or DWT).
pub(crate) fn is_drawing(path: &Path) -> bool {
    path.extension().is_some_and(|e| ["dwg", "dxf", "dwt"].iter().any(|d| e.eq_ignore_ascii_case(d)))
}

/// The folders and drawings in `dir`, sorted by name, hidden entries left out (desktop only).
fn read_folder(dir: &Path) -> Entries {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let Ok(rd) = std::fs::read_dir(dir) else { return Entries::default() };
        let mut out = Entries::default();
        for e in rd.flatten().take(20 * MAX_FOLDER) {
            let p = e.path();
            if e.file_name().to_string_lossy().starts_with('.') {
                continue;
            }
            if p.is_dir() {
                if out.folders.len() < MAX_FOLDER {
                    out.folders.push(p);
                }
            } else if is_drawing(&p) && out.drawings.len() < MAX_FOLDER {
                out.drawings.push(p);
            }
        }
        let by_name = |p: &PathBuf| p.file_name().map(|f| f.to_string_lossy().to_lowercase()).unwrap_or_default();
        out.folders.sort_by_key(by_name);
        out.drawings.sort_by_key(by_name);
        out
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = dir;
        Entries::default()
    }
}

fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

/// The folder the tree starts at when nothing was loaded: the drawing's folder, else home.
fn default_root(app: &CadApp) -> Option<PathBuf> {
    app.session
        .state()
        .ok()
        .and_then(|s| s.path.clone())
        .and_then(|p| Path::new(&p).parent().map(Path::to_path_buf))
        .or_else(|| std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from))
}

/// Open the palette (ADCENTER typed or chosen without parameters).
pub(crate) fn open(app: &mut CadApp) -> Result<Value, String> {
    crate::docking::open_on_demand(app, crate::docking::Panel::DesignCenter, 340.0)
}

/// One folder of the tree and, when open, what is in it.
fn folder_tree(ui: &mut egui::Ui, st: &mut State, dir: &Path, depth: usize, load: &mut Option<Source>) {
    if depth > MAX_DEPTH {
        return;
    }
    if !st.entries.contains_key(dir) {
        let read = read_folder(dir);
        st.entries.insert(dir.to_path_buf(), read);
    }
    let Some(e) = st.entries.get(dir).cloned() else { return };
    for f in &e.folders {
        let label = f.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        egui::CollapsingHeader::new(label).id_salt(("adc-dir", f)).show(ui, |ui| {
            folder_tree(ui, st, f, depth + 1, load);
        });
    }
    let current = match &st.source {
        Some(Source::File(p)) => Some(p.clone()),
        _ => None,
    };
    for d in &e.drawings {
        let p = d.to_string_lossy().into_owned();
        let name = d.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if ui.selectable_label(current.as_deref() == Some(p.as_str()), name).clicked() {
            *load = Some(Source::File(p));
        }
    }
    if e.folders.is_empty() && e.drawings.is_empty() {
        ui.label(egui::RichText::new(crate::tl!("No drawings here.")).color(Tokens::get().text_dim));
    }
}

/// The palette's body.
pub fn show(app: &mut CadApp, ui: &mut egui::Ui) {
    let t = Tokens::get();
    let mut st = std::mem::take(&mut app.side_palettes.design_center);
    if st.root.is_none() {
        st.root = default_root(app);
    }
    let mut load: Option<Source> = None;
    let mut insert: Option<String> = None;
    let mut add = false;
    let mut make_palette = false;
    ui.add_space(6.0);
    ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
    ui.horizontal(|ui| {
        ui.add_space(6.0);
        if ui.button(crate::tl!("Open...")).clicked() {
            match app.services.pick_file.as_ref() {
                Some(pick) => load = pick("Drawings (DWG, DXF)", &["dwg", "dxf", "dwt"]).map(Source::File),
                None => st.error = Some(crate::i18n::t("Type the drawing's path, then press Enter.").to_string()),
            }
        }
        let field = egui::TextEdit::singleline(&mut st.path).hint_text(crate::tl!("Drawing file")).desired_width(ui.available_width() - 8.0);
        let r = ui.add(field);
        if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !st.path.trim().is_empty() {
            load = Some(Source::File(st.path.trim().to_string()));
        }
    });
    ui.horizontal(|ui| {
        ui.add_space(6.0);
        ui.selectable_value(&mut st.tab, Tab::Folders, crate::tl!("Folders"));
        ui.selectable_value(&mut st.tab, Tab::OpenDrawings, crate::tl!("Open Drawings"));
        ui.selectable_value(&mut st.tab, Tab::History, crate::tl!("History"));
    });
    if let Some(e) = &st.error {
        ui.horizontal(|ui| {
            ui.add_space(6.0);
            ui.colored_label(t.warn, e);
        });
    }
    // The tab's list: the folder tree, the open drawings or the history.
    egui::Frame::NONE.inner_margin(egui::Margin::symmetric(6, 0)).show(ui, |ui| match st.tab {
        Tab::Folders => {
            if cfg!(target_arch = "wasm32") {
                ui.label(egui::RichText::new(crate::tl!("Folders can't be browsed in the web build.")).color(t.text_dim));
                return;
            }
            let Some(root) = st.root.clone() else {
                ui.label(egui::RichText::new(crate::tl!("Open a drawing to see its blocks, layers and styles.")).color(t.text_dim));
                return;
            };
            ui.horizontal(|ui| {
                if ui.small_button("\u{2191}").on_hover_text(crate::tl!("Up one level")).clicked()
                    && let Some(up) = root.parent()
                {
                    st.root = Some(up.to_path_buf());
                }
                if ui.small_button("\u{27F3}").on_hover_text(crate::tl!("Refresh")).clicked() {
                    st.entries.clear();
                }
                ui.label(egui::RichText::new(root.to_string_lossy()).color(t.text_dim).small());
            });
            egui::ScrollArea::vertical().id_salt("adc-tree").max_height(180.0).auto_shrink([false, true]).show(ui, |ui| {
                folder_tree(ui, &mut st, &root, 0, &mut load);
            });
        }
        Tab::OpenDrawings => {
            let active = app.session.active;
            let others: Vec<(u64, String)> =
                app.session.docs.iter().enumerate().filter(|(i, _)| *i != active).map(|(_, d)| (d.uid, d.title.clone())).collect();
            if others.is_empty() {
                ui.label(egui::RichText::new(crate::tl!("No other drawing is open.")).color(t.text_dim));
            }
            egui::ScrollArea::vertical().id_salt("adc-open").max_height(180.0).show(ui, |ui| {
                for (uid, title) in others {
                    if ui.selectable_label(st.source == Some(Source::Document(uid)), title).clicked() {
                        load = Some(Source::Document(uid));
                    }
                }
            });
        }
        Tab::History => {
            if st.history.is_empty() {
                ui.label(egui::RichText::new(crate::tl!("The drawings you look at appear here.")).color(t.text_dim));
            }
            egui::ScrollArea::vertical().id_salt("adc-history").max_height(180.0).show(ui, |ui| {
                for h in st.history.clone() {
                    let on = st.source == Some(Source::File(h.clone()));
                    if ui.selectable_label(on, file_name(&h)).on_hover_text(&h).clicked() {
                        load = Some(Source::File(h));
                    }
                }
            });
        }
    });
    ui.separator();
    if st.listing.is_some() {
        ui.horizontal(|ui| {
            ui.add_space(6.0);
            let current = KINDS.get(st.kind).map(|k| k.1).unwrap_or("Blocks");
            craft_ui::ComboBox::from_id_salt("adc-kind").selected_text(crate::i18n::t(current)).show_ui(ui, |ui| {
                for (i, (_, label)) in KINDS.iter().enumerate() {
                    if ui.selectable_value(&mut st.kind, i, crate::i18n::t(label)).changed() {
                        st.selected.clear();
                    }
                }
            });
            ui.label(egui::RichText::new(st.source_name(app)).color(t.text_dim));
        });
        let names = st.names();
        let blocks = st.kind_id() == "blocks";
        ui.horizontal(|ui| {
            ui.add_space(6.0);
            let some = !st.selected.is_empty();
            if ui.add_enabled(some, egui::Button::new(crate::tl!("Add to Drawing"))).clicked() {
                add = true;
            }
            if blocks {
                if ui.add_enabled(st.selected.len() == 1, egui::Button::new(crate::tl!("Insert"))).clicked() {
                    insert = st.selected.iter().next().cloned();
                }
                let file = matches!(st.source, Some(Source::File(_)));
                if ui.add_enabled(file && !names.is_empty(), egui::Button::new(crate::tl!("Create Tool Palette"))).clicked() {
                    make_palette = true;
                }
            }
        });
        egui::ScrollArea::vertical().id_salt("adc-items").auto_shrink([false, false]).show(ui, |ui| {
            if names.is_empty() {
                ui.label(egui::RichText::new(crate::tl!("Nothing of this kind in the file.")).color(t.text_dim));
            }
            for (name, objects) in &names {
                let on = st.selected.contains(name);
                let text = match objects {
                    Some(n) => format!("{name}  ({n})"),
                    None => name.clone(),
                };
                let r = ui.selectable_label(on, text);
                if r.clicked() {
                    let multi = ui.input(|i| i.modifiers.command || i.modifiers.shift);
                    if !multi {
                        st.selected.clear();
                    }
                    if on && multi {
                        st.selected.remove(name);
                    } else {
                        st.selected.insert(name.clone());
                    }
                }
                if r.double_clicked() {
                    if blocks {
                        insert = Some(name.clone());
                    } else {
                        // Double-click adds the item, as dragging it into the drawing does in AutoCAD.
                        st.selected = BTreeSet::from([name.clone()]);
                        add = true;
                    }
                }
            }
        });
    } else {
        ui.horizontal(|ui| {
            ui.add_space(6.0);
            ui.label(egui::RichText::new(crate::tl!("Open a drawing to see its blocks, layers and styles.")).color(t.text_dim));
        });
    }
    if let Some(src) = load {
        st.load(app, src);
    }
    if add {
        let names: Vec<String> = st.selected.iter().cloned().collect();
        st.add(app, names);
    }
    if let Some(name) = insert
        && st.add(app, vec![name.clone()])
    {
        // -INSERT asks for the insertion point at the command line.
        app.cmdline("-insert");
        if let Err(e) = app.session.input(draftcraft_engine::Input::Text(name)) {
            st.error = Some(e.to_string());
        }
    }
    if make_palette && let Some(Source::File(path)) = st.source.clone() {
        let blocks: Vec<String> = st.names().into_iter().map(|(n, _)| n).collect();
        let name = file_name(&path).rsplit_once('.').map(|(s, _)| s.to_string()).unwrap_or_else(|| file_name(&path).to_string());
        let r = app.run("ui.toolpalettes", json!({ "operation": "newPalette", "palette": name, "blocks": blocks, "file": path }));
        match r {
            Ok(_) => {
                let _ = super::toolpalettes::open(app);
            }
            Err(e) => st.error = Some(e),
        }
    }
    app.side_palettes.design_center = st;
}

#[cfg(test)]
mod tests {
    use draftcraft_engine::Session;

    use super::*;
    use crate::Services;

    #[test]
    fn drawings_are_dwg_dxf_and_dwt() {
        assert!(is_drawing(Path::new("/a/b.DWG")) && is_drawing(Path::new("c.dxf")) && is_drawing(Path::new("t.dwt")));
        assert!(!is_drawing(Path::new("x.pdf")) && !is_drawing(Path::new("noext")));
    }

    #[test]
    fn a_folder_lists_its_subfolders_and_drawings_only() {
        let dir = std::env::temp_dir().join(format!("draftcraft-adc-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("Sub")).unwrap();
        std::fs::create_dir_all(dir.join(".hidden")).unwrap();
        for f in ["b.dwg", "a.dxf", "t.dwt", "notes.txt"] {
            std::fs::write(dir.join(f), b"").unwrap();
        }
        let e = read_folder(&dir);
        let names = |v: &[PathBuf]| v.iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect::<Vec<_>>();
        assert_eq!(names(&e.folders), ["Sub"]);
        assert_eq!(names(&e.drawings), ["a.dxf", "b.dwg", "t.dwt"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn another_open_drawing_is_listed_and_its_blocks_copied() {
        let mut app = CadApp::new(Session::new(), Services::default());
        let c = app.session.execute("circle", &json!({"center": [0, 0], "radius": 1})).unwrap();
        app.session.execute("block", &json!({"name": "Peg", "base": [0, 0], "handles": [c["handle"]]})).unwrap();
        let uid = app.session.state().unwrap().uid;
        app.session.new_drawing(true);
        let mut st = State::default();
        st.load(&mut app, Source::Document(uid));
        assert!(st.error.is_none(), "{:?}", st.error);
        assert!(st.names().iter().any(|(n, _)| n == "Peg"));
        assert!(st.history.is_empty(), "open drawings don't go in the history");
        assert!(st.add(&mut app, vec!["Peg".into()]));
        assert!(app.session.doc().unwrap().block("Peg").is_some());
    }
}
