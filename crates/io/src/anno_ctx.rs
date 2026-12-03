//! Shared reader/resolver for AutoCAD `AcDbContextDataManager` → `ACDB_ANNOTATIONSCALES`
//! (`ACDB_*OBJECTCONTEXTDATA_CLASS`) across DWG and DXF.

use std::collections::HashMap;

use draftcraft_doc::{AnnoContext, AnnoContextData, AnnoScale, Drawing, Entity, EntityKind, MAX_SCALES};
use draftcraft_geom::Vec3;
use draftcraft_dxf::Tag;

/// Parsed fields of one `ACDB_*OBJECTCONTEXTDATA_CLASS` record.
pub(crate) struct RawAnnoCtx {
    pub scale_handle: String,
    pub is_default: bool,
    pub data: Option<AnnoContextData>,
}

fn tag_f(tags: &[Tag], code: i32) -> Option<f64> {
    tags.iter().find(|t| t.code == code).map(Tag::f64).filter(|v| v.is_finite())
}

fn tag_i(tags: &[Tag], code: i32) -> Option<i64> {
    tags.iter().find(|t| t.code == code).map(Tag::i64)
}

fn tag_b(tags: &[Tag], code: i32) -> Option<bool> {
    tag_i(tags, code).map(|v| v != 0)
}

fn tag_s(tags: &[Tag], code: i32) -> Option<String> {
    tags.iter().find(|t| t.code == code).map(Tag::str)
}

fn tag_pt(tags: &[Tag], base: i32) -> Option<Vec3> {
    let x = tag_f(tags, base)?;
    let y = tag_f(tags, base + 10)?;
    let z = tag_f(tags, base + 20).unwrap_or(0.0);
    Some(Vec3::new(x, y, z))
}

/// Parse a DXF/decoded-DWG `ACDB_*OBJECTCONTEXTDATA_CLASS` object's tags.
/// `blocks_by_hex` maps upper-case `BLOCK_RECORD` hex handles to block names when DXF group `2`
/// carries a handle rather than a `*D` block name.
pub(crate) fn parse_context_tags(kind: &str, tags: &[Tag], blocks_by_hex: &HashMap<String, String>) -> Option<RawAnnoCtx> {
    let k = kind.trim().to_ascii_uppercase();
    // `340` is the SCALE handle on AcDbAnnotScaleObjectContextData; everything after it belongs
    // to the entity-specific subclass (so group 70 before 340 is class_version, and after 340
    // is the subclass field such as dimatfit / attachment / horizontal_mode).
    let scale_pos = tags.iter().position(|t| t.code == 340)?;
    let scale_handle = tags[scale_pos].str().trim().to_ascii_uppercase();
    if scale_handle.is_empty() || scale_handle == "0" {
        return None;
    }
    let head = &tags[..scale_pos];
    let tail = tags.get(scale_pos + 1..).unwrap_or(&[]);
    let is_default = tag_b(head, 290).unwrap_or(false);

    let data = match k.as_str() {
        "ACDB_ALDIMOBJECTCONTEXTDATA_CLASS"
        | "ALDIMOBJECTCONTEXTDATA"
        | "ACDB_ANGDIMOBJECTCONTEXTDATA_CLASS"
        | "ANGDIMOBJECTCONTEXTDATA"
        | "ACDB_DMDIMOBJECTCONTEXTDATA_CLASS"
        | "DMDIMOBJECTCONTEXTDATA"
        | "ACDB_ORDDIMOBJECTCONTEXTDATA_CLASS"
        | "ORDDIMOBJECTCONTEXTDATA"
        | "ACDB_RADIMOBJECTCONTEXTDATA_CLASS"
        | "RADIMOBJECTCONTEXTDATA"
        | "ACDB_RADIMLGOBJECTCONTEXTDATA_CLASS"
        | "RADIMLGOBJECTCONTEXTDATA" => parse_dim_context(&k, tail, blocks_by_hex),
        "ACDB_MTEXTOBJECTCONTEXTDATA_CLASS" | "MTEXTOBJECTCONTEXTDATA" => {
            let insert = tag_pt(tail, 10)?;
            let xdir = tag_pt(tail, 11).unwrap_or(Vec3::new(1.0, 0.0, 0.0));
            let rotation = if xdir.xy().len() > 1e-12 { draftcraft_geom::norm_angle(xdir.y.atan2(xdir.x)) } else { 0.0 };
            let attach = tag_i(tail, 70).and_then(|v| u8::try_from(v).ok()).unwrap_or(1);
            let width = tag_f(tail, 40).unwrap_or(0.0);
            Some(AnnoContextData::MText { insert, rotation, attach, width })
        }
        "ACDB_TEXTOBJECTCONTEXTDATA_CLASS" | "TEXTOBJECTCONTEXTDATA" => {
            let insert = tag_pt(tail, 10)?;
            let align_pt = tag_pt(tail, 11).filter(|p| p.xy().len() > 1e-12 || tag_i(tail, 70).unwrap_or(0) != 0);
            let rotation = tag_f(tail, 50).map(f64::to_radians).unwrap_or(0.0);
            let halign = tag_i(tail, 70).and_then(|v| u8::try_from(v).ok()).unwrap_or(0);
            Some(AnnoContextData::Text { insert, align_pt, rotation, halign })
        }
        "ACDB_BLKREFOBJECTCONTEXTDATA_CLASS" | "BLKREFOBJECTCONTEXTDATA" => {
            let insert = tag_pt(tail, 10)?;
            let rotation = tag_f(tail, 50).map(f64::to_radians).unwrap_or(0.0);
            let sx = tag_f(tail, 41).or_else(|| tag_f(tail, 42)).unwrap_or(1.0);
            let sy = tag_f(tail, 42).unwrap_or(sx);
            let sz = tag_f(tail, 43).unwrap_or(sx);
            Some(AnnoContextData::Insert { insert, rotation, scale: Vec3::new(sx, sy, sz) })
        }
        _ => None,
    };

    Some(RawAnnoCtx { scale_handle, is_default, data })
}

fn parse_dim_context(kind: &str, tail: &[Tag], blocks_by_hex: &HashMap<String, String>) -> Option<AnnoContextData> {
    let text_mid = tag_pt(tail, 10)?;
    let is_def_textloc = tag_b(tail, 294).unwrap_or(true);
    let text_rotation = tag_f(tail, 140).unwrap_or(0.0);
    let block = tag_s(tail, 2).and_then(|raw| {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return None;
        }
        let up = trimmed.to_ascii_uppercase();
        if let Some(name) = blocks_by_hex.get(&up) {
            Some(name.clone())
        } else if trimmed.starts_with('*') {
            Some(trimmed.to_string())
        } else {
            None
        }
    });
    let mut overrides = serde_json::Map::new();
    let ov = tag_i(tail, 280).unwrap_or(0);
    if ov & 1 != 0
        && let Some(v) = tag_b(tail, 298)
    {
        overrides.insert("forceLineInside".into(), serde_json::json!(v));
    }
    if ov & 2 != 0
        && let Some(v) = tag_b(tail, 291)
    {
        overrides.insert("suppressOutsideArrows".into(), serde_json::json!(v));
    }
    if ov & 8 != 0
        && let Some(v) = tag_b(tail, 292)
    {
        overrides.insert("textInside".into(), serde_json::json!(v));
    }

    let (mut defpt, mut p13, mut p14, mut p15) = (None, None, None, None);
    match kind {
        "ACDB_ALDIMOBJECTCONTEXTDATA_CLASS"
        | "ALDIMOBJECTCONTEXTDATA"
        | "ACDB_ANGDIMOBJECTCONTEXTDATA_CLASS"
        | "ANGDIMOBJECTCONTEXTDATA"
        | "ACDB_RADIMOBJECTCONTEXTDATA_CLASS"
        | "RADIMOBJECTCONTEXTDATA" => {
            defpt = tag_pt(tail, 11);
        }
        "ACDB_DMDIMOBJECTCONTEXTDATA_CLASS" | "DMDIMOBJECTCONTEXTDATA" => {
            p15 = tag_pt(tail, 11);
            defpt = tag_pt(tail, 12);
        }
        "ACDB_ORDDIMOBJECTCONTEXTDATA_CLASS" | "ORDDIMOBJECTCONTEXTDATA" => {
            p13 = tag_pt(tail, 11);
            p14 = tag_pt(tail, 12);
        }
        _ => {}
    }

    Some(AnnoContextData::Dimension {
        defpt,
        p13,
        p14,
        p15,
        text_mid,
        user_text_pos: !is_def_textloc,
        text_rotation,
        block,
        overrides,
    })
}

/// Resolve an entity's `anno_scales`, `anno_authored`, and `anno_contexts` from its
/// `xdictionary -> AcDbContextDataManager -> ACDB_ANNOTATIONSCALES` chain (or fallback
/// `AcadAnnotative` flag), returning the context-data object and dictionary handles traversed.
pub(crate) fn resolve_entity_anno(
    xdict_handle: Option<&str>,
    annotative_flag: Option<bool>,
    dicts: &HashMap<String, Vec<(String, String)>>,
    scales: &HashMap<String, AnnoScale>,
    contexts: &HashMap<String, RawAnnoCtx>,
    current_scale: &AnnoScale,
) -> (Vec<AnnoScale>, Option<f64>, Vec<AnnoContext>, Vec<String>) {
    let mut visited = Vec::new();
    let mut out_scales: Vec<AnnoScale> = Vec::new();
    let mut out_contexts: Vec<AnnoContext> = Vec::new();
    let mut authored: Option<f64> = None;

    let find_entry = |dict_h: &str, key: &str| -> Option<String> {
        let entries = dicts.get(dict_h)?;
        entries.iter().find(|(k, _)| k.trim().eq_ignore_ascii_case(key)).map(|(_, h)| h.clone())
    };

    if let Some(xd) = xdict_handle.filter(|s| !s.is_empty() && *s != "0")
        && let Some(mgr) = find_entry(xd, "AcDbContextDataManager")
    {
        visited.push(mgr.clone());
        if let Some(anno_dict) = find_entry(&mgr, "ACDB_ANNOTATIONSCALES") {
            visited.push(anno_dict.clone());
            if let Some(entries) = dicts.get(&anno_dict) {
                for (_, ctx_h) in entries {
                    visited.push(ctx_h.clone());
                    let Some(raw) = contexts.get(ctx_h) else { continue };
                    let Some(sc) = scales.get(&raw.scale_handle) else { continue };
                    if !sc.is_valid() || sc.name.trim().is_empty() {
                        continue;
                    }
                    if out_scales.len() < MAX_SCALES && !out_scales.iter().any(|s| s.name.eq_ignore_ascii_case(&sc.name)) {
                        out_scales.push(sc.clone());
                    }
                    if raw.is_default && authored.is_none() {
                        authored = Some(sc.factor());
                    }
                    if let Some(data) = raw.data.clone()
                        && out_contexts.len() < MAX_SCALES
                        && !out_contexts.iter().any(|c| c.scale.eq_ignore_ascii_case(&sc.name))
                    {
                        out_contexts.push(AnnoContext {
                            scale: sc.name.clone(),
                            factor: Some(sc.factor()),
                            is_default: raw.is_default,
                            data,
                        });
                    }
                }
            }
        }
    }

    if annotative_flag == Some(false) {
        return (Vec::new(), None, Vec::new(), visited);
    }

    if out_scales.is_empty() && annotative_flag == Some(true) {
        out_scales.push(current_scale.clone());
        authored = Some(current_scale.factor());
    } else if authored.is_none() {
        authored = out_scales.first().map(AnnoScale::factor);
    }

    (out_scales, authored, out_contexts, visited)
}

/// Apply `(scales, authored, contexts)` onto `e` when `e` can be annotative and has no scales yet.
pub(crate) fn apply_to_entity(e: &mut Entity, scales: Vec<AnnoScale>, authored: Option<f64>, contexts: Vec<AnnoContext>) {
    if scales.is_empty() || !draftcraft_doc::can_be_annotative(&e.kind) || !e.common.anno_scales.is_empty() {
        return;
    }
    e.common.anno_scales = scales;
    e.common.anno_authored = authored.filter(|a| a.is_finite() && *a > 0.0);
    e.common.anno_contexts = contexts;
}

/// Iterate and mutate every entity in `d` (model, layouts, and blocks) matching `f`.
pub(crate) fn for_each_entity_mut(d: &mut Drawing, mut f: impl FnMut(&mut Entity)) {
    let handles_model: Vec<_> = d.model.iter().map(|e| e.handle).collect();
    for h in handles_model {
        d.model.modify(h, &mut f);
    }
    for l in &mut d.layouts {
        let hs: Vec<_> = l.entities.iter().map(|e| e.handle).collect();
        for h in hs {
            l.entities.modify(h, &mut f);
        }
    }
    for b in d.blocks.values_mut() {
        let blk = std::sync::Arc::make_mut(b);
        let hs: Vec<_> = blk.entities.iter().map(|e| e.handle).collect();
        for h in hs {
            blk.entities.modify(h, &mut f);
        }
    }
}

/// Check if `EntityKind` matches `AnnoContextData` (guards against malformed files).
pub(crate) fn context_matches_kind(kind: &EntityKind, data: &AnnoContextData) -> bool {
    matches!(
        (kind, data),
        (EntityKind::Dimension(_), AnnoContextData::Dimension { .. })
            | (EntityKind::MText(_), AnnoContextData::MText { .. })
            | (EntityKind::Text(_), AnnoContextData::Text { .. })
            | (EntityKind::Insert(_), AnnoContextData::Insert { .. })
    )
}
