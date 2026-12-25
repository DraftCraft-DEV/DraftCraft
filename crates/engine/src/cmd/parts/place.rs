//! Where a part's exploded outline lies: the placement that takes the part's definition onto it.
//!
//! EXPLODE leaves plain objects in the drawing, which may then be moved, turned, mirrored and
//! edited. MAKEPART makes them the part's shape again, and every other copy of the part follows, so
//! they have to go back into the definition exactly where the old shape was. The outline's edges
//! and the holes that are still the same tell where that is.

use draftcraft_doc::{Entity, EntityKind};
use draftcraft_geom::{Mat3, Vec2};

/// Most corners, and most circles, of each outline compared.
const MAX_COMPARED: usize = 48;

/// A part's definition placed in the drawing: turned by `angle`, scaled by `k` (its Y by `-k` when
/// `mirrored`), then moved by `at`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Placement {
    pub at: Vec2,
    pub angle: f64,
    pub k: f64,
    pub mirrored: bool,
}

impl Placement {
    pub fn matrix(&self) -> Mat3 {
        Mat3::translate(self.at).then_before(Mat3::rotate(self.angle)).then_before(Mat3::scale(self.k, if self.mirrored { -self.k } else { self.k }))
    }
}

/// An outline's corners and the circles beside it.
struct Points {
    corners: Vec<Vec2>,
    circles: Vec<(Vec2, f64)>,
}

fn points(objects: &[Entity]) -> Points {
    let corners = draftcraft_doc::parts::outline_index(objects).and_then(|i| objects.get(i)).map_or_else(Vec::new, |e| match &e.kind {
        EntityKind::LwPolyline(p) => p.vertices.iter().take(MAX_COMPARED).map(|v| v.p).collect(),
        _ => Vec::new(),
    });
    let circle = |e: &Entity| match &e.kind {
        EntityKind::Circle(c) => Some((c.center.xy(), c.radius)),
        _ => None,
    };
    Points { corners, circles: objects.iter().filter_map(circle).take(MAX_COMPARED).collect() }
}

/// The placement of the definition's objects `old` (drawn `k` times their size) that puts the most
/// of them on `new`; `None` when no edge of the outline is still the same. Between equally good
/// ones the outline's own order of corners decides (a rectangle fits both ways round), and a
/// mirrored one is taken only when it fits better than every other.
pub(super) fn find(old: &[Entity], new: &[Entity], k: f64) -> Option<Placement> {
    let (a, b) = (points(old), points(new));
    if !(k.is_finite() && k > 0.0) || a.corners.iter().chain(&b.corners).any(|p| !(p.x.is_finite() && p.y.is_finite())) {
        return None;
    }
    let size = a.corners.iter().chain(&b.corners).fold(1.0f64, |m, p| m.max(p.x.abs() * k).max(p.y.abs() * k));
    let near = 1e-6 * size;
    let score = |m: &Mat3| {
        let on = |p: Vec2| b.corners.iter().any(|q| q.dist(p) <= near);
        let hole = |c: Vec2, r: f64| b.circles.iter().any(|(q, s)| q.dist(c) <= near && (s - r).abs() <= near);
        a.corners.iter().filter(|p| on(m.apply(**p))).count() + a.circles.iter().filter(|(c, r)| hole(m.apply(*c), r * k)).count()
    };
    let (n, m) = (a.corners.len(), b.corners.len());
    let aligned = (0..n.min(m)).map(|i| (i, i));
    let all = (0..n).flat_map(|i| (0..m).map(move |j| (i, j)));
    let pairs: Vec<(usize, usize)> = aligned.chain(all).collect();
    let mut best: Option<(usize, Placement)> = None;
    for mirrored in [false, true] {
        for (i, j) in &pairs {
            let edge = |c: &[Vec2], i: usize| Some((*c.get(i)?, *c.get((i + 1) % c.len().max(1))?));
            let (Some((p0, p1)), Some((q0, q1))) = (edge(&a.corners, *i), edge(&b.corners, *j)) else { continue };
            if (p0.dist(p1) * k - q0.dist(q1)).abs() > near || q0.dist(q1) <= near {
                continue;
            }
            let flip = |p: Vec2| if mirrored { Vec2::new(p.x, -p.y) } else { p };
            let (u, v) = (flip(p1) - flip(p0), q1 - q0);
            let angle = v.y.atan2(v.x) - u.y.atan2(u.x);
            let turned = Placement { at: Vec2::ZERO, angle, k, mirrored };
            let place = Placement { at: q0 - turned.matrix().apply(p0), ..turned };
            let s = score(&place.matrix());
            if s >= 2 && best.is_none_or(|(t, _)| s > t) {
                best = Some((s, place));
            }
        }
    }
    best.map(|(_, p)| p)
}

#[cfg(test)]
mod tests {
    use super::*;
    use draftcraft_doc::{Circle, Handle, LwPolyline};
    use draftcraft_geom::{PolyVertex, Vec3};

    fn outline(points: &[(f64, f64)]) -> Entity {
        let vertices = points.iter().map(|(x, y)| PolyVertex::new(Vec2::new(*x, *y))).collect();
        Entity::new(Handle(1), EntityKind::LwPolyline(LwPolyline { vertices, closed: true, const_width: 0.0, elevation: 0.0, plinegen: false }))
    }
    fn hole(x: f64, y: f64) -> Entity {
        Entity::new(Handle(2), EntityKind::Circle(Circle { center: Vec3::new(x, y, 0.0), radius: 5.0 }))
    }
    fn placed(objects: &[Entity], p: &Placement) -> Vec<Entity> {
        let mut out = objects.to_vec();
        out.iter_mut().for_each(|e| e.kind.transform(&p.matrix()));
        out
    }
    fn same(a: &Placement, b: &Placement) -> bool {
        [(0.0, 0.0), (100.0, 0.0), (0.0, 100.0)].iter().all(|(x, y)| {
            let p = Vec2::new(*x, *y);
            a.matrix().apply(p).dist(b.matrix().apply(p)) < 1e-6
        })
    }

    #[test]
    fn a_moved_turned_and_edited_outline_is_found() {
        let old = [outline(&[(0.0, 0.0), (200.0, 0.0), (200.0, 80.0), (150.0, 100.0), (0.0, 100.0)]), hole(30.0, 20.0)];
        for mirrored in [false, true] {
            for k in [1.0, 1.0 / 25.4] {
                let at = Placement { at: Vec2::new(500.0, -70.0), angle: 2.1, k, mirrored };
                assert!(same(&find(&old, &placed(&old, &at), k).unwrap(), &at), "{mirrored} {k}");
                // A corner moved, one added, another hole.
                let edited = [outline(&[(0.0, 0.0), (60.0, -15.0), (200.0, 0.0), (200.0, 80.0), (150.0, 100.0), (0.0, 130.0)]), hole(90.0, 50.0)];
                assert!(same(&find(&old, &placed(&edited, &at), k).unwrap(), &at), "edited {mirrored} {k}");
            }
        }
    }

    #[test]
    fn a_shape_that_fits_several_ways_keeps_the_way_it_was_drawn() {
        let square = [outline(&[(0.0, 0.0), (100.0, 0.0), (100.0, 100.0), (0.0, 100.0)])];
        for quarter in 0..4 {
            let at = Placement { at: Vec2::new(10.0, 20.0), angle: f64::from(quarter) * std::f64::consts::FRAC_PI_2, k: 1.0, mirrored: false };
            assert!(same(&find(&square, &placed(&square, &at), 1.0).unwrap(), &at), "{quarter}");
        }
    }

    #[test]
    fn a_different_outline_or_a_broken_one_is_not_found() {
        let old = [outline(&[(0.0, 0.0), (100.0, 0.0), (100.0, 100.0), (0.0, 100.0)])];
        assert_eq!(find(&old, &[outline(&[(0.0, 0.0), (33.0, 0.0), (17.0, 51.0)])], 1.0), None);
        assert_eq!(find(&old, &[outline(&[(f64::NAN, 0.0), (100.0, 0.0), (100.0, 100.0)])], 1.0), None);
        assert_eq!(find(&old, &[], 1.0), None);
        assert_eq!(find(&old, &old, 0.0), None);
    }
}
