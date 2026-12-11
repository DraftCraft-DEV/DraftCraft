//! DSTV NC files (`.nc1`, and `.nc` files that hold an `ST` block): the steel part they describe
//! opened as a drawing.
//!
//! - **Reading.** The part is worked out by `draftcraft-dstv` (a plate, or a rolled profile as
//!   the plates of its faces). With 3D solids it opens as one 3D solid in millimetres: each face
//!   plate extruded through its thickness where the section puts it, the faces joined, the holes,
//!   slots and cut-outs of each face cut through that face. Without 3D solids, or when the solid
//!   can't be built, each face is drawn flat (its outline, cut-outs, slots and holes), the faces
//!   one above the other. What the drawing does not say the way the file did is a read note.
//!
//! - **Keeping the part.** The file's text is kept as xdata (application [`APP`]) on the first
//!   entity the part opens as, so it travels with the drawing in DWG and DXF. Save As `.nc1`
//!   ([`write`]) writes it back while the drawing is still the part as it opened.
//!
//! Writing a plate drawn in DraftCraft as NC1 is the engine's NC1OUT (`draftcraft-engine`,
//! `cmd/nc1out.rs`).

use draftcraft_doc::{Drawing, Entity, EntityKind, RawTag};
use draftcraft_dstv::{Corner, Member, member, read_nc1_bytes};
use draftcraft_geom::{PolyVertex, Vec2, Vec3};

use crate::{IoError, Result};

/// Whether a file is a DSTV NC file: named `.nc1`, or named `.nc` and starting with an `ST` block
/// (a `.nc` file may be another machine's G-code, which is not read).
pub fn is_nc1(name: &str, bytes: &[u8]) -> bool {
    let ext = std::path::Path::new(name).extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    draftcraft_dstv::is_nc1_name(name) || (ext == "nc" && draftcraft_dstv::looks_like_nc1(bytes))
}

/// An NC1 file as a new millimetre drawing: the member as a 3D solid (with 3D solids), else its
/// faces drawn flat.
pub fn read(bytes: &[u8]) -> Result<Drawing> {
    let fail = |e: String| IoError::Format(if e.starts_with("NC1:") { e } else { format!("NC1: {e}") });
    let part = read_nc1_bytes(bytes).map_err(fail)?;
    let m = member(&part, None, None).map_err(fail)?;
    let mut d = Drawing::new_metric();
    d.header.set_i64("INSUNITS", 4);
    let h = &part.header;
    let what = [h.piece.trim(), h.profile.trim(), h.steel_grade.trim()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ");
    if !what.is_empty() {
        d.read_notes.push(format!("NC1: {} {what}", m.section.name()));
    }
    for l in &m.losses {
        d.read_notes.push(format!("NC1 ({}): {}: {}. {}", l.severity.word(), l.title, l.subject, l.message));
    }
    build(&mut d, &m);
    match keep_tags(bytes) {
        Some(tags) => {
            let first = d.model.iter().next().map(|e| e.handle);
            if let Some(h) = first {
                d.model.modify(h, |e| e.common.xdata = tags);
            }
        }
        None => d.read_notes.push(format!(
            "NC1: the file is too long (or has lines too long) to keep in the drawing, so Save As .nc1 can't write it back; NC1OUT writes a plate (at most {MAX_KEPT} bytes and {MAX_LINE} characters a line are kept)"
        )),
    }
    Ok(d)
}

/// The member drawn into `d`: a 3D solid (with 3D solids), else its faces flat.
fn build(d: &mut Drawing, m: &Member) {
    #[cfg(feature = "solids")]
    match solid::member_solid(m) {
        Ok(so) => {
            let e = Entity::new(d.new_handle(), EntityKind::Solid3d(so));
            d.model.push(e);
            return;
        }
        Err(e) => d.read_notes.push(format!("NC1: the 3D solid couldn't be built ({e}); the faces are drawn flat")),
    }
    draw_flat(d, m);
}

/// The xdata application that keeps an opened part's NC1 text.
pub const APP: &str = "DRAFTCRAFT_NC1";
/// Longest NC1 text kept: AutoCAD keeps at most 16 KB of xdata on an object.
pub const MAX_KEPT: usize = 15_000;
/// Longest line kept (a DXF string group holds 255 characters).
pub const MAX_LINE: usize = 250;
/// The version of the kept form.
const KEPT_FORM: &str = "NC1 1";

/// The NC1 text as xdata groups: the application, the form, whether lines end in CR LF (1070),
/// whether the text ends with a line end (1070), then one string (1000) a line. `None` when it
/// can't be kept exactly: too long, a line too long, not UTF-8, or a control character.
fn keep_tags(bytes: &[u8]) -> Option<Vec<RawTag>> {
    if bytes.len() > MAX_KEPT {
        return None;
    }
    let text = std::str::from_utf8(bytes).ok()?;
    let crlf = text.contains("\r\n");
    let ends = text.ends_with('\n');
    let body = text.strip_suffix('\n').unwrap_or(text);
    let body = if crlf { body.strip_suffix('\r').unwrap_or(body) } else { body };
    let sep = if crlf { "\r\n" } else { "\n" };
    let mut tags = vec![
        RawTag { code: 1001, value: APP.to_string() },
        RawTag { code: 1000, value: KEPT_FORM.to_string() },
        RawTag { code: 1070, value: i32::from(crlf).to_string() },
        RawTag { code: 1070, value: i32::from(ends).to_string() },
    ];
    for line in body.split(sep) {
        if line.chars().count() > MAX_LINE || line.chars().any(char::is_control) {
            return None;
        }
        tags.push(RawTag { code: 1000, value: line.to_string() });
    }
    // Kept only when it gives back exactly what was read.
    (unkeep(&tags).as_deref() == Some(bytes)).then_some(tags)
}

/// The NC1 text kept in an entity's xdata ([`keep_tags`]).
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

/// The NC1 text of the part the drawing was opened from, if it keeps one.
pub fn kept_part(d: &Drawing) -> Option<Vec<u8>> {
    d.model.iter().find_map(|e| unkeep(&e.common.xdata))
}

/// Save As `.nc1`: the kept part written back as it was read. Refused when the drawing doesn't
/// keep a part, or when its model space is no longer what the part opens as (it was edited:
/// writing an edited part is a later step of `docs/nc1-plan.md`).
pub fn write(d: &Drawing) -> Result<Vec<u8>> {
    let bytes = kept_part(d).ok_or_else(|| {
        IoError::Format(
            "NC1: this drawing wasn't opened from an NC1 file, so it has no steel part to save; NC1OUT writes a plate drawn here".to_string(),
        )
    })?;
    let part = read_nc1_bytes(&bytes).map_err(IoError::Format)?;
    let m = member(&part, None, None).map_err(IoError::Format)?;
    let mut fresh = Drawing::new_metric();
    build(&mut fresh, &m);
    let same = fresh.model.len() == d.model.len() && fresh.model.iter().zip(d.model.iter()).all(|(a, b)| same_geometry(&a.kind, &b.kind));
    if !same {
        return Err(IoError::Format(
            "NC1: the part was edited after it was opened, and saving an edited part as NC1 isn't available yet; NC1OUT writes a plate from its outline".to_string(),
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

/// Most entities a flat drawing of a member makes.
const MAX_FLAT: usize = 1_000_000;

/// Each face drawn flat in its own coordinates (x along the member, y across the face), the faces
/// one above the other with a gap between.
fn draw_flat(d: &mut Drawing, m: &Member) {
    let mut y0 = 0.0;
    let mut made = 0usize;
    for f in &m.faces {
        let p = &f.plate;
        let (_, width) = draftcraft_dstv::plate::plate_extent(&p.outline);
        let at = Vec2::new(0.0, y0);
        let loops = std::iter::once(&p.outline).chain(&p.cutouts).chain(p.slots.iter().map(|s| &s.contour));
        for c in loops {
            if made >= MAX_FLAT {
                return;
            }
            let pl = draftcraft_doc::LwPolyline { vertices: vertices(c, at), closed: true, const_width: 0.0, elevation: 0.0, plinegen: false };
            let e = Entity::new(d.new_handle(), EntityKind::LwPolyline(pl));
            d.model.push(e);
            made += 1;
        }
        for (c, dia) in &p.holes {
            if made >= MAX_FLAT {
                return;
            }
            let circle = draftcraft_doc::Circle { center: Vec3::new(c.x + at.x, c.y + at.y, 0.0), radius: dia / 2.0 };
            let e = Entity::new(d.new_handle(), EntityKind::Circle(circle));
            d.model.push(e);
            made += 1;
        }
        y0 += width + (width * 0.5).max(50.0);
    }
}

/// A contour as polyline vertices (an arc's bulge is the tangent of a quarter of its angle,
/// negative clockwise), moved by `at`.
fn vertices(c: &[Corner], at: Vec2) -> Vec<PolyVertex> {
    let n = c.len();
    (0..n)
        .filter_map(|i| {
            let (k, next) = (c.get(i)?, c.get((i + 1) % n)?);
            let bulge = draftcraft_dstv::plate::arc_center(k.p, next.p, k.r)
                .map(|m| {
                    let (a0, a1) = ((k.p.y - m.y).atan2(k.p.x - m.x), (next.p.y - m.y).atan2(next.p.x - m.x));
                    let tau = std::f64::consts::TAU;
                    let sweep = if k.r > 0.0 { (a1 - a0).rem_euclid(tau) } else { -(a0 - a1).rem_euclid(tau) };
                    (sweep / 4.0).tan()
                })
                .filter(|b| b.is_finite())
                .unwrap_or(0.0);
            Some(PolyVertex { p: Vec2::new(k.p.x + at.x, k.p.y + at.y), bulge, start_width: 0.0, end_width: 0.0 })
        })
        .collect()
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
