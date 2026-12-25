//! Properties: per-object property edits, current properties, CHPROP, MATCHPROP, linetypes, units,
//! RENAME.

mod change;
mod chprop;
mod dash_dimstyle;
mod dash_units;
mod matchprop;
mod rename;

pub use matchprop::MatchProps;

use std::collections::HashMap;

use draftcraft_color::Color;
use draftcraft_doc::{EntityKind, HAlign, Handle, Lineweight, Text, Transparency, VAlign};
use draftcraft_geom::{Vec2, Vec3};
use serde_json::{Value, json};

use super::{CommandSpec, always, bad, bool_or, f64_req, find_command, ok, point_req, point_value, str_param, targets};

use crate::{Accept, Input, Interactive, Prompt, Result, Session, Step};

pub fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("properties", "Properties", run_get).menu(&["Modify", "Properties"]).alias(&["pr", "props", "ch"]).params("{handles?} → properties of the selection").noundo(),
        CommandSpec::new("properties.set", "Set Properties", run_set).params("{handles?, layer?, color?, linetype?, lineweight?, ltscale?, thickness?, transparency?: \"ByLayer\" | \"ByBlock\" | 0..90, visible?, <geometry fields: radius, center, start, end, text, height, rotation…>; text: textStyle?, justify? (Left | Center | Right | Align | Middle | Fit | TL | TC | TR | ML | MC | MR | BL | BC | BR: the point the text is placed by stays, the text moves; Align and Fit end the text's width as drawn from it), oblique? (degrees, -85 to 85), backwards?, upsideDown?; mtext: textStyle?, justify? (TL … BR: the attachment point; the insertion point stays); dimensions: textOverride, dimStyle, textHeight, arrowSize, dimScale, precision, textStyle, unitFormat: 1-6 (DIMLUNIT), fractionFormat: 0-2 (DIMFRAC), unitMark: \"\" | \"\\\"\" | \" in\" | \"'\" | \" ft\" | \" mm\" | \" cm\" | \" m\" (after the measurement, DIMPOST), toleranceMethod: none | symmetrical | deviation | limits | basic (per-dimension overrides); conic splines: rho (0 < rho < 1: under 0.5 an ellipse, 0.5 a parabola, over 0.5 a hyperbola)}"),
        CommandSpec::new("chprop", "Change Properties", run_set)
            .params("as properties.set, leaving out objects on locked layers → {changed, locked} (the command line asks Color, LAyer, LType, ltScale, LWeight, Thickness and TRansparency in turn)")
            .interactive(|_| Ok(Box::new(chprop::ChpropM::new()))),
        CommandSpec::new("change", "Change", change::run_change)
            .alias(&["-ch"])
            .params("{handles?, point?: [x, y], elevation?} → {changed, ignored, differingZ, detachedHatches, locked}: the point moves the nearer end of each line to it (level or plumb with the other end under ORTHOMODE) and, when it is the one object, passes a circle through it or places a text, attribute definition or block reference at it (`ignored` otherwise); `elevation` sets the z of objects whose points share one (`differingZ` otherwise); objects on locked layers are left out (the command line asks Specify change point or [Properties], then about each circle, text, attribute definition and block reference in turn)")
            .interactive(|_| Ok(Box::new(change::ChangeM::new()))),
        CommandSpec::new("matchprop", "Match Properties", matchprop::run_matchprop)
            .menu(&["Modify", "Match Properties"])
            .alias(&["ma", "painter"])
            .params("{source, targets?: [hex] (default: selection), properties?: [name] | {name: bool} (default: all; names: color, layer, linetype, ltscale, lineweight, transparency, thickness, plotStyle, dimension, text, hatch, polyline, viewport, table, multileader)} → {changed}")
            .interactive(|_| Ok(Box::new(matchprop::MatchPropM::new()))),
        CommandSpec::new("color", "Color...", run_color).menu(&["Format", "Color..."]).alias(&["col", "colour"]).params("{color: \"ByLayer\" | \"red\" | 1..255 | \"r,g,b\"}"),
        CommandSpec::new("linetype", "Linetype...", run_linetype).menu(&["Format", "Linetype..."]).alias(&["lt", "ltype"]).params("{current?: name, load?: name | \"*\" (with a file: comma-separated names, wildcards), file?: path to a .lin file | text?: its contents, reload?: bool}"),
        CommandSpec::new("hatch.patterns", "Hatch Patterns", super::hatch::run_patterns)
            .params("{file?: path to a .pat file | text?: its contents, clear?: bool} → {standard, user, added, warnings} (HATCH also takes patternFile | patternText)")
            .enabled(always)
            .noundo(),
        CommandSpec::new("-linetype", "Linetype", run_linetype).params("{current?, load?, file? | text?, reload?} (as LINETYPE)").interactive(|_| Ok(Box::new(linfile::DashLinetype::new()))),
        CommandSpec::new("lweight", "Lineweight...", run_lweight).menu(&["Format", "Lineweight..."]).alias(&["lw", "lineweight"]).params("{lineweight: mm | ByLayer}"),
        CommandSpec::new("ltscale", "Linetype Scale", run_ltscale).alias(&["lts"]).params("{scale}").interactive(|_| Ok(Box::new(LtscaleM))),
        CommandSpec::new("units", "Units...", run_units).menu(&["Format", "Units..."]).alias(&["un"]).params("{lunits?: 1..5, luprec?: 0..8, aunits?: 0..4, auprec?: 0..8, insunits?}"),
        CommandSpec::new("-units", "Units", run_units).alias(&["-un"]).params("(as UNITS)").interactive(|_| Ok(Box::new(dash_units::DashUnits::default()))),
        CommandSpec::new("thickness", "Thickness", run_thickness)
            .menu(&["Format", "Thickness"])
            .params("{thickness} (THICKNESS: the 3D thickness given to new lines, arcs, circles, points and polylines; may be negative) → {thickness}")
            .transparent()
            .interactive(|_| Ok(Box::new(ThicknessM))),
        CommandSpec::new("limits", "Drawing Limits", run_limits).menu(&["Format", "Drawing Limits"]).params("{min: [x,y], max: [x,y]}"),
        CommandSpec::new("style", "Text Style...", run_style)
            .menu(&["Format", "Text Style..."])
            .alias(&["st"])
            .params("{name, font?, bigFont?, height?, widthFactor?, oblique? (degrees), backwards?, upsideDown?, vertical?, annotative?, current?} → styles"),
        CommandSpec::new("style.list", "List Text Styles", run_style_list).params("{} → text styles").noundo(),
        CommandSpec::new("style.rename", "Rename Text Style", run_style_rename).params("{from, to}"),
        CommandSpec::new("style.delete", "Delete Text Style", run_style_delete).params("{name} (not Standard, the current style or one in use)"),
        CommandSpec::new("style.current", "Set Current Text Style", run_style_current).params("{name}"),
        CommandSpec::new("dimstyle", "Dimension Style...", run_dimstyle)
            .menu(&["Format", "Dimension Style..."])
            .alias(&["d", "dst", "ddim"])
            .params("{name, current?, unitsPreset?: architectural | architectural-from-mm | fractional-inches | decimal-inches | decimal-inches-mark | feet-decimal-inches | decimal-feet | millimeters | millimeters-plain | centimeters | meters, altUnitsPreset?: millimeters | millimeters-plain | centimeters | meters | decimal-inches | fractional-inches | architectural (a preset sets the unit format, precision, zero suppression, unit mark and scale factor in one go, from the drawing's units), <style fields or DIM* variables, e.g. arrowSize / DIMASZ, DIMTSZ, DIMBLK, DIMTAD, DIMLUNIT…>} → styles"),
        CommandSpec::new("dimstyle.dimension", "Dimension Style...", run_dimstyle).menu(&["Dimension", "Dimension Style..."]).params("same as `dimstyle`"),
        CommandSpec::new("dimstyle.list", "List Dimension Styles", run_dimstyle_list).params("{name?} → styles (with all variables for `name`)").noundo(),
        CommandSpec::new("dimstyle.rename", "Rename Dimension Style", run_dimstyle_rename).params("{from, to}"),
        CommandSpec::new("dimstyle.delete", "Delete Dimension Style", run_dimstyle_delete).params("{name} (not Standard, the current style or one in use)"),
        CommandSpec::new("dimstyle.current", "Set Current Dimension Style", run_dimstyle_current).params("{name}"),
        CommandSpec::new("-dimstyle", "Dimension Style", dash_dimstyle::run)
            .params("{option: save|restore|status|apply|list (default restore), name? (save, restore), handles? (apply; default the selection)}")
            .interactive(|_| Ok(Box::new(dash_dimstyle::DashDimStyle::default()))),
        CommandSpec::new("dimstyle.override", "Dimension Style Override", dim_override)
            .params("{handles?, <style fields or DIM* variables: values>, clear?: bool} (per-dimension overrides)"),
        CommandSpec::new("tablestyle", "Table Style...", run_tablestyle)
            .menu(&["Format", "Table Style..."])
            .alias(&["ts"])
            .params("{name, textHeight?, margin?, title?, header?, current?, cellStyle?: {name, …} (see tablestyle.cellstyle)} → styles"),
        CommandSpec::new("mleaderstyle", "Multileader Style...", run_mleaderstyle)
            .menu(&["Format", "Multileader Style..."])
            .alias(&["mls"])
            .params("{name, arrowSize?, textHeight?, landingGap?, dogleg?, textStyle?, annotative?, current?} → styles"),
        CommandSpec::new("ddptype", "Point Style...", run_ptype)
            .menu(&["Format", "Point Style..."])
            .alias(&["ptype"])
            .params("{pdmode, pdsize}"),
        CommandSpec::new("rename", "Rename...", run_rename)
            .menu(&["Format", "Rename..."])
            .alias(&["ren", "-rename"])
            .params("{table: layer|linetype|style|dimstyle|block|mleaderstyle|tablestyle|view|ucs, from, to}")
            .interactive(|_| Ok(Box::new(rename::RenameM::default()))),
    ]
}

pub(super) fn entity_props(d: &draftcraft_doc::Drawing, e: &draftcraft_doc::Entity) -> Value {
    let mut v = json!({
        "handle": e.handle.hex(),
        "type": e.kind.type_name(),
        "layer": e.common.layer,
        "color": e.common.color.name(),
        "linetype": e.common.linetype,
        "lineweight": e.common.lineweight.name(),
        "ltscale": e.common.ltscale,
        "transparency": transparency_value(e.common.transparency),
        "thickness": e.common.thickness,
        "visible": e.common.visible,
    });
    if draftcraft_doc::can_be_annotative(&e.kind)
        && let Some(o) = v.as_object_mut()
    {
        o.insert("annotative".into(), json!(draftcraft_doc::is_annotative(e)));
        o.insert("annotativeScales".into(), json!(e.common.anno_scales.iter().map(|s| s.name.clone()).collect::<Vec<_>>()));
    }
    let geo = serde_json::to_value(&e.kind).unwrap_or(Value::Null);
    if let (Some(o), Some(g)) = (v.as_object_mut(), geo.as_object()) {
        o.insert("geometry".into(), Value::Object(g.clone()));
        let b = draftcraft_doc::entity_bounds(d, e, 0);
        if !b.is_empty() {
            o.insert("bounds".into(), json!([[b.min.x, b.min.y], [b.max.x, b.max.y]]));
        }
        match &e.kind {
            EntityKind::Line(l) => {
                o.insert("length".into(), json!(l.a.xy().dist(l.b.xy())));
                o.insert("angle".into(), json!(l.a.xy().angle_to(l.b.xy()).to_degrees()));
            }
            EntityKind::Circle(c) => {
                o.insert("diameter".into(), json!(c.radius * 2.0));
                o.insert("circumference".into(), json!(c.radius * draftcraft_geom::TAU));
                o.insert("area".into(), json!(c.radius * c.radius * draftcraft_geom::PI));
            }
            EntityKind::Arc(a) => {
                o.insert("arcLength".into(), json!(a.radius * draftcraft_geom::ccw_sweep(a.start, a.end)));
                o.insert("totalAngle".into(), json!(draftcraft_geom::ccw_sweep(a.start, a.end).to_degrees()));
            }
            EntityKind::LwPolyline(p) => {
                let pl = draftcraft_geom::Polyline { vertices: p.vertices.clone(), closed: p.closed };
                o.insert("length".into(), json!(pl.len()));
                if p.closed {
                    o.insert("area".into(), json!(pl.area().abs()));
                }
            }
            EntityKind::Solid3d(so) => {
                o.insert("faces".into(), json!(so.faces));
                o.insert("edges".into(), json!(so.edges));
                o.insert("volume".into(), json!(so.volume));
            }
            EntityKind::Spline(sp) => {
                // A conic arc (CONIC's rational quadratic spline) shows its shape.
                if let Some(rho) = sp.conic_rho() {
                    o.insert("rho".into(), json!(rho));
                }
            }
            _ => {}
        }
    }
    v
}

fn run_get(s: &mut Session, p: &Value) -> Result<Value> {
    let hs = targets(s, p)?;
    let d = s.doc()?;
    if hs.is_empty() {
        let h = &d.header;
        return Ok(json!({
            "selection": "No selection",
            "color": Color::from_aci(h.i64("CECOLOR", 256) as i16).name(),
            "layer": h.str("CLAYER", "0"),
            "linetype": h.str("CELTYPE", "ByLayer"),
            "linetypeScale": h.f64("CELTSCALE", 1.0),
            "lineweight": Lineweight::from_dxf(h.i64("CELWEIGHT", -1) as i16).name(),
            "textStyle": h.str("TEXTSTYLE", "Standard"),
            "dimStyle": h.str("DIMSTYLE", "Standard"),
            "textHeight": h.f64("TEXTSIZE", 0.2),
        }));
    }
    let ents: Vec<Value> = hs.iter().filter_map(|h| d.entity(*h).map(|e| entity_props(d, e))).collect();
    Ok(json!({ "count": ents.len(), "objects": ents }))
}

fn parse_color(v: &Value) -> Option<Color> {
    v.as_str()
        .and_then(Color::parse)
        .or_else(|| v.as_i64().filter(|i| (0..=256).contains(i)).and_then(|i| i16::try_from(i).ok()).map(Color::from_aci))
}

/// A transparency as JSON, in the form `properties.set` takes: "ByLayer", "ByBlock" or a percentage.
pub(super) fn transparency_value(t: Transparency) -> Value {
    match t {
        Transparency::Percent(p) => json!(p),
        other => json!(other.name()),
    }
}

/// "ByLayer", "ByBlock" or a percentage 0..=90 (a number, or a string such as "50" or "50%").
fn parse_transparency(v: &Value) -> Option<Transparency> {
    let pct = match v.as_str() {
        Some(s) if s.trim().eq_ignore_ascii_case("bylayer") => return Some(Transparency::ByLayer),
        Some(s) if s.trim().eq_ignore_ascii_case("byblock") => return Some(Transparency::ByBlock),
        Some(s) => s.trim().trim_end_matches('%').trim_end().parse::<f64>().ok()?,
        None => v.as_f64()?,
    };
    (pct.is_finite() && (0.0..=90.0).contains(&pct)).then(|| Transparency::Percent(pct.round() as u8))
}

fn set_xy(p: &mut Vec3, v: &Value) {
    if let Some(q) = point_value(v) {
        p.x = q.x;
        p.y = q.y;
    }
}

/// The objects `properties.set` leaves alone, as CHPROP, MATCHPROP and MOVE do: those on locked
/// layers. (During an in-place reference edit the session refuses the edit instead.)
#[derive(Default)]
struct LeftOut {
    locked: usize,
}

impl LeftOut {
    /// `hs` without the objects on locked layers, and how many those were.
    fn split(s: &Session, hs: Vec<Handle>) -> (Vec<Handle>, LeftOut) {
        let mut out = LeftOut::default();
        let hs = hs
            .into_iter()
            .filter(|h| {
                let locked = super::curves::is_locked(s, *h);
                if locked {
                    out.locked += 1;
                }
                !locked
            })
            .collect();
        (hs, out)
    }

    /// `{changed, locked}`, and a message saying how many were left out when any were.
    fn result(&self, changed: usize) -> Value {
        let mut note = match self.locked {
            0 => String::new(),
            1 => "1 object was on a locked layer.".to_string(),
            n => format!("{n} objects were on a locked layer."),
        };
        if changed == 0 && !note.is_empty() {
            note.push_str(" Nothing was changed.");
        }
        let mut r = json!({ "changed": changed, "locked": self.locked });
        if !note.is_empty()
            && let Some(o) = r.as_object_mut()
        {
            o.insert("message".into(), json!(note));
        }
        r
    }
}

fn run_set(s: &mut Session, p: &Value) -> Result<Value> {
    let hs = targets(s, p)?;
    if hs.is_empty() {
        return Err(bad("properties.set", "nothing selected"));
    }
    let (hs, left_out) = LeftOut::split(s, hs);
    let color = p.get("color").map(|c| parse_color(c).ok_or_else(|| bad("properties.set", "bad colour"))).transpose()?;
    let transparency = p
        .get("transparency")
        .map(|v| parse_transparency(v).ok_or_else(|| bad("properties.set", "transparency must be ByLayer, ByBlock or a percentage from 0 to 90")))
        .transpose()?;
    let thickness = p
        .get("thickness")
        .map(|v| v.as_f64().filter(|x| x.is_finite()).ok_or_else(|| bad("properties.set", "thickness must be a finite number")))
        .transpose()?;
    let lw = p.get("lineweight").map(|v| super::layer::parse_lw(v).ok_or_else(|| bad("properties.set", "bad lineweight"))).transpose()?;
    let hs = super::modify::without_unchangeable(s, &hs, proxy_flags_needed(p))?;
    if hs.is_empty() {
        // Every object was on a locked layer: the drawing stays as it was, with no undo step.
        return Ok(left_out.result(0));
    }
    if let Some(r) = p.get("rho").filter(|v| !v.is_null()) {
        check_rho(s, &hs, r)?;
    }
    let d = s.doc_mut()?;
    // An explicit object linetype must be ByLayer, ByBlock or a loaded definition (as `linetype current` requires).
    let linetype = str_param(p, "linetype")
        .map(|n| {
            if n.eq_ignore_ascii_case("ByLayer") || n.eq_ignore_ascii_case("ByBlock") {
                Ok(n.to_string())
            } else {
                d.linetype(n).map(|t| t.name.clone()).ok_or_else(|| bad("properties.set", format!("linetype `{n}` is not loaded")))
            }
        })
        .transpose()?;
    if let Some(l) = str_param(p, "layer") {
        d.ensure_layer(l);
    }
    let dim_style = str_param(p, "dimStyle")
        .map(|n| {
            d.dim_style(n).map(|st| (st.name.clone(), st.annotative)).ok_or_else(|| bad("properties.set", format!("dimension style `{n}` not found")))
        })
        .transpose()?;
    let text_style = str_param(p, "textStyle")
        .map(|n| {
            d.text_style(n).map(|st| (st.name.clone(), st.annotative)).ok_or_else(|| bad("properties.set", format!("text style `{n}` not found")))
        })
        .transpose()?;
    let mleader_style = str_param(p, "mleaderStyle")
        .map(|n| {
            d.mleader_styles
                .iter()
                .find(|s| s.name.eq_ignore_ascii_case(n))
                .map(|st| (st.name.clone(), st.annotative))
                .ok_or_else(|| bad("properties.set", format!("multileader style `{n}` not found")))
        })
        .transpose()?;
    let dim_over = dim_overrides(p)?;
    let dim_formats = dim_format_overrides(d, &hs, p, text_style.as_ref())?;
    let justify = Justify::param(p)?;
    // TEXT made aligned or fit: its width as drawn, before anything changes.
    let widths: HashMap<Handle, f64> = match justify {
        Some(j) if matches!(j.text.0, HAlign::Aligned | HAlign::Fit) => hs
            .iter()
            .filter_map(|h| match &d.entity(*h)?.kind {
                EntityKind::Text(t) => Some((*h, super::text_justify::drawn_width(d, t))),
                _ => None,
            })
            .collect(),
        _ => HashMap::new(),
    };
    let anno_scale = d.current_anno_scale();
    let common = CommonEntityProperties { anno_scale: &anno_scale, color, linetype: linetype.as_deref(), lineweight: lw, transparency, thickness };
    for h in &hs {
        let mut over = dim_over.clone();
        if let Some(own) = dim_formats.get(h) {
            over.extend(own.clone());
        }
        let text = TextEdits { style: text_style.as_ref(), justify, width: widths.get(h).copied() };
        d.modify_entity(*h, |e| {
            set_common_properties(e, p, &common);
            apply_kind_properties(e, p, dim_style.as_ref(), &text, mleader_style.as_ref(), &over, common.anno_scale);
        })?;
    }
    Ok(left_out.result(hs.len()))
}

/// The proxy capability flags an object of another application needs to take the changes `p`
/// asks for (see `modify::changeable`): its colour, layer, linetype, linetype scale, lineweight
/// and visibility each have one; any other change (transparency, thickness, annotative, or a
/// property only some kinds of object have) has none.
fn proxy_flags_needed(p: &Value) -> u32 {
    use draftcraft_doc::{
        PROXY_COLOR_CHANGE_ALLOWED, PROXY_LAYER_CHANGE_ALLOWED, PROXY_LINETYPE_CHANGE_ALLOWED, PROXY_LINEWEIGHT_CHANGE_ALLOWED,
        PROXY_LTSCALE_CHANGE_ALLOWED, PROXY_VISIBILITY_CHANGE_ALLOWED,
    };
    let Some(o) = p.as_object() else { return 0 };
    o.keys().fold(0, |need, k| {
        need | match k.as_str() {
            "handle" | "handles" => 0,
            "color" => PROXY_COLOR_CHANGE_ALLOWED,
            "layer" => PROXY_LAYER_CHANGE_ALLOWED,
            "linetype" => PROXY_LINETYPE_CHANGE_ALLOWED,
            "ltscale" => PROXY_LTSCALE_CHANGE_ALLOWED,
            "lineweight" => PROXY_LINEWEIGHT_CHANGE_ALLOWED,
            "visible" => PROXY_VISIBILITY_CHANGE_ALLOWED,
            _ => super::modify::NO_PROXY_FLAG,
        }
    })
}

/// A justification given to `properties.set`: TEXT's, and the MTEXT attachment (1..=9) when it
/// names one of the nine (TL to BR).
#[derive(Clone, Copy, Debug)]
struct Justify {
    text: (HAlign, VAlign),
    attach: Option<u8>,
}

impl Justify {
    /// `justify`, when given: a justification TEXT takes (L, C, R, A, M, F, TL to BR, or their
    /// names), or an error.
    fn param(p: &Value) -> Result<Option<Justify>> {
        let Some(v) = p.get("justify").filter(|v| !v.is_null()) else { return Ok(None) };
        let unknown = || {
            bad("properties.set", format!("unknown justification {v}: Left, Center, Right, Align, Middle, Fit, TL, TC, TR, ML, MC, MR, BL, BC or BR"))
        };
        let name = v.as_str().ok_or_else(unknown)?;
        let text = super::draw::justify(name.trim()).ok_or_else(unknown)?;
        Ok(Some(Justify { text, attach: super::mtext_opts::attach_code(name) }))
    }
}

/// What `properties.set` changes in a TEXT or an MTEXT besides its geometry: its style, and its
/// justification with, for TEXT made aligned or fit, its width as drawn.
struct TextEdits<'a> {
    style: Option<&'a (String, bool)>,
    justify: Option<Justify>,
    width: Option<f64>,
}

/// Give TEXT a justification. It keeps the point it is placed by, so the text moves (as
/// AutoCAD's Properties Justify does); aligned and fit text then end `width` (the text's width as
/// drawn) along the text from it. Between aligned and fit the two points stay.
///
/// Ported from storytold/cadcraft@b70c8609 (MIT OR Apache-2.0, "ArtCraft Team and the
/// CADCraft contributors"): only this function of that change, its second point taken from the
/// text as drawn ([`super::text_justify::drawn_width`]) and kept finite.
fn set_justify(t: &mut Text, (h, v): (HAlign, VAlign), width: Option<f64>) {
    let at = t.justify_point();
    let z = t.insert.z;
    let was_two_points = matches!(t.halign, HAlign::Aligned | HAlign::Fit) && t.align_pt.is_some();
    let two_points = matches!(h, HAlign::Aligned | HAlign::Fit);
    t.halign = h;
    t.valign = if two_points { VAlign::Baseline } else { v };
    if two_points {
        if !was_two_points {
            let w = width.filter(|w| w.is_finite() && *w > 1e-9).unwrap_or_else(|| t.height.max(1e-9));
            let end = Some(Vec2::polar(at, w, t.rotation)).filter(|e| e.is_finite()).unwrap_or(Vec2::new(at.x + w, at.y));
            t.insert = at.to3(z);
            t.align_pt = Some(end.to3(z));
        }
    } else if (h, v) == (HAlign::Left, VAlign::Baseline) {
        t.insert = at.to3(z);
        t.align_pt = None;
    } else {
        t.insert = at.to3(z);
        t.align_pt = Some(at.to3(z));
    }
}

/// A conic's new rho must be a number strictly between 0 and 1, and the selection must hold a
/// conic arc to take it: otherwise nothing changes.
fn check_rho(s: &Session, hs: &[draftcraft_doc::Handle], r: &Value) -> Result<()> {
    r.as_f64()
        .filter(|r| r.is_finite() && *r > 0.0 && *r < 1.0)
        .ok_or_else(|| bad("properties.set", "rho must be a number between 0 and 1 (0.5 is a parabola)"))?;
    let d = s.doc()?;
    let conic = |h: &draftcraft_doc::Handle| d.entity(*h).is_some_and(|e| matches!(&e.kind, EntityKind::Spline(sp) if sp.conic_rho().is_some()));
    if !hs.iter().any(conic) {
        return Err(bad("properties.set", "rho applies to conic splines, and none is selected"));
    }
    Ok(())
}

/// A finite number parameter.
fn finite_num(params: &Value, key: &str) -> Option<f64> {
    params.get(key).and_then(Value::as_f64).filter(|value| value.is_finite())
}

fn set_circle_properties(c: &mut draftcraft_doc::Circle, params: &Value) {
    let num = |key: &str| finite_num(params, key);
    if let Some(v) = params.get("center") {
        set_xy(&mut c.center, v);
    }
    if let Some(r) = num("radius").filter(|r| *r > 0.0) {
        c.radius = r;
    }
    if let Some(dm) = num("diameter").filter(|r| *r > 0.0) {
        c.radius = dm / 2.0;
    }
    if let Some(cf) = num("circumference").filter(|x| *x > 0.0) {
        c.radius = cf / draftcraft_geom::TAU;
    }
    if let Some(a) = num("area").filter(|x| *x > 0.0) {
        c.radius = (a / draftcraft_geom::PI).sqrt();
    }
}

fn set_text_properties(t: &mut Text, params: &Value, text: &TextEdits<'_>) {
    let num = |key: &str| finite_num(params, key);
    if let Some((name, _)) = text.style {
        t.style.clone_from(name);
    }
    if let Some(v) = str_param(params, "text") {
        t.value = v.to_string();
    }
    if let Some(x) = num("height").filter(|x| *x > 0.0) {
        t.height = x;
    }
    if let Some(x) = num("rotation") {
        t.rotation = x.to_radians();
    }
    if let Some(x) = num("widthFactor").filter(|x| *x > 0.0) {
        t.width_factor = x;
    }
    // Obliquing in degrees from the vertical, within AutoCAD's -85 to 85.
    if let Some(x) = num("oblique").filter(|x| x.abs() <= 85.0) {
        t.oblique = x.to_radians();
    }
    // The text's own Backwards and Upside down (DXF 71), whatever its style says.
    if let Some(b) = params.get("backwards").and_then(Value::as_bool) {
        t.backwards = b;
    }
    if let Some(b) = params.get("upsideDown").and_then(Value::as_bool) {
        t.upside_down = b;
    }
    if let Some(j) = text.justify {
        set_justify(t, j.text, text.width);
    }
    // The position is the point the text is placed by: moving it moves the text.
    if let Some(to) = params.get("position").and_then(point_value) {
        let d = to - t.justify_point();
        for q in std::iter::once(&mut t.insert).chain(t.align_pt.as_mut()) {
            q.x += d.x;
            q.y += d.y;
        }
    }
}

fn apply_kind_properties(
    entity: &mut draftcraft_doc::Entity,
    params: &Value,
    dim_style: Option<&(String, bool)>,
    text: &TextEdits<'_>,
    mleader_style: Option<&(String, bool)>,
    dim_overrides: &serde_json::Map<String, Value>,
    anno_scale: &draftcraft_doc::AnnoScale,
) {
    let num = |key: &str| finite_num(params, key);
    match &mut entity.kind {
        EntityKind::Line(l) => {
            if let Some(v) = params.get("start") {
                set_xy(&mut l.a, v);
            }
            if let Some(v) = params.get("end") {
                set_xy(&mut l.b, v);
            }
            // Length / angle keep the start point and move the end point.
            let (a, b) = (l.a.xy(), l.b.xy());
            let len = num("length").filter(|x| *x > 0.0 && *x < 1e15).unwrap_or_else(|| a.dist(b));
            let ang = num("angle").map(f64::to_radians).unwrap_or_else(|| a.angle_to(b));
            if num("length").is_some() || num("angle").is_some() {
                let e = draftcraft_geom::Vec2::polar(a, len, ang);
                if e.is_finite() {
                    l.b.x = e.x;
                    l.b.y = e.y;
                }
            }
        }
        EntityKind::Circle(c) => set_circle_properties(c, params),
        EntityKind::Arc(a) => {
            if let Some(v) = params.get("center") {
                set_xy(&mut a.center, v);
            }
            if let Some(r) = num("radius").filter(|r| *r > 0.0) {
                a.radius = r;
            }
            if let Some(x) = num("startAngle") {
                a.start = draftcraft_geom::norm_angle(x.to_radians());
            }
            if let Some(x) = num("endAngle") {
                a.end = draftcraft_geom::norm_angle(x.to_radians());
            }
        }
        EntityKind::Text(t) => set_text_properties(t, params, text),
        EntityKind::MText(t) => {
            if let Some((name, _)) = text.style {
                t.style.clone_from(name);
            }
            // The insertion point stays where it is; the text moves around it.
            if let Some(n) = text.justify.and_then(|j| j.attach) {
                t.attach = n;
            }
            set_mtext_properties(t, params);
        }
        EntityKind::LwPolyline(pl) => {
            if let Some(x) = num("width").filter(|x| *x >= 0.0) {
                pl.const_width = x;
            }
            if let Some(c) = params.get("closed").and_then(Value::as_bool) {
                pl.closed = c;
            }
        }
        EntityKind::Spline(sp) => {
            if let Some(n) = num("rho").and_then(|r| sp.with_conic_rho(r)) {
                *sp = n;
            }
        }
        EntityKind::Insert(insert) => set_insert_properties(insert, params),
        EntityKind::Dimension(_) => {}
        EntityKind::Hatch(hatch) => set_hatch_properties(hatch, params),
        EntityKind::MLeader(m) => {
            if let Some((name, _)) = mleader_style {
                m.style.clone_from(name);
            }
            // Paper text height of a multileader's text content.
            if let Some(x) = num("height").filter(|x| *x > 0.0)
                && let Some(t) = &mut m.text
            {
                t.height = x;
            }
        }
        _ => {}
    }
    // After the kind match, so we can borrow the whole entity (Dim style also updates annotative).
    if matches!(entity.kind, EntityKind::Dimension(_)) && set_dimension_properties(entity, params, dim_style, dim_overrides, anno_scale) {
        entity.common.anno_contexts.clear();
    }
    // Text and multileader style changes follow the style's annotative flag, unless the same
    // request also sets annotative (set_common_properties already applied that).
    if params.get("annotative").is_none() {
        let want = match &entity.kind {
            EntityKind::Text(_) | EntityKind::MText(_) => text.style.map(|(_, a)| *a),
            EntityKind::MLeader(_) => mleader_style.map(|(_, a)| *a),
            _ => None,
        };
        if let Some(want) = want {
            draftcraft_doc::set_annotative(entity, want, anno_scale);
        }
    }
}

fn set_mtext_properties(t: &mut draftcraft_doc::MText, params: &Value) {
    let num = |k: &str| params.get(k).and_then(Value::as_f64).filter(|v| v.is_finite());
    if let Some(v) = str_param(params, "text") {
        t.contents = v.replace('\n', "\\P");
    }
    if let Some(x) = num("height").filter(|x| *x > 0.0) {
        t.height = x;
    }
    if let Some(x) = num("width").filter(|x| *x >= 0.0) {
        t.width = x;
    }
    if let Some(x) = num("rotation") {
        t.rotation = x.to_radians();
    }
}

fn set_insert_properties(insert: &mut draftcraft_doc::Insert, params: &Value) {
    let number = |key: &str| params.get(key).and_then(Value::as_f64).filter(|value| value.is_finite());

    if let Some(x) = number("rotation") {
        let turn = x.to_radians() - insert.rotation;
        insert.rotation = x.to_radians();
        // The attached text turns with the reference, around its insertion point (as ROTATE does).
        let base = insert.insert.xy();
        for a in &mut insert.attribs {
            let t = &mut a.text;
            for q in std::iter::once(&mut t.insert).chain(t.align_pt.as_mut()) {
                let r = q.xy().rotate_about(base, turn);
                q.x = r.x;
                q.y = r.y;
            }
            t.rotation = draftcraft_geom::norm_angle(t.rotation + turn);
            if let Some(ml) = &mut a.multiline {
                let r = ml.mtext.insert.xy().rotate_about(base, turn);
                ml.mtext.insert.x = r.x;
                ml.mtext.insert.y = r.y;
                ml.mtext.rotation = draftcraft_geom::norm_angle(ml.mtext.rotation + turn);
            }
        }
    }
    if let Some(x) = number("scale").filter(|x| *x != 0.0) {
        // A new positive scale carries the attached attribute text with it, like SCALE about the insertion point.
        if x > 0.0 && insert.scale.x > 0.0 {
            let m = draftcraft_geom::Mat3::scale_about(insert.insert.xy(), x / insert.scale.x);
            for a in &mut insert.attribs {
                let mut k = EntityKind::Text(a.text.clone());
                k.transform(&m);
                if let EntityKind::Text(t) = k {
                    a.text = t;
                }
                a.transform_multiline(&m);
            }
        }
        insert.scale = Vec3::new(x, x, x);
    }
}

fn set_dimension_properties(
    entity: &mut draftcraft_doc::Entity,
    params: &Value,
    style: Option<&(String, bool)>,
    overrides: &serde_json::Map<String, Value>,
    anno_scale: &draftcraft_doc::AnnoScale,
) -> bool {
    let mut changed = false;
    let style_annotative = style.map(|(name, annotative)| {
        if let EntityKind::Dimension(dimension) = &mut entity.kind {
            dimension.style.clone_from(name);
            dimension.block = None;
        }
        changed = true;
        *annotative
    });
    if let EntityKind::Dimension(dimension) = &mut entity.kind {
        if let Some(v) = str_param(params, "textOverride") {
            dimension.text = v.to_string();
            dimension.block = None;
            changed = true;
        }
        if !overrides.is_empty() {
            dimension.overrides.extend(overrides.clone());
            dimension.block = None;
            changed = true;
        }
    }
    // A Dim style change takes the style's annotative flag and scales, unless the same
    // request also set annotative (ANNOUPDATE / Drawing::annotative_by_style).
    if let Some(annotative) = style_annotative
        && params.get("annotative").is_none()
    {
        draftcraft_doc::set_annotative(entity, annotative, anno_scale);
    }
    changed
}

fn set_hatch_properties(hatch: &mut draftcraft_doc::Hatch, params: &Value) {
    let number = |key: &str| params.get(key).and_then(Value::as_f64).filter(|value| value.is_finite());

    if let Some(v) = str_param(params, "pattern") {
        if !hatch.pattern.eq_ignore_ascii_case(v) {
            hatch.pattern_lines = super::hatch::lines_for(v);
        }
        hatch.pattern = v.to_ascii_uppercase();
        // The old pattern's definition lines no longer apply.
        hatch.pattern_lines.clear();
        hatch.solid = hatch.pattern == "SOLID";
        if !hatch.solid {
            // A named pattern replaces the gradient fill; the renderer draws the gradient first when it is set.
            hatch.gradient = None;
        }
    }
    if let Some(x) = number("scale").filter(|x| *x > 0.0) {
        hatch.scale = x;
    }
    if let Some(x) = number("angle") {
        hatch.angle = x.to_radians();
    }
}

struct CommonEntityProperties<'a> {
    anno_scale: &'a draftcraft_doc::AnnoScale,
    color: Option<Color>,
    linetype: Option<&'a str>,
    lineweight: Option<Lineweight>,
    transparency: Option<Transparency>,
    thickness: Option<f64>,
}

fn set_common_properties(entity: &mut draftcraft_doc::Entity, params: &Value, common: &CommonEntityProperties<'_>) {
    if let Some(annotative) = params.get("annotative").and_then(Value::as_bool) {
        draftcraft_doc::set_annotative(entity, annotative, common.anno_scale);
    }
    if let Some(layer) = str_param(params, "layer") {
        entity.common.layer = layer.to_string();
    }
    if let Some(color) = common.color {
        entity.common.color = color;
    }
    if let Some(linetype) = common.linetype {
        entity.common.linetype = linetype.to_string();
    }
    if let Some(lineweight) = common.lineweight {
        entity.common.lineweight = lineweight;
    }
    if let Some(scale) = params.get("ltscale").and_then(Value::as_f64).filter(|scale| *scale > 0.0) {
        entity.common.ltscale = scale;
    }
    if let Some(transparency) = common.transparency {
        entity.common.transparency = transparency;
    }
    if let Some(thickness) = common.thickness {
        entity.common.thickness = thickness;
    }
    if let Some(visible) = params.get("visible").and_then(Value::as_bool) {
        entity.common.visible = visible;
    }
}

fn run_color(s: &mut Session, p: &Value) -> Result<Value> {
    let c = p.get("color").and_then(parse_color).ok_or_else(|| bad("color", "`color` is required"))?;
    set_current_color(s.doc_mut()?, c);
    ok()
}

/// `setvar CECOLOR`: the same input as the `color` command, stored the same way.
pub(crate) fn set_current_color_value(s: &mut Session, v: &Value) -> Option<()> {
    // An out-of-range index is refused here, where `color` folds it to ByLayer.
    let c = match v {
        // "RGB:r,g,b" is how `getvar` reads a true colour back, so a saved value can be restored.
        Value::String(t) => match t.trim().get(..4).filter(|p| p.eq_ignore_ascii_case("rgb:")).and_then(|_| t.trim().get(4..)) {
            Some(triple) => Color::parse(triple).filter(|c| matches!(c, Color::True(_))),
            None => Color::parse(t),
        },
        Value::Number(n) => n.as_i64().and_then(|i| Color::parse(&i.to_string())),
        _ => None,
    }?;
    set_current_color(s.doc_mut().ok()?, c);
    Some(())
}

/// `getvar CECOLOR` as AutoCAD gives it, always text: "BYLAYER", "BYBLOCK", the index ("1" for
/// red) or "RGB:r,g,b".
pub(crate) fn current_color_value(d: &draftcraft_doc::Drawing) -> String {
    if let Some(rgb) = d.header.get("CECOLOR_RGB").and_then(|v| v.as_i64()).and_then(|v| u32::try_from(v).ok()) {
        let draftcraft_color::Rgb(r, g, b) = draftcraft_color::Rgb::from_u32(rgb);
        return format!("RGB:{r},{g},{b}");
    }
    match Color::from_aci(d.header.i64("CECOLOR", 256) as i16) {
        Color::ByLayer => "BYLAYER".into(),
        Color::ByBlock => "BYBLOCK".into(),
        other => other.to_aci().to_string(),
    }
}

/// A true colour keeps its RGB in CECOLOR_RGB (which wins for new objects); any other colour must
/// clear a stale one.
fn set_current_color(d: &mut draftcraft_doc::Drawing, c: Color) {
    match c {
        Color::True(rgb) => {
            d.header.set_i64("CECOLOR", i64::from(draftcraft_color::nearest_aci(rgb)));
            d.header.set_i64("CECOLOR_RGB", i64::from(rgb.to_u32()));
        }
        other => {
            d.header.set_i64("CECOLOR", i64::from(other.to_aci()));
            d.header.vars.remove("CECOLOR_RGB");
        }
    }
}

mod linfile;

fn run_linetype(s: &mut Session, p: &Value) -> Result<Value> {
    if linfile::has_file(p) {
        return linfile::run(s, p);
    }
    let d = s.doc_mut()?;
    if let Some(load) = str_param(p, "load") {
        let lib = draftcraft_doc::library::standard_linetypes_for(d);
        let mut n = 0;
        for lt in lib {
            if (load == "*" || lt.name.eq_ignore_ascii_case(load)) && d.linetype(&lt.name).is_none() {
                d.linetypes.push(lt);
                n += 1;
            }
        }
        if n == 0 && load != "*" && d.linetype(load).is_none() {
            return Err(bad("linetype", format!("linetype `{load}` not found in the library")));
        }
    }
    if let Some(cur) = str_param(p, "current") {
        if !["bylayer", "byblock"].contains(&cur.to_ascii_lowercase().as_str()) && d.linetype(cur).is_none() {
            return Err(bad("linetype", format!("linetype `{cur}` is not loaded")));
        }
        d.header.set_str("CELTYPE", cur);
    }
    Ok(
        json!({ "loaded": d.linetypes.iter().map(|l| json!({"name": l.name, "description": l.description})).collect::<Vec<_>>(), "library": draftcraft_doc::library::standard_linetypes().iter().map(|l| l.name.clone()).collect::<Vec<_>>() }),
    )
}

fn run_lweight(s: &mut Session, p: &Value) -> Result<Value> {
    let v = p.get("lineweight").ok_or_else(|| bad("lweight", "`lineweight` is required"))?;
    let code = match v.as_str().map(str::to_ascii_lowercase).as_deref() {
        Some("bylayer") => -1,
        Some("byblock") => -2,
        Some("default") => -3,
        _ => (v.as_f64().ok_or_else(|| bad("lweight", "bad lineweight"))? * 100.0).round().clamp(0.0, 211.0) as i64,
    };
    s.doc_mut()?.header.set_i64("CELWEIGHT", code);
    ok()
}

fn run_ltscale(s: &mut Session, p: &Value) -> Result<Value> {
    let v = f64_req("ltscale", p, "scale")?;
    if v <= 0.0 {
        return Err(bad("ltscale", "scale must be positive"));
    }
    s.doc_mut()?.header.set_f64("LTSCALE", v);
    Ok(json!({ "message": "Regenerating model." }))
}

/// Typed LTSCALE: "Enter new linetype scale factor <1.0000>:".
struct LtscaleM;

impl Interactive for LtscaleM {
    fn name(&self) -> &'static str {
        "LTSCALE"
    }
    fn prompt(&self, s: &Session) -> Prompt {
        let cur = s.doc().map(|d| d.header.f64("LTSCALE", 1.0)).unwrap_or(1.0);
        Prompt::new("Enter new linetype scale factor", Accept::NUMBER).default(format!("{cur:.4}"))
    }
    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        let text = match i {
            Input::Enter | Input::Cancel => return Ok(Step::Done),
            Input::Text(t) => t,
            _ => return Ok(Step::Continue),
        };
        let scale = text.trim().parse::<f64>().ok().filter(|v| v.is_finite() && *v > 0.0);
        match scale.map(|v| run_ltscale(s, &json!({ "scale": v }))) {
            Some(Ok(r)) => {
                if let Some(m) = r.get("message").and_then(Value::as_str) {
                    s.echo(m.to_string());
                }
                Ok(Step::Done)
            }
            _ => {
                s.echo("Requires a positive number.");
                Ok(Step::Continue)
            }
        }
    }
}

/// The largest THICKNESS, either way.
const MAX_THICKNESS: f64 = 1e12;

fn thickness_in_range(t: f64) -> bool {
    t.is_finite() && t.abs() <= MAX_THICKNESS
}

fn run_thickness(s: &mut Session, p: &Value) -> Result<Value> {
    let t = f64_req("thickness", p, "thickness")?;
    if !thickness_in_range(t) {
        return Err(bad("thickness", "thickness is out of range (-1e12 to 1e12)"));
    }
    s.doc_mut()?.header.set_f64("THICKNESS", t);
    Ok(json!({ "thickness": t }))
}

/// Format > Thickness and typed THICKNESS: "Enter new value for THICKNESS <0.0000>:".
struct ThicknessM;

impl Interactive for ThicknessM {
    fn name(&self) -> &'static str {
        "THICKNESS"
    }
    fn prompt(&self, s: &Session) -> Prompt {
        let cur = s.doc().map(|d| d.header.f64("THICKNESS", 0.0)).unwrap_or(0.0);
        Prompt::new("Enter new value for THICKNESS", Accept::NUMBER).default(format!("{cur:.4}"))
    }
    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        let text = match i {
            Input::Enter | Input::Cancel => return Ok(Step::Done),
            Input::Text(t) => t,
            _ => return Ok(Step::Continue),
        };
        match super::machines::number(&text) {
            Some(t) if thickness_in_range(t) => {
                run_thickness(s, &json!({ "thickness": t }))?;
                Ok(Step::Done)
            }
            Some(_) => {
                s.echo("Requires a value between -1e12 and 1e12.");
                Ok(Step::Continue)
            }
            None => {
                s.echo("Requires a number.");
                Ok(Step::Continue)
            }
        }
    }
}

/// The unit variables (lower-case name, lowest, highest value) shared by UNITS and SETVAR.
pub(crate) const UNIT_RANGES: [(&str, i64, i64); 5] = [("lunits", 1, 5), ("luprec", 0, 8), ("aunits", 0, 4), ("auprec", 0, 8), ("insunits", 0, 24)];

fn run_units(s: &mut Session, p: &Value) -> Result<Value> {
    let d = s.doc_mut()?;
    let before = crate::units::DrawingUnits::of(d);
    for (k, lo, hi) in UNIT_RANGES {
        if let Some(v) = p.get(k).and_then(Value::as_i64) {
            d.header.set_i64(&k.to_ascii_uppercase(), v.clamp(lo, hi));
        }
    }
    // Dimension styles that showed the drawing's units follow them (see dim_styles_follow_units).
    let styles = crate::units::dim_styles_follow_units(d, before);
    let h = &d.header;
    Ok(json!({
        "lunits": h.i64("LUNITS", 2),
        "luprec": h.i64("LUPREC", 4),
        "aunits": h.i64("AUNITS", 0),
        "auprec": h.i64("AUPREC", 0),
        "insunits": h.i64("INSUNITS", 1),
        "dimStyles": styles,
    }))
}

fn run_limits(s: &mut Session, p: &Value) -> Result<Value> {
    let a = point_req("limits", p, "min")?;
    let b = point_req("limits", p, "max")?;
    let d = s.doc_mut()?;
    d.header.set("LIMMIN", draftcraft_doc::HVal::Point(a.to3(0.0)));
    d.header.set("LIMMAX", draftcraft_doc::HVal::Point(b.to3(0.0)));
    ok()
}

fn style_json(st: &draftcraft_doc::TextStyle, current: &str) -> Value {
    json!({
        "name": st.name,
        "font": st.font,
        "bigFont": st.big_font,
        "height": st.height,
        "widthFactor": st.width_factor,
        "oblique": st.oblique.to_degrees(),
        "backwards": st.backwards,
        "upsideDown": st.upside_down,
        "vertical": st.vertical,
        "annotative": st.annotative,
        "current": st.name.eq_ignore_ascii_case(current),
        "trueType": draftcraft_fonts::TextFont::resolve(&st.font).is_outline(),
    })
}

fn styles_json(d: &draftcraft_doc::Drawing) -> Value {
    let cur = d.header.str("TEXTSTYLE", "Standard");
    json!({ "current": cur, "styles": d.text_styles.iter().map(|t| style_json(t, &cur)).collect::<Vec<_>>() })
}

fn run_style(s: &mut Session, p: &Value) -> Result<Value> {
    let name = str_param(p, "name").ok_or_else(|| bad("style", "`name` is required"))?.trim().to_string();
    if name.is_empty() || name.len() > 255 {
        return Err(bad("style", "bad style name"));
    }
    let d = s.doc_mut()?;
    let idx = match d.text_styles.iter().position(|t| t.name.eq_ignore_ascii_case(&name)) {
        Some(i) => i,
        None => {
            d.text_styles.push(draftcraft_doc::TextStyle { name: name.clone(), ..Default::default() });
            d.text_styles.len() - 1
        }
    };
    let num = |k: &str| p.get(k).and_then(Value::as_f64).filter(|v| v.is_finite());
    let before = d.text_styles.get(idx).cloned();
    if let Some(st) = d.text_styles.get_mut(idx) {
        if let Some(f) = str_param(p, "font").map(str::trim).filter(|f| !f.is_empty()) {
            st.font = f.to_string();
        }
        if let Some(f) = str_param(p, "bigFont") {
            st.big_font = f.to_string();
        }
        if let Some(h) = num("height").filter(|h| *h >= 0.0) {
            st.height = h;
        }
        if let Some(w) = num("widthFactor").filter(|w| *w > 0.0 && *w <= 100.0) {
            st.width_factor = w;
        }
        if let Some(o) = num("oblique").filter(|o| o.abs() <= 85.0) {
            st.oblique = o.to_radians();
        }
        for (k, slot) in [
            ("backwards", &mut st.backwards),
            ("upsideDown", &mut st.upside_down),
            ("vertical", &mut st.vertical),
            ("annotative", &mut st.annotative),
        ] {
            if let Some(b) = p.get(k).and_then(Value::as_bool) {
                *slot = b;
            }
        }
    }
    // Dimensions keep the text they were drawn with (their `*D` block): when the style changed,
    // those that use it, through their dimension style or their own override of it (DIMTXSTY),
    // are drawn again, in its new font and size.
    if d.text_styles.get(idx) != before.as_ref() {
        let (dim_styles, fallback) = (d.dim_styles.clone(), draftcraft_doc::DimStyle::default());
        d.regenerate_dims_where(|dm| {
            let ds = dim_styles.iter().find(|ds| ds.name.eq_ignore_ascii_case(&dm.style)).unwrap_or(&fallback);
            if dm.overrides.is_empty() {
                ds.text_style.eq_ignore_ascii_case(&name)
            } else {
                ds.with_overrides(&dm.overrides).text_style.eq_ignore_ascii_case(&name)
            }
        });
    }
    if bool_or(p, "current", true) {
        d.header.set_str("TEXTSTYLE", &name);
    }
    Ok(styles_json(d))
}

fn run_style_list(s: &mut Session, _p: &Value) -> Result<Value> {
    Ok(styles_json(s.doc()?))
}

fn run_style_current(s: &mut Session, p: &Value) -> Result<Value> {
    let name = str_param(p, "name").ok_or_else(|| bad("style.current", "`name` is required"))?;
    let d = s.doc_mut()?;
    let n = d.text_style(name).map(|t| t.name.clone()).ok_or_else(|| bad("style.current", format!("no text style `{name}`")))?;
    d.header.set_str("TEXTSTYLE", &n);
    ok()
}

/// Text style names used by entities (in model, paper spaces and blocks), dimension,
/// multileader and table styles (their cell styles), and the text of complex linetypes.
pub(super) fn text_styles_in_use(d: &draftcraft_doc::Drawing) -> Vec<String> {
    let mut out: Vec<String> = d.dim_styles.iter().map(|s| s.text_style.clone()).collect();
    out.extend(d.mleader_styles.iter().map(|s| s.text_style.clone()));
    out.extend(d.table_styles.iter().flat_map(|s| s.cell_styles.iter().map(|c| c.text_style.clone())));
    out.extend(d.linetypes.iter().flat_map(|lt| lt.pattern.iter().filter_map(|el| el.style.clone())));
    let stores = std::iter::once(&d.model).chain(d.layouts.iter().map(|l| &l.entities)).chain(d.blocks.values().map(|b| &b.entities));
    for st in stores {
        for e in st.iter() {
            match &e.kind {
                EntityKind::Text(t) => out.push(t.style.clone()),
                EntityKind::MText(t) => out.push(t.style.clone()),
                EntityKind::AttDef(a) => out.push(a.text.style.clone()),
                EntityKind::Insert(i) => out.extend(i.attribs.iter().map(|a| a.text.style.clone())),
                EntityKind::MLeader(m) => out.extend(m.text.iter().map(|t| t.style.clone())),
                _ => {}
            }
        }
    }
    out
}

fn run_style_rename(s: &mut Session, p: &Value) -> Result<Value> {
    let from = str_param(p, "from").ok_or_else(|| bad("style.rename", "`from` is required"))?.to_string();
    let to = str_param(p, "to").map(str::trim).filter(|t| !t.is_empty()).ok_or_else(|| bad("style.rename", "`to` is required"))?.to_string();
    let d = s.doc_mut()?;
    if from.eq_ignore_ascii_case("Standard") {
        return Err(bad("style.rename", "the Standard style cannot be renamed"));
    }
    if d.text_style(&to).is_some() && !to.eq_ignore_ascii_case(&from) {
        return Err(bad("style.rename", format!("a text style `{to}` already exists")));
    }
    let st = d.text_styles.iter_mut().find(|t| t.name.eq_ignore_ascii_case(&from)).ok_or_else(|| bad("style.rename", "no such style"))?;
    st.name = to.clone();
    // References follow the new name.
    let fix = |n: &mut String| {
        if n.eq_ignore_ascii_case(&from) {
            *n = to.clone();
        }
    };
    // The current text style, and the current dimension text style (a header left naming the
    // old style would be saved as an override to a style the drawing no longer has).
    for var in ["TEXTSTYLE", "DIMTXSTY"] {
        if d.header.str(var, "").eq_ignore_ascii_case(&from) {
            d.header.set_str(var, &to);
        }
    }
    d.dim_styles.iter_mut().for_each(|x| fix(&mut x.text_style));
    d.mleader_styles.iter_mut().for_each(|x| fix(&mut x.text_style));
    let uses = |k: &EntityKind| match k {
        EntityKind::Text(t) => t.style.eq_ignore_ascii_case(&from),
        EntityKind::MText(t) => t.style.eq_ignore_ascii_case(&from),
        EntityKind::AttDef(a) => a.text.style.eq_ignore_ascii_case(&from),
        EntityKind::Insert(i) => i.attribs.iter().any(|a| a.text.style.eq_ignore_ascii_case(&from)),
        EntityKind::MLeader(m) => m.text.iter().any(|t| t.style.eq_ignore_ascii_case(&from)),
        _ => false,
    };
    let repoint = |k: &mut EntityKind| match k {
        EntityKind::Text(t) => fix(&mut t.style),
        EntityKind::MText(t) => fix(&mut t.style),
        EntityKind::AttDef(a) => fix(&mut a.text.style),
        EntityKind::Insert(i) => i.attribs.iter_mut().for_each(|a| fix(&mut a.text.style)),
        EntityKind::MLeader(m) => m.text.iter_mut().for_each(|t| fix(&mut t.style)),
        _ => {}
    };
    let mut hs: Vec<draftcraft_doc::Handle> = d.model.iter().filter(|e| uses(&e.kind)).map(|e| e.handle).collect();
    hs.extend(d.layouts.iter().flat_map(|l| l.entities.iter().filter(|e| uses(&e.kind)).map(|e| e.handle)));
    for h in hs {
        d.modify_entity(h, |e| repoint(&mut e.kind))?;
    }
    // Block definitions too, so their text keeps resolving to the renamed style.
    for block in d.blocks.values_mut() {
        let hs: Vec<draftcraft_doc::Handle> = block.entities.iter().filter(|e| uses(&e.kind)).map(|e| e.handle).collect();
        if !hs.is_empty() {
            let b = std::sync::Arc::make_mut(block);
            for h in hs {
                b.entities.modify(h, |e| repoint(&mut e.kind));
            }
        }
    }
    Ok(styles_json(d))
}

fn run_style_delete(s: &mut Session, p: &Value) -> Result<Value> {
    let name = str_param(p, "name").ok_or_else(|| bad("style.delete", "`name` is required"))?.to_string();
    let d = s.doc_mut()?;
    if name.eq_ignore_ascii_case("Standard") {
        return Err(bad("style.delete", "the Standard style cannot be deleted"));
    }
    if d.header.str("TEXTSTYLE", "Standard").eq_ignore_ascii_case(&name) {
        return Err(bad("style.delete", "the current text style cannot be deleted"));
    }
    if text_styles_in_use(d).iter().any(|n| n.eq_ignore_ascii_case(&name)) {
        return Err(bad("style.delete", format!("text style `{name}` is in use")));
    }
    let before = d.text_styles.len();
    d.text_styles.retain(|t| !t.name.eq_ignore_ascii_case(&name));
    if d.text_styles.len() == before {
        return Err(bad("style.delete", format!("no text style `{name}`")));
    }
    Ok(styles_json(d))
}

fn dimstyles_json(d: &draftcraft_doc::Drawing) -> Value {
    json!({ "current": d.header.str("DIMSTYLE", "Standard"), "styles": d.dim_styles.iter().map(|s| s.name.clone()).collect::<Vec<_>>() })
}

fn run_dimstyle(s: &mut Session, p: &Value) -> Result<Value> {
    let name = str_param(p, "name").ok_or_else(|| bad("dimstyle", "`name` is required"))?.trim().to_string();
    if name.is_empty() || name.len() > 255 {
        return Err(bad("dimstyle", "bad style name"));
    }
    let preset = |key: &str, find: fn(&str) -> Option<&'static draftcraft_doc::dimunits::UnitsPreset>| {
        str_param(p, key).map(|id| find(id).ok_or_else(|| bad("dimstyle", format!("no units preset `{id}`")))).transpose()
    };
    let units_preset = preset("unitsPreset", draftcraft_doc::dimunits::preset_by_id)?;
    let alt_preset = preset("altUnitsPreset", draftcraft_doc::dimunits::alt_preset_by_id)?;
    let d = s.doc_mut()?;
    let drawing_unit = draftcraft_doc::dimunits::DrawingUnit::of_header(d.header.i64("INSUNITS", 0), d.header.i64("MEASUREMENT", 0) == 1);
    let base = d.dim_style(&d.header.str("DIMSTYLE", "Standard")).cloned().unwrap_or_default();
    let idx = match d.dim_styles.iter().position(|t| t.name.eq_ignore_ascii_case(&name)) {
        Some(i) => i,
        None => {
            d.dim_styles.push(draftcraft_doc::DimStyle { name: name.clone(), ..base });
            d.dim_styles.len() - 1
        }
    };
    let mut rejected = Vec::new();
    let before = d.dim_styles.get(idx).cloned();
    if let (Some(st), Some(src)) = (d.dim_styles.get_mut(idx), p.as_object()) {
        // A preset first, so fields given with it change what it sets.
        if let Some(pr) = units_preset {
            pr.apply(st, drawing_unit);
        }
        if let Some(pr) = alt_preset {
            pr.apply_alt(st, drawing_unit);
        }
        let fields: serde_json::Map<String, Value> = src
            .iter()
            .filter(|(k, _)| !matches!(k.as_str(), "name" | "current" | "unitsPreset" | "altUnitsPreset"))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        rejected = st.apply_fields(&fields);
    }
    // The style's dimensions show the change, those read from a file included.
    if let Some(st) = d.dim_styles.get(idx)
        && before.as_ref() != Some(st)
    {
        let name = st.name.clone();
        d.regenerate_dims(&[name]);
    }
    if bool_or(p, "current", true) {
        d.header.set_str("DIMSTYLE", &name);
    }
    // Editing or making the current style current clears the SETVAR overrides.
    if d.header.str("DIMSTYLE", "Standard").eq_ignore_ascii_case(&name) {
        d.sync_dim_vars();
    }
    let mut out = dimstyles_json(d);
    if !rejected.is_empty()
        && let Some(o) = out.as_object_mut()
    {
        o.insert("ignored".into(), json!(rejected));
    }
    Ok(out)
}

fn run_dimstyle_list(s: &mut Session, p: &Value) -> Result<Value> {
    let d = s.doc()?;
    let mut out = dimstyles_json(d);
    if let Some(n) = str_param(p, "name") {
        let st = d.dim_style(n).ok_or_else(|| bad("dimstyle.list", format!("no dimension style `{n}`")))?;
        let vars: serde_json::Map<String, Value> = {
            let v = serde_json::to_value(st).unwrap_or(Value::Null);
            draftcraft_doc::DIMVARS.iter().filter_map(|(var, field)| v.get(*field).map(|x| ((*var).to_string(), x.clone()))).collect()
        };
        if let Some(o) = out.as_object_mut() {
            o.insert("style".into(), serde_json::to_value(st).unwrap_or(Value::Null));
            o.insert("variables".into(), Value::Object(vars));
        }
    }
    Ok(out)
}

fn run_dimstyle_current(s: &mut Session, p: &Value) -> Result<Value> {
    let name = str_param(p, "name").ok_or_else(|| bad("dimstyle.current", "`name` is required"))?;
    let d = s.doc_mut()?;
    let n = d.dim_style(name).map(|t| t.name.clone()).ok_or_else(|| bad("dimstyle.current", format!("no dimension style `{name}`")))?;
    d.header.set_str("DIMSTYLE", &n);
    d.sync_dim_vars();
    Ok(dimstyles_json(d))
}

fn dims_using(d: &draftcraft_doc::Drawing, name: &str) -> Vec<(draftcraft_doc::Space, draftcraft_doc::Handle)> {
    let mut out = Vec::new();
    for space in std::iter::once(draftcraft_doc::Space::Model).chain(d.layouts.iter().map(|l| draftcraft_doc::Space::Paper(l.name.clone()))) {
        if let Some(st) = d.space(&space) {
            for e in st.iter() {
                let uses = match &e.kind {
                    EntityKind::Dimension(dm) => dm.style.eq_ignore_ascii_case(name),
                    EntityKind::Leader(l) => l.style.eq_ignore_ascii_case(name),
                    EntityKind::Tolerance(t) => t.style.eq_ignore_ascii_case(name),
                    _ => false,
                };
                if uses {
                    out.push((space.clone(), e.handle));
                }
            }
        }
    }
    out
}

/// Dimensions and leaders inside block definitions that use the style (block name, entity handle).
fn block_dims_using(d: &draftcraft_doc::Drawing, name: &str) -> Vec<(String, draftcraft_doc::Handle)> {
    let mut out = Vec::new();
    for (bname, b) in &d.blocks {
        for e in b.entities.iter() {
            let uses = match &e.kind {
                EntityKind::Dimension(dm) => dm.style.eq_ignore_ascii_case(name),
                EntityKind::Leader(l) => l.style.eq_ignore_ascii_case(name),
                EntityKind::Tolerance(t) => t.style.eq_ignore_ascii_case(name),
                _ => false,
            };
            if uses {
                out.push((bname.clone(), e.handle));
            }
        }
    }
    out
}

fn run_dimstyle_rename(s: &mut Session, p: &Value) -> Result<Value> {
    let from = str_param(p, "from").ok_or_else(|| bad("dimstyle.rename", "`from` is required"))?.to_string();
    let to = str_param(p, "to").map(str::trim).filter(|t| !t.is_empty()).ok_or_else(|| bad("dimstyle.rename", "`to` is required"))?.to_string();
    let d = s.doc_mut()?;
    if from.eq_ignore_ascii_case("Standard") {
        return Err(bad("dimstyle.rename", "the Standard style cannot be renamed"));
    }
    if d.dim_style(&to).is_some() && !to.eq_ignore_ascii_case(&from) {
        return Err(bad("dimstyle.rename", format!("a dimension style `{to}` already exists")));
    }
    let st = d.dim_styles.iter_mut().find(|t| t.name.eq_ignore_ascii_case(&from)).ok_or_else(|| bad("dimstyle.rename", "no such dimension style"))?;
    st.name = to.clone();
    if d.header.str("DIMSTYLE", "Standard").eq_ignore_ascii_case(&from) {
        d.header.set_str("DIMSTYLE", &to);
    }
    for (_, h) in dims_using(d, &from) {
        d.modify_entity(h, |e| match &mut e.kind {
            EntityKind::Dimension(dm) => dm.style = to.clone(),
            EntityKind::Leader(l) => l.style = to.clone(),
            EntityKind::Tolerance(t) => t.style = to.clone(),
            _ => {}
        })?;
    }
    for (bname, h) in block_dims_using(d, &from) {
        if let Some(b) = d.blocks.get_mut(&bname) {
            std::sync::Arc::make_mut(b).entities.modify(h, |e| match &mut e.kind {
                EntityKind::Dimension(dm) => dm.style = to.clone(),
                EntityKind::Leader(l) => l.style = to.clone(),
                _ => {}
            });
        }
    }
    Ok(dimstyles_json(d))
}

fn run_dimstyle_delete(s: &mut Session, p: &Value) -> Result<Value> {
    let name = str_param(p, "name").ok_or_else(|| bad("dimstyle.delete", "`name` is required"))?.to_string();
    let d = s.doc_mut()?;
    if name.eq_ignore_ascii_case("Standard") {
        return Err(bad("dimstyle.delete", "the Standard style cannot be deleted"));
    }
    if d.header.str("DIMSTYLE", "Standard").eq_ignore_ascii_case(&name) {
        return Err(bad("dimstyle.delete", "the current dimension style cannot be deleted"));
    }
    if !dims_using(d, &name).is_empty() || !block_dims_using(d, &name).is_empty() {
        return Err(bad("dimstyle.delete", format!("dimension style `{name}` is in use")));
    }
    let before = d.dim_styles.len();
    d.dim_styles.retain(|t| !t.name.eq_ignore_ascii_case(&name));
    if d.dim_styles.len() == before {
        return Err(bad("dimstyle.delete", format!("no dimension style `{name}`")));
    }
    Ok(dimstyles_json(d))
}

/// A dimension's text height, arrow size, overall scale (DIMSCALE) and precision as Properties
/// sets them: per-dimension overrides, as in AutoCAD's Properties palette.
fn dim_overrides(p: &Value) -> Result<serde_json::Map<String, Value>> {
    let mut o = serde_json::Map::new();
    for (key, field, zero_ok) in [("textHeight", "textHeight", false), ("arrowSize", "arrowSize", true), ("dimScale", "scale", false)] {
        if let Some(v) = p.get(key).filter(|v| !v.is_null()) {
            let x = v
                .as_f64()
                .filter(|x| x.is_finite() && (*x > 0.0 || (zero_ok && *x == 0.0)))
                .ok_or_else(|| bad("properties.set", format!("`{key}` must be a positive number")))?;
            o.insert(field.into(), json!(x));
        }
    }
    if let Some(v) = p.get("precision").filter(|v| !v.is_null()) {
        let n = v.as_u64().filter(|n| *n <= 8).ok_or_else(|| bad("properties.set", "`precision` must be 0 to 8 decimal places"))?;
        o.insert("decimals".into(), json!(n));
    }
    Ok(o)
}

/// The number-format changes Properties makes to dimensions (`textStyle`, `unitFormat`,
/// `fractionFormat`, `unitMark`, `toleranceMethod`), worked out for each selected dimension from
/// its own style and overrides, as the overrides that change it: a unit mark keeps each one's
/// prefix and other text, a feet-and-inch format drops an inch or foot mark it would print twice,
/// and a tolerance method keeps each one's values.
fn dim_format_overrides(
    d: &draftcraft_doc::Drawing,
    hs: &[Handle],
    p: &Value,
    text_style: Option<&(String, bool)>,
) -> Result<std::collections::HashMap<Handle, serde_json::Map<String, Value>>> {
    use draftcraft_doc::dimunits::{ToleranceMethod, UNIT_MARKS, with_unit_mark, without_doubled_marks};
    let given = |key: &str| p.get(key).filter(|v| !v.is_null());
    let unit = given("unitFormat")
        .map(|v| v.as_u64().filter(|n| (1..=6).contains(n)).ok_or_else(|| bad("properties.set", "`unitFormat` must be 1 to 6 (DIMLUNIT)")))
        .transpose()?;
    let frac = given("fractionFormat")
        .map(|v| v.as_u64().filter(|n| *n <= 2).ok_or_else(|| bad("properties.set", "`fractionFormat` must be 0, 1 or 2 (DIMFRAC)")))
        .transpose()?;
    let mark = given("unitMark")
        .map(|v| {
            v.as_str()
                .filter(|m| m.is_empty() || UNIT_MARKS.iter().any(|(x, _)| x == m))
                .ok_or_else(|| bad("properties.set", "`unitMark` must be \"\", \"\\\"\", \" in\", \"'\", \" ft\", \" mm\", \" cm\" or \" m\""))
        })
        .transpose()?;
    let method = given("toleranceMethod")
        .map(|v| {
            v.as_str()
                .and_then(ToleranceMethod::from_id)
                .ok_or_else(|| bad("properties.set", "`toleranceMethod` must be none, symmetrical, deviation, limits or basic"))
        })
        .transpose()?;
    let mut out = std::collections::HashMap::new();
    if unit.is_none() && frac.is_none() && mark.is_none() && method.is_none() && text_style.is_none() {
        return Ok(out);
    }
    for h in hs {
        let Some(EntityKind::Dimension(dm)) = d.entity(*h).map(|e| &e.kind) else { continue };
        let before = d.dim_style(&dm.style).cloned().unwrap_or_default().with_overrides(&dm.overrides);
        let mut st = before.clone();
        if let Some(u) = unit.and_then(|u| u8::try_from(u).ok()) {
            st.linear_unit = u;
        }
        if let Some(f) = frac.and_then(|f| u8::try_from(f).ok()) {
            st.fraction_format = f;
        }
        if let Some(m) = mark {
            st.post = with_unit_mark(&st.post, m);
        }
        if unit.is_some() || mark.is_some() {
            st.post = without_doubled_marks(st.linear_unit, &st.post);
        }
        if let Some(m) = method {
            st.set_tolerance_method(m);
        }
        if let Some((name, _)) = text_style {
            st.text_style.clone_from(name);
        }
        let (a, b) = (serde_json::to_value(&before).unwrap_or(Value::Null), serde_json::to_value(&st).unwrap_or(Value::Null));
        let (Some(a), Some(b)) = (a.as_object(), b.as_object()) else { continue };
        let changed: serde_json::Map<String, Value> =
            b.iter().filter(|(k, v)| *k != "name" && a.get(*k) != Some(*v)).map(|(k, v)| (k.clone(), v.clone())).collect();
        if !changed.is_empty() {
            out.insert(*h, changed);
        }
    }
    Ok(out)
}

/// Per-dimension style overrides (DIMOVERRIDE): merge fields, or `clear` them.
pub(super) fn dim_override(s: &mut Session, p: &Value) -> Result<Value> {
    let hs = targets(s, p)?;
    let clear = bool_or(p, "clear", false);
    let fields: serde_json::Map<String, Value> = p
        .as_object()
        .map(|o| o.iter().filter(|(k, _)| !matches!(k.as_str(), "handles" | "handle" | "clear")).map(|(k, v)| (k.clone(), v.clone())).collect())
        .unwrap_or_default();
    // Validate against a scratch style; store canonical field names.
    let mut scratch = draftcraft_doc::DimStyle::default();
    let rejected = scratch.apply_fields(&fields);
    let good: serde_json::Map<String, Value> = fields
        .iter()
        .filter(|(k, _)| !rejected.contains(k))
        .filter_map(|(k, v)| draftcraft_doc::DimStyle::field_name(k).map(|f| (f.to_string(), v.clone())))
        .collect();
    if !clear && good.is_empty() {
        return Err(bad("dimoverride", format!("no valid dimension variables given (ignored: {})", rejected.join(", "))));
    }
    let d = s.doc_mut()?;
    let mut n = 0;
    for h in &hs {
        d.modify_entity(*h, |e| {
            if let EntityKind::Dimension(dm) = &mut e.kind {
                if clear {
                    dm.overrides.clear();
                }
                for (k, v) in &good {
                    dm.overrides.insert(k.clone(), v.clone());
                }
                dm.block = None;
                n += 1;
            }
        })?;
    }
    Ok(json!({ "changed": n, "ignored": rejected }))
}

fn run_tablestyle(s: &mut Session, p: &Value) -> Result<Value> {
    let d = s.doc_mut()?;
    if let Some(name) = str_param(p, "name").map(str::trim).filter(|n| !n.is_empty()) {
        let idx = match d.table_styles.iter().position(|t| t.name.eq_ignore_ascii_case(name)) {
            Some(i) => i,
            None => {
                d.table_styles.push(draftcraft_doc::TableStyle { name: name.to_string(), ..Default::default() });
                d.table_styles.len() - 1
            }
        };
        if let Some(st) = d.table_styles.get_mut(idx) {
            if let Some(h) = p.get("textHeight").and_then(Value::as_f64).filter(|h| h.is_finite() && *h > 0.0) {
                st.text_height = h;
            }
            if let Some(m) = p.get("margin").and_then(Value::as_f64).filter(|h| h.is_finite() && *h >= 0.0) {
                st.margin = m;
            }
            if let Some(b) = p.get("title").and_then(Value::as_bool) {
                st.title = b;
            }
            if let Some(b) = p.get("header").and_then(Value::as_bool) {
                st.header = b;
            }
        }
        super::table::tablestyle_cell_style(d, name, p)?;
        if bool_or(p, "current", true) {
            d.header.set_str("CTABLESTYLE", name);
        }
    }
    Ok(json!({ "current": d.header.str("CTABLESTYLE", "Standard"), "styles": serde_json::to_value(&d.table_styles).unwrap_or(Value::Null) }))
}

fn run_mleaderstyle(s: &mut Session, p: &Value) -> Result<Value> {
    let d = s.doc_mut()?;
    if let Some(name) = str_param(p, "name").map(str::trim).filter(|n| !n.is_empty()) {
        let idx = match d.mleader_styles.iter().position(|t| t.name.eq_ignore_ascii_case(name)) {
            Some(i) => i,
            None => {
                d.mleader_styles.push(draftcraft_doc::MLeaderStyle { name: name.to_string(), ..Default::default() });
                d.mleader_styles.len() - 1
            }
        };
        if let Some(st) = d.mleader_styles.get_mut(idx) {
            let num = |k: &str| p.get(k).and_then(Value::as_f64).filter(|h| h.is_finite() && *h >= 0.0);
            if let Some(v) = num("arrowSize") {
                st.arrow_size = v;
            }
            if let Some(v) = num("textHeight").filter(|v| *v > 0.0) {
                st.text_height = v;
            }
            if let Some(v) = num("landingGap") {
                st.landing_gap = v;
            }
            if let Some(v) = num("dogleg") {
                st.dogleg = v;
            }
            if let Some(t) = str_param(p, "textStyle") {
                st.text_style = t.to_string();
            }
            if let Some(a) = p.get("annotative").and_then(Value::as_bool) {
                st.annotative = a;
            }
        }
        if bool_or(p, "current", true) {
            d.header.set_str("CMLEADERSTYLE", name);
        }
    }
    Ok(json!({ "current": d.header.str("CMLEADERSTYLE", "Standard"), "styles": serde_json::to_value(&d.mleader_styles).unwrap_or(Value::Null) }))
}

fn run_ptype(s: &mut Session, p: &Value) -> Result<Value> {
    // PDMODE is a shape 0..=4 plus 32 (circle) and/or 64 (square).
    let mode = match p.get("pdmode") {
        None | Some(Value::Null) => None,
        Some(v) => Some(
            v.as_i64().filter(|m| (0..=100).contains(m) && m & !96 <= 4).ok_or_else(|| bad("ddptype", "`pdmode` must be 0..4, plus 32 and/or 64"))?,
        ),
    };
    let d = s.doc_mut()?;
    if let Some(m) = mode {
        d.header.set_i64("PDMODE", m);
    }
    if let Some(z) = p.get("pdsize").and_then(Value::as_f64) {
        d.header.set_f64("PDSIZE", z);
    }
    ok()
}

fn run_rename(s: &mut Session, p: &Value) -> Result<Value> {
    let table = str_param(p, "table").unwrap_or("layer").to_ascii_lowercase();
    let from = str_param(p, "from").ok_or_else(|| bad("rename", "`from` is required"))?.to_string();
    let to = str_param(p, "to").ok_or_else(|| bad("rename", "`to` is required"))?.to_string();
    match table.as_str() {
        "layer" => {
            // The command body, not `execute`: RENAME records the one undo step.
            let set = find_command("layer.set").ok_or_else(|| bad("rename", "no layer.set command"))?;
            (set.run)(s, &json!({ "name": from, "newName": to }))?;
        }
        "block" => rename::block(s, &from, &to)?,
        "mleaderstyle" | "multileaderstyle" => rename::simple(s, "mleaderstyle", &from, &to)?,
        "tablestyle" | "view" | "ucs" => rename::simple(s, &table, &from, &to)?,
        "style" | "textstyle" => {
            run_style_rename(s, &json!({ "from": from, "to": to }))?;
        }
        "dimstyle" => {
            run_dimstyle_rename(s, &json!({ "from": from, "to": to }))?;
        }
        "linetype" | "ltype" => {
            // Stored trimmed, as -RENAME types it: lookups compare names untrimmed.
            let to = to.trim().to_string();
            if !rename::valid_name(&to) {
                return Err(bad("rename", format!("`{to}` is not a valid linetype name")));
            }
            let d = s.doc_mut()?;
            if ["ByBlock", "ByLayer", "Continuous"].iter().any(|n| from.eq_ignore_ascii_case(n)) {
                return Err(bad("rename", format!("the {from} linetype cannot be renamed")));
            }
            if d.linetype(&to).is_some() && !to.eq_ignore_ascii_case(&from) {
                return Err(bad("rename", format!("a linetype `{to}` already exists")));
            }
            let st = d.linetypes.iter_mut().find(|t| t.name.eq_ignore_ascii_case(&from)).ok_or_else(|| bad("rename", "no such linetype"))?;
            st.name = to.clone();
            // References follow the new name.
            let fix = |n: &mut String| {
                if n.eq_ignore_ascii_case(&from) {
                    *n = to.clone();
                }
            };
            d.layers.iter_mut().for_each(|l| fix(&mut l.linetype));
            if d.header.str("CELTYPE", "ByLayer").eq_ignore_ascii_case(&from) {
                d.header.set_str("CELTYPE", &to);
            }
            let users = |st: &draftcraft_doc::EntityStore| -> Vec<draftcraft_doc::Handle> {
                st.iter().filter(|e| e.common.linetype.eq_ignore_ascii_case(&from)).map(|e| e.handle).collect()
            };
            let mut hs = users(&d.model);
            hs.extend(d.layouts.iter().flat_map(|l| users(&l.entities)));
            for h in hs {
                d.modify_entity(h, |e| fix(&mut e.common.linetype))?;
            }
            for block in d.blocks.values_mut() {
                let hs = users(&block.entities);
                if !hs.is_empty() {
                    let b = std::sync::Arc::make_mut(block);
                    for h in hs {
                        b.entities.modify(h, |e| fix(&mut e.common.linetype));
                    }
                }
            }
        }
        _ => return Err(bad("rename", "unsupported table")),
    }
    ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn properties_set_rejects_out_of_range_colour() {
        let mut s = Session::new();
        s.execute("line", &json!({ "points": [[0, 0], [50, 0]] })).unwrap();
        let h = s.doc().unwrap().model.last().unwrap().handle.hex();
        s.execute("properties.set", &json!({ "handles": [h], "color": 1 })).unwrap();
        let col = |s: &Session| s.doc().unwrap().model.last().unwrap().common.color;
        for bad in [300, -5, 257] {
            let e = s.execute("properties.set", &json!({ "handles": [h], "color": bad })).unwrap_err();
            assert!(e.to_string().contains("bad colour"), "{e}");
            assert_eq!(col(&s), Color::Index(1));
        }
        s.execute("properties.set", &json!({ "handles": [h], "color": 256 })).unwrap();
        assert_eq!(col(&s), Color::ByLayer);
        s.execute("properties.set", &json!({ "handles": [h], "color": 0 })).unwrap();
        assert_eq!(col(&s), Color::ByBlock);
    }

    #[test]
    fn rename_linetype_rejects_invalid_names() {
        let mut s = Session::new();
        s.execute("linetype", &json!({ "load": "DASHED" })).unwrap();
        for to in ["", "  ", "A;B", "A|B", "*X"] {
            let r = s.execute("rename", &json!({ "table": "linetype", "from": "DASHED", "to": to }));
            assert!(r.is_err(), "renamed DASHED to {to:?}: {r:?}");
            assert!(s.doc().unwrap().linetype("DASHED").is_some());
        }
        s.execute("rename", &json!({ "table": "linetype", "from": "DASHED", "to": " DASH2 " })).unwrap();
        assert!(s.doc().unwrap().linetype("DASH2").is_some());
    }

    #[test]
    fn properties_set_rejects_unloaded_linetype() {
        let mut s = Session::new();
        s.execute("linetype", &json!({ "load": "DASHED" })).unwrap();
        s.execute("line", &json!({ "points": [[0, 0], [50, 0]] })).unwrap();
        let h = s.doc().unwrap().model.last().unwrap().handle.hex();
        s.execute("properties.set", &json!({ "handles": [h], "linetype": "DASHED" })).unwrap();
        assert!(s.execute("properties.set", &json!({ "handles": [h], "linetype": "NOPE" })).is_err());
        let lt = |s: &Session| s.doc().unwrap().model.last().unwrap().common.linetype.clone();
        assert_eq!(lt(&s), "DASHED");
        for ok in ["ByBlock", "ByLayer"] {
            s.execute("properties.set", &json!({ "handles": [h], "linetype": ok })).unwrap();
            assert_eq!(lt(&s), ok);
        }
    }
}
