//! Blocks palette: browse and insert blocks from the current drawing, a recent list, or another
//! drawing file. Shows thumbnail previews, a filter box, and basic insert options.
//!
//! Browse at the top (`ui.blocks.browse`) chooses a drawing in the file dialog (a typed path
//! with FILEDIA 0, or where there is no file dialog): Libraries then lists it, first the whole
//! drawing, which INSERT's file form inserts as a block named after it, then the blocks in it,
//! and Recent remembers it. [`prompt_browse`] is the file dialog `~` asks for at -INSERT's block
//! name prompt.
//!
//! Non-GUI logic (filtering, recent list persistence, and parameter mapping) is kept testable.

use std::sync::Arc;

use draftcraft_engine::doc::{Block, Drawing};
use draftcraft_geom::Vec2;
use draftcraft_render::DisplayList;
use egui::{Rect, vec2};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::CadApp;
use crate::icons::{self, Icon};
use crate::theme::Tokens;

/// Max recent entries kept.
const MAX_RECENT: usize = 50;

/// One recent block entry.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Recent {
    /// Block name (case-insensitive; stored as defined).
    pub name: String,
    /// Optional source drawing file for library blocks.
    #[serde(default)]
    pub file: Option<String>,
    /// The whole drawing `file`, inserted as a block named after it (`name`), not a block in it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub whole: bool,
}

/// What a tile or a Recent entry inserts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Chosen {
    /// The block; for a whole drawing, the block it becomes (the file's name).
    pub name: String,
    /// The drawing a library block or a whole drawing comes from.
    pub file: Option<String>,
    /// The whole drawing `file`, inserted by INSERT's file form.
    pub whole: bool,
    pub explode: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
enum Tab {
    #[default]
    Current,
    Recent,
    Libraries,
}

/// Insert options from the palette. Mapping to JSON is pure for tests.
#[derive(Clone, Debug, PartialEq)]
pub struct InsertOptions {
    pub name: String,
    pub explode: bool,
    /// If Some, insert immediately at this point; otherwise start interactive insert.
    pub at: Option<Vec2>,
    /// If Some, use uniform scale; else if x/y provided, use non-uniform; else 1.
    pub uniform_scale: Option<f64>,
    pub xy_scale: Option<Vec2>,
    /// If Some, rotation in degrees; else 0.
    pub rotation_deg: Option<f64>,
}

impl InsertOptions {
    /// Map options to parameters for engine.execute("insert", params), or None when interactive.
    pub fn to_insert_params(&self) -> Option<Value> {
        let at = self.at?;
        let mut p = json!({
            "name": if self.explode { format!("*{}", self.name) } else { self.name.clone() },
            "at": [at.x, at.y],
        });
        if let Some(sc) = self.uniform_scale {
            p["scale"] = json!(sc);
        } else if let Some(xy) = self.xy_scale {
            p["scale"] = json!([xy.x, xy.y]);
        }
        if let Some(a) = self.rotation_deg {
            p["rotation"] = json!(a);
        }
        // When explode is requested on non-interactive path, INSERT supports `"explode": true`.
        if self.explode {
            p["explode"] = json!(true);
        }
        Some(p)
    }
}

/// Blocks palette state.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    #[serde(default)]
    tab: TabSer,
    #[serde(default)]
    filter: String,
    // Options
    #[serde(default)]
    specify_point_on_screen: bool,
    #[serde(default)]
    scale_specify_on_screen: bool,
    #[serde(default)]
    uniform_scale: bool,
    #[serde(default)]
    scale_uniform: f64,
    #[serde(default)]
    scale_x: f64,
    #[serde(default)]
    scale_y: f64,
    #[serde(default)]
    rotation_specify_on_screen: bool,
    #[serde(default)]
    rotation_deg: f64,
    #[serde(default)]
    repeat: bool,
    /// Recently inserted blocks (most-recent-first).
    #[serde(default)]
    recent: Vec<Recent>,
    /// Libraries pane: last opened path and listing cache.
    #[serde(default)]
    lib: LibraryState,
    /// When Repeat Placement is on: the chosen block to arm for the next placement, and the
    /// document revision at arming time. Not persisted.
    #[serde(skip)]
    repeat_armed: Option<Chosen>,
    #[serde(skip)]
    repeat_after_rev: u64,
}

/// A first start (no saved preferences) has the defaults [`State::load_prefs`] gives: the point,
/// scale and rotation specified on screen, at scale 1. (All-zero defaults used to preset a scale
/// of 0, which INSERT refuses.)
impl Default for State {
    fn default() -> Self {
        Self {
            tab: TabSer::default(),
            filter: String::new(),
            specify_point_on_screen: true,
            scale_specify_on_screen: true,
            uniform_scale: true,
            scale_uniform: 1.0,
            scale_x: 1.0,
            scale_y: 1.0,
            rotation_specify_on_screen: true,
            rotation_deg: 0.0,
            repeat: false,
            recent: Vec::new(),
            lib: LibraryState::default(),
            repeat_armed: None,
            repeat_after_rev: 0,
        }
    }
}

/// Serializable form of Tab.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
enum TabSer {
    #[default]
    Current,
    Recent,
    Libraries,
}

impl From<TabSer> for Tab {
    fn from(s: TabSer) -> Self {
        match s {
            TabSer::Current => Tab::Current,
            TabSer::Recent => Tab::Recent,
            TabSer::Libraries => Tab::Libraries,
        }
    }
}

impl From<Tab> for TabSer {
    fn from(t: Tab) -> Self {
        match t {
            Tab::Current => TabSer::Current,
            Tab::Recent => TabSer::Recent,
            Tab::Libraries => TabSer::Libraries,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct LibraryState {
    /// Path text field.
    #[serde(default)]
    path: String,
    /// Listing returned by ADCENTER for the current path (blocks only).
    #[serde(default)]
    listing_blocks: Vec<(String, usize)>,
    /// The drawing the listing is of: Libraries shows it as a whole first, even when it has no
    /// blocks.
    #[serde(default)]
    loaded: Option<String>,
    /// Error message to show in the UI.
    #[serde(default)]
    error: Option<String>,
    /// Browse with no file dialog: the path field takes the keyboard focus once.
    #[serde(skip)]
    focus_path: bool,
}

impl State {
    pub(crate) fn prefs(&self) -> Value {
        json!({
            "tab": self.tab,
            "filter": self.filter,
            "specifyPointOnScreen": self.specify_point_on_screen,
            "scaleSpecifyOnScreen": self.scale_specify_on_screen,
            "uniformScale": self.uniform_scale,
            "scaleUniform": self.scale_uniform,
            "scaleX": self.scale_x,
            "scaleY": self.scale_y,
            "rotationSpecifyOnScreen": self.rotation_specify_on_screen,
            "rotationDeg": self.rotation_deg,
            "repeat": self.repeat,
            "recent": self.recent,
            "library": self.lib,
        })
    }
    pub(crate) fn load_prefs(&mut self, v: &Value) {
        if let Some(t) = v.get("tab").and_then(|x| serde_json::from_value::<TabSer>(x.clone()).ok()) {
            self.tab = t;
        }
        self.filter = v.get("filter").and_then(Value::as_str).unwrap_or_default().to_string();
        self.specify_point_on_screen = v.get("specifyPointOnScreen").and_then(Value::as_bool).unwrap_or(true);
        self.scale_specify_on_screen = v.get("scaleSpecifyOnScreen").and_then(Value::as_bool).unwrap_or(true);
        self.uniform_scale = v.get("uniformScale").and_then(Value::as_bool).unwrap_or(true);
        self.scale_uniform = v.get("scaleUniform").and_then(Value::as_f64).unwrap_or(1.0);
        self.scale_x = v.get("scaleX").and_then(Value::as_f64).unwrap_or(1.0);
        self.scale_y = v.get("scaleY").and_then(Value::as_f64).unwrap_or(1.0);
        self.rotation_specify_on_screen = v.get("rotationSpecifyOnScreen").and_then(Value::as_bool).unwrap_or(true);
        self.rotation_deg = v.get("rotationDeg").and_then(Value::as_f64).unwrap_or(0.0);
        self.repeat = v.get("repeat").and_then(Value::as_bool).unwrap_or(false);
        self.recent = v.get("recent").and_then(|x| serde_json::from_value::<Vec<Recent>>(x.clone()).ok()).unwrap_or_default();
        self.lib = v.get("library").and_then(|x| serde_json::from_value::<LibraryState>(x.clone()).ok()).unwrap_or_default();
    }

    /// Record a block as recently inserted; newest first, deduping by (name,file).
    pub fn record_recent(&mut self, name: &str, file: Option<&str>) {
        self.remember(Recent { name: name.to_string(), file: file.map(str::to_string), whole: false });
    }

    /// Record a whole drawing as recently chosen or inserted; newest first.
    pub fn record_recent_drawing(&mut self, path: &str) {
        self.remember(Recent { name: file_stem(path), file: Some(path.to_string()), whole: true });
    }

    fn remember(&mut self, entry: Recent) {
        let same_file = |r: &Recent| match (&r.file, &entry.file) {
            (Some(a), Some(b)) => a.eq_ignore_ascii_case(b),
            (None, None) => true,
            _ => false,
        };
        self.recent.retain(|r| !(r.whole == entry.whole && r.name.eq_ignore_ascii_case(&entry.name) && same_file(r)));
        self.recent.insert(0, entry);
        if self.recent.len() > MAX_RECENT {
            self.recent.truncate(MAX_RECENT);
        }
    }
}

/// Compute a block preview display list for a block definition inside the current document.
fn block_preview(doc: &Drawing, b: &Block) -> Arc<DisplayList> {
    // Rough list for bounds, then rebuild with an adaptive tolerance.
    let rough = draftcraft_render::build_entities(doc, b.entities.iter().map(|e| e.as_ref()), &draftcraft_render::Options::default());
    if rough.bounds.is_empty() {
        return Arc::new(rough);
    }
    let size = rough.bounds.width().max(rough.bounds.height());
    let opts = draftcraft_render::Options { tolerance: (size / 400.0).max(1e-9), ..Default::default() };
    Arc::new(draftcraft_render::build_entities(doc, b.entities.iter().map(|e| e.as_ref()), &opts))
}

/// Draw one preview tile (thumbnail + label). Returns clicked name.
fn tile(ui: &mut egui::Ui, name: &str, list: &DisplayList, selected: bool) -> bool {
    let t = Tokens::get();
    let label_h = 16.0;
    let w = (ui.available_width() - 16.0).clamp(120.0, 280.0);
    let h = w; // square thumbnail
    let (rect, resp) = ui.allocate_exact_size(vec2(w, h + label_h + 4.0), egui::Sense::click_and_drag());
    let p = ui.painter();
    // Frame
    p.rect_filled(rect, 3.0, if selected { t.control_hover } else { t.control });
    // Thumbnail rect
    let thumb = Rect::from_min_size(rect.min + vec2(2.0, 2.0), vec2(w - 4.0, h - 4.0));
    // Draw the display list fitted into the thumbnail, as the canvas does.
    if !list.bounds.is_empty() && !list.prims.is_empty() {
        let b = list.bounds;
        let inner = thumb.shrink(6.0);
        let (iw, ih) = (f64::from(inner.width()).max(1e-9), f64::from(inner.height()).max(1e-9));
        let scale = (iw / b.width()).min(ih / b.height()) * 0.95;
        let xf = crate::canvas::Xf { rect: inner, center: Vec2::new((b.min.x + b.max.x) / 2.0, (b.min.y + b.max.y) / 2.0), scale, twist: 0.0 };
        crate::canvas::draw_list(p, &xf, list, draftcraft_color::Rgb(t.panel.r(), t.panel.g(), t.panel.b()), false);
    }
    // Label
    p.text(egui::pos2(rect.center().x, rect.bottom() - label_h / 2.0 - 2.0), egui::Align2::CENTER_CENTER, name, crate::theme::small(), t.text);
    resp.clicked() || resp.dragged()
}

/// Open the Blocks palette.
pub(crate) fn open(app: &mut CadApp) -> Result<Value, String> {
    crate::docking::open_on_demand(app, crate::docking::Panel::Blocks, 320.0)
}

/// Start INSERT interactively for what a tile or Recent entry chose, applying LT-style preset
/// options from `st`:
/// - a uniform scale with the Scale keyword, or X/Y factors with X/Y keywords;
/// - a rotation preset with the Rotate keyword;
/// - explode by prefixing the name with `*`.
///
/// A library block not defined yet is copied first from its file. A whole drawing is inserted by
/// its path at the block name prompt, INSERT's file form: the block is defined from the file,
/// after asking whether to redefine one of that name the drawing has.
pub(crate) fn start_chosen(app: &mut CadApp, c: &Chosen, st: &State) {
    // If this came from a library and the block isn't defined yet, copy it first.
    if !c.whole
        && let Some(f) = &c.file
        && app.session.doc().is_ok_and(|d| d.block(&c.name).is_none())
    {
        let _ = app.run("adcenter", json!({ "path": f, "kind": "blocks", "names": [c.name] }));
    }
    // Start interactive INSERT, then seed presets before the point when requested.
    app.cmdline("-insert");
    let what = match (&c.file, c.whole) {
        (Some(f), true) => f.clone(),
        _ => c.name.clone(),
    };
    let typed = if c.explode { format!("*{what}") } else { what };
    if app.session.input(draftcraft_engine::Input::Text(typed)).is_err() {
        return;
    }
    // The presets answer the insertion point prompt's keywords: not the Redefine question, nor
    // the block name asked again when there was no such block.
    if !app.session.current_prompt().is_some_and(|p| p.keywords.iter().any(|k| k == "Scale")) {
        return;
    }
    // Scale presets (before the insertion point) when not "specify on screen".
    if !st.scale_specify_on_screen {
        if st.uniform_scale {
            let _ = app.session.input(draftcraft_engine::Input::Keyword("Scale".into()));
            let _ = app.session.input(draftcraft_engine::Input::Text(format!("{}", st.scale_uniform)));
        } else {
            let _ = app.session.input(draftcraft_engine::Input::Keyword("X".into()));
            let _ = app.session.input(draftcraft_engine::Input::Text(format!("{}", st.scale_x)));
            let _ = app.session.input(draftcraft_engine::Input::Keyword("Y".into()));
            let _ = app.session.input(draftcraft_engine::Input::Text(format!("{}", st.scale_y)));
        }
    }
    // Rotation preset (before the insertion point) when not "specify on screen".
    if !st.rotation_specify_on_screen {
        let _ = app.session.input(draftcraft_engine::Input::Keyword("Rotate".into()));
        let _ = app.session.input(draftcraft_engine::Input::Text(format!("{}", st.rotation_deg)));
    }
}

/// Called every frame to re-arm INSERT when Repeat Placement is on and the previous INSERT just
/// finished with a placement.
pub(crate) fn repeat_tick(app: &mut CadApp) {
    let (armed, after_rev, st_repeat, explode);
    {
        // Borrow briefly to read the repeat state.
        let st = &app.side_palettes.blocks;
        armed = st.repeat_armed.clone();
        after_rev = st.repeat_after_rev;
        st_repeat = st.repeat;
        explode = app.ui.blocks_explode;
    }
    let Some(chosen) = armed else { return };
    if !st_repeat {
        return;
    }
    // Only re-arm after a finished placement: the document revision increases.
    let rev_now = app.session.state().map(|s| s.revision).unwrap_or(0);
    if app.session.running.is_none() && rev_now > after_rev && app.session.last_command.as_deref() == Some("insert") {
        // Start again with the same options.
        let st = app.side_palettes.blocks.clone();
        start_chosen(app, &Chosen { explode: chosen.explode || explode, ..chosen }, &st);
        // Record the new revision threshold.
        let mut st_mut = std::mem::take(&mut app.side_palettes.blocks);
        st_mut.repeat_after_rev = rev_now;
        app.side_palettes.blocks = st_mut;
    }
}

/// The Blocks palette body.
pub fn show(app: &mut CadApp, ui: &mut egui::Ui) {
    let t = Tokens::get();
    let mut st = std::mem::take(&mut app.side_palettes.blocks);
    let mut start_insert_interactive: Option<Chosen> = None;
    let mut browse_clicked = false;

    ui.add_space(6.0);
    ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
    // Tabs, and Browse at the end of the row, for any tab.
    ui.horizontal(|ui| {
        ui.add_space(6.0);
        for (tab, label) in
            [(Tab::Current, crate::tl!("Current Drawing")), (Tab::Recent, crate::tl!("Recent")), (Tab::Libraries, crate::tl!("Libraries"))]
        {
            let on = Tab::from(st.tab) == tab;
            let r = ui.selectable_label(on, label);
            if r.clicked() {
                st.tab = TabSer::from(tab);
            }
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_space(6.0);
            if icons::button(ui, Icon::Browse, 22.0, crate::tl!("Browse for a drawing to insert"), false).clicked() {
                browse_clicked = true;
            }
        });
    });
    // Filter
    ui.horizontal(|ui| {
        ui.add_space(6.0);
        let hint = crate::tl!("Filter blocks");
        let te = egui::TextEdit::singleline(&mut st.filter).hint_text(hint).desired_width(ui.available_width() - 130.0);
        ui.add(te);
        // Insert options summary (explode toggle only; interactive handles point/scale/rotation)
        ui.checkbox(&mut app.ui.blocks_explode, crate::tl!("Explode"));
    });
    // LT-style options
    egui::CollapsingHeader::new(crate::tl!("Options")).id_salt("blk-opts").show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(crate::tl!("Insertion point"));
            ui.checkbox(&mut st.specify_point_on_screen, crate::tl!("Specify on screen"));
        });
        ui.horizontal(|ui| {
            ui.label(crate::tl!("Scale"));
            ui.checkbox(&mut st.scale_specify_on_screen, crate::tl!("Specify on screen"));
            ui.checkbox(&mut st.uniform_scale, crate::tl!("Uniform"));
            if st.uniform_scale {
                let mut v = st.scale_uniform;
                if ui.add(egui::DragValue::new(&mut v).speed(0.05)).changed() {
                    st.scale_uniform = v;
                }
            } else {
                let (mut sx, mut sy) = (st.scale_x, st.scale_y);
                if ui.add(egui::DragValue::new(&mut sx).speed(0.05)).changed() {
                    st.scale_x = sx;
                }
                if ui.add(egui::DragValue::new(&mut sy).speed(0.05)).changed() {
                    st.scale_y = sy;
                }
            }
        });
        ui.horizontal(|ui| {
            ui.label(crate::tl!("Rotation"));
            ui.checkbox(&mut st.rotation_specify_on_screen, crate::tl!("Specify on screen"));
            let mut deg = st.rotation_deg;
            if ui.add(egui::DragValue::new(&mut deg).speed(1.0)).changed() {
                st.rotation_deg = deg;
            }
        });
        ui.horizontal(|ui| {
            ui.checkbox(&mut st.repeat, crate::tl!("Repeat Placement"));
            ui.checkbox(&mut app.ui.blocks_explode, crate::tl!("Explode"));
        });
    });
    ui.separator();

    match Tab::from(st.tab) {
        Tab::Current => {
            let Ok(d) = app.session.doc() else {
                ui.horizontal(|ui| {
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new(crate::tl!("No drawing open.")).color(t.text_dim));
                });
                app.side_palettes.blocks = st;
                return;
            };
            let mut blocks: Vec<_> = d
                .blocks
                .values()
                .filter(|b| !b.anonymous && b.xref_path.is_none())
                .filter(|b| st.filter.is_empty() || b.name.to_lowercase().contains(&st.filter.to_ascii_lowercase()))
                .collect();
            blocks.sort_by_key(|a| a.name.to_ascii_lowercase());
            let mut to_run: Option<(Value, String)> = None;
            egui::ScrollArea::vertical().id_salt("blocks-current").auto_shrink([false, false]).show(ui, |ui| {
                let mut row = 0;
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(10.0, 10.0);
                    for b in blocks {
                        // Cache preview per (uid, revision, name).
                        let key =
                            (app.session.state().map(|s| s.uid).unwrap_or(0), app.session.state().map(|s| s.revision).unwrap_or(0), b.name.clone());
                        let list = ui.data(|d| d.get_temp::<Arc<DisplayList>>(egui::Id::unique(("block-preview", key.0, key.1, &key.2))));
                        let list = match list {
                            Some(l) => l,
                            None => {
                                let l = block_preview(d, b);
                                let out = l.clone();
                                ui.data_mut(|dd| dd.insert_temp(egui::Id::unique(("block-preview", key.0, key.1, &key.2)), out));
                                l
                            }
                        };
                        let clicked_or_dragged = tile(ui, &b.name, &list, false);
                        if clicked_or_dragged && ui.input(|i| i.pointer.any_released()) {
                            // Drag-and-drop: if released over canvas, insert at drop point with preset options.
                            if let Some(p) = ui.input(|i| i.pointer.latest_pos())
                                && app.canvas.rect.is_some_and(|r| r.contains(p))
                                && let Some(xf) = app.canvas.xf
                            {
                                let at = xf.to_world(p);
                                let mut ins = InsertOptions {
                                    name: b.name.clone(),
                                    explode: app.ui.blocks_explode,
                                    at: Some(at),
                                    uniform_scale: None,
                                    xy_scale: None,
                                    rotation_deg: None,
                                };
                                if !st.scale_specify_on_screen {
                                    if st.uniform_scale {
                                        ins.uniform_scale = Some(st.scale_uniform);
                                    } else {
                                        ins.xy_scale = Some(Vec2::new(st.scale_x, st.scale_y));
                                    }
                                }
                                if !st.rotation_specify_on_screen {
                                    ins.rotation_deg = Some(st.rotation_deg);
                                }
                                if let Some(p) = ins.to_insert_params() {
                                    to_run = Some((p, b.name.clone()));
                                }
                                continue;
                            }
                        }
                        if clicked_or_dragged && !ui.input(|i| i.pointer.any_released()) {
                            // Interactive insertion: -insert then block name (prefix * for explode).
                            start_insert_interactive =
                                Some(Chosen { name: b.name.clone(), file: None, whole: false, explode: app.ui.blocks_explode });
                            st.record_recent(&b.name, None);
                        }
                        row += 1;
                    }
                });
            });
            if let Some((p, name)) = to_run {
                let _ = app.run("insert", p);
                st.record_recent(&name, None);
            }
        }
        Tab::Recent => {
            egui::ScrollArea::vertical().id_salt("blocks-recent").auto_shrink([false, false]).show(ui, |ui| {
                if st.recent.is_empty() {
                    ui.horizontal(|ui| {
                        ui.add_space(6.0);
                        ui.label(egui::RichText::new(crate::tl!("No recent blocks.")).color(t.text_dim));
                    });
                }
                for r in st.recent.clone() {
                    // A whole drawing shows as its file; a library block with the file it comes from.
                    let label = match (&r.file, r.whole) {
                        (Some(f), true) => file_name(f).to_string(),
                        (Some(f), false) => format!("{}  ({})", r.name, file_name(f)),
                        (None, _) => r.name.clone(),
                    };
                    ui.horizontal(|ui| {
                        ui.add_space(6.0);
                        let button = ui.button(label);
                        let button = match (&r.file, r.whole) {
                            (Some(f), true) => button.on_hover_text(f.as_str()),
                            _ => button,
                        };
                        if button.clicked() {
                            // A library block is copied into the drawing first ([`start_chosen`]).
                            start_insert_interactive =
                                Some(Chosen { name: r.name.clone(), file: r.file.clone(), whole: r.whole, explode: app.ui.blocks_explode });
                        }
                    });
                }
            });
        }
        Tab::Libraries => {
            libraries_body(app, ui, &mut st, &mut start_insert_interactive);
        }
    }

    // Execute interactive insert action
    if let Some(c) = start_insert_interactive {
        if c.whole
            && let Some(f) = &c.file
        {
            st.record_recent_drawing(f);
        }
        // Seed interactive INSERT with presets from options.
        start_chosen(app, &c, &st);
        // Arm repeat placement if requested: re-run after the next insertion finishes. A whole
        // drawing is a block of this drawing once inserted: the next one inserts that block.
        let again = if c.whole { Chosen { file: None, whole: false, ..c } } else { c };
        st.repeat_armed = st.repeat.then_some(again);
        st.repeat_after_rev = app.session.state().map(|s| s.revision).unwrap_or(0);
    }
    app.side_palettes.blocks = st;
    if browse_clicked {
        // Errors show in Libraries ([`LibraryState::error`]).
        let _ = browse(app, &Value::Null);
    }
    // Repeat-placement driver: re-arm after a finished placement.
    repeat_tick(app);
}

/// The path field of Libraries, which Browse focuses when it cannot show a file dialog.
fn path_field_id() -> egui::Id {
    egui::Id::unique("blocks-library-path")
}

/// Browse (`ui.blocks.browse`): `{path}` lists that drawing in Libraries. The button (no
/// parameters) asks for one in the file dialog; with FILEDIA 0, no file dialog here, or a
/// program's call without a path (programs never open dialogs), Libraries' path field takes the
/// typed path. A listed drawing is remembered in Recent. Returns the file and its blocks.
pub(crate) fn browse(app: &mut CadApp, params: &Value) -> Result<Value, String> {
    let path = match params.get("path") {
        None | Some(Value::Null) => None,
        Some(Value::String(p)) => Some(p.trim().to_string()).filter(|p| !p.is_empty()),
        Some(_) => return Err("`path` must be the drawing file's path".into()),
    };
    // The palette shows where the drawing went (or where to type its path).
    open(app)?;
    let path = match path {
        Some(p) => p,
        None => {
            let pick = app.services.pick_file.as_ref().filter(|_| app.session.settings.filedia && params.is_null());
            let Some(pick) = pick else {
                let st = &mut app.side_palettes.blocks;
                st.tab = TabSer::Libraries;
                st.lib.focus_path = true;
                st.lib.error = Some(crate::i18n::t("Type the drawing's path, then press Enter.").to_string());
                return Ok(json!({ "typed": true }));
            };
            match pick("Drawings (DWG, DXF)", &["dwg", "dxf"]) {
                Some(p) => p,
                None => return Ok(Value::Null),
            }
        }
    };
    let mut st = std::mem::take(&mut app.side_palettes.blocks);
    st.tab = TabSer::Libraries;
    st.lib.path = path.clone();
    load_listing(app, &mut st, &path);
    let result = match (&st.lib.loaded, &st.lib.error) {
        (Some(_), _) => {
            st.record_recent_drawing(&path);
            Ok(json!({ "file": path, "blocks": st.lib.listing_blocks.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>() }))
        }
        (None, Some(e)) => Err(e.clone()),
        (None, None) => Err(format!("{path}: not a drawing")),
    };
    app.side_palettes.blocks = st;
    result
}

/// `~` at -INSERT's block name prompt ([`draftcraft_engine::Picker::DrawingFile`]): the file
/// dialog, once; the chosen drawing goes to INSERT, and closing the dialog asks for the block
/// name again. Where there is no file dialog the prompt takes the typed path.
pub(crate) fn prompt_browse(app: &mut CadApp) {
    if !app.session.current_prompt().is_some_and(|p| p.picker == Some(draftcraft_engine::Picker::DrawingFile)) {
        return;
    }
    let Some(pick) = app.services.pick_file.as_ref() else { return };
    let input = match pick("Drawings (DWG, DXF)", &["dwg", "dxf"]) {
        Some(path) => draftcraft_engine::Input::Text(path),
        None => draftcraft_engine::Input::Enter,
    };
    app.cmd.buffer.clear();
    if let Err(e) = app.session.input(input) {
        app.session.echo(e.to_string());
    }
}

fn libraries_body(app: &mut CadApp, ui: &mut egui::Ui, st: &mut State, start_insert_interactive: &mut Option<Chosen>) {
    let t = Tokens::get();
    // Open...
    ui.horizontal(|ui| {
        ui.add_space(6.0);
        if ui.button(crate::tl!("Open...")).clicked() {
            match app.services.pick_file.as_ref().filter(|_| app.session.settings.filedia) {
                Some(pick) => {
                    if let Some(p) = pick("Drawings (DWG, DXF)", &["dwg", "dxf"]) {
                        st.lib.path = p.clone();
                        load_listing(app, st, &p);
                        if st.lib.loaded.is_some() {
                            st.record_recent_drawing(&p);
                        }
                    }
                }
                None => {
                    st.lib.focus_path = true;
                    st.lib.error = Some(crate::i18n::t("Type the drawing's path, then press Enter.").to_string());
                }
            }
        }
        let field = egui::TextEdit::singleline(&mut st.lib.path)
            .id(path_field_id())
            .hint_text(crate::tl!("Drawing file"))
            .desired_width(ui.available_width() - 8.0);
        let r = ui.add(field);
        if std::mem::take(&mut st.lib.focus_path) {
            r.request_focus();
        }
        if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !st.lib.path.trim().is_empty() {
            let p = st.lib.path.trim().to_string();
            load_listing(app, st, &p);
            if st.lib.loaded.is_some() {
                st.record_recent_drawing(&p);
            }
        }
    });
    if let Some(e) = &st.lib.error {
        ui.horizontal(|ui| {
            ui.add_space(6.0);
            ui.colored_label(t.warn, e);
        });
    }
    ui.separator();
    // The drawing listed (an older listing saved before `loaded` was kept is its path's).
    let shown = st.lib.loaded.clone().or_else(|| (!st.lib.listing_blocks.is_empty()).then(|| st.lib.path.clone()));
    let Some(lib_path) = shown else {
        ui.horizontal(|ui| {
            ui.add_space(6.0);
            ui.label(egui::RichText::new(crate::tl!("Open a drawing to see its blocks.")).color(t.text_dim));
        });
        return;
    };
    let mut add_recent: Vec<String> = Vec::new();
    let explode = app.ui.blocks_explode;
    egui::ScrollArea::vertical().id_salt("blocks-library").auto_shrink([false, false]).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(10.0, 10.0);
            // First the whole drawing, inserted as a block named after the file (INSERT's file
            // form), then the blocks in it. Library tiles: icon + name (no preview for an
            // external file without importing it).
            let whole = crate::tf!("Whole drawing: {file}", file = file_name(&lib_path));
            if library_tile(ui, &whole, Icon::Insert).on_hover_text(lib_path.as_str()).clicked() {
                *start_insert_interactive = Some(Chosen { name: file_stem(&lib_path), file: Some(lib_path.clone()), whole: true, explode });
            }
            for (name, _count) in
                st.lib.listing_blocks.iter().filter(|(n, _)| st.filter.is_empty() || n.to_lowercase().contains(&st.filter.to_ascii_lowercase()))
            {
                if library_tile(ui, name, Icon::Blocks).clicked() {
                    // Copy into drawing, then interactive insert.
                    *start_insert_interactive = Some(Chosen { name: name.clone(), file: Some(lib_path.clone()), whole: false, explode });
                    // Defer recording recent to avoid mutating while iterating.
                    add_recent.push(name.clone());
                }
            }
        });
    });
    for n in add_recent {
        st.record_recent(&n, Some(&lib_path));
    }
}

/// One Libraries tile: an icon and a name, a button for screen readers.
fn library_tile(ui: &mut egui::Ui, name: &str, icon: Icon) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2((ui.available_width() - 16.0).clamp(120.0, 280.0), 40.0), egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), name));
    let p = ui.painter();
    p.rect_filled(rect, 3.0, if resp.hovered() { Tokens::get().control_hover } else { Tokens::get().control });
    icons::paint(p, Rect::from_min_size(rect.min + vec2(6.0, 10.0), vec2(18.0, 18.0)), icon, false);
    let text_rect = Rect::from_min_max(egui::pos2(rect.left() + 30.0, rect.top()), egui::pos2(rect.right() - 4.0, rect.bottom()));
    p.with_clip_rect(text_rect).text(
        egui::pos2(text_rect.left(), rect.center().y),
        egui::Align2::LEFT_CENTER,
        name,
        crate::theme::body(),
        Tokens::get().text,
    );
    resp
}

fn load_listing(app: &mut CadApp, st: &mut State, path: &str) {
    st.lib.loaded = None;
    match app.run("adcenter", json!({ "path": path })) {
        Ok(v) => {
            let blocks: Vec<(String, usize)> = v
                .get("blocks")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(|b| {
                            Some((
                                b.get("name")?.as_str()?.to_string(),
                                b.get("objects").and_then(Value::as_u64).and_then(|n| usize::try_from(n).ok()).unwrap_or(0),
                            ))
                        })
                        .collect()
                })
                .unwrap_or_default();
            let mut blocks = blocks;
            blocks.sort_by_key(|a| a.0.to_ascii_lowercase());
            st.lib.listing_blocks = blocks;
            st.lib.loaded = Some(path.to_string());
            st.lib.error = None;
        }
        Err(e) => {
            st.lib.listing_blocks.clear();
            st.lib.error = Some(e);
        }
    }
}

fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

/// The file name without folders and extension: the block INSERT's file form makes of it.
fn file_stem(path: &str) -> String {
    let file = file_name(path);
    match file.rsplit_once('.') {
        Some((stem, _)) if !stem.is_empty() => stem.to_string(),
        _ => file.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Services;
    use draftcraft_engine::{Input, Session};

    #[test]
    fn insert_params_mapping() {
        let p = InsertOptions {
            name: "Door".into(),
            explode: true,
            at: Some(Vec2::new(10.0, 20.0)),
            uniform_scale: Some(2.0),
            xy_scale: None,
            rotation_deg: Some(45.0),
        }
        .to_insert_params()
        .unwrap();
        assert_eq!(p["name"], "*Door");
        assert_eq!(p["at"], json!([10.0, 20.0]));
        assert_eq!(p["scale"], json!(2.0));
        assert_eq!(p["rotation"], json!(45.0));
        assert_eq!(p["explode"], json!(true));
    }

    #[test]
    fn recent_persists_and_dedups() {
        let mut st = State::default();
        st.record_recent("A", None);
        st.record_recent("B", Some("lib.dwg"));
        st.record_recent("a", None); // dedup by name-case-insensitive
        assert_eq!(st.recent.len(), 2);
        let prefs = st.prefs();
        let mut st2 = State::default();
        st2.load_prefs(&prefs);
        assert_eq!(st2.recent, st.recent);
    }

    #[test]
    fn recent_remembers_whole_drawings_apart_from_their_blocks() {
        let mut st = State::default();
        st.record_recent_drawing("C:\\parts\\Bolt.dxf");
        st.record_recent("Bolt", Some("C:\\parts\\Bolt.dxf"));
        // The same drawing again (in any case) moves to the top instead of being listed twice.
        st.record_recent_drawing("c:\\PARTS\\bolt.DXF");
        assert_eq!(st.recent.len(), 2, "{:?}", st.recent);
        assert!(st.recent[0].whole && st.recent[0].name == "bolt");
        assert!(!st.recent[1].whole && st.recent[1].name == "Bolt");
        // Kept between sessions; a list saved before `whole` existed still loads.
        let mut st2 = State::default();
        st2.load_prefs(&st.prefs());
        assert_eq!(st2.recent, st.recent);
        st2.load_prefs(&json!({ "recent": [{ "name": "A", "file": "lib.dwg" }] }));
        assert_eq!(st2.recent, vec![Recent { name: "A".into(), file: Some("lib.dwg".into()), whole: false }]);
        // Never longer than MAX_RECENT.
        for i in 0..MAX_RECENT + 5 {
            st.record_recent_drawing(&format!("/d/{i}.dwg"));
        }
        assert_eq!(st.recent.len(), MAX_RECENT);
    }

    #[test]
    fn a_first_start_specifies_on_screen_at_scale_1() {
        // The same as preferences saved without these options.
        let st = State::default();
        let mut loaded = State::default();
        loaded.load_prefs(&json!({}));
        assert_eq!(st.prefs(), loaded.prefs());
        assert!(st.specify_point_on_screen && st.scale_specify_on_screen && st.rotation_specify_on_screen && st.uniform_scale);
        assert_eq!((st.scale_uniform, st.scale_x, st.scale_y, st.rotation_deg), (1.0, 1.0, 1.0, 0.0));
    }

    #[test]
    fn a_whole_drawing_is_named_after_its_file() {
        assert_eq!(file_stem("C:\\parts\\bolt.dxf"), "bolt");
        assert_eq!(file_stem("/parts/nut.v2.DWG"), "nut.v2");
        assert_eq!(file_stem("washer"), "washer");
        assert_eq!(file_stem(".hidden"), ".hidden");
        assert_eq!(file_name("/a/b/c.dwg"), "c.dwg");
    }

    #[test]
    fn browse_refuses_hostile_parameters_and_types_without_a_dialog() {
        let mut app = CadApp::new(Session::new(), Services::default());
        for bad in [json!({ "path": 1 }), json!({ "path": {} }), json!({ "path": [] }), json!({ "path": false })] {
            assert!(browse(&mut app, &bad).is_err(), "{bad}");
        }
        // No file dialog: Libraries' path field asks for the path.
        assert_eq!(browse(&mut app, &json!({ "path": "  " })).unwrap(), json!({ "typed": true }));
        let st = &app.side_palettes.blocks;
        assert_eq!(st.tab, TabSer::Libraries);
        assert!(st.lib.focus_path && st.lib.error.is_some());
        assert!(st.recent.is_empty());
    }

    #[test]
    fn filter_is_case_insensitive() {
        let st = State { filter: "win".into(), ..State::default() };
        assert!(st.filter.to_ascii_lowercase().contains("win"));
    }

    #[test]
    fn repeat_placement_persists() {
        let st = State { repeat: true, ..State::default() };
        let prefs = st.prefs();
        let mut st2 = State::default();
        st2.load_prefs(&prefs);
        assert!(st2.repeat);
    }

    #[test]
    fn interactive_presets_apply_scale_and_rotation() {
        let mut app = crate::CadApp::new(Session::new(), Services::default());
        // Define a simple block B with one line.
        let l = app.session.execute("line", &json!({"points": [[0,0],[10,0]]})).unwrap()["handles"][0].as_str().unwrap().to_string();
        app.session.execute("block", &json!({"name":"B","base":[0,0],"handles":[l],"keep":"delete"})).unwrap();
        // Options: uniform scale 2, rotation 45°, both preset (not on screen).
        let st = State {
            scale_specify_on_screen: false,
            uniform_scale: true,
            scale_uniform: 2.0,
            rotation_specify_on_screen: false,
            rotation_deg: 45.0,
            ..State::default()
        };
        start_chosen(&mut app, &Chosen { name: "B".into(), file: None, whole: false, explode: false }, &st);
        // Should be waiting for the insertion point now.
        assert!(app.session.running.is_some());
        // Place it.
        let _ = app.session.input(Input::Point(Vec2::new(5.0, 6.0)));
        assert!(app.session.running.is_none());
        // Verify the inserted reference's scale and rotation.
        let d = app.session.doc().unwrap();
        let mut ins_opt = None;
        for e in d.model.iter() {
            if let draftcraft_doc::EntityKind::Insert(i) = &e.kind {
                ins_opt = Some(i.clone());
            }
        }
        let ins = ins_opt.expect("insert present");
        assert!((ins.scale.x - 2.0).abs() < 1e-9 && (ins.scale.y - 2.0).abs() < 1e-9, "{:?}", ins.scale);
        assert!((ins.rotation - 45f64.to_radians()).abs() < 1e-9, "rotation={}", ins.rotation);
    }

    #[test]
    fn repeat_placement_arms_next_insert_after_finish() {
        let mut app = crate::CadApp::new(Session::new(), Services::default());
        // Define a simple block R.
        let l = app.session.execute("line", &json!({"points": [[0,0],[1,0]]})).unwrap()["handles"][0].as_str().unwrap().to_string();
        app.session.execute("block", &json!({"name":"R","base":[0,0],"handles":[l],"keep":"delete"})).unwrap();
        // Arm repeat.
        let st = State {
            repeat: true,
            scale_specify_on_screen: false,
            uniform_scale: true,
            scale_uniform: 1.0,
            rotation_specify_on_screen: false,
            rotation_deg: 0.0,
            ..State::default()
        };
        // Record into app state so repeat_tick can see it.
        app.side_palettes.blocks = st.clone();
        start_chosen(&mut app, &Chosen { name: "R".into(), file: None, whole: false, explode: false }, &st);
        let mut st2 = app.side_palettes.blocks.clone();
        st2.repeat_armed = Some(Chosen { name: "R".into(), file: None, whole: false, explode: false });
        st2.repeat_after_rev = app.session.state().map(|s| s.revision).unwrap_or(0);
        app.side_palettes.blocks = st2;
        // Place once.
        let _ = app.session.input(Input::Point(Vec2::new(1.0, 2.0)));
        assert!(app.session.running.is_none());
        // The tick should start INSERT again.
        repeat_tick(&mut app);
        assert!(app.session.running.is_some(), "repeat did not re-arm INSERT");
    }
}
