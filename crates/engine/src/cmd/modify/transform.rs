use draftcraft_geom::{Mat4, Vec3};

use super::{Entity, Handle, Mat3, Result, Session, Value, Vec2, bad, bool_or, erase_kept, f64_req, json, point_param, point_req, targets};

// ---------------- core operations ----------------

pub(crate) fn transform_entities(s: &mut Session, hs: &[Handle], m: &Mat3, copy: bool) -> Result<Vec<Handle>> {
    if s.ucs_run_frame().is_some() {
        return transform_in_ucs(s, hs, &Mat4::from_mat3(m), copy);
    }
    if m.det() < 0.0 {
        crate::cmd::parts::warn_mirrored(s, hs);
    }
    edit_entities(s, hs, copy, |e| e.transform(m))
}

/// A modify command running in a tilted UCS: `m`, worked out in the UCS's own coordinates,
/// applied in world coordinates; the report names what can't leave the XY plane.
pub(crate) fn transform_in_ucs(s: &mut Session, hs: &[Handle], m: &Mat4, copy: bool) -> Result<Vec<Handle>> {
    let m = s.in_run_ucs(m);
    let (out, left) = crate::cmd::modify3d::transform3_entities(s, hs, &m, copy)?;
    if left > 0 {
        s.echo(format!("{left} object(s) can't leave the XY plane yet (text, dimensions, hatches, block references…) and were left as they were."));
    }
    Ok(out)
}

/// Scale `hs` by `f` about `base` in 3D, as AutoCAD 2024's SCALE does: about the base point's XY,
/// and every height of the objects about its Z, their thickness too.
pub(crate) fn scale_entities(s: &mut Session, hs: &[Handle], base: Vec3, f: f64, copy: bool) -> Result<Vec<Handle>> {
    if s.ucs_run_frame().is_some() {
        return transform_in_ucs(s, hs, &Mat4::scale_about(base, f), copy);
    }
    let m = Mat3::scale_about(base.xy(), f);
    edit_entities(s, hs, copy, |e| {
        e.transform(&m);
        e.kind.scale_heights(base.z, f);
        e.common.thickness *= f;
    })
}

/// `p` at the current elevation (ELEVATION), the Z AutoCAD gives a point entered without one.
pub(crate) fn at_elevation(s: &Session, p: Vec2) -> Vec3 {
    let z = s.doc().map(|d| d.header.f64("ELEVATION", 0.0)).ok().filter(|z| z.is_finite());
    Vec3::new(p.x, p.y, z.unwrap_or(0.0))
}

/// Apply `edit` to each of `hs` still in the drawing, or to a copy of each when `copy`; an object
/// on a locked layer is left alone unless it is copied. The handles edited or made.
fn edit_entities(s: &mut Session, hs: &[Handle], copy: bool, edit: impl Fn(&mut Entity)) -> Result<Vec<Handle>> {
    // An object of another application is kept as that application saved it: moving, turning
    // or copying it would draw it where its own data doesn't say, so it is left alone (as AutoCAD
    // leaves a proxy whose application allows no edits).
    let (kept, hs) = {
        let d = s.doc()?;
        let (kept, rest): (Vec<Handle>, Vec<Handle>) = hs.iter().partition(|h| d.entity(**h).is_some_and(|e| is_kept_foreign(e)));
        (kept.len(), rest)
    };
    if kept > 0 {
        s.echo(format!("{kept} object(s) of another application can't be changed and were left as they were."));
    }
    let hs = hs.as_slice();
    crate::cmd::modify3d::solids_stay_in_limits(s, hs, |e| edit(e))?;
    let d = s.doc_mut()?;
    let mut out = Vec::new();
    for h in hs {
        let Some(sp) = d.space_of(*h) else { continue };
        if copy {
            let Some(e) = d.entity(*h).map(|e| (**e).clone()) else { continue };
            let nh = d.new_handle();
            let mut ne = Entity { handle: nh, ..e };
            edit(&mut ne);
            if let Some(st) = d.space_mut(&sp) {
                st.push(ne);
                out.push(nh);
            }
        } else {
            let locked = d.entity(*h).and_then(|e| d.layer(&e.common.layer)).is_some_and(|l| l.locked);
            if locked {
                continue;
            }
            d.modify_entity(*h, &edit)?;
            out.push(*h);
        }
    }
    Ok(out)
}

/// Whether `e` is an object of another application kept as read (a proxy, or one drawn by its
/// picture): it is selected and erased as one object, and not moved, turned, scaled or copied.
pub(crate) fn is_kept_foreign(e: &Entity) -> bool {
    matches!(&e.kind, draftcraft_doc::EntityKind::Unknown(u) if u.is_proxy() || !u.graphics.is_empty())
}

/// Whether ERASE may take `e`: anything but an object of another application whose class doesn't
/// allow it (its proxy capability flags), as AutoCAD refuses to erase such a proxy. One whose
/// class the drawing doesn't have stays too: nothing says erasing it is safe.
pub(crate) fn erasable(d: &draftcraft_doc::Drawing, e: &Entity) -> bool {
    match &e.kind {
        draftcraft_doc::EntityKind::Unknown(u) if is_kept_foreign(e) => {
            d.proxy_flags(u).is_some_and(|f| f & draftcraft_doc::PROXY_ERASE_ALLOWED != 0)
        }
        _ => true,
    }
}

/// `hs` without the objects ERASE may not take ([`erasable`]), saying how many of those stay.
pub(crate) fn without_unerasable(s: &mut Session, hs: &[Handle]) -> Result<Vec<Handle>> {
    let d = s.doc()?;
    let (free, kept): (Vec<Handle>, Vec<Handle>) = hs.iter().copied().partition(|h| d.entity(*h).is_none_or(|e| erasable(d, e)));
    if !kept.is_empty() {
        s.echo(format!("{} object(s) of another application can't be erased: their application doesn't allow it.", kept.len()));
    }
    Ok(free)
}

/// `hs` without the objects of other applications, saying how many of those were left as they
/// were and that they can't be `what` ("made into a block", "arrayed"...). BLOCK, ARRAY and
/// WBLOCK use it: a copy of such an object would carry its application's data, and the
/// references in it, a second time, and the object itself would go from where its data says.
pub(crate) fn without_kept_foreign(s: &mut Session, hs: &[Handle], what: &str) -> Result<Vec<Handle>> {
    let d = s.doc()?;
    let (kept, rest): (Vec<Handle>, Vec<Handle>) = hs.iter().copied().partition(|h| d.entity(*h).is_some_and(|e| is_kept_foreign(e)));
    if !kept.is_empty() {
        s.echo(format!("{} object(s) of another application can't be {what} and were left as they were.", kept.len()));
    }
    Ok(rest)
}

/// A property change no proxy capability flag allows (transparency, thickness, annotative scale):
/// an object of another application never takes it.
pub(crate) const NO_PROXY_FLAG: u32 = 1 << 31;

/// Whether `e` may take a property change that needs the proxy capability flags `need` (the
/// `PROXY_*_CHANGE_ALLOWED` bits, or [`NO_PROXY_FLAG`]): anything but an object of another
/// application whose class doesn't set them all, as AutoCAD refuses such a change to a proxy.
pub(crate) fn changeable(d: &draftcraft_doc::Drawing, e: &Entity, need: u32) -> bool {
    match &e.kind {
        draftcraft_doc::EntityKind::Unknown(u) if is_kept_foreign(e) => {
            need != 0 && need & NO_PROXY_FLAG == 0 && d.proxy_flags(u).is_some_and(|f| f & need == need)
        }
        _ => true,
    }
}

/// `hs` without the objects that may not take a property change needing `need` ([`changeable`]),
/// saying how many of those stay as they were.
pub(crate) fn without_unchangeable(s: &mut Session, hs: &[Handle], need: u32) -> Result<Vec<Handle>> {
    let d = s.doc()?;
    let (free, kept): (Vec<Handle>, Vec<Handle>) = hs.iter().copied().partition(|h| d.entity(*h).is_none_or(|e| changeable(d, e, need)));
    if !kept.is_empty() {
        s.echo(format!(
            "{} object(s) of another application can't be changed: their application doesn't allow it, so they were left as they were.",
            kept.len()
        ));
    }
    Ok(free)
}

pub(super) fn erase(s: &mut Session, hs: &[Handle]) -> Result<usize> {
    let hs = without_unerasable(s, hs)?;
    let d = s.doc()?;
    let free: Vec<Handle> = hs.iter().copied().filter(|h| !d.entity(*h).and_then(|e| d.layer(&e.common.layer)).is_some_and(|l| l.locked)).collect();
    let n = erase_kept(s, &free)?;
    s.set_selection(Vec::new());
    Ok(n)
}

pub(super) fn run_erase(s: &mut Session, p: &Value) -> Result<Value> {
    let hs = targets(s, p)?;
    let n = erase(s, &hs)?;
    Ok(json!({ "erased": n }))
}

pub(super) fn delta_of(cmd: &str, p: &Value) -> Result<Vec2> {
    if let Some(d) = point_param(p, "delta") {
        return Ok(d);
    }
    let a = point_req(cmd, p, "from")?;
    let b = point_req(cmd, p, "to")?;
    Ok(b - a)
}

pub(super) fn run_move(s: &mut Session, p: &Value) -> Result<Value> {
    let hs = targets(s, p)?;
    let d = delta_of("move", p)?;
    let moved = transform_entities(s, &hs, &Mat3::translate(d), false)?;
    Ok(json!({ "moved": moved.len() }))
}

pub(super) fn run_copy(s: &mut Session, p: &Value) -> Result<Value> {
    let hs = targets(s, p)?;
    let d = delta_of("copy", p)?;
    let n = match p.get("count") {
        None => 1,
        Some(v) => v.as_u64().filter(|n| (1..=10_000).contains(n)).ok_or_else(|| bad("copy", "`count` must be an integer from 1 to 10000"))?,
    };
    let mut out = Vec::new();
    for k in 1..=n {
        out.extend(transform_entities(s, &hs, &Mat3::translate(d * k as f64), true)?.into_iter().map(|h| h.hex()));
    }
    Ok(json!({ "handles": out }))
}

pub(super) fn run_rotate(s: &mut Session, p: &Value) -> Result<Value> {
    let hs = targets(s, p)?;
    let base = point_req("rotate", p, "base")?;
    let a = f64_req("rotate", p, "angle")?.to_radians();
    let r = transform_entities(s, &hs, &Mat3::rotate_about(base, a), bool_or(p, "copy", false))?;
    Ok(json!({ "handles": r.iter().map(|h| h.hex()).collect::<Vec<_>>() }))
}

pub(super) fn run_scale(s: &mut Session, p: &Value) -> Result<Value> {
    let hs = targets(s, p)?;
    let base = point_req("scale", p, "base")?;
    let f = f64_req("scale", p, "factor")?;
    if f <= 0.0 {
        return Err(bad("scale", "factor must be positive"));
    }
    // A Z given with the base point, as AutoCAD takes one; without one, the current elevation.
    let base = match p.get("base").and_then(|b| b.get(2)) {
        Some(z) => z.as_f64().map(|z| Vec3::new(base.x, base.y, z)).ok_or_else(|| bad("scale", "`base` Z must be a number"))?,
        None => at_elevation(s, base),
    };
    let r = scale_entities(s, &hs, base, f, bool_or(p, "copy", false))?;
    Ok(json!({ "handles": r.iter().map(|h| h.hex()).collect::<Vec<_>>() }))
}

pub(super) fn run_mirror(s: &mut Session, p: &Value) -> Result<Value> {
    let hs = targets(s, p)?;
    let a = point_req("mirror", p, "p1")?;
    let b = point_req("mirror", p, "p2")?;
    if a.near(b, draftcraft_geom::EPS) {
        return Err(bad("mirror", "mirror line points coincide"));
    }
    let erase_src = bool_or(p, "erase", false);
    let r = transform_entities(s, &hs, &Mat3::mirror(a, b), !erase_src)?;
    Ok(json!({ "handles": r.iter().map(|h| h.hex()).collect::<Vec<_>>() }))
}
