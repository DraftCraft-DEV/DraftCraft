//! FIELD (a multiline text holding a field), UPDATEFIELD (work fields' values out again) and
//! DLGPICK (a dialog's picks: a point or objects, kept in the session for the dialog to take).
//! The fields themselves are in [`crate::fields`].

use draftcraft_doc::{EntityKind, Handle, MText};
use draftcraft_geom::Vec2;
use serde_json::{Value, json};

use super::{CommandSpec, bad, f64_or, has_doc, point_req, str_param, targets};
use crate::{Accept, Input, Interactive, Prompt, Result, Session, Step, fields};

/// Most objects one DLGPICK keeps.
const MAX_PICKS: usize = 100_000;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("field", "Field", run_field)
            .menu(&["Insert", "Field..."])
            .params(
                "{at, code? (a field code such as %<\\AcVar Date \\f \"d/M/yyyy\">%) | name? (Date, Filename, Author… or a system variable), \
                 format?, handle? + property? (an object's Area, Length, Layer…), height?}: a multiline text holding the field",
            )
            .enabled(has_doc)
            .interactive(|_| Ok(Box::<FieldM>::default())),
        CommandSpec::new("updatefield", "Update Fields", run_updatefield)
            .menu(&["Tools", "Update Fields"])
            .params("{handles?} (none: every object of the drawing): work the fields' values out again")
            .enabled(has_doc)
            .interactive(|_| Ok(Box::<UpdateFieldM>::default())),
        CommandSpec::new("dlgpick", "Dialog Pick", run_dlgpick)
            .params("{point?: [x,y], handles?: [hex]} (typed: Point, Objects or Object, then the picks): a dialog's picks, kept in the session; changes nothing")
            .enabled(has_doc)
            .noundo()
            .interactive(|_| Ok(Box::<DlgPickM>::default())),
    ]
}

/// The field code a FIELD call names.
fn code_param(s: &Session, p: &Value) -> Result<String> {
    if let Some(c) = str_param(p, "code") {
        if !fields::has_codes(c) {
            return Err(bad("field", "`code` is not a field code (%<\\AcVar Date>%)"));
        }
        return Ok(c.to_string());
    }
    let format = str_param(p, "format").unwrap_or("");
    if let Some(prop) = str_param(p, "property") {
        let h = targets(s, p)?.first().copied().ok_or_else(|| bad("field", "`property` needs the object's `handle`"))?;
        return Ok(fields::object_code(h, prop, format));
    }
    match str_param(p, "name") {
        Some(n) => Ok(fields::var_code(n, format)),
        None => Err(bad("field", "give a `code`, a `name`, or a `handle` and `property`")),
    }
}

/// A multiline text at `at` holding `code`, in the current text style and size.
fn add_field_text(s: &mut Session, at: Vec2, code: &str, height: f64) -> Result<Handle> {
    let style = s.doc()?.header.str("TEXTSTYLE", "Standard");
    let k = EntityKind::MText(MText {
        insert: super::helpers::v3(at),
        height,
        width: 0.0,
        attach: 1,
        rotation: 0.0,
        style,
        contents: code.to_string(),
        line_spacing: 1.0,
        line_spacing_exact: false,
        columns: None,
        background: None,
    });
    s.add_entity(k)
}

fn run_field(s: &mut Session, p: &Value) -> Result<Value> {
    let at = point_req("field", p, "at")?;
    let code = code_param(s, p)?;
    let height = f64_or(p, "height", s.doc()?.header.f64("TEXTSIZE", 0.2));
    if !(height > 0.0 && height.is_finite()) {
        return Err(bad("field", "height must be positive"));
    }
    let h = add_field_text(s, at, &code, height)?;
    let value = match s.doc()?.entity(h).map(|e| &e.kind) {
        Some(EntityKind::MText(t)) => crate::mtext_edit::Formatted::from_contents(&t.contents).text().to_string(),
        _ => String::new(),
    };
    Ok(json!({ "handle": h.hex(), "code": code, "value": value }))
}

/// Work out the fields of `hs` again; how many objects changed.
fn update(s: &mut Session, hs: &[Handle]) -> Result<usize> {
    let changes: Vec<(Handle, EntityKind)> = {
        let d = s.doc()?;
        hs.iter().filter_map(|h| d.entity(*h)).filter_map(|e| fields::refreshed(s, e).map(|k| (e.handle, k))).collect()
    };
    let n = changes.len();
    let d = s.doc_mut()?;
    for (h, k) in changes {
        d.modify_entity(h, |e| e.kind = k)?;
    }
    Ok(n)
}

/// Every object of model space and the layouts that keeps field codes.
fn all_with_fields(s: &Session) -> Result<Vec<Handle>> {
    let d = s.doc()?;
    Ok(std::iter::once(&d.model)
        .chain(d.layouts.iter().map(|l| &l.entities))
        .flat_map(|st| st.iter())
        .filter(|e| fields::template_of(&e.common).is_some())
        .map(|e| e.handle)
        .collect())
}

fn run_updatefield(s: &mut Session, p: &Value) -> Result<Value> {
    let given = p.get("handles").is_some_and(|v| !v.is_null()) || p.get("handle").is_some_and(|v| !v.is_null());
    let hs = if given { targets(s, p)? } else { all_with_fields(s)? };
    let n = update(s, &hs)?;
    Ok(json!({ "updated": n, "message": format!("{n} field object(s) updated.") }))
}

/// FIELD typed: the field code, then where the text goes.
#[derive(Default)]
pub(super) struct FieldM {
    code: Option<String>,
}

impl Interactive for FieldM {
    fn name(&self) -> &'static str {
        "FIELD"
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        match self.code {
            None => Prompt::new("Enter field code or field name", Accept::TEXT).default("Date"),
            Some(_) => Prompt::new("Specify start point", Accept::POINT),
        }
    }
    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        match (&self.code, i) {
            (_, Input::Cancel) => Ok(Step::Cancel),
            (None, Input::Enter) => {
                self.code = Some(fields::var_code("Date", ""));
                Ok(Step::Continue)
            }
            (None, Input::Text(t) | Input::Keyword(t)) => {
                let t = t.trim();
                if t.is_empty() {
                    return Ok(Step::Continue);
                }
                self.code = Some(if fields::has_codes(t) { t.to_string() } else { fields::var_code(t, "") });
                Ok(Step::Continue)
            }
            (Some(code), Input::Point(q)) => {
                let code = code.clone();
                let height = s.doc()?.header.f64("TEXTSIZE", 0.2);
                add_field_text(s, q, &code, height)?;
                Ok(Step::Done)
            }
            (Some(_), Input::Enter) => Ok(Step::Cancel),
            _ => Ok(Step::Continue),
        }
    }
}

/// UPDATEFIELD typed: select the objects, Enter updates them.
#[derive(Default)]
pub(super) struct UpdateFieldM {
    picked: Vec<Handle>,
}

impl Interactive for UpdateFieldM {
    fn name(&self) -> &'static str {
        "UPDATEFIELD"
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        Prompt::new("Select objects", Accept::SELECT)
    }
    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        match i {
            Input::Cancel => Ok(Step::Cancel),
            Input::Pick(hs) => {
                for h in hs {
                    if self.picked.len() < MAX_PICKS && !self.picked.contains(&h) {
                        self.picked.push(h);
                    }
                }
                Ok(Step::Continue)
            }
            Input::Enter => {
                let total = {
                    let d = s.doc()?;
                    self.picked.iter().filter(|h| d.entity(**h).is_some_and(|e| fields::template_of(&e.common).is_some())).count()
                };
                let n = update(s, &self.picked)?;
                s.echo(format!("{total} field(s) found, {n} updated."));
                Ok(Step::Done)
            }
            _ => Ok(Step::Continue),
        }
    }
}

/// What the last DLGPICK kept ([`Session::dialog_pick`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DialogPick {
    pub point: Option<Vec2>,
    pub handles: Vec<Handle>,
}

fn run_dlgpick(s: &mut Session, p: &Value) -> Result<Value> {
    let mut pick = DialogPick::default();
    if p.get("point").is_some_and(|v| !v.is_null()) {
        pick.point = Some(point_req("dlgpick", p, "point")?);
    }
    if p.get("handles").is_some_and(|v| !v.is_null()) {
        let hs = targets(s, p)?;
        if hs.len() > MAX_PICKS {
            return Err(bad("dlgpick", format!("at most {MAX_PICKS} objects")));
        }
        pick.handles = hs;
    }
    if pick.point.is_none() && pick.handles.is_empty() {
        return Err(bad("dlgpick", "give a `point` or `handles`"));
    }
    let out = json!({
        "point": pick.point.map(|q| [q.x, q.y]),
        "handles": pick.handles.iter().map(|h| h.hex()).collect::<Vec<_>>(),
    });
    s.dialog_pick = Some(pick);
    Ok(out)
}

#[derive(Clone, Copy, PartialEq)]
enum PickWhat {
    Point,
    Objects,
    Object,
}

/// DLGPICK typed: what to pick, then the point or the objects (Enter ends a selection).
#[derive(Default)]
pub(super) struct DlgPickM {
    what: Option<PickWhat>,
    picked: Vec<Handle>,
}

impl Interactive for DlgPickM {
    fn name(&self) -> &'static str {
        "DLGPICK"
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        match self.what {
            None => Prompt::new("Enter what to pick", Accept::TEXT).kw(&["Point", "Objects", "objecT"]),
            Some(PickWhat::Point) => Prompt::new("Specify base point", Accept::POINT),
            Some(PickWhat::Objects) => Prompt::new("Select objects", Accept::SELECT),
            Some(PickWhat::Object) => Prompt::new("Select object", Accept::SELECT),
        }
    }
    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        let Some(what) = self.what else {
            return match i {
                Input::Keyword(t) | Input::Text(t) => {
                    self.what = match t.trim().to_ascii_lowercase().as_str() {
                        "point" | "p" => Some(PickWhat::Point),
                        "objects" | "o" => Some(PickWhat::Objects),
                        "object" | "t" => Some(PickWhat::Object),
                        _ => None,
                    };
                    Ok(Step::Continue)
                }
                Input::Enter | Input::Cancel => Ok(Step::Cancel),
                _ => Ok(Step::Continue),
            };
        };
        match (what, i) {
            (_, Input::Cancel) => Ok(Step::Cancel),
            (PickWhat::Point, Input::Point(q)) => {
                s.dialog_pick = Some(DialogPick { point: Some(q), handles: Vec::new() });
                Ok(Step::Done)
            }
            (PickWhat::Object, Input::Pick(hs)) => match hs.first() {
                Some(h) => {
                    s.dialog_pick = Some(DialogPick { point: None, handles: vec![*h] });
                    Ok(Step::Done)
                }
                None => Ok(Step::Continue),
            },
            (PickWhat::Objects, Input::Pick(hs)) => {
                for h in hs {
                    if self.picked.len() < MAX_PICKS && !self.picked.contains(&h) {
                        self.picked.push(h);
                    }
                }
                s.echo(format!("{} found", self.picked.len()));
                Ok(Step::Continue)
            }
            (PickWhat::Objects, Input::Enter) => {
                s.dialog_pick = Some(DialogPick { point: None, handles: std::mem::take(&mut self.picked) });
                Ok(Step::Done)
            }
            (_, Input::Enter) => Ok(Step::Cancel),
            _ => Ok(Step::Continue),
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::Session;

    fn session() -> Session {
        Session::new()
    }

    fn contents(s: &Session, h: &str) -> String {
        let h = draftcraft_doc::Handle::parse_hex(h).unwrap();
        match &s.doc().unwrap().entity(h).unwrap().kind {
            draftcraft_doc::EntityKind::MText(t) => t.contents.clone(),
            other => panic!("not mtext: {other:?}"),
        }
    }

    #[test]
    fn a_field_shows_its_value_and_keeps_its_code() {
        let mut s = session();
        let c = s.execute("circle", &json!({"center": [0, 0], "radius": 2})).unwrap();
        let ch = c["handle"].as_str().unwrap().to_string();
        let r = s.execute("field", &json!({"at": [5, 5], "handle": ch, "property": "Radius", "format": "%lu2%pr2"})).unwrap();
        let h = r["handle"].as_str().unwrap().to_string();
        assert_eq!(r["value"], "2.00");
        assert_eq!(contents(&s, &h), "2.00");
        let hh = draftcraft_doc::Handle::parse_hex(&h).unwrap();
        let code = crate::fields::template_of(&s.doc().unwrap().entity(hh).unwrap().common).unwrap();
        assert!(code.contains("\\AcObjProp"), "{code}");
        // The circle grows; UPDATEFIELD brings the text up to date.
        s.execute("scale", &json!({"handles": [ch], "base": [0, 0], "factor": 2})).unwrap();
        assert_eq!(contents(&s, &h), "2.00");
        let u = s.execute("updatefield", &json!({})).unwrap();
        assert_eq!(u["updated"], 1);
        assert_eq!(contents(&s, &h), "4.00");
        // The object is gone: the field shows that it cannot be worked out.
        s.execute("erase", &json!({"handles": [c["handle"]]})).unwrap();
        s.execute("updatefield", &json!({"handles": [h]})).unwrap();
        assert_eq!(contents(&s, &h), crate::fields::INVALID);
    }

    #[test]
    fn system_variables_and_named_fields() {
        let mut s = session();
        s.execute("layer", &json!({"make": "Walls"})).ok();
        let r = s.execute("field", &json!({"at": [0, 0], "name": "CLAYER", "format": "%tc1"})).unwrap();
        let layer = s.doc().unwrap().header.str("CLAYER", "0").to_uppercase();
        assert_eq!(r["value"], layer);
        let r = s.execute("field", &json!({"at": [0, 0], "name": "Filename", "format": "name"})).unwrap();
        assert!(!r["value"].as_str().unwrap().contains('.'), "{r}");
        let r = s.execute("field", &json!({"at": [0, 0], "name": "Author"})).unwrap();
        assert_eq!(r["value"], crate::fields::EMPTY);
        let r = s.execute("field", &json!({"at": [0, 0], "name": "NOSUCHVARIABLE"})).unwrap();
        assert_eq!(r["value"], crate::fields::INVALID);
        assert!(s.execute("field", &json!({"at": [0, 0], "code": "plain"})).is_err());
        assert!(s.execute("field", &json!({"at": [0, 0]})).is_err());
    }

    #[test]
    fn field_typed_at_the_command_line() {
        let mut s = session();
        s.cmdline("field").unwrap();
        s.cmdline("%<\\AcVar Date \\f \"yyyy\">%").unwrap();
        s.cmdline("1,1").unwrap();
        assert!(s.running.is_none());
        let d = s.doc().unwrap();
        let t = d.model.iter().find_map(|e| match &e.kind {
            draftcraft_doc::EntityKind::MText(t) => Some(t.contents.clone()),
            _ => None,
        });
        let year = t.unwrap();
        assert_eq!(year.len(), 4, "{year}");
        assert!(year.chars().all(|c| c.is_ascii_digit()));
    }

    #[test]
    fn mtext_with_codes_becomes_a_field() {
        let mut s = session();
        let r = s.execute("mtext", &json!({"at": [0, 0], "text": "Layer: %<\\AcVar CLAYER>%"})).unwrap();
        let h = r["handle"].as_str().unwrap();
        assert_eq!(contents(&s, h), "Layer: 0");
    }

    #[test]
    fn dialog_picks_are_kept() {
        let mut s = session();
        let c = s.execute("circle", &json!({"center": [0, 0], "radius": 2})).unwrap();
        s.execute("dlgpick", &json!({"point": [3, 4]})).unwrap();
        assert_eq!(s.dialog_pick.as_ref().and_then(|p| p.point), Some(draftcraft_geom::Vec2::new(3.0, 4.0)));
        s.cmdline("dlgpick").unwrap();
        s.cmdline("objecT").unwrap();
        let h = draftcraft_doc::Handle::parse_hex(c["handle"].as_str().unwrap()).unwrap();
        s.input(crate::Input::Pick(vec![h])).unwrap();
        assert_eq!(s.dialog_pick.as_ref().map(|p| p.handles.clone()), Some(vec![h]));
        assert!(s.execute("dlgpick", &json!({})).is_err());
    }
}
