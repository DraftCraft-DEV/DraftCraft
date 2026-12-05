//! Editing a solid's faces and checking or tidying its body: what SOLIDEDIT's Face and Body
//! options do (Extrude, Move, Rotate, Offset, Delete, Taper; Check, Clean, Separate).
//!
//! Faces are picked by their index in the body's face list (the order the kernel's record of the
//! body lists them, as [`Body::face_count`] counts them) or as the face nearest a point.

use draftcraft_geom::{Vec2, Vec3};
use solidcore_ops as ops;
use solidcore_record as rec;

use crate::body::{Body, Frame, Profile, Result, Seg, arr, err, extrude, finite, from_arr, from_rec, nearest_faces, point, unit};
use crate::{BoolOp, boolean};

/// A face of a body: by its index in the body's face list, or the face nearest a point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FacePick {
    Index(usize),
    Near(Vec3),
}

/// Most faces one edit takes.
pub const MAX_FACE_PICKS: usize = 10_000;

/// The record faces `picks` name, each once.
fn picked(work: &ops::Body, order: &ops::Order, picks: &[FacePick]) -> Result<Vec<usize>> {
    if picks.is_empty() {
        return Err(err("select faces"));
    }
    if picks.len() > MAX_FACE_PICKS {
        return Err(err(format!("select at most {MAX_FACE_PICKS} faces")));
    }
    let count = order.faces.len();
    let mut out: Vec<usize> = Vec::with_capacity(picks.len());
    let mut near = Vec::new();
    for p in picks {
        match *p {
            FacePick::Index(i) if i < count => {
                if !out.contains(&i) {
                    out.push(i);
                }
            }
            FacePick::Index(i) => return Err(err(format!("the solid has no face {i}: it has {count} faces, numbered from 0"))),
            FacePick::Near(q) => near.push(point(q, "a face point")?),
        }
    }
    if !near.is_empty() {
        for f in nearest_faces(work, order, &near)? {
            if !out.contains(&f) {
                out.push(f);
            }
        }
    }
    Ok(out)
}

/// A point inside each picked face (the middle of one of its display triangles for a face given
/// by index), so faces can be found again after the body changes around them.
fn inside_points(body: &Body, picks: &[FacePick]) -> Result<Vec<Vec3>> {
    if picks.is_empty() {
        return Err(err("select faces"));
    }
    if picks.len() > MAX_FACE_PICKS {
        return Err(err(format!("select at most {MAX_FACE_PICKS} faces")));
    }
    let needs_mesh = picks.iter().any(|p| matches!(p, FacePick::Index(_)));
    let mesh = if needs_mesh { Some(body.meshed(0.0)?) } else { None };
    let mut out = Vec::with_capacity(picks.len());
    for p in picks {
        match *p {
            FacePick::Near(q) => out.push(point(q, "a face point")?),
            FacePick::Index(i) => {
                let m = mesh.as_ref().ok_or_else(|| err("the solid can't be read"))?;
                let count = m.order.faces.len();
                if i >= count {
                    return Err(err(format!("the solid has no face {i}: it has {count} faces, numbered from 0")));
                }
                let tri = m
                    .mesh
                    .tri_face
                    .iter()
                    .zip(&m.mesh.triangles)
                    .find(|(f, _)| usize::try_from(**f).ok() == Some(i))
                    .map(|(_, t)| *t)
                    .ok_or_else(|| err(format!("face {i} of the solid can't be found to move it")))?;
                let corner = |k: u32| usize::try_from(k).ok().and_then(|k| m.mesh.positions.get(k)).map(|q| from_rec(*q));
                let [a, b, c] = tri;
                match (corner(a), corner(b), corner(c)) {
                    (Some(a), Some(b), Some(c)) => out.push((a + b + c) * (1.0 / 3.0)),
                    _ => return Err(err(format!("face {i} of the solid can't be found to move it"))),
                }
            }
        }
    }
    Ok(out)
}

/// The kernel's error for an edit of faces, in words for the user.
fn refused(e: ops::Error, what: &str) -> crate::SolidError {
    match e {
        ops::Error::NoRoom => err(format!("the faces can't be {what} that far: there is not enough solid behind them")),
        ops::Error::NoEffect => err(format!("{what} that way changes nothing")),
        ops::Error::Argument => err(format!("those faces can't be {what} (a selection or a size the solid modeler refuses)")),
        e => e.into(),
    }
}

/// The picked faces moved `distance` along their outward normals (negative: into the solid), the
/// faces around them stretched or trimmed to meet (SOLIDEDIT Face Offset, PRESSPULL on a face).
pub fn offset_picked(body: &Body, picks: &[FacePick], distance: f64) -> Result<Body> {
    let distance = finite(distance, "the distance")?;
    if distance.abs() <= 1e-9 {
        return Err(err("the distance must not be 0"));
    }
    let work = body.0.copy()?;
    let (_, order) = work.to_record()?;
    let faces = picked(&work, &order, picks)?;
    match ops::offset_faces(&work, &order, &faces, distance) {
        Ok(()) => Ok(Body(work)),
        Err(ops::Error::NoRoom) => Err(err("the face can't go that far in: there is not enough solid behind it")),
        Err(e) => Err(refused(e, "offset")),
    }
}

/// Each picked face moved by `by`, the faces around it stretched or trimmed to meet
/// (SOLIDEDIT Face Move).
pub fn move_faces(body: &Body, picks: &[FacePick], by: Vec3) -> Result<Body> {
    let by = point(by, "the displacement")?;
    if by.len() <= 1e-9 {
        return Err(err("the displacement must not be 0"));
    }
    transform_faces(body, picks, by, Vec3::ZERO, Vec3::new(0.0, 0.0, 1.0), 0.0, "moved")
}

/// Each picked face turned by `angle` radians about the axis through `origin` along `axis`
/// (counter-clockwise looking against it), the faces around it stretched or trimmed to meet
/// (SOLIDEDIT Face Rotate).
pub fn rotate_faces(body: &Body, picks: &[FacePick], origin: Vec3, axis: Vec3, angle: f64) -> Result<Body> {
    let origin = point(origin, "the axis point")?;
    let axis = unit(point(axis, "the axis direction")?).ok_or_else(|| err("the rotation axis needs two different points"))?;
    if !(angle.is_finite() && angle.abs() > 1e-12 && angle.abs() < std::f64::consts::TAU) {
        return Err(err("the rotation angle must not be 0 or a whole turn"));
    }
    transform_faces(body, picks, Vec3::ZERO, origin, axis, angle, "rotated")
}

fn transform_faces(body: &Body, picks: &[FacePick], by: Vec3, origin: Vec3, axis: Vec3, angle: f64, what: &str) -> Result<Body> {
    let points = inside_points(body, picks)?;
    let work = body.0.copy()?;
    let mut changed = false;
    let mut done: Vec<usize> = Vec::new();
    for p in points {
        let (_, order) = work.to_record()?;
        let Some(f) = nearest_faces(&work, &order, &[p])?.first().copied() else { continue };
        // A face picked twice moves once (faces keep their record places when one is moved).
        if done.contains(&f) {
            continue;
        }
        done.push(f);
        changed |= ops::offset::transform_face(&work, &order, f, arr(by), arr(origin), arr(axis), angle).map_err(|e| refused(e, what))?;
    }
    if !changed {
        return Err(err(format!("the faces stay where they are when {what} that way")));
    }
    Ok(Body(work))
}

/// The picked faces leaned by `angle` radians about the plane through `base` square to the line
/// from `base` to `along`, so that they lean in going from `base` towards `along` (a negative
/// angle leans them out) (SOLIDEDIT Face Taper).
pub fn taper_faces(body: &Body, picks: &[FacePick], base: Vec3, along: Vec3, angle: f64) -> Result<Body> {
    let base = point(base, "the base point")?;
    let along = point(along, "the point along the axis")?;
    let axis = unit(along - base).ok_or_else(|| err("the taper axis needs two different points"))?;
    if !(angle.is_finite() && angle.abs() > 1e-12 && angle.abs() < 89.9_f64.to_radians()) {
        return Err(err("the taper angle must be between -89.9 and 89.9 degrees, and not 0"));
    }
    let work = body.0.copy()?;
    let (_, order) = work.to_record()?;
    let faces = picked(&work, &order, picks)?;
    match ops::draft(&work, &order, &faces, arr(base), arr(axis), arr(axis), angle) {
        Ok(()) => Ok(Body(work)),
        Err(ops::Error::Argument) => {
            Err(err("those faces can't be tapered about that axis (a flat face that the axis runs square to, or a solid the modeler refuses)"))
        }
        Err(e) => Err(refused(e, "tapered")),
    }
}

/// The body without the picked faces, the faces around them extended to close the gap: rounds
/// and chamfers, holes, bosses and pockets taken away (SOLIDEDIT Face Delete).
pub fn delete_faces(body: &Body, picks: &[FacePick]) -> Result<Body> {
    let work = body.0.copy()?;
    let (_, order) = work.to_record()?;
    let faces = picked(&work, &order, picks)?;
    if faces.len() >= order.faces.len() {
        return Err(err("deleting every face leaves no solid"));
    }
    // A round or a chain of rounds.
    if let Ok(Some(r)) = ops::blend::delete_fillet_chain(&work, &order, &faces)
        && let Ok((b, _)) = ops::Body::from_record(&r.record, true)
    {
        return checked(b);
    }
    // A feature with one edge loop around it (a boss, a pocket, a blind hole, a chamfer).
    if let Ok(Some((b, _))) = ops::trim::remove_round_junction(&work, &order, &faces)
        && let Ok(b) = checked(b)
    {
        return Ok(b);
    }
    // A feature with two (a hole through the solid, a slot across it).
    if let Ok(Some((b, _))) = ops::trim::remove_feature_with_crossing_patches(&work, &order, &faces)
        && let Ok(b) = checked(b)
    {
        return Ok(b);
    }
    Err(err("those faces can't be deleted: the faces around them can't be extended to close the gap"))
}

/// A body that must be a closed solid.
fn checked(b: ops::Body) -> Result<Body> {
    b.check_solid()?;
    Ok(Body(b))
}

/// Each picked flat face extruded by `height` along its outward normal (negative: into the
/// solid, cutting it), its sides leaning in by `taper` radians (SOLIDEDIT Face Extrude).
pub fn extrude_faces(body: &Body, picks: &[FacePick], height: f64, taper: f64) -> Result<Body> {
    let height = finite(height, "the height")?;
    if height.abs() <= 1e-9 {
        return Err(err("the height must not be 0"));
    }
    let m = body.meshed(0.0)?;
    let (record, order) = m.body.to_record()?;
    let faces = picked(&m.body, &order, picks)?;
    // Every prism from the faces as they are, then joined or cut.
    let mut prisms = Vec::with_capacity(faces.len());
    for f in faces {
        let (frame, profile) = face_profile(&record, &m.mesh, f)?;
        prisms.extend(extrude(&frame, &profile, height, taper)?);
    }
    let op = if height > 0.0 { BoolOp::Union } else { BoolOp::Subtract };
    let mut acc = Body(body.0.copy()?);
    for p in &prisms {
        acc = boolean(&acc, p, op)?.ok_or_else(|| err("extruding the faces into the solid leaves nothing"))?;
    }
    Ok(acc)
}

/// Largest edge loop length read from a face.
const MAX_LOOP_EDGES: usize = 100_000;

/// A flat face as a plane (its normal out of the solid) and its outline in that plane.
pub(crate) fn face_profile(record: &rec::brep::Brep, mesh: &solidcore_tess::Mesh, f: usize) -> Result<(Frame, Profile)> {
    let face = record.faces.get(f).ok_or_else(|| err(format!("the solid has no face {f}")))?;
    let (origin, u, v) = match &face.surface {
        rec::brep::Surface::Plane { origin, u_axis, v_axis } => (from_arr(*origin), from_arr(*u_axis), from_arr(*v_axis)),
        rec::brep::Surface::PlaneThrough { origin, u_point, v_point } => {
            let o = from_arr(*origin);
            (o, from_arr(*u_point) - o, from_arr(*v_point) - o)
        }
        _ => return Err(err("only flat faces can be extruded")),
    };
    let natural = unit(u.cross(v)).ok_or_else(|| err("a flat face of the solid has no normal"))?;
    // The side the solid's shell uses the face by: its normal out of the material.
    let forward = record
        .shells
        .iter()
        .find_map(|s| match s {
            rec::brep::Shell::Faces { faces, .. } => faces.iter().find(|of| usize::try_from(of.face).ok() == Some(f)).map(|of| of.forward),
            _ => None,
        })
        .unwrap_or(true);
    let normal = if forward { natural } else { -natural };
    let frame = Frame::from_normal(origin, normal)?;
    let mut loops: Vec<Vec<Seg>> = Vec::new();
    for l in &face.loops {
        let rec::brep::Loop::Edges { edges } = l else { continue };
        if edges.len() > MAX_LOOP_EDGES {
            return Err(err("a face of the solid has too many edges to extrude"));
        }
        let mut segs = Vec::with_capacity(edges.len());
        for oe in edges {
            segs.push(edge_seg(record, mesh, &frame, oe)?);
        }
        if !segs.is_empty() {
            loops.push(segs);
        }
    }
    let mut it = loops.into_iter();
    let mut outer = it.next().ok_or_else(|| err("a face of the solid has no outline"))?;
    if signed_area(&outer) < 0.0 {
        outer = reversed(&outer);
    }
    let holes = it.map(|h| if signed_area(&h) > 0.0 { reversed(&h) } else { h }).collect();
    Ok((frame, Profile { outer, holes }))
}

fn reversed(segs: &[Seg]) -> Vec<Seg> {
    segs.iter().rev().map(Seg::reversed).collect()
}

/// Twice the area a loop encloses, counter-clockwise positive (arcs by their chords and the
/// segment they cut off).
fn signed_area(segs: &[Seg]) -> f64 {
    segs.iter()
        .map(|s| {
            let (a, b) = (s.start(), s.end());
            let chord = a.cross(b);
            match *s {
                Seg::Line { .. } => chord,
                Seg::Arc { radius, sweep, .. } => chord + radius * radius * (sweep - sweep.sin()),
            }
        })
        .sum()
}

/// One edge of a face's loop as a segment in the face's plane, running the way the loop does.
fn edge_seg(record: &rec::brep::Brep, mesh: &solidcore_tess::Mesh, frame: &Frame, oe: &rec::brep::OrientedEdge) -> Result<Seg> {
    let ei = usize::try_from(oe.edge).map_err(|_| err("an edge of the solid is out of range"))?;
    let edge = record.edges.get(ei).ok_or_else(|| err("an edge of the solid is missing"))?;
    let vertex = |k: u32| -> Result<Vec3> {
        usize::try_from(k).ok().and_then(|k| record.vertices.get(k)).map(|v| from_arr(v.point)).ok_or_else(|| err("a corner of the solid is missing"))
    };
    let [s, e] = edge.vertices;
    let (a, b) = if oe.forward { (vertex(s)?, vertex(e)?) } else { (vertex(e)?, vertex(s)?) };
    let (a2, b2) = (frame.to_local(a), frame.to_local(b));
    match &edge.curve {
        rec::brep::Curve::Line { .. } => Ok(Seg::Line { a: a2, b: b2 }),
        rec::brep::Curve::Circle { frame: cf, radius } => {
            let c = frame.to_local(from_arr(cf.origin));
            let start = (a2 - c).angle();
            let end = (b2 - c).angle();
            let closed = s == e;
            // Which way round: the way the edge's own drawing passes (its polyline's middle), or
            // else by the circle's axis against the face's normal.
            let ccw_turn = if closed { std::f64::consts::TAU } else { (end - start).rem_euclid(std::f64::consts::TAU) };
            let cw_turn = ccw_turn - std::f64::consts::TAU;
            let ccw = match mesh_middle(mesh, ei).map(|q| frame.to_local(q)) {
                Some(mid) if !closed => {
                    let at = |sweep: f64| c + Vec2::new((start + sweep / 2.0).cos(), (start + sweep / 2.0).sin()) * *radius;
                    at(ccw_turn).dist(mid) <= at(cw_turn).dist(mid)
                }
                _ => {
                    let axis = from_arr(cf.x_axis).cross(from_arr(cf.y_axis));
                    (axis.dot(frame.normal()) >= 0.0) == oe.forward
                }
            };
            let sweep = if ccw { ccw_turn } else { cw_turn };
            if !(radius.is_finite() && *radius > 0.0 && sweep.abs() > 1e-12) {
                return Err(err("a round edge of the face can't be read"));
            }
            Ok(Seg::Arc { center: c, radius: *radius, start, sweep })
        }
        _ => Err(err("only faces bounded by lines and arcs can be extruded yet")),
    }
}

/// The middle station of mesh edge `i`'s polyline.
fn mesh_middle(mesh: &solidcore_tess::Mesh, i: usize) -> Option<Vec3> {
    if mesh.edges.len() != mesh.edge_faces.len() {
        return None;
    }
    let pl = mesh.edges.get(i)?;
    pl.get(pl.len() / 2).map(|q| from_rec(*q))
}

// ---- Body ▸ Check, Clean, Separate ----

/// Whether the body is one valid closed solid facing out: `None` when it is, else why not, in
/// words for the user (SOLIDEDIT Body Check).
pub fn check(body: &Body) -> Result<Option<String>> {
    match body.0.check_solid() {
        Ok(()) => Ok(None),
        // The kernel names the first test the body fails.
        Err(e) => Ok(Some(e.to_string())),
    }
}

/// The body with edges and corners that separate nothing removed: faces on one surface merged
/// (SOLIDEDIT Body Clean).
pub fn clean(body: &Body) -> Result<Body> {
    let work = body.0.copy()?;
    let (_, order) = work.to_record()?;
    Ok(Body(ops::stitch::merge_faces(work, &order, &[])?))
}

/// Most separate solids one body is split into.
pub const MAX_PIECES: usize = 10_000;

/// The separate pieces of a body made of several (SOLIDEDIT Body Separate): one body each, a
/// cavity kept with the piece it is in. A body of one piece gives itself back.
pub fn separate(body: &Body) -> Result<Vec<Body>> {
    let work = body.0.copy()?;
    if work.solid_count()? <= 1 {
        return Ok(vec![Body(work)]);
    }
    let (record, order) = work.to_record()?;
    let shells: Vec<Vec<usize>> = record
        .shells
        .iter()
        .filter_map(|s| match s {
            rec::brep::Shell::Faces { faces, .. } => Some(faces.iter().filter_map(|of| usize::try_from(of.face).ok()).collect::<Vec<_>>()),
            _ => None,
        })
        .filter(|f: &Vec<usize>| !f.is_empty())
        .collect();
    if shells.len() > MAX_PIECES {
        return Err(err(format!("the solid has more than {MAX_PIECES} pieces")));
    }
    let all = order.faces.len();
    // Each shell alone: an outer shell gives a solid, a cavity's shell does not.
    let keep_only = |faces: &[usize]| -> Result<ops::Body> {
        let drop: Vec<usize> = (0..all).filter(|f| !faces.contains(f)).collect();
        if drop.is_empty() {
            return Ok(work.copy()?);
        }
        Ok(ops::trim::remove_faces(&work, &order, &drop)?)
    };
    let mut outers: Vec<(Vec<usize>, ops::Body)> = Vec::new();
    let mut cavities: Vec<Vec<usize>> = Vec::new();
    for faces in shells {
        match keep_only(&faces) {
            Ok(b) if b.check_solid().is_ok() => outers.push((faces, b)),
            _ => cavities.push(faces),
        }
    }
    if outers.len() <= 1 {
        return Ok(vec![Body(work)]);
    }
    // A cavity goes with the piece that holds a corner of it.
    for cav in cavities {
        let corner = cav.first().and_then(|f| record.faces.get(*f)).and_then(|f| match f.loops.first() {
            Some(rec::brep::Loop::Edges { edges }) => edges.first().and_then(|oe| record.edges.get(usize::try_from(oe.edge).ok()?)),
            _ => None,
        });
        let at = corner.and_then(|e| record.vertices.get(usize::try_from(e.vertices[0]).ok()?)).map(|v| v.point);
        let Some(at) = at else { continue };
        if let Some((faces, b)) =
            outers.iter_mut().find(|(_, b)| matches!(b.classify_point(at), Ok(ops::PointClass::Inside | ops::PointClass::OnBoundary)))
        {
            faces.extend(cav);
            if let Ok(nb) = keep_only(faces) {
                *b = nb;
            }
        }
    }
    Ok(outers.into_iter().map(|(_, b)| Body(b)).collect())
}
