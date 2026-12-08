use super::{
    Accept, Common, EntityKind, Handle, Input, Interactive, Prompt, Result, Session, Step, Value, bad, curves, json, other, str_param, targets,
};

// =====================================================================================
// TEXTEDIT
// =====================================================================================

const NOT_TEXT: &str = "Select a text, mtext, multileader, attribute definition or dimension.";

/// What the in-place editor edits for `k`: multiline text (MTEXT, a multileader's text) with its
/// contents, or single-line text (TEXT, an attribute definition) placed where it is; `true` for
/// single-line text.
fn in_place(k: &EntityKind) -> Option<(draftcraft_doc::MText, bool)> {
    use draftcraft_doc::MText;
    let line = |insert: draftcraft_geom::Vec3, height: f64, style: &str, value: &str| MText {
        insert,
        height,
        width: 0.0,
        // Bottom left: the box grows from the text's baseline start.
        attach: 7,
        rotation: 0.0,
        style: style.to_string(),
        contents: value.to_string(),
        line_spacing: 1.0,
        line_spacing_exact: false,
        columns: None,
        background: None,
    };
    match k {
        EntityKind::MText(t) => Some((t.clone(), false)),
        EntityKind::MLeader(m) => m.text.clone().map(|t| (t, false)),
        EntityKind::Text(t) => Some((line(t.insert, t.height, &t.style, &t.value), true)),
        EntityKind::AttDef(a) => Some((line(a.text.insert, a.text.height, &a.text.style, &a.text.value), true)),
        // A dimension's text (`<>` for the measurement) stays at the command line.
        _ => None,
    }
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
    /// The picked object's text for the in-place editor, and whether it is single-line text.
    editing: Option<(draftcraft_doc::MText, bool)>,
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
            self.editing = in_place(&e.kind);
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
                let kind = curves::entity(s, h)?.kind;
                let old = text_of(&kind).ok_or_else(|| other(NOT_TEXT))?;
                self.editing = in_place(&kind);
                self.h = Some((h, old));
                Ok(Step::Continue)
            }
            (Some((h, _)), Input::Text(t) | Input::Keyword(t)) => {
                let h = *h;
                // The whole object: its field codes live on `common` and change with the text.
                let before = curves::entity(s, h)?;
                set_text(s, h, &t)?;
                self.edits.push((h, before.kind, before.common));
                self.h = None;
                self.editing = None;
                Ok(if self.single { Step::Done } else { Step::Continue })
            }
            (Some(_), Input::Enter) => {
                self.h = None;
                self.editing = None;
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
    fn editing_mtext(&self) -> Option<draftcraft_doc::MText> {
        self.h.as_ref()?;
        self.editing.as_ref().map(|(m, _)| m.clone())
    }
    fn editing_single_line(&self) -> bool {
        self.editing.as_ref().is_some_and(|(_, single)| *single)
    }
}
