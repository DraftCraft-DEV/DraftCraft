//! -DIMSTYLE: dimension styles at the command line. Save the current settings as a style,
//! Restore (make current) a style or a dimension's, list the current settings (STatus) or the
//! styles (?), and Apply the current style to dimensions, as the ribbon's Update does.

use draftcraft_doc::{DIMVARS, EntityKind};
use serde_json::{Value, json};

use super::{bad, find_command, str_param};
use crate::cmd::machines::{SelOutcome, SelectPhase};
use crate::{Accept, EngineError, Input, Interactive, Prompt, Result, Session, Step};

/// The JSON form: `{option: save|restore|status|apply|list, name?, handles?}`.
pub(super) fn run(s: &mut Session, p: &Value) -> Result<Value> {
    let option = str_param(p, "option").unwrap_or("restore").trim().to_ascii_lowercase();
    match option.as_str() {
        "save" => save(s, str_param(p, "name").unwrap_or_default()),
        "restore" => restore(s, str_param(p, "name").unwrap_or_default()),
        "status" | "st" => status(s),
        "apply" => apply(s, p),
        "list" | "?" => list(s),
        _ => Err(bad("-dimstyle", format!("unknown option `{option}` (save, restore, status, apply or list)"))),
    }
}

/// Save: the current style with its overrides becomes the style `name` (made or redefined),
/// and current. A redefined style's dimensions are redrawn.
fn save(s: &mut Session, name: &str) -> Result<Value> {
    let name = name.trim();
    if name.is_empty() || name.len() > 255 || name == "?" {
        return Err(bad("-dimstyle", "bad style name"));
    }
    let d = s.doc_mut()?;
    let current = d.header.str("DIMSTYLE", "Standard");
    let mut st = d.dim_style(&current).cloned().unwrap_or_default().with_overrides(&d.dim_overrides());
    match d.dim_styles.iter_mut().find(|t| t.name.eq_ignore_ascii_case(name)) {
        Some(old) => {
            st.name.clone_from(&old.name);
            let changed = *old != st;
            *old = st.clone();
            if changed {
                d.regenerate_dims(&[st.name.clone()]);
            }
        }
        None => {
            st.name = name.to_string();
            d.dim_styles.push(st.clone());
        }
    }
    d.header.set_str("DIMSTYLE", &st.name);
    d.sync_dim_vars();
    Ok(json!({ "current": st.name, "message": format!("Current dimension style: {}", st.name) }))
}

/// Restore: make the style `name` current, clearing the overrides.
fn restore(s: &mut Session, name: &str) -> Result<Value> {
    let d = s.doc_mut()?;
    let n =
        d.dim_style(name.trim()).map(|t| t.name.clone()).ok_or_else(|| bad("-dimstyle", format!("Dimension style {} not found.", name.trim())))?;
    d.header.set_str("DIMSTYLE", &n);
    d.sync_dim_vars();
    Ok(json!({ "current": n, "message": format!("Current dimension style: {n}") }))
}

/// STatus: the current style and every DIM* variable it gives new dimensions.
fn status(s: &mut Session) -> Result<Value> {
    let d = s.doc()?;
    let current = d.header.str("DIMSTYLE", "Standard");
    let st = d.dim_style(&current).cloned().unwrap_or_default().with_overrides(&d.dim_overrides());
    let v = serde_json::to_value(&st).unwrap_or(Value::Null);
    let vars: serde_json::Map<String, Value> =
        DIMVARS.iter().filter_map(|(var, field)| v.get(*field).map(|x| ((*var).to_string(), x.clone()))).collect();
    let mut lines = vec![format!("Current dimension style: {current}")];
    lines.extend(vars.iter().map(|(k, x)| format!("{k:<10} {}", x.as_str().map_or_else(|| x.to_string(), str::to_string))));
    Ok(json!({ "current": current, "variables": vars, "message": lines.join("\n") }))
}

/// ?: the drawing's dimension styles.
fn list(s: &mut Session) -> Result<Value> {
    let d = s.doc()?;
    let names: Vec<String> = d.dim_styles.iter().map(|t| t.name.clone()).collect();
    let message = std::iter::once("Named dimension styles:".to_string()).chain(names.iter().map(|n| format!("  {n}"))).collect::<Vec<_>>().join("\n");
    Ok(json!({ "styles": names, "message": message }))
}

/// Apply: the current style with its overrides goes onto the dimensions (UPDATE).
fn apply(s: &mut Session, p: &Value) -> Result<Value> {
    let spec = find_command("dimstyle.update").ok_or_else(|| EngineError::UnknownCommand("dimstyle.update".into()))?;
    let handles = p.get("handles").cloned().unwrap_or_else(|| json!(s.selection().iter().map(|h| h.hex()).collect::<Vec<_>>()));
    (spec.run)(s, &json!({ "handles": handles }))
}

/// Echo a result's message, one line at a time.
fn say(s: &mut Session, r: &Value) {
    if let Some(m) = r.get("message").and_then(Value::as_str) {
        for l in m.lines() {
            s.echo(l.to_string());
        }
    }
}

#[derive(Default)]
enum Ask {
    #[default]
    Option,
    SaveName,
    Redefine(String),
    RestoreName,
    RestoreDimension,
    Apply(SelectPhase),
}

/// -DIMSTYLE typed: an option, then what it needs.
#[derive(Default)]
pub(super) struct DashDimStyle {
    ask: Ask,
}

impl DashDimStyle {
    /// Do `f`, echo its message and finish.
    fn finish(s: &mut Session, f: impl FnOnce(&mut Session) -> Result<Value>) -> Result<Step> {
        let r = f(s)?;
        say(s, &r);
        Ok(Step::Done)
    }
}

impl Interactive for DashDimStyle {
    fn name(&self) -> &'static str {
        "-DIMSTYLE"
    }

    fn begin(&mut self, s: &mut Session) -> Result<Step> {
        let d = s.doc()?;
        let current = d.header.str("DIMSTYLE", "Standard");
        let annotative = d.dim_style(&current).is_some_and(|t| t.annotative);
        s.echo(format!("Current dimension style: {current}  Annotative: {}", if annotative { "Yes" } else { "No" }));
        Ok(Step::Continue)
    }

    fn prompt(&self, _s: &Session) -> Prompt {
        match &self.ask {
            Ask::Option => {
                Prompt::new("Enter a dimension style option", Accept::TEXT).kw(&["Save", "Restore", "STatus", "Apply", "?"]).default("Restore")
            }
            Ask::SaveName => Prompt::new("Enter name for new dimension style", Accept::TEXT).kw(&["?"]),
            Ask::Redefine(_) => Prompt::new("That name is already in use, redefine it?", Accept::TEXT).kw(&["Yes", "No"]).default("N"),
            Ask::RestoreName => Prompt::new("Enter a dimension style name", Accept::TEXT).kw(&["?"]).default("select dimension"),
            Ask::RestoreDimension => Prompt::new("Select dimension", Accept::SELECT),
            Ask::Apply(sel) => sel.prompt(),
        }
    }

    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        if matches!(i, Input::Cancel) {
            return Ok(Step::Cancel);
        }
        let text = match &i {
            Input::Text(t) | Input::Keyword(t) => Some(t.trim().to_string()),
            _ => None,
        };
        match &mut self.ask {
            Ask::Option => {
                let t = text.unwrap_or_default().to_ascii_lowercase();
                match t.as_str() {
                    "" | "r" | "restore" => self.ask = Ask::RestoreName,
                    "s" | "save" => self.ask = Ask::SaveName,
                    "st" | "status" => return Self::finish(s, status),
                    "a" | "apply" => {
                        let sel = SelectPhase::begin(s);
                        if sel.done {
                            let picked = sel.picked.clone();
                            return Self::finish(s, |s| apply(s, &json!({ "handles": picked.iter().map(|h| h.hex()).collect::<Vec<_>>() })));
                        }
                        self.ask = Ask::Apply(sel);
                    }
                    "?" => return Self::finish(s, list),
                    _ => s.echo("Invalid option keyword."),
                }
                Ok(Step::Continue)
            }
            Ask::SaveName => match text.as_deref() {
                None | Some("") => Ok(Step::Done),
                Some("?") => {
                    let r = list(s)?;
                    say(s, &r);
                    Ok(Step::Continue)
                }
                Some(n) => {
                    if s.doc()?.dim_style(n).is_some() {
                        self.ask = Ask::Redefine(n.to_string());
                        return Ok(Step::Continue);
                    }
                    let n = n.to_string();
                    Self::finish(s, |s| save(s, &n))
                }
            },
            Ask::Redefine(name) => {
                let name = name.clone();
                if text.as_deref().is_some_and(|t| t.to_ascii_lowercase().starts_with('y')) {
                    Self::finish(s, |s| save(s, &name))
                } else {
                    Ok(Step::Done)
                }
            }
            Ask::RestoreName => match text.as_deref() {
                None | Some("") => {
                    self.ask = Ask::RestoreDimension;
                    Ok(Step::Continue)
                }
                Some("?") => {
                    let r = list(s)?;
                    say(s, &r);
                    Ok(Step::Continue)
                }
                Some(n) => {
                    let n = n.to_string();
                    Self::finish(s, |s| restore(s, &n))
                }
            },
            Ask::RestoreDimension => {
                let Input::Pick(hs) = i else { return Ok(Step::Continue) };
                let d = s.doc()?;
                let style = hs.iter().find_map(|h| match d.entity(*h).map(|e| &e.kind) {
                    Some(EntityKind::Dimension(dm)) => Some(dm.style.clone()),
                    _ => None,
                });
                match style {
                    Some(n) => Self::finish(s, |s| restore(s, &n)),
                    None => {
                        s.echo("Object selected is not a dimension.");
                        Ok(Step::Continue)
                    }
                }
            }
            Ask::Apply(sel) => match sel.feed(s, &i)? {
                SelOutcome::More => Ok(Step::Continue),
                SelOutcome::Empty => Ok(Step::Done),
                SelOutcome::Done(hs) => {
                    s.set_selection(Vec::new());
                    Self::finish(s, |s| apply(s, &json!({ "handles": hs.iter().map(|h| h.hex()).collect::<Vec<_>>() })))
                }
            },
        }
    }
}
