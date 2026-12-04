//! Annotative scaling.
//!
//! An annotation scale ("1:50") says how many drawing units one paper unit stands for. The
//! drawing keeps a list of them (SCALELISTEDIT) and a current one (`CANNOSCALE`). An annotative
//! object (text, MText, dimension, multileader, hatch, block reference) stores its size as it
//! should measure on paper and the set of scales it supports ([`Common::anno_scales`]); in a view
//! it draws at paper size × that view's annotation scale, and only in views whose scale it
//! supports unless `ANNOALLVISIBLE` is 1. Model space is seen at `CANNOSCALE`, a layout viewport
//! at its viewport scale, and paper space itself at 1:1.

use draftcraft_geom::{Mat3, Vec3};
use serde::{Deserialize, Serialize};

use crate::{Common, Drawing, Entity, EntityKind};

/// A named annotation scale: `paper_units` on paper show `drawing_units` of the drawing.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnnoScale {
    pub name: String,
    pub paper_units: f64,
    pub drawing_units: f64,
}

/// The most scales a drawing's list or one object holds (hostile files and parameters).
pub const MAX_SCALES: usize = 1000;

impl AnnoScale {
    pub fn new(name: &str, paper_units: f64, drawing_units: f64) -> Self {
        AnnoScale { name: name.to_string(), paper_units, drawing_units }
    }
    /// The 1:1 scale.
    pub fn unit() -> Self {
        AnnoScale::new("1:1", 1.0, 1.0)
    }
    /// Both units finite and positive (and their ratio usable).
    pub fn is_valid(&self) -> bool {
        let ok = |v: f64| v.is_finite() && v > 0.0;
        ok(self.paper_units) && ok(self.drawing_units) && ok(self.drawing_units / self.paper_units)
    }
    /// Drawing units per paper unit (1:50 → 50): what an annotative object's paper size is
    /// multiplied by. 1 for an invalid scale.
    pub fn factor(&self) -> f64 {
        if self.is_valid() { self.drawing_units / self.paper_units } else { 1.0 }
    }
    /// Whether this scale has the ratio `factor` (drawing units per paper unit).
    pub fn has_factor(&self, factor: f64) -> bool {
        same_factor(self.factor(), factor)
    }
}

/// Two scale factors are the same ratio (relative tolerance).
pub fn same_factor(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1e-12)
}

/// The default metric scale list.
pub fn metric_scales() -> Vec<AnnoScale> {
    let mut v: Vec<AnnoScale> =
        [1.0, 2.0, 4.0, 5.0, 8.0, 10.0, 16.0, 20.0, 30.0, 40.0, 50.0, 100.0].iter().map(|n| AnnoScale::new(&format!("1:{n}"), 1.0, *n)).collect();
    v.extend([2.0, 4.0, 8.0, 10.0, 100.0].iter().map(|n| AnnoScale::new(&format!("{n}:1"), *n, 1.0)));
    v
}

/// The default imperial scale list: the metric ratios, then the architectural inch-to-foot
/// scales.
pub fn imperial_scales() -> Vec<AnnoScale> {
    let mut v = metric_scales();
    let arch: [(&str, f64); 15] = [
        ("1/128\" = 1'-0\"", 1.0 / 128.0),
        ("1/64\" = 1'-0\"", 1.0 / 64.0),
        ("1/32\" = 1'-0\"", 1.0 / 32.0),
        ("1/16\" = 1'-0\"", 1.0 / 16.0),
        ("3/32\" = 1'-0\"", 3.0 / 32.0),
        ("1/8\" = 1'-0\"", 1.0 / 8.0),
        ("3/16\" = 1'-0\"", 3.0 / 16.0),
        ("1/4\" = 1'-0\"", 0.25),
        ("3/8\" = 1'-0\"", 0.375),
        ("1/2\" = 1'-0\"", 0.5),
        ("3/4\" = 1'-0\"", 0.75),
        ("1\" = 1'-0\"", 1.0),
        ("1-1/2\" = 1'-0\"", 1.5),
        ("3\" = 1'-0\"", 3.0),
        ("6\" = 1'-0\"", 6.0),
    ];
    v.extend(arch.iter().map(|(n, p)| AnnoScale::new(n, *p, 12.0)));
    v.push(AnnoScale::new("1'-0\" = 1'-0\"", 12.0, 12.0));
    v
}

/// Kinds that can be annotative.
pub fn can_be_annotative(k: &EntityKind) -> bool {
    matches!(
        k,
        EntityKind::Text(_) | EntityKind::MText(_) | EntityKind::Dimension(_) | EntityKind::MLeader(_) | EntityKind::Hatch(_) | EntityKind::Insert(_)
    )
}

/// An annotative object: a kind that can be annotative, with at least one supported scale.
pub fn is_annotative(e: &Entity) -> bool {
    !e.common.anno_scales.is_empty() && can_be_annotative(&e.kind)
}

/// Make `e` annotative (supporting `current` when it supports no scale yet) or not. Kinds that
/// can't be annotative are left alone.
fn is_false(b: &bool) -> bool {
    !*b
}

/// Per-scale placement and cached geometry for an annotative entity (from AutoCAD's
/// `ACDB_ANNOTATIONSCALES` `OBJECTCONTEXTDATA`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnnoContext {
    /// Scale name (matches an `AnnoScale::name` in [`Common::anno_scales`], e.g. `"1:50"`).
    pub scale: String,
    /// Scale factor (drawing units per paper unit, e.g. `50.0`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub factor: Option<f64>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub is_default: bool,
    #[serde(flatten)]
    pub data: AnnoContextData,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum AnnoContextData {
    Dimension {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        defpt: Option<Vec3>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        p13: Option<Vec3>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        p14: Option<Vec3>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        p15: Option<Vec3>,
        text_mid: Vec3,
        #[serde(default, skip_serializing_if = "is_false")]
        user_text_pos: bool,
        #[serde(default)]
        text_rotation: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        block: Option<String>,
        #[serde(default, skip_serializing_if = "serde_json::Map::is_empty")]
        overrides: serde_json::Map<String, serde_json::Value>,
    },
    MText {
        insert: Vec3,
        #[serde(default)]
        rotation: f64,
        #[serde(default)]
        attach: u8,
        #[serde(default)]
        width: f64,
    },
    Text {
        insert: Vec3,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        align_pt: Option<Vec3>,
        #[serde(default)]
        rotation: f64,
        #[serde(default)]
        halign: u8,
    },
    Insert {
        insert: Vec3,
        #[serde(default)]
        rotation: f64,
        scale: Vec3,
    },
}

pub fn set_annotative(e: &mut Entity, on: bool, current: &AnnoScale) {
    if !on {
        e.common.anno_scales.clear();
        e.common.anno_contexts.clear();
    } else if can_be_annotative(&e.kind) && e.common.anno_scales.is_empty() {
        e.common.anno_scales.push(current.clone());
    }
}

/// How an object draws in a view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AnnoDraw {
    /// Not annotative: as stored.
    Plain,
    /// Annotative, at this factor (drawing units per paper unit).
    Scaled(f64),
    /// Annotative and not supporting the view's scale, with `ANNOALLVISIBLE` 0.
    Hidden,
}

impl Common {
    /// Whether these properties list a scale with the ratio `factor`.
    pub fn supports_factor(&self, factor: f64) -> bool {
        self.anno_scales.iter().any(|s| s.has_factor(factor))
    }
    /// Whether these properties list the scale named `name`.
    pub fn supports_scale(&self, name: &str) -> bool {
        self.anno_scales.iter().any(|s| s.name.eq_ignore_ascii_case(name))
    }
    /// Stored per-scale context matching `factor` (either directly or through `anno_scales`).
    pub fn anno_context_for(&self, factor: f64) -> Option<&AnnoContext> {
        self.anno_contexts.iter().find(|c| {
            c.factor.is_some_and(|cf| same_factor(cf, factor))
                || self.anno_scales.iter().find(|s| s.name.eq_ignore_ascii_case(&c.scale)).is_some_and(|s| s.has_factor(factor))
        })
    }
    /// The context AutoCAD uses when the view's scale is not in the object's list: the one
    /// flagged default (`ACDB` group 290), else the authored scale, else the first context.
    pub fn default_anno_context(&self) -> Option<&AnnoContext> {
        let valid = |c: &&AnnoContext| self.anno_scales.is_empty() || self.supports_scale(&c.scale);
        self.anno_contexts
            .iter()
            .filter(valid)
            .find(|c| c.is_default)
            .or_else(|| {
                self.anno_authored
                    .filter(|a| a.is_finite() && *a > 0.0 && self.supports_factor(*a))
                    .and_then(|a| self.anno_context_for(a))
                    .filter(valid)
            })
            .or_else(|| self.anno_contexts.iter().find(valid))
    }
    /// Scale factor of [`Self::default_anno_context`], or the authored factor (when still in
    /// `anno_scales`), or the first listed scale: used with `ANNOALLVISIBLE` 1 when the view's
    /// scale is unsupported.
    pub fn fallback_anno_factor(&self) -> Option<f64> {
        let from_ctx = |c: &AnnoContext| {
            c.factor
                .filter(|f| f.is_finite() && *f > 0.0)
                .or_else(|| self.anno_scales.iter().find(|s| s.name.eq_ignore_ascii_case(&c.scale)).map(|s| s.factor()))
        };
        self.default_anno_context()
            .and_then(from_ctx)
            .or_else(|| self.anno_authored.filter(|a| a.is_finite() && *a > 0.0 && self.supports_factor(*a)))
            .or_else(|| self.anno_scales.first().map(|s| s.factor()))
    }
    /// The scale name to show for this object: the view's current scale when the object
    /// supports it, otherwise the default context's name, otherwise the first listed scale.
    pub fn displayed_anno_scale(&self, current: &str) -> Option<&str> {
        if self.supports_scale(current) {
            return self.anno_scales.iter().find(|s| s.name.eq_ignore_ascii_case(current)).map(|s| s.name.as_str());
        }
        if let Some(c) = self.default_anno_context() {
            return Some(c.scale.as_str());
        }
        self.anno_scales.first().map(|s| s.name.as_str())
    }
    /// Transform stored per-scale contexts along with the entity's geometry.
    pub fn transform_anno_contexts(&mut self, m: &Mat3) {
        let t3 = |p: &mut Vec3| {
            let q = m.apply(p.xy());
            p.x = q.x;
            p.y = q.y;
        };
        let s = m.scale_factor();
        let rot = m.rotation();
        let mirror = m.is_mirroring();
        for ctx in &mut self.anno_contexts {
            match &mut ctx.data {
                AnnoContextData::Dimension { defpt, p13, p14, p15, text_mid, block, .. } => {
                    for pt in [defpt.as_mut(), p13.as_mut(), p14.as_mut(), p15.as_mut()].into_iter().flatten() {
                        t3(pt);
                    }
                    t3(text_mid);
                    *block = None;
                }
                AnnoContextData::MText { insert, rotation, width, .. } => {
                    t3(insert);
                    *width *= s;
                    *rotation = draftcraft_geom::norm_angle(*rotation + rot);
                }
                AnnoContextData::Text { insert, align_pt, rotation, .. } => {
                    t3(insert);
                    if let Some(a) = align_pt {
                        t3(a);
                    }
                    *rotation = draftcraft_geom::norm_angle(if mirror { std::f64::consts::PI + rot - (*rotation - rot) } else { *rotation + rot });
                }
                AnnoContextData::Insert { insert, rotation, scale } => {
                    t3(insert);
                    scale.x *= s;
                    scale.y *= s;
                    scale.z *= s;
                    *rotation = draftcraft_geom::norm_angle(*rotation + rot);
                    if mirror {
                        scale.x = -scale.x;
                        *rotation = draftcraft_geom::norm_angle(std::f64::consts::PI + rot - (*rotation - rot));
                    }
                }
            }
        }
    }
}

/// How `e` draws in a view whose annotation scale is `view` (drawing units per paper unit). An
/// object that doesn't support the view's scale shows at its default context (group 290), else
/// its authored or first scale, when `all_visible`.
pub fn anno_draw(e: &Entity, view: f64, all_visible: bool) -> AnnoDraw {
    if !is_annotative(e) {
        return AnnoDraw::Plain;
    }
    if e.common.supports_factor(view) {
        return AnnoDraw::Scaled(if view.is_finite() && view > 0.0 { view } else { 1.0 });
    }
    if all_visible && let Some(f) = e.common.fallback_anno_factor() {
        return AnnoDraw::Scaled(f);
    }
    AnnoDraw::Hidden
}

/// `e` as it draws at annotation scale `f`: its paper sizes (text height and width, dimension
/// overall scale, multileader arrow, landing and content, hatch pattern scale, block scale and
/// attributes) multiplied by `f`. A dimension uses the matching (or, via [`anno_draw`], fallback)
/// context's definition points, overrides, and stored `*D` block when present; without a context
/// it is regenerated from its definition at that scale. Other kinds come back unchanged.
pub fn anno_scaled(e: &Entity, f: f64) -> Entity {
    let view = if f.is_finite() && f > 0.0 { f } else { 1.0 };
    let authored = e.common.anno_authored.filter(|a| a.is_finite() && *a > 0.0).unwrap_or(1.0);
    let f = view / authored;
    let ctx = e.common.anno_context_for(view);
    let mut out = e.clone();
    match &mut out.kind {
        EntityKind::Text(t) => {
            t.height *= f;
            if let Some(AnnoContext { data: AnnoContextData::Text { insert, align_pt, rotation, .. }, .. }) = ctx {
                t.insert = *insert;
                t.align_pt = *align_pt;
                t.rotation = *rotation;
            }
        }
        EntityKind::MText(t) => {
            t.height *= f;
            t.width *= f;
            if let Some(c) = &mut t.columns {
                c.scale(f);
            }
            if let Some(AnnoContext { data: AnnoContextData::MText { insert, rotation, attach, width }, .. }) = ctx {
                t.insert = *insert;
                t.rotation = *rotation;
                if (1..=9).contains(attach) {
                    t.attach = *attach;
                }
                if *width > 0.0 && width.is_finite() {
                    t.width = *width;
                }
            }
        }
        EntityKind::Dimension(dm) => {
            // DimStyle stores paper sizes, so the overall scale is always the view factor `view`
            // (not `view / authored`), and stored per-scale context provides that scale's own
            // definition points, text placement, overrides, and cached `*D` block when present.
            if let Some(AnnoContext {
                data: AnnoContextData::Dimension { defpt, p13, p14, p15, text_mid, user_text_pos, text_rotation, block, overrides },
                ..
            }) = ctx
            {
                if let Some(p) = defpt {
                    // ANGDIM context stores one extra point (DXF 11): the arc location. On a
                    // 2-line angular dimension that is p16, not defpt (defpt is a line end).
                    // Writing it onto defpt flips a line and the dimension arc becomes the
                    // reflex complement (a near-full circle).
                    if matches!(dm.kind, crate::DimKind::Angular) {
                        dm.p16 = *p;
                    } else {
                        dm.defpt = *p;
                    }
                }
                if let Some(p) = p13 {
                    dm.p13 = *p;
                }
                if let Some(p) = p14 {
                    dm.p14 = *p;
                }
                if let Some(p) = p15 {
                    dm.p15 = *p;
                }
                dm.text_mid = *text_mid;
                dm.user_text_pos = *user_text_pos;
                dm.text_rotation = *text_rotation;
                for (k, v) in overrides {
                    dm.overrides.insert(k.clone(), v.clone());
                }
                // Keep the entity's *D block when the context did not resolve one: dropping it
                // forces a regenerate that can draw the wrong sweep.
                if let Some(b) = block.clone().filter(|b| !b.is_empty()) {
                    dm.block = Some(b);
                }
            } else {
                dm.block = None;
            }
            dm.overrides.insert("scale".into(), serde_json::json!(view));
        }
        EntityKind::MLeader(m) => {
            let land = m.landing;
            m.arrow_size *= f;
            m.dogleg *= f;
            if let Some(t) = &mut m.text {
                t.insert = land + (t.insert - land) * f;
                t.height *= f;
                t.width *= f;
                if let Some(c) = &mut t.columns {
                    c.scale(f);
                }
            }
            if let Some(ins) = &mut m.block {
                ins.insert = land + (ins.insert - land) * f;
                ins.scale = ins.scale * f;
            }
        }
        EntityKind::Hatch(h) if !h.solid => h.scale *= f,
        EntityKind::Insert(ins) => {
            let o = ins.insert;
            ins.scale = ins.scale * f;
            ins.col_spacing *= f;
            ins.row_spacing *= f;
            for a in &mut ins.attribs {
                a.text.insert = o + (a.text.insert - o) * f;
                a.text.align_pt = a.text.align_pt.map(|p| o + (p - o) * f);
                a.text.height *= f;
                if let Some(ml) = &mut a.multiline {
                    ml.mtext.insert = o + (ml.mtext.insert - o) * f;
                    ml.mtext.height *= f;
                    ml.mtext.width *= f;
                }
            }
            if let Some(AnnoContext { data: AnnoContextData::Insert { insert, rotation, scale }, .. }) = ctx {
                let shift = *insert - o;
                for a in &mut ins.attribs {
                    a.text.insert = a.text.insert + shift;
                    a.text.align_pt = a.text.align_pt.map(|p| p + shift);
                    if let Some(ml) = &mut a.multiline {
                        ml.mtext.insert = ml.mtext.insert + shift;
                    }
                }
                ins.insert = *insert;
                ins.rotation = *rotation;
                ins.scale = *scale;
            }
        }
        _ => {}
    }
    out
}

impl Drawing {
    /// The scale named `name` in the drawing's scale list (case-insensitive).
    pub fn anno_scale(&self, name: &str) -> Option<&AnnoScale> {
        let n = name.trim();
        self.scales.iter().find(|s| s.name.eq_ignore_ascii_case(n))
    }
    /// The current annotation scale (`CANNOSCALE`); 1:1 when it names no scale of the list.
    pub fn current_anno_scale(&self) -> AnnoScale {
        let name = self.header.str("CANNOSCALE", "1:1");
        self.anno_scale(&name).filter(|s| s.is_valid()).cloned().unwrap_or_else(AnnoScale::unit)
    }
    /// Whether annotative objects that don't support the view's scale show (`ANNOALLVISIBLE`).
    pub fn anno_all_visible(&self) -> bool {
        self.header.i64("ANNOALLVISIBLE", 1) != 0
    }
    /// How top-level object `e` draws outside a viewport: in a layout's paper space at 1:1
    /// (paper space shows every annotative object), elsewhere (model space, or an object not in
    /// the drawing yet) as [`anno_draw`] at the current annotation scale.
    pub fn anno_draw(&self, e: &Entity) -> AnnoDraw {
        if !is_annotative(e) {
            return AnnoDraw::Plain;
        }
        if !self.model.contains(e.handle) && self.layouts.iter().any(|l| l.entities.contains(e.handle)) {
            return AnnoDraw::Scaled(1.0);
        }
        anno_draw(e, self.current_anno_scale().factor(), self.anno_all_visible())
    }
    /// Whether new objects of this kind are annotative: text and MText with an annotative text
    /// style, dimensions with an annotative dimension style, multileaders with an annotative
    /// multileader style, hatches while `HPANNOTATIVE` is 1, references to annotative blocks.
    pub fn annotative_by_style(&self, k: &EntityKind) -> bool {
        match k {
            EntityKind::Text(t) => self.text_style(&t.style).is_some_and(|s| s.annotative),
            EntityKind::MText(t) => self.text_style(&t.style).is_some_and(|s| s.annotative),
            EntityKind::Dimension(dm) => self.dim_style(&dm.style).is_some_and(|s| s.annotative),
            EntityKind::MLeader(m) => self.mleader_styles.iter().find(|s| s.name.eq_ignore_ascii_case(&m.style)).is_some_and(|s| s.annotative),
            EntityKind::Hatch(_) => self.header.i64("HPANNOTATIVE", 0) != 0,
            EntityKind::Insert(ins) => self.block(&ins.block).is_some_and(|b| b.annotative),
            _ => false,
        }
    }
}
