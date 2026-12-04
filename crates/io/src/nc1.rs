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
//! Writing a plate as NC1 is the engine's NC1OUT (`draftcraft-engine`, `cmd/nc1out.rs`).

use draftcraft_doc::{Drawing, Entity, EntityKind};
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
    #[cfg(feature = "solids")]
    match solid::member_solid(&m) {
        Ok(so) => {
            let e = Entity::new(d.new_handle(), EntityKind::Solid3d(so));
            d.model.push(e);
            return Ok(d);
        }
        Err(e) => d.read_notes.push(format!("NC1: the 3D solid couldn't be built ({e}); the faces are drawn flat")),
    }
    draw_flat(&mut d, &m);
    Ok(d)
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
