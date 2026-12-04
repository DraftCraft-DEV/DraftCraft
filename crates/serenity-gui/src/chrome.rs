//! The window's chrome: the Windows-style top (application bar, ribbon tabs, ribbon panels) and the status strip.
//!
//! The arrangement comes from `draftcraft-ribbon` — the same `TABS`, `QAT` and `APP_MENU` the egui frontend draws — so
//! a command that is in the ribbon on the desktop is in the ribbon here, at the same place. This module only decides
//! the geometry and paints it; what a click *does* is the application's business.
//!
//! One rule keeps the pixels honest: [`Layout`] computes every button's rectangle once, and both [`draw`] and
//! [`Layout::hit`] read those rectangles. A test that recomputed the arithmetic would pass while the drawn button sat
//! somewhere else (that bug was in the CadCraft port twice).

use draftcraft_ribbon::{APP_MENU, Btn, Col, Icon, RibbonPanel, RibbonTab, TABS};

use crate::Theme;

/// A rectangle in window pixels: `(x, y, width, height)`.
pub type Rect = (i64, i64, i64, i64);

/// The docked palette on the right: one at a time, as the Windows workspace docks them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dock {
    Layers,
    Properties,
}

/// One line of the properties inspector.
#[derive(Clone, Debug, PartialEq)]
pub struct PropertyRow {
    pub label: &'static str,
    pub value: String,
    /// clicking the row opens a pick list (only the layer is editable so far)
    pub editable: bool,
}

/// The width of the right-hand dock.
pub const LAYERS_W: i64 = 240;
/// The layers palette's title band (above the column header).
const LAYERS_TITLE: i64 = 26;
/// The palette's column header ("Name / On / Freeze / Lock").
const LAYERS_HEADER: i64 = 18;
/// One layer row.
const LAYERS_ROW: i64 = 22;

/// One line of the layers palette: what the application hands the painter each frame.
#[derive(Clone, Debug, PartialEq)]
pub struct LayerRow {
    pub name: String,
    /// resolved to a true colour (index colours go through the palette)
    pub rgb: u32,
    pub current: bool,
    pub on: bool,
    pub frozen: bool,
    pub locked: bool,
}

/// What part of a layer row a click landed on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayerZone {
    /// the swatch or the name: make the layer current
    Name,
    On,
    Freeze,
    Lock,
}

/// An integer band coordinate as a float: the layout is in whole pixels, the frame draws in floats.
fn fx(v: i64) -> f64 {
    v as f64
}

/// The heights of the window's horizontal bands, in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Metrics {
    /// the application bar: the app button, the Quick Access Toolbar and the title
    pub app_bar: i64,
    /// the ribbon's tab row
    pub tabs: i64,
    /// the ribbon's panel area, including the panel titles
    pub ribbon: i64,
    /// the command line
    pub cmdline: i64,
    /// the status strip
    pub status: i64,
    /// the padding inside a band
    pub pad: i64,
    /// the height of one small-button row
    pub row: i64,
    /// the width of a large button
    pub large: i64,
    /// the width of a small-button column
    pub small: i64,
    /// the width of an icon-only column
    pub icons: i64,
    /// the width of the layer list and the properties list
    pub list: i64,
    /// where the panel titles start inside the panel area
    pub panel_title: i64,
}

impl Default for Metrics {
    fn default() -> Self {
        Metrics {
            app_bar: 30,
            tabs: 24,
            ribbon: 86,
            cmdline: 26,
            status: 22,
            pad: 4,
            row: 22,
            large: 60,
            small: 112,
            icons: 30,
            list: 186,
            panel_title: 18,
        }
    }
}

/// The bands of the window, top to bottom, plus every clickable rectangle.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    pub width: i64,
    pub height: i64,
    pub app_bar: Rect,
    pub tab_row: Rect,
    pub ribbon: Rect,
    pub canvas: Rect,
    pub cmdline: Rect,
    pub status: Rect,
    /// the application-menu button and each Quick Access Toolbar button
    pub app_menu: Rect,
    pub qat: Vec<(&'static str, Rect)>,
    /// one per ribbon tab, in `TABS` order
    pub tabs: Vec<(&'static str, Rect)>,
    /// every ribbon button of the active tab, in draw order: command id and rectangle
    pub tools: Vec<(&'static str, Rect)>,
    /// the status strip's toggles, right to left as drawn
    pub toggles: Vec<(&'static str, Rect)>,
    /// the docked palette (layers or properties), when one is open
    pub dock: Option<(Dock, Rect)>,
    /// the application menu's popup, when it is open: its rectangle, and one entry per `APP_MENU` item
    pub menu_rect: Option<Rect>,
    pub menu: Vec<(Icon, &'static str, &'static str, Rect)>,
    /// the ribbon panels that fit in the window: title and rectangle, in draw order
    pub panels: Vec<(&'static str, Rect)>,
}

/// What a click landed on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// start the command with this id
    Tool(&'static str),
    /// switch the ribbon to this tab index
    Tab(usize),
    AppMenu,
    Canvas,
    CmdLine,
    /// flip the drafting toggle with this label
    Toggle(&'static str),
    /// nothing clickable
    None,
}

/// The status strip's toggles, in drawing order from the left: (label, command id, on).
pub const TOGGLES: &[(&str, &str)] = &[
    ("GRID", "grid"),
    ("SNAP", "snap"),
    ("ORTHO", "ortho"),
    ("POLAR", "polar"),
    ("OSNAP", "osnap"),
    ("OTRACK", "otrack"),
    ("DYN", "dyninput"),
    ("LWT", "lwt"),
    ("QP", "quickprops"),
];

/// A label cut to fit `max_w` pixels: whole characters, with `..` when it was shortened. The bitmap face is wider
/// than a proportional one, so a label that fits on the desktop does not always fit here.
pub fn fit(text: &str, max_w: f64, size: f64) -> String {
    if max_w <= 0.0 {
        return String::new();
    }
    if crate::text::width(text, size, false) <= max_w {
        return text.to_string();
    }
    let mut out = String::new();
    for c in text.chars() {
        let mut trial = out.clone();
        trial.push(c);
        trial.push_str("..");
        if crate::text::width(&trial, size, false) <= max_w {
            out.push(c);
        } else {
            break;
        }
    }
    out.push_str("..");
    out
}

/// A ribbon column's width.
fn col_width(c: &Col, m: &Metrics) -> i64 {
    match c {
        Col::Large(_) => m.large,
        Col::Small(_) => m.small,
        Col::Icons(_) => m.icons,
        Col::Layers(..) => m.list,
        Col::Props => m.list,
    }
}

/// Lay the window out for the active tab. Pure: no state, no drawing, so a test can ask for a click's answer without a
/// frame.
pub fn layout(width: i64, height: i64, tab: usize, menu_open: bool, dock: Option<Dock>, m: &Metrics) -> Layout {
    let width = width.max(320);
    let height = height.max(240);
    let app_bar = (0, 0, width, m.app_bar);
    let tab_row = (0, m.app_bar, width, m.tabs);
    let ribbon = (0, m.app_bar + m.tabs, width, m.ribbon);
    let cmdline_h = m.cmdline;
    let status_h = m.status;
    let canvas_h = (height - m.app_bar - m.tabs - m.ribbon - cmdline_h - status_h).max(40);
    // the layers palette docks on the right and takes its width from the canvas
    let docked = if dock.is_some() { LAYERS_W.min(width / 2) } else { 0 };
    let canvas = (0, m.app_bar + m.tabs + m.ribbon, width - docked, canvas_h);
    let dock_rect = dock.map(|d| (d, (width - docked, canvas.1, docked, canvas.3)));
    let cmdline = (0, canvas.1 + canvas.3, width, cmdline_h);
    let status = (0, cmdline.1 + cmdline.3, width, status_h);

    // the application button, then the Quick Access Toolbar
    let app_menu = (m.pad, m.pad, m.app_bar - 2 * m.pad, m.app_bar - 2 * m.pad);
    let mut qat = Vec::new();
    let mut x = app_menu.0 + app_menu.2 + m.pad;
    for (icon, cmd, label) in draftcraft_ribbon::QAT.iter().copied() {
        let _ = (icon, label);
        qat.push((cmd, (x, m.pad + 2, m.app_bar - 10, m.app_bar - 2 * m.pad - 4)));
        x += m.app_bar - 10 + 2;
    }

    // the tabs
    let mut tabs = Vec::new();
    let mut tx = m.pad;
    for (i, t) in TABS.iter().enumerate() {
        let w = (crate::text::width(t.name, 12.0, false).ceil() as i64 + 22).max(46);
        tabs.push((t.name, (tx, tab_row.1, w, m.tabs)));
        tx += w;
        let _ = i;
    }

    // the panels of the active tab
    let mut tools = Vec::new();
    let mut panels = Vec::new();
    if let Some(t) = TABS.get(tab) {
        let mut px = 0;
        for panel in t.panels {
            let pw = panel_width(panel, m);
            // a window too narrow for the tab shows the panels that fit, as the Windows ribbon does
            if px + pw > width {
                break;
            }
            panels.push((panel.title, (px, ribbon.1, pw, m.ribbon)));
            let title_h = m.panel_title;
            let body_top = ribbon.1 + m.pad;
            let body_h = m.ribbon - m.pad * 2 - title_h;
            let mut cx = px + 2;
            for col in panel.cols {
                let w = col_width(col, m);
                match col {
                    Col::Large(btn) => {
                        tools.push((btn.cmd, (cx, body_top, w - 4, body_h)));
                    }
                    Col::Small(rows) => {
                        for (r, btn) in rows.iter().enumerate().take(3) {
                            let y = body_top + r as i64 * m.row;
                            tools.push((btn.cmd, (cx, y, w - 6, m.row)));
                        }
                    }
                    Col::Icons(btns) => {
                        for (r, btn) in btns.iter().enumerate().take(3) {
                            let y = body_top + r as i64 * m.row;
                            tools.push((btn.cmd, (cx, y, m.icons - 4, m.row)));
                        }
                    }
                    Col::Layers(rows, own) => {
                        // the layer list occupies two rows, then the four layer tools per row and the two named tools
                        let list_h = m.row * 2;
                        let mut y = body_top + list_h;
                        for row in rows.iter() {
                            for (i, btn) in row.iter().enumerate() {
                                let bx = cx + (i as i64) * (m.icons - 4);
                                tools.push((btn.cmd, (bx, y, m.icons - 4, m.row)));
                            }
                            // the labelled tool at the end of the row
                            tools.push((own[0].cmd, (cx + 4 * (m.icons - 4), y, w - 4 * (m.icons - 4), m.row)));
                            y += m.row;
                        }
                        let _ = own;
                    }
                    Col::Props => {}
                }
                cx += w + 2;
            }
            px += pw + 10;
        }
    }

    // the status strip's toggles, from the right
    let mut toggles = Vec::new();
    let mut rx = width - m.pad;
    for (label, cmd) in TOGGLES.iter().copied().rev() {
        let w = crate::text::width(label, 11.0, false).ceil() as i64 + 12;
        rx -= w;
        toggles.push((cmd, (rx, status.1 + 2, w, m.status - 4)));
        let _ = label;
        rx -= 6;
    }
    toggles.reverse();

    // the application menu drops down from its button, over the canvas
    let (mut menu_rect, mut menu) = (None, Vec::new());
    if menu_open {
        let item_h = 26;
        let w = 300;
        let x = app_menu.0;
        let y = app_menu.1 + app_menu.3;
        let h = 8 + APP_MENU.len() as i64 * item_h;
        menu_rect = Some((x, y, w, h));
        for (i, (icon, cmd, label)) in APP_MENU.iter().copied().enumerate() {
            menu.push((icon, cmd, label, (x + 4, y + 4 + i as i64 * item_h, w - 8, item_h)));
        }
    }

    Layout {
        width,
        height,
        app_bar,
        tab_row,
        ribbon,
        canvas,
        cmdline,
        status,
        app_menu,
        qat,
        tabs,
        tools,
        toggles,
        panels,
        dock: dock_rect,
        menu_rect,
        menu,
    }
}

/// A panel's width: its columns plus the padding and the title.
pub fn panel_width(panel: &RibbonPanel, m: &Metrics) -> i64 {
    let mut w = 0;
    for c in panel.cols {
        w += col_width(c, m) + 2;
    }
    // the panel's title has to fit too: on the bitmap face a two-word title is wider than two icon columns, and a
    // title wider than its panel runs into the next one ("POINT CLOUDLOCATION", seen in a --shot strip)
    let title = crate::text::width(panel.title, 11.0, false).ceil() as i64 + 12;
    (w + 4).max(title)
}

/// The y of the first layer row inside the palette.
pub fn layers_first_row(dock: Rect) -> i64 {
    dock.1 + LAYERS_TITLE + LAYERS_HEADER
}

/// The y of the inspector's first property row (it has no column header).
pub fn properties_first_row(dock: Rect) -> i64 {
    dock.1 + LAYERS_TITLE
}

/// The property row under `y`, or `None` outside the rows.
pub fn property_row_at(dock: Rect, y: i64, count: usize) -> Option<usize> {
    let top = properties_first_row(dock);
    if y < top {
        return None;
    }
    let i = ((y - top) / LAYERS_ROW) as usize;
    (i < count).then_some(i)
}

/// The pick-list item under `y`, when a list of `items` rows is drawn after `rows` property rows.
pub fn pick_item_at(dock: Rect, y: i64, rows: usize, items: usize) -> Option<usize> {
    let top = properties_first_row(dock) + rows as i64 * LAYERS_ROW;
    if y < top {
        return None;
    }
    let i = ((y - top) / LAYERS_ROW) as usize;
    (i < items).then_some(i)
}

/// The layer row under `y`, or `None` in the palette's header/footer.
pub fn layer_row_at(dock: Rect, y: i64) -> Option<usize> {
    if y < layers_first_row(dock) || y >= dock.1 + dock.3 {
        return None;
    }
    Some(((y - layers_first_row(dock)) / LAYERS_ROW) as usize)
}

/// Which cell of a row `x` is in: the name (with its swatch), or one of the three state marks at the right edge.
pub fn layer_zone(dock: Rect, x: i64) -> Option<LayerZone> {
    let right = dock.0 + dock.2 - 6;
    if x >= right - 22 {
        Some(LayerZone::Lock)
    } else if x >= right - 44 {
        Some(LayerZone::Freeze)
    } else if x >= right - 66 {
        Some(LayerZone::On)
    } else if x >= dock.0 {
        Some(LayerZone::Name)
    } else {
        None
    }
}

impl Layout {
    /// What is at `(x, y)`: the most specific rectangle wins, and the canvas is everything left over.
    pub fn hit(&self, x: f64, y: f64) -> Action {
        let (x, y) = (x.round() as i64, y.round() as i64);
        let inside = |r: Rect| x >= r.0 && y >= r.1 && x < r.0 + r.2 && y < r.1 + r.3;
        // an open application menu takes the click before anything under it
        if let Some(rect) = self.menu_rect {
            for (_, cmd, _, r) in self.menu.iter().copied() {
                if inside(r) {
                    return Action::Tool(cmd);
                }
            }
            if inside(rect) {
                return Action::None;
            }
        }
        if inside(self.app_menu) {
            return Action::AppMenu;
        }
        for (cmd, r) in self.qat.iter().copied() {
            if inside(r) {
                return Action::Tool(cmd);
            }
        }
        for (i, (_, r)) in self.tabs.iter().copied().enumerate() {
            if inside(r) {
                return Action::Tab(i);
            }
        }
        for (cmd, r) in self.tools.iter().copied() {
            if inside(r) {
                return Action::Tool(cmd);
            }
        }
        for (cmd, r) in self.toggles.iter().copied() {
            if inside(r) {
                return Action::Toggle(cmd);
            }
        }
        if inside(self.cmdline) {
            return Action::CmdLine;
        }
        if inside(self.canvas) {
            return Action::Canvas;
        }
        Action::None
    }
}

/// The chrome's own state: which tab is showing, what the command line says, and the status message.
#[derive(Clone, Debug)]
pub struct Chrome {
    pub tab: usize,
    pub cmdline: String,
    /// the caret sits at the end of the command line (this frontend has no mid-line editing yet)
    pub prompt: String,
    pub status: String,
    /// the drafting toggles that are on, by command id
    pub on: Vec<&'static str>,
    pub title: String,
    /// a drawing is modified and unsaved
    pub dirty: bool,
    /// the application menu is dropped down
    pub menu_open: bool,
    /// the docked palette that is open, if any
    pub dock: Option<Dock>,
    /// the inspector row whose pick list is open
    pub pick_row: Option<usize>,
}

impl Default for Chrome {
    fn default() -> Self {
        Chrome {
            tab: 0,
            cmdline: String::new(),
            prompt: "Command:".into(),
            status: String::new(),
            on: vec!["osnap", "otrack"],
            title: "DraftCraft".into(),
            dirty: false,
            menu_open: false,
            dock: None,
            pick_row: None,
        }
    }
}

impl Chrome {
    pub fn toggle_on(&self, cmd: &str) -> bool {
        self.on.contains(&cmd)
    }

    pub fn set_toggle(&mut self, cmd: &'static str, on: bool) {
        self.on.retain(|c| *c != cmd);
        if on {
            self.on.push(cmd);
        }
    }

    /// Paint the chrome. `layout` must be the one [`layout`] returned for this tab, or a click and the drawn button
    /// disagree.
    pub fn draw(&self, frame: &mut crate::Frame<'_>, layout: &Layout) {
        let t = frame.theme();
        let m = Metrics::default();

        // the bands first: the drawing paints inside the canvas rectangle later
        frame.fill_rect(0, 0, layout.width, layout.app_bar.3, t.bar);
        frame.fill_rect(0, layout.tab_row.1, layout.width, layout.tab_row.3, t.bar);
        frame.fill_rect(0, layout.ribbon.1, layout.width, layout.ribbon.3, t.ribbon);
        frame.fill_rect(0, layout.canvas.1, layout.width, layout.canvas.3, t.canvas);
        frame.fill_rect(0, layout.cmdline.1, layout.width, layout.cmdline.3, t.field);
        frame.fill_rect(0, layout.status.1, layout.width, layout.status.3, t.status);
        // rules between the bands
        frame.put_run(0, layout.tab_row.1, layout.width, t.shadow);
        frame.put_run(0, layout.cmdline.1, layout.width, t.shadow);
        frame.put_run(0, layout.status.1, layout.width, t.shadow);

        // the application button: the mark, a square with a folded corner
        let (ax, ay, aw, ah) = layout.app_menu;
        frame.fill_rect(ax, ay, aw, ah, t.accent);
        frame.text_at(fx(ax + 6), fx(ay + 5), "DC", 0xFF101010, 12.0, true);

        // the Quick Access Toolbar
        for ((icon, _cmd, _label), (_, r)) in draftcraft_ribbon::QAT.iter().zip(layout.qat.iter()) {
            crate::icons::paint(frame, fx(r.0 + 3), fx(r.1 + 1), 16.0, *icon, t.ink, t.accent);
        }

        // the title, centred in what is left of the bar
        let title = if self.dirty { format!("{}*", self.title) } else { self.title.clone() };
        let tw = crate::text::width(&title, 12.0, false);
        let title_x = (fx(layout.width) - tw) / 2.0;
        let min_x = layout.qat.last().map_or(0, |(_, r)| r.0 + r.2) as f64 + 8.0;
        if title_x > min_x {
            frame.text_at(title_x, fx(layout.app_bar.1 + 8), &title, t.ink, 12.0, false);
        }

        // the tabs; the active one raised onto the ribbon body
        for (i, (name, (x, y, w, h))) in layout.tabs.iter().copied().enumerate() {
            if i == self.tab {
                frame.fill_rect(x, y, w, h + 2, t.ribbon);
                frame.put_run(x, y, w, t.accent);
            }
            let label = fit(name, fx(w - 8), 12.0);
            let tw = crate::text::width(&label, 12.0, false);
            frame.text_at(fx(x) + (fx(w) - tw) / 2.0, fx(y + 6), &label, if i == self.tab { t.ink } else { t.dim }, 12.0, false);
        }

        // the panels of the active tab
        if let Some(tab) = TABS.get(self.tab) {
            for (title, (px, _, pw, _)) in layout.panels.iter().copied() {
                // separator between panels
                if px > 0 {
                    frame.put_run((px - 1).min(layout.width - 1), layout.ribbon.1 + 4, 1, t.shadow);
                }
                // the title sits at the bottom of the panel
                let ty = layout.ribbon.1 + layout.ribbon.3 - m.panel_title;
                let tw = crate::text::width(title, 11.0, false);
                frame.text_at(fx(px) + (fx(pw) - tw) / 2.0, fx(ty + 4), title, t.dim, 11.0, false);
            }

            // the buttons, drawn from the same rectangles `hit` reads
            let mut ti = 0;
            for panel in tab.panels {
                for col in panel.cols {
                    match col {
                        Col::Large(btn) => {
                            if let Some((_, r)) = layout.tools.get(ti) {
                                draw_large(frame, *r, btn, t);
                            }
                            ti += 1;
                        }
                        Col::Small(rows) => {
                            for btn in rows.iter().take(3) {
                                if let Some((_, r)) = layout.tools.get(ti) {
                                    draw_small(frame, *r, btn, t, true);
                                }
                                ti += 1;
                            }
                        }
                        Col::Icons(btns) => {
                            for btn in btns.iter().take(3) {
                                if let Some((_, r)) = layout.tools.get(ti) {
                                    draw_small(frame, *r, btn, t, false);
                                }
                                ti += 1;
                            }
                        }
                        Col::Layers(rows, own) => {
                            // a placeholder layer list: the current layer's name and its colour swatch
                            if let Some((_, r)) = layout.tools.get(ti) {
                                let (cx, cy, cw, _ch) = *r;
                                frame.fill_rect(cx, cy - m.row * 2, cw, m.row * 2 - 2, t.face);
                                frame.stroke_rect(cx, cy - m.row * 2, cw, m.row * 2 - 2, t.light);
                                frame.fill_rect(cx + 4, cy - m.row * 2 + 4, 8, 8, 0xFFFFD24E);
                                frame.text_at(fx(cx + 16), fx(cy - m.row * 2 + 4), "0", t.ink, 11.0, false);
                            }
                            ti += 1;
                            for row in rows.iter() {
                                for btn in row.iter() {
                                    if let Some((_, r)) = layout.tools.get(ti) {
                                        draw_small(frame, *r, btn, t, false);
                                    }
                                    ti += 1;
                                }
                                if let Some((_, r)) = layout.tools.get(ti) {
                                    draw_small(frame, *r, &own[0], t, true);
                                }
                                ti += 1;
                            }
                        }
                        Col::Props => {
                            // the current colour / linetype / lineweight, as three fields
                            let x = layout.tools.last().map_or(0, |(_, r)| r.0 + r.2);
                            let mut y = layout.ribbon.1 + m.pad;
                            for (label, value) in [("Color", "ByLayer"), ("Linetype", "ByLayer"), ("Lineweight", "ByLayer")] {
                                frame.fill_rect(x, y, m.list - 4, m.row - 2, t.field);
                                frame.stroke_rect(x, y, m.list - 4, m.row - 2, t.light);
                                frame.text_at(fx(x + 4), fx(y + 3), label, t.dim, 10.0, false);
                                let lw = crate::text::width(value, 10.0, false);
                                frame.text_at(fx(x + m.list - 8) - lw, fx(y + 3), value, t.ink, 10.0, false);
                                y += m.row;
                            }
                        }
                    }
                }
            }
        }

        // the command line: the prompt and what is typed
        let cy = layout.cmdline.1 + 5;
        let prompt = if self.prompt.is_empty() { "Command:" } else { self.prompt.as_str() };
        frame.text_at(fx(m.pad + 2), fx(cy), prompt, t.accent, 12.0, false);
        let pw = crate::text::width(prompt, 12.0, false);
        frame.text_at(fx(m.pad + 4) + pw, fx(cy), &self.cmdline, t.ink, 12.0, false);
        let cw = crate::text::width(&self.cmdline, 12.0, false);
        frame.fill_rect(fx(m.pad + 4) as i64 + pw.ceil() as i64 + cw.ceil() as i64 + 1, layout.cmdline.1 + 4, 1, layout.cmdline.3 - 8, t.ink);

        // the status strip: the message on the left, the toggles on the right
        frame.text_at(fx(m.pad + 2), fx(layout.status.1 + 5), &self.status, t.ink, 11.0, false);
        for (cmd, (x, y, w, h)) in layout.toggles.iter().copied() {
            let label = TOGGLES.iter().find(|(_, c)| *c == cmd).map_or("", |(l, _)| *l);
            let on = self.toggle_on(cmd);
            if on {
                frame.fill_rect(x, y, w, h, t.accent);
            }
            frame.stroke_rect(x, y, w, h, if on { t.accent } else { t.shadow });
            let tw = crate::text::width(label, 11.0, false);
            frame.text_at(fx(x) + (fx(w) - tw) / 2.0, fx(y + 3), label, if on { 0xFF101010 } else { t.dim }, 11.0, false);
        }
    }
}

impl Chrome {
    /// The docked layers palette. The caller has already narrowed the canvas, so this only paints the band and its
    /// rows; `rows` comes from the drawing each frame, which is why it is not in [`Layout`].
    pub fn draw_layers(&self, frame: &mut crate::Frame<'_>, layout: &Layout, rows: &[LayerRow]) {
        let Some((Dock::Layers, dock)) = layout.dock else {
            return;
        };
        let t = frame.theme();
        let (x, y, w, h) = dock;
        frame.fill_rect(x, y, w, h, t.ribbon);
        frame.put_run(x, y, 1, t.shadow);
        frame.fill_rect(x, y, w, LAYERS_TITLE, t.bar);
        frame.text_at(fx(x + 8), fx(y + 7), "Layers", t.ink, 12.0, true);
        // the column header
        let hy = y + LAYERS_TITLE;
        frame.put_run(x + 1, hy + LAYERS_HEADER - 1, w - 1, t.shadow);
        // only the name column gets a heading: three 10 px column labels over 22 px marks collide into "ONFRZLC"
        frame.text_at(fx(x + 8), fx(hy + 3), "Name", t.dim, 10.0, false);
        let top = layers_first_row(dock);
        for (i, row) in rows.iter().enumerate() {
            let ry = top + i as i64 * LAYERS_ROW;
            if ry + LAYERS_ROW > y + h {
                break;
            }
            if row.current {
                frame.fill_rect(x + 1, ry, w - 1, LAYERS_ROW - 1, t.face);
                frame.fill_rect(x + 1, ry, 3, LAYERS_ROW - 1, t.accent);
            }
            // the colour swatch
            frame.fill_rect(x + 10, ry + 6, 10, 10, row.rgb);
            frame.stroke_rect(x + 10, ry + 6, 10, 10, t.shadow);
            let name = fit(&row.name, fx(w - 100), 11.0);
            frame.text_at(fx(x + 26), fx(ry + 5), &name, t.ink, 11.0, row.current);
            // the three state marks, dim when the state is the default
            let marks = [
                (if row.on { Icon::Bulb } else { Icon::BulbOff }, row.on),
                (Icon::Snowflake, row.frozen),
                (if row.locked { Icon::Lock } else { Icon::Unlock }, row.locked),
            ];
            for (k, (icon, on)) in marks.into_iter().enumerate() {
                let mx = x + w - 6 - 22 * (2 - k as i64) - 14;
                crate::icons::paint(frame, fx(mx), fx(ry + 4), 14.0, icon, if on { t.ink } else { t.dim }, t.accent);
            }
        }
    }
}

impl Chrome {
    /// The docked properties inspector: a title and one `label  value` row per property. Read-only for now; the
    /// editable fields (a layer dropdown) are the next step.
    pub fn draw_properties(&self, frame: &mut crate::Frame<'_>, layout: &Layout, rows: &[PropertyRow], pick: Option<(&[String], usize)>) {
        let Some((Dock::Properties, dock)) = layout.dock else {
            return;
        };
        let t = frame.theme();
        let (x, y, w, h) = dock;
        frame.fill_rect(x, y, w, h, t.ribbon);
        frame.put_run(x, y, 1, t.shadow);
        frame.fill_rect(x, y, w, LAYERS_TITLE, t.bar);
        frame.text_at(fx(x + 8), fx(y + 7), "Properties", t.ink, 12.0, true);
        let top = y + LAYERS_TITLE;
        for (i, row) in rows.iter().enumerate() {
            let ry = top + i as i64 * LAYERS_ROW;
            if ry + LAYERS_ROW > y + h {
                break;
            }
            if i % 2 == 0 {
                frame.fill_rect(x + 1, ry, w - 1, LAYERS_ROW - 1, t.face);
            }
            let label = fit(row.label, 86.0, 11.0);
            frame.text_at(fx(x + 8), fx(ry + 5), &label, t.dim, 11.0, false);
            let value = fit(&row.value, fx(w - 116), 10.0);
            frame.text_at(fx(x + 98), fx(ry + 6), &value, t.ink, 10.0, false);
            if row.editable {
                // a chevron marks a field with a pick list
                frame.line(fx(x + w - 16), fx(ry + 8), fx(x + w - 12), fx(ry + 12), t.dim);
                frame.line(fx(x + w - 12), fx(ry + 12), fx(x + w - 8), fx(ry + 8), t.dim);
            }
        }
        // the pick list, under the rows
        if let Some((items, selected)) = pick {
            let top = properties_first_row(dock) + rows.len() as i64 * LAYERS_ROW;
            let h = (items.len() as i64 * LAYERS_ROW).min(y + h - top - 2);
            if h <= 0 {
                return;
            }
            frame.fill_rect(x + 1, top, w - 2, h, t.field);
            frame.stroke_rect(x + 1, top, w - 2, h, t.accent);
            for (i, item) in items.iter().enumerate() {
                let iy = top + i as i64 * LAYERS_ROW;
                if iy + LAYERS_ROW > top + h {
                    break;
                }
                if i == selected {
                    frame.fill_rect(x + 2, iy, w - 4, LAYERS_ROW - 1, t.face);
                }
                frame.text_at(fx(x + 8), fx(iy + 5), &fit(item, fx(w - 16), 11.0), t.ink, 11.0, false);
            }
        }
    }
}

/// The application menu's dropdown, drawn after the canvas so it sits above the drawing.
impl Chrome {
    pub fn draw_menu(&self, frame: &mut crate::Frame<'_>, layout: &Layout) {
        let Some((x, y, w, h)) = layout.menu_rect else {
            return;
        };
        let t = frame.theme();
        frame.fill_rect(x, y, w, h, t.face);
        frame.stroke_rect(x, y, w, h, t.light);
        for (i, (icon, _cmd, label, r)) in layout.menu.iter().copied().enumerate() {
            if i > 0 {
                frame.put_run(r.0 + 4, r.1, r.2 - 8, t.shadow);
            }
            crate::icons::paint(frame, fx(r.0 + 6), fx(r.1 + 5), 16.0, icon, t.ink, t.accent);
            frame.text_at(fx(r.0 + 28), fx(r.1 + 7), label, t.ink, 12.0, false);
        }
    }
}

fn draw_large(frame: &mut crate::Frame<'_>, r: Rect, btn: &Btn, t: Theme) {
    let (x, y, w, h) = r;
    frame.fill_rect(x + 1, y + 1, w - 2, h - 2, t.face);
    frame.stroke_rect(x, y, w, h, t.shadow);
    frame.put_run(x + 1, y + 1, w - 2, t.light);
    let icon = (h - 24).clamp(16, 32);
    crate::icons::paint(frame, fx(x) + (fx(w) - fx(icon)) / 2.0, fx(y + 4), fx(icon), btn.icon, t.ink, t.accent);
    let label = fit(btn.label, fx(w - 6), 10.0);
    let tw = crate::text::width(&label, 10.0, false);
    let lx = fx(x) + (fx(w) - tw).max(0.0) / 2.0;
    frame.text_at(lx, fx(y + h - 14), &label, t.ink, 10.0, false);
    // a split button's arrow
    if !btn.more.is_empty() {
        frame.line(fx(x + w - 9), fx(y + h - 13), fx(x + w - 5), fx(y + h - 9), t.dim);
        frame.line(fx(x + w - 5), fx(y + h - 9), fx(x + w - 1), fx(y + h - 13), t.dim);
    }
}

fn draw_small(frame: &mut crate::Frame<'_>, r: Rect, btn: &Btn, t: Theme, label: bool) {
    let (x, y, w, h) = r;
    frame.fill_rect(x + 1, y + 1, w - 2, h - 2, t.face);
    frame.stroke_rect(x, y, w, h, t.shadow);
    crate::icons::paint(frame, fx(x + 3), fx(y) + (fx(h) - 16.0) / 2.0, 16.0, btn.icon, t.ink, t.accent);
    if label {
        let text = fit(btn.label, fx(w - 28), 10.0);
        frame.text_at(fx(x + 22), fx(y + 6), &text, t.ink, 10.0, false);
    }
    if !btn.more.is_empty() {
        frame.line(fx(x + w - 8), fx(y + h / 2 - 2), fx(x + w - 5), fx(y + h / 2 + 1), t.dim);
        frame.line(fx(x + w - 5), fx(y + h / 2 + 1), fx(x + w - 2), fx(y + h / 2 - 2), t.dim);
    }
}

/// The icon a command's button shows, for a test (and for the status strip's hints): the first ribbon button that
/// starts the command.
pub fn icon_for(cmd: &str) -> Option<Icon> {
    for tab in TABS {
        for panel in tab.panels {
            for col in panel.cols {
                let found = match col {
                    Col::Large(b) => (b.cmd == cmd).then_some(b.icon),
                    Col::Small(rows) | Col::Icons(rows) => rows.iter().find(|b| b.cmd == cmd).map(|b| b.icon),
                    Col::Layers(rows, own) => rows
                        .iter()
                        .flat_map(|r| r.iter())
                        .find(|b| b.cmd == cmd)
                        .map(|b| b.icon)
                        .or_else(|| own.iter().find(|b| b.cmd == cmd).map(|b| b.icon)),
                    Col::Props => None,
                };
                if found.is_some() {
                    return found;
                }
            }
        }
    }
    None
}

/// A ribbon tab by name, for tests and `--tab`.
pub fn tab_index(name: &str) -> Option<usize> {
    TABS.iter().position(|t| t.name.eq_ignore_ascii_case(name))
}

/// Every command the ribbon can start, in tab/panel order (tests use it to check the ribbon against the engine).
pub fn all_commands() -> Vec<&'static str> {
    let mut v = Vec::new();
    for tab in TABS {
        for panel in tab.panels {
            for col in panel.cols {
                match col {
                    Col::Large(b) => v.push(b.cmd),
                    Col::Small(rows) | Col::Icons(rows) => v.extend(rows.iter().map(|b| b.cmd)),
                    Col::Layers(rows, own) => {
                        v.extend(rows.iter().flat_map(|r| r.iter()).map(|b| b.cmd));
                        v.extend(own.iter().map(|b| b.cmd));
                    }
                    Col::Props => {}
                }
            }
        }
    }
    v
}

/// The `RibbonTab` shown at `tab` (tests read the panel titles).
pub fn tab(tab: usize) -> Option<&'static RibbonTab> {
    TABS.get(tab)
}
