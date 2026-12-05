//! SOLIDEDIT: editing a solid's faces (Extrude, Move, Rotate, Offset, Taper, Delete) and its
//! body (Shell, Clean, Separate, Check), with AutoCAD's prompt sequence. Each operation is also
//! its own command (`solidedit.extrude`, …) for the ribbon, which starts at that operation.
//!
//! Faces are picked by a click (the face nearest the viewer on the line of sight), by a point
//! typed with its Z on the face, or in the JSON form by their index in the solid's face list.

use draftcraft_doc::{EntityKind, Handle, Solid3d};
use draftcraft_geom::{Vec2, Vec3};
use draftcraft_solid::{self as solid, FacePick};
use serde_json::{Value, json};

use super::super::machines::number;
use super::super::{CommandSpec, bad, f64_or, f64_req, point_value, str_param};
use super::edit::{handle_param, world_body};
use super::{DOWN, add_like, other, pick_face, point3, point3_req, replace, sight, solid_kind, solids, translation};
use crate::{Accept, Input, Interactive, Prompt, Result, Session, Step};

/// What SOLIDEDIT does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Op {
    Extrude,
    Move,
    Rotate,
    Offset,
    Taper,
    Delete,
    Shell,
    Clean,
    Separate,
    Check,
}

impl Op {
    fn id(self) -> &'static str {
        match self {
            Op::Extrude => "extrude",
            Op::Move => "move",
            Op::Rotate => "rotate",
            Op::Offset => "offset",
            Op::Taper => "taper",
            Op::Delete => "delete",
            Op::Shell => "shell",
            Op::Clean => "clean",
            Op::Separate => "separate",
            Op::Check => "check",
        }
    }
    fn parse(t: &str) -> Option<Op> {
        [Op::Extrude, Op::Move, Op::Rotate, Op::Offset, Op::Taper, Op::Delete, Op::Shell, Op::Clean, Op::Separate, Op::Check]
            .into_iter()
            .find(|o| o.id().eq_ignore_ascii_case(t.trim()))
    }
    /// A face operation (the others work on the whole solid).
    fn on_faces(self) -> bool {
        matches!(self, Op::Extrude | Op::Move | Op::Rotate | Op::Offset | Op::Taper | Op::Delete)
    }
}

/// One SOLIDEDIT operation as its own command, started at that operation.
macro_rules! variant {
    ($op:expr, $id:literal, $label:literal, $params:literal) => {
        CommandSpec::new($id, $label, |s, p| run_op(s, p, $op))
            .menu(&["Modify", "Solid Editing", $label])
            .params($params)
            .interactive(|_| Ok(Box::new(SolidEditM::new(Some($op)))))
    };
}

pub fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("solidedit", "Solid Editing", run_solidedit)
            .params(
                "{handle, operation: \"extrude\" | \"move\" | \"rotate\" | \"offset\" | \"taper\" | \"delete\" | \"shell\" | \"clean\" | \"separate\" | \"check\" (default \"shell\"), faces?: [index, …] (0-based, in the solid's face list) and/or points?: [[x, y, z] (a point on the face) | [x, y] (the top face seen from above there), …] for the face operations, height + taper? (degrees) for extrude, displacement: [x, y, z] (or from + to) for move, axis: [[x, y, z], [x, y, z]] + angle (degrees) for rotate, distance for offset, base + along + angle (degrees) for taper, thickness + remove?: [[x, y, z] | [x, y], …] for shell} → {handle} (separate: {handles}; check: {handle, valid, message})",
            )
            .interactive(|_| Ok(Box::new(SolidEditM::new(None)))),
        variant!(Op::Extrude, "solidedit.extrude", "Extrude Faces", "{handle, height, taper?: degrees, faces?: [index, …], points?: [[x, y, z] | [x, y], …]} → {handle}"),
        variant!(Op::Move, "solidedit.move", "Move Faces", "{handle, displacement: [x, y, z] | from + to, faces?: [index, …], points?: [[x, y, z] | [x, y], …]} → {handle}"),
        variant!(Op::Rotate, "solidedit.rotate", "Rotate Faces", "{handle, axis: [[x, y, z], [x, y, z]], angle: degrees, faces?: [index, …], points?: [[x, y, z] | [x, y], …]} → {handle}"),
        variant!(Op::Offset, "solidedit.offset", "Offset Faces", "{handle, distance, faces?: [index, …], points?: [[x, y, z] | [x, y], …]} → {handle}"),
        variant!(Op::Taper, "solidedit.taper", "Taper Faces", "{handle, base: [x, y, z], along: [x, y, z], angle: degrees, faces?: [index, …], points?: [[x, y, z] | [x, y], …]} → {handle}"),
        variant!(Op::Delete, "solidedit.delete", "Delete Faces", "{handle, faces?: [index, …], points?: [[x, y, z] | [x, y], …]} → {handle}"),
        variant!(Op::Shell, "solidedit.shell", "Shell", "{handle, thickness, remove?: [[x, y, z] | [x, y], …] (a point on each face to open)} → {handle}"),
        variant!(Op::Clean, "solidedit.clean", "Clean", "{handle} → {handle}"),
        variant!(Op::Separate, "solidedit.separate", "Separate", "{handle} → {handles}"),
        variant!(Op::Check, "solidedit.check", "Check", "{handle} → {handle, valid, message}"),
    ]
}

fn run_solidedit(s: &mut Session, p: &Value) -> Result<Value> {
    let name = str_param(p, "operation").unwrap_or("shell");
    let op = Op::parse(name).ok_or_else(|| other(format!("SOLIDEDIT {name} is not available yet.")))?;
    run_op(s, p, op)
}

/// Most faces or points one call names.
const MAX_PICKS: usize = solid::MAX_FACE_PICKS;

/// The faces the JSON form names, in drawing coordinates.
fn json_picks(so: &Solid3d, p: &Value) -> Result<Vec<FacePick>> {
    let mut out = Vec::new();
    if let Some(v) = p.get("faces").filter(|v| !v.is_null()) {
        let a = v.as_array().ok_or_else(|| bad("solidedit", "`faces` must be a list of face numbers"))?;
        if a.len() > MAX_PICKS {
            return Err(bad("solidedit", "`faces` has too many entries"));
        }
        for f in a {
            let i = f
                .as_u64()
                .and_then(|i| usize::try_from(i).ok())
                .ok_or_else(|| bad("solidedit", format!("`faces`: {f} is not a face number (0 or more)")))?;
            out.push(FacePick::Index(i));
        }
    }
    if let Some(v) = p.get("points").filter(|v| !v.is_null()) {
        let a = v.as_array().ok_or_else(|| bad("solidedit", "`points` must be a list of points"))?;
        if a.len() > MAX_PICKS {
            return Err(bad("solidedit", "`points` has too many entries"));
        }
        for q in a {
            let three = q.as_array().is_some_and(|c| c.len() >= 3);
            if three {
                out.push(FacePick::Near(point3(q).ok_or_else(|| bad("solidedit", format!("`points`: {q} is not a point")))?));
            } else {
                let q2 = point_value(q).ok_or_else(|| bad("solidedit", format!("`points`: {q} is not a point")))?;
                let hit =
                    pick_face(so, q2.to3(0.0), DOWN).ok_or_else(|| other(format!("No face of the solid at {}, {} seen from above.", q2.x, q2.y)))?;
                out.push(FacePick::Near(hit));
            }
        }
    }
    if out.is_empty() {
        return Err(bad("solidedit", "`faces` or `points` is required: the faces to edit"));
    }
    Ok(out)
}

/// An angle in degrees from the JSON form, as radians.
fn degrees(cmd: &str, p: &Value, key: &str, default: Option<f64>) -> Result<f64> {
    let d = match default {
        Some(d) => f64_or(p, key, d),
        None => f64_req(cmd, p, key)?,
    };
    if p.get(key).is_some_and(|v| !v.is_null() && v.as_f64().is_none_or(|x| !x.is_finite())) {
        return Err(bad(cmd, format!("`{key}` must be a number of degrees")));
    }
    Ok(d.to_radians())
}

fn run_op(s: &mut Session, p: &Value, op: Op) -> Result<Value> {
    let cmd = "solidedit";
    let h = handle_param(p).ok_or_else(|| bad(cmd, "`handle` is required"))?;
    let so = the_solid(s, h)?;
    match op {
        Op::Shell => {
            let thickness = f64_req(cmd, p, "thickness")?;
            // Points seen from above (plan view).
            let remove: Vec<(Vec3, Vec3)> = match p.get("remove").and_then(Value::as_array) {
                Some(a) if a.len() > MAX_PICKS => return Err(bad(cmd, "`remove` has too many points")),
                Some(a) => a
                    .iter()
                    .map(|v| point_value(v).map(|q| (q.to3(0.0), DOWN)).ok_or_else(|| bad(cmd, format!("`remove`: {v} is not a point"))))
                    .collect::<Result<_>>()?,
                None => Vec::new(),
            };
            shell(s, h, &remove, thickness)
        }
        Op::Clean | Op::Separate | Op::Check => body_op(s, h, op),
        _ => {
            let picks = json_picks(&so, p)?;
            let edit = match op {
                Op::Extrude => FaceEdit::Extrude { height: f64_req(cmd, p, "height")?, taper: degrees(cmd, p, "taper", Some(0.0))? },
                Op::Move => {
                    let by = match p.get("displacement").filter(|v| !v.is_null()) {
                        Some(v) => point3(v).ok_or_else(|| bad(cmd, "`displacement` must be [x, y, z]"))?,
                        None => point3_req(cmd, p, "to")? - point3_req(cmd, p, "from")?,
                    };
                    FaceEdit::Move { by }
                }
                Op::Rotate => {
                    let axis = p
                        .get("axis")
                        .and_then(Value::as_array)
                        .ok_or_else(|| bad(cmd, "`axis` ([[x, y, z], [x, y, z]], two points on it) is required"))?;
                    let (Some(a), Some(b)) = (axis.first().and_then(point3), axis.get(1).and_then(point3)) else {
                        return Err(bad(cmd, "`axis` must be two points [[x, y, z], [x, y, z]]"));
                    };
                    FaceEdit::Rotate { origin: a, axis: b - a, angle: degrees(cmd, p, "angle", None)? }
                }
                Op::Offset => FaceEdit::Offset { distance: f64_req(cmd, p, "distance")? },
                Op::Taper => {
                    FaceEdit::Taper { base: point3_req(cmd, p, "base")?, along: point3_req(cmd, p, "along")?, angle: degrees(cmd, p, "angle", None)? }
                }
                _ => FaceEdit::Delete,
            };
            edit_faces(s, h, &picks, edit)
        }
    }
}

fn the_solid(s: &Session, h: Handle) -> Result<Solid3d> {
    solids(s, &[h])?.into_iter().next().map(|(_, so)| so).ok_or_else(|| other("That is not a 3D solid."))
}

/// A face edit with its sizes, in drawing coordinates (angles in radians).
#[derive(Clone, Copy, Debug)]
enum FaceEdit {
    Extrude { height: f64, taper: f64 },
    Move { by: Vec3 },
    Rotate { origin: Vec3, axis: Vec3, angle: f64 },
    Offset { distance: f64 },
    Taper { base: Vec3, along: Vec3, angle: f64 },
    Delete,
}

/// Edit the faces `picks` (in drawing coordinates) of solid `h`.
fn edit_faces(s: &mut Session, h: Handle, picks: &[FacePick], edit: FaceEdit) -> Result<Value> {
    let so = the_solid(s, h)?;
    let (body, o) = world_body(&so)?;
    let local: Vec<FacePick> = picks
        .iter()
        .map(|p| match *p {
            FacePick::Near(q) => FacePick::Near(q - o),
            i => i,
        })
        .collect();
    let out = match edit {
        FaceEdit::Extrude { height, taper } => solid::extrude_faces(&body, &local, height, taper),
        FaceEdit::Move { by } => solid::move_faces(&body, &local, by),
        FaceEdit::Rotate { origin, axis, angle } => solid::rotate_faces(&body, &local, origin - o, axis, angle),
        FaceEdit::Offset { distance } => solid::offset_picked(&body, &local, distance),
        FaceEdit::Taper { base, along, angle } => solid::taper_faces(&body, &local, base - o, along - o, angle),
        FaceEdit::Delete => solid::delete_faces(&body, &local),
    }
    .map_err(super::kernel)?;
    replace(s, h, solid_kind(&out, translation(o))?)?;
    super::added(h)
}

/// `remove`: lines of sight (a point and a direction) through the faces to remove.
fn shell(s: &mut Session, h: Handle, remove: &[(Vec3, Vec3)], thickness: f64) -> Result<Value> {
    let so = the_solid(s, h)?;
    let mut open = Vec::with_capacity(remove.len());
    for (at, dir) in remove {
        open.push(pick_face(&so, *at, *dir).ok_or_else(|| other("No face of the solid there."))?);
    }
    let (body, o) = world_body(&so)?;
    let local: Vec<Vec3> = open.iter().map(|p| *p - o).collect();
    let out = solid::shell(&body, &local, thickness).map_err(super::kernel)?;
    replace(s, h, solid_kind(&out, translation(o))?)?;
    super::added(h)
}

/// Body ▸ Clean, Separate or Check on solid `h`.
fn body_op(s: &mut Session, h: Handle, op: Op) -> Result<Value> {
    let so = the_solid(s, h)?;
    let (body, o) = world_body(&so)?;
    match op {
        Op::Check => {
            let why = solid::check(&body).map_err(super::kernel)?;
            let message = match &why {
                None => "The solid is valid.".to_string(),
                Some(w) => format!("The solid is not valid: {w}."),
            };
            s.echo(message.clone());
            Ok(json!({ "handle": h.hex(), "valid": why.is_none(), "message": message }))
        }
        Op::Clean => {
            let out = solid::clean(&body).map_err(super::kernel)?;
            replace(s, h, solid_kind(&out, translation(o))?)?;
            super::added(h)
        }
        _ => {
            let pieces = solid::separate(&body).map_err(super::kernel)?;
            let mut it = pieces.iter();
            let first = it.next().ok_or_else(|| other("The solid has no pieces."))?;
            let mut kinds = Vec::with_capacity(pieces.len());
            for b in it {
                kinds.push(solid_kind(b, translation(o))?);
            }
            replace(s, h, solid_kind(first, translation(o))?)?;
            let mut handles = vec![h.hex()];
            for k in kinds {
                handles.push(add_like(s, h, k)?.hex());
            }
            if handles.len() == 1 {
                s.echo("The solid is one piece: nothing to separate.");
            }
            Ok(json!({ "handles": handles }))
        }
    }
}

// ---- picking ----

/// The box around a solid's look in the drawing, grown by `grow` of its size.
fn world_box(so: &Solid3d, grow: f64) -> Option<(Vec3, Vec3)> {
    let mut it = so.look.positions.iter().map(|p| so.world(*p));
    let first = it.next()?;
    let (mut lo, mut hi) = (first, first);
    for p in it {
        lo = Vec3::new(lo.x.min(p.x), lo.y.min(p.y), lo.z.min(p.z));
        hi = Vec3::new(hi.x.max(p.x), hi.y.max(p.y), hi.z.max(p.z));
    }
    let g = (hi - lo).len() * grow + 1e-9;
    let g = Vec3::new(g, g, g);
    let (lo, hi) = (lo - g, hi + g);
    (lo.is_finite() && hi.is_finite()).then_some((lo, hi))
}

/// The solid face given at a prompt, among the solids `only` (every solid when empty): with a Z
/// typed, the point itself on the solid around it; else the face nearest the viewer on the line
/// of sight through the point. The solid and the point on its face, in drawing coordinates.
fn face_at(s: &Session, p: Vec2, only: Option<Handle>) -> Result<Option<(Handle, Vec3)>> {
    let d = s.doc()?;
    let Some(store) = d.space(&s.space()) else { return Ok(None) };
    let candidates = store.iter().filter_map(|e| match &e.kind {
        EntityKind::Solid3d(so) if only.is_none_or(|h| h == e.handle) => Some((e.handle, so)),
        _ => None,
    });
    if let Some(z) = s.point_z {
        let q = p.to3(z);
        for (h, so) in candidates {
            if let Some((lo, hi)) = world_box(so, 1e-3)
                && (lo.x..=hi.x).contains(&q.x)
                && (lo.y..=hi.y).contains(&q.y)
                && (lo.z..=hi.z).contains(&q.z)
            {
                return Ok(Some((h, q)));
            }
        }
        return Ok(None);
    }
    let (at, dir) = sight(s, p);
    let dir_n = dir.normalized();
    let mut best: Option<(f64, Handle, Vec3)> = None;
    for (h, so) in candidates {
        if let Some(q) = pick_face(so, at, dir) {
            let depth = q.dot(dir_n);
            if depth.is_finite() && best.is_none_or(|(b, ..)| depth < b) {
                best = Some((depth, h, q));
            }
        }
    }
    Ok(best.map(|(_, h, q)| (h, q)))
}

// ---- the prompts ----

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum St {
    /// Face, Edge, Body.
    Main,
    FaceOption,
    BodyOption,
    /// Select faces or [Undo/Remove].
    Faces,
    /// Select a 3D solid.
    Solid,
    /// Shell: remove faces.
    ShellRemove,
    /// The operation's own questions, numbered.
    Ask(u8),
}

struct SolidEditM {
    st: St,
    op: Option<Op>,
    /// Started at one operation (a ribbon button): done once it is.
    only: Option<Op>,
    solid: Option<Handle>,
    /// Points on the picked faces, in drawing coordinates.
    picks: Vec<Vec3>,
    removing: bool,
    shell_remove: Vec<(Vec3, Vec3)>,
    /// Points and numbers given at the operation's questions.
    points: Vec<Vec3>,
    nums: Vec<f64>,
    /// Rotate about a line along this axis (Xaxis, Yaxis, Zaxis) through the next point.
    axis: Option<Vec3>,
}

impl SolidEditM {
    fn new(only: Option<Op>) -> Self {
        let mut m = SolidEditM {
            st: St::Main,
            op: None,
            only,
            solid: None,
            picks: Vec::new(),
            removing: false,
            shell_remove: Vec::new(),
            points: Vec::new(),
            nums: Vec::new(),
            axis: None,
        };
        if let Some(op) = only {
            m.choose(op);
        }
        m
    }

    fn choose(&mut self, op: Op) {
        self.op = Some(op);
        self.solid = None;
        self.picks.clear();
        self.removing = false;
        self.shell_remove.clear();
        self.points.clear();
        self.nums.clear();
        self.axis = None;
        self.st = if op.on_faces() { St::Faces } else { St::Solid };
    }

    /// After an operation: done when started at it, else back at its option prompt.
    fn after(&mut self, op: Op) -> Step {
        if self.only.is_some() {
            return Step::Done;
        }
        self.solid = None;
        self.st = if op.on_faces() { St::FaceOption } else { St::BodyOption };
        Step::Continue
    }

    /// Back one level from an option prompt (eXit or Enter).
    fn back(&mut self) -> Step {
        if self.only.is_some() || self.st == St::Main {
            return Step::Done;
        }
        self.st = St::Main;
        Step::Continue
    }

    fn picks_world(&self) -> Vec<FacePick> {
        self.picks.iter().map(|q| FacePick::Near(*q)).collect()
    }

    fn run_face(&mut self, s: &mut Session, edit: FaceEdit) -> Result<Step> {
        let h = self.solid.ok_or_else(|| other("Select faces of a 3D solid."))?;
        let op = self.op.unwrap_or(Op::Delete);
        edit_faces(s, h, &self.picks_world(), edit)?;
        Ok(self.after(op))
    }
}

fn word(i: &Input) -> String {
    match i {
        Input::Keyword(k) | Input::Text(k) => k.trim().to_ascii_lowercase(),
        _ => String::new(),
    }
}

/// A typed number (a distance, or degrees for an angle).
fn typed_number(i: &Input) -> Option<f64> {
    match i {
        Input::Text(t) | Input::Keyword(t) => number(t).or_else(|| t.trim().parse::<f64>().ok()).filter(|v| v.is_finite()),
        _ => None,
    }
}

fn p3(s: &Session, p: Vec2) -> Vec3 {
    p.to3(s.point_z.unwrap_or(0.0))
}

impl Interactive for SolidEditM {
    fn name(&self) -> &'static str {
        "SOLIDEDIT"
    }

    fn prompt(&self, _s: &Session) -> Prompt {
        match self.st {
            St::Main => Prompt::new("Enter a solids editing option", Accept::TEXT).kw(&["Face", "Edge", "Body", "Undo", "eXit"]).default("eXit"),
            St::FaceOption => Prompt::new("Enter a face editing option", Accept::TEXT)
                .kw(&["Extrude", "Move", "Rotate", "Offset", "Taper", "Delete", "Copy", "coLor", "mAterial", "Undo", "eXit"])
                .default("eXit"),
            St::BodyOption => Prompt::new("Enter a body editing option", Accept::TEXT)
                .kw(&["Imprint", "seParate solids", "Shell", "cLean", "Check", "Undo", "eXit"])
                .default("eXit"),
            St::Faces if self.removing => Prompt::new("Remove faces", Accept::POINT).kw(&["Undo", "Add", "ALL"]),
            St::Faces => Prompt::new("Select faces", Accept::POINT).kw(&["Undo", "Remove"]),
            St::Solid => Prompt::new("Select a 3D solid", Accept::SELECT),
            St::ShellRemove => Prompt::new("Remove faces or press Enter", Accept::POINT).kw(&["Undo"]),
            St::Ask(n) => match (self.op, n) {
                (Some(Op::Extrude), 0) => Prompt::new("Specify height of extrusion", Accept::NUMBER).kw(&["Path"]),
                (Some(Op::Extrude), _) => Prompt::new("Specify angle of taper for extrusion", Accept::NUMBER).default("0"),
                (Some(Op::Move), 0) => Prompt::new("Specify a base point or displacement", Accept::POINT),
                (Some(Op::Move), _) => {
                    Prompt::new("Specify a second point of displacement or press Enter to use the first point as displacement", Accept::POINT)
                }
                (Some(Op::Rotate), 0) => {
                    Prompt::new("Specify an axis point", Accept::POINT).kw(&["Axis by object", "View", "Xaxis", "Yaxis", "Zaxis"]).default("2points")
                }
                (Some(Op::Rotate), 1) if self.axis.is_some() => Prompt::new("Specify the origin of rotation", Accept::POINT).default("0,0,0"),
                (Some(Op::Rotate), 1) => Prompt::new("Specify the first point on the rotation axis", Accept::POINT),
                (Some(Op::Rotate), 2) => Prompt::new("Specify the second point on the rotation axis", Accept::POINT),
                (Some(Op::Rotate), _) => Prompt::new("Specify a rotation angle", Accept::NUMBER),
                (Some(Op::Offset), _) => Prompt::new("Specify the offset distance", Accept::NUMBER),
                (Some(Op::Taper), 0) => Prompt::new("Specify the base point", Accept::POINT),
                (Some(Op::Taper), 1) => Prompt::new("Specify another point along the axis of tapering", Accept::POINT),
                (Some(Op::Taper), _) => Prompt::new("Specify the taper angle", Accept::NUMBER),
                _ => Prompt::new("Enter the shell offset distance", Accept::NUMBER),
            },
        }
    }

    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        if matches!(i, Input::Cancel) {
            return Ok(Step::Cancel);
        }
        let w = word(&i);
        match self.st {
            St::Main => {
                if matches!(i, Input::Enter) || w == "x" || w == "exit" {
                    return Ok(Step::Done);
                }
                if w.starts_with('f') {
                    self.st = St::FaceOption;
                } else if w.starts_with('b') {
                    self.st = St::BodyOption;
                } else if w.starts_with('e') || w.starts_with('u') {
                    return Err(other(format!("SOLIDEDIT {} is not available yet.", if w.starts_with('e') { "Edge" } else { "Undo" })));
                }
            }
            St::FaceOption => {
                if matches!(i, Input::Enter) || w == "x" || w == "exit" {
                    return Ok(self.back());
                }
                let op = match w.as_str() {
                    "e" | "extrude" => Op::Extrude,
                    "m" | "move" => Op::Move,
                    "r" | "rotate" => Op::Rotate,
                    "o" | "offset" => Op::Offset,
                    "t" | "taper" => Op::Taper,
                    "d" | "delete" => Op::Delete,
                    "c" | "copy" => return Err(other("SOLIDEDIT Face Copy is not available yet.")),
                    "l" | "color" | "colour" => {
                        return Err(other("SOLIDEDIT Face coLor is not available yet: faces can't keep a colour of their own."));
                    }
                    "a" | "material" => return Err(other("SOLIDEDIT Face mAterial is not available yet.")),
                    "u" | "undo" => return Err(other("SOLIDEDIT Undo is not available yet.")),
                    _ => return Ok(Step::Continue),
                };
                self.choose(op);
            }
            St::BodyOption => {
                if matches!(i, Input::Enter) || w == "x" || w == "exit" {
                    return Ok(self.back());
                }
                let op = match w.as_str() {
                    "s" | "shell" => Op::Shell,
                    "l" | "clean" => Op::Clean,
                    "p" | "separate" | "separate solids" => Op::Separate,
                    "c" | "check" => Op::Check,
                    "i" | "imprint" => return Err(other("SOLIDEDIT Body Imprint is not available yet.")),
                    "u" | "undo" => return Err(other("SOLIDEDIT Undo is not available yet.")),
                    _ => return Ok(Step::Continue),
                };
                self.choose(op);
            }
            St::Faces => match i {
                Input::Point(p) => {
                    let Some((h, q)) = face_at(s, p, self.solid)? else {
                        s.echo("No face of a 3D solid there.");
                        return Ok(Step::Continue);
                    };
                    if self.removing {
                        let nearest = self.picks.iter().enumerate().min_by(|a, b| (*a.1 - q).len().total_cmp(&(*b.1 - q).len())).map(|(k, _)| k);
                        if let Some(k) = nearest {
                            self.picks.remove(k);
                        }
                    } else if self.picks.len() < MAX_PICKS {
                        self.solid = Some(h);
                        self.picks.push(q);
                    }
                }
                Input::Enter => {
                    if self.picks.is_empty() {
                        return Ok(self.after(self.op.unwrap_or(Op::Delete)));
                    }
                    if self.op == Some(Op::Delete) {
                        return self.run_face(s, FaceEdit::Delete);
                    }
                    self.st = St::Ask(0);
                }
                _ => {
                    if w.starts_with('u') {
                        self.picks.pop();
                    } else if w.starts_with('r') {
                        self.removing = true;
                    } else if w == "a" || w == "add" {
                        self.removing = false;
                    } else if w == "all" {
                        self.picks.clear();
                    }
                }
            },
            St::Solid => {
                if matches!(i, Input::Enter) {
                    return Ok(self.after(self.op.unwrap_or(Op::Check)));
                }
                let picked = match i {
                    Input::Pick(hs) => hs,
                    Input::Point(p) => face_at(s, p, None)?.map(|(h, _)| vec![h]).unwrap_or_default(),
                    _ => Vec::new(),
                };
                if let Some((h, _)) = solids(s, &picked)?.into_iter().next() {
                    match self.op {
                        Some(Op::Shell) => {
                            self.solid = Some(h);
                            self.st = St::ShellRemove;
                        }
                        Some(op) => {
                            body_op(s, h, op)?;
                            return Ok(self.after(op));
                        }
                        None => {}
                    }
                }
            }
            St::ShellRemove => match i {
                Input::Point(p) => self.shell_remove.push(sight(s, p)),
                Input::Enter => self.st = St::Ask(0),
                _ if w.starts_with('u') => {
                    self.shell_remove.pop();
                }
                _ => {}
            },
            St::Ask(n) => return self.ask(s, n, i),
        }
        Ok(Step::Continue)
    }
}

impl SolidEditM {
    fn ask(&mut self, s: &mut Session, n: u8, i: Input) -> Result<Step> {
        let w = word(&i);
        let next = |m: &mut Self| {
            m.st = St::Ask(n.saturating_add(1));
            Ok(Step::Continue)
        };
        match self.op {
            Some(Op::Extrude) => {
                if n == 0 {
                    if w == "p" || w == "path" {
                        return Err(other("SOLIDEDIT Extrude along a Path is not available yet."));
                    }
                    let Some(h) = typed_number(&i) else { return Ok(Step::Continue) };
                    self.nums.push(h);
                    return next(self);
                }
                let taper = if matches!(i, Input::Enter) { 0.0 } else { typed_number(&i).ok_or_else(|| other("Requires an angle."))? };
                let height = self.nums.first().copied().unwrap_or(0.0);
                self.run_face(s, FaceEdit::Extrude { height, taper: taper.to_radians() })
            }
            Some(Op::Move) => match (n, i) {
                (0, Input::Point(p)) => {
                    self.points.push(p3(s, p));
                    next(self)
                }
                (_, Input::Point(p)) => {
                    let a = self.points.first().copied().unwrap_or(Vec3::ZERO);
                    self.run_face(s, FaceEdit::Move { by: p3(s, p) - a })
                }
                (n, Input::Enter) if n > 0 => {
                    let by = self.points.first().copied().unwrap_or(Vec3::ZERO);
                    self.run_face(s, FaceEdit::Move { by })
                }
                _ => Ok(Step::Continue),
            },
            Some(Op::Rotate) => match n {
                0 => {
                    let axis = match w.as_str() {
                        "x" | "xaxis" => Some(Vec3::new(1.0, 0.0, 0.0)),
                        "y" | "yaxis" => Some(Vec3::new(0.0, 1.0, 0.0)),
                        "z" | "zaxis" => Some(Vec3::new(0.0, 0.0, 1.0)),
                        "a" | "axis by object" | "v" | "view" => {
                            return Err(other("SOLIDEDIT Rotate by an object's axis or the view is not available yet."));
                        }
                        _ => None,
                    };
                    match (axis, i) {
                        (Some(a), _) => {
                            self.axis = Some(a);
                            next(self)
                        }
                        (None, Input::Point(p)) => {
                            self.points.push(p3(s, p));
                            self.st = St::Ask(2);
                            Ok(Step::Continue)
                        }
                        (None, Input::Enter) => next(self),
                        _ => Ok(Step::Continue),
                    }
                }
                1 => match (self.axis, i) {
                    (Some(a), Input::Point(p)) => {
                        let o = p3(s, p);
                        self.points = vec![o, o + a];
                        self.st = St::Ask(3);
                        Ok(Step::Continue)
                    }
                    (Some(a), Input::Enter) => {
                        self.points = vec![Vec3::ZERO, a];
                        self.st = St::Ask(3);
                        Ok(Step::Continue)
                    }
                    (None, Input::Point(p)) => {
                        self.points.push(p3(s, p));
                        next(self)
                    }
                    _ => Ok(Step::Continue),
                },
                2 => match i {
                    Input::Point(p) => {
                        self.points.push(p3(s, p));
                        next(self)
                    }
                    _ => Ok(Step::Continue),
                },
                _ => {
                    let Some(deg) = typed_number(&i) else { return Ok(Step::Continue) };
                    let (a, b) = (self.points.first().copied().unwrap_or(Vec3::ZERO), self.points.get(1).copied().unwrap_or(Vec3::ZERO));
                    self.run_face(s, FaceEdit::Rotate { origin: a, axis: b - a, angle: deg.to_radians() })
                }
            },
            Some(Op::Offset) => {
                let Some(d) = typed_number(&i) else { return Ok(Step::Continue) };
                self.run_face(s, FaceEdit::Offset { distance: d })
            }
            Some(Op::Taper) => match (n, i) {
                (0 | 1, Input::Point(p)) => {
                    self.points.push(p3(s, p));
                    next(self)
                }
                (n, i) if n >= 2 => {
                    let Some(deg) = typed_number(&i) else { return Ok(Step::Continue) };
                    let (a, b) = (self.points.first().copied().unwrap_or(Vec3::ZERO), self.points.get(1).copied().unwrap_or(Vec3::ZERO));
                    self.run_face(s, FaceEdit::Taper { base: a, along: b, angle: deg.to_radians() })
                }
                _ => Ok(Step::Continue),
            },
            Some(Op::Shell) => {
                let Some(d) = typed_number(&i) else { return Err(other("Requires a distance.")) };
                let h = self.solid.ok_or_else(|| other("Select a 3D solid."))?;
                let remove = std::mem::take(&mut self.shell_remove);
                shell(s, h, &remove, d)?;
                Ok(self.after(Op::Shell))
            }
            _ => Ok(Step::Continue),
        }
    }
}
