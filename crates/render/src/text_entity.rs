use super::{Bounds2, Builder, Color, Ctx, Drawing, Ink, Rgb, ink};

/// The text style of an entity (Standard defaults when missing).
pub(crate) fn text_style(d: &Drawing, name: &str) -> draftcraft_doc::TextStyle {
    d.text_style(name).cloned().unwrap_or_default()
}

/// The font a text style draws with: its font file (TrueType, or an SHX font found by name),
/// its big font and its vertical flag.
pub fn style_font(ts: &draftcraft_doc::TextStyle) -> draftcraft_fonts::TextFont {
    draftcraft_fonts::TextFont::resolve_style(&ts.font, &ts.big_font, ts.vertical)
}

/// The most characters of one text that are shaped and drawn: a DWG field holds 65,535, and a
/// longer text (a hostile file can hold a 100 MB line) would otherwise allocate hundreds of bytes
/// per character before any display budget applies. The rest of the text is not drawn.
pub const MAX_SHAPED_CHARS: usize = 65_536;

/// The first `MAX_SHAPED_CHARS` characters of a text value.
fn shaped_part(value: &str) -> &str {
    match value.char_indices().nth(MAX_SHAPED_CHARS) {
        Some((end, _)) => value.get(..end).unwrap_or(value),
        None => value,
    }
}

fn text_params(d: &Drawing, t: &draftcraft_doc::Text) -> (draftcraft_fonts::TextFont, draftcraft_fonts::TextParams) {
    let ts = text_style(d, &t.style);
    let (h, v) = align(t.halign, t.valign);
    let p = draftcraft_fonts::TextParams {
        insert: t.insert.xy(),
        align_pt: t.align_pt.map(|p| p.xy()),
        height: t.height,
        rotation: t.rotation,
        width_factor: t.width_factor,
        oblique: t.oblique,
        h,
        v,
        backwards: t.backwards,
        upside_down: t.upside_down,
    };
    (style_font(&ts), p)
}

/// Shape a TEXT / ATTRIB / ATTDEF with its style's font and generation flags.
pub fn place_text_entity(d: &Drawing, t: &draftcraft_doc::Text, value: &str) -> (draftcraft_fonts::Shaped, Bounds2) {
    let (font, p) = text_params(d, t);
    draftcraft_fonts::place(&font, shaped_part(value), &p)
}

/// The typographic box of a TEXT / ATTRIB / ATTDEF, turned with the text.
pub fn place_text_quad(d: &Drawing, t: &draftcraft_doc::Text, value: &str) -> [draftcraft_geom::Vec2; 4] {
    let (font, p) = text_params(d, t);
    draftcraft_fonts::place_with_quad(&font, shaped_part(value), &p).1
}

/// Lay out an MTEXT with its style's font.
pub fn layout_mtext_entity(d: &Drawing, t: &draftcraft_doc::MText) -> draftcraft_fonts::MTextLayout {
    let ts = text_style(d, &t.style);
    let params = draftcraft_fonts::MTextParams {
        insert: t.insert.xy(),
        height: t.height,
        width: t.width,
        attach: t.attach,
        rotation: t.rotation,
        line_spacing: t.line_spacing,
        line_spacing_exact: t.line_spacing_exact,
        font: style_font(&ts),
        width_factor: ts.width_factor,
        oblique: ts.oblique,
        columns: t.columns.as_ref().map(|c| draftcraft_fonts::MTextColumnSpec {
            dynamic: c.kind == draftcraft_doc::MTextColumnType::Dynamic,
            count: usize::from(c.count.max(1)),
            gutter: c.gutter,
            height: c.height,
            heights: if c.kind == draftcraft_doc::MTextColumnType::Dynamic && !c.auto_height { c.heights.clone() } else { Vec::new() },
            reversed: c.flow_reversed,
        }),
    };
    draftcraft_fonts::layout_mtext_with(&t.contents, &params)
}

/// The ink of a run of MTEXT: its inline colour (`\C0;` ByBlock and `\C256;` ByLayer drawn in the
/// block's or the layer's colour), else the object's `rgb`.
fn mtext_color(c: Option<draftcraft_fonts::MTextColor>, rgb: Ink, layer: Color, block: Color) -> Ink {
    match c {
        Some(draftcraft_fonts::MTextColor::Aci(0)) => ink(Color::ByBlock, layer, block),
        Some(draftcraft_fonts::MTextColor::Aci(256)) => ink(Color::ByLayer, layer, block),
        Some(draftcraft_fonts::MTextColor::Aci(i)) => {
            u8::try_from(i).ok().filter(|i| *i > 0).map(|i| ink(Color::Index(i), Color::Index(7), Color::Index(7))).unwrap_or(rgb)
        }
        Some(draftcraft_fonts::MTextColor::Rgb(v)) => {
            Ink { rgb: Rgb(((v >> 16) & 0xFF) as u8, ((v >> 8) & 0xFF) as u8, (v & 0xFF) as u8), aci7: false, aci: 0 }
        }
        None => rgb,
    }
}

pub(crate) fn mtext(b: &mut Builder, ctx: &Ctx, layer: &str, t: &draftcraft_doc::MText, rgb: Ink, lw: f32) {
    let l = layout_mtext_entity(ctx.d, t);
    let layer_name = if layer == "0" { ctx.block_layer.as_deref().unwrap_or("0") } else { layer };
    let layer_color = ctx.layer_color(layer_name).unwrap_or(Color::Index(7));
    if b.opts.fill
        && let Some(bg) = &t.background
        && (bg.mask & 0x03) != 0
        && let Some([p0, p1, p2, p3]) = mtext_bg_quad(ctx.d, t, &l, bg.scale)
    {
        let n = b.list.prims.len();
        let use_mask = (bg.mask & 2) != 0 || bg.color.is_none();
        let fill_ink = match bg.color {
            Some(c) if !use_mask => ink(c, layer_color, ctx.block_color),
            _ => Ink { rgb: Rgb(255, 255, 255), aci7: false, aci: 0 },
        };
        b.tris(ctx, fill_ink, &[p0, p1, p2, p0, p2, p3]);
        if use_mask && let Some(p) = b.list.prims.get_mut(n) {
            p.kind = super::Kind::Mask;
        }
    }
    for p in &l.pieces {
        b.shaped(ctx, mtext_color(p.color, rgb, layer_color, ctx.block_color), lw, &p.shaped);
    }
}

fn mtext_bg_quad(d: &Drawing, t: &draftcraft_doc::MText, l: &draftcraft_fonts::MTextLayout, scale: f64) -> Option<[draftcraft_geom::Vec2; 4]> {
    let rot = if t.rotation.is_finite() { t.rotation } else { 0.0 };
    let u_owned;
    let u = if rot == 0.0 {
        l
    } else {
        u_owned = layout_mtext_entity(d, &draftcraft_doc::MText { rotation: 0.0, background: None, ..t.clone() });
        &u_owned
    };
    let mut bounds = u.bounds;
    for q in u.strokes.iter().flatten() {
        if q.is_finite() {
            bounds.add(*q);
        }
    }
    if !(bounds.width().is_finite() && bounds.height().is_finite()) || bounds.width() <= 0.0 || bounds.height() <= 0.0 {
        return None;
    }
    let gap = (scale - 1.0).clamp(0.0, 4.0) * t.height.max(0.0);
    let (lo, hi) = (bounds.min - draftcraft_geom::Vec2::new(gap, gap), bounds.max + draftcraft_geom::Vec2::new(gap, gap));
    let at = t.insert.xy();
    let (x, y) = (draftcraft_geom::Vec2::from_angle(rot), draftcraft_geom::Vec2::from_angle(rot).perp());
    let turn = |p: draftcraft_geom::Vec2| at + x * (p.x - at.x) + y * (p.y - at.y);
    Some([turn(lo), turn(draftcraft_geom::Vec2::new(hi.x, lo.y)), turn(hi), turn(draftcraft_geom::Vec2::new(lo.x, hi.y))])
}

/// A TEXT's justification as the fonts' alignment (used where text is placed outside a build).
pub fn text_align(h: draftcraft_doc::HAlign, v: draftcraft_doc::VAlign) -> (draftcraft_fonts::Align, draftcraft_fonts::VAlign) {
    align(h, v)
}

fn align(h: draftcraft_doc::HAlign, v: draftcraft_doc::VAlign) -> (draftcraft_fonts::Align, draftcraft_fonts::VAlign) {
    use draftcraft_fonts::{Align as A, VAlign as V};
    let ha = match h {
        draftcraft_doc::HAlign::Left => A::Left,
        draftcraft_doc::HAlign::Center => A::Center,
        draftcraft_doc::HAlign::Right => A::Right,
        draftcraft_doc::HAlign::Aligned => A::Aligned,
        draftcraft_doc::HAlign::Middle => A::Middle,
        draftcraft_doc::HAlign::Fit => A::Fit,
    };
    let va = match v {
        draftcraft_doc::VAlign::Baseline => V::Baseline,
        draftcraft_doc::VAlign::Bottom => V::Bottom,
        draftcraft_doc::VAlign::Middle => V::Middle,
        draftcraft_doc::VAlign::Top => V::Top,
    };
    (ha, va)
}
