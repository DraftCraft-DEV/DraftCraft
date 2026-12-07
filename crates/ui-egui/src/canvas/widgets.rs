use super::draw::draw_list;
use super::grid::draw_grid;
use super::{CadApp, Color32, Pos2, Rect, Rgb, Shape, Stroke, Tokens, Xf, pos2, vec2};

pub(super) fn tile_rects(app: &CadApp, full: Rect) -> Vec<(Rect, draftcraft_engine::ModelTile)> {
    let x = |f: f64| full.left() + full.width() * f.clamp(0.0, 1.0) as f32;
    let y = |f: f64| full.bottom() - full.height() * f.clamp(0.0, 1.0) as f32;
    app.session
        .model_tiles()
        .into_iter()
        .map(|t| (Rect::from_min_max(pos2(x(t.min.x), y(t.max.y)), pos2(x(t.max.x), y(t.min.y))).shrink(1.0), t))
        .collect()
}

/// The world ↔ screen transform of a model tile drawn in `r`.
pub(super) fn tile_xf(r: Rect, tile: &draftcraft_engine::ModelTile) -> Xf {
    Xf { rect: r, center: tile.view.center, scale: f64::from(r.height()) / tile.view.height.max(1e-12), twist: tile.view.twist }
}

/// The tiles other than the current one (each with its own view, clipped to it), then the
/// tile borders: thin, and heavy around the current tile.
pub(super) fn draw_tiles(app: &CadApp, ui: &egui::Ui, tiles: &[(Rect, draftcraft_engine::ModelTile)]) {
    let t = Tokens::get();
    let bg = Rgb(t.canvas.r(), t.canvas.g(), t.canvas.b());
    for (i, (r, tile)) in tiles.iter().enumerate().filter(|(_, (r, tile))| !tile.active && r.width() >= 1.0 && r.height() >= 1.0) {
        // A tile in a 3D view (VPOINT, 3DORBIT… while it was current) shows the model in it.
        #[cfg(feature = "solids")]
        if let Some(v) = &tile.view3d {
            super::view3d::paint_tile(app, ui, *r, v, i);
            continue;
        }
        #[cfg(not(feature = "solids"))]
        let _ = i;
        let p = ui.painter_at(*r);
        let xf = tile_xf(*r, tile);
        p.rect_filled(*r, 0.0, t.canvas);
        draw_grid(app, &p, &xf);
        if let Some(list) = &app.canvas.list {
            draw_list(&p, &xf, list, bg, app.session.settings.lwdisplay);
        }
        viewport_label(&p, *r);
    }
    let p = ui.painter();
    for (r, tile) in tiles {
        let (w, c) = if tile.active { (2.0, t.accent) } else { (1.0, t.border) };
        p.rect_stroke(*r, 0.0, Stroke::new(w, c), egui::StrokeKind::Outside);
    }
}

/// A small padlock, drawn in code: body plus shackle.
pub(super) fn draw_lock(p: &egui::Painter, c: Pos2, color: Color32) {
    p.rect_filled(Rect::from_center_size(c + vec2(0.0, 1.5), vec2(7.0, 5.0)), 1.0, color);
    p.add(Shape::line(
        vec![pos2(c.x - 2.0, c.y - 1.0), pos2(c.x - 2.0, c.y - 4.0), pos2(c.x + 2.0, c.y - 4.0), pos2(c.x + 2.0, c.y - 1.0)],
        Stroke::new(1.2, color),
    ));
}

/// The UCS icon: its X and Y arms along the current UCS's axes, with a square at the corner for
/// the World UCS.
pub(super) fn draw_ucs_icon(p: &egui::Painter, at: &crate::viewcube::IconPlace) {
    let t = Tokens::get();
    let (o, x, y) = (at.origin, at.x, at.y);
    let arm = crate::viewcube::ARM;
    let st = Stroke::new(1.0, t.canvas_ink);
    p.line_segment([o, o + x * arm], st);
    p.line_segment([o, o + y * arm], st);
    if at.world {
        let h = 4.5;
        let square = vec![o + (x + y) * h, o + (x - y) * h, o - (x + y) * h, o - (x - y) * h];
        p.add(Shape::closed_line(square, st));
    }
    let f = egui::FontId::proportional(13.0);
    p.text(o + x * (arm + 10.0), egui::Align2::CENTER_CENTER, crate::tl!("X"), f.clone(), t.canvas_ink);
    p.text(o + y * (arm + 10.0), egui::Align2::CENTER_CENTER, crate::tl!("Y"), f, t.canvas_ink);
}

pub(super) fn viewport_label(p: &egui::Painter, rect: Rect) {
    let t = Tokens::get();
    let at = pos2(rect.left() + 10.0, rect.top() + 8.0);
    // The Windows viewport controls: [-][Top][2D Wireframe].
    let label = format!("[-][{}][{}]", crate::tl!("Top"), crate::tl!("2D Wireframe"));
    p.text(at, egui::Align2::LEFT_TOP, label, crate::theme::small(), t.canvas_ink);
}

pub(super) fn draw_viewcube(app: &mut CadApp, ui: &mut egui::Ui, rect: Rect) {
    let l = crate::viewcube::Layout::new(rect);
    let p = ui.painter_at(rect);
    // With 3D solids built in, the plan view shows the 3D cube turned to a top view, so a click
    // or a drag on it enters a 3D view (the plan cube could only zoom to the extents).
    #[cfg(feature = "solids")]
    let cube3d = app.session.plan_as_view3d();
    #[cfg(feature = "solids")]
    let l = if cube3d.is_some() { l.moved(egui::vec2(-8.0, 18.0)) } else { l };
    #[cfg(feature = "solids")]
    if let Some(v) = &cube3d {
        super::view3d_overlay::plan_cube(app, ui, rect, v, super::view3d::ORBIT_PER_POINT);
        crate::viewcube::pill(app, ui, &l);
    }
    #[cfg(feature = "solids")]
    let plain = cube3d.is_none();
    #[cfg(not(feature = "solids"))]
    let plain = true;
    if plain {
        crate::viewcube::show(app, ui, &l);
    }
    // UCS pill: the current UCS's name and a down chevron, drawn as lines rather than a "⌄"
    // glyph that a UI font may lack (it showed as a box, #1541).
    let pill = l.pill;
    p.rect_filled(pill, 8.0, Color32::from_rgb(0x48, 0x50, 0x5c));
    let ink = Tokens::DARK.canvas_ink;
    let label = p.layout_no_wrap(ucs_pill_text(app), crate::theme::small(), ink);
    let (gap, chevron) = (4.0, 6.0);
    let left = pill.center().x - (label.size().x + gap + chevron) / 2.0;
    let mid = pill.center().y;
    p.galley(pos2(left, mid - label.size().y / 2.0), label.clone(), ink);
    let x = left + label.size().x + gap;
    p.line(vec![pos2(x, mid - 1.5), pos2(x + chevron / 2.0, mid + 1.5), pos2(x + chevron, mid - 1.5)], Stroke::new(1.2, ink));
    navigation_bar(app, ui, rect, pill.bottom() + 18.0);
}

/// The ViewCube pill's label: WCS, or the current UCS's name (cut short); the menu arrow is drawn
/// beside it as lines (#1541).
fn ucs_pill_text(app: &CadApp) -> String {
    let (u, name) = app.session.ucs_named();
    if u.is_world() && name.is_empty() {
        return crate::tl!("WCS").to_string();
    }
    let n = if name.is_empty() { crate::tl!("Unnamed").to_string() } else { name };
    if n.chars().count() > 8 { n.chars().take(7).chain(std::iter::once('…')).collect() } else { n }
}

/// The navigation bar on the right edge under the ViewCube (Windows workspace): pan, zoom and
/// orbit tools in a slim vertical strip.
fn navigation_bar(app: &mut CadApp, ui: &mut egui::Ui, canvas: Rect, top: f32) {
    use crate::icons::{self, Icon};
    const TOOLS: &[(Icon, &str, &str)] = &[
        (Icon::Pan, "pan", "Pan"),
        (Icon::ZoomExtents, "zoom.extents", "Zoom Extents"),
        (Icon::ZoomWindow, "zoom.window", "Zoom Window"),
        (Icon::Orbit, "3dorbit", "Orbit"),
    ];
    let size = 26.0;
    let bar = Rect::from_min_size(pos2(canvas.right() - size - 8.0, top), vec2(size, 10.0 + TOOLS.len() as f32 * size));
    if bar.bottom() > canvas.bottom() - 60.0 {
        return;
    }
    let p = ui.painter_at(canvas);
    p.rect_filled(bar, 3.0, Color32::from_rgba_unmultiplied(0x48, 0x50, 0x5c, 200));
    p.hline(bar.x_range().shrink(6.0), bar.top() + 5.0, Stroke::new(1.0, Color32::from_rgb(0x7a, 0x82, 0x8e)));
    let mut clicked = None;
    for (i, (icon, cmd, tip)) in TOOLS.iter().enumerate() {
        let br = Rect::from_min_size(pos2(bar.left(), bar.top() + 10.0 + i as f32 * size), vec2(size, size));
        let resp = ui.interact(br, ui.scope_id().with(("navbar", *cmd)), egui::Sense::click());
        if resp.hovered() {
            p.rect_filled(br.shrink(1.0), 2.0, Color32::from_rgb(0x5c, 0x67, 0x7c));
        }
        icons::paint(&p, br.shrink(5.0), *icon, false);
        icons::describe_control(ui, &resp, tip, None, false);
        if resp.on_hover_text(crate::i18n::t(tip)).clicked() {
            clicked = Some(*cmd);
        }
    }
    if let Some(cmd) = clicked {
        app.start(cmd);
    }
}
