//! TEXTEDIT, and what its in-place editor edits for the picked object ([`TextEditor`]): the
//! MTEXT editor for an MTEXT or a multileader's text, one line for a TEXT, an attribute
//! definition or a dimension's text.
//!
//! `editor_for`, `line_box` and `drawn` are adapted from storytold/cadcraft#3345 (merge
//! storytold/cadcraft@d3af2d50; MIT OR Apache-2.0,
//! "ArtCraft Team and the CADCraft contributors"), changed for DraftCraft: a dimension's box takes
//! the text style of its style with its overrides and covers its text as drawn (`dim_text_drawn`:
//! the text of its `*D` block when it is drawn from that block), the box of text the editor would
//! cut short is never opened (`editor_in_place`), and TEXTEDIT keeps our own `begin` (an object
//! selected first) and field codes.

use draftcraft_doc::{AnnoDraw, Drawing, MText, Text};
use draftcraft_geom::Bounds2;

use super::{
    Accept, Common, EntityKind, Handle, Input, Interactive, Prompt, Result, Session, Step, Value, bad, curves, json, other, str_param, targets,
};
use crate::mtext_edit::Formatted;
use crate::{EditorKind, TextEditor};

// =====================================================================================
// TEXTEDIT
// =====================================================================================

const NOT_TEXT: &str = "Select a text, mtext, multileader, attribute definition or dimension.";

/// A box for the in-place editor showing one line of text where `t` sits: at its justification
/// point, attached as it is justified.
pub(crate) fn line_box(t: &Text) -> MText {
    use draftcraft_doc::{HAlign, VAlign};
    let col = match t.halign {
        HAlign::Left => 0u8,
        HAlign::Right => 2,
        _ => 1,
    };
    let row = match t.valign {
        VAlign::Top => 0u8,
        VAlign::Middle => 1,
        _ if t.halign == HAlign::Middle => 1,
        _ => 2,
    };
    // Aligned and fit text is centred between its two points.
    let at = match t.halign {
        HAlign::Aligned | HAlign::Fit => t.align_pt.map_or(t.insert, |b| (t.insert + b) * 0.5),
        _ => t.justify_point().to3(t.insert.z),
    };
    MText {
        insert: at,
        height: t.height,
        width: 0.0,
        attach: row * 3 + col + 1,
        rotation: t.rotation,
        style: t.style.clone(),
        contents: t.value.clone(),
        line_spacing: 1.0,
        line_spacing_exact: false,
        columns: None,
        background: None,
    }
}

/// `b`, unless it is empty or not finite.
fn usable(b: Bounds2) -> Option<Bounds2> {
    let ok = [b.min.x, b.min.y, b.max.x, b.max.y].iter().all(|v| v.is_finite()) && b.min.x <= b.max.x && b.min.y <= b.max.y;
    ok.then_some(b)
}

/// The extents of one line of text as drawn (`value` in `t`'s place, style and justification);
/// `None` for empty or unusable extents.
fn drawn(d: &Drawing, t: &Text, value: &str) -> Option<Bounds2> {
    usable(draftcraft_render::place_text_entity(d, t, value).1)
}

/// Texts of a dimension's block that the box is sized to cover: AutoCAD's blocks have one.
const MAX_DIM_TEXTS: usize = 16;

/// The extents of dimension `dm`'s text as drawn: the text of its `*D` block moved by its
/// insertion point (DXF group 12), when it is drawn from that block as read from a file, else
/// the strokes and outlines of `g`, its own geometry. `None` when it draws no text.
fn dim_text_drawn(d: &Drawing, dm: &draftcraft_doc::Dimension, g: &draftcraft_render::DimGeometry) -> Option<Bounds2> {
    let mut b = Bounds2::EMPTY;
    match dm.block.as_ref().and_then(|n| d.block(n)) {
        Some(blk) => {
            let off = dm.insertion_point.xy();
            let texts = blk.entities.iter().filter(|be| matches!(be.kind, EntityKind::MText(_) | EntityKind::Text(_)));
            for be in texts.take(MAX_DIM_TEXTS) {
                if let Some(t) = usable(draftcraft_doc::entity_bounds(d, be, 1)) {
                    b = b.union(&Bounds2 { min: t.min + off, max: t.max + off });
                }
            }
        }
        None => {
            for p in g.text.iter().flatten().chain(g.text_glyphs.iter().flatten().flatten()) {
                b.add(*p);
            }
        }
    }
    usable(b)
}

/// What the in-place editor edits for object `h`: an MTEXT or multileader text as multiline
/// text, a TEXT or attribute definition as one line, a dimension's text with `<>` for its value.
pub(crate) fn editor_for(s: &Session, h: Handle) -> Option<TextEditor> {
    let d = s.doc().ok()?;
    let key = h.hex();
    let e: &draftcraft_doc::Entity = d.entity(h)?;
    // Annotative text and dimensions are drawn scaled to the current annotation scale: the box
    // follows what is drawn. Multiline text keeps its stored height (it is written back from it).
    let scaled = match d.anno_draw(e) {
        AnnoDraw::Scaled(f) if matches!(e.kind, EntityKind::Text(_) | EntityKind::AttDef(_) | EntityKind::Dimension(_)) => {
            Some(draftcraft_doc::anno_scaled(e, f))
        }
        _ => None,
    };
    match &scaled.as_ref().unwrap_or(e).kind {
        EntityKind::MText(t) => Some(TextEditor { mtext: t.clone(), kind: EditorKind::MText, key, extents: None }),
        // A multileader's text opens in the same editor.
        EntityKind::MLeader(m) => m.text.clone().map(|mtext| TextEditor { mtext, kind: EditorKind::MText, key, extents: None }),
        // The box covers the text as drawn: its value, or a definition's tag.
        EntityKind::Text(t) => Some(TextEditor { mtext: line_box(t), kind: EditorKind::Line, key, extents: drawn(d, t, &t.value) }),
        EntityKind::AttDef(a) => Some(TextEditor { mtext: line_box(&a.text), kind: EditorKind::Line, key, extents: drawn(d, &a.text, &a.tag) }),
        EntityKind::Dimension(dm) => {
            // At the text as drawn, middle-centred, as high as it is drawn and in the text style
            // of its style; `<>` is the value measured and formatted by the style.
            let g = draftcraft_render::dimension_in(d, dm);
            let plain = draftcraft_doc::Dimension { text: String::new(), block: None, ..dm.clone() };
            let measured = draftcraft_render::dimension_in(d, &plain).value;
            let style = d.dim_style(&dm.style).map(|st| st.with_overrides(&dm.overrides).text_style);
            let mtext = MText {
                insert: g.text_pos.to3(0.0),
                height: if g.text_height > 0.0 && g.text_height.is_finite() { g.text_height } else { 0.18 },
                width: 0.0,
                attach: 5,
                rotation: if g.text_angle.is_finite() { g.text_angle } else { 0.0 },
                style: style.filter(|s| !s.is_empty()).unwrap_or_else(|| "Standard".to_string()),
                contents: if dm.text.is_empty() { "<>".into() } else { dm.text.clone() },
                line_spacing: 1.0,
                line_spacing_exact: false,
                columns: None,
                background: None,
            };
            Some(TextEditor { mtext, kind: EditorKind::Dimension { measured }, key, extents: dim_text_drawn(d, dm, &g) })
        }
        _ => None,
    }
}

/// [`editor_for`] `h`, unless the editor would cut its text short (past its limits it drops the
/// rest, and saving would lose it): the command line asks for that text instead.
fn editor_in_place(s: &mut Session, h: Handle) -> Option<TextEditor> {
    let ed = editor_for(s, h)?;
    let fits = match ed.kind {
        EditorKind::NewMText | EditorKind::MText => Formatted::fits(&ed.mtext.contents),
        EditorKind::Line | EditorKind::Dimension { .. } => Formatted::fits_plain(&ed.mtext.contents),
    };
    if !fits {
        s.echo("This text is too long for the editor; enter the new text at the command line.");
        return None;
    }
    Some(ed)
}

fn text_of(k: &EntityKind) -> Option<String> {
    match k {
        EntityKind::Text(t) => Some(t.value.clone()),
        EntityKind::AttDef(a) => Some(a.text.value.clone()),
        EntityKind::MText(t) => Some(t.contents.replace("\\P", "\n")),
        EntityKind::MLeader(m) => m.text.as_ref().map(|t| t.contents.replace("\\P", "\n")),
        EntityKind::Dimension(d) => Some(if d.text.is_empty() { "<>".into() } else { d.text.clone() }),
        _ => None,
    }
}

pub(crate) fn set_text(s: &mut Session, h: Handle, text: &str) -> Result<()> {
    if curves::is_locked(s, h) {
        return Err(other("The object is on a locked layer."));
    }
    let e = curves::entity(s, h)?;
    let before = text_of(&e.kind);
    let (mut k, mut common) = (e.kind, e.common);
    match &mut k {
        EntityKind::Text(t) => t.value = text.to_string(),
        EntityKind::AttDef(a) => a.text.value = text.to_string(),
        EntityKind::MText(t) => t.contents = text.replace('\n', "\\P"),
        EntityKind::MLeader(m) => match &mut m.text {
            Some(t) => t.contents = text.replace('\n', "\\P"),
            None => return Err(other("This multileader holds a block, not text.")),
        },
        EntityKind::Dimension(d) => {
            d.text = if text == "<>" { String::new() } else { text.to_string() };
            d.block = None;
        }
        _ => return Err(other(NOT_TEXT)),
    }
    // Fields: new codes are kept and shown as their values; text left as it was keeps its
    // fields, and changed text without codes becomes plain text. "As it was" compares the text
    // read back the same way on both sides: the editor hands MTEXT back with `\P` line breaks,
    // which `text_of` reads as `\n`, like the text before.
    if crate::fields::has_codes(text) {
        crate::fields::capture(s, &mut common, &mut k);
    } else if text_of(&k) != before && crate::fields::template_of(&common).is_some() {
        crate::fields::set_template(&mut common, None);
    }
    s.doc_mut()?.modify_entity(h, |e| {
        e.kind = k;
        e.common = common;
    })?;
    Ok(())
}

/// Set the in-place editor's object properties on the multiline text of `h` (an MTEXT, or a
/// multileader's text, which has no columns or mask of its own), and make it annotative or not.
fn set_props(s: &mut Session, h: Handle, p: &crate::TextProps) -> Result<()> {
    if curves::is_locked(s, h) {
        return Err(other("The object is on a locked layer."));
    }
    let d = s.doc_mut()?;
    let cur = d.current_anno_scale();
    d.modify_entity(h, |e| {
        match &mut e.kind {
            EntityKind::MText(t) => p.apply_to(t),
            EntityKind::MLeader(m) => {
                if let Some(t) = &mut m.text {
                    let (columns, background) = (t.columns.clone(), t.background.clone());
                    p.apply_to(t);
                    t.columns = columns;
                    t.background = background;
                }
            }
            _ => return,
        }
        if let Some(on) = p.annotative {
            draftcraft_doc::set_annotative(e, on, &cur);
        }
    })?;
    Ok(())
}

pub(super) fn run_textedit(s: &mut Session, p: &Value) -> Result<Value> {
    let h = targets(s, p)?.first().copied().ok_or_else(|| bad("textedit", "`handle` is required"))?;
    let text = str_param(p, "text").ok_or_else(|| bad("textedit", "`text` is required"))?;
    if text.len() > 1_000_000 {
        return Err(bad("textedit", "text is too long"));
    }
    set_text(s, h, text)?;
    Ok(json!({ "handle": h.hex() }))
}

#[derive(Default)]
pub(super) struct TextEditM {
    h: Option<(Handle, String)>,
    /// Edits made in this run, newest last: each object as it was before (the Undo option).
    edits: Vec<(Handle, EntityKind, Common)>,
    /// Single mode: end after one edit (the Mode option; Multiple by default).
    single: bool,
    /// Asking for the edit mode.
    mode: bool,
    /// What the in-place editor shows for the picked object.
    editor: Option<TextEditor>,
    /// What the in-place editor set on the multiline text as an object, applied with its text.
    props: Option<crate::TextProps>,
}

impl Interactive for TextEditM {
    fn name(&self) -> &'static str {
        "TEXTEDIT"
    }
    /// One annotation object selected first (the shortcut menu's Edit Text) is the one edited.
    fn begin(&mut self, s: &mut Session) -> Result<Step> {
        if let [h] = s.selection()[..]
            && let Ok(e) = curves::entity(s, h)
            && let Some(old) = text_of(&e.kind)
        {
            self.editor = editor_in_place(s, h);
            self.h = Some((h, old));
            s.set_selection(Vec::new());
        }
        Ok(Step::Continue)
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        if self.mode {
            let current = if self.single { "Single" } else { "Multiple" };
            return Prompt::new("Enter a text edit mode option", curves::KW).kw(&["Single", "Multiple"]).default(current);
        }
        match &self.h {
            None => Prompt::new("Select an annotation object", Accept::POINT).kw(&["Undo", "Mode"]),
            Some((_, old)) => Prompt::new("Enter new text", Accept::TEXT).default(old.chars().take(40).collect::<String>()),
        }
    }
    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        if self.mode {
            match i {
                Input::Keyword(k) if k == "Single" => self.single = true,
                Input::Keyword(k) if k == "Multiple" => self.single = false,
                Input::Enter => {}
                _ => return Err(other("Enter Single or Multiple.")),
            }
            self.mode = false;
            return Ok(Step::Continue);
        }
        match (&self.h, i) {
            (None, Input::Point(p)) => {
                let h = curves::pick_at(s, p).ok_or_else(|| other("*Invalid selection*"))?;
                let old = text_of(&curves::entity(s, h)?.kind).ok_or_else(|| other(NOT_TEXT))?;
                self.editor = editor_in_place(s, h);
                self.h = Some((h, old));
                Ok(Step::Continue)
            }
            (Some((h, _)), Input::Text(t) | Input::Keyword(t)) => {
                let h = *h;
                // The whole object: its field codes live on `common` and change with the text.
                let before = curves::entity(s, h)?;
                set_text(s, h, &t)?;
                if let Some(p) = self.props.take() {
                    set_props(s, h, &p)?;
                }
                self.edits.push((h, before.kind, before.common));
                self.h = None;
                self.props = None;
                self.editor = None;
                Ok(if self.single { Step::Done } else { Step::Continue })
            }
            (Some(_), Input::Enter) => {
                self.h = None;
                self.props = None;
                self.editor = None;
                Ok(if self.single { Step::Done } else { Step::Continue })
            }
            (None, Input::Enter) => Ok(Step::Done),
            (None, Input::Keyword(k)) if k == "Undo" => {
                match self.edits.pop() {
                    Some((h, kind, common)) => {
                        s.doc_mut()?.modify_entity(h, |e| {
                            e.kind = kind;
                            e.common = common;
                        })?;
                    }
                    None => s.echo("Everything has been undone"),
                }
                Ok(Step::Continue)
            }
            (None, Input::Keyword(k)) if k == "Mode" => {
                self.mode = true;
                Ok(Step::Continue)
            }
            _ => Ok(Step::Continue),
        }
    }
    /// An MTEXT or a multileader's text asking for its new text opens in the in-place editor
    /// with its contents.
    fn editing_mtext(&self) -> Option<MText> {
        self.h.as_ref()?;
        self.editor.as_ref().filter(|e| e.kind == EditorKind::MText).map(|e| e.mtext.clone())
    }
    /// The object asking for its new text, in the in-place editor: the MTEXT editor for
    /// multiline text, one line for a TEXT, an attribute definition or a dimension.
    fn text_editor(&self) -> Option<TextEditor> {
        if self.mode || self.h.is_none() { None } else { self.editor.clone() }
    }
    /// The editor's justification, spacing, columns, mask, style, height and annotative go on the
    /// multiline text with its new text.
    fn set_text_props(&mut self, props: &crate::TextProps) -> bool {
        if self.editing_mtext().is_none() || self.mode {
            return false;
        }
        self.props = Some(props.clone());
        true
    }
}
