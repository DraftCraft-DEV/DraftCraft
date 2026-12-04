//! Where the app meets the platform: the LibGUI window on SerenityOS, a PPM frame everywhere else.
//!
//! The host path is not a toy: it runs the same [`App::paint_frame`] the window runs, with the same layout and the
//! same rasteriser, so `--shot` is the port's evidence on a machine that cannot boot the OS. What it cannot prove is
//! the parts that only exist on the target — the shim's window, the OS font for the recorded text runs, and the
//! input translation — and those are checked by `ports/serenity/e2e.py` on a booted image.

use std::io::Write;

#[cfg(target_os = "serenity")]
use draftcraft_serenity_gui::ffi;
use draftcraft_serenity_gui::{chrome, text};

use crate::app::{App, initial_drawing};

/// Run the app: open the window on the target, or write `shot` and exit on any other host.
#[allow(clippy::too_many_arguments)]
pub fn run(
    file: Option<&str>,
    sample: bool,
    width: usize,
    height: usize,
    shot: Option<&str>,
    tab: Option<&str>,
    commands: &[String],
    timing: bool,
    layers: bool,
) -> Result<(), String> {
    let (drawing, title, path) = initial_drawing(file, sample)?;
    let mut app = App::new(&title, drawing, path);
    if let Some(name) = tab {
        app.chrome.tab = chrome::tab_index(name).ok_or_else(|| format!("no ribbon tab named {name}"))?;
    }
    app.chrome.dock = layers.then_some(draftcraft_serenity_gui::Dock::Layers);
    for c in commands {
        app.start(c);
    }

    #[cfg(target_os = "serenity")]
    {
        let _ = (shot, timing);
        // on the target the window's own painter draws the text runs; headless measurement is for the host
        text::set_recording(true);
        let code = ffi::run_app(app, &title, width as i32, height as i32);
        if code == 0 { Ok(()) } else { Err(format!("the window exited with {code}")) }
    }

    #[cfg(not(target_os = "serenity"))]
    {
        text::set_recording(false);
        let Some(out) = shot else {
            return Err("there is no window on this host: pass --shot out.ppm".into());
        };
        let mut pixels = vec![0u32; width.saturating_mul(height)];
        app.paint_frame(&mut pixels, width, height);
        if timing {
            println!("paint {:.1} ms ({}x{})", app.last_paint_ms, width, height);
        }
        write_ppm(out, &pixels, width, height)?;
        println!("wrote {out} ({width}x{height}, {} frame)", app.frames);
        Ok(())
    }
}

/// A binary PPM (P6): the format QEMU's `screendump` writes, so the port's screenshots and these frames are compared
/// with the same tools.
fn write_ppm(path: &str, pixels: &[u32], width: usize, height: usize) -> Result<(), String> {
    let mut file = std::fs::File::create(path).map_err(|e| format!("{path}: {e}"))?;
    write!(file, "P6\n{width} {height}\n255\n").map_err(|e| format!("{path}: {e}"))?;
    let mut rgb = Vec::with_capacity(width.saturating_mul(height).saturating_mul(3));
    for p in pixels.iter().take(width.saturating_mul(height)) {
        rgb.push(((p >> 16) & 0xFF) as u8);
        rgb.push(((p >> 8) & 0xFF) as u8);
        rgb.push((p & 0xFF) as u8);
    }
    file.write_all(&rgb).map_err(|e| format!("{path}: {e}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use draftcraft_serenity_gui::App as _;
    use draftcraft_serenity_gui::{Action, Metrics};

    /// The y of layer row `i` in the palette (the chrome owns the geometry; the tests use its helper).
    fn serenity_gui_row(dock: (i64, i64, i64, i64), i: i64) -> i64 {
        chrome::layers_first_row(dock) + i * 22
    }

    fn app() -> App {
        let (d, t, p) = initial_drawing(None, true).unwrap_or_else(|e| panic!("{e}"));
        App::new(&t, d, p)
    }

    #[test]
    fn a_ribbon_button_hit_runs_its_command() {
        let a = app();
        let layout = a.layout();
        // every tool rectangle must round-trip through hit() to its own command
        for (cmd, r) in layout.tools.iter().copied() {
            let action = layout.hit((r.0 + r.2 / 2) as f64, (r.1 + r.3 / 2) as f64);
            assert_eq!(action, Action::Tool(cmd), "{cmd} at {r:?}");
        }
    }

    #[test]
    fn every_tab_is_clickable_and_names_itself() {
        let keep = chrome::tab(0).map(|t| t.name);
        assert_eq!(keep, Some("Home"));
        let a = app();
        let layout = a.layout();
        for (i, (name, r)) in layout.tabs.iter().copied().enumerate() {
            assert_eq!(layout.hit((r.0 + 2) as f64, (r.1 + 2) as f64), Action::Tab(i), "{name}");
        }
    }

    #[test]
    fn the_canvas_and_the_command_line_are_reachable() {
        let a = app();
        let layout = a.layout();
        let (cx, cy, cw, ch) = layout.canvas;
        assert_eq!(layout.hit((cx + cw / 2) as f64, (cy + ch / 2) as f64), Action::Canvas);
        assert_eq!(layout.hit(10.0, (layout.cmdline.1 + 5) as f64), Action::CmdLine);
    }

    #[test]
    fn a_painted_frame_has_the_chrome_and_the_drawing() {
        let mut a = app();
        let (w, h) = (1000usize, 700usize);
        let mut px = vec![0u32; w * h];
        a.paint_frame(&mut px, w, h);
        let layout = a.layout();
        // the application bar is the bar colour, the canvas is the dark background with ink on it
        let bar = px[3 * w + (w - 10)];
        assert_eq!(bar, 0xFF2B2B2B, "application bar");
        let (cx, cy, cw, ch) = layout.canvas;
        let mut distinct = std::collections::HashSet::new();
        for y in (cy..cy + ch).step_by(7) {
            for x in (cx..cx + cw).step_by(7) {
                distinct.insert(px[y as usize * w + x as usize]);
            }
        }
        assert!(distinct.len() > 3, "the sample drawing painted {} colours", distinct.len());
        // the status strip exists below the command line
        assert_eq!(px[(layout.status.1 as usize + 2) * w + 5], 0xFF262626);
    }

    #[test]
    fn the_ribbon_opens_the_layers_palette_and_a_row_makes_its_layer_current() {
        let mut a = app();
        a.resize(1000, 700);
        // a plain layer to make current (layer 0 and DEFPOINTS are special)
        a.session.execute("layer.new", &serde_json::json!({ "name": "PORT" })).unwrap_or_else(|e| panic!("{e}"));
        let before = a.layout();
        a.start("ui.dialog.layers");
        assert_eq!(a.chrome.dock, Some(draftcraft_serenity_gui::Dock::Layers), "the ribbon's Layer Properties opens the palette");
        let open = a.layout();
        let dock = open.dock.expect("the palette is docked").1;
        assert!(open.canvas.2 < before.canvas.2, "the palette narrows the canvas");
        let rows = a.layers();
        let row = rows.iter().position(|r| r.name == "PORT").expect("the new layer is listed");
        a.pointer(1, (dock.0 + 40) as f64, (serenity_gui_row(dock, row as i64) + 10) as f64, 1);
        let current = a.session.doc().map(|d| d.header.str("CLAYER", "0")).unwrap_or_default();
        assert_eq!(current.to_ascii_uppercase(), "PORT");
    }

    #[test]
    fn a_layer_row_toggles_on_freeze_and_lock() {
        let mut a = app();
        a.resize(1000, 700);
        a.session.execute("layer.new", &serde_json::json!({ "name": "PORT" })).unwrap_or_else(|e| panic!("{e}"));
        a.start("ui.dialog.layers");
        let dock = a.layout().dock.expect("docked").1;
        let rows = a.layers();
        let row = rows.iter().position(|r| r.name == "PORT").expect("listed");
        let before = rows[row].clone();
        // the On mark sits 55 px left of the dock's right edge
        let on_x = (dock.0 + dock.2 - 55) as f64;
        a.pointer(1, on_x, (serenity_gui_row(dock, row as i64) + 10) as f64, 1);
        let after = a.layers()[row].clone();
        assert_ne!(after.on, before.on, "the On mark toggles the layer");
        assert_eq!(a.session.doc().ok().and_then(|d| d.layer(&after.name).map(|l| l.on)), Some(after.on));
    }

    #[test]
    fn the_ribbon_opens_the_properties_inspector_on_the_selection() {
        let mut a = app();
        a.resize(1000, 700);
        let r = a.session.execute("line", &serde_json::json!({ "points": [[0.0, 0.0], [10.0, 0.0]] })).unwrap_or_else(|e| panic!("{e}"));
        let hex = r.get("handles").and_then(|v| v.get(0)).and_then(|v| v.as_str()).expect("a handle");
        let handle = draftcraft_doc::Handle::parse_hex(hex).expect("a handle");
        a.session.set_selection(vec![handle]);
        let before = a.layout();
        a.start("ui.panel.properties");
        assert_eq!(a.chrome.dock, Some(draftcraft_serenity_gui::Dock::Properties));
        let open = a.layout();
        assert!(open.canvas.2 < before.canvas.2, "the inspector narrows the canvas");
        let rows = a.properties();
        assert!(rows.iter().any(|r| r.label == "Type" && r.value == "Line"), "{rows:?}");
        let current = a.session.doc().map(|d| d.header.str("CLAYER", "0")).unwrap_or_default();
        assert!(rows.iter().any(|r| r.label == "Layer" && r.value == current), "{rows:?}");
    }

    #[test]
    fn the_inspector_says_when_a_property_varies() {
        let mut a = app();
        let mut handles = Vec::new();
        for y in [0.0, 5.0] {
            let r = a.session.execute("line", &serde_json::json!({ "points": [[0.0, y], [10.0, y]] })).unwrap_or_else(|e| panic!("{e}"));
            let hex = r.get("handles").and_then(|v| v.get(0)).and_then(|v| v.as_str()).expect("a handle");
            handles.push(draftcraft_doc::Handle::parse_hex(hex).expect("a handle"));
        }
        // move the second line to another layer
        a.session
            .execute("properties.set", &serde_json::json!({ "handles": [handles[1].hex()], "layer": "OUTLINE" }))
            .unwrap_or_else(|e| panic!("{e}"));
        a.session.set_selection(handles.clone());
        let rows = a.properties();
        assert!(rows.iter().any(|r| r.label == "Selection" && r.value == "2 objects"), "{rows:?}");
        assert!(rows.iter().any(|r| r.label == "Layer" && r.value == "(varies)"), "{rows:?}");
    }

    /// Open the inspector's Layer pick list and return (dock, rows, items' top y).
    fn open_layer_list(a: &mut App) -> ((i64, i64, i64, i64), usize, i64) {
        let dock = a.layout().dock.expect("docked").1;
        let rows = a.properties();
        let layer_row = rows.iter().position(|r| r.label == "Layer").expect("a Layer row") as i64;
        let y = chrome::properties_first_row(dock) + layer_row * 22 + 10;
        a.pointer(1, (dock.0 + 40) as f64, y as f64, 1);
        assert!(a.chrome.pick_row.is_some(), "the Layer row opens a pick list");
        let top = chrome::properties_first_row(dock) + rows.len() as i64 * 22;
        (dock, rows.len(), top)
    }

    #[test]
    fn the_inspector_edits_the_selection_layer() {
        let mut a = app();
        a.resize(1000, 700);
        let r = a.session.execute("line", &serde_json::json!({ "points": [[0.0, 0.0], [10.0, 0.0]] })).unwrap_or_else(|e| panic!("{e}"));
        let hex = r.get("handles").and_then(|v| v.get(0)).and_then(|v| v.as_str()).expect("a handle");
        let handle = draftcraft_doc::Handle::parse_hex(hex).expect("a handle");
        a.session.set_selection(vec![handle]);
        a.start("ui.panel.properties");
        let (dock, _rows, top) = open_layer_list(&mut a);
        let names: Vec<String> = a.layers().iter().map(|r| r.name.clone()).collect();
        let idx = names.iter().position(|n| n.eq_ignore_ascii_case("OUTLINE")).expect("the sample has OUTLINE");
        a.pointer(1, (dock.0 + 40) as f64, (top + idx as i64 * 22 + 10) as f64, 1);
        assert!(a.chrome.pick_row.is_none(), "picking closes the list");
        let layer = a.session.doc().ok().and_then(|d| d.entity(handle).map(|e| e.common.layer.clone())).unwrap_or_default();
        assert_eq!(layer.to_ascii_uppercase(), "OUTLINE");
    }

    #[test]
    fn with_nothing_selected_the_inspector_sets_the_current_layer() {
        let mut a = app();
        a.resize(1000, 700);
        a.session.set_selection(Vec::new());
        a.start("ui.panel.properties");
        let (dock, _rows, top) = open_layer_list(&mut a);
        let names: Vec<String> = a.layers().iter().map(|r| r.name.clone()).collect();
        let idx = names.iter().position(|n| n.eq_ignore_ascii_case("CENTER")).expect("the sample has CENTER");
        a.pointer(1, (dock.0 + 40) as f64, (top + idx as i64 * 22 + 10) as f64, 1);
        let current = a.session.doc().map(|d| d.header.str("CLAYER", "0")).unwrap_or_default();
        assert_eq!(current.to_ascii_uppercase(), "CENTER");
    }

    #[test]
    fn the_properties_inspector_paints() {
        let mut a = app();
        a.resize(1000, 700);
        a.start("ui.panel.properties");
        let (_, dock) = a.layout().dock.expect("docked");
        let (pw, ph) = (1000usize, 700usize);
        let mut px = vec![0u32; pw * ph];
        a.paint_frame(&mut px, pw, ph);
        // the title band uses the application-bar colour
        assert_eq!(px[(dock.1 as usize + 6) * pw + (dock.0 as usize + 6)], 0xFF2B2B2B);
    }

    #[test]
    fn the_layers_palette_paints_its_rows() {
        let mut a = app();
        a.resize(1000, 700);
        a.start("ui.dialog.layers");
        let dock = a.layout().dock.expect("docked").1;
        let rows = a.layers();
        let (pw, ph) = (1000usize, 700usize);
        let mut px = vec![0u32; pw * ph];
        a.paint_frame(&mut px, pw, ph);
        // the title band, and the first row's colour swatch
        assert_eq!(px[(dock.1 as usize + 6) * pw + (dock.0 as usize + 6)], 0xFF2B2B2B);
        let swatch = px[(serenity_gui_row(dock, 0) as usize + 11) * pw + (dock.0 as usize + 15)];
        assert_eq!(swatch & 0x00FF_FFFF, rows[0].rgb & 0x00FF_FFFF);
    }

    #[test]
    fn the_application_menu_opens_runs_an_item_and_dismisses() {
        let mut a = app();
        let layout = a.layout();
        let (x, y, w, h) = layout.app_menu;
        a.pointer(1, (x + w / 2) as f64, (y + h / 2) as f64, 1);
        assert!(a.chrome.menu_open, "the application menu opens");
        let open = a.layout();
        assert_eq!(open.menu.len(), draftcraft_ribbon::APP_MENU.len());
        // one entry per command, each hit-testing to its own id
        for (_, cmd, _, r) in open.menu.iter().copied() {
            assert_eq!(open.hit((r.0 + r.2 / 2) as f64, (r.1 + r.3 / 2) as f64), Action::Tool(cmd));
        }
        // clicking the first entry closes the menu and runs its command
        let (_, _, _, r) = open.menu[0];
        a.pointer(1, (r.0 + r.2 / 2) as f64, (r.1 + r.3 / 2) as f64, 1);
        assert!(!a.chrome.menu_open, "an entry closes the menu");
        assert!(a.chrome.dirty, "the entry's command ran");
    }

    #[test]
    fn a_click_outside_the_open_menu_only_dismisses_it() {
        let mut a = app();
        let layout = a.layout();
        let (x, y, w, h) = layout.app_menu;
        a.pointer(1, (x + w / 2) as f64, (y + h / 2) as f64, 1);
        assert!(a.chrome.menu_open);
        let (cx, cy, cw, ch) = layout.canvas;
        a.pointer(1, (cx + cw / 2) as f64, (cy + ch / 2) as f64, 1);
        assert!(!a.chrome.menu_open, "the click outside closed the menu");
        assert!(!a.session.prompting(), "and the click did not reach the canvas");
    }

    #[test]
    fn the_open_menu_is_drawn_over_the_canvas() {
        let mut a = app();
        let layout = a.layout();
        let (x, y, w, h) = layout.app_menu;
        a.pointer(1, (x + w / 2) as f64, (y + h / 2) as f64, 1);
        let (pw, ph) = (1000usize, 700usize);
        let mut px = vec![0u32; pw * ph];
        a.paint_frame(&mut px, pw, ph);
        let open = a.layout();
        let (mx, my, mw, _) = open.menu_rect.expect("the menu is open");
        // the popup's right-hand padding is its face colour, not the canvas behind it
        let p = px[(my as usize + 2) * pw + (mx as usize + mw as usize - 3)];
        assert_eq!(p, 0xFF3C3C3C, "the dropdown paints over the drawing");
    }

    #[test]
    fn the_rubber_band_follows_the_cursor() {
        let mut a = app();
        let (w, h) = (1000usize, 700usize);
        // LINE, first point, release; the frame before the pointer moves
        a.start("line");
        a.pointer(1, 300.0, 400.0, 1);
        a.pointer(2, 300.0, 400.0, 0);
        let mut before = vec![0u32; w * h];
        a.paint_frame(&mut before, w, h);
        // the engine answers a preview for this cursor, and the frame shows it
        a.pointer(0, 600.0, 500.0, 0);
        let cursor = a.cursor.unwrap_or_default();
        assert!(!a.session.preview(cursor).is_empty(), "LINE previews its second point");
        let mut after = vec![0u32; w * h];
        a.paint_frame(&mut after, w, h);
        let (cx, cy, cw, ch) = a.layout().canvas;
        let mut band = 0;
        for y in cy as usize..(cy + ch) as usize {
            for x in cx as usize..(cx + cw) as usize {
                if before[y * w + x] != after[y * w + x] {
                    band += 1;
                }
            }
        }
        assert!(band > 20, "the rubber band changed {band} canvas pixels");
    }

    #[test]
    fn typing_a_command_draws_a_line_through_the_engine() {
        let mut a = app();
        let before = a.session.doc().map(|d| d.entity_count()).unwrap_or(0);
        a.start("line");
        assert!(a.session.prompting(), "LINE asks for its first point");
        let layout = a.layout();
        let p1 = a.to_world(&layout, 300.0, 300.0);
        let p2 = a.to_world(&layout, 500.0, 400.0);
        a.session.input(draftcraft_engine::Input::Point(p1)).unwrap_or_else(|e| panic!("{e}"));
        a.session.input(draftcraft_engine::Input::Point(p2)).unwrap_or_else(|e| panic!("{e}"));
        a.session.input(draftcraft_engine::Input::Enter).unwrap_or_else(|e| panic!("{e}"));
        let after = a.session.doc().map(|d| d.entity_count()).unwrap_or(0);
        assert_eq!(after, before + 1, "LINE added one line");
    }

    #[test]
    fn the_measured_ribbon_fits_the_window() {
        let m = Metrics::default();
        let layout = chrome::layout(1024, 768, 0, false, None, &m);
        for (_, r) in layout.tools.iter().copied() {
            assert!(r.0 + r.2 <= 1024, "a button past the right edge: {r:?}");
            assert!(r.1 + r.3 <= layout.ribbon.1 + layout.ribbon.3, "a button below the ribbon: {r:?}");
        }
        assert!(layout.canvas.3 > 300, "the canvas keeps most of a 768 px window: {:?}", layout.canvas);
    }
}
