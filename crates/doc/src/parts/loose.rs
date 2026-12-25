//! Outlines drawn as loose objects. Lines, arcs and open polylines whose ends meet enclose a shape
//! as well as a closed polyline does, and that is how most drawings, and the DXF files of many
//! programs, hold a plate. A part's outline and cut-outs are closed polylines, so they are joined.

use std::collections::{HashMap, HashSet};

use draftcraft_geom::{PolyVertex, Vec2};

use super::write::{closed_area, marked};
use crate::{Entity, EntityKind, LwPolyline};

/// A cell of ends with more in it than this holds a junction, not a joint.
const CROWD: usize = 8;

/// A loose object as polyline vertices from its one end to its other.
struct Piece {
    index: usize,
    vertices: Vec<PolyVertex>,
    z: f64,
}

fn piece(index: usize, e: &Entity, tol: f64) -> Option<Piece> {
    let (vertices, z) = match &e.kind {
        EntityKind::Line(l) if (l.a.z - l.b.z).abs() <= tol => (vec![PolyVertex::new(l.a.xy()), PolyVertex::new(l.b.xy())], l.a.z),
        EntityKind::Arc(a) => {
            let sweep = (a.end - a.start).rem_euclid(std::f64::consts::TAU);
            let on = |t: f64| PolyVertex::new(a.center.xy() + Vec2::from_angle(t) * a.radius);
            (vec![PolyVertex { bulge: (sweep / 4.0).tan(), ..on(a.start) }, on(a.end)], a.center.z)
        }
        EntityKind::LwPolyline(p) if !p.closed => (p.vertices.clone(), p.elevation),
        _ => return None,
    };
    let (first, last) = (vertices.first()?.p, vertices.last()?.p);
    let finite = z.is_finite() && vertices.iter().all(|v| v.p.x.is_finite() && v.p.y.is_finite() && v.bulge.is_finite());
    // A line or an arc that ends where it starts encloses nothing.
    (finite && (vertices.len() > 2 || first.dist(last) > tol)).then_some(Piece { index, vertices, z })
}

/// The end each end meets: the only one within `tol` of it, which has no other either. The ends of
/// piece `i` are `2 i` and `2 i + 1`.
fn joints(pieces: &[Piece], tol: f64) -> Vec<Option<usize>> {
    let ends: Vec<Option<(Vec2, f64)>> = pieces.iter().flat_map(|p| [p.vertices.first(), p.vertices.last()].map(|v| v.map(|v| (v.p, p.z)))).collect();
    let cell = |p: Vec2| {
        let at = |v: f64| Some((v / tol).floor()).filter(|c| c.abs() < 1e15).map(|c| c as i64);
        Some((at(p.x)?, at(p.y)?))
    };
    let mut grid: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    for (i, end) in ends.iter().enumerate() {
        if let Some(c) = end.and_then(|(p, _)| cell(p)) {
            let ends = grid.entry(c).or_default();
            if ends.len() < CROWD {
                ends.push(i);
            }
        }
    }
    let only: Vec<Option<usize>> = ends
        .iter()
        .enumerate()
        .map(|(i, end)| {
            let (p, z) = (*end)?;
            let (x, y) = cell(p)?;
            let mut found = None;
            for c in (-1..=1).flat_map(|dx| (-1..=1).map(move |dy| (x + dx, y + dy))) {
                let near = grid.get(&c).map_or(&[][..], Vec::as_slice);
                if near.len() >= CROWD {
                    return None;
                }
                for &j in near.iter().filter(|j| **j != i) {
                    if ends.get(j).copied().flatten().is_some_and(|(q, w)| q.dist(p) <= tol && (w - z).abs() <= tol) && found.replace(j).is_some() {
                        return None;
                    }
                }
            }
            found
        })
        .collect();
    only.iter().enumerate().map(|(i, j)| j.filter(|j| only.get(*j).copied().flatten() == Some(i))).collect()
}

/// The vertices the other way round, each with the bulge and the widths of the edge that now
/// leaves it.
fn turned(v: &[PolyVertex]) -> Vec<PolyVertex> {
    let n: usize = v.len();
    (0..n)
        .rev()
        .filter_map(|i| {
            let at = v.get(i)?.p;
            let edge = usize::checked_sub(i, 1).and_then(|k| v.get(k));
            Some(edge.map_or(PolyVertex::new(at), |e| PolyVertex { p: at, bulge: -e.bulge, start_width: e.end_width, end_width: e.start_width }))
        })
        .collect()
}

/// Joins the lines, arcs and open polylines whose ends meet (within `tol`) into closed polylines,
/// each in the place, and with the properties, of its first object. Only what closes is joined, and
/// only where two ends meet: at a junction of three or more it can't be told which way the outline
/// runs. Etched, punched and text objects are left alone. Returns how many contours it closed.
pub fn close_loose(objects: &mut Vec<Entity>, tol: f64) -> usize {
    if !(tol.is_finite() && tol > 0.0) {
        return 0;
    }
    let pieces: Vec<Piece> = objects.iter().enumerate().filter(|(_, e)| !marked(e)).filter_map(|(i, e)| piece(i, e, tol)).collect();
    let joints = joints(&pieces, tol);
    let mut seen = vec![false; pieces.len()];
    let (mut made, mut gone) = (0, HashSet::new());
    for start in 0..pieces.len() {
        // From the piece's last end on, until the way ends or is back at its first.
        let (mut at, mut forward, mut run) = (start, true, Vec::new());
        let closed = loop {
            match seen.get_mut(at) {
                Some(s) if !*s => *s = true,
                _ => break at == start && forward && !run.is_empty(),
            }
            run.push((at, forward));
            match joints.get(at * 2 + usize::from(forward)).copied().flatten() {
                Some(end) => (at, forward) = (end / 2, end % 2 == 0),
                None => break false,
            }
        };
        let parts: Vec<(&Piece, bool)> = run.iter().filter_map(|(i, f)| pieces.get(*i).map(|p| (p, *f))).collect();
        let Some(first) = parts.iter().map(|(p, _)| p.index).min().filter(|_| closed) else { continue };
        let mut vertices = Vec::new();
        for (p, forward) in &parts {
            let mut v = if *forward { p.vertices.clone() } else { turned(&p.vertices) };
            // The last one is the next piece's first.
            v.pop();
            vertices.append(&mut v);
        }
        let elevation = parts.first().map_or(0.0, |(p, _)| p.z);
        let kind = EntityKind::LwPolyline(LwPolyline { vertices, closed: true, const_width: 0.0, elevation, plinegen: false });
        // Two lines drawn over each other meet at both ends too.
        if closed_area(&kind).is_none_or(|a| a <= tol * tol) {
            continue;
        }
        let Some(e) = objects.get_mut(first) else { continue };
        e.kind = kind;
        gone.extend(parts.iter().map(|(p, _)| p.index).filter(|i| *i != first));
        made += 1;
    }
    let mut i = 0;
    objects.retain(|_| {
        i += 1;
        !gone.contains(&(i - 1))
    });
    made
}
