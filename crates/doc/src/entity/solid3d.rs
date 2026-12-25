//! 3D solids (AutoCAD's 3DSOLID) made in DraftCraft (docs/solids.md).
//!
//! The document never calls the solid modelling kernel. A solid keeps the exact body in the
//! kernel's native format, where it sits (a placement), and what it looks like (its edges and a
//! triangle mesh, both in the body's own coordinates), worked out by the engine when the body was
//! made or changed. Moving, rotating, scaling and mirroring a solid only change the placement;
//! drawing, snapping and selecting read the edges.

use std::sync::Arc;

use draftcraft_geom::{Mat3, Mat4, Vec2, Vec3};
use serde::{Deserialize, Serialize};

/// Most triangles a solid's plan outline is worked out from (a larger mesh shows its edges only).
const MAX_OUTLINE_TRIANGLES: usize = 2_000_000;

/// Largest coordinate a solid may reach in the drawing: the limit the 3D commands put on their
/// input (`draftcraft_solid::MAX_SIZE`).
pub const SOLID_MAX_COORD: f64 = 1e7;
/// Smallest size a solid may have: below it the kernel's tolerance (1e-6) is the whole solid.
pub const SOLID_MIN_SIZE: f64 = 1e-6;

/// What a solid looks like, in its own coordinates.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SolidLook {
    /// Its edges as polylines.
    pub wires: Vec<Vec<Vec3>>,
    /// Its faces as triangles: corner positions, corner index triples (counter-clockwise seen
    /// from outside), and the face each triangle belongs to.
    pub positions: Vec<Vec3>,
    pub triangles: Vec<[u32; 3]>,
    pub tri_face: Vec<u32>,
}

impl SolidLook {
    /// The corners of triangle `t`, `None` for an index outside the positions.
    pub fn triangle(&self, t: &[u32; 3]) -> Option<[Vec3; 3]> {
        let p = |i: u32| self.positions.get(usize::try_from(i).ok()?).copied();
        Some([p(t[0])?, p(t[1])?, p(t[2])?])
    }
}

/// A 3D solid.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Solid3d {
    /// The exact body in solidcore's `.smb` format behind the header `DCSMB001`, in the solid's own coordinates.
    /// Not part of the entity's JSON (it is binary, and large); the drawing file keeps it.
    #[serde(skip)]
    pub body: Arc<Vec<u8>>,
    /// Where the body sits: a point `p` of it is at `placement * p` in the drawing.
    pub placement: Mat4,
    #[serde(skip)]
    pub look: Arc<SolidLook>,
    /// Faces, edges and volume as the kernel counted them when the body was made, for the
    /// Properties palette and LIST (no kernel call needed to show them).
    #[serde(default)]
    pub faces: u32,
    #[serde(default)]
    pub edges: u32,
    #[serde(default)]
    pub volume: f64,
    /// Read from an AutoCAD BODY entity (ACIS data from another modeller) and saved back as one;
    /// a solid DraftCraft makes is a 3DSOLID.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub body_entity: bool,
}

impl Solid3d {
    /// A drawing point of the solid's point `p`.
    pub fn world(&self, p: Vec3) -> Vec3 {
        self.placement.apply(p)
    }

    /// Its edges in drawing coordinates.
    pub fn world_wires(&self) -> impl Iterator<Item = Vec<Vec3>> + '_ {
        self.look.wires.iter().map(|w| w.iter().map(|p| self.world(*p)).collect())
    }

    /// The edges seen from above (plan view): segments in the XY plane, and the outline of its
    /// curved faces ([`Solid3d::plan_outline`]): a sphere has no edges at all.
    pub fn plan_segments(&self) -> Vec<(Vec2, Vec2)> {
        let mut out = Vec::new();
        for w in self.world_wires() {
            out.extend(w.windows(2).filter_map(|p| Some((p.first()?.xy(), p.get(1)?.xy()))));
        }
        out.extend(self.plan_outline());
        out
    }

    /// The outline of its curved faces seen from above: the mesh edges inside one face where a
    /// triangle facing up meets one facing down (a sphere's equator, a torus's outer and inner
    /// rims, a cylinder lying on its side). Edges between faces are the solid's own edges.
    pub fn plan_outline(&self) -> Vec<(Vec2, Vec2)> {
        let l = &*self.look;
        if l.triangles.len() > MAX_OUTLINE_TRIANGLES {
            return Vec::new();
        }
        // Each triangle's facing in the drawing: up (+1), down (-1) or on edge (0).
        let flip = if self.mirrored() { -1.0 } else { 1.0 };
        let facing: Vec<i8> = l
            .triangles
            .iter()
            .map(|t| {
                let Some([a, b, c]) = l.triangle(t).map(|q| q.map(|p| self.world(p))) else { return 0 };
                let n = (b - a).cross(c - a);
                let z = flip * n.z / n.len().max(f64::MIN_POSITIVE);
                if z > 1e-9 {
                    1
                } else if z < -1e-9 {
                    -1
                } else {
                    0
                }
            })
            .collect();
        let mut open: std::collections::HashMap<(u32, u32), usize> = std::collections::HashMap::new();
        let mut out = Vec::new();
        for (i, t) in l.triangles.iter().enumerate() {
            for (p, q) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                let key = (p.min(q), p.max(q));
                match open.remove(&key) {
                    Some(j) => {
                        let same_face = l.tri_face.get(i).is_some_and(|f| l.tri_face.get(j) == Some(f));
                        let turns = facing.get(i).zip(facing.get(j)).is_some_and(|(a, b)| a * b < 0);
                        if same_face
                            && turns
                            && let (Some(a), Some(b)) = (l.positions.get(p as usize), l.positions.get(q as usize))
                        {
                            out.push((self.world(*a).xy(), self.world(*b).xy()));
                        }
                    }
                    None => {
                        open.insert(key, i);
                    }
                }
            }
        }
        out
    }

    /// Apply a 2D transform of the drawing (MOVE, ROTATE, SCALE, MIRROR) in XY; Z is left as it
    /// is ([`Solid3d::scale_heights`] scales it).
    pub fn transform(&mut self, m: &Mat3) {
        self.placement = Mat4::from_mat3(m).mul(&self.placement);
        self.volume *= m.det().abs();
    }

    /// Scale the solid's heights by `f` about the height `base_z` (SCALE, with
    /// [`Solid3d::transform`]).
    pub fn scale_heights(&mut self, base_z: f64, f: f64) {
        self.map_heights(f, base_z * (1.0 - f));
    }

    /// Map the solid's heights `z ↦ a z + b`.
    pub fn map_heights(&mut self, a: f64, b: f64) {
        let mut t = Mat4::IDENTITY;
        t.m[2][2] = a;
        t.m[2][3] = b;
        self.placement = t.mul(&self.placement);
        self.volume *= a.abs();
    }

    /// Apply a 3D transform of the drawing.
    pub fn transform3(&mut self, m: &Mat4) {
        self.placement = m.mul(&self.placement);
        self.volume *= m.det3().abs();
    }

    /// Whether the placement mirrors the body (a negative determinant): its triangles then wind
    /// the other way round in the drawing, and a mesh or a shaded view made from them must swap
    /// two corners of each to keep the faces' outsides outside.
    pub fn mirrored(&self) -> bool {
        let m = &self.placement.m;
        let det = m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1]) - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
            + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0]);
        det < 0.0
    }

    /// A triangle of the look in drawing coordinates, wound so that it faces out of the solid.
    pub fn world_triangle(&self, local: [Vec3; 3]) -> [Vec3; 3] {
        let [a, b, c] = local.map(|p| self.world(p));
        if self.mirrored() { [a, c, b] } else { [a, b, c] }
    }

    /// Whether the solid, where its placement puts it, is within the sizes the 3D commands take
    /// ([`SOLID_MAX_COORD`], [`SOLID_MIN_SIZE`]): beyond them the kernel's tolerances lose their
    /// meaning and the solid can't be saved exactly (3DSCALE by 1e-9 made one that came back from
    /// the file as a mesh).
    pub fn within_limits(&self) -> bool {
        if !self.placement_ok() {
            return false;
        }
        let mut lo = Vec3::new(f64::INFINITY, f64::INFINITY, f64::INFINITY);
        let mut hi = Vec3::new(f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
        for p in &self.look.positions {
            let w = self.world(*p);
            lo = Vec3::new(lo.x.min(w.x), lo.y.min(w.y), lo.z.min(w.z));
            hi = Vec3::new(hi.x.max(w.x), hi.y.max(w.y), hi.z.max(w.z));
        }
        if self.look.positions.is_empty() {
            return true;
        }
        let inside = [lo.x, lo.y, lo.z, hi.x, hi.y, hi.z].iter().all(|v| v.is_finite() && v.abs() < SOLID_MAX_COORD);
        inside && (hi - lo).len() >= SOLID_MIN_SIZE
    }

    /// Whether the placement is something a drawing file can store and the kernel can apply:
    /// finite, affine and not flattening the body.
    pub fn placement_ok(&self) -> bool {
        let m = &self.placement.m;
        let finite = m.iter().flatten().all(|v| v.is_finite());
        let affine = m[3][0] == 0.0 && m[3][1] == 0.0 && m[3][2] == 0.0 && m[3][3] == 1.0;
        let det = m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1]) - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
            + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0]);
        finite && affine && det.abs() > 1e-18
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An octahedron as a solid with one face and no edges, as a sphere's look is.
    fn ball(placement: Mat4) -> Solid3d {
        let positions = vec![
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(0.0, 1.0, 0.0),
            Vec3::new(-1.0, 0.0, 0.0),
            Vec3::new(0.0, -1.0, 0.0),
            Vec3::new(0.0, 0.0, 1.0),
            Vec3::new(0.0, 0.0, -1.0),
        ];
        let mut triangles = Vec::new();
        for k in 0..4u32 {
            let (a, b) = (k, (k + 1) % 4);
            triangles.push([a, b, 4]);
            triangles.push([b, a, 5]);
        }
        let look = SolidLook { wires: Vec::new(), positions, tri_face: vec![0; triangles.len()], triangles };
        Solid3d { body: Arc::new(Vec::new()), placement, look: Arc::new(look), faces: 1, edges: 0, volume: 0.0, body_entity: false }
    }

    #[test]
    fn a_solid_without_edges_shows_its_outline_from_above() {
        let s = ball(Mat4::IDENTITY);
        let segs = s.plan_segments();
        // The equator: four segments round the square of the middle corners.
        assert_eq!(segs.len(), 4, "{segs:?}");
        assert!(segs.iter().all(|(a, b)| (a.len() - 1.0).abs() < 1e-12 && (b.len() - 1.0).abs() < 1e-12));
        // Moved, its outline moves with it.
        let mut m = Mat4::IDENTITY;
        m.m[0][3] = 10.0;
        let moved = ball(m).plan_segments();
        assert!(moved.iter().all(|(a, _)| (a.x - 10.0).abs() <= 1.0 + 1e-12));
        // Turned on its side (a quarter turn about X), the outline is the ring that now faces sideways.
        let side = Mat4 { m: [[1.0, 0.0, 0.0, 0.0], [0.0, 0.0, -1.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0]] };
        let turned = ball(side).plan_segments();
        assert_eq!(turned.len(), 4);
        assert!(turned.iter().any(|(a, b)| a.y.abs() > 0.5 || b.y.abs() > 0.5), "{turned:?}");
    }
}
