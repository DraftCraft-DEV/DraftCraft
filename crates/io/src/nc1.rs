//! DSTV NC files (`.nc1`, and `.nc` files that hold an `ST` block): the steel part they describe
//! opened as a drawing.
//!
//! - **Reading.** The part is worked out by `draftcraft-dstv` (a plate, or a rolled profile as
//!   the plates of its faces) and opens as a part (`draftcraft_doc::parts`): a block that holds its
//!   geometry in millimetres, its part data and the file itself, and one reference to it at 0,0
//!   that says how many to make. A plate lies flat, each kind of path on its own layer. A rolled
//!   profile is one 3D solid (with 3D solids): each face plate extruded through its thickness
//!   where the section puts it, the faces joined, the holes, slots and cut-outs of each face cut
//!   through that face. Without 3D solids, or when the solid can't be built, its faces are drawn
//!   flat, one above the other. What the drawing does not say the way the file did is a read note.
//! - **Writing.** Save As `.nc1` ([`write`]) writes the part of a drawing that holds nothing
//!   else: the file it came from while nothing changed, else a file made from the plate's geometry.
//! - **Parts of DraftCraft 3.5** open as a plain solid or flat faces with the file's text as xdata
//!   (application [`APP`]) on the first of them. They are still written back while unedited.
//!
//! Writing chosen parts, or a plate that is only drawn, is the engine's NC1OUT
//! (`draftcraft-engine`, `cmd/nc1out.rs`).

use draftcraft_doc::parts::{self, Field, KeptNc1};
use draftcraft_doc::{Block, Drawing, Entity, EntityKind, RawTag};
use draftcraft_dstv::{Marks, Member, Section, marks, member, read_nc1_bytes};
use draftcraft_geom::Vec3;

use crate::{IoError, Result};

/// Whether a file is a DSTV NC file: named `.nc1`, or named `.nc` and starting with an `ST` block
/// (a `.nc` file may be another machine's G-code, which is not read).
pub fn is_nc1(name: &str, bytes: &[u8]) -> bool {
    let ext = std::path::Path::new(name).extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    draftcraft_dstv::is_nc1_name(name) || (ext == "nc" && draftcraft_dstv::looks_like_nc1(bytes))
}

/// The units code of millimetres.
const MM: u8 = 4;

/// An NC1 file as a new millimetre drawing holding its part. `name` is the file's, for a part whose
/// file gives it no mark.
pub fn read(bytes: &[u8], name: &str) -> Result<Drawing> {
    let fail = |e: String| IoError::Format(if e.starts_with("NC1:") { e } else { format!("NC1: {e}") });
    let file = read_nc1_bytes(bytes).map_err(fail)?;
    let m = member(&file, None, None).map_err(fail)?;
    let mut d = Drawing::new_metric();
    d.header.set_i64("INSUNITS", i64::from(MM));
    let h = &file.header;
    let what = [h.piece.trim(), h.profile.trim(), h.steel_grade.trim()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ");
    d.read_notes.push(format!("NC1: {} {what}", m.section.name()).trim_end().to_string());
    let plate = m.section == Section::Plate;
    let mk = marks(&file);
    let objects = if plate { parts::flat_objects(&m, &mk) } else { objects(&mut d, &m, &mk) };
    // A flat part has its marks on their layers.
    let flat = !objects.iter().any(|(_, k)| matches!(k, EntityKind::Solid3d(_)));
    let drawn = |l: &draftcraft_dstv::Loss| {
        flat && (l.code == "nc1.hole-mark" || (l.code == "nc1.kept-block" && ["SI", "PU", "KO"].iter().any(|c| l.subject.ends_with(c))))
    };
    for l in m.losses.iter().filter(|l| !drawn(l)) {
        d.read_notes.push(format!("NC1 ({}): {}: {}. {}", l.severity.word(), l.title, l.subject, l.message));
    }
    if mk.skipped > 0 {
        d.read_notes.push(format!("NC1: {} marking line(s) couldn't be read", mk.skipped));
    }
    let thickness = m.faces.first().filter(|_| plate).map(|f| f.plate.thickness);
    let (mut part, quantity) = parts::part_from_header(h, thickness);
    if part.mark.is_empty() {
        let stem = std::path::Path::new(name).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        // The mark is DraftCraft's: it isn't written into the file.
        part.mark = parts::block_name(&stem, |_| false);
        part.extra.push((parts::UNMARKED.to_string(), Field::Flag(true)));
    }
    let mut b = Block::new(&parts::block_name(&part.mark, |_| false));
    b.units = MM;
    b.entities = store(&mut d, objects);
    parts::set_part(&mut b, &part);
    let solid = match b.entities.iter().take(2).collect::<Vec<_>>().as_slice() {
        [e] => parts::solid_check(&e.kind),
        _ => None,
    };
    if !parts::set_nc1(&mut b, &KeptNc1 { bytes: bytes.to_vec(), changed: false, solid }) {
        d.read_notes.push("NC1: the file is too long to keep in the drawing, so the part is written from its geometry".to_string());
    }
    let mut e = parts::part_reference(&d, &b, Vec3::ZERO, quantity);
    e.handle = d.new_handle();
    d.model.push(e);
    d.blocks.insert(b.name.clone(), std::sync::Arc::new(b));
    Ok(d)
}

/// New entities of `objects`, each on its layer (made with its colour when missing).
fn store(d: &mut Drawing, objects: Vec<(&'static str, EntityKind)>) -> draftcraft_doc::EntityStore {
    let mut out = draftcraft_doc::EntityStore::new();
    for (layer, kind) in objects {
        if layer != "0" {
            parts::ensure_part_layer(d, layer);
        }
        let mut e = Entity::new(d.new_handle(), kind);
        e.common.layer = layer.to_string();
        out.push(e);
    }
    out
}

/// A member's objects, each with its layer: a 3D solid (with 3D solids), else its faces flat.
fn objects(d: &mut Drawing, m: &Member, mk: &Marks) -> Vec<(&'static str, EntityKind)> {
    #[cfg(feature = "solids")]
    match solid::member_solid(m) {
        Ok(so) => return vec![("0", EntityKind::Solid3d(so))],
        Err(e) => d.read_notes.push(format!("NC1: the 3D solid couldn't be built ({e}); the faces are drawn flat")),
    }
    #[cfg(not(feature = "solids"))]
    let _ = d;
    parts::flat_objects(m, mk)
}

/// The xdata application that DraftCraft 3.5 kept an opened part's NC1 text in.
pub const APP: &str = "DRAFTCRAFT_NC1";
/// The version of the kept form.
const KEPT_FORM: &str = "NC1 1";

/// The NC1 text as DraftCraft 3.5 kept it: the application, the form, whether lines end in CR LF
/// (1070), whether the text ends with a line end (1070), then one string (1000) a line.
#[cfg(test)]
fn keep_tags(text: &str) -> Vec<RawTag> {
    let t = |code: i32, value: &str| RawTag { code, value: value.to_string() };
    let crlf = text.contains("\r\n");
    let mut tags =
        vec![t(1001, APP), t(1000, KEPT_FORM), t(1070, if crlf { "1" } else { "0" }), t(1070, if text.ends_with('\n') { "1" } else { "0" })];
    tags.extend(text.lines().map(|l| t(1000, l)));
    tags
}

/// The NC1 text DraftCraft 3.5 kept in an entity's xdata.
fn unkeep(xdata: &[RawTag]) -> Option<Vec<u8>> {
    let start = xdata.iter().position(|t| t.code == 1001 && t.value.trim().eq_ignore_ascii_case(APP))?;
    let mut it = xdata.get(start + 1..)?.iter().take_while(|t| t.code != 1001);
    if it.next().map(|t| t.value.as_str()) != Some(KEPT_FORM) {
        return None;
    }
    let flag = |t: Option<&RawTag>| t.and_then(|t| t.value.trim().parse::<i32>().ok()).map(|v| v != 0);
    let (crlf, ends) = (flag(it.next())?, flag(it.next())?);
    let lines: Vec<&str> = it.filter(|t| t.code == 1000).map(|t| t.value.as_str()).collect();
    let mut text = lines.join(if crlf { "\r\n" } else { "\n" });
    if ends {
        text.push_str(if crlf { "\r\n" } else { "\n" });
    }
    Some(text.into_bytes())
}

/// The NC1 text of a part opened by DraftCraft 3.5, if the drawing keeps one.
pub fn kept_part(d: &Drawing) -> Option<Vec<u8>> {
    d.model.iter().find_map(|e| unkeep(&e.common.xdata))
}

/// Save As `.nc1`: the drawing's part. Refused when the drawing holds anything else, or its part
/// can't be written ([`parts::part_nc1`]).
pub fn write(d: &Drawing) -> Result<Vec<u8>> {
    if let Some((e, b)) = parts::single_part(d) {
        return parts::part_nc1(d, b, parts::quantity_of(e)).map(|w| w.bytes).map_err(IoError::Format);
    }
    let Some(bytes) = kept_part(d) else {
        return Err(IoError::Format(
            "NC1: this drawing is not one steel part; NC1OUT writes the parts you choose, or a plate drawn here".to_string(),
        ));
    };
    let file = read_nc1_bytes(&bytes).map_err(IoError::Format)?;
    let m = member(&file, None, None).map_err(IoError::Format)?;
    let mk = marks(&file);
    let same = |fresh: Vec<(&'static str, EntityKind)>| {
        fresh.len() == d.model.len() && fresh.iter().zip(d.model.iter()).all(|((_, a), b)| same_geometry(a, &b.kind))
    };
    // DraftCraft 3.5 opened it as a solid or flat.
    if !same(objects(&mut Drawing::new_metric(), &m, &mk)) && !same(parts::flat_objects(&m, &mk)) {
        return Err(IoError::Format(
            "NC1: the part was edited after it was opened; MAKEPART makes a part of its outline, and NC1OUT writes that".to_string(),
        ));
    }
    Ok(bytes)
}

/// Whether two entities are the same geometry, to within what a DWG or DXF round trip changes:
/// a solid's body is stored again in another encoding and its look worked out again, so a solid
/// is compared by its placement, face and edge counts, volume and the corners of its look; other
/// entities by their numbers, each to within a millionth of its size.
fn same_geometry(a: &EntityKind, b: &EntityKind) -> bool {
    match (a, b) {
        (EntityKind::Solid3d(x), EntityKind::Solid3d(y)) => {
            let corners = |s: &draftcraft_doc::Solid3d| {
                let mut lo = [f64::INFINITY; 3];
                let mut hi = [f64::NEG_INFINITY; 3];
                for p in &s.look.positions {
                    let w = s.world(*p);
                    for (i, v) in [w.x, w.y, w.z].into_iter().enumerate() {
                        if let (Some(l), Some(h)) = (lo.get_mut(i), hi.get_mut(i)) {
                            *l = l.min(v);
                            *h = h.max(v);
                        }
                    }
                }
                lo.into_iter().chain(hi).collect::<Vec<f64>>()
            };
            x.faces == y.faces
                && x.edges == y.edges
                && close(x.volume, y.volume)
                && numbers_close(&format!("{:?}", x.placement), &format!("{:?}", y.placement))
                && corners(x).iter().zip(corners(y).iter()).all(|(p, q)| close(*p, *q) || (!p.is_finite() && !q.is_finite()))
        }
        _ => std::mem::discriminant(a) == std::mem::discriminant(b) && numbers_close(&format!("{a:?}"), &format!("{b:?}")),
    }
}

/// Whether two numbers agree to within a millionth of their size (at least of 1).
fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-6 * a.abs().max(b.abs()).max(1.0)
}

/// Whether two debug texts are the same but for numbers that are [`close`].
fn numbers_close(a: &str, b: &str) -> bool {
    fn split(s: &str) -> Vec<&str> {
        let mut out = Vec::new();
        let mut start = 0;
        let mut in_num = false;
        for (i, c) in s.char_indices() {
            let num = c.is_ascii_digit() || matches!(c, '.' | '-' | 'e' | 'E' | '+') && in_num || (c == '-' && !in_num);
            if num != in_num {
                if let Some(t) = s.get(start..i) {
                    out.push(t);
                }
                start = i;
                in_num = num;
            }
        }
        if let Some(t) = s.get(start..) {
            out.push(t);
        }
        out
    }
    let (x, y) = (split(a), split(b));
    x.len() == y.len() && x.iter().zip(&y).all(|(p, q)| p == q || matches!((p.parse::<f64>(), q.parse::<f64>()), (Ok(m), Ok(n)) if close(m, n)))
}

/// The member as a 3D solid.
#[cfg(feature = "solids")]
mod solid {
    use draftcraft_doc::Solid3d;
    use draftcraft_dstv::Member;
    use draftcraft_dstv::plate::arc_center;
    use draftcraft_geom::{Vec2, Vec3};
    use draftcraft_solid::{self as kernel, Body, BoolOp, Frame, Profile, Seg};

    fn v3(a: [f64; 3]) -> Vec3 {
        Vec3::new(a[0], a[1], a[2])
    }

    /// A contour as profile segments.
    fn segs(c: &[draftcraft_dstv::Corner]) -> Vec<Seg> {
        let n = c.len();
        let mut out = Vec::with_capacity(n);
        for i in 0..n {
            let (Some(k), Some(next)) = (c.get(i), c.get((i + 1) % n)) else { break };
            let (a, b) = (Vec2::new(k.p.x, k.p.y), Vec2::new(next.p.x, next.p.y));
            if a.dist(b) <= 1e-9 {
                continue;
            }
            match arc_center(k.p, next.p, k.r) {
                Some(m) => {
                    let (a0, a1) = ((k.p.y - m.y).atan2(k.p.x - m.x), (next.p.y - m.y).atan2(next.p.x - m.x));
                    let tau = std::f64::consts::TAU;
                    let sweep = if k.r > 0.0 { (a1 - a0).rem_euclid(tau) } else { -(a0 - a1).rem_euclid(tau) };
                    let radius = (k.p.x - m.x).hypot(k.p.y - m.y);
                    out.push(Seg::Arc { center: Vec2::new(m.x, m.y), radius, start: a0, sweep });
                }
                None => out.push(Seg::Line { a, b }),
            }
        }
        out
    }

    /// A round hole as two half circles.
    fn circle(c: draftcraft_dstv::plate::P, d: f64) -> Vec<Seg> {
        let center = Vec2::new(c.x, c.y);
        let radius = d / 2.0;
        vec![
            Seg::Arc { center, radius, start: 0.0, sweep: std::f64::consts::PI },
            Seg::Arc { center, radius, start: std::f64::consts::PI, sweep: std::f64::consts::PI },
        ]
    }

    /// The member's faces extruded and joined (or its round section along its length).
    pub(super) fn member_solid(m: &Member) -> Result<Solid3d, String> {
        let body = member_body(m)?;
        crate::solid_acis::solid_of(&body)
    }

    pub(super) fn member_body(m: &Member) -> Result<Body, String> {
        if let Some((outer, inner)) = m.round {
            let axis = Vec3::new(1.0, 0.0, 0.0);
            let base = Vec3::new(0.0, outer / 2.0, outer / 2.0);
            let mut body = kernel::cylinder(base, axis, outer / 2.0, m.length).map_err(|e| e.0)?;
            if inner > 0.0 {
                let core = kernel::cylinder(base, axis, inner / 2.0, m.length).map_err(|e| e.0)?;
                body = kernel::boolean(&body, &core, BoolOp::Subtract).map_err(|e| e.0)?.ok_or("the tube has no wall")?;
            }
            return Ok(body);
        }
        let mut body: Option<Body> = None;
        for f in &m.faces {
            let p = &f.plate;
            let holes = p
                .cutouts
                .iter()
                .chain(p.slots.iter().map(|s| &s.contour))
                .map(|c| segs(c))
                .chain(p.holes.iter().map(|(c, d)| circle(*c, *d)))
                .filter(|s| !s.is_empty())
                .collect();
            let profile = Profile { outer: segs(&p.outline), holes };
            let frame = Frame { origin: v3(f.origin), x: v3(f.ax), y: v3(f.ay) };
            for piece in kernel::extrude(&frame, &profile, p.thickness, 0.0).map_err(|e| format!("face {:?}: {}", f.face, e.0))? {
                body = Some(match body {
                    None => piece,
                    Some(b) => kernel::boolean(&b, &piece, BoolOp::Union).map_err(|e| e.0)?.ok_or("the faces don't join")?,
                });
            }
        }
        body.ok_or_else(|| "the member has no faces".to_string())
    }
}

#[cfg(test)]
#[path = "nc1_tests.rs"]
mod tests;
