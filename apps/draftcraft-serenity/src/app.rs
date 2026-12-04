//! The application behind the window: one engine `Session`, the chrome's state, and the frame.
//!
//! The drawing is not re-implemented here. `draftcraft-render` turns the drawing into a display list and its CPU
//! rasteriser (tiny-skia) turns that into pixels — the same pair the PNG export, the plot preview and the tests use.
//! This file maps the window's pixels to world coordinates, feeds the engine the same inputs the desktop's command
//! line and canvas feed it, and paints the chrome around the result.

use draftcraft_color::Rgb;
use draftcraft_engine::{Input, Session, View, geom::Vec2, sample};
use draftcraft_geom::Bounds2;
use draftcraft_render::{Options, build, build_entities, raster};
use draftcraft_serenity_gui::{Action, App as WindowApp, Chrome, Dock, Frame, LayerRow, LayerZone, Layout, Metrics, PropertyRow, Theme, chrome, ffi};

use std::path::Path;

/// What the window is showing: the engine session plus the little state that is the chrome's.
pub struct App {
    pub session: Session,
    pub chrome: Chrome,
    pub theme: Theme,
    /// the pointer in world coordinates, for previews and the status strip
    pub cursor: Option<Vec2>,
    /// the last pointer position in pixels while a pan is in progress
    drag: Option<(f64, f64)>,
    width: usize,
    height: usize,
    /// milliseconds spent in the last canvas render, for `--timing`
    pub last_paint_ms: f64,
    /// how many frames have been painted
    pub frames: u64,
}

impl App {
    /// A session showing `drawing`.
    pub fn new(title: &str, drawing: draftcraft_doc::Drawing, path: Option<String>) -> App {
        let mut session = Session::new();
        session.open_drawing(drawing, title, path);
        let chrome = Chrome { title: format!("{title} - DraftCraft"), prompt: session.prompt_text(), ..Chrome::default() };
        App { session, chrome, theme: Theme::default(), cursor: None, drag: None, width: 1200, height: 800, last_paint_ms: 0.0, frames: 0 }
    }

    /// Open a file through `draftcraft-io` (DXF, DWG or the JSON drawing format), by extension.
    pub fn open_file(session: &mut Session, path: &str) -> Result<(), String> {
        let p = Path::new(path);
        let bytes = std::fs::read(p).map_err(|e| format!("{path}: {e}"))?;
        let drawing = draftcraft_io::read(&bytes, p).map_err(|e| format!("{path}: {e}"))?;
        let title = p.file_name().and_then(|s| s.to_str()).unwrap_or("Drawing").to_string();
        session.open_drawing(drawing, &title, Some(path.to_string()));
        Ok(())
    }

    /// The current engine view.
    pub fn view(&self) -> View {
        self.session.state().map(|s| s.view()).unwrap_or_default()
    }

    /// The window's bands and clickable rectangles for the active tab.
    pub fn layout(&self) -> Layout {
        chrome::layout(self.width as i64, self.height as i64, self.chrome.tab, self.chrome.menu_open, self.chrome.dock, &Metrics::default())
    }

    /// The docked layers palette's rows, from the drawing: name, resolved colour, current/on/frozen/locked.
    pub fn layers(&self) -> Vec<LayerRow> {
        let Ok(doc) = self.session.doc() else {
            return Vec::new();
        };
        let current = doc.header.str("CLAYER", "0");
        doc.layers
            .iter()
            .map(|l| {
                let rgb = match l.color {
                    draftcraft_color::Color::Index(i) => draftcraft_color::aci_rgb(i),
                    draftcraft_color::Color::True(c) => c,
                    _ => draftcraft_color::Rgb(255, 255, 255),
                };
                LayerRow {
                    name: l.name.clone(),
                    rgb: (u32::from(rgb.0) << 16) | (u32::from(rgb.1) << 8) | u32::from(rgb.2),
                    current: l.name.eq_ignore_ascii_case(&current),
                    on: l.on,
                    frozen: l.frozen,
                    locked: l.locked,
                }
            })
            .collect()
    }

    /// The properties inspector's rows: what the selection shares, one row per property. With nothing selected it
    /// says so; with several, a property they disagree on reads "(varies)".
    pub fn properties(&self) -> Vec<PropertyRow> {
        let Ok(doc) = self.session.doc() else {
            return vec![PropertyRow { label: "Selection", value: "no drawing".into(), editable: false }];
        };
        let sel = self.session.selection();
        let entities: Vec<&draftcraft_doc::Entity> = sel.iter().filter_map(|h| doc.entity(*h)).map(|e| &**e).collect();
        if entities.is_empty() {
            return vec![
                PropertyRow { label: "Selection", value: "nothing selected".into(), editable: false },
                PropertyRow { label: "Layer", value: doc.header.str("CLAYER", "0"), editable: true },
            ];
        }
        if entities.len() == 1 {
            let e = entities[0];
            let c = &e.common;
            return vec![
                PropertyRow { label: "Type", value: e.kind.type_name().to_string(), editable: false },
                PropertyRow { label: "Layer", value: c.layer.clone(), editable: true },
                PropertyRow { label: "Color", value: color_text(c.color), editable: false },
                PropertyRow { label: "Linetype", value: c.linetype.clone(), editable: false },
                PropertyRow { label: "Lineweight", value: lineweight_text(c.lineweight), editable: false },
                PropertyRow { label: "Handle", value: e.handle.hex(), editable: false },
            ];
        }
        let first = entities[0];
        let shared = |f: &dyn Fn(&draftcraft_doc::Entity) -> String| {
            let v = f(first);
            if entities.iter().all(|e| f(e) == v) { v } else { "(varies)".into() }
        };
        vec![
            PropertyRow { label: "Selection", value: format!("{} objects", entities.len()), editable: false },
            PropertyRow { label: "Layer", value: shared(&|e| e.common.layer.clone()), editable: true },
            PropertyRow { label: "Color", value: shared(&|e| color_text(e.common.color)), editable: false },
            PropertyRow { label: "Linetype", value: shared(&|e| e.common.linetype.clone()), editable: false },
            PropertyRow { label: "Lineweight", value: shared(&|e| lineweight_text(e.common.lineweight)), editable: false },
        ]
    }

    /// Apply a layer picked in the inspector: the drawing's current layer when nothing is selected, else the
    /// selection's, through `layer.current` / `properties.set` so undo records it like any other edit.
    fn set_layer(&mut self, name: &str) {
        let selection = self.session.selection();
        let result = if selection.is_empty() {
            self.session.execute("layer.current", &serde_json::json!({ "name": name }))
        } else {
            let handles: Vec<String> = selection.iter().map(|h| h.hex()).collect();
            self.session.execute("properties.set", &serde_json::json!({ "handles": handles, "layer": name }))
        };
        if let Err(e) = result {
            self.session.echo(e.to_string());
        }
        self.after_change();
    }

    /// One layers-palette click: a row's name makes it current, its marks toggle on/freeze/lock through the engine's
    /// own `layer.*` commands (so undo sees them like any other edit).
    fn click_layer(&mut self, row: usize, zone: LayerZone) {
        let Some(layer) = self.layers().get(row).cloned() else {
            return;
        };
        let (cmd, params) = match zone {
            LayerZone::Name => ("layer.current", serde_json::json!({ "name": layer.name })),
            LayerZone::On => ("layer.set", serde_json::json!({ "name": layer.name, "on": !layer.on })),
            LayerZone::Freeze => ("layer.set", serde_json::json!({ "name": layer.name, "frozen": !layer.frozen })),
            LayerZone::Lock => ("layer.set", serde_json::json!({ "name": layer.name, "locked": !layer.locked })),
        };
        if let Err(e) = self.session.execute(cmd, &params) {
            self.session.echo(e.to_string());
        }
        self.after_change();
    }

    /// World point under a window pixel, for the canvas the layout describes.
    pub fn to_world(&self, layout: &Layout, x: f64, y: f64) -> Vec2 {
        let view = self.view();
        let (cx, cy, cw, ch) = layout.canvas;
        let scale = f64::from(ch as u32) / view.height.max(1e-9);
        Vec2::new(
            view.center.x + (x - f64::from(cx as u32) - f64::from(cw as u32) / 2.0) / scale,
            view.center.y - (y - f64::from(cy as u32) - f64::from(ch as u32) / 2.0) / scale,
        )
    }

    /// Run a command id the way the ribbon does: through the command line, so prompts behave as they do for typing.
    pub fn start(&mut self, cmd: &str) {
        // UI-only ids the ribbon carries: they open this frontend's own surfaces, as they open a dialog on the desktop
        if cmd == "ui.dialog.layers" || cmd == "ui.panel.properties" {
            let want = if cmd == "ui.dialog.layers" { Dock::Layers } else { Dock::Properties };
            self.chrome.dock = (self.chrome.dock != Some(want)).then_some(want);
            ffi::invalidate();
            return;
        }
        if let Err(e) = self.session.cmdline(cmd) {
            self.session.echo(e.to_string());
        }
        self.after_change();
    }

    /// The command line's Enter.
    pub fn submit(&mut self) {
        let text = std::mem::take(&mut self.chrome.cmdline);
        let result = if text.trim().is_empty() && self.session.prompting() { self.session.input(Input::Enter) } else { self.session.cmdline(&text) };
        if let Err(e) = result {
            self.session.echo(e.to_string());
        }
        self.after_change();
    }

    fn after_change(&mut self) {
        self.chrome.prompt = self.session.prompt_text();
        self.chrome.dirty = true;
        ffi::invalidate();
    }

    /// Pan the view by a pixel delta.
    pub fn pan(&mut self, dx: f64, dy: f64) {
        let view = self.view();
        let layout = self.layout();
        let (_, _, _, ch) = layout.canvas;
        let scale = f64::from(ch as u32) / view.height.max(1e-9);
        let next = View { center: Vec2::new(view.center.x - dx / scale, view.center.y + dy / scale), height: view.height, twist: view.twist };
        if let Ok(s) = self.session.state_mut() {
            s.set_view_quiet(next);
        }
    }

    /// Zoom about a window pixel.
    pub fn zoom_at(&mut self, layout: &Layout, x: f64, y: f64, notches: f64) {
        let before = self.to_world(layout, x, y);
        let view = self.view();
        let factor = (-notches * 0.18).exp().clamp(0.2, 5.0);
        let height = (view.height * factor).clamp(1e-6, 1e12);
        if let Ok(s) = self.session.state_mut() {
            s.set_view_quiet(View { center: view.center, height, twist: view.twist });
        }
        let after = self.to_world(layout, x, y);
        // keep the world point under the cursor fixed
        let view2 = self.view();
        if let Ok(s) = self.session.state_mut() {
            s.set_view_quiet(View {
                center: Vec2::new(view2.center.x + (before.x - after.x), view2.center.y + (before.y - after.y)),
                height: view2.height,
                twist: view2.twist,
            });
        }
        ffi::invalidate();
    }

    /// Paint the whole window. Called by the shim on every paint.
    pub fn paint_frame(&mut self, pixels: &mut [u32], width: usize, height: usize) {
        self.width = width;
        self.height = height;
        let started = std::time::Instant::now();
        let layout = self.layout();
        let mut frame = Frame::new(pixels, width, height).with_theme(self.theme);
        self.chrome.draw(&mut frame, &layout);
        self.paint_drawing(&mut frame, &layout);
        match self.chrome.dock {
            Some(Dock::Layers) => {
                let rows = self.layers();
                self.chrome.draw_layers(&mut frame, &layout, &rows);
            }
            Some(Dock::Properties) => {
                let rows = self.properties();
                let names: Vec<String> = self.layers().iter().map(|r| r.name.clone()).collect();
                let current = rows.iter().find(|r| r.label == "Layer").map(|r| r.value.to_ascii_uppercase());
                let selected = current.and_then(|v| names.iter().position(|n| n.to_ascii_uppercase() == v)).unwrap_or(0);
                let pick = self.chrome.pick_row.map(|_| (names.as_slice(), selected));
                self.chrome.draw_properties(&mut frame, &layout, &rows, pick);
            }
            None => {}
        }
        // the application menu is drawn last: it drops over the drawing
        self.chrome.draw_menu(&mut frame, &layout);
        self.last_paint_ms = started.elapsed().as_secs_f64() * 1000.0;
        self.frames += 1;
    }

    /// The drawing inside the canvas band: display list -> CPU raster -> frame.
    fn paint_drawing(&mut self, frame: &mut Frame<'_>, layout: &Layout) {
        let (cx, cy, cw, ch) = layout.canvas;
        if cw <= 0 || ch <= 0 {
            return;
        }
        frame.set_clip(cx, cy, cw, ch);
        let view = self.view();
        let (Ok(doc), space) = (self.session.doc(), self.session.layout_space()) else {
            frame.clear_clip();
            return;
        };
        let scale = f64::from(ch as u32) / view.height.max(1e-9);
        let hw = f64::from(cw as u32) / 2.0 / scale.max(1e-12);
        let hh = f64::from(ch as u32) / 2.0 / scale.max(1e-12);
        let opts = Options {
            view: Some(Bounds2::new(Vec2::new(view.center.x - hw, view.center.y - hh), Vec2::new(view.center.x + hw, view.center.y + hh))),
            view_height: view.height,
            lineweights: true,
            ..Options::default()
        };
        let list = build(doc, &space, &opts);
        let rview = raster::View { center: view.center, scale, width: cw as u32, height: ch as u32 };
        let ropts = raster::RasterOptions { background: Rgb(30, 30, 30), hairline: 1.0, px_per_mm: 0.0, antialias: true };
        let mut pixmap = raster::render(&list, &rview, &ropts);
        // The command's rubber band, over the drawing: `session.preview` answers the entities the cursor is dragging
        // (accent-coloured by the engine), and the raster draws them without refilling the background.
        let preview = self.cursor.map(|cursor| self.session.preview(cursor)).filter(|v| !v.is_empty());
        if let Some(preview) = preview
            && let Some(pm) = pixmap.take()
        {
            let overlay = build_entities(doc, preview.iter(), &opts);
            pixmap = raster::render_over(pm, &overlay, &rview, &ropts);
        }
        if let Some(pixmap) = pixmap {
            frame.blit_rgba(cx, cy, cw as usize, ch as usize, pixmap.data());
        }
        frame.clear_clip();
    }

    /// The drawing's unsaved state, for the title bar.
    pub fn mark_saved(&mut self) {
        self.chrome.dirty = false;
    }

    /// Save the active drawing where it came from (Ctrl+S), or to `path` when given.
    pub fn save(&mut self, path: Option<&str>) -> Result<String, String> {
        let doc = self.session.doc().map_err(|e| e.to_string())?;
        let target = match path {
            Some(p) => p.to_string(),
            None => self
                .session
                .state()
                .ok()
                .and_then(|s| s.path.clone())
                .filter(|p| !p.is_empty())
                .ok_or_else(|| "no file name: use Save As".to_string())?,
        };
        let bytes = draftcraft_io::write(doc, &target).map_err(|e| e.to_string())?;
        std::fs::write(&target, &bytes).map_err(|e| format!("{target}: {e}"))?;
        self.mark_saved();
        Ok(format!("saved {target} ({} bytes)", bytes.len()))
    }
}

/// A colour as the properties inspector names it, the way the ribbon's Colour list does.
fn color_text(c: draftcraft_color::Color) -> String {
    match c {
        draftcraft_color::Color::ByLayer => "ByLayer".into(),
        draftcraft_color::Color::ByBlock => "ByBlock".into(),
        draftcraft_color::Color::Index(i) => format!("Colour {i}"),
        draftcraft_color::Color::True(rgb) => format!("#{:02X}{:02X}{:02X}", rgb.0, rgb.1, rgb.2),
    }
}

/// A lineweight as the inspector names it.
fn lineweight_text(lw: draftcraft_doc::Lineweight) -> String {
    match lw {
        draftcraft_doc::Lineweight::ByLayer => "ByLayer".into(),
        draftcraft_doc::Lineweight::ByBlock => "ByBlock".into(),
        draftcraft_doc::Lineweight::Default => "Default".into(),
        draftcraft_doc::Lineweight::Mm100(v) => format!("{:.2} mm", f64::from(v) / 100.0),
    }
}

impl WindowApp for App {
    fn paint(&mut self, pixels: &mut [u32], width: usize, height: usize) {
        self.paint_frame(pixels, width, height);
    }

    fn pointer(&mut self, kind: i32, x: f64, y: f64, buttons: i32) {
        let layout = self.layout();
        match kind {
            1 => {
                // An open application menu sees the click first: an item runs, anything else (inside its padding
                // or anywhere on the window) only dismisses it, as a menu should.
                if self.chrome.menu_open {
                    let action = layout.hit(x, y);
                    self.chrome.menu_open = false;
                    if let Action::Tool(cmd) = action {
                        self.start(cmd);
                    }
                    ffi::invalidate();
                    return;
                }
                // the docked palette takes clicks over its band, before the canvas mapping
                if let Some((kind, dock)) = layout.dock
                    && x >= dock.0 as f64
                    && y >= dock.1 as f64
                    && x < (dock.0 + dock.2) as f64
                    && y < (dock.1 + dock.3) as f64
                {
                    let yi = y.round() as i64;
                    if kind == Dock::Layers {
                        if let (Some(row), Some(zone)) = (chrome::layer_row_at(dock, yi), chrome::layer_zone(dock, x.round() as i64)) {
                            self.click_layer(row, zone);
                        }
                    } else if kind == Dock::Properties {
                        let rows = self.properties();
                        let names: Vec<String> = self.layers().iter().map(|r| r.name.clone()).collect();
                        if self.chrome.pick_row.is_some() {
                            if let Some(i) = chrome::pick_item_at(dock, yi, rows.len(), names.len()) {
                                let name = names[i].clone();
                                self.set_layer(&name);
                            }
                            self.chrome.pick_row = None;
                        } else if let Some(row) = chrome::property_row_at(dock, yi, rows.len())
                            && rows[row].editable
                        {
                            self.chrome.pick_row = Some(row);
                        }
                        ffi::invalidate();
                    }
                    return;
                }
                match layout.hit(x, y) {
                    Action::AppMenu => {
                        self.chrome.menu_open = true;
                        ffi::invalidate();
                    }
                    Action::Tool(cmd) => {
                        self.start(cmd);
                    }
                    Action::Tab(i) => {
                        self.chrome.tab = i;
                    }
                    Action::Toggle(cmd) => {
                        let on = !self.chrome.toggle_on(cmd);
                        self.chrome.set_toggle(cmd, on);
                    }
                    Action::Canvas => {
                        let world = self.to_world(&layout, x, y);
                        let result = if self.session.prompting() {
                            let selecting = self.session.current_prompt().is_some_and(|p| p.picks_objects());
                            let _ = selecting;
                            self.session.input(Input::Point(world))
                        } else {
                            self.session.idle_click(world, false)
                        };
                        if let Err(e) = result {
                            self.session.echo(e.to_string());
                        }
                        self.after_change();
                        if (buttons & 1) != 0 {
                            self.drag = Some((x, y));
                        }
                    }
                    _ => {}
                }
            }
            0 if self.drag.is_some() => {
                if let Some((lx, ly)) = self.drag {
                    self.pan(x - lx, y - ly);
                    self.cursor = Some(self.to_world(&layout, x, y));
                    if (buttons & 1) == 0 {
                        self.drag = None;
                    }
                }
            }
            2 => self.drag = None,
            0 => {
                self.cursor = Some(self.to_world(&layout, x, y));
            }
            _ => {}
        }
    }

    fn wheel(&mut self, _dx: i32, dy: i32, x: f64, y: f64) {
        let layout = self.layout();
        self.zoom_at(&layout, x, y, f64::from(dy));
    }

    fn key(&mut self, key: i32, mods: i32) {
        // printable ASCII goes to the command line; the control keys the shim maps are handled first
        // an open pick list takes Escape before anything else
        if self.chrome.pick_row.is_some() && key == 0x1b {
            self.chrome.pick_row = None;
            ffi::invalidate();
            return;
        }
        // an open menu takes Escape next: it closes and the drawing keeps the command line
        if self.chrome.menu_open && key == 0x1b {
            self.chrome.menu_open = false;
            ffi::invalidate();
            return;
        }
        match key {
            10 => self.submit(),
            0x1b => {
                self.session.cancel();
                self.chrome.cmdline.clear();
                self.after_change();
            }
            0x7f => {
                self.chrome.cmdline.pop();
            }
            9 => {
                self.chrome.tab = (self.chrome.tab + 1) % draftcraft_ribbon::TABS.len();
            }
            _ => {
                let ctrl = (mods & 2) != 0;
                if ctrl {
                    match (key as u8).to_ascii_lowercase() {
                        b'z' => {
                            if let Err(e) = self.session.undo() {
                                self.session.echo(e.to_string());
                            }
                            self.after_change();
                        }
                        b'y' => {
                            if let Err(e) = self.session.redo() {
                                self.session.echo(e.to_string());
                            }
                            self.after_change();
                        }
                        b'f' => {
                            if let Err(e) = self.session.zoom_extents() {
                                self.session.echo(e.to_string());
                            }
                            ffi::invalidate();
                        }
                        b's' => match self.save(None) {
                            Ok(msg) => self.session.echo(msg),
                            Err(e) => self.session.echo(e),
                        },
                        b'o' => {
                            if let Some(path) = ffi::open_file_dialog("Open Drawing", "/home/anon", ".dxf,.dwg,.json") {
                                if let Err(e) = App::open_file(&mut self.session, &path) {
                                    self.session.echo(e);
                                } else {
                                    self.chrome.title = format!("{path} - DraftCraft");
                                }
                                self.after_change();
                            }
                        }
                        _ => {}
                    }
                    return;
                }
                match key {
                    32..=126 => self.chrome.cmdline.push(key as u8 as char),
                    0x10 | 0x11 => {
                        // the arrow keys the shim maps: history is not implemented yet, so they do nothing
                    }
                    _ => {}
                }
            }
        }
        ffi::invalidate();
    }

    fn resize(&mut self, width: usize, height: usize) {
        self.width = width;
        self.height = height;
    }
}

/// The drawing a run starts with: the file it was given, the built-in sample, or an empty metric drawing.
pub fn initial_drawing(file: Option<&str>, sample: bool) -> Result<(draftcraft_doc::Drawing, String, Option<String>), String> {
    if let Some(path) = file {
        let p = Path::new(path);
        let bytes = std::fs::read(p).map_err(|e| format!("{path}: {e}"))?;
        let drawing = draftcraft_io::read(&bytes, p).map_err(|e| format!("{path}: {e}"))?;
        let title = p.file_name().and_then(|s| s.to_str()).unwrap_or("Drawing").to_string();
        return Ok((drawing, title, Some(path.to_string())));
    }
    if sample {
        return Ok((sample::default_sample(), "Sample".into(), None));
    }
    Ok((draftcraft_doc::Drawing::new_metric(), "Drawing1".into(), None))
}
