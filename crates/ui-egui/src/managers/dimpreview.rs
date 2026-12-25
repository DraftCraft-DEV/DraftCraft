//! The Dimension Style dialog's preview: a linear, an angular and a radius dimension drawn by the
//! real dimension renderer (arrowheads, the style's font, stacked fractions, tolerances and
//! alternate units, DIMCLRD, DIMCLRE and DIMCLRT), beside the geometry they measure, scaled to
//! fit. The linear one shows the same length whatever the drawing's units (2'-10 7/16", 874.7 mm),
//! so the numbers read as the style formats them.

use draftcraft_color::Color;
use draftcraft_doc::dimunits::{DrawingUnit, LengthUnit};
use draftcraft_doc::{DimKind, DimStyle, Dimension, Drawing};
use draftcraft_geom::{Bounds2, Vec2, Vec3};
use draftcraft_render::{DimGeometry, LineRole};
use egui::{Color32, Sense, Stroke, pos2, vec2};

use crate::theme::Tokens;

/// The linear sample's length, in inches: 2'-10 7/16", exact in sixteenths.
const SAMPLE_INCHES: f64 = 34.4375;

/// The sample dimensions and the part geometry they measure (faint lines and the circle), in
/// drawing units.
pub(super) struct Sample {
    pub dims: Vec<DimGeometry>,
    pub part: Vec<Vec<Vec2>>,
}

fn dimension(kind: DimKind, defpt: Vec2, p13: Vec2, p14: Vec2, p15: Vec2, style: &str) -> Dimension {
    let v = |p: Vec2| Vec3::new(p.x, p.y, 0.0);
    Dimension {
        kind,
        defpt: v(defpt),
        text_mid: v(defpt),
        p13: v(p13),
        p14: v(p14),
        p15: v(p15),
        p16: Vec3::ZERO,
        text: String::new(),
        style: style.to_string(),
        measurement: 0.0,
        text_rotation: 0.0,
        user_text_pos: false,
        block: None,
        insertion_point: Vec3::ZERO,
        overrides: serde_json::Map::new(),
        assoc: Vec::new(),
        marks: Default::default(),
    }
}

/// The samples for style `st` in drawing `d` (its text styles give the font), whose length unit
/// is `drawing`.
pub(super) fn sample(d: &Drawing, st: &DimStyle, drawing: impl Into<DrawingUnit>) -> Sample {
    let scale = if st.scale.is_finite() && st.scale > 0.0 { st.scale } else { 1.0 };
    let th = Some(st.text_height * scale).filter(|h| h.is_finite() && *h > 0.0).unwrap_or(0.18);
    // Laid out in text heights, so text and lines keep their proportions; the scale factor makes
    // the linear sample read the sample length.
    let len = 14.0 * th;
    let measured = SAMPLE_INCHES * LengthUnit::Inch.factor_to(drawing.into().unit);
    let mut s = st.clone();
    let factor = st.linear_factor * measured / len;
    if factor.is_finite() && factor != 0.0 {
        s.linear_factor = factor;
    }
    let font = draftcraft_render::dim_text(d, &s);
    let at = |x: f64, y: f64| Vec2::new(x * th, y * th);
    let polar = |c: Vec2, r: f64, deg: f64| c + Vec2::new(deg.to_radians().cos(), deg.to_radians().sin()) * (r * th);
    let o = Vec2::new(0.0, 0.0);
    let linear = dimension(DimKind::Linear { rotation: 0.0 }, at(0.0, 5.0), o, at(14.0, 0.0), o, &s.name);
    let vertex = at(18.0, 0.0);
    let angular = dimension(DimKind::Angular3P, polar(vertex, 6.0, 25.0), polar(vertex, 8.0, 0.0), polar(vertex, 8.0, 50.0), vertex, &s.name);
    let center = at(34.0, 2.5);
    let radius = dimension(DimKind::Radius, center, o, o, polar(center, 3.5, 45.0), &s.name);
    let dims = [linear, angular, radius].iter().map(|dm| draftcraft_render::dimension_geometry_with(dm, &s, 1.0, &font)).collect();
    let circle = (0..=64).map(|i| polar(center, 3.5, f64::from(i) * 360.0 / 64.0)).collect();
    let part = vec![vec![o, at(14.0, 0.0)], vec![polar(vertex, 9.0, 0.0), vertex, polar(vertex, 9.0, 50.0)], circle];
    Sample { dims, part }
}

/// The colour of a dimension part (DIMCLRD, DIMCLRE, DIMCLRT): its own colour, else the
/// white-or-black `white` (ByLayer, ByBlock, ACI 7).
fn ink(c: Color, white: Color32) -> Color32 {
    match c {
        Color::Index(i) if !matches!(i, 0 | 7) => {
            let rgb = draftcraft_color::aci_rgb(i);
            Color32::from_rgb(rgb.0, rgb.1, rgb.2)
        }
        Color::True(rgb) => Color32::from_rgb(rgb.0, rgb.1, rgb.2),
        _ => white,
    }
}

/// Draw the preview of `st` in a `height`-point box as wide as the space left.
pub(super) fn show(ui: &mut egui::Ui, d: &Drawing, st: &DimStyle, drawing: DrawingUnit, height: f32) {
    let t = Tokens::get();
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width().max(200.0), height), Sense::hover());
    ui.painter().rect_filled(r, 3.0, t.canvas);
    let s = sample(d, st, drawing);
    let mut all = Bounds2::EMPTY;
    let lines = s.dims.iter().flat_map(|g| g.lines.iter().chain(&g.fills).chain(&g.text).chain(g.text_glyphs.iter().flatten()));
    for p in lines.chain(&s.part).flatten() {
        if p.is_finite() {
            all.add(*p);
        }
    }
    if all.is_empty() {
        return;
    }
    // Room for the stroke widths and the last glyph's ink beyond its outline.
    let margin = 14.0;
    let k = (f64::from(r.width() - 2.0 * margin) / all.width().max(1e-9)).min(f64::from(r.height() - 2.0 * margin) / all.height().max(1e-9));
    if !(k.is_finite() && k > 0.0) {
        return;
    }
    // Centred, with y up as in the drawing.
    let (cx, cy) = (all.min.x + all.width() / 2.0, all.min.y + all.height() / 2.0);
    // A point that is not finite (a hostile DIMTXT times DIMSCALE overflows) is left out.
    let to = |v: Vec2| {
        let q = pos2(r.center().x + ((v.x - cx) * k) as f32, r.center().y - ((v.y - cy) * k) as f32);
        (v.is_finite() && q.x.is_finite() && q.y.is_finite()).then_some(q)
    };
    let polyline = |l: &[Vec2]| -> Vec<egui::Pos2> { l.iter().filter_map(|v| to(*v)).collect() };
    let p = ui.painter().with_clip_rect(r);
    let faint = Stroke::new(1.0, t.canvas_ink.gamma_multiply(0.6));
    // ACI 7, ByLayer and ByBlock: white on a dark background, black on a light one.
    let light = u32::from(t.canvas.r()) + u32::from(t.canvas.g()) + u32::from(t.canvas.b()) > 3 * 128;
    let white = if light { Color32::from_gray(20) } else { Color32::from_gray(235) };
    for l in &s.part {
        p.add(egui::Shape::line(polyline(l), faint));
    }
    let mut mesh = egui::Mesh::default();
    let mut tri = |pts: &[Vec2], color: Color32| {
        for [v0, v1, v2] in pts.as_chunks::<3>().0 {
            let base = u32::try_from(mesh.vertices.len()).unwrap_or(u32::MAX);
            if base > u32::MAX - 3 {
                return;
            }
            let (Some(a), Some(b), Some(c)) = (to(*v0), to(*v1), to(*v2)) else { continue };
            for v in [a, b, c] {
                mesh.colored_vertex(v, color);
            }
            mesh.add_triangle(base, base + 1, base + 2);
        }
    };
    for g in &s.dims {
        let dim_ink = ink(st.dim_line_color, white);
        let ext_ink = ink(st.ext_line_color, white);
        let text_ink = ink(st.text_color, white);
        for (l, role) in g.lines.iter().zip(&g.line_roles) {
            let c = if *role == LineRole::Ext { ext_ink } else { dim_ink };
            p.add(egui::Shape::line(polyline(l), Stroke::new(1.2, c)));
        }
        for f in &g.fills {
            tri(f, dim_ink);
        }
        for l in &g.text {
            p.add(egui::Shape::line(polyline(l), Stroke::new(1.0, text_ink)));
        }
        for glyph in &g.text_glyphs {
            tri(&draftcraft_render::triangulate_evenodd(glyph), text_ink);
        }
    }
    p.add(egui::Shape::mesh(mesh));
}

#[cfg(test)]
mod tests {
    use super::*;
    use draftcraft_doc::dimunits::preset_by_id;

    #[test]
    fn the_preview_draws_a_linear_an_angular_and_a_radius_dimension_as_the_style_formats_them() {
        let d = Drawing::default();
        let mut st = DimStyle::default();
        let s = sample(&d, &st, LengthUnit::Inch);
        assert_eq!(s.dims.len(), 3);
        assert!(s.dims.iter().all(|g| !g.lines.is_empty() && !(g.text.is_empty() && g.text_glyphs.is_empty())), "lines and text for each");
        assert_eq!(s.dims.first().map(|g| g.value.as_str()), Some("34.4375"));
        assert_eq!(s.dims.get(1).map(|g| g.value.as_str()), Some("50°"));
        // Architectural: the same length in feet and inches, with a stacked fraction.
        preset_by_id("architectural").unwrap().apply(&mut st, LengthUnit::Millimeter);
        let s = sample(&d, &st, LengthUnit::Millimeter);
        let linear = s.dims.first().unwrap();
        assert_eq!(linear.value, "2'-10 7/16\"");
        assert!(linear.mtext.contains("\\S"), "a stacked fraction: {}", linear.mtext);
        assert!(s.dims.get(2).unwrap().value.starts_with('R'));
        // Millimeters with the unit shown, in an inch drawing.
        preset_by_id("millimeters").unwrap().apply(&mut st, LengthUnit::Inch);
        assert_eq!(sample(&d, &st, LengthUnit::Inch).dims.first().map(|g| g.value.clone()).as_deref(), Some("874.7 mm"));
    }

    #[test]
    fn hostile_styles_draw_nothing_rather_than_panic() {
        let d = Drawing::default();
        for st in [
            DimStyle { text_height: f64::NAN, ..DimStyle::default() },
            DimStyle { scale: 0.0, text_height: 0.0, ..DimStyle::default() },
            DimStyle { linear_factor: 0.0, ..DimStyle::default() },
            DimStyle { linear_factor: f64::INFINITY, ..DimStyle::default() },
            DimStyle { text_height: 1e300, scale: 1e300, ..DimStyle::default() },
            DimStyle { text_height: f64::MAX, ..DimStyle::default() },
        ] {
            let _ = sample(&d, &st, LengthUnit::Millimeter);
            // And drawn in a frame: no point that is not finite reaches egui.
            let ctx = egui::Context::default();
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| show(ui, &d, &st, LengthUnit::Millimeter.into(), 120.0));
            out.textures_delta.clear();
            let _ = ctx.tessellate(out.shapes, out.pixels_per_point);
        }
    }
}
