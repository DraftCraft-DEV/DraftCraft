//! 3D object snaps in the 3D view (3DOSNAP, F4; AutoCAD's 3D Object Snap tab).
//!
//! The scene keeps the points a 3D snap can land on: a solid's vertices, the middles of its
//! edges, the centres of its flat faces, and the corners of 3D polylines and other 3D objects.
//! When a command asks for a point and 3D snaps are on, the visible snap point nearest the
//! cursor (within the aperture) is marked, and a click enters it with its height: a point in
//! space, not only on the XY plane. Nearest to face takes the point of the front-most face under
//! the cursor.

use draftcraft_engine::snap::mode3d;
use draftcraft_geom::Vec3;
use egui::{Color32, Painter, Pos2, Stroke, pos2};

/// Most snap points a scene keeps.
pub(super) const MAX_SNAPS: usize = 200_000;

/// A point a 3D snap can land on: where it is, and which snap finds it (a [`mode3d`] bit).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Snap3 {
    pub p: Vec3,
    pub kind: u32,
}

/// The snap points of one solid: the ends of its edges, their middles, and the centres of its
/// flat faces. `wires` are its edges in drawing coordinates; `faces` its triangles with the
/// face each belongs to.
pub(super) fn solid_snaps(wires: &[Vec<Vec3>], faces: &[([Vec3; 3], u32)], out: &mut Vec<Snap3>) {
    let push = |p: Vec3, kind: u32, out: &mut Vec<Snap3>| {
        if out.len() < MAX_SNAPS && p.is_finite() && !out.iter().rev().take(64).any(|s| s.kind == kind && (s.p - p).len() < 1e-9) {
            out.push(Snap3 { p, kind });
        }
    };
    for w in wires {
        let (Some(a), Some(b)) = (w.first(), w.last()) else { continue };
        push(*a, mode3d::VERTEX, out);
        push(*b, mode3d::VERTEX, out);
        if let Some(m) = half_way(w) {
            push(m, mode3d::MIDPOINT, out);
        }
    }
    // Faces: flat ones only (a curved face's centre is off the face).
    let mut by_face: std::collections::BTreeMap<u32, (Vec3, f64, Vec3, bool)> = std::collections::BTreeMap::new();
    for (t, f) in faces {
        let c = (t[1] - t[0]).cross(t[2] - t[0]);
        let area = c.len() / 2.0;
        if !(area.is_finite() && area > 0.0) {
            continue;
        }
        let n = c.normalized();
        let centroid = (t[0] + t[1] + t[2]) * (1.0 / 3.0);
        let e = by_face.entry(*f).or_insert((Vec3::ZERO, 0.0, n, true));
        e.0 = e.0 + centroid * area;
        e.1 += area;
        if (e.2 - n).len() > 1e-6 {
            e.3 = false;
        }
    }
    for (sum, area, _, flat) in by_face.into_values() {
        if flat && area > 0.0 {
            push(sum * (1.0 / area), mode3d::FACE_CENTER, out);
        }
    }
}

/// The point half way along a polyline, by length.
fn half_way(w: &[Vec3]) -> Option<Vec3> {
    let total: f64 = w.windows(2).map(|s| (s[1] - s[0]).len()).sum();
    if !(total.is_finite() && total > 1e-12) {
        return None;
    }
    let mut left = total / 2.0;
    for s in w.windows(2) {
        let l = (s[1] - s[0]).len();
        if l >= left && l > 0.0 {
            return Some(s[0] + (s[1] - s[0]) * (left / l));
        }
        left -= l;
    }
    w.last().copied()
}

/// The snap point to use at screen position `at`: the nearest snap of a chosen kind within
/// `aperture` points whose spot is not hidden; else, with Nearest to face, `face_under`.
/// `screen` projects a point and gives its depth; `hidden` says whether a screen point at a
/// depth is behind a face.
pub(super) fn pick(
    snaps: &[Snap3],
    osmode3d: u32,
    at: Pos2,
    aperture: f32,
    screen: impl Fn(Vec3) -> (Pos2, f64),
    hidden: impl Fn(Pos2, f64) -> bool,
    face_under: impl FnOnce() -> Option<Vec3>,
) -> Option<Snap3> {
    if !mode3d::active(osmode3d) {
        return None;
    }
    let mut best: Option<(f32, f64, Snap3)> = None;
    for s in snaps {
        if osmode3d & s.kind == 0 {
            continue;
        }
        let (q, depth) = screen(s.p);
        let d = q.distance(at);
        if d.is_nan() || d > aperture || hidden(q, depth) {
            continue;
        }
        // Nearest on screen; at the same place, the one in front.
        if best.is_none_or(|(bd, bz, _)| d < bd - 0.5 || (d <= bd + 0.5 && depth < bz)) {
            best = Some((d, depth, *s));
        }
    }
    if let Some((_, _, s)) = best {
        return Some(s);
    }
    if osmode3d & mode3d::NEAREST != 0 {
        return face_under().map(|p| Snap3 { p, kind: mode3d::NEAREST });
    }
    None
}

/// AutoCAD's markers: a square for a vertex, a triangle for a midpoint, a circle for a face
/// centre, an hourglass for the nearest point.
pub(super) fn marker(p: &Painter, at: Pos2, kind: u32, color: Color32) {
    let r = 6.0;
    let st = Stroke::new(2.0, color);
    match kind {
        mode3d::VERTEX => {
            p.rect_stroke(egui::Rect::from_center_size(at, egui::vec2(2.0 * r, 2.0 * r)), 0.0, st, egui::StrokeKind::Middle);
        }
        mode3d::MIDPOINT => {
            let pts = vec![pos2(at.x, at.y - r), pos2(at.x + r, at.y + r * 0.8), pos2(at.x - r, at.y + r * 0.8)];
            p.add(egui::Shape::closed_line(pts, st));
        }
        mode3d::FACE_CENTER => {
            p.circle_stroke(at, r, st);
            p.circle_filled(at, 1.5, color);
        }
        _ => {
            let pts = vec![pos2(at.x - r, at.y - r), pos2(at.x + r, at.y - r), pos2(at.x - r, at.y + r), pos2(at.x + r, at.y + r)];
            p.add(egui::Shape::closed_line(pts, st));
        }
    }
}

/// The marker's name, shown next to it.
pub(super) fn label(kind: u32) -> &'static str {
    match kind {
        mode3d::VERTEX => "Vertex",
        mode3d::MIDPOINT => "Midpoint on edge",
        mode3d::FACE_CENTER => "Center of face",
        mode3d::KNOT => "Knot",
        mode3d::PERPENDICULAR => "Perpendicular",
        _ => "Nearest to face",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cube() -> (Vec<Vec<Vec3>>, Vec<([Vec3; 3], u32)>) {
        let v = |x: f64, y: f64, z: f64| Vec3::new(x, y, z);
        // The top face (two triangles, face 0) and one edge of it.
        let wires = vec![vec![v(0.0, 0.0, 10.0), v(10.0, 0.0, 10.0)]];
        let faces = vec![
            ([v(0.0, 0.0, 10.0), v(10.0, 0.0, 10.0), v(10.0, 10.0, 10.0)], 0),
            ([v(0.0, 0.0, 10.0), v(10.0, 10.0, 10.0), v(0.0, 10.0, 10.0)], 0),
            // A curved face's two triangles: no centre.
            ([v(0.0, 0.0, 0.0), v(1.0, 0.0, 0.0), v(1.0, 0.0, 1.0)], 1),
            ([v(0.0, 0.0, 0.0), v(1.0, 0.0, 1.0), v(0.0, 0.1, 1.0)], 1),
        ];
        (wires, faces)
    }

    #[test]
    fn a_solid_gives_its_vertices_edge_middles_and_flat_face_centres() {
        let (w, f) = cube();
        let mut out = Vec::new();
        solid_snaps(&w, &f, &mut out);
        let of = |k: u32| out.iter().filter(|s| s.kind == k).map(|s| s.p).collect::<Vec<_>>();
        assert_eq!(of(mode3d::VERTEX).len(), 2);
        assert_eq!(of(mode3d::MIDPOINT), vec![Vec3::new(5.0, 0.0, 10.0)]);
        let c = of(mode3d::FACE_CENTER);
        assert_eq!(c.len(), 1, "{c:?}");
        assert!((c[0] - Vec3::new(5.0, 5.0, 10.0)).len() < 1e-9, "{c:?}");
    }

    #[test]
    fn the_snap_nearest_the_cursor_wins_only_when_on_and_chosen() {
        let (w, f) = cube();
        let mut snaps = Vec::new();
        solid_snaps(&w, &f, &mut snaps);
        // Seen from above, one point per drawing unit.
        let screen = |p: Vec3| (pos2(p.x as f32, -p.y as f32), -p.z);
        let never = |_: Pos2, _: f64| false;
        let at = pos2(5.4, -0.3);
        let on = mode3d::VERTEX | mode3d::MIDPOINT | mode3d::FACE_CENTER;
        let s = pick(&snaps, on, at, 8.0, screen, never, || None);
        assert_eq!(s.map(|s| s.kind), Some(mode3d::MIDPOINT));
        assert_eq!(s.map(|s| s.p.z), Some(10.0), "the point keeps its height");
        // Off (F4), or the snap not chosen: nothing.
        assert!(pick(&snaps, on | mode3d::OFF, at, 8.0, screen, never, || None).is_none());
        assert!(pick(&snaps, mode3d::FACE_CENTER, at, 3.0, screen, never, || None).is_none());
        // Hidden behind a face: not taken.
        assert!(pick(&snaps, on, at, 8.0, screen, |_, _| true, || None).is_none());
        // Nearest to face when nothing else is near.
        let n = pick(&snaps, mode3d::NEAREST, pos2(50.0, 50.0), 8.0, screen, never, || Some(Vec3::new(1.0, 2.0, 3.0)));
        assert_eq!(n.map(|s| s.kind), Some(mode3d::NEAREST));
    }

    #[test]
    fn hostile_geometry_gives_no_snaps_and_no_crash() {
        let mut out = Vec::new();
        let nan = Vec3::new(f64::NAN, 0.0, 0.0);
        solid_snaps(&[vec![nan, nan], vec![], vec![Vec3::ZERO]], &[([nan, nan, nan], 0), ([Vec3::ZERO; 3], 1)], &mut out);
        assert!(out.iter().all(|s| s.p.is_finite()));
        assert!(half_way(&[Vec3::ZERO, Vec3::ZERO]).is_none());
    }
}
